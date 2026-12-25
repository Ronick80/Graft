use crate::error::{GraftError, GraftResult};
use crate::git::askpass::AskpassEnv;
use crate::git::runner::{build_git_command, now_epoch_ms, run_git_allow_failure, GitCommandLogEntry};
use serde::Serialize;
use std::fs;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteItem {
    pub name: String,
    pub fetch_url: String,
    pub push_url: String,
}

async fn run_mutating_git(
    repo_id: Option<&str>,
    cwd: &Path,
    args: &[&str],
    askpass: Option<&AskpassEnv>,
) -> GraftResult<(String, GitCommandLogEntry)> {
    let started_at_ms = now_epoch_ms();
    let timer = Instant::now();
    let mut cmd = build_git_command(cwd, args, false);
    if let Some(ap) = askpass {
        ap.apply_to_command(&mut cmd);
    }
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

    Ok((stdout, log_entry))
}

pub async fn stage_files(
    repo_id: Option<&str>,
    cwd: &Path,
    paths: &[String],
) -> GraftResult<GitCommandLogEntry> {
    if paths.is_empty() {
        return Err(GraftError::Other("No files specified to stage".into()));
    }
    let mut args: Vec<&str> = vec!["add", "--"];
    args.extend(paths.iter().map(String::as_str));
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn stage_all(repo_id: Option<&str>, cwd: &Path) -> GraftResult<GitCommandLogEntry> {
    let (_, log) = run_mutating_git(repo_id, cwd, &["add", "-A"], None).await?;
    Ok(log)
}

pub async fn unstage_files(
    repo_id: Option<&str>,
    cwd: &Path,
    paths: &[String],
) -> GraftResult<GitCommandLogEntry> {
    if paths.is_empty() {
        return Err(GraftError::Other("No files specified to unstage".into()));
    }
    // Check if HEAD exists (unborn repo uses `git rm --cached`)
    let head_check = run_git_allow_failure(repo_id, cwd, &["rev-parse", "--verify", "HEAD"], true)
        .await?;
    let mut args: Vec<&str> = if head_check.exit_code == Some(0) {
        vec!["restore", "--staged", "--"]
    } else {
        vec!["rm", "--cached", "-f", "--"]
    };
    args.extend(paths.iter().map(String::as_str));
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn unstage_all(repo_id: Option<&str>, cwd: &Path) -> GraftResult<GitCommandLogEntry> {
    let head_check = run_git_allow_failure(repo_id, cwd, &["rev-parse", "--verify", "HEAD"], true)
        .await?;
    let args: &[&str] = if head_check.exit_code == Some(0) {
        &["reset", "HEAD", "--"]
    } else {
        &["rm", "--cached", "-r", "-f", "."]
    };
    let (_, log) = run_mutating_git(repo_id, cwd, args, None).await?;
    Ok(log)
}

pub async fn discard_files(
    repo_id: Option<&str>,
    cwd: &Path,
    tracked_paths: &[String],
    untracked_paths: &[String],
) -> GraftResult<Vec<GitCommandLogEntry>> {
    let mut logs = Vec::new();
    if !tracked_paths.is_empty() {
        let mut args: Vec<&str> = vec!["checkout", "--"];
        args.extend(tracked_paths.iter().map(String::as_str));
        let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
        logs.push(log);
    }

    // Safely remove untracked files only inside repo root
    let canonical_root = fs::canonicalize(cwd)?;
    for rel in untracked_paths {
        let target = cwd.join(rel);
        if target.exists() {
            let canonical_target = fs::canonicalize(&target)?;
            if canonical_target.starts_with(&canonical_root) {
                if canonical_target.is_dir() {
                    fs::remove_dir_all(&canonical_target)?;
                } else {
                    fs::remove_file(&canonical_target)?;
                }
            }
        }
    }
    Ok(logs)
}

pub async fn create_commit(
    repo_id: Option<&str>,
    cwd: &Path,
    message: &str,
    amend: bool,
    sign_off: bool,
    gpg_sign: bool,
) -> GraftResult<GitCommandLogEntry> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err(GraftError::Other("Commit message cannot be empty".into()));
    }
    let mut args: Vec<&str> = vec!["commit", "-m", trimmed];
    if amend {
        args.push("--amend");
    }
    if sign_off {
        args.push("--signoff");
    }
    if gpg_sign {
        args.push("-S");
    }
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn get_commit_template(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<Option<String>> {
    let out =
        run_git_allow_failure(repo_id, cwd, &["config", "--path", "commit.template"], true).await?;
    if out.exit_code != Some(0) {
        return Ok(None);
    }
    let path_str = out.stdout.trim();
    if path_str.is_empty() {
        return Ok(None);
    }
    let p = Path::new(path_str);
    if p.exists() {
        Ok(fs::read_to_string(p).ok())
    } else {
        Ok(None)
    }
}

pub async fn get_last_commit_message(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<Option<String>> {
    let out =
        run_git_allow_failure(repo_id, cwd, &["log", "-1", "--pretty=%B"], true).await?;
    if out.exit_code != Some(0) {
        return Ok(None);
    }
    Ok(Some(out.stdout.trim_end().to_string()))
}

pub async fn checkout_ref(
    repo_id: Option<&str>,
    cwd: &Path,
    target: &str,
    create_local_name: Option<&str>,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["checkout"];
    if let Some(local) = create_local_name {
        args.push("-b");
        args.push(local);
        args.push("--track");
    }
    args.push(target);
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn create_branch(
    repo_id: Option<&str>,
    cwd: &Path,
    name: &str,
    start_point: Option<&str>,
    checkout: bool,
) -> GraftResult<GitCommandLogEntry> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err(GraftError::Other("Branch name cannot be empty".into()));
    }
    let mut args: Vec<&str> = if checkout {
        vec!["checkout", "-b", clean]
    } else {
        vec!["branch", clean]
    };
    if let Some(sp) = start_point {
        let s = sp.trim();
        if !s.is_empty() {
            args.push(s);
        }
    }
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn rename_branch(
    repo_id: Option<&str>,
    cwd: &Path,
    old_name: &str,
    new_name: &str,
) -> GraftResult<GitCommandLogEntry> {
    let (_, log) =
        run_mutating_git(repo_id, cwd, &["branch", "-m", old_name, new_name.trim()], None).await?;
    Ok(log)
}

pub async fn delete_branch(
    repo_id: Option<&str>,
    cwd: &Path,
    name: &str,
    force: bool,
) -> GraftResult<GitCommandLogEntry> {
    let flag = if force { "-D" } else { "-d" };
    let (_, log) = run_mutating_git(repo_id, cwd, &["branch", flag, name], None).await?;
    Ok(log)
}

pub async fn merge_branch(
    repo_id: Option<&str>,
    cwd: &Path,
    branch_name: &str,
    no_ff: bool,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["merge"];
    if no_ff {
        args.push("--no-ff");
    }
    args.push(branch_name);
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn create_tag(
    repo_id: Option<&str>,
    cwd: &Path,
    name: &str,
    target: Option<&str>,
    message: Option<&str>,
) -> GraftResult<GitCommandLogEntry> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err(GraftError::Other("Tag name cannot be empty".into()));
    }
    let mut args: Vec<&str> = vec!["tag"];
    if let Some(msg) = message {
        if !msg.trim().is_empty() {
            args.push("-a");
            args.push(clean);
            args.push("-m");
            args.push(msg.trim());
        } else {
            args.push(clean);
        }
    } else {
        args.push(clean);
    }
    if let Some(t) = target {
        if !t.trim().is_empty() {
            args.push(t.trim());
        }
    }
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn delete_tag(
    repo_id: Option<&str>,
    cwd: &Path,
    name: &str,
) -> GraftResult<GitCommandLogEntry> {
    let (_, log) = run_mutating_git(repo_id, cwd, &["tag", "-d", name], None).await?;
    Ok(log)
}

pub async fn list_remotes(
    repo_id: Option<&str>,
    cwd: &Path,
) -> GraftResult<(Vec<RemoteItem>, GitCommandLogEntry)> {
    let out = run_git_allow_failure(repo_id, cwd, &["remote", "-v"], true).await?;
    let mut map = std::collections::BTreeMap::<String, (String, String)>::new();
    if out.exit_code == Some(0) {
        for line in out.stdout.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() >= 3 {
                let name = parts[0].to_string();
                let url = parts[1].to_string();
                let kind = parts[2];
                let entry = map.entry(name).or_insert_with(|| (String::new(), String::new()));
                if kind == "(fetch)" {
                    entry.0 = url;
                } else if kind == "(push)" {
                    entry.1 = url;
                }
            }
        }
    }
    let remotes = map
        .into_iter()
        .map(|(name, (fetch_url, push_url))| RemoteItem {
            name,
            fetch_url,
            push_url,
        })
        .collect();
    Ok((remotes, out.log_entry))
}

pub async fn add_remote(
    repo_id: Option<&str>,
    cwd: &Path,
    name: &str,
    url: &str,
    push_url: Option<&str>,
    fetch_after: bool,
    askpass: Option<&AskpassEnv>,
) -> GraftResult<Vec<GitCommandLogEntry>> {
    let clean_name = name.trim();
    let clean_url = url.trim();
    if clean_name.is_empty() || clean_url.is_empty() {
        return Err(GraftError::Other(
            "Remote name and URL are required".into(),
        ));
    }

    let mut logs = Vec::new();
    let (_, add_log) =
        run_mutating_git(repo_id, cwd, &["remote", "add", clean_name, clean_url], None).await?;
    logs.push(add_log);

    if let Some(pu) = push_url.map(str::trim).filter(|s| !s.is_empty() && *s != clean_url) {
        let (_, push_log) = run_mutating_git(
            repo_id,
            cwd,
            &["remote", "set-url", "--push", clean_name, pu],
            None,
        )
        .await?;
        logs.push(push_log);
    }

    if fetch_after {
        let fetch_log = fetch_remote(repo_id, cwd, Some(clean_name), true, askpass).await?;
        logs.push(fetch_log);
    }

    Ok(logs)
}

pub async fn update_remote(
    repo_id: Option<&str>,
    cwd: &Path,
    old_name: &str,
    new_name: &str,
    url: &str,
    push_url: Option<&str>,
) -> GraftResult<Vec<GitCommandLogEntry>> {
    let clean_old = old_name.trim();
    let clean_new = new_name.trim();
    let clean_url = url.trim();
    if clean_old.is_empty() || clean_new.is_empty() || clean_url.is_empty() {
        return Err(GraftError::Other(
            "Remote name and URL cannot be empty".into(),
        ));
    }

    let mut logs = Vec::new();
    let effective_name = if clean_old != clean_new {
        let (_, ren_log) =
            run_mutating_git(repo_id, cwd, &["remote", "rename", clean_old, clean_new], None)
                .await?;
        logs.push(ren_log);
        clean_new
    } else {
        clean_old
    };

    let (_, url_log) = run_mutating_git(
        repo_id,
        cwd,
        &["remote", "set-url", effective_name, clean_url],
        None,
    )
    .await?;
    logs.push(url_log);

    let push_key = format!("remote.{effective_name}.pushurl");
    if let Some(pu) = push_url.map(str::trim).filter(|s| !s.is_empty() && *s != clean_url) {
        let (_, pu_log) = run_mutating_git(
            repo_id,
            cwd,
            &["remote", "set-url", "--push", effective_name, pu],
            None,
        )
        .await?;
        logs.push(pu_log);
    } else {
        // Clear any previous separate pushurl so push defaults back to the fetch URL
        let _ =
            run_git_allow_failure(repo_id, cwd, &["config", "--unset-all", &push_key], false).await;
    }

    Ok(logs)
}

pub async fn remove_remote(
    repo_id: Option<&str>,
    cwd: &Path,
    name: &str,
) -> GraftResult<GitCommandLogEntry> {
    let (_, log) = run_mutating_git(repo_id, cwd, &["remote", "remove", name.trim()], None).await?;
    Ok(log)
}

pub async fn set_branch_upstream(
    repo_id: Option<&str>,
    cwd: &Path,
    branch_name: &str,
    upstream: Option<&str>,
) -> GraftResult<GitCommandLogEntry> {
    let clean_branch = branch_name.trim();
    if let Some(up) = upstream.map(str::trim).filter(|s| !s.is_empty()) {
        let flag = format!("--set-upstream-to={up}");
        let (_, log) =
            run_mutating_git(repo_id, cwd, &["branch", &flag, clean_branch], None).await?;
        Ok(log)
    } else {
        let (_, log) =
            run_mutating_git(repo_id, cwd, &["branch", "--unset-upstream", clean_branch], None)
                .await?;
        Ok(log)
    }
}

pub async fn fetch_remote(
    repo_id: Option<&str>,
    cwd: &Path,
    remote: Option<&str>,
    prune: bool,
    askpass: Option<&AskpassEnv>,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["fetch"];
    if prune {
        args.push("--prune");
    }
    if let Some(r) = remote {
        if !r.trim().is_empty() {
            args.push(r.trim());
        } else {
            args.push("--all");
        }
    } else {
        args.push("--all");
    }
    let (_, log) = run_mutating_git(repo_id, cwd, &args, askpass).await?;
    Ok(log)
}

pub async fn pull_remote(
    repo_id: Option<&str>,
    cwd: &Path,
    remote: Option<&str>,
    branch: Option<&str>,
    rebase: bool,
    askpass: Option<&AskpassEnv>,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["pull"];
    if rebase {
        args.push("--rebase");
    }
    if let Some(r) = remote {
        if !r.trim().is_empty() {
            args.push(r.trim());
            if let Some(b) = branch {
                if !b.trim().is_empty() {
                    args.push(b.trim());
                }
            }
        }
    }
    let (_, log) = run_mutating_git(repo_id, cwd, &args, askpass).await?;
    Ok(log)
}

pub async fn push_remote(
    repo_id: Option<&str>,
    cwd: &Path,
    remote: Option<&str>,
    branch: Option<&str>,
    set_upstream: bool,
    force_with_lease: bool,
    push_tags: bool,
    askpass: Option<&AskpassEnv>,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["push"];
    if set_upstream {
        args.push("-u");
    }
    if force_with_lease {
        args.push("--force-with-lease");
    }
    if push_tags {
        args.push("--tags");
    }
    if let Some(r) = remote {
        if !r.trim().is_empty() {
            args.push(r.trim());
            if let Some(b) = branch {
                if !b.trim().is_empty() {
                    args.push(b.trim());
                }
            }
        }
    }
    let (_, log) = run_mutating_git(repo_id, cwd, &args, askpass).await?;
    Ok(log)
}

pub async fn clone_repository(
    url: &str,
    destination: &Path,
    askpass: Option<&AskpassEnv>,
) -> GraftResult<GitCommandLogEntry> {
    let parent = destination
        .parent()
        .ok_or_else(|| GraftError::Other("Invalid clone destination path".into()))?;
    fs::create_dir_all(parent)?;
    let dest_str = destination.to_string_lossy().into_owned();
    let (_, log) = run_mutating_git(None, parent, &["clone", url.trim(), &dest_str], askpass).await?;
    Ok(log)
}

pub async fn init_repository(
    path: &Path,
    default_branch: Option<&str>,
) -> GraftResult<GitCommandLogEntry> {
    fs::create_dir_all(path)?;
    let mut args: Vec<&str> = vec!["init"];
    let branch_owned = default_branch
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    if let Some(ref b) = branch_owned {
        args.push("-b");
        args.push(b);
    }
    let (_, log) = run_mutating_git(None, path, &args, None).await?;
    Ok(log)
}

pub async fn cherry_pick_commit(
    repo_id: Option<&str>,
    cwd: &Path,
    hash: &str,
    no_commit: bool,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["cherry-pick"];
    if no_commit {
        args.push("--no-commit");
    }
    args.push(hash);
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn revert_commit(
    repo_id: Option<&str>,
    cwd: &Path,
    hash: &str,
    no_commit: bool,
) -> GraftResult<GitCommandLogEntry> {
    let mut args: Vec<&str> = vec!["revert"];
    if no_commit {
        args.push("--no-commit");
    } else {
        args.push("--no-edit");
    }
    args.push(hash);
    let (_, log) = run_mutating_git(repo_id, cwd, &args, None).await?;
    Ok(log)
}

pub async fn reset_to_commit(
    repo_id: Option<&str>,
    cwd: &Path,
    hash: &str,
    mode: &str, // "soft" | "mixed" | "hard"
) -> GraftResult<GitCommandLogEntry> {
    let flag = match mode {
        "soft" => "--soft",
        "mixed" => "--mixed",
        "hard" => "--hard",
        other => return Err(GraftError::Other(format!("Invalid reset mode: {other}"))),
    };
    let (_, log) = run_mutating_git(repo_id, cwd, &["reset", flag, hash], None).await?;
    Ok(log)
}
