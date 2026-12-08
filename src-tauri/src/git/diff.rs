use crate::error::{GraftError, GraftResult};
use crate::git::runner::{run_git_allow_failure, GitCommandLogEntry};
use serde::Serialize;
use similar::{ChangeTag, TextDiff};
use std::collections::HashMap;
use std::path::Path;
use std::sync::OnceLock;
use syntect::parsing::{ParseState, ScopeStack, SyntaxReference, SyntaxSet};

static SYNTAX_SET: OnceLock<SyntaxSet> = OnceLock::new();

pub fn syntax_set() -> &'static SyntaxSet {
    SYNTAX_SET.get_or_init(SyntaxSet::load_defaults_newlines)
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitFileChange {
    pub path: String,
    pub old_path: Option<String>,
    pub status: String, // "A" | "M" | "D" | "R" | "C" | "T"
    pub additions: u32,
    pub deletions: u32,
    pub is_binary: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitDetail {
    pub hash: String,
    pub parents: Vec<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub committer_name: String,
    pub committer_email: String,
    pub committer_time: i64,
    pub subject: String,
    pub body: String,
    pub files: Vec<CommitFileChange>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TokenSpan {
    /// Semantic token class: "plain" | "kw" | "str" | "cmt" | "ty" | "fn" | "num" | "op" | "var" | "const" | "tag" | "attr" | "meta"
    pub cls: &'static str,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct HighlightRange {
    pub start: usize,
    pub end: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffLine {
    pub kind: String, // "context" | "add" | "del"
    pub old_line: Option<u32>,
    pub new_line: Option<u32>,
    pub content: String,
    pub tokens: Vec<TokenSpan>,
    pub word_highlights: Vec<HighlightRange>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffHunk {
    pub header: String,
    pub old_start: u32,
    pub old_count: u32,
    pub new_start: u32,
    pub new_count: u32,
    pub lines: Vec<DiffLine>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileDiff {
    pub path: String,
    pub old_path: Option<String>,
    pub is_binary: bool,
    pub language: String,
    pub total_additions: u32,
    pub total_deletions: u32,
    pub hunks: Vec<DiffHunk>,
}

/// Map a syntect scope stack to a compact semantic CSS token class.
fn classify_scope(stack: &ScopeStack) -> &'static str {
    for scope in stack.scopes.iter().rev() {
        let s = scope.build_string();
        if s.starts_with("comment") {
            return "cmt";
        }
        if s.starts_with("string") {
            return "str";
        }
        if s.starts_with("constant.numeric") {
            return "num";
        }
        if s.starts_with("constant.language") || s.starts_with("constant.character") {
            return "const";
        }
        if s.starts_with("keyword.operator") || s.starts_with("punctuation.accessor") {
            return "op";
        }
        if s.starts_with("keyword") || s.starts_with("storage.type") || s.starts_with("storage.modifier") {
            return "kw";
        }
        if s.starts_with("entity.name.function") || s.starts_with("support.function") {
            return "fn";
        }
        if s.starts_with("entity.name.type")
            || s.starts_with("entity.name.class")
            || s.starts_with("entity.name.struct")
            || s.starts_with("entity.name.enum")
            || s.starts_with("support.type")
            || s.starts_with("support.class")
        {
            return "ty";
        }
        if s.starts_with("entity.name.tag") {
            return "tag";
        }
        if s.starts_with("entity.other.attribute-name") {
            return "attr";
        }
        if s.starts_with("variable.parameter") || s.starts_with("variable.other") {
            return "var";
        }
        if s.starts_with("meta.preprocessor") || s.starts_with("meta.annotation") {
            return "meta";
        }
    }
    "plain"
}

pub fn find_syntax_for_path<'a>(ss: &'a SyntaxSet, path: &str) -> &'a SyntaxReference {
    let p = Path::new(path);
    if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
        // Common modern extensions mapped cleanly to syntect's default syntax set
        let mapped = match ext.to_ascii_lowercase().as_str() {
            "ts" | "tsx" | "mts" | "cts" => "js",
            "jsx" | "mjs" | "cjs" => "js",
            "svelte" | "vue" => "html",
            "toml" => "ini",
            "rs" => "rs",
            _ => ext,
        };
        if let Some(syn) = ss.find_syntax_by_extension(ext) {
            return syn;
        }
        if let Some(syn) = ss.find_syntax_by_extension(mapped) {
            return syn;
        }
    }
    if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
        if let Some(syn) = ss.find_syntax_by_token(name) {
            return syn;
        }
    }
    ss.find_syntax_plain_text()
}

pub fn tokenize_line(
    ss: &SyntaxSet,
    state: &mut ParseState,
    scope_stack: &mut ScopeStack,
    line: &str,
) -> Vec<TokenSpan> {
    let mut with_nl = String::with_capacity(line.len() + 1);
    with_nl.push_str(line);
    with_nl.push('\n');

    let ops = match state.parse_line(&with_nl, ss) {
        Ok(o) => o,
        Err(_) => {
            return vec![TokenSpan {
                cls: "plain",
                text: line.to_string(),
            }];
        }
    };

    let mut spans: Vec<TokenSpan> = Vec::new();
    let mut cursor = 0usize;
    let line_len = line.len();

    for (pos, op) in ops {
        let clamped = pos.min(line_len);
        if clamped > cursor {
            let cls = classify_scope(scope_stack);
            let slice = &line[cursor..clamped];
            if let Some(last) = spans.last_mut() {
                if last.cls == cls {
                    last.text.push_str(slice);
                } else {
                    spans.push(TokenSpan {
                        cls,
                        text: slice.to_string(),
                    });
                }
            } else {
                spans.push(TokenSpan {
                    cls,
                    text: slice.to_string(),
                });
            }
            cursor = clamped;
        }
        let _ = scope_stack.apply(&op);
    }

    if cursor < line_len {
        let cls = classify_scope(scope_stack);
        let slice = &line[cursor..line_len];
        if let Some(last) = spans.last_mut() {
            if last.cls == cls {
                last.text.push_str(slice);
            } else {
                spans.push(TokenSpan {
                    cls,
                    text: slice.to_string(),
                });
            }
        } else {
            spans.push(TokenSpan {
                cls,
                text: slice.to_string(),
            });
        }
    }

    if spans.is_empty() {
        spans.push(TokenSpan {
            cls: "plain",
            text: String::new(),
        });
    }

    spans
}

fn parse_hunk_header(line: &str) -> Option<(u32, u32, u32, u32)> {
    // Format: @@ -old_start[,old_count] +new_start[,new_count] @@ ...
    let rest = line.strip_prefix("@@ ")?;
    let end = rest.find(" @@")?;
    let ranges = &rest[..end];
    let mut parts = ranges.split_whitespace();
    let old_part = parts.next()?.strip_prefix('-')?;
    let new_part = parts.next()?.strip_prefix('+')?;

    let parse_pair = |p: &str| -> Option<(u32, u32)> {
        if let Some((a, b)) = p.split_once(',') {
            Some((a.parse().ok()?, b.parse().ok()?))
        } else {
            Some((p.parse().ok()?, 1))
        }
    };

    let (old_start, old_count) = parse_pair(old_part)?;
    let (new_start, new_count) = parse_pair(new_part)?;
    Some((old_start, old_count, new_start, new_count))
}

/// Compute intraline word-level highlight ranges for paired delete/add line blocks.
fn compute_intraline_highlights(lines: &mut [DiffLine]) {
    let mut i = 0;
    while i < lines.len() {
        if lines[i].kind != "del" {
            i += 1;
            continue;
        }
        let del_start = i;
        while i < lines.len() && lines[i].kind == "del" {
            i += 1;
        }
        let del_end = i;
        let add_start = i;
        while i < lines.len() && lines[i].kind == "add" {
            i += 1;
        }
        let add_end = i;

        let pair_count = (del_end - del_start).min(add_end - add_start);
        for offset in 0..pair_count {
            let old_text = lines[del_start + offset].content.clone();
            let new_text = lines[add_start + offset].content.clone();
            // Skip huge minified lines to keep diffing snappy
            if old_text.len() > 2000 || new_text.len() > 2000 {
                continue;
            }
            let diff = TextDiff::from_words(&old_text, &new_text);
            let mut old_pos = 0usize;
            let mut new_pos = 0usize;
            let mut old_ranges = Vec::new();
            let mut new_ranges = Vec::new();

            for change in diff.iter_all_changes() {
                let len = change.value().len();
                match change.tag() {
                    ChangeTag::Equal => {
                        old_pos += len;
                        new_pos += len;
                    }
                    ChangeTag::Delete => {
                        if len > 0 {
                            old_ranges.push(HighlightRange {
                                start: old_pos,
                                end: old_pos + len,
                            });
                        }
                        old_pos += len;
                    }
                    ChangeTag::Insert => {
                        if len > 0 {
                            new_ranges.push(HighlightRange {
                                start: new_pos,
                                end: new_pos + len,
                            });
                        }
                        new_pos += len;
                    }
                }
            }

            lines[del_start + offset].word_highlights = old_ranges;
            lines[add_start + offset].word_highlights = new_ranges;
        }
    }
}

pub fn parse_unified_diff(path: &str, old_path: Option<String>, raw_diff: &str) -> FileDiff {
    let ss = syntax_set();
    let syntax = find_syntax_for_path(ss, path);
    let language = syntax.name.clone();

    let mut is_binary = false;
    let mut total_additions = 0u32;
    let mut total_deletions = 0u32;
    let mut hunks: Vec<DiffHunk> = Vec::new();
    let mut current_hunk: Option<DiffHunk> = None;
    let mut old_line_num = 0u32;
    let mut new_line_num = 0u32;

    let mut old_parse = ParseState::new(syntax);
    let mut old_scope = ScopeStack::new();
    let mut new_parse = ParseState::new(syntax);
    let mut new_scope = ScopeStack::new();

    for raw_line in raw_diff.lines() {
        if raw_line.starts_with("Binary files ") || raw_line == "GIT binary patch" {
            is_binary = true;
            continue;
        }

        if raw_line.starts_with("@@ ") {
            if let Some(mut finished) = current_hunk.take() {
                compute_intraline_highlights(&mut finished.lines);
                hunks.push(finished);
            }
            if let Some((os, oc, ns, nc)) = parse_hunk_header(raw_line) {
                old_line_num = os;
                new_line_num = ns;
                // Reset parse state per hunk to avoid bleeding broken multiline tokens across distant hunks
                old_parse = ParseState::new(syntax);
                old_scope = ScopeStack::new();
                new_parse = ParseState::new(syntax);
                new_scope = ScopeStack::new();
                current_hunk = Some(DiffHunk {
                    header: raw_line.to_string(),
                    old_start: os,
                    old_count: oc,
                    new_start: ns,
                    new_count: nc,
                    lines: Vec::new(),
                });
            }
            continue;
        }

        if let Some(ref mut hunk) = current_hunk {
            if let Some(text) = raw_line.strip_prefix('+') {
                total_additions += 1;
                let tokens = tokenize_line(ss, &mut new_parse, &mut new_scope, text);
                hunk.lines.push(DiffLine {
                    kind: "add".to_string(),
                    old_line: None,
                    new_line: Some(new_line_num),
                    content: text.to_string(),
                    tokens,
                    word_highlights: Vec::new(),
                });
                new_line_num += 1;
            } else if let Some(text) = raw_line.strip_prefix('-') {
                total_deletions += 1;
                let tokens = tokenize_line(ss, &mut old_parse, &mut old_scope, text);
                hunk.lines.push(DiffLine {
                    kind: "del".to_string(),
                    old_line: Some(old_line_num),
                    new_line: None,
                    content: text.to_string(),
                    tokens,
                    word_highlights: Vec::new(),
                });
                old_line_num += 1;
            } else if let Some(text) = raw_line.strip_prefix(' ') {
                let _ = tokenize_line(ss, &mut old_parse, &mut old_scope, text);
                let tokens = tokenize_line(ss, &mut new_parse, &mut new_scope, text);
                hunk.lines.push(DiffLine {
                    kind: "context".to_string(),
                    old_line: Some(old_line_num),
                    new_line: Some(new_line_num),
                    content: text.to_string(),
                    tokens,
                    word_highlights: Vec::new(),
                });
                old_line_num += 1;
                new_line_num += 1;
            } else if raw_line.starts_with("\\ No newline") {
                // Skip git's no-newline marker line
            }
        }
    }

    if let Some(mut finished) = current_hunk.take() {
        compute_intraline_highlights(&mut finished.lines);
        hunks.push(finished);
    }

    FileDiff {
        path: path.to_string(),
        old_path,
        is_binary,
        language,
        total_additions,
        total_deletions,
        hunks,
    }
}

pub async fn load_commit_detail(
    repo_id: Option<&str>,
    cwd: &Path,
    hash: &str,
) -> GraftResult<(CommitDetail, Vec<GitCommandLogEntry>)> {
    let mut logs = Vec::new();

    // 1. Metadata
    let meta_out = run_git_allow_failure(
        repo_id,
        cwd,
        &[
            "show",
            "--no-patch",
            "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%cn%x00%ce%x00%ct%x00%s%x00%b",
            hash,
        ],
        true,
    )
    .await?;
    logs.push(meta_out.log_entry);
    if meta_out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: meta_out.exit_code,
            message: meta_out.stderr.trim().to_string(),
        });
    }

    let parts: Vec<&str> = meta_out.stdout.splitn(10, '\0').collect();
    if parts.len() < 10 {
        return Err(GraftError::Other(format!(
            "Unexpected git show metadata output for {hash}"
        )));
    }

    let full_hash = parts[0].trim().to_string();
    let parents: Vec<String> = parts[1].split_whitespace().map(str::to_string).collect();
    let author_name = parts[2].to_string();
    let author_email = parts[3].to_string();
    let author_time = parts[4].trim().parse::<i64>().unwrap_or(0);
    let committer_name = parts[5].to_string();
    let committer_email = parts[6].to_string();
    let committer_time = parts[7].trim().parse::<i64>().unwrap_or(0);
    let subject = parts[8].to_string();
    let body = parts[9].trim_end().to_string();

    // 2. Changed files (name-status)
    let status_out = run_git_allow_failure(
        repo_id,
        cwd,
        &[
            "diff-tree",
            "--no-commit-id",
            "--name-status",
            "-r",
            "--root",
            "-m",
            "--first-parent",
            "-M",
            "-z",
            hash,
        ],
        true,
    )
    .await?;
    logs.push(status_out.log_entry);

    // 3. Numstat for additions/deletions
    let numstat_out = run_git_allow_failure(
        repo_id,
        cwd,
        &[
            "diff-tree",
            "--no-commit-id",
            "--numstat",
            "-r",
            "--root",
            "-m",
            "--first-parent",
            "-M",
            "-z",
            hash,
        ],
        true,
    )
    .await?;
    logs.push(numstat_out.log_entry);

    // Parse numstat into map: path -> (add, del, is_binary)
    let mut stats_map: HashMap<String, (u32, u32, bool)> = HashMap::new();
    let num_tokens: Vec<&str> = numstat_out.stdout.split('\0').collect();
    let mut idx = 0;
    while idx < num_tokens.len() {
        let tok = num_tokens[idx];
        if tok.is_empty() {
            idx += 1;
            continue;
        }
        let fields: Vec<&str> = tok.split('\t').collect();
        if fields.len() >= 3 {
            let is_bin = fields[0] == "-" || fields[1] == "-";
            let add = fields[0].parse::<u32>().unwrap_or(0);
            let del = fields[1].parse::<u32>().unwrap_or(0);
            if fields[2].is_empty() && idx + 2 < num_tokens.len() {
                // Rename with -z: "add\tdel\t\0old\0new\0"
                let new_path = num_tokens[idx + 2].to_string();
                stats_map.insert(new_path, (add, del, is_bin));
                idx += 3;
                continue;
            } else {
                stats_map.insert(fields[2].to_string(), (add, del, is_bin));
            }
        }
        idx += 1;
    }

    // Parse -z name-status
    let mut files = Vec::new();
    let tokens: Vec<&str> = status_out.stdout.split('\0').collect();
    let mut i = 0;
    while i < tokens.len() {
        let status_raw = tokens[i];
        if status_raw.is_empty() {
            i += 1;
            continue;
        }
        let status_code = status_raw.chars().next().unwrap_or('M').to_string();
        if status_code == "R" || status_code == "C" {
            if i + 2 < tokens.len() {
                let old_path = tokens[i + 1].to_string();
                let new_path = tokens[i + 2].to_string();
                let (add, del, is_bin) = stats_map.get(&new_path).copied().unwrap_or((0, 0, false));
                files.push(CommitFileChange {
                    path: new_path,
                    old_path: Some(old_path),
                    status: status_code,
                    additions: add,
                    deletions: del,
                    is_binary: is_bin,
                });
                i += 3;
                continue;
            }
        } else if i + 1 < tokens.len() {
            let path = tokens[i + 1].to_string();
            let (add, del, is_bin) = stats_map.get(&path).copied().unwrap_or((0, 0, false));
            files.push(CommitFileChange {
                path,
                old_path: None,
                status: status_code,
                additions: add,
                deletions: del,
                is_binary: is_bin,
            });
            i += 2;
            continue;
        }
        i += 1;
    }

    Ok((
        CommitDetail {
            hash: full_hash,
            parents,
            author_name,
            author_email,
            author_time,
            committer_name,
            committer_email,
            committer_time,
            subject,
            body,
            files,
        },
        logs,
    ))
}

pub async fn load_commit_file_diff(
    repo_id: Option<&str>,
    cwd: &Path,
    hash: &str,
    path: &str,
    old_path: Option<&str>,
    context_lines: u32,
    ignore_whitespace: bool,
) -> GraftResult<(FileDiff, GitCommandLogEntry)> {
    let ctx_arg = format!("-U{context_lines}");
    let mut args: Vec<&str> = vec![
        "diff-tree",
        "-p",
        "--no-commit-id",
        "--root",
        "-m",
        "--first-parent",
        "-M",
        &ctx_arg,
    ];
    if ignore_whitespace {
        args.push("-w");
    }
    args.push(hash);
    args.push("--");
    args.push(path);
    if let Some(op) = old_path {
        if op != path {
            args.push(op);
        }
    }

    let out = run_git_allow_failure(repo_id, cwd, &args, true).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }

    let diff = parse_unified_diff(path, old_path.map(str::to_string), &out.stdout);
    Ok((diff, out.log_entry))
}

/// Fetch and syntax-highlight extra context lines `[start_line..=end_line]` (1-based) from `rev:path`.
pub async fn expand_diff_context(
    repo_id: Option<&str>,
    cwd: &Path,
    rev: &str,
    path: &str,
    start_line: u32,
    end_line: u32,
    old_line_offset: i64,
) -> GraftResult<(Vec<DiffLine>, GitCommandLogEntry)> {
    let spec = format!("{rev}:{path}");
    let out = run_git_allow_failure(repo_id, cwd, &["show", &spec], true).await?;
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

    let mut result = Vec::new();
    let s = start_line.max(1);
    let e = end_line.max(s);

    for (idx, line) in out.stdout.lines().enumerate() {
        let line_no = (idx as u32) + 1;
        if line_no > e {
            break;
        }
        let tokens = tokenize_line(ss, &mut parse, &mut scope, line);
        if line_no >= s {
            let old_no = (line_no as i64 + old_line_offset).max(1) as u32;
            result.push(DiffLine {
                kind: "context".to_string(),
                old_line: Some(old_no),
                new_line: Some(line_no),
                content: line.to_string(),
                tokens,
                word_highlights: Vec::new(),
            });
        }
    }

    Ok((result, out.log_entry))
}
