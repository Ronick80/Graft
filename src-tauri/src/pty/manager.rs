use crate::error::{GraftError, GraftResult};
use crate::pty::shells::{resolve_shell, ShellProfile};
use portable_pty::{native_pty_system, Child, CommandBuilder, MasterPty, PtySize};
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::Path;
use std::sync::Mutex;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtySpawnInfo {
    pub pty_id: String,
    pub repo_id: String,
    pub shell: ShellProfile,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PtyExitEvent {
    pub pty_id: String,
    pub repo_id: String,
}

struct PtySession {
    repo_id: String,
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    child: Box<dyn Child + Send + Sync>,
}

#[derive(Default)]
pub struct PtyManager {
    sessions: Mutex<HashMap<String, PtySession>>,
}

impl PtyManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(
        &self,
        app: AppHandle,
        repo_id: String,
        cwd: &Path,
        shell_id: Option<&str>,
        cols: u16,
        rows: u16,
        on_data: Channel<Vec<u8>>,
    ) -> GraftResult<PtySpawnInfo> {
        let shell = resolve_shell(shell_id)
            .ok_or_else(|| GraftError::Other("No interactive shell found on this system".into()))?;

        let pty_system = native_pty_system();
        let pair = pty_system
            .openpty(PtySize {
                rows: rows.max(4),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| GraftError::Other(format!("Failed to open PTY: {e}")))?;

        let mut cmd = CommandBuilder::new(&shell.program);
        for arg in &shell.args {
            cmd.arg(arg);
        }
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");

        let child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| GraftError::Other(format!("Failed to spawn shell '{}': {e}", shell.name)))?;
        // Release slave handle immediately so EOF propagates cleanly when child exits
        drop(pair.slave);

        let mut reader = pair
            .master
            .try_clone_reader()
            .map_err(|e| GraftError::Other(format!("Failed to clone PTY reader: {e}")))?;
        let writer = pair
            .master
            .take_writer()
            .map_err(|e| GraftError::Other(format!("Failed to acquire PTY writer: {e}")))?;

        let pty_id = uuid::Uuid::new_v4().to_string();
        let session = PtySession {
            repo_id: repo_id.clone(),
            master: pair.master,
            writer,
            child,
        };

        self.sessions
            .lock()
            .map_err(|_| GraftError::Other("PTY manager lock poisoned".into()))?
            .insert(pty_id.clone(), session);

        let pty_id_clone = pty_id.clone();
        let repo_id_clone = repo_id.clone();
        std::thread::Builder::new()
            .name(format!("graft-pty-{}", &pty_id[..8]))
            .spawn(move || {
                let mut buf = [0u8; 4096];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            if on_data.send(buf[..n].to_vec()).is_err() {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let _ = app.emit(
                    "pty-exit",
                    &PtyExitEvent {
                        pty_id: pty_id_clone,
                        repo_id: repo_id_clone,
                    },
                );
            })
            .map_err(|e| GraftError::Other(format!("Failed to start PTY reader thread: {e}")))?;

        Ok(PtySpawnInfo {
            pty_id,
            repo_id,
            shell,
        })
    }

    pub fn write(&self, pty_id: &str, data: &[u8]) -> GraftResult<()> {
        let mut guard = self
            .sessions
            .lock()
            .map_err(|_| GraftError::Other("PTY manager lock poisoned".into()))?;
        let session = guard
            .get_mut(pty_id)
            .ok_or_else(|| GraftError::Other(format!("Terminal session not found: {pty_id}")))?;
        session.writer.write_all(data)?;
        session.writer.flush()?;
        Ok(())
    }

    pub fn resize(&self, pty_id: &str, cols: u16, rows: u16) -> GraftResult<()> {
        let guard = self
            .sessions
            .lock()
            .map_err(|_| GraftError::Other("PTY manager lock poisoned".into()))?;
        let session = guard
            .get(pty_id)
            .ok_or_else(|| GraftError::Other(format!("Terminal session not found: {pty_id}")))?;
        session
            .master
            .resize(PtySize {
                rows: rows.max(4),
                cols: cols.max(20),
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(|e| GraftError::Other(format!("Failed to resize PTY: {e}")))?;
        Ok(())
    }

    pub fn kill(&self, pty_id: &str) {
        if let Ok(mut guard) = self.sessions.lock() {
            if let Some(mut session) = guard.remove(pty_id) {
                let _ = session.child.kill();
                let _ = session.child.wait();
            }
        }
    }

    pub fn kill_for_repo(&self, repo_id: &str) {
        if let Ok(mut guard) = self.sessions.lock() {
            let ids: Vec<String> = guard
                .iter()
                .filter(|(_, s)| s.repo_id == repo_id)
                .map(|(k, _)| k.clone())
                .collect();
            for id in ids {
                if let Some(mut session) = guard.remove(&id) {
                    let _ = session.child.kill();
                    let _ = session.child.wait();
                }
            }
        }
    }

    pub fn kill_all(&self) {
        if let Ok(mut guard) = self.sessions.lock() {
            for (_, mut session) in guard.drain() {
                let _ = session.child.kill();
                let _ = session.child.wait();
            }
        }
    }
}

impl Drop for PtyManager {
    fn drop(&mut self) {
        self.kill_all();
    }
}
