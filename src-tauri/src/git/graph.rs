use crate::error::{GraftError, GraftResult};
use crate::git::runner::{build_git_command, now_epoch_ms, GitCommandLogEntry};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::time::Instant;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::watch;

const PALETTE_SIZE: u8 = 8;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphFilter {
    pub ref_name: Option<String>,
    pub search: Option<String>,
    pub author: Option<String>,
    pub path: Option<String>,
    pub max_count: Option<usize>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphRefBadge {
    pub name: String,
    pub kind: String, // "head" | "local" | "remote" | "tag"
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct GraphEdge {
    pub from_lane: u16,
    pub to_lane: u16,
    pub color: u8,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphRow {
    pub index: usize,
    pub hash: String,
    pub short_hash: String,
    pub parents: Vec<String>,
    pub author_name: String,
    pub author_email: String,
    pub author_time: i64,
    pub subject: String,
    pub refs: Vec<GraphRefBadge>,
    pub lane: u16,
    pub color: u8,
    pub lane_count: u16,
    /// Edges entering this row from the row above (top half of the cell).
    pub top_edges: Vec<GraphEdge>,
    /// Edges leaving this row to the row below (bottom half of the cell).
    pub bottom_edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphStreamEvent {
    pub total_loaded: usize,
    pub done: bool,
    pub max_lanes: u16,
}

#[derive(Debug, Clone)]
struct ActiveLane {
    target_hash: String,
    color: u8,
}

pub struct GraphLayoutEngine {
    lanes: Vec<Option<ActiveLane>>,
    next_color: u8,
    row_index: usize,
    pub max_lanes: u16,
}

impl GraphLayoutEngine {
    pub fn new() -> Self {
        Self {
            lanes: Vec::new(),
            next_color: 0,
            row_index: 0,
            max_lanes: 1,
        }
    }

    fn alloc_color(&mut self) -> u8 {
        let c = self.next_color % PALETTE_SIZE;
        self.next_color = self.next_color.wrapping_add(1);
        c
    }

    fn alloc_lane(&mut self, target_hash: String, color: u8) -> u16 {
        if let Some(pos) = self.lanes.iter().position(|slot| slot.is_none()) {
            self.lanes[pos] = Some(ActiveLane { target_hash, color });
            pos as u16
        } else {
            self.lanes.push(Some(ActiveLane { target_hash, color }));
            (self.lanes.len() - 1) as u16
        }
    }

    fn trim_trailing_empty(&mut self) {
        while matches!(self.lanes.last(), Some(None)) {
            self.lanes.pop();
        }
    }

    pub fn push_commit(
        &mut self,
        hash: String,
        parents: Vec<String>,
        author_name: String,
        author_email: String,
        author_time: i64,
        subject: String,
        refs: Vec<GraphRefBadge>,
    ) -> GraphRow {
        let mut top_edges = Vec::new();
        let mut bottom_edges = Vec::new();

        // Find all active lanes pointing to this commit
        let matching_lanes: Vec<usize> = self
            .lanes
            .iter()
            .enumerate()
            .filter_map(|(i, slot)| match slot {
                Some(active) if active.target_hash == hash => Some(i),
                _ => None,
            })
            .collect();

        // Determine primary lane & color for this commit
        let (primary_lane, commit_color) = if let Some(&first_idx) = matching_lanes.first() {
            let color = self.lanes[first_idx].as_ref().map(|a| a.color).unwrap_or(0);
            (first_idx as u16, color)
        } else {
            let color = self.alloc_color();
            let lane = self.alloc_lane(hash.clone(), color);
            (lane, color)
        };

        // Emit top edges: every active lane arriving from the row above
        for (i, slot) in self.lanes.iter().enumerate() {
            if let Some(active) = slot {
                if active.target_hash == hash {
                    if matching_lanes.contains(&i) {
                        // Incoming line into this commit node (straight if primary, diagonal merge-in otherwise)
                        top_edges.push(GraphEdge {
                            from_lane: i as u16,
                            to_lane: primary_lane,
                            color: active.color,
                        });
                    }
                } else {
                    // Pass-through top half
                    top_edges.push(GraphEdge {
                        from_lane: i as u16,
                        to_lane: i as u16,
                        color: active.color,
                    });
                }
            }
        }

        // Free any secondary lanes that converged into this commit
        for &idx in matching_lanes.iter().skip(1) {
            self.lanes[idx] = None;
        }

        // Emit pass-through bottom edges for unaffected active lanes
        for (i, slot) in self.lanes.iter().enumerate() {
            if i as u16 == primary_lane {
                continue;
            }
            if let Some(active) = slot {
                bottom_edges.push(GraphEdge {
                    from_lane: i as u16,
                    to_lane: i as u16,
                    color: active.color,
                });
            }
        }

        // Handle outgoing edges to parents
        if parents.is_empty() {
            // Root commit: terminate primary lane
            if (primary_lane as usize) < self.lanes.len() {
                self.lanes[primary_lane as usize] = None;
            }
        } else {
            // First parent: continue primary lane unless another active lane already targets it
            let first_parent = &parents[0];
            let existing_first = self.lanes.iter().enumerate().find_map(|(i, slot)| {
                if i as u16 == primary_lane {
                    return None;
                }
                match slot {
                    Some(active) if &active.target_hash == first_parent => Some(i as u16),
                    _ => None,
                }
            });

            if let Some(target_lane) = existing_first {
                // Route primary lane into existing lane tracking first_parent and free primary
                bottom_edges.push(GraphEdge {
                    from_lane: primary_lane,
                    to_lane: target_lane,
                    color: commit_color,
                });
                self.lanes[primary_lane as usize] = None;
            } else {
                // Continue straight down in primary lane
                self.lanes[primary_lane as usize] = Some(ActiveLane {
                    target_hash: first_parent.clone(),
                    color: commit_color,
                });
                bottom_edges.push(GraphEdge {
                    from_lane: primary_lane,
                    to_lane: primary_lane,
                    color: commit_color,
                });
            }

            // Secondary parents (merge commits / octopus merges)
            for parent_hash in parents.iter().skip(1) {
                let existing = self.lanes.iter().enumerate().find_map(|(i, slot)| match slot {
                    Some(active) if &active.target_hash == parent_hash => {
                        Some((i as u16, active.color))
                    }
                    _ => None,
                });

                if let Some((target_lane, existing_color)) = existing {
                    bottom_edges.push(GraphEdge {
                        from_lane: primary_lane,
                        to_lane: target_lane,
                        color: existing_color,
                    });
                } else {
                    let branch_color = self.alloc_color();
                    let new_lane = self.alloc_lane(parent_hash.clone(), branch_color);
                    bottom_edges.push(GraphEdge {
                        from_lane: primary_lane,
                        to_lane: new_lane,
                        color: branch_color,
                    });
                }
            }
        }

        let current_width = (self.lanes.len().max((primary_lane as usize) + 1)) as u16;
        if current_width > self.max_lanes {
            self.max_lanes = current_width;
        }
        self.trim_trailing_empty();

        let short_hash = if hash.len() >= 7 {
            hash[..7].to_string()
        } else {
            hash.clone()
        };

        let row = GraphRow {
            index: self.row_index,
            hash,
            short_hash,
            parents,
            author_name,
            author_email,
            author_time,
            subject,
            refs,
            lane: primary_lane,
            color: commit_color,
            lane_count: current_width,
            top_edges,
            bottom_edges,
        };
        self.row_index += 1;
        row
    }
}

pub fn parse_decorations(raw: &str) -> Vec<GraphRefBadge> {
    let mut badges = Vec::new();
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return badges;
    }
    for part in trimmed.split(", ") {
        let p = part.trim();
        if p.is_empty() {
            continue;
        }
        if let Some(rest) = p.strip_prefix("HEAD -> ") {
            badges.push(GraphRefBadge {
                name: rest.to_string(),
                kind: "head".to_string(),
            });
        } else if p == "HEAD" {
            badges.push(GraphRefBadge {
                name: "HEAD".to_string(),
                kind: "head".to_string(),
            });
        } else if let Some(rest) = p.strip_prefix("tag: ") {
            badges.push(GraphRefBadge {
                name: rest.to_string(),
                kind: "tag".to_string(),
            });
        } else if p.starts_with("refs/remotes/") {
            let short = p.trim_start_matches("refs/remotes/");
            if !short.ends_with("/HEAD") {
                badges.push(GraphRefBadge {
                    name: short.to_string(),
                    kind: "remote".to_string(),
                });
            }
        } else if p.starts_with("refs/heads/") {
            badges.push(GraphRefBadge {
                name: p.trim_start_matches("refs/heads/").to_string(),
                kind: "local".to_string(),
            });
        } else if p.contains('/') {
            if !p.ends_with("/HEAD") {
                badges.push(GraphRefBadge {
                    name: p.to_string(),
                    kind: "remote".to_string(),
                });
            }
        } else {
            badges.push(GraphRefBadge {
                name: p.to_string(),
                kind: "local".to_string(),
            });
        }
    }
    badges
}

/// Stream commits from `git log` incrementally into `rows_sink` (if provided) and invoke `on_progress` after each batch.
pub async fn stream_commit_graph<F>(
    repo_id: Option<&str>,
    cwd: &Path,
    filter: &GraphFilter,
    mut cancel_rx: watch::Receiver<bool>,
    rows_sink: Option<std::sync::Arc<tokio::sync::RwLock<Vec<GraphRow>>>>,
    mut on_batch: F,
) -> GraftResult<(usize, u16, GitCommandLogEntry)>
where
    F: FnMut(Vec<GraphRow>, usize, u16),
{
    let started_at_ms = now_epoch_ms();
    let timer = Instant::now();

    let mut args: Vec<String> = vec![
        "log".into(),
        "--topo-order".into(),
        "--decorate=short".into(),
        "--format=%H%x00%P%x00%an%x00%ae%x00%at%x00%D%x00%s".into(),
    ];

    if let Some(max_count) = filter.max_count {
        args.push(format!("-n{max_count}"));
    }

    if let Some(ref search) = filter.search {
        let s = search.trim();
        if !s.is_empty() {
            args.push("--regexp-ignore-case".into());
            args.push(format!("--grep={s}"));
        }
    }

    if let Some(ref author) = filter.author {
        let a = author.trim();
        if !a.is_empty() {
            args.push(format!("--author={a}"));
        }
    }

    if let Some(ref ref_name) = filter.ref_name {
        let r = ref_name.trim();
        if !r.is_empty() {
            args.push(r.to_string());
        } else {
            args.push("--all".into());
        }
    } else {
        args.push("--all".into());
    }

    if let Some(ref path) = filter.path {
        let p = path.trim();
        if !p.is_empty() {
            args.push("--".into());
            args.push(p.to_string());
        }
    }

    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let mut cmd = build_git_command(cwd, &arg_refs, true);
    let mut child = cmd.spawn()?;

    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| GraftError::Other("Failed to capture git log stdout".into()))?;
    let mut stderr_handle = child.stderr.take();

    let mut reader = BufReader::with_capacity(64 * 1024, stdout);
    let mut line_buf = Vec::with_capacity(512);
    let mut engine = GraphLayoutEngine::new();
    let mut batch = Vec::with_capacity(256);
    let mut total_rows = 0usize;
    let mut cancelled = false;

    loop {
        line_buf.clear();
        let read_res = tokio::select! {
            _ = cancel_rx.changed() => {
                if *cancel_rx.borrow() {
                    cancelled = true;
                    let _ = child.kill().await;
                    break;
                }
                continue;
            }
            res = reader.read_until(b'\n', &mut line_buf) => res
        };

        let n = read_res?;
        if n == 0 {
            break;
        }

        // Strip trailing \n / \r
        while matches!(line_buf.last(), Some(b'\n' | b'\r')) {
            line_buf.pop();
        }
        if line_buf.is_empty() {
            continue;
        }

        let line = String::from_utf8_lossy(&line_buf);
        let mut parts = line.splitn(7, '\0');
        let hash = match parts.next() {
            Some(h) if !h.is_empty() => h.to_string(),
            _ => continue,
        };
        let parents_raw = parts.next().unwrap_or("");
        let author_name = parts.next().unwrap_or("").to_string();
        let author_email = parts.next().unwrap_or("").to_string();
        let author_time = parts.next().unwrap_or("0").parse::<i64>().unwrap_or(0);
        let decorations = parts.next().unwrap_or("");
        let subject = parts.next().unwrap_or("").to_string();

        let parents: Vec<String> = parents_raw
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let refs = parse_decorations(decorations);

        let row = engine.push_commit(
            hash,
            parents,
            author_name,
            author_email,
            author_time,
            subject,
            refs,
        );
        batch.push(row);
        total_rows += 1;

        // First batch flushes quickly (100 rows) for snappy initial paint, then 400 rows per chunk
        let flush_size = if total_rows <= 200 { 100 } else { 400 };
        if batch.len() >= flush_size {
            let chunk = std::mem::replace(&mut batch, Vec::with_capacity(400));
            if let Some(ref sink) = rows_sink {
                let mut guard = sink.write().await;
                guard.extend(chunk);
                let len = guard.len();
                drop(guard);
                on_batch(Vec::new(), len, engine.max_lanes);
            } else {
                on_batch(chunk, total_rows, engine.max_lanes);
            }
        }
    }

    if !batch.is_empty() && !cancelled {
        if let Some(ref sink) = rows_sink {
            let mut guard = sink.write().await;
            guard.extend(batch);
            let len = guard.len();
            drop(guard);
            on_batch(Vec::new(), len, engine.max_lanes);
        } else {
            on_batch(batch, total_rows, engine.max_lanes);
        }
    }

    let status = child.wait().await?;
    let mut stderr_text = String::new();
    if let Some(ref mut stderr) = stderr_handle {
        use tokio::io::AsyncReadExt;
        let _ = stderr.read_to_string(&mut stderr_text).await;
    }

    let duration_ms = timer.elapsed().as_millis() as u64;
    let exit_code = status.code();
    // Empty repository (no commits yet) returns exit code 128 ("does not have any commits yet")
    let is_empty_repo_err = stderr_text.contains("does not have any commits yet");
    let success = status.success() || is_empty_repo_err || cancelled;

    let log_entry = GitCommandLogEntry {
        id: uuid::Uuid::new_v4().to_string(),
        repo_id: repo_id.map(str::to_string),
        args,
        cwd: cwd.to_string_lossy().into_owned(),
        started_at_ms,
        duration_ms,
        exit_code,
        success,
        stdout_preview: format!("Streamed {total_rows} commits"),
        stderr_preview: stderr_text.trim().to_string(),
        user_initiated: false,
    };

    if cancelled {
        return Err(GraftError::Cancelled);
    }

    if !success {
        return Err(GraftError::Git {
            code: exit_code,
            message: stderr_text.trim().to_string(),
        });
    }

    Ok((total_rows, engine.max_lanes, log_entry))
}
