use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlatformInfo {
    pub os: String,
    pub windows_build: Option<u32>,
}

pub fn get_platform_info() -> PlatformInfo {
    #[cfg(windows)]
    let windows_build = {
        use std::os::windows::process::CommandExt;
        std::process::Command::new("reg")
            .args([
                "query",
                r"HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion",
                "/v",
                "CurrentBuildNumber",
            ])
            .creation_flags(0x0800_0000)
            .output()
            .ok()
            .and_then(|o| {
                let s = String::from_utf8_lossy(&o.stdout);
                s.split_whitespace()
                    .last()
                    .and_then(|v| v.parse::<u32>().ok())
            })
            .or(Some(19045))
    };

    #[cfg(not(windows))]
    let windows_build = None;

    PlatformInfo {
        os: std::env::consts::OS.to_string(),
        windows_build,
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShellProfile {
    pub id: String,
    pub name: String,
    pub program: String,
    pub args: Vec<String>,
    pub is_default: bool,
}

fn find_on_path(binary: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(windows)]
fn detect_git_bash() -> Option<PathBuf> {
    // 1. Standard Git for Windows installation paths
    let candidates = [
        PathBuf::from(r"C:\Program Files\Git\bin\bash.exe"),
        PathBuf::from(r"C:\Program Files (x86)\Git\bin\bash.exe"),
    ];
    for c in candidates {
        if c.is_file() {
            return Some(c);
        }
    }
    // 2. Relative to `git.exe` on PATH (e.g. <GitRoot>\cmd\git.exe -> <GitRoot>\bin\bash.exe)
    if let Some(git_exe) = find_on_path("git.exe") {
        if let Some(git_root) = git_exe.parent().and_then(Path::parent) {
            let bash = git_root.join("bin").join("bash.exe");
            if bash.is_file() {
                return Some(bash);
            }
        }
    }
    None
}

/// Auto-detect available interactive shells for the current OS.
pub fn detect_shells() -> Vec<ShellProfile> {
    let mut profiles: Vec<ShellProfile> = Vec::new();

    #[cfg(windows)]
    {
        if let Some(pwsh) = find_on_path("pwsh.exe") {
            profiles.push(ShellProfile {
                id: "pwsh".to_string(),
                name: "PowerShell 7".to_string(),
                program: pwsh.to_string_lossy().into_owned(),
                args: vec!["-NoLogo".to_string()],
                is_default: false,
            });
        }

        if let Some(git_bash) = detect_git_bash() {
            profiles.push(ShellProfile {
                id: "git-bash".to_string(),
                name: "Git Bash".to_string(),
                program: git_bash.to_string_lossy().into_owned(),
                args: vec!["--login".to_string(), "-i".to_string()],
                is_default: false,
            });
        }

        if let Some(ps) = find_on_path("powershell.exe") {
            profiles.push(ShellProfile {
                id: "powershell".to_string(),
                name: "Windows PowerShell".to_string(),
                program: ps.to_string_lossy().into_owned(),
                args: vec!["-NoLogo".to_string()],
                is_default: false,
            });
        }

        let comspec = std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".to_string());
        profiles.push(ShellProfile {
            id: "cmd".to_string(),
            name: "Command Prompt".to_string(),
            program: comspec,
            args: Vec::new(),
            is_default: false,
        });

        if let Some(wsl) = find_on_path("wsl.exe") {
            profiles.push(ShellProfile {
                id: "wsl".to_string(),
                name: "WSL".to_string(),
                program: wsl.to_string_lossy().into_owned(),
                args: Vec::new(),
                is_default: false,
            });
        }
    }

    #[cfg(not(windows))]
    {
        let mut seen = std::collections::HashSet::new();
        if let Ok(env_shell) = std::env::var("SHELL") {
            let p = PathBuf::from(&env_shell);
            if p.is_file() {
                let id = p
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("shell")
                    .to_string();
                seen.insert(env_shell.clone());
                profiles.push(ShellProfile {
                    id: id.clone(),
                    name: format!("Default ({id})"),
                    program: env_shell,
                    args: vec!["-l".to_string()],
                    is_default: true,
                });
            }
        }

        for (id, name, path) in [
            ("zsh", "Zsh", "/bin/zsh"),
            ("zsh-usr", "Zsh", "/usr/bin/zsh"),
            ("bash", "Bash", "/bin/bash"),
            ("fish", "Fish", "/usr/bin/fish"),
            ("sh", "POSIX sh", "/bin/sh"),
        ] {
            if Path::new(path).is_file() && !seen.contains(path) {
                seen.insert(path.to_string());
                profiles.push(ShellProfile {
                    id: id.to_string(),
                    name: name.to_string(),
                    program: path.to_string(),
                    args: Vec::new(),
                    is_default: false,
                });
            }
        }
    }

    if !profiles.iter().any(|p| p.is_default) {
        if let Some(first) = profiles.first_mut() {
            first.is_default = true;
        }
    }

    profiles
}

pub fn resolve_shell(preferred_id: Option<&str>) -> Option<ShellProfile> {
    let shells = detect_shells();
    if let Some(id) = preferred_id {
        if let Some(found) = shells.iter().find(|s| s.id == id) {
            return Some(found.clone());
        }
    }
    shells
        .iter()
        .find(|s| s.is_default)
        .cloned()
        .or_else(|| shells.into_iter().next())
}
