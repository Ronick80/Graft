# Graft — Architecture & Implementation Plan

**Graft** is a modern, low-memory, cross-platform (Windows + Linux) desktop Git client built from scratch as a rock-solid replacement for Git Extensions. It pairs a **Tauri v2 (Rust)** backend that shells out directly to the `git` CLI with a lightweight **Svelte 5 + TypeScript** frontend.

---

## 1. Agreed Product & Architecture Decisions

| Area | Decision |
| --- | --- |
| **App Framework** | Tauri v2 (Rust backend + native WebView2 on Windows / WebKitGTK on Linux) |
| **Frontend Stack** | Svelte 5 (Runes) + TypeScript + Vite + Tailwind CSS v4 (mapped to CSS design tokens) |
| **Window & Layout** | Native OS titlebar (rock-solid across Windows & Linux Wayland/X11/tiling WMs), multi-repo tabs in one window (+ optional New Window), collapsible left refs sidebar, center commit graph / working-tree staging area, bottom/right diff & terminal panes |
| **Git Execution Engine** | Direct `git` CLI via async Rust runner (full Git fidelity), read-only **Git Command Log** tab, `GIT_ASKPASS` / `SSH_ASKPASS` modal fallback on top of system GCM / `ssh-agent` |
| **Commit Graph & Refresh** | Streaming `git log` with cancellation + Rust-side lane/edge graph layout (100k+ commits smoothly via virtualized rows & SVG/Canvas graph) + lightweight `.git/` watcher (`notify`) & window-focus working-tree refresh |
| **Diff & Staging Engine** | Custom virtualized Svelte diff viewer + Rust diff parser, word-level intraline diff, and `syntect` semantic CSS token classes; Unified + Side-by-Side modes, `Ctrl+F` in-diff search, context expansion, hunk & line stage/unstage/discard |
| **Interactive Rebase & Conflicts** | Visual drag-and-drop & hotkey rebase planner powered by Rust `GIT_SEQUENCE_EDITOR` / `GIT_EDITOR` shims + operation status banner with Ours/Theirs, External Merge Tool launch, and lightweight built-in conflict hunk picker (Ours/Theirs/Both) |
| **Embedded Terminal** | `portable-pty` (ConPTY on Windows / native PTY on Linux) + `xterm.js` (WebGL/Canvas + FitAddon); collapsible bottom drawer per repo tab, lazy-spawned, multiple shell sub-tabs, auto-detected Windows/Linux shells |
| **External Diff/Merge Tools** | Respects `.gitconfig` (`diff.tool` / `merge.tool`) by default via `git difftool`/`mergetool`, plus Settings auto-detection presets (VS Code, Beyond Compare, KDiff3, Meld, WinMerge, custom) able to write to `.gitconfig` or override in Graft |
| **Stashes, Worktrees, Submodules & Power Features** | Full daily-driver Git suite: Stashes (diff/apply/pop/drop/branch), Worktrees (manage + open in new tab), Submodules (status/update/sync + open in new tab), Commit Search/Filtering, File History, Blame, Reflog, Cherry-pick/Revert/Reset, Clone/Init |
| **Hotkeys & Navigation** | Scoped Command Registry + Command Palette (`Ctrl+Shift+P`) + click-to-record Keybindings UI backed by `keybindings.json` + switchable presets (*Modern Default* and *Git Extensions Classic*) |
| **Theming & High-DPI** | Semantic CSS-variable JSON themes (Dark, Light, High-Contrast, Catppuccin, Nord), OS light/dark sync, drop-in custom `.json` themes, independent UI/monospace font & zoom scaling |
| **Config & Session** | Human-readable JSON files in standard OS config dirs (`%APPDATA%\graft` / `~/.config/graft`) + automatic session restore of open repo tabs |

---

## 2. High-Level System Architecture

```mermaid
flowchart TB
    subgraph Frontend["Svelte 5 + TypeScript Webview"]
        UI["Workspace Shell & Multi-Repo Tabs"]
        Sidebar["Refs / Stashes / Worktrees / Submodules Sidebar"]
        Graph["Virtualized Commit Graph (SVG/Canvas Lanes)"]
        DiffView["Virtualized Diff & Hunk/Line Stager + Ctrl+F"]
        RebaseUI["Visual Interactive Rebase & Conflict Hunk Picker"]
        TermUI["xterm.js Bottom Drawer + Git Command Log"]
        CmdReg["Scoped Command Registry & Keybinding Engine"]
        ThemeMgr["CSS Token Theme Manager"]
    end

    subgraph IPC["Tauri v2 IPC (Commands + Streaming Channels + Events)"]
        Invoke["invoke() RPC"]
        Channels["tauri::ipc::Channel (Log/Diff/PTY Streams)"]
        Events["App Events (Watcher, Command Log, Askpass)"]
    end

    subgraph Backend["Rust Core (src-tauri)"]
        RepoMgr["Repo Session Manager (Per-Tab State & Cancellation)"]
        GitRunner["Async Git CLI Runner (tokio::process)"]
        GraphLayout["Rust Streaming Graph Lane Engine"]
        DiffEngine["Diff Parser + Word Diff + syntect Tokenizer + Patch Builder"]
        Shims["Helper Shims (GIT_SEQUENCE_EDITOR / GIT_EDITOR / GIT_ASKPASS)"]
        Watcher["Lightweight .git/ Watcher (notify + debounce)"]
        PtyMgr["PTY Manager (portable-pty: ConPTY / Linux PTY)"]
        ConfigStore["Config, Keybindings, Themes & Session Store"]
    end

    subgraph OS["Operating System & External Tools"]
        GitCLI["git CLI"]
        Shells["Shells (pwsh, Git Bash, cmd, bash, zsh)"]
        ExtTools["External Diff/Merge Tools"]
    end

    Frontend <--> IPC
    IPC <--> Backend
    GitRunner --> GitCLI
    Shims <--> GitCLI
    PtyMgr --> Shells
    GitRunner --> ExtTools
    Watcher -.-> OS
```

### Core Architectural Principles

1. **Heavy Lifting in Rust, Thin Rendering in Svelte:** Commit graph topology (lane assignment, branch rails, merge curves), unified diff parsing, intraline word diffs, syntax tokenization (`syntect`), and patch synthesis for partial line staging all execute in Rust. The webview receives compact, viewport-ready structs and renders only visible rows.
2. **Per-Repository Session Isolation:** Each open repository tab owns a `RepoSession` ID in Rust holding its working directory, active `git log` cancellation token, `.git/` watcher handle, and lazy-spawned PTY session IDs. Switching tabs never leaks state or drops running terminals.
3. **Zero Blocking UI & Safe Concurrency:** Read-only `git` commands (`log`, `diff`, `status`, `show`, `blame`) run concurrently with cancellation support (so rapid commit selection cancels stale diff processes), while mutating commands (`commit`, `stage`, `rebase`, `checkout`, `fetch`, `pull`, `push`) serialize per repository via a `tokio::sync::Mutex` to avoid `.git/index.lock` races.
4. **Full Git Fidelity via Helper Shims:** Rather than re-implementing Git internals, Graft uses tiny built-in CLI subcommands on the Graft binary itself (invoked via `GRAFT_SHIM_MODE=...` environment variables) for `GIT_SEQUENCE_EDITOR`, `GIT_EDITOR`, and `GIT_ASKPASS`/`SSH_ASKPASS`, communicating back to the running Graft instance over a local loopback/named-pipe IPC token.

---

## 3. Key Technical Designs

### 3.1 Git CLI Runner, Command Log & Askpass Shim
- **Process Execution:** Uses `tokio::process::Command` with `CREATE_NO_WINDOW` on Windows so no console windows flash. Always passes `-c color.ui=never` and `--no-optional-locks` on read-only status/diff commands to prevent lock contention with external terminals or IDEs.
- **Git Command Log:** Every executed command emits a `git-cmd-log` event (`id`, `repo_id`, `args`, `cwd`, `started_at`, `duration_ms`, `exit_code`, `stdout_tail`, `stderr_tail`) stored in a bounded ring buffer per repo tab and displayed in the read-only **Git Command Log** tab.
- **Askpass Fallback:** By default, Git uses the user's configured `credential.helper` (GCM) and `ssh-agent`. Graft sets `GIT_ASKPASS` and `SSH_ASKPASS` (with `SSH_ASKPASS_REQUIRE=prefer` when no TTY is attached) pointing to Graft's shim mode. If Git actually needs interactive input (e.g., an unlocked SSH key passphrase or HTTP token), the shim requests a prompt modal in the Graft UI and returns the entered secret over authenticated local IPC without persisting it to disk.

### 3.2 Streaming Commit Graph & Rust Lane Layout (100k+ Commits)
- **Streaming `git log`:** Runs `git log --all --topo-order` (or filtered refs/paths/search) with NUL-delimited (`%x00`) custom format fields (`hash`, `parents`, `author`, `email`, `author_time`, `refs`, `subject`).
- **Rust Lane Engine:** Processes commits incrementally as stdout lines stream in, assigning each commit a column lane, color slot, and incoming/outgoing edge descriptors (`Straight`, `MergeLeft`, `MergeRight`, `BranchOut`, `PassThrough`). Commits are stored in a Rust-side `Vec<GraphRow>` indexed by row number; the frontend requests windowed slices or receives streamed batches via `tauri::ipc::Channel`.
- **Virtualized Frontend:** Renders only visible rows (~40–60 DOM nodes regardless of whether the repo has 500 or 250,000 commits) with crisp high-DPI SVG/Canvas lane rails synced to CSS theme palette variables (`--graph-lane-0` through `--graph-lane-7`).

### 3.3 Diff Parser, `syntect` Tokenization & Hunk/Line Staging
- **Unified & Side-by-Side Pipeline:**
  1. Rust invokes `git diff` (staged, unstaged, commit-to-parent, or untracked via `--no-index` / file read) with configurable context lines and whitespace ignore flags.
  2. Rust parses hunks and lines into structured rows, computes word-level intraline diffs (`similar` crate) for paired delete/insert blocks, and runs `syntect` (with `ClassedHTMLGenerator`-style semantic token classification) to emit compact `Vec<TokenSpan { class_id, text }>` per line.
  3. Changing Graft's theme simply swaps CSS custom properties (`--tok-keyword`, `--tok-string`, `--tok-type`, etc.) — instant zero-cost re-theming.
  4. **In-diff `Ctrl+F` Search & Context Expansion:** Frontend indexes the parsed diff lines for instant substring/regex search with match counts and jump-to-row in the virtualizer; clicking "Expand 20 lines" asks Rust for a wider line range via `git show` / file slice and splices it into the view.
- **Hunk & Line Staging / Unstaging / Discarding:**
  - Rust synthesizes an exact minimal unified diff patch for either a full hunk or an arbitrary subset of selected `+`/`-` lines (adjusting hunk header line counts accurately) and pipes it into `git apply --cached --unidiff-zero` (stage), `git apply --cached --reverse --unidiff-zero` (unstage), or `git apply --reverse --unidiff-zero` (discard).
  - Backed by thorough Rust integration tests against real temporary Git repositories covering edge cases (CRLF/LF endings, missing trailing newlines, adjacent line edits, binary files, renames).

### 3.4 Visual Interactive Rebase & Conflict Resolution
- **Interactive Rebase Planner:**
  1. User picks a base commit in the graph -> "Interactive Rebase from here...".
  2. Graft previews the commit list (`git rev-list --reverse <base>..HEAD`) in a dedicated Rebase Planner view supporting drag-and-drop reordering, keyboard shortcuts (`p` pick, `r` reword, `e` edit, `s` squash, `f` fixup, `d` drop, `Alt+Up/Down` move), inline message editing for `reword`/`squash`, and `--autosquash` / `--rebase-merges` options.
  3. On **Start Rebase**, Graft runs `git rebase -i <base>` with `GIT_SEQUENCE_EDITOR` pointing to Graft's shim (which writes the exact planned todo file) and `GIT_EDITOR` pointing to Graft's shim (which supplies pre-edited commit messages or opens an inline commit-message modal if needed).
- **Conflict Banner & Resolution:**
  - Detects active Git state (`.git/rebase-merge`, `.git/rebase-apply`, `.git/MERGE_HEAD`, `.git/CHERRY_PICK_HEAD`, `.git/REVERT_HEAD`) and surfaces a sticky banner showing progress (e.g., `Rebase 3/7 — 2 conflicted files`) with **Continue**, **Skip**, and **Abort** actions.
  - Conflicted files offer one-click **Use Ours**, **Use Theirs**, **Open External Merge Tool (`git mergetool -y`)**, **Mark Resolved (`git add`)**, and a built-in **Conflict Hunk Picker** that parses `<<<<<<<` / `=======` / `>>>>>>>` markers and lets you click **Accept Ours / Accept Theirs / Accept Both** per conflict block.

### 3.5 Cross-Platform Embedded Terminal (`portable-pty` + `xterm.js`)
- **Backend (`PtyManager`):** Uses `portable-pty` (native Windows ConPTY API, native Unix `openpty` on Linux — zero ConEmu dependency). Each terminal tab spawns an async reader thread streaming raw PTY bytes over a `tauri::ipc::Channel<Vec<u8>>` to avoid base64/JSON overhead, while keystrokes and resize (`cols`, `rows`) travel via lightweight Tauri commands.
- **Lifecycle:** Lazy-spawned only when the user opens the terminal drawer (zero idle memory overhead). Supports multiple terminal sub-tabs per repo tab, auto-opens in the repo/worktree root directory, and cleanly terminates child process trees on tab close or app exit.
- **Shell Auto-Detection:**
  - **Windows:** Detects PowerShell 7 (`pwsh.exe`), Windows PowerShell (`powershell.exe`), Git Bash (`<git-install>\bin\bash.exe`), Command Prompt (`cmd.exe`), and WSL (`wsl.exe`).
  - **Linux:** Detects `$SHELL`, `/bin/zsh`, `/bin/bash`, `/usr/bin/fish`, `/bin/sh`.
- **Frontend:** `xterm.js` with `@xterm/addon-fit`, `@xterm/addon-web-links`, and `@xterm/addon-webgl` (with automatic Canvas fallback on systems where WebGL context fails), dynamically styled from Graft's active theme tokens.

### 3.6 Scoped Command Registry, Hotkeys & Theming
- **Command Registry (introduced in M1):** Every user-triggerable action registers `{ id, title, category, scope, defaultBinding, handler }`. Scopes (`global`, `graph`, `staging`, `diff`, `rebase`, `terminal`) prevent shortcut collisions and power both the **Command Palette (`Ctrl+Shift+P`)** and the **Keybindings Settings UI**.
- **Keymap Presets:** Ships with *Modern Default* and *Git Extensions Classic* presets; user overrides write cleanly as sparse diffs to `keybindings.json`.
- **Config Layout (`%APPDATA%\graft` on Windows / `$XDG_CONFIG_HOME/graft` on Linux):**
  ```text
  graft/
  ├── settings.json      # Theme, fonts, UI zoom, shell profile, diff/merge tool prefs, graph options
  ├── keybindings.json   # Active preset + user hotkey overrides
  ├── session.json       # Open repo tabs, active tab, pane split sizes, recent repos
  └── themes/            # User drop-in custom *.json theme files
  ```

---

## 4. Proposed Project Directory Structure (`c:\coding\Graft`)

```text
c:\coding\Graft\
├── package.json
├── vite.config.ts
├── tsconfig.json
├── vitest.config.ts
├── index.html
├── src/                              # Svelte 5 + TypeScript frontend
│   ├── main.ts
│   ├── App.svelte
│   ├── styles/
│   │   ├── tokens.css                # Semantic CSS variables & typography scales
│   │   └── themes/                   # Built-in JSON theme definitions
│   ├── lib/
│   │   ├── ipc/                      # Typed Tauri invoke & Channel wrappers
│   │   ├── stores/                   # Svelte 5 rune state (.svelte.ts): tabs, repo, settings, theme
│   │   ├── commands/                 # Scoped Command Registry, key matcher, presets
│   │   └── utils/                    # Virtualizer helpers, diff search, formatters
│   └── components/
│       ├── layout/                   # RepoTabBar, SplitPane, StatusBar, CommandPalette
│       ├── sidebar/                  # Branches, Tags, Remotes, Stashes, Worktrees, Submodules
│       ├── graph/                    # Virtualized CommitGraph, GraphLaneCanvas/SVG, GraphToolbar
│       ├── staging/                  # WorkingTreeView, FileStatusList, CommitBox
│       ├── diff/                     # VirtualizedDiffViewer, HunkHeader, DiffSearchBar, ConflictPicker
│       ├── rebase/                   # InteractiveRebaseModal, RebaseBanner
│       ├── terminal/                 # BottomDrawer, XtermPane, GitCommandLog
│       ├── history/                  # FileHistoryView, BlameView, ReflogView
│       └── settings/                 # SettingsModal, KeybindingsEditor, ThemePicker, ExternalTools
└── src-tauri/                        # Rust backend (Tauri v2)
    ├── Cargo.toml
    ├── tauri.conf.json
    ├── capabilities/
    └── src/
        ├── main.rs                   # Entry point + shim dispatch (askpass / sequence-editor)
        ├── lib.rs                    # Tauri app builder & IPC command registration
        ├── error.rs                  # Structured GraftError enum serialized to frontend
        ├── config/                   # settings.json, keybindings.json, session.json, themes loader
        ├── git/
        │   ├── runner.rs             # Async git CLI executor, cancellation, Command Log events
        │   ├── graph.rs              # Streaming git log parser & Rust lane layout algorithm
        │   ├── status.rs             # Porcelain v2 parser & repo state (merge/rebase/cherry-pick)
        │   ├── diff.rs               # Unified diff parser, intraline word diff, syntect tokenizer
        │   ├── patch.rs              # Hunk/line unified patch synthesis for partial staging
        │   ├── refs.rs               # Branches, tags, remotes, stashes, worktrees, submodules
        │   ├── rebase.rs             # Interactive rebase orchestrator & IPC shim server
        │   ├── history.rs            # File history, blame, reflog, commit search
        │   └── tools.rs              # External diff/merge tool detection & launcher
        ├── pty/
        │   ├── manager.rs            # portable-pty session lifecycle & binary channel streaming
        │   └── shells.rs             # Cross-platform Windows/Linux shell discovery
        ├── watcher/
        │   └── mod.rs                # Debounced .git/ filesystem watcher (notify)
        └── commands/                 # Thin Tauri #[tauri::command] handlers
```

---

## 5. Five-Milestone Roadmap

### Milestone 1 — Walking Skeleton, Read-Only History & Core Architecture
- **Goal:** Launchable cross-platform Tauri v2 + Svelte 5 app that opens multiple repositories in tabs, renders large commit histories smoothly, and displays syntax-highlighted diffs.
- **Deliverables:**
  - Tauri v2 + Svelte 5 + Tailwind v4 scaffold, semantic CSS theming (Dark/Light + OS sync), native titlebar, multi-repo tab bar, session persistence (`session.json`), and split-pane shell.
  - Scoped Command Registry foundation + basic keyboard shortcuts + `Ctrl+Shift+P` Command Palette.
  - Async Rust `git` CLI runner + bounded **Git Command Log** panel.
  - Streaming `git log` + Rust lane layout engine + virtualized Commit Graph (tested on repos with 50k+ commits).
  - Collapsible Refs Sidebar (local branches, remote branches, tags) + Commit Details panel.
  - Custom virtualized Diff Viewer with Rust `syntect` semantic tokenization, Unified + Side-by-Side toggle, word-level intraline diffs, `Ctrl+F` in-diff search, and context expansion.
  - Initial Rust integration test suite (temp real Git repos) + Vitest setup.

### Milestone 2 — Daily-Driver Write Workflows & Staging
- **Goal:** Complete day-to-day committing, branching, and remote synchronization inside Graft.
- **Deliverables:**
  - Working Tree / Staging view (accessible from top of graph or sidebar) with Unstaged/Staged/Untracked file lists, binary/image diff handling, and Commit editor (Amend, Sign-off, GPG/SSH sign toggle, commit template support).
  - Full hunk-level and individual line-range **Stage / Unstage / Discard** via Rust patch synthesis (`git apply --cached --unidiff-zero`).
  - Branch, Tag & Remote operations: Checkout, Create, Rename, Delete, Merge, Fetch, Pull, Push (with `--force-with-lease` safety option), Clone & Init repository dialogs.
  - Lightweight `.git/` `notify` watcher + window-focus working-tree refresh.
  - `GIT_ASKPASS` / `SSH_ASKPASS` shim + interactive credential prompt modal fallback so remote ops never hang.

### Milestone 3 — Embedded Terminal, External Diff/Merge Tools & Conflict Resolution
- **Goal:** Rock-solid native terminal integration and complete merge/conflict workflow.
- **Deliverables:**
  - Cross-platform `portable-pty` backend (ConPTY on Windows, PTY on Linux) + `xterm.js` collapsible bottom drawer (lazy-spawned per repo tab, multi-tab support, Windows/Linux shell auto-detection, theme-synced terminal palette).
  - External diff & merge tool integration: `.gitconfig` discovery (`git difftool`/`mergetool`), Settings picker with auto-detected tool presets (VS Code, Beyond Compare, KDiff3, Meld, WinMerge, custom), and option to write to `.gitconfig` or override in Graft.
  - Conflict resolution banner (detecting merge/rebase/cherry-pick/revert states with Continue/Skip/Abort), quick **Use Ours / Use Theirs**, external merge tool launch, and built-in **Conflict Hunk Picker** (Ours/Theirs/Both).

### Milestone 4 — Interactive Rebase, Stash/Worktree/Submodule & Power-User Git
- **Goal:** Feature parity with Git Extensions' power-user workflows.
- **Deliverables:**
  - **Visual Interactive Rebase Planner** (drag-and-drop + hotkeys, inline reword/squash messages, `--autosquash`, `--rebase-merges`) backed by Rust `GIT_SEQUENCE_EDITOR` / `GIT_EDITOR` shims.
  - **Stashes:** Sidebar list, inline diff preview, Apply, Pop, Drop, Create Branch from Stash, and Stash options (keep index, include untracked, selected files).
  - **Worktrees:** Sidebar list with branch/path status, Add/Remove/Prune worktrees, and one-click **Open Worktree in New Tab**.
  - **Submodules:** Sidebar list with dirty/ahead/behind badges, Init/Update/Sync/Recursive actions, and double-click **Open Submodule in New Tab**.
  - **Power Features:** Cherry-pick, Revert, Reset (soft/mixed/hard), Commit Graph Search & Filtering (branch, author, message, file path, hash), File History, Blame view, and Reflog viewer.

### Milestone 5 — Keybindings UI, Custom Theming, High-DPI Polish & Packaging
- **Goal:** Production-ready v1.0 polish, customization, and cross-platform distribution.
- **Deliverables:**
  - Visual click-to-record **Keybindings Settings UI** with conflict detection, reset-to-default, `keybindings.json` persistence, and switchable *Modern Default* / *Git Extensions Classic* presets.
  - Full built-in theme library (Graft Dark, Graft Light, High Contrast, Catppuccin, Nord) + live-reloading custom `.json` themes from `themes/` directory + UI/code font family & high-DPI zoom controls.
  - Performance & memory profiling pass (verifying low idle RAM, large-repo responsiveness, zero zombie git/PTY processes on Windows & Linux).
  - Packaging & GitHub Actions CI: Windows (NSIS / MSI) and Linux (AppImage / `.deb`), automated Rust + Vitest test runs on both Windows and Linux runners.

---

## 6. Testing & Verification Strategy

- **Rust Backend Unit & Integration Tests (`cargo test`):**
  - Spin up real temporary Git repositories via `tempfile` + `git init` to verify graph lane layout (merges, octopus merges, orphan branches), porcelain v2 status parsing, partial hunk/line patch synthesis (`git apply --cached`), interactive rebase shim execution, worktree/submodule/stash operations, and conflict marker parsing.
- **Frontend Unit Tests (`vitest`):**
  - Test virtualized diff search/indexing, scoped keybinding chord matching & preset resolution, theme token validation, and graph row slicing logic.
- **Cross-Platform Manual Smoke Checklist (per milestone):**
  - Verify high-DPI scaling (125%, 150%, 200%), ConPTY resize & UTF-8/ANSI rendering on Windows, PTY + Wayland/X11 native window behavior on Linux, and memory usage under Task Manager / `htop` on a 50k+ commit repo.

---

## 7. Local Environment Readiness Notes

> [!IMPORTANT]
> Before scaffolding Milestone 1 on this Windows machine, a quick environment check showed:
> - **Found:** `git 2.52.0` and `node v26.14.0`
> - **Needs attention:**
>   1. `rustc` / `cargo` were not found on the default `PATH` (either Rust needs to be installed via `rustup`, along with MSVC Build Tools if not present, or `%USERPROFILE%\.cargo\bin` needs to be added to `PATH`).
>   2. PowerShell's script execution policy currently blocks `npm.ps1` (we can invoke `npm.cmd` directly or install/use `pnpm` once enabled).
>   3. Tauri v2 on Windows uses the built-in Edge WebView2 runtime (already present on Windows 10/11). On Linux builds, `libwebkit2gtk-4.1-dev` and `libgtk-3-dev` will be required.
