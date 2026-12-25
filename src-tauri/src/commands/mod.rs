use crate::config::{
    AppSettings, ConfigPathsInfo, ConfigStore, CustomThemeDefinition, KeybindingsConfig,
    SessionState,
};
use crate::error::GraftResult;
use crate::git::askpass::{AskpassBroker, AskpassEnv};
use crate::git::conflicts::{self, ConflictChoice, ConflictDocument};
use crate::git::diff::{
    expand_diff_context, load_commit_detail, load_commit_file_diff, CommitDetail, DiffLine,
    FileDiff,
};
use crate::git::extras::{self, StashItem, SubmoduleItem, WorktreeItem};
use crate::git::graph::{stream_commit_graph, GraphFilter, GraphRow, GraphStreamEvent};
use crate::git::history::{self, BlameLine, FileHistoryEntry, ReflogEntry};
use crate::git::ops::{self, RemoteItem};
use crate::git::patch::{self, PatchAction};
use crate::git::rebase::{self, RebaseCommitItem, RebasePlanEntry};
use crate::git::refs::{load_refs, resolve_repo_root, RepoInfo, RepoRefs};
use crate::git::runner::{run_git_allow_failure, GitCommandLogEntry};
use crate::git::status::{load_working_file_diff, load_working_tree_status, WorkingTreeStatus};
use crate::git::tools::{self, ExternalToolsStatus};
use crate::pty::manager::{PtyManager, PtySpawnInfo};
use crate::pty::shells::{detect_shells, get_platform_info, PlatformInfo, ShellProfile};
use crate::repo::session::{RepoSession, RepoSessionManager};
use crate::watcher::GitDirWatcher;
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::ipc::Channel;
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub sessions: RepoSessionManager,
    pub config: ConfigStore,
    pub askpass: Arc<AskpassBroker>,
    pub pty: PtyManager,
}

async fn record_log(app: &AppHandle, session: Option<&RepoSession>, mut entry: GitCommandLogEntry) {
    entry.user_initiated = false;
    if let Some(s) = session {
        s.push_log(entry.clone()).await;
    }
    let _ = app.emit("git-cmd-log", &entry);
}

async fn record_user_log(
    app: &AppHandle,
    session: Option<&RepoSession>,
    mut entry: GitCommandLogEntry,
) {
    entry.user_initiated = true;
    if let Some(s) = session {
        s.push_log(entry.clone()).await;
    }
    let _ = app.emit("git-cmd-log", &entry);
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GraphSliceResponse {
    pub total: usize,
    pub start: usize,
    pub rows: Vec<GraphRow>,
}

#[tauri::command]
pub async fn open_repository(
    app: AppHandle,
    state: State<'_, AppState>,
    path: String,
) -> GraftResult<RepoInfo> {
    let raw_path = PathBuf::from(&path);
    let (root, is_bare, log) = resolve_repo_root(&raw_path).await?;

    if let Some(existing) = state.sessions.find_by_path(&root).await {
        record_log(&app, Some(&existing), log).await;
        let (refs, ref_logs) = load_refs(Some(&existing.id), &existing.path).await?;
        for l in ref_logs {
            record_log(&app, Some(&existing), l).await;
        }
        return Ok(RepoInfo {
            id: existing.id.clone(),
            path: existing.path.to_string_lossy().into_owned(),
            name: existing.name.clone(),
            head_ref: refs.head_ref,
            head_hash: refs.head_hash,
            is_detached: refs.is_detached,
            is_bare: existing.is_bare,
        });
    }

    let id = uuid::Uuid::new_v4().to_string();
    let name = root
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("repository")
        .to_string();

    let session = Arc::new(RepoSession::new(id.clone(), root.clone(), name.clone(), is_bare));
    state.sessions.insert(session.clone()).await;

    // Start lightweight `.git/` watcher for this repository session
    let git_dir_out = run_git_allow_failure(Some(&id), &root, &["rev-parse", "--git-dir"], true)
        .await
        .ok();
    let git_dir = git_dir_out
        .as_ref()
        .filter(|o| o.exit_code == Some(0))
        .map(|o| {
            let p = Path::new(o.stdout.trim());
            if p.is_absolute() {
                p.to_path_buf()
            } else {
                root.join(p)
            }
        })
        .unwrap_or_else(|| root.join(".git"));
    if let Some(watcher) = GitDirWatcher::start(app.clone(), id.clone(), &git_dir) {
        *session.watcher.lock().await = Some(watcher);
    }

    let mut tagged_log = log;
    tagged_log.repo_id = Some(id.clone());
    record_log(&app, Some(&session), tagged_log).await;

    let (refs, ref_logs) = load_refs(Some(&id), &root).await?;
    for l in ref_logs {
        record_log(&app, Some(&session), l).await;
    }

    Ok(RepoInfo {
        id,
        path: root.to_string_lossy().into_owned(),
        name,
        head_ref: refs.head_ref,
        head_hash: refs.head_hash,
        is_detached: refs.is_detached,
        is_bare,
    })
}

#[tauri::command]
pub async fn close_repository(state: State<'_, AppState>, repo_id: String) -> GraftResult<()> {
    state.pty.kill_for_repo(&repo_id);
    state.sessions.remove(&repo_id).await;
    Ok(())
}

#[tauri::command]
pub async fn get_repo_refs(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<RepoRefs> {
    let session = state.sessions.get(&repo_id).await?;
    let (refs, logs) = load_refs(Some(&repo_id), &session.path).await?;
    for l in logs {
        record_log(&app, Some(&session), l).await;
    }
    Ok(refs)
}

#[tauri::command]
pub async fn start_graph_stream(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    filter: GraphFilter,
    on_event: Channel<GraphStreamEvent>,
) -> GraftResult<GraphStreamEvent> {
    let session = state.sessions.get(&repo_id).await?;
    let cancel_rx = session.reset_graph_stream().await;

    {
        let mut rows = session.graph_rows.write().await;
        rows.clear();
    }

    let channel_for_batch = on_event.clone();
    let cwd = session.path.clone();

    let stream_res = stream_commit_graph(
        Some(&repo_id),
        &cwd,
        &filter,
        cancel_rx,
        Some(session.graph_rows.clone()),
        move |_empty, total_loaded, max_lanes| {
            let _ = channel_for_batch.send(GraphStreamEvent {
                total_loaded,
                done: false,
                max_lanes,
            });
        },
    )
    .await;

    match stream_res {
        Ok((total, max_lanes, log_entry)) => {
            record_log(&app, Some(&session), log_entry).await;
            let final_event = GraphStreamEvent {
                total_loaded: total,
                done: true,
                max_lanes,
            };
            let _ = on_event.send(final_event.clone());
            Ok(final_event)
        }
        Err(crate::error::GraftError::Cancelled) => Ok(GraphStreamEvent {
            total_loaded: session.graph_rows.read().await.len(),
            done: true,
            max_lanes: 1,
        }),
        Err(e) => Err(e),
    }
}

#[tauri::command]
pub async fn get_graph_slice(
    state: State<'_, AppState>,
    repo_id: String,
    start: usize,
    count: usize,
) -> GraftResult<GraphSliceResponse> {
    let session = state.sessions.get(&repo_id).await?;
    let rows = session.graph_rows.read().await;
    let total = rows.len();
    let clamped_start = start.min(total);
    let clamped_end = (clamped_start + count).min(total);
    let slice = rows[clamped_start..clamped_end].to_vec();
    Ok(GraphSliceResponse {
        total,
        start: clamped_start,
        rows: slice,
    })
}

#[tauri::command]
pub async fn find_commit_row_index(
    state: State<'_, AppState>,
    repo_id: String,
    hash: String,
) -> GraftResult<Option<usize>> {
    let session = state.sessions.get(&repo_id).await?;
    let rows = session.graph_rows.read().await;
    let found = rows
        .iter()
        .position(|r| r.hash == hash || r.hash.starts_with(&hash));
    Ok(found)
}

#[tauri::command]
pub async fn get_commit_detail(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    hash: String,
) -> GraftResult<CommitDetail> {
    let session = state.sessions.get(&repo_id).await?;
    let (detail, logs) = load_commit_detail(Some(&repo_id), &session.path, &hash).await?;
    for l in logs {
        record_log(&app, Some(&session), l).await;
    }
    Ok(detail)
}

#[tauri::command]
pub async fn get_commit_file_diff(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    hash: String,
    path: String,
    old_path: Option<String>,
    context_lines: Option<u32>,
    ignore_whitespace: Option<bool>,
) -> GraftResult<FileDiff> {
    let session = state.sessions.get(&repo_id).await?;
    let (diff, log) = load_commit_file_diff(
        Some(&repo_id),
        &session.path,
        &hash,
        &path,
        old_path.as_deref(),
        context_lines.unwrap_or(3),
        ignore_whitespace.unwrap_or(false),
    )
    .await?;
    record_log(&app, Some(&session), log).await;
    Ok(diff)
}

#[tauri::command]
pub async fn get_expanded_diff_context(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    rev: String,
    path: String,
    start_line: u32,
    end_line: u32,
    old_line_offset: i64,
) -> GraftResult<Vec<DiffLine>> {
    let session = state.sessions.get(&repo_id).await?;
    let (lines, log) = expand_diff_context(
        Some(&repo_id),
        &session.path,
        &rev,
        &path,
        start_line,
        end_line,
        old_line_offset,
    )
    .await?;
    record_log(&app, Some(&session), log).await;
    Ok(lines)
}

// ============================================================================
// Milestone 2: Working Tree, Staging, Commits, Branches, Tags, Remotes, Askpass
// ============================================================================

#[tauri::command]
pub async fn get_working_status(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<WorkingTreeStatus> {
    let session = state.sessions.get(&repo_id).await?;
    let (status, logs) = load_working_tree_status(Some(&repo_id), &session.path).await?;
    for l in logs {
        record_log(&app, Some(&session), l).await;
    }
    Ok(status)
}

#[tauri::command]
pub async fn get_working_file_diff(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    old_path: Option<String>,
    staged: bool,
    untracked: bool,
    context_lines: Option<u32>,
    ignore_whitespace: Option<bool>,
) -> GraftResult<FileDiff> {
    let session = state.sessions.get(&repo_id).await?;
    let (diff, maybe_log) = load_working_file_diff(
        Some(&repo_id),
        &session.path,
        &path,
        old_path.as_deref(),
        staged,
        untracked,
        context_lines.unwrap_or(3),
        ignore_whitespace.unwrap_or(false),
    )
    .await?;
    if let Some(log) = maybe_log {
        record_log(&app, Some(&session), log).await;
    }
    Ok(diff)
}

#[tauri::command]
pub async fn stage_files(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    paths: Vec<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::stage_files(Some(&repo_id), &session.path, &paths).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn stage_all(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::stage_all(Some(&repo_id), &session.path).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn unstage_files(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    paths: Vec<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::unstage_files(Some(&repo_id), &session.path, &paths).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn unstage_all(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::unstage_all(Some(&repo_id), &session.path).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn discard_files(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    tracked_paths: Vec<String>,
    untracked_paths: Vec<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let logs =
        ops::discard_files(Some(&repo_id), &session.path, &tracked_paths, &untracked_paths).await?;
    for l in logs {
        record_user_log(&app, Some(&session), l).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn apply_hunk_or_lines(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    old_path: Option<String>,
    hunk_index: usize,
    line_indices: Option<Vec<usize>>,
    context_lines: Option<u32>,
    action: String, // "stage" | "unstage" | "discard"
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let patch_action = match action.as_str() {
        "stage" => PatchAction::Stage,
        "unstage" => PatchAction::Unstage,
        "discard" => PatchAction::Discard,
        other => {
            return Err(crate::error::GraftError::Other(format!(
                "Unknown patch action: {other}"
            )))
        }
    };
    let logs = patch::apply_hunk_or_lines(
        Some(&repo_id),
        &session.path,
        &path,
        old_path.as_deref(),
        hunk_index,
        line_indices.as_deref(),
        context_lines.unwrap_or(3),
        patch_action,
    )
    .await?;
    for l in logs {
        record_user_log(&app, Some(&session), l).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn create_commit(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    message: String,
    amend: bool,
    sign_off: bool,
    gpg_sign: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::create_commit(
        Some(&repo_id),
        &session.path,
        &message,
        amend,
        sign_off,
        gpg_sign,
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn get_commit_template(
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<Option<String>> {
    let session = state.sessions.get(&repo_id).await?;
    ops::get_commit_template(Some(&repo_id), &session.path).await
}

#[tauri::command]
pub async fn get_last_commit_message(
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<Option<String>> {
    let session = state.sessions.get(&repo_id).await?;
    ops::get_last_commit_message(Some(&repo_id), &session.path).await
}

#[tauri::command]
pub async fn checkout_ref(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    target: String,
    create_local_name: Option<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::checkout_ref(
        Some(&repo_id),
        &session.path,
        &target,
        create_local_name.as_deref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn create_branch(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    name: String,
    start_point: Option<String>,
    checkout: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::create_branch(
        Some(&repo_id),
        &session.path,
        &name,
        start_point.as_deref(),
        checkout,
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn rename_branch(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    old_name: String,
    new_name: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::rename_branch(Some(&repo_id), &session.path, &old_name, &new_name).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn delete_branch(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    name: String,
    force: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::delete_branch(Some(&repo_id), &session.path, &name, force).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn merge_branch(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    branch_name: String,
    no_ff: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::merge_branch(Some(&repo_id), &session.path, &branch_name, no_ff).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn create_tag(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    name: String,
    target: Option<String>,
    message: Option<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::create_tag(
        Some(&repo_id),
        &session.path,
        &name,
        target.as_deref(),
        message.as_deref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn delete_tag(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    name: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::delete_tag(Some(&repo_id), &session.path, &name).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn list_remotes(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<Vec<RemoteItem>> {
    let session = state.sessions.get(&repo_id).await?;
    let (remotes, log) = ops::list_remotes(Some(&repo_id), &session.path).await?;
    record_log(&app, Some(&session), log).await;
    Ok(remotes)
}

#[tauri::command]
pub async fn add_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    name: String,
    url: String,
    push_url: Option<String>,
    fetch_after: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let askpass = if fetch_after {
        AskpassEnv::start(app.clone(), state.askpass.clone()).await.ok()
    } else {
        None
    };
    let logs = ops::add_remote(
        Some(&repo_id),
        &session.path,
        &name,
        &url,
        push_url.as_deref(),
        fetch_after,
        askpass.as_ref(),
    )
    .await?;
    for l in logs {
        record_user_log(&app, Some(&session), l).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn update_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    old_name: String,
    new_name: String,
    url: String,
    push_url: Option<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let logs = ops::update_remote(
        Some(&repo_id),
        &session.path,
        &old_name,
        &new_name,
        &url,
        push_url.as_deref(),
    )
    .await?;
    for l in logs {
        record_user_log(&app, Some(&session), l).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn remove_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    name: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::remove_remote(Some(&repo_id), &session.path, &name).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn set_branch_upstream(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    branch_name: String,
    upstream: Option<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::set_branch_upstream(
        Some(&repo_id),
        &session.path,
        &branch_name,
        upstream.as_deref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn fetch_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    remote: Option<String>,
    prune: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let askpass = AskpassEnv::start(app.clone(), state.askpass.clone()).await.ok();
    let log = ops::fetch_remote(
        Some(&repo_id),
        &session.path,
        remote.as_deref(),
        prune,
        askpass.as_ref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn pull_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    remote: Option<String>,
    branch: Option<String>,
    rebase: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let askpass = AskpassEnv::start(app.clone(), state.askpass.clone()).await.ok();
    let log = ops::pull_remote(
        Some(&repo_id),
        &session.path,
        remote.as_deref(),
        branch.as_deref(),
        rebase,
        askpass.as_ref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn push_remote(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    remote: Option<String>,
    branch: Option<String>,
    set_upstream: bool,
    force_with_lease: bool,
    push_tags: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let askpass = AskpassEnv::start(app.clone(), state.askpass.clone()).await.ok();
    let log = ops::push_remote(
        Some(&repo_id),
        &session.path,
        remote.as_deref(),
        branch.as_deref(),
        set_upstream,
        force_with_lease,
        push_tags,
        askpass.as_ref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn clone_repository(
    app: AppHandle,
    state: State<'_, AppState>,
    url: String,
    destination: String,
) -> GraftResult<String> {
    let askpass = AskpassEnv::start(app.clone(), state.askpass.clone()).await.ok();
    let dest_path = PathBuf::from(&destination);
    let log = ops::clone_repository(&url, &dest_path, askpass.as_ref()).await?;
    record_user_log(&app, None, log).await;
    Ok(destination)
}

#[tauri::command]
pub async fn init_repository(
    app: AppHandle,
    path: String,
    default_branch: Option<String>,
) -> GraftResult<String> {
    let target = PathBuf::from(&path);
    let log = ops::init_repository(&target, default_branch.as_deref()).await?;
    record_user_log(&app, None, log).await;
    Ok(path)
}

#[tauri::command]
pub async fn respond_askpass(
    state: State<'_, AppState>,
    request_id: String,
    value: Option<String>,
) -> GraftResult<()> {
    state.askpass.respond(&request_id, value).await;
    Ok(())
}

#[tauri::command]
pub async fn get_command_log(
    state: State<'_, AppState>,
    repo_id: String,
    scope: Option<String>,
) -> GraftResult<Vec<GitCommandLogEntry>> {
    let session = state.sessions.get(&repo_id).await?;
    Ok(session.get_logs(scope.as_deref()).await)
}

#[tauri::command]
pub async fn clear_command_log(
    state: State<'_, AppState>,
    repo_id: String,
    scope: Option<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    session.clear_logs(scope.as_deref()).await;
    Ok(())
}

#[tauri::command]
pub async fn load_settings(state: State<'_, AppState>) -> GraftResult<AppSettings> {
    state.config.load_settings()
}

#[tauri::command]
pub async fn save_settings(state: State<'_, AppState>, settings: AppSettings) -> GraftResult<()> {
    state.config.save_settings(&settings)
}

#[tauri::command]
pub async fn load_session(state: State<'_, AppState>) -> GraftResult<SessionState> {
    state.config.load_session()
}

#[tauri::command]
pub async fn save_session(state: State<'_, AppState>, session: SessionState) -> GraftResult<()> {
    state.config.save_session(&session)
}

#[tauri::command]
pub async fn load_custom_themes(
    state: State<'_, AppState>,
) -> GraftResult<Vec<CustomThemeDefinition>> {
    state.config.load_custom_themes()
}

#[tauri::command]
pub async fn load_keybindings(state: State<'_, AppState>) -> GraftResult<KeybindingsConfig> {
    state.config.load_keybindings()
}

#[tauri::command]
pub async fn save_keybindings(
    state: State<'_, AppState>,
    keybindings: KeybindingsConfig,
) -> GraftResult<()> {
    state.config.save_keybindings(&keybindings)
}

#[tauri::command]
pub async fn get_config_paths(state: State<'_, AppState>) -> GraftResult<ConfigPathsInfo> {
    Ok(state.config.config_paths())
}

#[tauri::command]
pub async fn export_sample_theme(state: State<'_, AppState>) -> GraftResult<String> {
    state.config.export_sample_theme()
}

#[tauri::command]
pub async fn open_path_in_os(path: String) -> GraftResult<()> {
    #[cfg(windows)]
    {
        std::process::Command::new("explorer")
            .arg(&path)
            .spawn()?;
    }
    #[cfg(target_os = "linux")]
    {
        std::process::Command::new("xdg-open")
            .arg(&path)
            .spawn()?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&path)
            .spawn()?;
    }
    Ok(())
}

// ============================================================================
// Milestone 3: Embedded PTY Terminal, External Diff/Merge Tools & Conflicts
// ============================================================================

#[tauri::command]
pub async fn list_shells() -> GraftResult<Vec<ShellProfile>> {
    Ok(detect_shells())
}

#[tauri::command]
pub async fn get_platform() -> GraftResult<PlatformInfo> {
    Ok(get_platform_info())
}

#[tauri::command]
pub async fn set_webview_zoom(window: tauri::WebviewWindow, zoom: f64) -> GraftResult<()> {
    let clamped = zoom.clamp(0.8, 2.0);
    window
        .set_zoom(clamped)
        .map_err(|e| crate::error::GraftError::Other(format!("Failed to set webview zoom: {e}")))
}

#[tauri::command]
pub async fn pty_spawn(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    shell_id: Option<String>,
    cols: u16,
    rows: u16,
    on_data: Channel<Vec<u8>>,
) -> GraftResult<PtySpawnInfo> {
    let session = state.sessions.get(&repo_id).await?;
    state.pty.spawn(
        app,
        repo_id,
        &session.path,
        shell_id.as_deref(),
        cols,
        rows,
        on_data,
    )
}

#[tauri::command]
pub async fn pty_write(
    state: State<'_, AppState>,
    pty_id: String,
    data: Vec<u8>,
) -> GraftResult<()> {
    state.pty.write(&pty_id, &data)
}

#[tauri::command]
pub async fn pty_resize(
    state: State<'_, AppState>,
    pty_id: String,
    cols: u16,
    rows: u16,
) -> GraftResult<()> {
    state.pty.resize(&pty_id, cols, rows)
}

#[tauri::command]
pub async fn pty_kill(state: State<'_, AppState>, pty_id: String) -> GraftResult<()> {
    state.pty.kill(&pty_id);
    Ok(())
}

#[tauri::command]
pub async fn get_external_tools_status(
    state: State<'_, AppState>,
    repo_id: Option<String>,
) -> GraftResult<ExternalToolsStatus> {
    let cwd = if let Some(id) = repo_id {
        state.sessions.get(&id).await.ok().map(|s| s.path.clone())
    } else {
        None
    };
    tools::get_external_tools_status(cwd.as_deref()).await
}

#[tauri::command]
pub async fn write_git_tool_config(
    state: State<'_, AppState>,
    repo_id: Option<String>,
    global: bool,
    kind: String,
    tool_id: String,
    custom_cmd: Option<String>,
) -> GraftResult<()> {
    let cwd = if let Some(id) = repo_id {
        state.sessions.get(&id).await.ok().map(|s| s.path.clone())
    } else {
        None
    };
    tools::write_git_tool_config(cwd.as_deref(), global, &kind, &tool_id, custom_cmd.as_deref())
        .await
}

#[tauri::command]
pub async fn launch_external_diff(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    mode: String,
    commit_hash: Option<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let settings = state.config.load_settings().unwrap_or_default();
    let log = tools::launch_external_diff(
        Some(&repo_id),
        &session.path,
        &path,
        &mode,
        commit_hash.as_deref(),
        settings.external_diff_tool.as_deref(),
        settings.custom_diff_command.as_deref(),
    )?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn launch_external_merge(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let settings = state.config.load_settings().unwrap_or_default();
    let log = tools::launch_external_merge(
        Some(&repo_id),
        &session.path,
        &path,
        settings.external_merge_tool.as_deref(),
        settings.custom_merge_command.as_deref(),
    )?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn get_conflict_document(
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
) -> GraftResult<ConflictDocument> {
    let session = state.sessions.get(&repo_id).await?;
    conflicts::load_conflict_document(&session.path, &path)
}

#[tauri::command]
pub async fn apply_conflict_resolutions(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    choices: Vec<ConflictChoice>,
    mark_resolved: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    if let Some(log) = conflicts::apply_conflict_resolutions(
        Some(&repo_id),
        &session.path,
        &path,
        &choices,
        mark_resolved,
    )
    .await?
    {
        record_user_log(&app, Some(&session), log).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn resolve_conflict_whole_file(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    strategy: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let logs =
        conflicts::resolve_conflict_whole_file(Some(&repo_id), &session.path, &path, &strategy)
            .await?;
    for l in logs {
        record_user_log(&app, Some(&session), l).await;
    }
    Ok(())
}

#[tauri::command]
pub async fn run_operation_action(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    kind: String,
    action: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = conflicts::run_operation_action(Some(&repo_id), &session.path, &kind, &action).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

// ============================================================================
// Milestone 4: Interactive Rebase, Stashes, Worktrees, Submodules, History/Blame/Reflog
// ============================================================================

#[tauri::command]
pub async fn prepare_interactive_rebase(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    base_hash: String,
) -> GraftResult<Vec<RebaseCommitItem>> {
    let session = state.sessions.get(&repo_id).await?;
    let (items, log) =
        rebase::prepare_interactive_rebase(Some(&repo_id), &session.path, &base_hash).await?;
    record_log(&app, Some(&session), log).await;
    Ok(items)
}

#[tauri::command]
pub async fn execute_interactive_rebase(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    base_hash: String,
    entries: Vec<RebasePlanEntry>,
    autosquash: bool,
    rebase_merges: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = rebase::execute_interactive_rebase(
        Some(&repo_id),
        &session.path,
        &base_hash,
        &entries,
        autosquash,
        rebase_merges,
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn cherry_pick_commit(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    hash: String,
    no_commit: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::cherry_pick_commit(Some(&repo_id), &session.path, &hash, no_commit).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn revert_commit(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    hash: String,
    no_commit: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::revert_commit(Some(&repo_id), &session.path, &hash, no_commit).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn reset_to_commit(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    hash: String,
    mode: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = ops::reset_to_commit(Some(&repo_id), &session.path, &hash, &mode).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn list_stashes(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<Vec<StashItem>> {
    let session = state.sessions.get(&repo_id).await?;
    let (items, log) = extras::list_stashes(Some(&repo_id), &session.path).await?;
    record_log(&app, Some(&session), log).await;
    Ok(items)
}

#[tauri::command]
pub async fn create_stash(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    message: Option<String>,
    include_untracked: bool,
    keep_index: bool,
    paths: Option<Vec<String>>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = extras::create_stash(
        Some(&repo_id),
        &session.path,
        message.as_deref(),
        include_untracked,
        keep_index,
        paths.as_deref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn apply_stash(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    ref_name: String,
    pop: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = extras::apply_stash(Some(&repo_id), &session.path, &ref_name, pop).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn drop_stash(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    ref_name: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = extras::drop_stash(Some(&repo_id), &session.path, &ref_name).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn branch_from_stash(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    branch_name: String,
    ref_name: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log =
        extras::branch_from_stash(Some(&repo_id), &session.path, &branch_name, &ref_name).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn list_worktrees(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<Vec<WorktreeItem>> {
    let session = state.sessions.get(&repo_id).await?;
    let (items, log) = extras::list_worktrees(Some(&repo_id), &session.path).await?;
    record_log(&app, Some(&session), log).await;
    Ok(items)
}

#[tauri::command]
pub async fn add_worktree(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    branch: String,
    create_new_branch: bool,
    start_point: Option<String>,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = extras::add_worktree(
        Some(&repo_id),
        &session.path,
        &path,
        &branch,
        create_new_branch,
        start_point.as_deref(),
    )
    .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn remove_worktree(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    force: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = extras::remove_worktree(Some(&repo_id), &session.path, &path, force).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn prune_worktrees(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log = extras::prune_worktrees(Some(&repo_id), &session.path).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn list_submodules(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
) -> GraftResult<Vec<SubmoduleItem>> {
    let session = state.sessions.get(&repo_id).await?;
    let (items, log) = extras::list_submodules(Some(&repo_id), &session.path).await?;
    record_log(&app, Some(&session), log).await;
    Ok(items)
}

#[tauri::command]
pub async fn submodule_update(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: Option<String>,
    init: bool,
    recursive: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log =
        extras::submodule_update(Some(&repo_id), &session.path, path.as_deref(), init, recursive)
            .await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn submodule_sync(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: Option<String>,
    recursive: bool,
) -> GraftResult<()> {
    let session = state.sessions.get(&repo_id).await?;
    let _guard = session.write_lock.lock().await;
    let log =
        extras::submodule_sync(Some(&repo_id), &session.path, path.as_deref(), recursive).await?;
    record_user_log(&app, Some(&session), log).await;
    Ok(())
}

#[tauri::command]
pub async fn get_file_history(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    max_count: Option<usize>,
) -> GraftResult<Vec<FileHistoryEntry>> {
    let session = state.sessions.get(&repo_id).await?;
    let (items, log) =
        history::load_file_history(Some(&repo_id), &session.path, &path, max_count.unwrap_or(200))
            .await?;
    record_log(&app, Some(&session), log).await;
    Ok(items)
}

#[tauri::command]
pub async fn get_file_blame(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    path: String,
    rev: Option<String>,
) -> GraftResult<Vec<BlameLine>> {
    let session = state.sessions.get(&repo_id).await?;
    let (lines, log) =
        history::load_file_blame(Some(&repo_id), &session.path, &path, rev.as_deref()).await?;
    record_log(&app, Some(&session), log).await;
    Ok(lines)
}

#[tauri::command]
pub async fn get_reflog(
    app: AppHandle,
    state: State<'_, AppState>,
    repo_id: String,
    max_count: Option<usize>,
) -> GraftResult<Vec<ReflogEntry>> {
    let session = state.sessions.get(&repo_id).await?;
    let (entries, log) =
        history::load_reflog(Some(&repo_id), &session.path, max_count.unwrap_or(150)).await?;
    record_log(&app, Some(&session), log).await;
    Ok(entries)
}
