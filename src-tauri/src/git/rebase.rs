use crate::error::{GraftError, GraftResult};
use crate::git::runner::{build_git_command, now_epoch_ms, run_git_allow_failure, GitCommandLogEntry};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RebaseCommitItem {
    pub hash: String,
    pub short_hash: String,
    pub subject: String,
    pub body: String,
    pub author_name: String,
    pub author_time: i64,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RebasePlanEntry {
    pub hash: String,
    /// "pick" | "reword" | "edit" | "squash" | "fixup" | "drop"
    pub action: String,
    pub subject: String,
    pub new_message: Option<String>,
}

/// Load the commits between `<base_hash>..HEAD` in chronological (oldest-first) rebase order.
pub async fn prepare_interactive_rebase(
    repo_id: Option<&str>,
    cwd: &Path,
    base_hash: &str,
) -> GraftResult<(Vec<RebaseCommitItem>, GitCommandLogEntry)> {
    let range = format!("{base_hash}..HEAD");
    let out = run_git_allow_failure(
        repo_id,
        cwd,
        &[
            "rev-list",
            "--reverse",
            "--format=%H%x00%h%x00%an%x00%at%x00%s%x00%b%x1e",
            &range,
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

    let mut items = Vec::new();
    for record in out.stdout.split('\x1e') {
        let trimmed = record.trim();
        if trimmed.is_empty() {
            continue;
        }
        // `git rev-list --format=...` prefixes each record with `commit <hash>\n`
        let payload = if let Some((_, rest)) = trimmed.split_once('\n') {
            rest
        } else {
            continue;
        };
        let parts: Vec<&str> = payload.splitn(6, '\0').collect();
        if parts.len() < 6 {
            continue;
        }
        items.push(RebaseCommitItem {
            hash: parts[0].to_string(),
            short_hash: parts[1].to_string(),
            author_name: parts[2].to_string(),
            author_time: parts[3].trim().parse::<i64>().unwrap_or(0),
            subject: parts[4].to_string(),
            body: parts[5].trim_end().to_string(),
        });
    }

    Ok((items, out.log_entry))
}

struct TempRebaseFiles {
    paths: Vec<PathBuf>,
}

impl Drop for TempRebaseFiles {
    fn drop(&mut self) {
        for p in &self.paths {
            let _ = fs::remove_file(p);
        }
    }
}

fn write_shim_script(exe: &Path, flag: &str, token: &str, kind: &str) -> GraftResult<PathBuf> {
    let dir = std::env::temp_dir();
    #[cfg(windows)]
    {
        let script = dir.join(format!("graft-{kind}-{token}.cmd"));
        let exe_str = exe.to_string_lossy();
        let content = format!("@echo off\r\n\"{exe_str}\" {flag} %*\r\n");
        fs::write(&script, content)?;
        Ok(script)
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let script = dir.join(format!("graft-{kind}-{token}.sh"));
        let exe_str = exe.to_string_lossy().replace('\'', "'\\''");
        let content = format!("#!/bin/sh\nexec '{exe_str}' {flag} \"$@\"\n");
        fs::write(&script, content)?;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o700))?;
        Ok(script)
    }
}

/// Build the git-rebase-todo content and ordered message queue for `reword`/`squash` commits.
pub fn build_rebase_todo_and_messages(entries: &[RebasePlanEntry]) -> (String, Vec<String>) {
    let mut todo = String::new();
    let mut msg_queue = Vec::new();

    for entry in entries {
        let action = match entry.action.as_str() {
            "pick" | "reword" | "edit" | "squash" | "fixup" | "drop" => entry.action.as_str(),
            _ => "pick",
        };
        let clean_subject = entry.subject.replace(['\r', '\n'], " ");
        todo.push_str(&format!("{action} {} {clean_subject}\n", entry.hash));

        if (action == "reword" || action == "squash") && entry.new_message.is_some() {
            msg_queue.push(entry.new_message.clone().unwrap_or_default());
        } else if action == "reword" {
            msg_queue.push(entry.subject.clone());
        }
    }

    (todo, msg_queue)
}

/// Execute `git rebase -i <base_hash>` using Graft's deterministic `GIT_SEQUENCE_EDITOR` and `GIT_EDITOR` shims.
pub async fn execute_interactive_rebase(
    repo_id: Option<&str>,
    cwd: &Path,
    base_hash: &str,
    entries: &[RebasePlanEntry],
    autosquash: bool,
    rebase_merges: bool,
) -> GraftResult<GitCommandLogEntry> {
    if entries.is_empty() {
        return Err(GraftError::Other("Rebase plan has no commits".into()));
    }

    let token = uuid::Uuid::new_v4().to_string();
    let tmp_dir = std::env::temp_dir();
    let todo_path = tmp_dir.join(format!("graft-rebase-todo-{token}.txt"));
    let msg_queue_path = tmp_dir.join(format!("graft-rebase-msgs-{token}.json"));

    let (todo_content, msg_queue) = build_rebase_todo_and_messages(entries);
    fs::write(&todo_path, &todo_content)?;
    fs::write(&msg_queue_path, serde_json::to_string(&msg_queue)?)?;

    let exe = std::env::current_exe()?;
    let seq_script = write_shim_script(&exe, "--graft-seq-editor", &token, "seq")?;
    let msg_script = write_shim_script(&exe, "--graft-msg-editor", &token, "msg")?;

    let _cleanup = TempRebaseFiles {
        paths: vec![
            todo_path.clone(),
            msg_queue_path.clone(),
            seq_script.clone(),
            msg_script.clone(),
        ],
    };

    let started_at_ms = now_epoch_ms();
    let timer = Instant::now();

    let mut args: Vec<&str> = vec!["rebase", "-i"];
    if autosquash {
        args.push("--autosquash");
    }
    if rebase_merges {
        args.push("--rebase-merges");
    }
    args.push(base_hash);

    let mut cmd = build_git_command(cwd, &args, false);
    cmd.env("GIT_SEQUENCE_EDITOR", &seq_script);
    cmd.env("GIT_EDITOR", &msg_script);
    cmd.env("GRAFT_REBASE_TODO_FILE", &todo_path);
    cmd.env("GRAFT_REBASE_MSG_QUEUE", &msg_queue_path);

    let output = cmd.output().await?;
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
        stdout_preview: stdout.trim().chars().take(600).collect(),
        stderr_preview: stderr.trim().chars().take(1000).collect(),
        user_initiated: true,
    };

    if !success {
        return Err(GraftError::Git {
            code: exit_code,
            message: if stderr.trim().is_empty() {
                stdout.trim().to_string()
            } else {
                stderr.trim().to_string()
            },
        });
    }

    Ok(log_entry)
}

/// Fast-path shim entrypoint called from `main()` before Tauri starts.
/// Handles `--graft-seq-editor <file>` and `--graft-msg-editor <file>`.
pub fn run_rebase_shim_if_requested() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first()?.as_str();

    if first == "--graft-seq-editor" {
        let target_file = args.get(1)?;
        let Ok(source_file) = std::env::var("GRAFT_REBASE_TODO_FILE") else {
            return Some(1);
        };
        match fs::read_to_string(&source_file).and_then(|c| fs::write(target_file, c)) {
            Ok(_) => Some(0),
            Err(_) => Some(1),
        }
    } else if first == "--graft-msg-editor" {
        let target_file = args.get(1)?;
        let Ok(queue_file) = std::env::var("GRAFT_REBASE_MSG_QUEUE") else {
            return Some(0);
        };
        if let Ok(raw) = fs::read_to_string(&queue_file) {
            if let Ok(mut queue) = serde_json::from_str::<Vec<String>>(&raw) {
                if !queue.is_empty() {
                    let next_msg = queue.remove(0);
                    let _ = fs::write(&queue_file, serde_json::to_string(&queue).unwrap_or_default());
                    if fs::write(target_file, next_msg).is_err() {
                        return Some(1);
                    }
                }
            }
        }
        Some(0)
    } else {
        None
    }
}
