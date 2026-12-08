use crate::error::{GraftError, GraftResult};
use crate::git::runner::{run_git_allow_failure, GitCommandLogEntry};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoInfo {
    pub id: String,
    pub path: String,
    pub name: String,
    pub head_ref: Option<String>,
    pub head_hash: Option<String>,
    pub is_detached: bool,
    pub is_bare: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RefItem {
    pub full_name: String,
    pub short_name: String,
    pub kind: String, // "local" | "remote" | "tag"
    pub target_hash: String,
    pub is_head: bool,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub remote: Option<String>,
    pub commit_time: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoRefs {
    pub head_ref: Option<String>,
    pub head_hash: Option<String>,
    pub is_detached: bool,
    pub local_branches: Vec<RefItem>,
    pub remote_branches: Vec<RefItem>,
    pub tags: Vec<RefItem>,
}

/// Resolve and validate a Git repository root directory from any path inside it.
pub async fn resolve_repo_root(path: &Path) -> GraftResult<(PathBuf, bool, GitCommandLogEntry)> {
    if !path.exists() {
        return Err(GraftError::InvalidRepo(format!(
            "Path does not exist: {}",
            path.display()
        )));
    }
    let out = run_git_allow_failure(
        None,
        path,
        &["rev-parse", "--show-toplevel", "--is-bare-repository"],
        true,
    )
    .await?;

    if out.exit_code != Some(0) {
        return Err(GraftError::InvalidRepo(path.to_string_lossy().into_owned()));
    }

    let lines: Vec<&str> = out.stdout.lines().collect();
    if lines.len() < 2 {
        return Err(GraftError::InvalidRepo(path.to_string_lossy().into_owned()));
    }
    let is_bare = lines[1].trim() == "true";
    let root = if is_bare {
        path.to_path_buf()
    } else {
        PathBuf::from(lines[0].trim())
    };
    Ok((root, is_bare, out.log_entry))
}

fn parse_track_counts(track: &str) -> (u32, u32) {
    let mut ahead = 0u32;
    let mut behind = 0u32;
    let trimmed = track.trim().trim_start_matches('[').trim_end_matches(']');
    for part in trimmed.split(',') {
        let p = part.trim();
        if let Some(rest) = p.strip_prefix("ahead ") {
            if let Ok(n) = rest.trim().parse::<u32>() {
                ahead = n;
            }
        } else if let Some(rest) = p.strip_prefix("behind ") {
            if let Ok(n) = rest.trim().parse::<u32>() {
                behind = n;
            }
        }
    }
    (ahead, behind)
}

pub async fn load_refs(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<(RepoRefs, Vec<GitCommandLogEntry>)> {
    let mut logs = Vec::new();

    // 1. Determine HEAD
    let head_out = run_git_allow_failure(
        repo_id,
        cwd,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
        true,
    )
    .await?;
    logs.push(head_out.log_entry);

    let head_ref = if head_out.exit_code == Some(0) {
        let s = head_out.stdout.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    } else {
        None
    };

    let hash_out = run_git_allow_failure(repo_id, cwd, &["rev-parse", "--verify", "HEAD"], true)
        .await?;
    logs.push(hash_out.log_entry);
    let head_hash = if hash_out.exit_code == Some(0) {
        let s = hash_out.stdout.trim();
        if s.is_empty() {
            None
        } else {
            Some(s.to_string())
        }
    } else {
        None
    };

    let is_detached = head_ref.is_none() && head_hash.is_some();

    // 2. Enumerate branches & tags in one fast `git for-each-ref` call
    let format = "%(refname)%00%(refname:short)%00%(objectname)%00%(*objectname)%00%(HEAD)%00%(upstream:short)%00%(upstream:track)%00%(committerdate:unix)";
    let refs_out = run_git_allow_failure(
        repo_id,
        cwd,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            &format!("--format={format}"),
            "refs/heads",
            "refs/remotes",
            "refs/tags",
        ],
        true,
    )
    .await?;
    logs.push(refs_out.log_entry);

    let mut local_branches = Vec::new();
    let mut remote_branches = Vec::new();
    let mut tags = Vec::new();

    if refs_out.exit_code == Some(0) {
        for line in refs_out.stdout.lines() {
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split('\0').collect();
            if parts.len() < 8 {
                continue;
            }
            let full_name = parts[0];
            let short_name = parts[1];
            let obj_hash = parts[2];
            let peeled_hash = parts[3];
            let head_marker = parts[4];
            let upstream_raw = parts[5];
            let track_raw = parts[6];
            let commit_time = parts[7].trim().parse::<i64>().unwrap_or(0);

            // Skip symbolic remote HEAD pointers like origin/HEAD
            if full_name.starts_with("refs/remotes/") && full_name.ends_with("/HEAD") {
                continue;
            }

            let target_hash = if !peeled_hash.is_empty() {
                peeled_hash.to_string()
            } else {
                obj_hash.to_string()
            };

            let (ahead, behind) = parse_track_counts(track_raw);
            let upstream = if upstream_raw.is_empty() {
                None
            } else {
                Some(upstream_raw.to_string())
            };

            if full_name.starts_with("refs/heads/") {
                local_branches.push(RefItem {
                    full_name: full_name.to_string(),
                    short_name: short_name.to_string(),
                    kind: "local".to_string(),
                    target_hash,
                    is_head: head_marker == "*",
                    upstream,
                    ahead,
                    behind,
                    remote: None,
                    commit_time,
                });
            } else if full_name.starts_with("refs/remotes/") {
                let remote = short_name.split('/').next().map(str::to_string);
                remote_branches.push(RefItem {
                    full_name: full_name.to_string(),
                    short_name: short_name.to_string(),
                    kind: "remote".to_string(),
                    target_hash,
                    is_head: false,
                    upstream: None,
                    ahead: 0,
                    behind: 0,
                    remote,
                    commit_time,
                });
            } else if full_name.starts_with("refs/tags/") {
                tags.push(RefItem {
                    full_name: full_name.to_string(),
                    short_name: short_name.to_string(),
                    kind: "tag".to_string(),
                    target_hash,
                    is_head: false,
                    upstream: None,
                    ahead: 0,
                    behind: 0,
                    remote: None,
                    commit_time,
                });
            }
        }
    }

    Ok((
        RepoRefs {
            head_ref,
            head_hash,
            is_detached,
            local_branches,
            remote_branches,
            tags,
        },
        logs,
    ))
}
