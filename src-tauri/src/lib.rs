pub mod commands;
pub mod config;
pub mod error;
pub mod git;
pub mod pty;
pub mod repo;
pub mod watcher;

use commands::AppState;
use config::ConfigStore;
use git::askpass::AskpassBroker;
use pty::manager::PtyManager;
use repo::session::RepoSessionManager;
use std::sync::Arc;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let config = ConfigStore::new().expect("Failed to initialize Graft config directory");
    let app_state = AppState {
        sessions: RepoSessionManager::new(),
        config,
        askpass: Arc::new(AskpassBroker::new()),
        pty: PtyManager::new(),
    };

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::open_repository,
            commands::close_repository,
            commands::get_repo_refs,
            commands::start_graph_stream,
            commands::get_graph_slice,
            commands::find_commit_row_index,
            commands::get_commit_detail,
            commands::get_commit_file_diff,
            commands::get_expanded_diff_context,
            commands::get_working_status,
            commands::get_working_file_diff,
            commands::stage_files,
            commands::stage_all,
            commands::unstage_files,
            commands::unstage_all,
            commands::discard_files,
            commands::apply_hunk_or_lines,
            commands::create_commit,
            commands::get_commit_template,
            commands::get_last_commit_message,
            commands::checkout_ref,
            commands::create_branch,
            commands::rename_branch,
            commands::delete_branch,
            commands::merge_branch,
            commands::create_tag,
            commands::delete_tag,
            commands::list_remotes,
            commands::add_remote,
            commands::update_remote,
            commands::remove_remote,
            commands::set_branch_upstream,
            commands::fetch_remote,
            commands::pull_remote,
            commands::push_remote,
            commands::clone_repository,
            commands::init_repository,
            commands::respond_askpass,
            commands::get_command_log,
            commands::clear_command_log,
            commands::load_settings,
            commands::save_settings,
            commands::load_session,
            commands::save_session,
            commands::load_custom_themes,
            commands::load_keybindings,
            commands::save_keybindings,
            commands::get_config_paths,
            commands::export_sample_theme,
            commands::open_path_in_os,
            commands::list_shells,
            commands::get_platform,
            commands::set_webview_zoom,
            commands::pty_spawn,
            commands::pty_write,
            commands::pty_resize,
            commands::pty_kill,
            commands::get_external_tools_status,
            commands::write_git_tool_config,
            commands::launch_external_diff,
            commands::launch_external_merge,
            commands::get_conflict_document,
            commands::apply_conflict_resolutions,
            commands::resolve_conflict_whole_file,
            commands::run_operation_action,
            commands::prepare_interactive_rebase,
            commands::execute_interactive_rebase,
            commands::cherry_pick_commit,
            commands::revert_commit,
            commands::reset_to_commit,
            commands::list_stashes,
            commands::create_stash,
            commands::apply_stash,
            commands::drop_stash,
            commands::branch_from_stash,
            commands::list_worktrees,
            commands::add_worktree,
            commands::remove_worktree,
            commands::prune_worktrees,
            commands::list_submodules,
            commands::submodule_update,
            commands::submodule_sync,
            commands::get_file_history,
            commands::get_file_blame,
            commands::get_reflog,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Graft");

    app.run(|app_handle, event| {
        if let tauri::RunEvent::Exit = event {
            let state = app_handle.state::<AppState>();
            state.pty.kill_all();
        }
    });
}
