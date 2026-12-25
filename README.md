# Graft

**Graft** is a modern, low-memory, cross-platform (Windows + Linux) desktop Git client built from scratch with **Tauri v2 (Rust)** and **Svelte 5 + TypeScript**. It shells out directly to your native `git` CLI for 100% Git feature fidelity.

## Downloads

Pre-built binaries for Windows (portable `.exe`, NSIS setup `.exe`, `.msi`) and Linux (`.AppImage`, `.deb`) are published automatically on [GitHub Releases](https://github.com/Ronick80/Graft/releases/latest).

## Highlights

* **Multi-Repo Tabs & Git Extensions-Inspired UX:** Collapsible Refs/Stashes/Worktrees/Submodules sidebar, artificial **Working directory** and **Commit index** nodes right inside the commit graph, and compacted directory tree views across every file list.
* **High-Scale Commit Graph:** Incremental streaming `git log` + Rust-side lane/edge topology engine + virtualized rows built to handle 100k+ commit repositories smoothly.
* **Custom Virtualized Diff Viewer & Hunk/Line Staging:** Rust diff parser, word-level intraline highlights (`similar`), `syntect` semantic CSS tokenization for instant zero-reparse theme switching, Unified + Side-by-Side modes, `Ctrl+F` in-diff search, context expansion, and hunk + arbitrary line-range stage/unstage/discard.
* **Stable Embedded Terminal:** Native **ConPTY** on Windows and native **PTY** on Linux via `portable-pty` + `xterm.js` (zero ConEmu dependency), lazy-spawned per repo tab with multi-tab support and auto-detected shells.
* **Visual Interactive Rebase & Conflict Resolution:** Drag-and-drop / hotkey rebase planner (`GIT_SEQUENCE_EDITOR` & `GIT_EDITOR` shims), sticky merge/rebase/cherry-pick/revert operation banner, built-in conflict hunk picker (Ours/Theirs/Both), and external diff/merge tool integration (`.gitconfig` + auto-detected presets).
* **Full Daily-Driver Git Suite:** Stashes (inline diff preview, apply/pop/drop/branch), Worktrees (manage + open in new tab), Submodules (status/update/sync + open in new tab), Cherry-pick, Revert, Reset (Soft/Mixed/Hard), File History (`--follow`), Blame (`syntect`), Reflog, Clone/Init, `.git/` watcher, and `GIT_ASKPASS`/`SSH_ASKPASS` credential modal fallback.
* **Theming, High-DPI & Customizable Hotkeys:** 5 built-in themes + OS sync + drop-in custom JSON themes, native WebView zoom (`Ctrl+`/`Ctrl-`/`Ctrl+0`/`Ctrl+Scroll`), Command Palette (`Ctrl+Shift+P`), and visual click-to-record Keybindings editor with *Modern Default* and *Git Extensions Classic* presets.

## Development Prerequisites

* **Git** (`>= 2.30`)
* **Node.js** (`>= 20`)
* **Rust** (`rustup`, `rustc >= 1.78`, `cargo`)
* **Windows:** Visual Studio C++ Build Tools (MSVC) & Edge WebView2 (pre-installed on Windows 10/11)
* **Linux:** `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libappindicator3-dev`, `librsvg2-dev`, `libssl-dev`

## Commands

```bash
# Install frontend dependencies
npm install

# Run Graft in development mode (Vite HMR + Tauri Rust backend)
npm run tauri dev

# Type-check Svelte + TypeScript
npm run check

# Run frontend unit tests (Vitest)
npm run test

# Run Rust integration tests against real temporary Git repositories
cd src-tauri && cargo test

# Build a standalone portable Windows executable (outputs release/Graft.exe)
npm run build:exe
# Or directly in PowerShell/CMD without npm.ps1:
.\build-exe.cmd

# Build standalone Graft.exe + Windows NSIS setup installer (.exe) in release/
npm run build:installer

# Build release desktop installer (Windows NSIS/MSI or Linux AppImage/deb)
npm run tauri build

# Cut & publish a GitHub Release (syncs version, creates vX.Y.Z tag, pushes to trigger Release workflow)
npm run release -- 0.2.0
```

## Configuration Paths

Graft stores human-readable JSON configuration in your standard OS config directory (`%APPDATA%\graft` on Windows, `~/.config/graft` on Linux):

* `settings.json` — Theme, fonts, UI scale, diff defaults, shell & external tool preferences
* `keybindings.json` — Active keymap preset and custom shortcut overrides
* `session.json` — Open repository tabs, pane layouts, and recent repositories
* `themes/*.json` — Drop-in custom JSON themes (reloaded live from **Settings → Appearance**)

See [docs/architecture.md](docs/architecture.md) for the full architecture blueprint.
