use crate::error::{GraftError, GraftResult};
use crate::git::runner::{build_git_command, now_epoch_ms, run_git_allow_failure, GitCommandLogEntry};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalToolPreset {
    pub id: String,
    pub name: String,
    pub detected_path: Option<String>,
    pub diff_cmd: String,
    pub merge_cmd: String,
    pub supports_diff: bool,
    pub supports_merge: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExternalToolsStatus {
    pub git_diff_tool: Option<String>,
    pub git_merge_tool: Option<String>,
    pub presets: Vec<ExternalToolPreset>,
}

fn find_binary(names: &[&str], extra_paths: &[&str]) -> Option<PathBuf> {
    if let Some(path_var) = std::env::var_os("PATH") {
        for dir in std::env::split_paths(&path_var) {
            for name in names {
                let candidate = dir.join(name);
                if candidate.is_file() {
                    return Some(candidate);
                }
            }
        }
    }
    for p in extra_paths {
        let pb = PathBuf::from(p);
        if pb.is_file() {
            return Some(pb);
        }
    }
    None
}

pub fn detect_tool_presets() -> Vec<ExternalToolPreset> {
    #[cfg(windows)]
    let local_app = std::env::var("LOCALAPPDATA").unwrap_or_default();

    #[cfg(windows)]
    let vscode_extra = format!(r"{local_app}\Programs\Microsoft VS Code\bin\code.cmd");
    #[cfg(not(windows))]
    let vscode_extra = String::new();

    let vscode_path = find_binary(
        &["code.cmd", "code.exe", "code"],
        &[
            vscode_extra.as_str(),
            r"C:\Program Files\Microsoft VS Code\bin\code.cmd",
            "/usr/bin/code",
        ],
    );
    let bc_path = find_binary(
        &["BComp.exe", "bcompare"],
        &[
            r"C:\Program Files\Beyond Compare 5\BComp.exe",
            r"C:\Program Files\Beyond Compare 4\BComp.exe",
            "/usr/bin/bcompare",
        ],
    );
    let kdiff3_path = find_binary(
        &["kdiff3.exe", "kdiff3"],
        &[r"C:\Program Files\KDiff3\kdiff3.exe", "/usr/bin/kdiff3"],
    );
    let winmerge_path = find_binary(
        &["WinMergeU.exe", "winmergeu"],
        &[
            r"C:\Program Files\WinMerge\WinMergeU.exe",
            r"C:\Program Files (x86)\WinMerge\WinMergeU.exe",
        ],
    );
    let meld_path = find_binary(
        &["Meld.exe", "meld"],
        &[r"C:\Program Files\Meld\Meld.exe", "/usr/bin/meld"],
    );
    let p4merge_path = find_binary(
        &["p4merge.exe", "p4merge"],
        &[r"C:\Program Files\Perforce\p4merge.exe", "/usr/bin/p4merge"],
    );
    let smerge_path = find_binary(
        &["smerge.exe", "smerge"],
        &[r"C:\Program Files\Sublime Merge\smerge.exe", "/usr/bin/smerge"],
    );

    let quote_or = |path: &Option<PathBuf>, fallback: &str| -> String {
        match path {
            Some(p) => format!("\"{}\"", p.to_string_lossy().replace('\\', "/")),
            None => fallback.to_string(),
        }
    };

    vec![
        ExternalToolPreset {
            id: "vscode".into(),
            name: "Visual Studio Code".into(),
            detected_path: vscode_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            diff_cmd: format!("{} --wait --diff \"$LOCAL\" \"$REMOTE\"", quote_or(&vscode_path, "code")),
            merge_cmd: format!("{} --wait --merge \"$REMOTE\" \"$LOCAL\" \"$BASE\" \"$MERGED\"", quote_or(&vscode_path, "code")),
            supports_diff: true,
            supports_merge: true,
        },
        ExternalToolPreset {
            id: "bc".into(),
            name: "Beyond Compare".into(),
            detected_path: bc_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            diff_cmd: format!("{} \"$LOCAL\" \"$REMOTE\"", quote_or(&bc_path, "bcompare")),
            merge_cmd: format!("{} \"$LOCAL\" \"$REMOTE\" \"$BASE\" \"$MERGED\"", quote_or(&bc_path, "bcompare")),
            supports_diff: true,
            supports_merge: true,
        },
        ExternalToolPreset {
            id: "kdiff3".into(),
            name: "KDiff3".into(),
            detected_path: kdiff3_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            diff_cmd: format!("{} \"$LOCAL\" \"$REMOTE\"", quote_or(&kdiff3_path, "kdiff3")),
            merge_cmd: format!("{} \"$BASE\" \"$LOCAL\" \"$REMOTE\" -o \"$MERGED\"", quote_or(&kdiff3_path, "kdiff3")),
            supports_diff: true,
            supports_merge: true,
        },
        ExternalToolPreset {
            id: "winmerge".into(),
            name: "WinMerge".into(),
            detected_path: winmerge_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            diff_cmd: format!("{} -e -u \"$LOCAL\" \"$REMOTE\"", quote_or(&winmerge_path, "WinMergeU.exe")),
            merge_cmd: format!("{} -e -u -wl -wr \"$LOCAL\" \"$BASE\" \"$REMOTE\" -o \"$MERGED\"", quote_or(&winmerge_path, "WinMergeU.exe")),
            supports_diff: true,
            supports_merge: true,
        },
        ExternalToolPreset {
            id: "meld".into(),
            name: "Meld".into(),
            detected_path: meld_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            diff_cmd: format!("{} \"$LOCAL\" \"$REMOTE\"", quote_or(&meld_path, "meld")),
            merge_cmd: format!("{} \"$LOCAL\" \"$BASE\" \"$REMOTE\" --output \"$MERGED\"", quote_or(&meld_path, "meld")),
            supports_diff: true,
            supports_merge: true,
        },
        ExternalToolPreset {
            id: "p4merge".into(),
            name: "P4Merge".into(),
            detected_path: p4merge_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            diff_cmd: format!("{} \"$LOCAL\" \"$REMOTE\"", quote_or(&p4merge_path, "p4merge")),
            merge_cmd: format!("{} \"$BASE\" \"$LOCAL\" \"$REMOTE\" \"$MERGED\"", quote_or(&p4merge_path, "p4merge")),
            supports_diff: true,
            supports_merge: true,
        },
        ExternalToolPreset {
            id: "smerge".into(),
            name: "Sublime Merge".into(),
            detected_path: smerge_path.as_ref().map(|p| p.to_string_lossy().into_owned()),
            diff_cmd: format!("{} mergetool \"$LOCAL\" \"$REMOTE\"", quote_or(&smerge_path, "smerge")),
            merge_cmd: format!("{} mergetool \"$BASE\" \"$LOCAL\" \"$REMOTE\" -o \"$MERGED\"", quote_or(&smerge_path, "smerge")),
            supports_diff: true,
            supports_merge: true,
        },
    ]
}

pub async fn get_external_tools_status(cwd: Option<&Path>) -> GraftResult<ExternalToolsStatus> {
    let dir = cwd
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    let diff_out = run_git_allow_failure(None, &dir, &["config", "--get", "diff.tool"], true).await?;
    let merge_out =
        run_git_allow_failure(None, &dir, &["config", "--get", "merge.tool"], true).await?;

    let git_diff_tool = if diff_out.exit_code == Some(0) && !diff_out.stdout.trim().is_empty() {
        Some(diff_out.stdout.trim().to_string())
    } else {
        None
    };
    let git_merge_tool = if merge_out.exit_code == Some(0) && !merge_out.stdout.trim().is_empty() {
        Some(merge_out.stdout.trim().to_string())
    } else {
        None
    };

    Ok(ExternalToolsStatus {
        git_diff_tool,
        git_merge_tool,
        presets: detect_tool_presets(),
    })
}

pub async fn write_git_tool_config(
    cwd: Option<&Path>,
    global: bool,
    kind: &str, // "diff" | "merge"
    tool_id: &str,
    custom_cmd: Option<&str>,
) -> GraftResult<()> {
    let dir = cwd
        .map(Path::to_path_buf)
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let scope_flag = if global { "--global" } else { "--local" };
    let presets = detect_tool_presets();

    let (tool_key, cmd_key, cmd_value) = if kind == "diff" {
        let preset_cmd = presets
            .iter()
            .find(|p| p.id == tool_id)
            .map(|p| p.diff_cmd.clone());
        let cmd = custom_cmd
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(preset_cmd);
        ("diff.tool", format!("difftool.{tool_id}.cmd"), cmd)
    } else {
        let preset_cmd = presets
            .iter()
            .find(|p| p.id == tool_id)
            .map(|p| p.merge_cmd.clone());
        let cmd = custom_cmd
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .or(preset_cmd);
        ("merge.tool", format!("mergetool.{tool_id}.cmd"), cmd)
    };

    let out1 = run_git_allow_failure(None, &dir, &["config", scope_flag, tool_key, tool_id], false)
        .await?;
    if out1.exit_code != Some(0) {
        return Err(GraftError::Git {
            code: out1.exit_code,
            message: out1.stderr.trim().to_string(),
        });
    }

    if let Some(cmd) = cmd_value {
        let out2 =
            run_git_allow_failure(None, &dir, &["config", scope_flag, &cmd_key, &cmd], false)
                .await?;
        if out2.exit_code != Some(0) {
            return Err(GraftError::Git {
                code: out2.exit_code,
                message: out2.stderr.trim().to_string(),
            });
        }
    }

    Ok(())
}

/// Spawn `git difftool` cleanly in the background so external GUI diff tools never block Graft.
pub fn launch_external_diff(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    mode: &str, // "worktree" | "staged" | "commit"
    commit_hash: Option<&str>,
    tool_override: Option<&str>,
    custom_cmd: Option<&str>,
) -> GraftResult<GitCommandLogEntry> {
    let presets = detect_tool_presets();
    let mut args: Vec<String> = Vec::new();

    if let Some(tool) = tool_override.map(str::trim).filter(|s| !s.is_empty()) {
        if tool == "custom" {
            if let Some(cmd) = custom_cmd.map(str::trim).filter(|s| !s.is_empty()) {
                args.push("-c".into());
                args.push(format!("difftool.graft-custom.cmd={cmd}"));
                args.push("difftool".into());
                args.push("-y".into());
                args.push("--tool=graft-custom".into());
            } else {
                return Err(GraftError::Other(
                    "Custom diff tool selected, but no custom diff command is configured.".into(),
                ));
            }
        } else {
            if let Some(preset) = presets.iter().find(|p| p.id == tool) {
                args.push("-c".into());
                args.push(format!("difftool.{tool}.cmd={}", preset.diff_cmd));
            }
            args.push("difftool".into());
            args.push("-y".into());
            args.push(format!("--tool={tool}"));
        }
    } else {
        args.push("difftool".into());
        args.push("-y".into());
    }

    match mode {
        "staged" => args.push("--cached".into()),
        "commit" => {
            if let Some(hash) = commit_hash {
                args.push(format!("{hash}~1"));
                args.push(hash.to_string());
            }
        }
        _ => {}
    }
    args.push("--".into());
    args.push(path.to_string());

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut cmd = build_git_command(cwd, &arg_refs, true);
    let mut child = cmd.spawn()?;

    // Reap child asynchronously without blocking IPC caller
    tokio::spawn(async move {
        let _ = child.wait().await;
    });

    Ok(GitCommandLogEntry {
        id: uuid::Uuid::new_v4().to_string(),
        repo_id: repo_id.map(str::to_string),
        args,
        cwd: cwd.to_string_lossy().into_owned(),
        started_at_ms: now_epoch_ms(),
        duration_ms: 0,
        exit_code: Some(0),
        success: true,
        stdout_preview: "Launched external diff tool".into(),
        stderr_preview: String::new(),
        user_initiated: true,
    })
}

/// Spawn `git mergetool` cleanly in the background for a conflicted file.
pub fn launch_external_merge(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    tool_override: Option<&str>,
    custom_cmd: Option<&str>,
) -> GraftResult<GitCommandLogEntry> {
    let presets = detect_tool_presets();
    let mut args: Vec<String> = Vec::new();

    if let Some(tool) = tool_override.map(str::trim).filter(|s| !s.is_empty()) {
        if tool == "custom" {
            if let Some(cmd) = custom_cmd.map(str::trim).filter(|s| !s.is_empty()) {
                args.push("-c".into());
                args.push(format!("mergetool.graft-custom.cmd={cmd}"));
                args.push("-c".into());
                args.push("mergetool.graft-custom.trustExitCode=true".into());
                args.push("mergetool".into());
                args.push("-y".into());
                args.push("--tool=graft-custom".into());
            } else {
                return Err(GraftError::Other(
                    "Custom merge tool selected, but no custom merge command is configured.".into(),
                ));
            }
        } else {
            if let Some(preset) = presets.iter().find(|p| p.id == tool) {
                args.push("-c".into());
                args.push(format!("mergetool.{tool}.cmd={}", preset.merge_cmd));
            }
            args.push("mergetool".into());
            args.push("-y".into());
            args.push(format!("--tool={tool}"));
        }
    } else {
        args.push("mergetool".into());
        args.push("-y".into());
    }

    args.push("--".into());
    args.push(path.to_string());

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut cmd = build_git_command(cwd, &arg_refs, false);
    let mut child = cmd.spawn()?;

    tokio::spawn(async move {
        let _ = child.wait().await;
    });

    Ok(GitCommandLogEntry {
        id: uuid::Uuid::new_v4().to_string(),
        repo_id: repo_id.map(str::to_string),
        args,
        cwd: cwd.to_string_lossy().into_owned(),
        started_at_ms: now_epoch_ms(),
        duration_ms: 0,
        exit_code: Some(0),
        success: true,
        stdout_preview: "Launched external merge tool".into(),
        stderr_preview: String::new(),
        user_initiated: true,
    })
}
