use crate::error::{GraftError, GraftResult};
use serde::Serialize;
use std::path::Path;
use std::process::Stdio;
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::process::Command;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GitCommandLogEntry {
    pub id: String,
    pub repo_id: Option<String>,
    pub args: Vec<String>,
    pub cwd: String,
    pub started_at_ms: u64,
    pub duration_ms: u64,
    pub exit_code: Option<i32>,
    pub success: bool,
    pub stdout_preview: String,
    pub stderr_preview: String,
    pub user_initiated: bool,
}

#[derive(Debug, Clone)]
pub struct GitOutput {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub log_entry: GitCommandLogEntry,
}

pub fn build_git_command(cwd: &Path, args: &[&str], read_only: bool) -> Command {
    let mut cmd = Command::new("git");
    cmd.current_dir(cwd);
    // Avoid color codes & interactive pager in machine-parsed commands
    cmd.arg("-c").arg("color.ui=never");
    cmd.arg("-c").arg("core.quotepath=false");
    if read_only {
        cmd.arg("--no-optional-locks");
    }
    cmd.args(args);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    cmd.env("GIT_TERMINAL_PROMPT", "0");
    cmd.env("LC_ALL", "C");

    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd
}

fn truncate_preview(text: &str, max_chars: usize) -> String {
    if text.len() <= max_chars {
        return text.trim_end().to_string();
    }
    let mut end = max_chars;
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}… (truncated)", text[..end].trim_end())
}

pub fn now_epoch_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub async fn run_git(
    repo_id: Option<&str>,
    cwd: &Path,
    args: &[&str],
    read_only: bool,
) -> GraftResult<GitOutput> {
    let started_at_ms = now_epoch_ms();
    let timer = Instant::now();
    let mut cmd = build_git_command(cwd, args, read_only);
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
        stdout_preview: truncate_preview(&stdout, 600),
        stderr_preview: truncate_preview(&stderr, 1000),
        user_initiated: false,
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

    Ok(GitOutput {
        stdout,
        stderr,
        exit_code,
        log_entry,
    })
}

/// Like `run_git`, but never returns Err on non-zero exit code; caller inspects `exit_code`.
pub async fn run_git_allow_failure(
    repo_id: Option<&str>,
    cwd: &Path,
    args: &[&str],
    read_only: bool,
) -> GraftResult<GitOutput> {
    let started_at_ms = now_epoch_ms();
    let timer = Instant::now();
    let mut cmd = build_git_command(cwd, args, read_only);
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
        stdout_preview: truncate_preview(&stdout, 600),
        stderr_preview: truncate_preview(&stderr, 1000),
        user_initiated: false,
    };

    Ok(GitOutput {
        stdout,
        stderr,
        exit_code,
        log_entry,
    })
}
