use crate::error::{GraftError, GraftResult};
use crate::git::diff::{find_syntax_for_path, syntax_set, tokenize_line, TokenSpan};
use crate::git::runner::{run_git_allow_failure, GitCommandLogEntry};
use serde::Serialize;
use std::collections::HashMap;
use std::path::Path;
use syntect::parsing::{ParseState, ScopeStack};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileHistoryEntry {
    pub hash: String,
    pub short_hash: String,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub subject: String,
    /// Path of the file at this commit (tracks renames via `--follow`).
    pub file_path: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BlameLine {
    pub line_number: u32,
    pub hash: String,
    pub short_hash: String,
    pub author: String,
    pub author_time: i64,
    pub summary: String,
    pub is_group_start: bool,
    pub content: String,
    pub tokens: Vec<TokenSpan>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReflogEntry {
    pub index: usize,
    pub hash: String,
    pub short_hash: String,
    pub selector: String,
    pub message: String,
    pub timestamp: i64,
    pub author_name: String,
}

pub async fn load_file_history(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    max_count: usize,
) -> GraftResult<(Vec<FileHistoryEntry>, GitCommandLogEntry)> {
    let limit = format!("-n{}", max_count.max(1));
    let out = run_git_allow_failure(
        repo_id,
        cwd,
        &[
            "log",
            "--follow",
            "--name-only",
            &limit,
            "--format=%x1e%H%x00%h%x00%an%x00%ae%x00%at%x00%s",
            "--",
            path,
        ],
        true,
    )
    .await?;

    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }

    let mut entries = Vec::new();
    for chunk in out.stdout.split('\x1e') {
        let trimmed = chunk.trim();
        if trimmed.is_empty() {
            continue;
        }
        let mut lines = trimmed.lines();
        let Some(header) = lines.next() else {
            continue;
        };
        let parts: Vec<&str> = header.splitn(6, '\0').collect();
        if parts.len() < 6 {
            continue;
        }
        let file_at_commit = lines
            .find(|l| !l.trim().is_empty())
            .map(str::trim)
            .unwrap_or(path)
            .to_string();

        entries.push(FileHistoryEntry {
            hash: parts[0].to_string(),
            short_hash: parts[1].to_string(),
            author_name: parts[2].to_string(),
            author_email: parts[3].to_string(),
            author_time: parts[4].trim().parse::<i64>().unwrap_or(0),
            subject: parts[5].to_string(),
            file_path: file_at_commit,
        });
    }

    Ok((entries, out.log_entry))
}

#[derive(Default, Clone)]
struct BlameCommitMeta {
    author: String,
    author_time: i64,
    summary: String,
}

pub async fn load_file_blame(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    rev: Option<&str>,
) -> GraftResult<(Vec<BlameLine>, GitCommandLogEntry)> {
    let mut args: Vec<&str> = vec!["blame", "--porcelain"];
    if let Some(r) = rev.map(str::trim).filter(|s| !s.is_empty()) {
        args.push(r);
    }
    args.push("--");
    args.push(path);

    let out = run_git_allow_failure(repo_id, cwd, &args, true).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }

    let ss = syntax_set();
    let syntax = find_syntax_for_path(ss, path);
    let mut parse = ParseState::new(syntax);
    let mut scope = ScopeStack::new();

    let mut meta_map: HashMap<String, BlameCommitMeta> = HashMap::new();
    let mut result = Vec::new();
    let mut current_hash = String::new();
    let mut current_line_no = 0u32;
    let mut prev_hash = String::new();

    for line in out.stdout.lines() {
        if let Some(code) = line.strip_prefix('\t') {
            let meta = meta_map.get(&current_hash).cloned().unwrap_or_default();
            let tokens = tokenize_line(ss, &mut parse, &mut scope, code);
            let short_hash = if current_hash.len() >= 7 {
                current_hash[..7].to_string()
            } else {
                current_hash.clone()
            };
            let is_group_start = current_hash != prev_hash;
            prev_hash = current_hash.clone();

            result.push(BlameLine {
                line_number: current_line_no,
                hash: current_hash.clone(),
                short_hash,
                author: meta.author,
                author_time: meta.author_time,
                summary: meta.summary,
                is_group_start,
                content: code.to_string(),
                tokens,
            });
            continue;
        }

        if let Some(val) = line.strip_prefix("author ") {
            meta_map.entry(current_hash.clone()).or_default().author = val.to_string();
        } else if let Some(val) = line.strip_prefix("author-time ") {
            meta_map
                .entry(current_hash.clone())
                .or_default()
                .author_time = val.trim().parse::<i64>().unwrap_or(0);
        } else if let Some(val) = line.strip_prefix("summary ") {
            meta_map.entry(current_hash.clone()).or_default().summary = val.to_string();
        } else {
            // Header line: `<40-char-sha> <orig-line> <final-line> [<num-lines>]`
            let mut parts = line.split_whitespace();
            if let (Some(sha), Some(_orig), Some(final_no)) =
                (parts.next(), parts.next(), parts.next())
            {
                if sha.len() >= 40 && sha.chars().all(|c| c.is_ascii_hexdigit()) {
                    current_hash = sha.to_string();
                    current_line_no = final_no.parse::<u32>().unwrap_or(current_line_no + 1);
                }
            }
        }
    }

    Ok((result, out.log_entry))
}

pub async fn load_reflog(
    repo_id: Option<&str>,
    cwd: &Path,
    max_count: usize,
) -> GraftResult<(Vec<ReflogEntry>, GitCommandLogEntry)> {
    let limit = format!("-n{}", max_count.max(1));
    let out = run_git_allow_failure(
        repo_id,
        cwd,
        &[
            "reflog",
            &limit,
            "--format=%H%x00%h%x00%gd%x00%gs%x00%at%x00%an",
        ],
        true,
    )
    .await?;

    let mut entries = Vec::new();
    if out.exit_code == Some(0) {
        for (idx, line) in out.stdout.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.splitn(6, '\0').collect();
            if parts.len() < 6 {
                continue;
            }
            entries.push(ReflogEntry {
                index: idx,
                hash: parts[0].to_string(),
                short_hash: parts[1].to_string(),
                selector: parts[2].to_string(),
                message: parts[3].to_string(),
                timestamp: parts[4].trim().parse::<i64>().unwrap_or(0),
                author_name: parts[5].to_string(),
            });
        }
    }

    Ok((entries, out.log_entry))
}
