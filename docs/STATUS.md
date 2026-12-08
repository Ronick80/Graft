# Graft — Project Status & Resume Guide

**Last Updated:** 2026-12-08  
**Current Version:** `0.1.0` (All 5 MVP milestones complete)  
**Branch:** `main` (`origin` → `https://github.com/Ronick80/Graft.git`)

---

## 1. Completed Milestones & Post-Milestone Polish

- [x] **Milestone 1 — Walking Skeleton & Read-Only Core:** Tauri v2 + Svelte 5 + Tailwind v4, semantic CSS-variable theming (5 built-in themes + OS sync), multi-repo tabs with `session.json` persistence, async Rust `git` CLI runner + bounded Git Command Log, streaming `git log` + Rust lane-layout engine, virtualized Commit Graph, Refs Sidebar, and custom virtualized `syntect` Diff Viewer (Unified + Split, word-level intraline diffs, `Ctrl+F` search, context expansion).
- [x] **Milestone 2 — Daily-Driver Write Workflows:** Working tree porcelain v2 status, hunk + arbitrary line-range patch synthesis (`git apply --cached --unidiff-zero` / `--reverse`), Commit composer (Amend, Sign-off, GPG Sign, `commit.template`), Branch/Tag/Remote ops, Clone/Init, debounced `.git/` watcher (`notify`), and `GIT_ASKPASS`/`SSH_ASKPASS` credential modal shim.
- [x] **Milestone 3 — Embedded Terminal, External Tools & Conflicts:** Native Windows ConPTY / Linux PTY via `portable-pty` + `xterm.js` (lazy per-repo multi-tab bottom drawer, shell auto-detection, `windowsPty` ConPTY scrollback preservation, debounced resize), `.gitconfig` + auto-detected External Diff/Merge tools, sticky operation banner, and built-in side-by-side Conflict Hunk Picker.
- [x] **Milestone 4 — Interactive Rebase & Power-User Git:** Visual drag-and-drop/hotkey Interactive Rebase Planner (`--graft-seq-editor` / `--graft-msg-editor` shims), Stashes (inline preview, apply/pop/branch/drop), Worktrees (manage + open in new tab), Submodules (status/update/sync + open in new tab), Cherry-pick/Revert/Reset, multi-field Graph Search (Message/Author/Path/SHA), File History (`--follow`), Blame (`syntect`), and Reflog.
- [x] **Milestone 5 — Keybindings, Custom Themes & Packaging/CI:** Click-to-record Keybindings Editor with conflict detection & `keybindings.json` persistence (*Modern Default* + *Git Extensions Classic* presets), visual theme swatch cards + live reload + sample custom theme export + OS folder launcher, code-split Vite chunks (`index`, `xterm`, `icons`), stripped thin-LTO Rust release profile, `README.md`, and cross-platform Windows/Linux GitHub Actions CI (`.github/workflows/ci.yml`).
- [x] **Daily-Driver UX Refinements Applied:**
  - Native WebView zoom (`set_webview_zoom`, `Ctrl+`/`Ctrl-`/`Ctrl+0`/`Ctrl+Scroll`) + proportional `rem`-based high-DPI typography matching Git Extensions at 100%.
  - Git Extensions-style artificial **Working directory** and **Commit index** rows inside the Commit Graph inspecting inline in the bottom detail panel.
  - Unstaged-on-top / Staged-on-bottom staging layout, separated Discard button, and `Ctrl+Click`/`Shift+Click`/`Ctrl+A` multi-file selection.
  - Compacted Git Extensions-style **File Tree** (`FileTreeList.svelte`) with dotted vertical indent guides, regex filter, Tree/Flat toggle, and folder-level staging across every file list.
  - Full **Manage Remotes** modal (`ManageRemotesModal.svelte`) + guided first-time **Push & Remote Tracking Setup** dialog (`PushModal.svelte`).

---

## 2. Quick Resume Commands (Windows PowerShell)

```powershell
# Run in dev mode (Vite HMR + Tauri Rust backend)
# Note: Use npm.cmd on this machine if PowerShell blocks npm.ps1
npm.cmd run tauri dev

# Frontend typecheck, unit tests (16 tests), and production build
npm.cmd run check
npm.cmd run test
npm.cmd run build

# Rust real-Git-repo integration tests (10 tests)
cd src-tauri
cargo test -- --nocapture

# Build standalone Windows release installer (NSIS / MSI)
cd ..
npm.cmd run tauri build
```

> **Environment Note:** Rust (`rustc 1.100.1` / `cargo`) was installed via `winget` (`Rustlang.Rustup`) with VS 2022 MSVC C++ Build Tools. If a terminal session does not yet have `~/.cargo/bin` on `PATH`, restart the shell or prepend `$env:USERPROFILE\.cargo\bin`.

---

## 3. Key Architecture Map

- **Architecture Spec:** `docs/architecture.md`
- **Rust Backend (`src-tauri/src/`):**
  - `main.rs` — Fast-path CLI shims (`--graft-askpass`, `--graft-seq-editor`, `--graft-msg-editor`) before Tauri GUI startup
  - `commands/mod.rs` + `lib.rs` — All Tauri IPC commands & lifecycle hooks
  - `git/` — `runner.rs`, `refs.rs`, `graph.rs`, `diff.rs`, `status.rs`, `patch.rs`, `ops.rs`, `askpass.rs`, `conflicts.rs`, `tools.rs`, `rebase.rs`, `extras.rs`, `history.rs`
  - `pty/` — `manager.rs` (`portable-pty` ConPTY/PTY), `shells.rs` (OS shell discovery + Windows build detection)
  - `watcher/mod.rs` — Debounced `.git/` + `.git/refs/` watcher (`notify`)
  - `config/mod.rs` — `settings.json`, `session.json`, `keybindings.json`, `themes/*.json`
  - `tests/git_integration.rs` — 10 end-to-end integration tests against real temporary Git repos
- **Svelte 5 Frontend (`src/`):**
  - `lib/ipc/client.ts` — Typed Tauri `invoke` / `Channel` / `listen` client
  - `lib/stores/app.svelte.ts` — Reactive rune store for tabs, graph, staging, terminals, settings, keybindings
  - `lib/commands/registry.ts` — Scoped command registry, keybinding matcher, presets, conflict detector
  - `lib/utils/` — `diff.ts`, `fileTree.ts`, `selection.ts`, `format.ts` (with Vitest suites)
  - `components/` — `graph/CommitGraph.svelte`, `diff/{CommitDetailPanel,DiffViewer,ConflictResolver}.svelte`, `staging/WorkingTreeView.svelte`, `common/FileTreeList.svelte`, `sidebar/RefsSidebar.svelte`, `terminal/{BottomDrawer,XtermPane,GitCommandLog}.svelte`, `rebase/InteractiveRebaseModal.svelte`, `history/{FileHistoryBlameModal,ReflogModal}.svelte`, `settings/KeybindingsEditor.svelte`, `modals/{AskpassModal,BranchTagModal,CloneInitModal,ManageRemotesModal,PushModal,StashModal,WorktreeModal}.svelte`

---

## 4. Suggested Next Steps for Tomorrow

1. **Daily-Driver Smoke Test & Packaging:** Run `npm.cmd run tauri build` to build and install the release Windows binary (`NSIS`/`MSI`) and test it on real multi-branch/submodule repos (like `projectVK`).
2. **Push Pending Local Commits (if any):** Verify `main` is synced with `origin/main` (using Graft's Push dialog!).
3. **Optional Next Enhancements (Post-v0.1.0):**
   - Linux Wayland/X11 smoke test (`AppImage` / `.deb`) via GitHub Actions or local Linux box.
   - Commit graph right-click actions on branches/tags directly on commit badges, or drag-and-drop branch checkout/merge.
   - Interactive search/filter inside the embedded terminal (`@xterm/addon-search`).
   - Optional "Open in New Window" multi-window tab tear-off.
