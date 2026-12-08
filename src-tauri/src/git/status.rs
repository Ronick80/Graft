use crate::error::{GraftError, GraftResult};
use crate::git::diff::{
    find_syntax_for_path, parse_unified_diff, syntax_set, tokenize_line, DiffHunk, DiffLine,
    FileDiff,
};
use crate::git::runner::{run_git_allow_failure, GitCommandLogEntry};
use serde::Serialize;
use std::fs;
use std::path::Path;
use syntect::parsing::{ParseState, ScopeStack};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkingFileEntry {
    pub path: String,
    pub old_path: Option<String>,
    /// Index status char ('.' when unstaged-only, '?' for untracked, 'U' for conflict)
    pub index_status: String,
    /// Worktree status char ('.' when staged-only, '?' for untracked, 'U' for conflict)
    pub worktree_status: String,
    pub staged: bool,
    pub unstaged: bool,
    pub untracked: bool,
    pub conflicted: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoOperationState {
    /// "none" | "merge" | "rebase" | "cherry-pick" | "revert"
    pub kind: String,
    pub step: Option<u32>,
    pub total: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkingTreeStatus {
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub ahead: u32,
    pub behind: u32,
    pub staged: Vec<WorkingFileEntry>,
    pub unstaged: Vec<WorkingFileEntry>,
    pub conflicted: Vec<WorkingFileEntry>,
    pub operation: RepoOperationState,
}

pub fn detect_repo_operation(git_dir: &Path) -> RepoOperationState {
    let rebase_merge = git_dir.join("rebase-merge");
    if rebase_merge.is_dir() {
        let step = fs::read_to_string(rebase_merge.join("msgnum"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        let total = fs::read_to_string(rebase_merge.join("end"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        return RepoOperationState {
            kind: "rebase".to_string(),
            step,
            total,
        };
    }

    let rebase_apply = git_dir.join("rebase-apply");
    if rebase_apply.is_dir() {
        let step = fs::read_to_string(rebase_apply.join("next"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        let total = fs::read_to_string(rebase_apply.join("last"))
            .ok()
            .and_then(|s| s.trim().parse::<u32>().ok());
        return RepoOperationState {
            kind: "rebase".to_string(),
            step,
            total,
        };
    }

    if git_dir.join("MERGE_HEAD").exists() {
        return RepoOperationState {
            kind: "merge".to_string(),
            step: None,
            total: None,
        };
    }
    if git_dir.join("CHERRY_PICK_HEAD").exists() {
        return RepoOperationState {
            kind: "cherry-pick".to_string(),
            step: None,
            total: None,
        };
    }
    if git_dir.join("REVERT_HEAD").exists() {
        return RepoOperationState {
            kind: "revert".to_string(),
            step: None,
            total: None,
        };
    }

    RepoOperationState {
        kind: "none".to_string(),
        step: None,
        total: None,
    }
}

pub async fn load_working_tree_status(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<(WorkingTreeStatus, Vec<GitCommandLogEntry>)> {
    let mut logs = Vec::new();

    // Resolve actual .git dir (handles linked worktrees & submodules too)
    let git_dir_out =
        run_git_allow_failure(repo_id, cwd, &["rev-parse", "--git-dir"], true).await?;
    logs.push(git_dir_out.log_entry);
    let git_dir = if git_dir_out.exit_code == Some(0) {
        let raw = git_dir_out.stdout.trim();
        let p = Path::new(raw);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            cwd.join(p)
        }
    } else {
        cwd.join(".git")
    };
    let operation = detect_repo_operation(&git_dir);

    let out = run_git_allow_failure(
        repo_id,
        cwd,
        &["status", "--porcelain=v2", "--branch", "-uall", "-z"],
        true,
    )
    .await?;
    logs.push(out.log_entry);

    if out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out.exit_code,
            message: out.stderr.trim().to_string(),
        });
    }

    let mut branch: Option<String> = None;
    let mut upstream: Option<String> = None;
    let mut ahead = 0u32;
    let mut behind = 0u32;
    let mut staged = Vec::new();
    let mut unstaged = Vec::new();
    let mut conflicted = Vec::new();

    let records: Vec<&str> = out.stdout.split('\0').collect();
    let mut i = 0;
    while i < records.len() {
        let rec = records[i];
        if rec.is_empty() {
            i += 1;
            continue;
        }

        if let Some(rest) = rec.strip_prefix("# branch.head ") {
            let b = rest.trim();
            if b != "(detached)" {
                branch = Some(b.to_string());
            }
        } else if let Some(rest) = rec.strip_prefix("# branch.upstream ") {
            upstream = Some(rest.trim().to_string());
        } else if let Some(rest) = rec.strip_prefix("# branch.ab ") {
            for part in rest.split_whitespace() {
                if let Some(a) = part.strip_prefix('+') {
                    ahead = a.parse().unwrap_or(0);
                } else if let Some(b) = part.strip_prefix('-') {
                    behind = b.parse().unwrap_or(0);
                }
            }
        } else if let Some(rest) = rec.strip_prefix("1 ") {
            // Ordinary changed entry: `1 XY sub mH mI mW hH hI path`
            let mut parts = rest.splitn(8, ' ');
            let xy = parts.next().unwrap_or("..");
            let path = parts.nth(6).unwrap_or("").to_string();
            let mut chars = xy.chars();
            let x = chars.next().unwrap_or('.');
            let y = chars.next().unwrap_or('.');
            if !path.is_empty() {
                if x != '.' {
                    staged.push(WorkingFileEntry {
                        path: path.clone(),
                        old_path: None,
                        index_status: x.to_string(),
                        worktree_status: y.to_string(),
                        staged: true,
                        unstaged: y != '.',
                        untracked: false,
                        conflicted: false,
                    });
                }
                if y != '.' {
                    unstaged.push(WorkingFileEntry {
                        path,
                        old_path: None,
                        index_status: x.to_string(),
                        worktree_status: y.to_string(),
                        staged: x != '.',
                        unstaged: true,
                        untracked: false,
                        conflicted: false,
                    });
                }
            }
        } else if let Some(rest) = rec.strip_prefix("2 ") {
            // Rename/copy entry: `2 XY sub mH mI mW hH hI Xscore path\0origPath`
            let mut parts = rest.splitn(9, ' ');
            let xy = parts.next().unwrap_or("..");
            let path = parts.nth(7).unwrap_or("").to_string();
            let orig_path = if i + 1 < records.len() {
                i += 1;
                Some(records[i].to_string())
            } else {
                None
            };
            let mut chars = xy.chars();
            let x = chars.next().unwrap_or('.');
            let y = chars.next().unwrap_or('.');
            if !path.is_empty() {
                if x != '.' {
                    staged.push(WorkingFileEntry {
                        path: path.clone(),
                        old_path: orig_path.clone(),
                        index_status: x.to_string(),
                        worktree_status: y.to_string(),
                        staged: true,
                        unstaged: y != '.',
                        untracked: false,
                        conflicted: false,
                    });
                }
                if y != '.' {
                    unstaged.push(WorkingFileEntry {
                        path,
                        old_path: orig_path,
                        index_status: x.to_string(),
                        worktree_status: y.to_string(),
                        staged: x != '.',
                        unstaged: true,
                        untracked: false,
                        conflicted: false,
                    });
                }
            }
        } else if let Some(rest) = rec.strip_prefix("u ") {
            // Unmerged/conflicted entry: `u XY sub m1 m2 m3 mW h1 h2 h3 path`
            let mut parts = rest.splitn(10, ' ');
            let xy = parts.next().unwrap_or("UU");
            let path = parts.nth(8).unwrap_or("").to_string();
            if !path.is_empty() {
                conflicted.push(WorkingFileEntry {
                    path,
                    old_path: None,
                    index_status: xy.chars().next().unwrap_or('U').to_string(),
                    worktree_status: xy.chars().nth(1).unwrap_or('U').to_string(),
                    staged: false,
                    unstaged: true,
                    untracked: false,
                    conflicted: true,
                });
            }
        } else if let Some(path) = rec.strip_prefix("? ") {
            if !path.is_empty() {
                unstaged.push(WorkingFileEntry {
                    path: path.to_string(),
                    old_path: None,
                    index_status: "?".to_string(),
                    worktree_status: "?".to_string(),
                    staged: false,
                    unstaged: true,
                    untracked: true,
                    conflicted: false,
                });
            }
        }

        i += 1;
    }

    Ok((
        WorkingTreeStatus {
            branch,
            upstream,
            ahead,
            behind,
            staged,
            unstaged,
            conflicted,
            operation,
        },
        logs,
    ))
}

/// Load a syntax-highlighted working-tree diff (staged, unstaged, or synthetic untracked preview).
pub async fn load_working_file_diff(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    old_path: Option<&str>,
    staged: bool,
    untracked: bool,
    context_lines: u32,
    ignore_whitespace: bool,
) -> GraftResult<(FileDiff, Option<GitCommandLogEntry>)> {
    if untracked && !staged {
        let full_path = cwd.join(path);
        let bytes = fs::read(&full_path)?;
        let is_binary = bytes.iter().take(8192).any(|&b| b == 0);
        if is_binary {
            return Ok((
                FileDiff {
                    path: path.to_string(),
                    old_path: None,
                    is_binary: true,
                    language: "Binary".to_string(),
                    total_additions: 0,
                    total_deletions: 0,
                    hunks: Vec::new(),
                },
                None,
            ));
        }

        let content = String::from_utf8_lossy(&bytes);
        let ss = syntax_set();
        let syntax = find_syntax_for_path(ss, path);
        let mut parse = ParseState::new(syntax);
        let mut scope = ScopeStack::new();
        let mut lines = Vec::new();

        for (idx, line) in content.lines().enumerate() {
            let tokens = tokenize_line(ss, &mut parse, &mut scope, line);
            lines.push(DiffLine {
                kind: "add".to_string(),
                old_line: None,
                new_line: Some((idx as u32) + 1),
                content: line.to_string(),
                tokens,
                word_highlights: Vec::new(),
            });
        }
        let count = lines.len() as u32;
        let hunks = if count > 0 {
            vec![DiffHunk {
                header: format!("@@ -0,0 +1,{count} @@ (untracked file)"),
                old_start: 0,
                old_count: 0,
                new_start: 1,
                new_count: count,
                lines,
            }]
        } else {
            Vec::new()
        };

        return Ok((
            FileDiff {
                path: path.to_string(),
                old_path: None,
                is_binary: false,
                language: syntax.name.clone(),
                total_additions: count,
                total_deletions: 0,
                hunks,
            },
            None,
        ));
    }

    let ctx_arg = format!("-U{context_lines}");
    let mut args: Vec<&str> = vec!["diff", &ctx_arg, "-M"];
    if staged {
        args.push("--cached");
    }
    if ignore_whitespace {
        args.push("-w");
    }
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
    Ok((diff, Some(out.log_entry)))
}
