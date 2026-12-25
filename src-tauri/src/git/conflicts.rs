use crate::error::{GraftError, GraftResult};
use crate::git::runner::{build_git_command, now_epoch_ms, run_git_allow_failure, GitCommandLogEntry};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::time::Instant;

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ConflictSegment {
    Context {
        start_line: usize,
        lines: Vec<String>,
    },
    Conflict {
        id: usize,
        start_line: usize,
        ours_label: String,
        base_label: Option<String>,
        theirs_label: String,
        ours_lines: Vec<String>,
        base_lines: Option<Vec<String>>,
        theirs_lines: Vec<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictDocument {
    pub path: String,
    pub eol: String,
    pub trailing_newline: bool,
    pub conflict_count: usize,
    pub segments: Vec<ConflictSegment>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConflictChoice {
    pub id: usize,
    /// "ours" | "theirs" | "both-ours-first" | "both-theirs-first" | "custom"
    pub resolution: String,
    pub custom_text: Option<String>,
}

/// Parse Git merge/rebase conflict markers (`<<<<<<<`, optional `|||||||`, `=======`, `>>>>>>>`)
/// into structured context & conflict segments.
pub fn parse_conflict_text(path: &str, raw: &str) -> ConflictDocument {
    let eol = if raw.contains("\r\n") { "\r\n" } else { "\n" };
    let trailing_newline = raw.ends_with('\n');
    let normalized = raw.replace("\r\n", "\n");
    let all_lines: Vec<&str> = normalized.split('\n').collect();
    let effective_len = if trailing_newline && all_lines.last() == Some(&"") {
        all_lines.len().saturating_sub(1)
    } else {
        all_lines.len()
    };

    let mut segments: Vec<ConflictSegment> = Vec::new();
    let mut ctx_buf: Vec<String> = Vec::new();
    let mut ctx_start = 1usize;
    let mut conflict_id = 0usize;

    let mut i = 0usize;
    while i < effective_len {
        let line = all_lines[i];
        if let Some(rest) = line.strip_prefix("<<<<<<<") {
            // Look ahead for valid `=======` and `>>>>>>>` markers
            let mut j = i + 1;
            let mut base_idx: Option<usize> = None;
            let mut sep_idx: Option<usize> = None;
            let mut end_idx: Option<usize> = None;

            while j < effective_len {
                let l = all_lines[j];
                if l.starts_with("|||||||") && sep_idx.is_none() && base_idx.is_none() {
                    base_idx = Some(j);
                } else if l.starts_with("=======") && sep_idx.is_none() {
                    sep_idx = Some(j);
                } else if l.starts_with(">>>>>>>") && sep_idx.is_some() {
                    end_idx = Some(j);
                    break;
                }
                j += 1;
            }

            if let (Some(sep), Some(end)) = (sep_idx, end_idx) {
                if !ctx_buf.is_empty() {
                    segments.push(ConflictSegment::Context {
                        start_line: ctx_start,
                        lines: std::mem::take(&mut ctx_buf),
                    });
                }

                let ours_label = rest.trim().to_string();
                let theirs_label = all_lines[end]
                    .strip_prefix(">>>>>>>")
                    .unwrap_or("")
                    .trim()
                    .to_string();

                let (ours_lines, base_label, base_lines) = if let Some(b_idx) = base_idx {
                    let b_label = all_lines[b_idx]
                        .strip_prefix("|||||||")
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    let ours = all_lines[(i + 1)..b_idx]
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect();
                    let base = all_lines[(b_idx + 1)..sep]
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect();
                    (ours, Some(b_label), Some(base))
                } else {
                    let ours = all_lines[(i + 1)..sep]
                        .iter()
                        .map(|s| (*s).to_string())
                        .collect();
                    (ours, None, None)
                };

                let theirs_lines = all_lines[(sep + 1)..end]
                    .iter()
                    .map(|s| (*s).to_string())
                    .collect();

                segments.push(ConflictSegment::Conflict {
                    id: conflict_id,
                    start_line: i + 1,
                    ours_label: if ours_label.is_empty() {
                        "HEAD (Ours)".into()
                    } else {
                        ours_label
                    },
                    base_label,
                    theirs_label: if theirs_label.is_empty() {
                        "Incoming (Theirs)".into()
                    } else {
                        theirs_label
                    },
                    ours_lines,
                    base_lines,
                    theirs_lines,
                });
                conflict_id += 1;
                i = end + 1;
                ctx_start = i + 1;
                continue;
            }
        }

        if ctx_buf.is_empty() {
            ctx_start = i + 1;
        }
        ctx_buf.push(line.to_string());
        i += 1;
    }

    if !ctx_buf.is_empty() {
        segments.push(ConflictSegment::Context {
            start_line: ctx_start,
            lines: ctx_buf,
        });
    }

    ConflictDocument {
        path: path.to_string(),
        eol: eol.to_string(),
        trailing_newline,
        conflict_count: conflict_id,
        segments,
    }
}

pub fn load_conflict_document(cwd: &Path, path: &str) -> GraftResult<ConflictDocument> {
    let full = cwd.join(path);
    let raw = fs::read_to_string(&full)?;
    Ok(parse_conflict_text(path, &raw))
}

pub fn reconstruct_resolved_text(doc: &ConflictDocument, choices: &[ConflictChoice]) -> String {
    let choice_map: HashMap<usize, &ConflictChoice> = choices.iter().map(|c| (c.id, c)).collect();
    let mut out_lines: Vec<String> = Vec::new();

    for seg in &doc.segments {
        match seg {
            ConflictSegment::Context { lines, .. } => {
                out_lines.extend(lines.iter().cloned());
            }
            ConflictSegment::Conflict {
                id,
                ours_label,
                theirs_label,
                ours_lines,
                theirs_lines,
                ..
            } => {
                if let Some(choice) = choice_map.get(id) {
                    match choice.resolution.as_str() {
                        "ours" => out_lines.extend(ours_lines.iter().cloned()),
                        "theirs" => out_lines.extend(theirs_lines.iter().cloned()),
                        "both-ours-first" => {
                            out_lines.extend(ours_lines.iter().cloned());
                            out_lines.extend(theirs_lines.iter().cloned());
                        }
                        "both-theirs-first" => {
                            out_lines.extend(theirs_lines.iter().cloned());
                            out_lines.extend(ours_lines.iter().cloned());
                        }
                        "custom" => {
                            if let Some(ref text) = choice.custom_text {
                                for l in text.replace("\r\n", "\n").split('\n') {
                                    out_lines.push(l.to_string());
                                }
                            }
                        }
                        _ => {
                            // Keep unresolved markers intact
                            out_lines.push(format!("<<<<<<< {ours_label}"));
                            out_lines.extend(ours_lines.iter().cloned());
                            out_lines.push("=======".to_string());
                            out_lines.extend(theirs_lines.iter().cloned());
                            out_lines.push(format!(">>>>>>> {theirs_label}"));
                        }
                    }
                } else {
                    out_lines.push(format!("<<<<<<< {ours_label}"));
                    out_lines.extend(ours_lines.iter().cloned());
                    out_lines.push("=======".to_string());
                    out_lines.extend(theirs_lines.iter().cloned());
                    out_lines.push(format!(">>>>>>> {theirs_label}"));
                }
            }
        }
    }

    let mut joined = out_lines.join(&doc.eol);
    if doc.trailing_newline {
        joined.push_str(&doc.eol);
    }
    joined
}

pub async fn apply_conflict_resolutions(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    choices: &[ConflictChoice],
    mark_resolved: bool,
) -> GraftResult<Option<GitCommandLogEntry>> {
    let doc = load_conflict_document(cwd, path)?;
    let resolved = reconstruct_resolved_text(&doc, choices);
    let canonical_root = fs::canonicalize(cwd)?;
    let full = fs::canonicalize(cwd.join(path))?;
    if !full.starts_with(&canonical_root) {
        return Err(GraftError::Other("Refusing to write outside repository root".into()));
    }
    fs::write(&full, resolved)?;

    if mark_resolved {
        let out = run_git_allow_failure(repo_id, cwd, &["add", "--", path], false).await?;
        if out.exit_code != Some(0) {
            return Err(GraftError::Git {
                code: out.exit_code,
                message: out.stderr.trim().to_string(),
            });
        }
        return Ok(Some(out.log_entry));
    }

    Ok(None)
}

pub async fn resolve_conflict_whole_file(
    repo_id: Option<&str>,
    cwd: &Path,
    path: &str,
    strategy: &str, // "ours" | "theirs" | "mark-resolved"
) -> GraftResult<Vec<GitCommandLogEntry>> {
    let mut logs = Vec::new();
    match strategy {
        "ours" => {
            let out1 =
                run_git_allow_failure(repo_id, cwd, &["checkout", "--ours", "--", path], false)
                    .await?;
            logs.push(out1.log_entry.clone());
            if out1.exit_code != Some(0) {
                return Err(GraftError::Git {
                    code: out1.exit_code,
                    message: out1.stderr.trim().to_string(),
                });
            }
            let out2 = run_git_allow_failure(repo_id, cwd, &["add", "--", path], false).await?;
            logs.push(out2.log_entry.clone());
            if out2.exit_code != Some(0) {
                return Err(GraftError::Git {
                    code: out2.exit_code,
                    message: out2.stderr.trim().to_string(),
                });
            }
        }
        "theirs" => {
            let out1 =
                run_git_allow_failure(repo_id, cwd, &["checkout", "--theirs", "--", path], false)
                    .await?;
            logs.push(out1.log_entry.clone());
            if out1.exit_code != Some(0) {
                return Err(GraftError::Git {
                    code: out1.exit_code,
                    message: out1.stderr.trim().to_string(),
                });
            }
            let out2 = run_git_allow_failure(repo_id, cwd, &["add", "--", path], false).await?;
            logs.push(out2.log_entry.clone());
            if out2.exit_code != Some(0) {
                return Err(GraftError::Git {
                    code: out2.exit_code,
                    message: out2.stderr.trim().to_string(),
                });
            }
        }
        "mark-resolved" => {
            let out = run_git_allow_failure(repo_id, cwd, &["add", "--", path], false).await?;
            logs.push(out.log_entry.clone());
            if out.exit_code != Some(0) {
                return Err(GraftError::Git {
                    code: out.exit_code,
                    message: out.stderr.trim().to_string(),
                });
            }
        }
        other => {
            return Err(GraftError::Other(format!(
                "Unknown conflict resolution strategy: {other}"
            )));
        }
    }
    Ok(logs)
}

pub async fn run_operation_action(
    repo_id: Option<&str>,
    cwd: &Path,
    kind: &str,   // "merge" | "rebase" | "cherry-pick" | "revert"
    action: &str, // "continue" | "skip" | "abort"
) -> GraftResult<GitCommandLogEntry> {
    let valid_kind = match kind {
        "merge" | "rebase" | "cherry-pick" | "revert" => kind,
        other => {
            return Err(GraftError::Other(format!(
                "Unsupported repository operation: {other}"
            )))
        }
    };
    let flag = match action {
        "continue" => "--continue",
        "skip" => "--skip",
        "abort" => "--abort",
        other => return Err(GraftError::Other(format!("Unsupported action: {other}"))),
    };

    let started_at_ms = now_epoch_ms();
    let timer = Instant::now();
    let args = [valid_kind, flag];
    let mut cmd = build_git_command(cwd, &args, false);
    if action == "continue" {
        // Prevent git from launching an interactive editor for pre-populated MERGE_MSG / rebase message
        cmd.env("GIT_EDITOR", "true");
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

    Ok(log_entry)
}
