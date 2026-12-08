use notify::{Event, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RepoChangedEvent {
    pub repo_id: String,
    pub kind: String, // "git-dir"
}

/// Lightweight filesystem watcher monitoring ONLY `.git/` (non-recursive) and `.git/refs/` (recursive)
/// with 300ms debouncing and `.lock` filtering so large working trees consume zero watcher overhead.
pub struct GitDirWatcher {
    _watcher: RecommendedWatcher,
    _task: tokio::task::AbortHandle,
}

impl GitDirWatcher {
    pub fn start(app: AppHandle, repo_id: String, git_dir: &Path) -> Option<Self> {
        let (tx, mut rx) = mpsc::unbounded_channel::<()>();

        let mut watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            if let Ok(ev) = res {
                let is_relevant = ev.paths.iter().any(|p| {
                    let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                    !name.ends_with(".lock") && !name.starts_with("tmp_")
                });
                if is_relevant {
                    let _ = tx.send(());
                }
            }
        })
        .ok()?;

        // Watch `.git` root non-recursively (HEAD, index, MERGE_HEAD, FETCH_HEAD, etc.)
        if watcher.watch(git_dir, RecursiveMode::NonRecursive).is_err() {
            return None;
        }
        // Watch `.git/refs` recursively (branch & tag updates)
        let refs_dir: PathBuf = git_dir.join("refs");
        if refs_dir.is_dir() {
            let _ = watcher.watch(&refs_dir, RecursiveMode::Recursive);
        }

        let task = tokio::spawn(async move {
            while rx.recv().await.is_some() {
                // Debounce bursts of git file writes
                tokio::time::sleep(Duration::from_millis(300)).await;
                while rx.try_recv().is_ok() {}
                let _ = app.emit(
                    "repo-changed",
                    &RepoChangedEvent {
                        repo_id: repo_id.clone(),
                        kind: "git-dir".to_string(),
                    },
                );
            }
        });

        Some(Self {
            _watcher: watcher,
            _task: task.abort_handle(),
        })
    }
}

impl Drop for GitDirWatcher {
    fn drop(&mut self) {
        self._task.abort();
    }
}
