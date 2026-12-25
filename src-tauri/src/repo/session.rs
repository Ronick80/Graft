use crate::error::{GraftError, GraftResult};
use crate::git::graph::GraphRow;
use crate::git::runner::GitCommandLogEntry;
use crate::watcher::GitDirWatcher;
use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use tokio::sync::{watch, Mutex, RwLock};

const MAX_USER_COMMAND_LOG_ENTRIES: usize = 300;
const MAX_DEV_COMMAND_LOG_ENTRIES: usize = 400;

pub struct RepoSession {
    pub id: String,
    pub path: PathBuf,
    pub name: String,
    pub is_bare: bool,
    /// Cached commit graph rows computed in Rust for fast virtualized slicing.
    pub graph_rows: Arc<RwLock<Vec<GraphRow>>>,
    /// Cancellation sender for the active streaming `git log` process.
    pub graph_cancel: Mutex<Option<watch::Sender<bool>>>,
    /// Per-repo bounded ring buffer for user-initiated Git commands.
    pub user_command_log: Mutex<VecDeque<GitCommandLogEntry>>,
    /// Per-repo bounded ring buffer for all Git commands (developer/plumbing + user).
    pub dev_command_log: Mutex<VecDeque<GitCommandLogEntry>>,
    /// Serializes mutating git commands per repository to prevent index.lock races.
    pub write_lock: Mutex<()>,
    /// Lightweight `.git/` watcher automatically dropped when this session closes.
    pub watcher: Mutex<Option<GitDirWatcher>>,
}

impl RepoSession {
    pub fn new(id: String, path: PathBuf, name: String, is_bare: bool) -> Self {
        Self {
            id,
            path,
            name,
            is_bare,
            graph_rows: Arc::new(RwLock::new(Vec::new())),
            graph_cancel: Mutex::new(None),
            user_command_log: Mutex::new(VecDeque::with_capacity(MAX_USER_COMMAND_LOG_ENTRIES)),
            dev_command_log: Mutex::new(VecDeque::with_capacity(MAX_DEV_COMMAND_LOG_ENTRIES)),
            write_lock: Mutex::new(()),
            watcher: Mutex::new(None),
        }
    }

    pub async fn push_log(&self, entry: GitCommandLogEntry) {
        if entry.user_initiated {
            let mut user_log = self.user_command_log.lock().await;
            if user_log.len() >= MAX_USER_COMMAND_LOG_ENTRIES {
                user_log.pop_front();
            }
            user_log.push_back(entry.clone());
        }
        let mut dev_log = self.dev_command_log.lock().await;
        if dev_log.len() >= MAX_DEV_COMMAND_LOG_ENTRIES {
            dev_log.pop_front();
        }
        dev_log.push_back(entry);
    }

    pub async fn get_logs(&self, scope: Option<&str>) -> Vec<GitCommandLogEntry> {
        match scope {
            Some("dev") => self.dev_command_log.lock().await.iter().cloned().collect(),
            _ => self.user_command_log.lock().await.iter().cloned().collect(),
        }
    }

    pub async fn clear_logs(&self, scope: Option<&str>) {
        match scope {
            Some("user") => self.user_command_log.lock().await.clear(),
            Some("dev") => self.dev_command_log.lock().await.clear(),
            _ => {
                self.user_command_log.lock().await.clear();
                self.dev_command_log.lock().await.clear();
            }
        }
    }

    /// Cancels any previous graph stream and registers a new cancellation watch receiver.
    pub async fn reset_graph_stream(&self) -> watch::Receiver<bool> {
        let mut guard = self.graph_cancel.lock().await;
        if let Some(prev) = guard.take() {
            let _ = prev.send(true);
        }
        let (tx, rx) = watch::channel(false);
        *guard = Some(tx);
        rx
    }
}

#[derive(Default)]
pub struct RepoSessionManager {
    sessions: RwLock<HashMap<String, Arc<RepoSession>>>,
}

impl RepoSessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn insert(&self, session: Arc<RepoSession>) {
        let mut map = self.sessions.write().await;
        map.insert(session.id.clone(), session);
    }

    pub async fn get(&self, id: &str) -> GraftResult<Arc<RepoSession>> {
        let map = self.sessions.read().await;
        map.get(id)
            .cloned()
            .ok_or_else(|| GraftError::SessionNotFound(id.to_string()))
    }

    pub async fn remove(&self, id: &str) -> Option<Arc<RepoSession>> {
        let mut map = self.sessions.write().await;
        let removed = map.remove(id);
        if let Some(ref session) = removed {
            let mut guard = session.graph_cancel.lock().await;
            if let Some(tx) = guard.take() {
                let _ = tx.send(true);
            }
        }
        removed
    }

    pub async fn find_by_path(&self, path: &PathBuf) -> Option<Arc<RepoSession>> {
        let map = self.sessions.read().await;
        map.values().find(|s| &s.path == path).cloned()
    }
}
