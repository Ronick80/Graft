use crate::error::{GraftError, GraftResult};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader as TokioBufReader};
use tokio::net::TcpListener;
use tokio::process::Command;
use tokio::sync::{oneshot, Mutex};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AskpassUiRequest {
    pub request_id: String,
    pub prompt: String,
    pub is_secret: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct ShimRequest {
    token: String,
    prompt: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct ShimResponse {
    cancelled: bool,
    value: Option<String>,
}

#[derive(Default)]
pub struct AskpassBroker {
    pending: Mutex<HashMap<String, oneshot::Sender<Option<String>>>>,
}

impl AskpassBroker {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn register(&self, request_id: String) -> oneshot::Receiver<Option<String>> {
        let (tx, rx) = oneshot::channel();
        self.pending.lock().await.insert(request_id, tx);
        rx
    }

    pub async fn respond(&self, request_id: &str, value: Option<String>) -> bool {
        if let Some(tx) = self.pending.lock().await.remove(request_id) {
            let _ = tx.send(value);
            true
        } else {
            false
        }
    }
}

/// Active askpass environment variables + wrapper script handle.
/// Automatically cleans up the temporary shim wrapper script on Drop.
pub struct AskpassEnv {
    port: u16,
    token: String,
    wrapper_path: PathBuf,
    _abort_handle: tokio::task::AbortHandle,
}

impl AskpassEnv {
    pub async fn start(app: AppHandle, broker: Arc<AskpassBroker>) -> GraftResult<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        let token = uuid::Uuid::new_v4().to_string();

        let exe = std::env::current_exe()?;
        let wrapper_path = write_shim_wrapper(&exe, &token)?;

        let expected_token = token.clone();
        let handle = tokio::spawn(async move {
            loop {
                let Ok((stream, _addr)) = listener.accept().await else {
                    break;
                };
                let app_clone = app.clone();
                let broker_clone = broker.clone();
                let tok = expected_token.clone();

                tokio::spawn(async move {
                    let (reader_half, mut writer_half) = stream.into_split();
                    let mut reader = TokioBufReader::new(reader_half);
                    let mut line = String::new();
                    if reader.read_line(&mut line).await.is_err() {
                        return;
                    }
                    let Ok(req) = serde_json::from_str::<ShimRequest>(line.trim()) else {
                        return;
                    };
                    if req.token != tok {
                        let resp = ShimResponse {
                            cancelled: true,
                            value: None,
                        };
                        let _ = writer_half
                            .write_all(format!("{}\n", serde_json::to_string(&resp).unwrap()).as_bytes())
                            .await;
                        return;
                    }

                    let request_id = uuid::Uuid::new_v4().to_string();
                    let lower = req.prompt.to_lowercase();
                    let is_secret = lower.contains("password")
                        || lower.contains("passphrase")
                        || lower.contains("token")
                        || lower.contains("secret")
                        || lower.contains("pin");

                    let rx = broker_clone.register(request_id.clone()).await;
                    let _ = app_clone.emit(
                        "git-askpass-request",
                        &AskpassUiRequest {
                            request_id,
                            prompt: req.prompt,
                            is_secret,
                        },
                    );

                    let answer = rx.await.ok().flatten();
                    let resp = match answer {
                        Some(v) => ShimResponse {
                            cancelled: false,
                            value: Some(v),
                        },
                        None => ShimResponse {
                            cancelled: true,
                            value: None,
                        },
                    };
                    if let Ok(json) = serde_json::to_string(&resp) {
                        let _ = writer_half.write_all(format!("{json}\n").as_bytes()).await;
                        let _ = writer_half.flush().await;
                    }
                });
            }
        });

        Ok(Self {
            port,
            token,
            wrapper_path,
            _abort_handle: handle.abort_handle(),
        })
    }

    pub fn apply_to_command(&self, cmd: &mut Command) {
        // Allow git to invoke GIT_ASKPASS when system credential helpers don't have cached creds
        cmd.env_remove("GIT_TERMINAL_PROMPT");
        cmd.env("GIT_ASKPASS", &self.wrapper_path);
        cmd.env("SSH_ASKPASS", &self.wrapper_path);
        cmd.env("SSH_ASKPASS_REQUIRE", "prefer");
        cmd.env("GRAFT_ASKPASS_PORT", self.port.to_string());
        cmd.env("GRAFT_ASKPASS_TOKEN", &self.token);
        // Ensure OpenSSH considers a display available for SSH_ASKPASS on Linux
        if std::env::var_os("DISPLAY").is_none() {
            cmd.env("DISPLAY", "graft:0");
        }
    }
}

impl Drop for AskpassEnv {
    fn drop(&mut self) {
        self._abort_handle.abort();
        let _ = fs::remove_file(&self.wrapper_path);
    }
}

fn write_shim_wrapper(exe: &PathBuf, token: &str) -> GraftResult<PathBuf> {
    let dir = std::env::temp_dir();
    #[cfg(windows)]
    {
        let script_path = dir.join(format!("graft-askpass-{token}.cmd"));
        let exe_str = exe.to_string_lossy();
        let content = format!("@echo off\r\n\"{exe_str}\" --graft-askpass %*\r\n");
        fs::write(&script_path, content)?;
        Ok(script_path)
    }
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::PermissionsExt;
        let script_path = dir.join(format!("graft-askpass-{token}.sh"));
        let exe_str = exe.to_string_lossy().replace('\'', "'\\''");
        let content = format!("#!/bin/sh\nexec '{exe_str}' --graft-askpass \"$@\"\n");
        fs::write(&script_path, content)?;
        fs::set_permissions(&script_path, fs::Permissions::from_mode(0o700))?;
        Ok(script_path)
    }
}

/// Fast-path shim entrypoint called from `main()` before Tauri starts.
/// Returns `Some(exit_code)` if this process was invoked as a `GIT_ASKPASS` / `SSH_ASKPASS` helper.
pub fn run_askpass_shim_if_requested() -> Option<i32> {
    let mut args = std::env::args().skip(1);
    let first = args.next()?;
    if first != "--graft-askpass" {
        return None;
    }

    let prompt = args.collect::<Vec<_>>().join(" ");
    let prompt = if prompt.trim().is_empty() {
        "Git authentication required:".to_string()
    } else {
        prompt
    };

    let Ok(port_str) = std::env::var("GRAFT_ASKPASS_PORT") else {
        return Some(1);
    };
    let Ok(port) = port_str.parse::<u16>() else {
        return Some(1);
    };
    let Ok(token) = std::env::var("GRAFT_ASKPASS_TOKEN") else {
        return Some(1);
    };

    match exchange_with_parent(port, token, prompt) {
        Ok(Some(secret)) => {
            println!("{secret}");
            Some(0)
        }
        _ => Some(1),
    }
}

fn exchange_with_parent(port: u16, token: String, prompt: String) -> GraftResult<Option<String>> {
    let mut stream = TcpStream::connect(("127.0.0.1", port))?;
    let req = ShimRequest { token, prompt };
    let payload = format!("{}\n", serde_json::to_string(&req)?);
    stream.write_all(payload.as_bytes())?;
    stream.flush()?;

    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.read_line(&mut line)?;
    if line.trim().is_empty() {
        return Err(GraftError::Cancelled);
    }
    let resp: ShimResponse = serde_json::from_str(line.trim())?;
    if resp.cancelled {
        Ok(None)
    } else {
        Ok(resp.value)
    }
}
