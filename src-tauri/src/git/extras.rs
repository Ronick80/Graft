use crate::error::{GraftError, GraftResult};
use crate::git::runner::{run_git_allow_failure, GitCommandLogEntry};
use serde::Serialize;
use std::path::Path;

// ============================================================================
// Stashes
// ============================================================================

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StashItem {
    pub index: usize,
    pub ref_name: String,
    pub hash: String,
    pub short_hash: String,
    pub timestamp: i64,
    pub message: String,
}

pub async fn list_stashes(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<(Vec<StashItem>, GitCommandLogEntry)> {
    let out = run_git_allow_failure(
        repo_id,
        cwd,
        &["stash", "list", "--format=%gd%x00%H%x00%h%x00%at%x00%gs"],
        true,
    )
    .await?;

    let mut items = Vec::new();
    if out.exit_code == Some(0) {
        for (idx, line) in out.stdout.lines().enumerate() {
            if line.trim().is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.splitn(5, '\0').collect();
            if parts.len() < 5 {
                continue;
            }
            items.push(StashItem {
                index: idx,
                ref_name: parts[0].to_string(),
                hash: parts[1].to_string(),
                short_hash: parts[2].to_string(),
                timestamp: parts[3].trim().parse::<i64>().unwrap_or(0),
                message: parts[4].to_string(),
            });
        }
    }
    Ok((items, out.log_entry))
}

pub async fn create_stash(
    repo_id: Option<&str>,
    cwd: &Path,
    message: Option<&str>,
    include_untracked: bool,
    keep_index: bool,
    paths: Option<&[String]>,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["stash", "push"];
    if include_untracked {
        args.push("--include-untracked");
    }
    if keep_index {
        args.push("--keep-index");
    }
    if let Some(msg) = message.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("-m");
        args.push(msg);
    }
    if let Some(p) = paths {
        if !p.is_empty() {
            args.push("--");
            args.extend(p.iter().map(String::as_str));
        }
    }
    let out = run_git_allow_failure(repo_id, cwd, &args, false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: if out.stderr.trim().is_empty() {
                out.stdout.trim().to_string()
            } else {
                out.stderr.trim().to_string()
            },
        });
    }
    Ok(out.log_entry)
}

pub async fn apply_stash(
    repo_id: Option<&str>,
    cwd: &Path,
    ref_name: &str,
    pop: bool,
) -> GraftResult<GitCommandLogEntry> {
    let sub = if pop { "pop" } else { "apply" };
    let out = run_git_allow_failure(repo_id, cwd, &["stash", sub, ref_name], false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: if out.stderr.trim().is_empty() {
                out.stdout.trim().to_string()
            } else {
                out.stderr.trim().to_string()
            },
        });
    }
    Ok(out.log_entry)
}

pub async fn drop_stash(
    repo_id: Option<&str>,
    cwd: &Path,
    ref_name: &str,
) -> GraftResult<GitCommandLogEntry> {
    let out = run_git_allow_failure(repo_id, cwd, &["stash", "drop", ref_name], false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }
    Ok(out.log_entry)
}

pub async fn branch_from_stash(
    repo_id: Option<&str>,
    cwd: &Path,
    branch_name: &str,
    ref_name: &str,
) -> GraftResult<GitCommandLogEntry> {
    let clean = branch_name.trim();
    if clean.is_empty() {
        return Err(GraftError::Other("Branch name cannot be empty".into()));
    }
    let out =
        run_git_allow_failure(repo_id, cwd, &["stash", "branch", clean, ref_name], false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }
    Ok(out.log_entry)
}

// ============================================================================
// Worktrees
// ============================================================================

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorktreeItem {
    pub path: String,
    pub head: String,
    pub branch: Option<String>,
    pub is_bare: bool,
    pub is_detached: bool,
    pub is_locked: bool,
    pub prunable: bool,
    pub is_main: bool,
}

pub async fn list_worktrees(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<(Vec<WorktreeItem>, GitCommandLogEntry)> {
    let out = run_git_allow_failure(repo_id, cwd, &["worktree", "list", "--porcelain"], true)
        .await?;

    let mut items = Vec::new();
    if out.exit_code == Some(0) {
        let mut current: Option<WorktreeItem> = None;
        for line in out.stdout.lines() {
            if line.trim().is_empty() {
                if let Some(wt) = current.take() {
                    items.push(wt);
                }
                continue;
            }
            if let Some(path) = line.strip_prefix("worktree ") {
                if let Some(wt) = current.take() {
                    items.push(wt);
                }
                current = Some(WorktreeItem {
                    path: path.trim().to_string(),
                    head: String::new(),
                    branch: None,
                    is_bare: false,
                    is_detached: false,
                    is_locked: false,
                    prunable: false,
                    is_main: items.is_empty(),
                });
            } else if let Some(ref mut wt) = current {
                if let Some(h) = line.strip_prefix("HEAD ") {
                    wt.head = h.trim().to_string();
                } else if let Some(b) = line.strip_prefix("branch ") {
                    let clean = b.trim().strip_prefix("refs/heads/").unwrap_or(b.trim());
                    wt.branch = Some(clean.to_string());
                } else if line == "bare" {
                    wt.is_bare = true;
                } else if line == "detached" {
                    wt.is_detached = true;
                } else if line.starts_with("locked") {
                    wt.is_locked = true;
                } else if line.starts_with("prunable") {
                    wt.prunable = true;
                }
            }
        }
        if let Some(wt) = current.take() {
            items.push(wt);
        }
    }

    Ok((items, out.log_entry))
}

pub async fn add_worktree(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    branch: &str,
    create_new_branch: bool,
    start_point: Option<&str>,
) -> GraftResult<GitCommandLogEntry> {
    let clean_path = path.trim();
    let clean_branch = branch.trim();
    if clean_path.is_empty() {
        return Err(GraftError::Other("Worktree path cannot be empty".into()));
    }
    let mut args: Vec<&str> = vec!["worktree", "add"];
    if create_new_branch {
        if clean_branch.is_empty() {
            return Err(GraftError::Other("New branch name cannot be empty".into()));
        }
        args.push("-b");
        args.push(clean_branch);
        args.push(clean_path);
        if let Some(sp) = start_point.map(str::trim).filter(|s| !s.is_empty()) {
            args.push(sp);
        }
    } else {
        args.push(clean_path);
        if !clean_branch.is_empty() {
            args.push(clean_branch);
        }
    }
    let out = run_git_allow_failure(repo_id, cwd, &args, false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }
    Ok(out.log_entry)
}

pub async fn remove_worktree(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    force: bool,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["worktree", "remove"];
    if force {
        args.push("--force");
    }
    args.push(path);
    let out = run_git_allow_failure(repo_id, cwd, &args, false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }
    Ok(out.log_entry)
}

pub async fn prune_worktrees(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<GitCommandLogEntry> {
    let out = run_git_allow_failure(repo_id, cwd, &["worktree", "prune"], false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }
    Ok(out.log_entry)
}

// ============================================================================
// Submodules
// ============================================================================

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SubmoduleItem {
    pub path: String,
    pub abs_path: String,
    pub hash: String,
    pub describe: Option<String>,
    /// "clean" | "uninitialized" | "modified" | "conflict"
    pub status: String,
}

pub async fn list_submodules(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<(Vec<SubmoduleItem>, GitCommandLogEntry)> {
    let out =
        run_git_allow_failure(repo_id, cwd, &["submodule", "status", "--recursive"], true).await?;

    let mut items = Vec::new();
    if out.exit_code == Some(0) {
        for line in out.stdout.lines() {
            if line.len() < 42 {
                continue;
            }
            let prefix = line.chars().next().unwrap_or(' ');
            let status = match prefix {
                '-' => "uninitialized",
                '+' => "modified",
                'U' => "conflict",
                _ => "clean",
            };
            let rest = &line[1..];
            let mut parts = rest.splitn(3, ' ');
            let hash = parts.next().unwrap_or("").trim().to_string();
            let path = parts.next().unwrap_or("").trim().to_string();
            let describe = parts
                .next()
                .map(|s| s.trim().trim_start_matches('(').trim_end_matches(')').to_string())
                .filter(|s| !s.is_empty());

            if !path.is_empty() {
                let abs_path = cwd.join(&path).to_string_lossy().into_owned();
                items.push(SubmoduleItem {
                    path,
                    abs_path,
                    hash,
                    describe,
                    status: status.to_string(),
                });
            }
        }
    }

    Ok((items, out.log_entry))
}

pub async fn submodule_update(
    repo_id: Option<&str>,
    cwd: &Path,
    path: Option<&str>,
    init: bool,
    recursive: bool,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["submodule", "update"];
    if init {
        args.push("--init");
    }
    if recursive {
        args.push("--recursive");
    }
    if let Some(p) = path.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--");
        args.push(p);
    }
    let out = run_git_allow_failure(repo_id, cwd, &args, false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }
    Ok(out.log_entry)
}

pub async fn submodule_sync(
    repo_id: Option<&str>,
    cwd: &Path,
    path: Option<&str>,
    recursive: bool,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["submodule", "sync"];
    if recursive {
        args.push("--recursive");
    }
    if let Some(p) = path.map(str::trim).filter(|s| !s.is_empty()) {
        args.push("--");
        args.push(p);
    }
    let out = run_git_allow_failure(repo_id, cwd, &args, false).await?;
    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }
    Ok(out.log_entry)
}
