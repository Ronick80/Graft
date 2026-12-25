use crate::error::{GraftError, GraftResult};
use crate::git::diff::{parse_unified_diff, DiffHunk};
use crate::git::runner::{build_git_command, now_epoch_ms, run_git_allow_failure, GitCommandLogEntry};
use std::collections::HashSet;
use std::path::Path;
use std::process::Stdio;
use std::time::Instant;
use tokio::io::AsyncWriteExt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatchAction {
    /// Stage hunk/lines from working tree into index (`git apply --cached`)
    Stage,
    /// Unstage hunk/lines from index back to working tree (`git apply --cached --reverse`)
    Unstage,
    /// Discard hunk/lines in working tree (`git apply --reverse`)
    Discard,
}

/// Synthesize a minimal unified diff patch for a full hunk or a selected subset of lines within a hunk.
///
/// `selected_line_indices`:
/// - `None` => apply the entire hunk.
/// - `Some(indices)` => apply only the selected `+`/`-` line indices (0-based within `hunk.lines`),
///   converting unselected deletions (for forward stage) or unselected additions (for reverse unstage/discard)
///   into context lines so `git apply` patches cleanly with exact line counts.
pub fn synthesize_hunk_patch(
    path: &str,
    old_path: Option<&str>,
    hunk: &DiffHunk,
    selected_line_indices: Option<&HashSet<usize>>,
    reverse: bool,
) -> Option<String> {
    let a_path = old_path.unwrap_or(path);
    let b_path = path;

    let mut body_lines: Vec<String> = Vec::with_capacity(hunk.lines.len());
    let mut old_count = 0u32;
    let mut new_count = 0u32;
    let mut has_change = false;

    for (idx, line) in hunk.lines.iter().enumerate() {
        let is_selected = selected_line_indices
            .map(|set| set.contains(&idx))
            .unwrap_or(true);

        match line.kind.as_str() {
            "context" => {
                body_lines.push(format!(" {}", line.content));
                old_count += 1;
                new_count += 1;
            }
            "add" => {
                if is_selected {
                    body_lines.push(format!("+{}", line.content));
                    new_count += 1;
                    has_change = true;
                } else if reverse {
                    // When reversing (unstage or discard), an unselected '+' already exists in the
                    // target snapshot (index or worktree), so keep it as context.
                    body_lines.push(format!(" {}", line.content));
                    old_count += 1;
                    new_count += 1;
                } else {
                    // Forward stage: unselected '+' does not exist in index yet -> omit it completely.
                }
            }
            "del" => {
                if is_selected {
                    body_lines.push(format!("-{}", line.content));
                    old_count += 1;
                    has_change = true;
                } else if !reverse {
                    // Forward stage: unselected '-' still exists in index -> keep it as context.
                    body_lines.push(format!(" {}", line.content));
                    old_count += 1;
                    new_count += 1;
                } else {
                    // Reverse unstage/discard: unselected '-' does not exist in target snapshot -> omit.
                }
            }
            _ => {}
        }
    }

    if !has_change {
        return None;
    }

    let mut patch = String::new();
    patch.push_str(&format!("diff --git a/{a_path} b/{b_path}\n"));
    patch.push_str(&format!("--- a/{a_path}\n"));
    patch.push_str(&format!("+++ b/{b_path}\n"));
    patch.push_str(&format!(
        "@@ -{},{} +{},{} @@\n",
        hunk.old_start, old_count, hunk.new_start, new_count
    ));
    for l in body_lines {
        patch.push_str(&l);
        patch.push('\n');
    }
    Some(patch)
}

/// Apply a synthesized unified diff patch to the index or working tree via `git apply`.
pub async fn apply_patch_text(
    repo_id: Option<&str>,
    cwd: &Path,
    patch: &str,
    action: PatchAction,
) -> GraftResult<GitCommandLogEntry> {
    let started_at_ms = now_epoch_ms();
    let timer = Instant::now();

    let mut args: Vec<&str> = vec!["apply", "--unidiff-zero", "--recount", "--whitespace=nowarn"];
    match action {
        PatchAction::Stage => {
            args.push("--cached");
        }
        PatchAction::Unstage => {
            args.push("--cached");
            args.push("--reverse");
        }
        PatchAction::Discard => {
            args.push("--reverse");
        }
    }

    let mut cmd = build_git_command(cwd, &args, false);
    cmd.stdin(Stdio::piped());
    let mut child = cmd.spawn()?;

    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(patch.as_bytes()).await?;
        stdin.shutdown().await?;
    }

    let output = child.wait_with_output().await?;
    let duration_ms = timer.elapsed().as_millis() as u64;
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let exit_code = output.status.code();
    let success = output.status.success();

    let log_entry = GitCommandLogEntry {
        id: uuid::Uuid::new_v4().to_string(),
        repo_id: repo_id.map(str::to_string),
        args: args.iter().map(|s| (*s).to_string()).collect(),
        cwd: cwd.to_string_lossy().into_owned(),
        started_at_ms,
        duration_ms,
        exit_code,
        success,
        stdout_preview: stdout.trim().to_string(),
        stderr_preview: stderr.trim().to_string(),
        user_initiated: true,
    };

    if !success {
        return Err(GraftError::Git {
            code: exit_code,
            message: if stderr.trim().is_empty() {
                "git apply failed".to_string()
            } else {
                stderr.trim().to_string()
            },
        });
    }

    Ok(log_entry)
}

/// Re-read the exact current diff for `path`, synthesize a patch for `hunk_index` (and optional
/// `line_indices`), and apply it cleanly with `git apply`.
pub async fn apply_hunk_or_lines(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    old_path: Option<&str>,
    hunk_index: usize,
    line_indices: Option<&[usize]>,
    context_lines: u32,
    action: PatchAction,
) -> GraftResult<Vec<GitCommandLogEntry>> {
    let mut logs = Vec::new();
    let ctx_arg = format!("-U{context_lines}");
    let mut diff_args: Vec<&str> = vec!["diff", &ctx_arg, "-M"];
    if action == PatchAction::Unstage {
        diff_args.push("--cached");
    }
    diff_args.push("--");
    diff_args.push(path);
    if let Some(op) = old_path {
        if op != path {
            diff_args.push(op);
        }
    }

    let diff_out = run_git_allow_failure(repo_id, cwd, &diff_args, true).await?;
    logs.push(diff_out.log_entry);
    if diff_out.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: diff_out.exit_code,
            message: diff_out.stderr.trim().to_string(),
        });
    }

    let parsed = parse_unified_diff(path, old_path.map(str::to_string), &diff_out.stdout);
    let hunk = parsed
        .hunks
        .get(hunk_index)
        .ok_or_else(|| GraftError::Other(format!("Hunk index {hunk_index} out of bounds")))?;

    let selected_set: Option<HashSet<usize>> =
        line_indices.map(|slice| slice.iter().copied().collect());
    let reverse = matches!(action, PatchAction::Unstage | PatchAction::Discard);

    let patch = synthesize_hunk_patch(path, old_path, hunk, selected_set.as_ref(), reverse)
        .ok_or_else(|| GraftError::Other("No changed lines selected to apply".into()))?;

    let apply_log = apply_patch_text(repo_id, cwd, &patch, action).await?;
    logs.push(apply_log);
    Ok(logs)
}
