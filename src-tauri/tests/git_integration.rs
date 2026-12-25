use graft_lib::config::{
    AppSettings, ConfigStore, CustomThemeDefinition, KeybindingsConfig, OpenTabState, SessionState,
};
use graft_lib::git::conflicts::{
    apply_conflict_resolutions, load_conflict_document, parse_conflict_text,
    reconstruct_resolved_text, resolve_conflict_whole_file, run_operation_action, ConflictChoice,
};
use graft_lib::git::diff::{expand_diff_context, load_commit_detail, load_commit_file_diff};
use graft_lib::git::extras;
use graft_lib::git::graph::{stream_commit_graph, GraphFilter, GraphRow};
use graft_lib::git::history::{load_file_blame, load_file_history, load_reflog};
use graft_lib::git::ops;
use graft_lib::git::patch::{apply_hunk_or_lines, PatchAction};
use graft_lib::git::rebase::{
    build_rebase_todo_and_messages, prepare_interactive_rebase, RebasePlanEntry,
};
use graft_lib::git::refs::{load_refs, resolve_repo_root};
use graft_lib::git::status::{load_working_file_diff, load_working_tree_status};
use graft_lib::git::tools::{
    detect_tool_presets, get_external_tools_status, write_git_tool_config,
};
use graft_lib::pty::shells::detect_shells;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use tokio::sync::{watch, RwLock};

fn git(cwd: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .current_dir(cwd)
        .args(args)
        .output()
        .expect("failed to execute git");
    assert!(
        out.status.success(),
        "git {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn setup_test_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("create tempdir");
    let root = dir.path();

    git(root, &["init", "-b", "main"]);
    git(root, &["config", "user.name", "Graft Tester"]);
    git(root, &["config", "user.email", "tester@graft.dev"]);

    // Commit 1: multi-line Rust source file so we can test diff, syntect tokens, and context expansion
    let initial_rs = (1..=30)
        .map(|i| format!("// line {i}\nfn helper_{i}() -> usize {{ {i} }}\n"))
        .collect::<String>();
    fs::write(root.join("src_sample.rs"), &initial_rs).unwrap();
    fs::write(root.join("notes.txt"), "hello world\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "Initial commit"]);

    // Feature branch with commit
    git(root, &["checkout", "-b", "feature/ui"]);
    fs::write(root.join("feature.rs"), "pub fn greet() -> &'static str { \"hi\" }\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "Add feature greet helper"]);

    // Diverging commit on main modifying line near bottom of src_sample.rs
    git(root, &["checkout", "main"]);
    let updated_rs = initial_rs.replace(
        "fn helper_28() -> usize { 28 }",
        "fn helper_28() -> usize { 2800 }",
    );
    fs::write(root.join("src_sample.rs"), updated_rs).unwrap();
    git(root, &["add", "src_sample.rs"]);
    git(root, &["commit", "-m", "Update helper_28 return value\n\nDetailed commit body here."]);

    // Merge feature branch into main (creating a 2-parent merge commit)
    git(root, &["merge", "--no-ff", "feature/ui", "-m", "Merge feature/ui into main"]);
    git(root, &["tag", "v0.1.0"]);

    dir
}

#[tokio::test]
async fn test_repo_validation_refs_and_streaming_graph() {
    let dir = setup_test_repo();
    let root = dir.path();

    // Validate root resolution
    let (resolved, is_bare, _log) = resolve_repo_root(root).await.expect("valid repo");
    assert!(!is_bare);
    assert_eq!(
        fs::canonicalize(&resolved).unwrap(),
        fs::canonicalize(root).unwrap()
    );

    // Non-repo should error
    let non_repo = tempfile::tempdir().unwrap();
    assert!(resolve_repo_root(non_repo.path()).await.is_err());

    // Load refs
    let (refs, logs) = load_refs(Some("r1"), root).await.expect("load refs");
    assert!(!logs.is_empty());
    assert_eq!(refs.head_ref.as_deref(), Some("main"));
    assert!(!refs.is_detached);
    assert!(refs.local_branches.iter().any(|b| b.short_name == "main" && b.is_head));
    assert!(refs.local_branches.iter().any(|b| b.short_name == "feature/ui"));
    assert!(refs.tags.iter().any(|t| t.short_name == "v0.1.0"));

    // Stream commit graph with Rust lane layout
    let sink: Arc<RwLock<Vec<GraphRow>>> = Arc::new(RwLock::new(Vec::new()));
    let (_tx, rx) = watch::channel(false);
    let filter = GraphFilter {
        ref_name: None,
        search: None,
        author: None,
        path: None,
        max_count: None,
    };

    let (total, max_lanes, log_entry) =
        stream_commit_graph(Some("r1"), root, &filter, rx, Some(sink.clone()), |_, _, _| {})
            .await
            .expect("stream graph");

    assert_eq!(total, 4);
    assert!(max_lanes >= 2, "merge history should use at least 2 lanes");
    assert!(log_entry.success);

    let rows = sink.read().await;
    assert_eq!(rows.len(), 4);
    // Top commit is merge commit with 2 parents and 2 outgoing bottom edges
    assert_eq!(rows[0].subject, "Merge feature/ui into main");
    assert_eq!(rows[0].parents.len(), 2);
    assert!(rows[0].bottom_edges.len() >= 2);
    assert!(rows[0].refs.iter().any(|b| b.kind == "head" && b.name == "main"));
    assert!(rows[0].refs.iter().any(|b| b.kind == "tag" && b.name == "v0.1.0"));
}

#[tokio::test]
async fn test_commit_detail_syntect_diff_word_highlights_and_context_expand() {
    let dir = setup_test_repo();
    let root = dir.path();

    // Find the commit that modified src_sample.rs (HEAD~1 on first-parent chain)
    let target_hash = git(root, &["rev-parse", "HEAD~1"]);

    let (detail, _logs) = load_commit_detail(Some("r1"), root, &target_hash)
        .await
        .expect("commit detail");
    assert_eq!(detail.subject, "Update helper_28 return value");
    assert!(detail.body.contains("Detailed commit body here."));
    assert_eq!(detail.files.len(), 1);
    assert_eq!(detail.files[0].path, "src_sample.rs");
    assert_eq!(detail.files[0].status, "M");
    assert_eq!(detail.files[0].additions, 1);
    assert_eq!(detail.files[0].deletions, 1);

    // Load syntax-highlighted diff with word-level intraline highlights
    let (file_diff, _diff_log) = load_commit_file_diff(
        Some("r1"),
        root,
        &target_hash,
        "src_sample.rs",
        None,
        3,
        false,
    )
    .await
    .expect("file diff");

    assert!(!file_diff.is_binary);
    assert_eq!(file_diff.total_additions, 1);
    assert_eq!(file_diff.total_deletions, 1);
    assert_eq!(file_diff.hunks.len(), 1);

    let hunk = &file_diff.hunks[0];
    let del_line = hunk.lines.iter().find(|l| l.kind == "del").expect("del line");
    let add_line = hunk.lines.iter().find(|l| l.kind == "add").expect("add line");

    // Verify syntect produced semantic non-plain tokens (e.g. `kw` for `fn`, `num` for `2800`)
    assert!(
        add_line.tokens.iter().any(|t| t.cls == "kw"),
        "expected Rust keyword token in {:?}",
        add_line.tokens
    );
    assert!(
        add_line.tokens.iter().any(|t| t.cls == "num"),
        "expected Rust numeric token in {:?}",
        add_line.tokens
    );
    // Verify intraline word diff highlighted `28` vs `2800`
    assert!(!del_line.word_highlights.is_empty());
    assert!(!add_line.word_highlights.is_empty());

    // Expand context above hunk (lines 1..=5)
    let (expanded, _exp_log) =
        expand_diff_context(Some("r1"), root, &target_hash, "src_sample.rs", 1, 5, 0)
            .await
            .expect("expand context");
    assert_eq!(expanded.len(), 5);
    assert_eq!(expanded[0].new_line, Some(1));
    assert_eq!(expanded[0].content, "// line 1");
    assert!(expanded[0].tokens.iter().any(|t| t.cls == "cmt"));
}

#[test]
fn test_config_store_roundtrip_and_custom_themes() {
    let dir = tempfile::tempdir().unwrap();
    let store = ConfigStore::with_root(dir.path().to_path_buf()).unwrap();

    // Settings round-trip
    let mut settings = AppSettings::default();
    assert!(settings.sidebar_open);
    settings.theme = "nord".into();
    settings.ui_zoom = 1.25;
    settings.sidebar_open = false;
    store.save_settings(&settings).unwrap();
    let loaded = store.load_settings().unwrap();
    assert_eq!(loaded.theme, "nord");
    assert!((loaded.ui_zoom - 1.25).abs() < 0.001);
    assert!(!loaded.sidebar_open);

    // Session round-trip
    let session = SessionState {
        open_tabs: vec![OpenTabState {
            path: "C:/coding/Graft".into(),
            name: "Graft".into(),
        }],
        active_tab_path: Some("C:/coding/Graft".into()),
        recent_repos: vec!["C:/coding/Graft".into()],
        sidebar_width: Some(260),
        detail_height_ratio: Some(0.45),
        bottom_drawer_open: Some(true),
        bottom_drawer_height: Some(220),
    };
    store.save_session(&session).unwrap();
    let loaded_sess = store.load_session().unwrap();
    assert_eq!(loaded_sess.open_tabs.len(), 1);
    assert_eq!(loaded_sess.active_tab_path.as_deref(), Some("C:/coding/Graft"));

    // Custom drop-in theme loading
    let mut tokens = BTreeMap::new();
    tokens.insert("--bg-canvas".into(), "#101018".into());
    let custom = CustomThemeDefinition {
        id: "midnight".into(),
        name: "Midnight Custom".into(),
        base: "dark".into(),
        tokens,
    };
    fs::write(
        store.root_dir().join("themes").join("midnight.json"),
        serde_json::to_string_pretty(&custom).unwrap(),
    )
    .unwrap();

    let themes = store.load_custom_themes().unwrap();
    assert_eq!(themes.len(), 1);
    assert_eq!(themes[0].id, "midnight");

    // Sample theme export + reload
    let exported = store.export_sample_theme().unwrap();
    assert!(Path::new(&exported).exists());
    let themes_after = store.load_custom_themes().unwrap();
    assert!(themes_after.iter().any(|t| t.id == "custom-emerald"));

    // Keybindings round-trip
    let mut overrides = BTreeMap::new();
    overrides.insert("repo.refresh".into(), "ctrl+r".into());
    let kb = KeybindingsConfig {
        preset: "git-extensions".into(),
        overrides,
    };
    store.save_keybindings(&kb).unwrap();
    let loaded_kb = store.load_keybindings().unwrap();
    assert_eq!(loaded_kb.preset, "git-extensions");
    assert_eq!(
        loaded_kb.overrides.get("repo.refresh").map(String::as_str),
        Some("ctrl+r")
    );
}

#[tokio::test]
async fn test_working_tree_status_and_hunk_line_staging_unstaging_discard() {
    let dir = setup_test_repo();
    let root = dir.path();

    // Edit two distant locations in src_sample.rs to create 2 separate hunks, plus add an untracked file
    let orig = fs::read_to_string(root.join("src_sample.rs")).unwrap();
    let modified = orig
        .replace("fn helper_2() -> usize { 2 }", "fn helper_2() -> usize { 200 }")
        .replace(
            "fn helper_25() -> usize { 25 }",
            "fn helper_25() -> usize { 250 }\nfn extra_line_a() {}\nfn extra_line_b() {}",
        );
    fs::write(root.join("src_sample.rs"), &modified).unwrap();
    fs::write(root.join("new_untracked.rs"), "pub const X: u32 = 42;\n").unwrap();

    // 1. Check status
    let (status, _) = load_working_tree_status(Some("r1"), root).await.unwrap();
    assert_eq!(status.staged.len(), 0);
    assert_eq!(status.unstaged.len(), 2);
    assert!(status.unstaged.iter().any(|f| f.path == "src_sample.rs" && !f.untracked));
    assert!(status.unstaged.iter().any(|f| f.path == "new_untracked.rs" && f.untracked));

    // 2. Preview untracked file diff with syntect tokens
    let (untracked_diff, _) =
        load_working_file_diff(Some("r1"), root, "new_untracked.rs", None, false, true, 3, false)
            .await
            .unwrap();
    assert_eq!(untracked_diff.total_additions, 1);
    assert!(untracked_diff.hunks[0].lines[0]
        .tokens
        .iter()
        .any(|t| t.cls == "kw"));

    // 3. Preview unstaged diff for src_sample.rs -> should have 2 hunks
    let (diff_before, _) =
        load_working_file_diff(Some("r1"), root, "src_sample.rs", None, false, false, 3, false)
            .await
            .unwrap();
    assert_eq!(diff_before.hunks.len(), 2);

    // 4. Stage ONLY hunk 0
    apply_hunk_or_lines(
        Some("r1"),
        root,
        "src_sample.rs",
        None,
        0,
        None,
        3,
        PatchAction::Stage,
    )
    .await
    .unwrap();

    let (status_after_hunk0, _) = load_working_tree_status(Some("r1"), root).await.unwrap();
    assert_eq!(status_after_hunk0.staged.len(), 1);
    let (staged_diff, _) =
        load_working_file_diff(Some("r1"), root, "src_sample.rs", None, true, false, 3, false)
            .await
            .unwrap();
    assert_eq!(staged_diff.hunks.len(), 1);
    assert!(staged_diff.hunks[0]
        .lines
        .iter()
        .any(|l| l.content.contains("200")));

    // 5. Partial-line staging: stage ONLY `fn extra_line_a() {}` from remaining unstaged hunk 0
    let (remaining_unstaged, _) =
        load_working_file_diff(Some("r1"), root, "src_sample.rs", None, false, false, 3, false)
            .await
            .unwrap();
    assert_eq!(remaining_unstaged.hunks.len(), 1);
    let extra_a_idx = remaining_unstaged.hunks[0]
        .lines
        .iter()
        .position(|l| l.kind == "add" && l.content == "fn extra_line_a() {}")
        .expect("find extra_line_a");

    apply_hunk_or_lines(
        Some("r1"),
        root,
        "src_sample.rs",
        None,
        0,
        Some(&[extra_a_idx]),
        3,
        PatchAction::Stage,
    )
    .await
    .unwrap();

    // Verify staged diff now contains extra_line_a but NOT extra_line_b
    let (staged_after_line, _) =
        load_working_file_diff(Some("r1"), root, "src_sample.rs", None, true, false, 3, false)
            .await
            .unwrap();
    let staged_text: String = staged_after_line
        .hunks
        .iter()
        .flat_map(|h| h.lines.iter().map(|l| l.content.as_str()))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(staged_text.contains("extra_line_a"));
    assert!(!staged_text.contains("extra_line_b"));

    // 6. Unstage hunk 0 back to working tree
    apply_hunk_or_lines(
        Some("r1"),
        root,
        "src_sample.rs",
        None,
        0,
        None,
        3,
        PatchAction::Unstage,
    )
    .await
    .unwrap();

    // 7. Discard hunk 0 in working tree and delete untracked file cleanly
    apply_hunk_or_lines(
        Some("r1"),
        root,
        "src_sample.rs",
        None,
        0,
        None,
        3,
        PatchAction::Discard,
    )
    .await
    .unwrap();
    ops::discard_files(Some("r1"), root, &[], &["new_untracked.rs".to_string()])
        .await
        .unwrap();
    assert!(!root.join("new_untracked.rs").exists());
}

#[tokio::test]
async fn test_commit_amend_branch_tag_and_local_remote_sync() {
    let dir = setup_test_repo();
    let root = dir.path();

    // Create branch, commit with sign-off, then amend
    ops::create_branch(Some("r1"), root, "feat/write-ops", None, true)
        .await
        .unwrap();
    fs::write(root.join("write_test.txt"), "v1\n").unwrap();
    ops::stage_files(Some("r1"), root, &["write_test.txt".to_string()])
        .await
        .unwrap();
    ops::create_commit(Some("r1"), root, "Add write test", false, true, false)
        .await
        .unwrap();

    let last_msg = ops::get_last_commit_message(Some("r1"), root)
        .await
        .unwrap()
        .unwrap();
    assert!(last_msg.contains("Add write test"));
    assert!(last_msg.contains("Signed-off-by: Graft Tester"));

    ops::create_commit(Some("r1"), root, "Add write test (amended)", true, false, false)
        .await
        .unwrap();
    let amended_msg = ops::get_last_commit_message(Some("r1"), root)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(amended_msg, "Add write test (amended)");

    // Rename branch, merge into main, delete branch, create/delete tag
    ops::rename_branch(Some("r1"), root, "feat/write-ops", "feat/renamed")
        .await
        .unwrap();
    ops::checkout_ref(Some("r1"), root, "main", None).await.unwrap();
    ops::merge_branch(Some("r1"), root, "feat/renamed", true)
        .await
        .unwrap();
    ops::delete_branch(Some("r1"), root, "feat/renamed", false)
        .await
        .unwrap();
    ops::create_tag(Some("r1"), root, "v0.2.0", None, Some("Milestone 2 tag"))
        .await
        .unwrap();
    ops::delete_tag(Some("r1"), root, "v0.2.0").await.unwrap();

    // End-to-end local bare remote: push -> clone -> commit/push in clone -> fetch/pull in origin repo
    let bare_dir = tempfile::tempdir().unwrap();
    git(bare_dir.path(), &["init", "--bare", "-b", "main"]);
    let bare_url = bare_dir.path().to_string_lossy().into_owned();
    git(root, &["remote", "add", "origin", &bare_url]);

    let (remotes, _) = ops::list_remotes(Some("r1"), root).await.unwrap();
    assert_eq!(remotes.len(), 1);
    assert_eq!(remotes[0].name, "origin");

    ops::push_remote(Some("r1"), root, Some("origin"), Some("main"), true, false, false, None)
        .await
        .unwrap();

    let clone_parent = tempfile::tempdir().unwrap();
    let clone_dest = clone_parent.path().join("cloned-repo");
    ops::clone_repository(&bare_url, &clone_dest, None).await.unwrap();
    git(&clone_dest, &["config", "user.name", "Clone User"]);
    git(&clone_dest, &["config", "user.email", "clone@graft.dev"]);
    fs::write(clone_dest.join("from_clone.txt"), "remote sync works\n").unwrap();
    ops::stage_all(None, &clone_dest).await.unwrap();
    ops::create_commit(None, &clone_dest, "Commit from clone", false, false, false)
        .await
        .unwrap();
    ops::push_remote(None, &clone_dest, Some("origin"), Some("main"), false, false, false, None)
        .await
        .unwrap();

    ops::fetch_remote(Some("r1"), root, Some("origin"), true, None)
        .await
        .unwrap();
    ops::pull_remote(Some("r1"), root, None, None, false, None)
        .await
        .unwrap();
    assert!(root.join("from_clone.txt").exists());
}

#[tokio::test]
async fn test_conflict_parsing_hunk_resolution_and_merge_continue() {
    // 1. Unit check on diff3 conflict markers & CRLF preservation
    let raw_crlf = "top\r\n<<<<<<< HEAD\r\nours_a\r\n||||||| base\r\norig_a\r\n=======\r\ntheirs_a\r\n>>>>>>> topic\r\nmid\r\n<<<<<<< HEAD\r\nours_b\r\n=======\r\ntheirs_b\r\n>>>>>>> topic\r\nend\r\n";
    let parsed = parse_conflict_text("demo.txt", raw_crlf);
    assert_eq!(parsed.conflict_count, 2);
    assert_eq!(parsed.eol, "\r\n");

    let resolved_text = reconstruct_resolved_text(
        &parsed,
        &[
            ConflictChoice {
                id: 0,
                resolution: "both-ours-first".into(),
                custom_text: None,
            },
            ConflictChoice {
                id: 1,
                resolution: "theirs".into(),
                custom_text: None,
            },
        ],
    );
    assert_eq!(
        resolved_text,
        "top\r\nours_a\r\ntheirs_a\r\nmid\r\ntheirs_b\r\nend\r\n"
    );

    // 2. Real merge conflict in a temporary Git repo
    let dir = setup_test_repo();
    let root = dir.path();

    fs::write(root.join("conflict_a.txt"), "line1\nshared\nline3\n").unwrap();
    fs::write(root.join("conflict_b.txt"), "base_b\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "Add conflict base files"]);

    git(root, &["checkout", "-b", "branch-theirs"]);
    fs::write(root.join("conflict_a.txt"), "line1\ntheirs_val\nline3\n").unwrap();
    fs::write(root.join("conflict_b.txt"), "theirs_b\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "Theirs edits"]);

    git(root, &["checkout", "main"]);
    fs::write(root.join("conflict_a.txt"), "line1\nours_val\nline3\n").unwrap();
    fs::write(root.join("conflict_b.txt"), "ours_b\n").unwrap();
    git(root, &["add", "."]);
    git(root, &["commit", "-m", "Ours edits"]);

    // Merge intentionally produces conflicts
    let merge_res = ops::merge_branch(Some("r1"), root, "branch-theirs", false).await;
    assert!(merge_res.is_err(), "merge should pause on conflicts");

    let (status, _) = load_working_tree_status(Some("r1"), root).await.unwrap();
    assert_eq!(status.operation.kind, "merge");
    assert_eq!(status.conflicted.len(), 2);

    // Resolve conflict_a.txt via built-in hunk picker (both-ours-first)
    let doc_a = load_conflict_document(root, "conflict_a.txt").unwrap();
    assert_eq!(doc_a.conflict_count, 1);
    apply_conflict_resolutions(
        Some("r1"),
        root,
        "conflict_a.txt",
        &[ConflictChoice {
            id: 0,
            resolution: "both-ours-first".into(),
            custom_text: None,
        }],
        true,
    )
    .await
    .unwrap();

    // Resolve conflict_b.txt via whole-file strategy ("theirs")
    resolve_conflict_whole_file(Some("r1"), root, "conflict_b.txt", "theirs")
        .await
        .unwrap();

    let (status_resolved, _) = load_working_tree_status(Some("r1"), root).await.unwrap();
    assert_eq!(status_resolved.conflicted.len(), 0);
    assert_eq!(status_resolved.operation.kind, "merge");

    // Continue the merge cleanly
    run_operation_action(Some("r1"), root, "merge", "continue")
        .await
        .unwrap();

    let (status_done, _) = load_working_tree_status(Some("r1"), root).await.unwrap();
    assert_eq!(status_done.operation.kind, "none");
    assert!(fs::read_to_string(root.join("conflict_a.txt"))
        .unwrap()
        .replace("\r\n", "\n")
        .contains("ours_val\ntheirs_val"));
    assert_eq!(
        fs::read_to_string(root.join("conflict_b.txt")).unwrap().trim(),
        "theirs_b"
    );
}

#[tokio::test]
async fn test_shell_discovery_and_external_tools_config() {
    let shells = detect_shells();
    assert!(!shells.is_empty(), "expected at least one shell on host OS");
    assert_eq!(
        shells.iter().filter(|s| s.is_default).count(),
        1,
        "exactly one shell should be marked default"
    );

    let presets = detect_tool_presets();
    assert!(presets.len() >= 7);

    let dir = setup_test_repo();
    write_git_tool_config(Some(dir.path()), false, "diff", "vscode", None)
        .await
        .unwrap();
    let status = get_external_tools_status(Some(dir.path())).await.unwrap();
    assert_eq!(status.git_diff_tool.as_deref(), Some("vscode"));
}

#[tokio::test]
async fn test_stashes_worktrees_cherry_pick_revert_and_reset() {
    let dir = setup_test_repo();
    let root = dir.path();

    // 1. Stash lifecycle (including untracked file)
    fs::write(root.join("notes.txt"), "stashed change\n").unwrap();
    fs::write(root.join("untracked_stash.txt"), "hello stash\n").unwrap();
    extras::create_stash(Some("r1"), root, Some("WIP stash test"), true, false, None)
        .await
        .unwrap();

    let (stashes, _) = extras::list_stashes(Some("r1"), root).await.unwrap();
    assert_eq!(stashes.len(), 1);
    assert!(stashes[0].message.contains("WIP stash test"));
    assert!(!root.join("untracked_stash.txt").exists());

    // Apply stash (keep in list), verify restored, then drop stash
    extras::apply_stash(Some("r1"), root, "stash@{0}", false)
        .await
        .unwrap();
    assert!(root.join("untracked_stash.txt").exists());
    extras::drop_stash(Some("r1"), root, "stash@{0}").await.unwrap();
    let (stashes_after, _) = extras::list_stashes(Some("r1"), root).await.unwrap();
    assert!(stashes_after.is_empty());

    // Clean working tree before worktree/reset tests
    git(root, &["checkout", "--", "notes.txt"]);
    fs::remove_file(root.join("untracked_stash.txt")).unwrap();

    // 2. Worktree lifecycle
    let wt_parent = tempfile::tempdir().unwrap();
    let wt_path = wt_parent.path().join("linked-wt");
    let wt_str = wt_path.to_string_lossy().into_owned();
    extras::add_worktree(Some("r1"), root, &wt_str, "wt-branch", true, None)
        .await
        .unwrap();

    let (worktrees, _) = extras::list_worktrees(Some("r1"), root).await.unwrap();
    assert_eq!(worktrees.len(), 2);
    assert!(worktrees.iter().any(|w| w.branch.as_deref() == Some("wt-branch")));

    extras::remove_worktree(Some("r1"), root, &wt_str, false)
        .await
        .unwrap();
    extras::prune_worktrees(Some("r1"), root).await.unwrap();

    // 3. Cherry-pick, Revert, and Reset
    git(root, &["checkout", "-b", "side-branch"]);
    fs::write(root.join("picked.txt"), "from side\n").unwrap();
    git(root, &["add", "picked.txt"]);
    git(root, &["commit", "-m", "Commit to cherry-pick"]);
    let pick_hash = git(root, &["rev-parse", "HEAD"]);

    git(root, &["checkout", "main"]);
    let before_head = git(root, &["rev-parse", "HEAD"]);
    ops::cherry_pick_commit(Some("r1"), root, &pick_hash, false)
        .await
        .unwrap();
    assert!(root.join("picked.txt").exists());
    let picked_head = git(root, &["rev-parse", "HEAD"]);

    ops::revert_commit(Some("r1"), root, &picked_head, false)
        .await
        .unwrap();
    assert!(!root.join("picked.txt").exists());

    ops::reset_to_commit(Some("r1"), root, &before_head, "hard")
        .await
        .unwrap();
    assert_eq!(git(root, &["rev-parse", "HEAD"]), before_head);
}

#[tokio::test]
async fn test_file_history_follow_syntect_blame_reflog_and_rebase_plan() {
    let dir = setup_test_repo();
    let root = dir.path();

    // Rename notes.txt -> renamed_notes.txt and edit to test `--follow`
    git(root, &["mv", "notes.txt", "renamed_notes.txt"]);
    fs::write(root.join("renamed_notes.txt"), "hello world\nline two\n").unwrap();
    git(root, &["add", "renamed_notes.txt"]);
    git(root, &["commit", "-m", "Rename and update notes"]);

    let (history, _) = load_file_history(Some("r1"), root, "renamed_notes.txt", 50)
        .await
        .unwrap();
    assert!(history.len() >= 2, "expected --follow to find commits across rename");
    assert_eq!(history[0].file_path, "renamed_notes.txt");
    assert_eq!(history.last().unwrap().file_path, "notes.txt");

    // Blame on Rust file with syntect tokens
    let (blame, _) = load_file_blame(Some("r1"), root, "src_sample.rs", None)
        .await
        .unwrap();
    assert!(blame.len() >= 30);
    assert!(blame.iter().any(|l| l.tokens.iter().any(|t| t.cls == "kw")));
    assert!(blame[0].is_group_start);

    // Reflog entries
    let (reflog, _) = load_reflog(Some("r1"), root, 50).await.unwrap();
    assert!(!reflog.is_empty());
    assert_eq!(reflog[0].selector, "HEAD@{0}");

    // Prepare interactive rebase plan (oldest-first order) & verify todo/message builder
    let base_hash = git(root, &["rev-parse", "HEAD~2"]);
    let (rebase_commits, _) = prepare_interactive_rebase(Some("r1"), root, &base_hash)
        .await
        .unwrap();
    assert!(!rebase_commits.is_empty());

    let (todo, msgs) = build_rebase_todo_and_messages(&[
        RebasePlanEntry {
            hash: rebase_commits[0].hash.clone(),
            action: "reword".into(),
            subject: rebase_commits[0].subject.clone(),
            new_message: Some("Reworded message".into()),
        },
        RebasePlanEntry {
            hash: "deadbeef".into(),
            action: "drop".into(),
            subject: "Dropped commit".into(),
            new_message: None,
        },
    ]);
    assert!(todo.contains(&format!("reword {}", rebase_commits[0].hash)));
    assert!(todo.contains("drop deadbeef"));
    assert_eq!(msgs, vec!["Reworded message".to_string()]);
}

#[tokio::test]
async fn test_manage_remotes_add_edit_rename_pushurl_and_upstream() {
    let dir = setup_test_repo();
    let root = dir.path();

    let bare1 = tempfile::tempdir().unwrap();
    git(bare1.path(), &["init", "--bare", "-b", "main"]);
    let url1 = bare1.path().to_string_lossy().into_owned();

    let bare2 = tempfile::tempdir().unwrap();
    git(bare2.path(), &["init", "--bare", "-b", "main"]);
    let url2 = bare2.path().to_string_lossy().into_owned();

    // 1. Add remote with separate push URL
    ops::add_remote(Some("r1"), root, "origin", &url1, Some(&url2), false, None)
        .await
        .unwrap();
    let (remotes, _) = ops::list_remotes(Some("r1"), root).await.unwrap();
    assert_eq!(remotes.len(), 1);
    assert_eq!(remotes[0].name, "origin");
    assert_eq!(remotes[0].fetch_url, url1);
    assert_eq!(remotes[0].push_url, url2);

    // 2. Rename remote & collapse push URL back to fetch URL
    ops::update_remote(Some("r1"), root, "origin", "upstream", &url1, None)
        .await
        .unwrap();
    let (remotes2, _) = ops::list_remotes(Some("r1"), root).await.unwrap();
    assert_eq!(remotes2.len(), 1);
    assert_eq!(remotes2[0].name, "upstream");
    assert_eq!(remotes2[0].fetch_url, url1);
    assert_eq!(remotes2[0].push_url, url1);

    // 3. Push and test explicit upstream tracking set/unset
    ops::push_remote(Some("r1"), root, Some("upstream"), Some("main"), false, false, false, None)
        .await
        .unwrap();
    ops::fetch_remote(Some("r1"), root, Some("upstream"), true, None)
        .await
        .unwrap();
    ops::set_branch_upstream(Some("r1"), root, "main", Some("upstream/main"))
        .await
        .unwrap();
    let (status_tracked, _) = load_working_tree_status(Some("r1"), root).await.unwrap();
    assert_eq!(status_tracked.upstream.as_deref(), Some("upstream/main"));

    ops::set_branch_upstream(Some("r1"), root, "main", None)
        .await
        .unwrap();
    let (status_untracked, _) = load_working_tree_status(Some("r1"), root).await.unwrap();
    assert!(status_untracked.upstream.is_none());

    // 4. Remove remote
    ops::remove_remote(Some("r1"), root, "upstream").await.unwrap();
    let (remotes3, _) = ops::list_remotes(Some("r1"), root).await.unwrap();
    assert!(remotes3.is_empty());
}
