<script lang="ts">
  import {
    Check,
    ChevronDown,
    Copy,
    ExternalLink,
    FileDiff as FileDiffIcon,
    Minus,
    Plus,
    RotateCcw,
    ScrollText,
    Terminal,
    Trash2,
    X,
  } from '@lucide/svelte';
  import type { WorkingFileEntry } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatAbsoluteTime } from '../../lib/utils/format';
  import FileTreeList, { type DisplayFileItem } from '../common/FileTreeList.svelte';
  import GitCommandLog from '../terminal/GitCommandLog.svelte';
  import XtermPane from '../terminal/XtermPane.svelte';
  import ConflictResolver from './ConflictResolver.svelte';
  import DiffViewer from './DiffViewer.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let copiedHash = $state(false);
  let shellMenuOpen = $state(false);
  let diffViewerRef = $state<{ openSearch: () => void } | null>(null);
  let selectedPaths = $state<string[]>([]);

  const synthetic = $derived(tab.selectedSynthetic);
  const syntheticArea = $derived<'staged' | 'unstaged' | null>(
    synthetic === 'index' ? 'staged' : synthetic === 'worktree' ? 'unstaged' : null,
  );

  const syntheticFiles = $derived.by((): WorkingFileEntry[] => {
    if (synthetic === 'index') return tab.workingStatus?.staged ?? [];
    if (synthetic === 'worktree') {
      return [...(tab.workingStatus?.conflicted ?? []), ...(tab.workingStatus?.unstaged ?? [])];
    }
    return [];
  });

  const syntheticByPath = $derived(new Map(syntheticFiles.map((f) => [f.path, f])));
  const syntheticItems = $derived<DisplayFileItem[]>(
    syntheticFiles.map((f) => ({
      path: f.path,
      oldPath: f.oldPath,
      status: synthetic === 'index' ? f.indexStatus : f.conflicted ? 'U' : f.worktreeStatus,
      untracked: f.untracked,
    })),
  );

  const commitFiles = $derived(tab.commitDetail?.files ?? []);
  const commitFilesByPath = $derived(new Map(commitFiles.map((f) => [f.path, f])));
  const commitFileItems = $derived<DisplayFileItem[]>(
    commitFiles.map((f) => ({
      path: f.path,
      oldPath: f.oldPath,
      status: f.status,
      additions: f.additions,
      deletions: f.deletions,
      isBinary: f.isBinary,
    })),
  );

  const selectedSet = $derived(new Set(selectedPaths));

  $effect(() => {
    const valid = new Set(syntheticFiles.map((f) => f.path));
    const pruned = selectedPaths.filter((p) => valid.has(p));
    if (pruned.length !== selectedPaths.length) {
      selectedPaths = pruned;
    }
  });

  $effect(() => {
    void synthetic;
    selectedPaths = [];
  });

  // Lazy-spawn a default terminal tab only when user switches to the Terminal tab for a repo
  $effect(() => {
    if (
      tab.viewMode === 'history' &&
      graftStore.detailTab === 'terminal' &&
      tab.terminals.length === 0
    ) {
      graftStore.ensureTerminalTab(tab);
    }
  });

  export function focusDiffSearch() {
    if (graftStore.detailTab === 'diff') {
      diffViewerRef?.openSearch();
    }
  }

  async function copyHash(hash: string) {
    try {
      await navigator.clipboard.writeText(hash);
      copiedHash = true;
      setTimeout(() => (copiedHash = false), 1400);
    } catch {
      // Clipboard may be unavailable in restricted contexts
    }
  }

  async function stageSelected() {
    if (selectedPaths.length === 0) return;
    const batch = [...selectedPaths];
    selectedPaths = [];
    await graftStore.stageFiles(tab, batch);
  }

  async function unstageSelected() {
    if (selectedPaths.length === 0) return;
    const batch = [...selectedPaths];
    selectedPaths = [];
    await graftStore.unstageFiles(tab, batch);
  }

  async function discardSelected() {
    if (selectedPaths.length === 0) return;
    const entries = syntheticFiles.filter((f) => selectedSet.has(f.path));
    const tracked = entries.filter((f) => !f.untracked).map((f) => f.path);
    const untracked = entries.filter((f) => f.untracked).map((f) => f.path);
    const msg =
      entries.length === 1
        ? entries[0].untracked
          ? `Permanently delete untracked file "${entries[0].path}"?`
          : `Discard all unstaged changes in "${entries[0].path}"?`
        : `Discard changes in ${entries.length} selected files?${untracked.length > 0 ? ` (${untracked.length} untracked file(s) will be permanently deleted)` : ''}`;
    if (!window.confirm(msg)) return;
    selectedPaths = [];
    await graftStore.discardFiles(tab, tracked, untracked);
  }
</script>

<svelte:window onclick={() => (shellMenuOpen = false)} />

<section
  class="flex h-full min-h-0 flex-1 flex-col overflow-hidden border-t"
  style="background: var(--bg-surface); border-color: var(--border-strong);"
>
  <!-- Git Extensions-style Detail Panel Tabs: Diff | Terminal | Git Command Log -->
  <div
    class="flex h-8 shrink-0 items-center justify-between gap-2 border-b px-2 text-xs select-none"
    style="background: var(--bg-elevated); border-color: var(--border-subtle);"
  >
    <div class="flex h-full min-w-0 items-center gap-0.5">
      <button
        role="tab"
        aria-selected={graftStore.detailTab === 'diff'}
        class="flex h-full items-center gap-1.5 px-3 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
        style="
          background: {graftStore.detailTab === 'diff' ? 'var(--bg-surface)' : 'transparent'};
          color: {graftStore.detailTab === 'diff' ? 'var(--accent)' : 'var(--text-secondary)'};
          border-bottom: 2px solid {graftStore.detailTab === 'diff' ? 'var(--accent)' : 'transparent'};
        "
        onclick={() => graftStore.setDetailTab('diff')}
      >
        <FileDiffIcon size={13} />
        <span>Diff</span>
      </button>

      <button
        role="tab"
        aria-selected={graftStore.detailTab === 'terminal'}
        class="flex h-full items-center gap-1.5 px-3 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
        style="
          background: {graftStore.detailTab === 'terminal' ? 'var(--bg-surface)' : 'transparent'};
          color: {graftStore.detailTab === 'terminal' ? 'var(--accent)' : 'var(--text-secondary)'};
          border-bottom: 2px solid {graftStore.detailTab === 'terminal' ? 'var(--accent)' : 'transparent'};
        "
        onclick={() => graftStore.setDetailTab('terminal')}
      >
        <Terminal size={13} />
        <span>Terminal</span>
      </button>

      <button
        role="tab"
        aria-selected={graftStore.detailTab === 'log'}
        class="flex h-full items-center gap-1.5 px-3 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
        style="
          background: {graftStore.detailTab === 'log' ? 'var(--bg-surface)' : 'transparent'};
          color: {graftStore.detailTab === 'log' ? 'var(--accent)' : 'var(--text-secondary)'};
          border-bottom: 2px solid {graftStore.detailTab === 'log' ? 'var(--accent)' : 'transparent'};
        "
        onclick={() => graftStore.setDetailTab('log')}
      >
        <ScrollText size={13} />
        <span>Git Command Log</span>
        <span
          class="rounded px-1 py-0.2 text-[0.65rem]"
          style="background: var(--bg-canvas); color: var(--text-muted);"
        >
          {tab.commandLog.length}
        </span>
      </button>

      <!-- Per-Repo Terminal Sub-Tabs -->
      {#if graftStore.detailTab === 'terminal'}
        <div class="mx-1.5 h-4 w-px shrink-0" style="background: var(--border-subtle);"></div>
        <div class="flex min-w-0 items-center gap-1 overflow-x-auto">
          {#each tab.terminals as term, idx (term.id)}
            {@const active = tab.activeTerminalId === term.id}
            <div
              role="tab"
              tabindex="0"
              aria-selected={active}
              class="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 rounded px-2 text-[0.72rem]"
              style="
                background: {active ? 'var(--bg-canvas)' : 'transparent'};
                color: {active ? 'var(--text-primary)' : 'var(--text-secondary)'};
                border: 1px solid {active ? 'var(--border-strong)' : 'transparent'};
              "
              onclick={() => (tab.activeTerminalId = term.id)}
              onkeydown={(e) => e.key === 'Enter' && (tab.activeTerminalId = term.id)}
            >
              <span>{term.title} {tab.terminals.length > 1 ? `#${idx + 1}` : ''}</span>
              {#if term.exited}
                <span class="text-[0.65rem]" style="color: var(--warning);">(exited)</span>
              {/if}
              <button
                class="rounded p-0.5 opacity-60 hover:bg-[var(--bg-hover)] hover:opacity-100"
                title="Close terminal"
                onclick={(e) => {
                  e.stopPropagation();
                  graftStore.closeTerminalTab(tab, term.id);
                }}
              >
                <X size={11} />
              </button>
            </div>
          {/each}
        </div>

        <!-- New Terminal + Shell Picker (kept outside overflow-x-auto so dropdown is never clipped) -->
        <div class="relative flex shrink-0 items-center">
            <button
              class="flex h-6 items-center rounded-l px-1.5 hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary);"
              title="New Terminal (Ctrl+Shift+T)"
              onclick={() => graftStore.createTerminalTab(tab)}
            >
              <Plus size={13} />
            </button>
            {#if graftStore.shells.length > 1}
              <button
                class="flex h-6 items-center rounded-r px-1 hover:bg-[var(--bg-hover)]"
                style="color: var(--text-muted);"
                title="Choose shell profile"
                onclick={(e) => {
                  e.stopPropagation();
                  shellMenuOpen = !shellMenuOpen;
                }}
              >
                <ChevronDown size={11} />
              </button>
              {#if shellMenuOpen}
                <div
                  class="absolute left-0 top-full z-50 mt-1 w-48 rounded-md py-1 shadow-xl"
                  style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
                >
                  {#each graftStore.shells as sh (sh.id)}
                    <button
                      class="flex w-full items-center justify-between px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
                      onclick={() => {
                        shellMenuOpen = false;
                        graftStore.createTerminalTab(tab, sh.id);
                      }}
                    >
                      <span>{sh.name}</span>
                      {#if sh.isDefault}
                        <span class="text-[0.65rem]" style="color: var(--accent);">default</span>
                      {/if}
                    </button>
                  {/each}
                </div>
              {/if}
            {/if}
        </div>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-1">
      {#if graftStore.detailTab === 'log'}
        <button
          class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => graftStore.clearActiveCommandLog()}
        >
          <Trash2 size={12} />
          <span>Clear</span>
        </button>
      {/if}
    </div>
  </div>

  <!-- Tab Body -->
  <div class="relative flex min-h-0 flex-1 overflow-hidden">
    {#if graftStore.detailTab === 'diff'}
      {#if synthetic !== null && syntheticArea !== null}
    <!-- Synthetic Working Directory / Commit Index Tree Inspector -->
    <div
      class="flex w-96 max-w-[44%] shrink-0 flex-col border-r"
      style="border-color: var(--border-subtle);"
    >
      <div
        class="shrink-0 space-y-2 border-b p-3 text-xs"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center justify-between gap-2">
          <div class="flex items-center gap-2">
            <span
              class="rounded px-1.5 py-0.5 text-[0.65rem] font-semibold"
              style="
                background: {synthetic === 'index' ? 'var(--success)' : 'var(--danger)'};
                color: var(--accent-contrast);
              "
            >
              {synthetic === 'index' ? 'Staged' : 'Working Dir'}
            </span>
            <span class="font-semibold" style="color: var(--text-primary);">
              {synthetic === 'index' ? 'Commit Index' : 'Working Directory'}
            </span>
          </div>

          <button
            class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] font-medium hover:bg-[var(--bg-hover)]"
            style="color: var(--accent); border: 1px solid var(--border-strong);"
            title="Open full Commit & Staging view"
            onclick={() => {
              tab.viewMode = 'changes';
              graftStore.refreshWorkingStatus(tab);
            }}
          >
            <ExternalLink size={11} />
            <span>Commit View</span>
          </button>
        </div>

        <!-- Batch Action Bar (Stage/Unstage cleanly separated from Discard) -->
        <div class="flex items-center justify-between gap-2 pt-0.5">
          <div class="flex items-center gap-1.5">
            {#if synthetic === 'worktree'}
              {#if selectedPaths.length > 0}
                <button
                  class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] font-medium"
                  style="background: var(--success); color: var(--accent-contrast);"
                  onclick={stageSelected}
                >
                  <Plus size={11} />
                  <span>Stage Selected ({selectedPaths.length})</span>
                </button>
              {/if}
              {#if syntheticFiles.length > 0}
                <button
                  class="rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                  style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
                  onclick={() => graftStore.stageAll(tab)}
                >
                  Stage All
                </button>
              {/if}
            {:else}
              {#if selectedPaths.length > 0}
                <button
                  class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] font-medium"
                  style="background: var(--warning); color: var(--accent-contrast);"
                  onclick={unstageSelected}
                >
                  <Minus size={11} />
                  <span>Unstage Selected ({selectedPaths.length})</span>
                </button>
              {/if}
              {#if syntheticFiles.length > 0}
                <button
                  class="rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                  style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
                  onclick={() => graftStore.unstageAll(tab)}
                >
                  Unstage All
                </button>
              {/if}
            {/if}
          </div>

          {#if synthetic === 'worktree' && selectedPaths.length > 0}
            <button
              class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
              style="color: var(--danger); border: 1px solid var(--danger);"
              title="Discard selected changes"
              onclick={discardSelected}
            >
              <RotateCcw size={11} />
              <span>Discard ({selectedPaths.length})</span>
            </button>
          {/if}
        </div>
      </div>

      <div
        class="flex h-7 shrink-0 items-center justify-between border-b px-3 text-[0.72rem] font-medium select-none"
        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-muted);"
      >
        <span>{synthetic === 'index' ? 'Staged Files' : 'Unstaged Files'}</span>
        <span>{syntheticFiles.length}</span>
      </div>

      <FileTreeList
        items={syntheticItems}
        mode={syntheticArea}
        emptyText={synthetic === 'index' ? 'No staged files.' : 'No unstaged changes.'}
        focusedPath={tab.selectedWorkingFile?.area === syntheticArea
          ? tab.selectedWorkingFile.entry.path
          : null}
        selectedPaths={selectedPaths}
        onSelectionChange={(paths) => (selectedPaths = paths)}
        onFocusFile={(item) => {
          const entry = syntheticByPath.get(item.path);
          if (entry) graftStore.selectWorkingFile(tab, entry, syntheticArea);
        }}
        onDoubleClickFile={(item) => {
          if (syntheticArea === 'unstaged') graftStore.stageFiles(tab, [item.path]);
          else graftStore.unstageFiles(tab, [item.path]);
        }}
        onQuickAction={(paths, action) => {
          if (action === 'stage') graftStore.stageFiles(tab, paths);
          else graftStore.unstageFiles(tab, paths);
        }}
      />
    </div>

    {#if tab.selectedWorkingFile?.entry.conflicted}
      <ConflictResolver {tab} path={tab.selectedWorkingFile.entry.path} />
    {:else}
      <DiffViewer
        bind:this={diffViewerRef}
        {tab}
        diffOverride={tab.workingDiff}
        loadingOverride={tab.loadingWorkingDiff}
        stagingArea={syntheticArea}
        isUntracked={tab.selectedWorkingFile?.entry.untracked ?? false}
        onApplyPatch={(hunkIdx, lines, action) =>
          graftStore.applyHunkOrLines(tab, hunkIdx, lines, action)}
      />
    {/if}
  {:else}
    <!-- Regular Commit Detail Tree Inspector -->
    <div
      class="flex w-96 max-w-[44%] shrink-0 flex-col border-r"
      style="border-color: var(--border-subtle);"
    >
      {#if tab.loadingDetail && !tab.commitDetail}
        <div class="p-4 text-xs" style="color: var(--text-muted);">Loading commit details…</div>
      {:else if !tab.commitDetail}
        <div class="p-4 text-xs" style="color: var(--text-muted);">
          Select a commit in the graph to inspect details and changed files.
        </div>
      {:else}
        {@const detail = tab.commitDetail}
        <div
          class="shrink-0 space-y-1.5 border-b p-3 text-xs"
          style="border-color: var(--border-subtle);"
        >
          <div class="selectable font-semibold leading-snug" style="color: var(--text-primary);">
            {detail.subject}
          </div>
          {#if detail.body}
            <pre
              class="selectable max-h-24 overflow-y-auto whitespace-pre-wrap font-sans text-[0.72rem] leading-relaxed"
              style="color: var(--text-secondary);"
            >{detail.body}</pre>
          {/if}

          <div class="flex items-center justify-between gap-2 pt-1 text-[0.72rem]">
            <span class="truncate" style="color: var(--text-secondary);" title={detail.authorEmail}>
              {detail.authorName}
            </span>
            <span class="shrink-0" style="color: var(--text-muted);">
              {formatAbsoluteTime(detail.authorTime)}
            </span>
          </div>

          <div class="flex flex-wrap items-center gap-1.5 text-[0.72rem]">
            <button
              class="flex items-center gap-1 rounded px-1.5 py-0.5 font-mono hover:bg-[var(--bg-hover)]"
              style="background: var(--bg-canvas); color: var(--accent); border: 1px solid var(--border-subtle);"
              title="Copy full commit SHA"
              onclick={() => copyHash(detail.hash)}
            >
              <span>{detail.hash.slice(0, 10)}</span>
              {#if copiedHash}
                <Check size={11} style="color: var(--success);" />
              {:else}
                <Copy size={11} />
              {/if}
            </button>

            {#if detail.parents.length > 0}
              <span style="color: var(--text-muted);">Parents:</span>
              {#each detail.parents as p (p)}
                <button
                  class="rounded px-1.5 py-0.5 font-mono hover:bg-[var(--bg-hover)]"
                  style="background: var(--bg-canvas); color: var(--text-secondary);"
                  title="Jump to parent {p}"
                  onclick={() => graftStore.jumpToCommitHash(tab, p)}
                >
                  {p.slice(0, 7)}
                </button>
              {/each}
            {/if}
          </div>
        </div>

        <div
          class="flex h-7 shrink-0 items-center justify-between border-b px-3 text-[0.72rem] font-medium select-none"
          style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-muted);"
        >
          <span>Changed Files</span>
          <span>{detail.files.length}</span>
        </div>

        <FileTreeList
          items={commitFileItems}
          mode="readonly"
          emptyText="No file changes in this commit."
          focusedPath={tab.selectedFile?.path ?? null}
          onFocusFile={(item) => {
            const found = commitFilesByPath.get(item.path);
            if (found) graftStore.selectFile(tab, found);
          }}
        />
      {/if}
    </div>

    <DiffViewer bind:this={diffViewerRef} {tab} />
      {/if}
    {:else if graftStore.detailTab === 'log'}
      <div class="flex min-h-0 flex-1 flex-col overflow-hidden">
        <GitCommandLog {tab} embedded={true} />
      </div>
    {/if}

    <!-- Keep spawned xterm instances alive per repo tab across tab & view switches -->
    {#each graftStore.tabs as repoTab (repoTab.info.id)}
      {#each repoTab.terminals as term (term.id)}
        {@const showThis =
          tab.viewMode === 'history' &&
          graftStore.detailTab === 'terminal' &&
          graftStore.activeTabId === repoTab.info.id &&
          repoTab.activeTerminalId === term.id}
        <XtermPane repoId={repoTab.info.id} {term} visible={showThis} />
      {/each}
    {/each}
  </div>
</section>
