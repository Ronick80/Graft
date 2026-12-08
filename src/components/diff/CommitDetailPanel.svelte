<script lang="ts">
  import { Check, Copy, ExternalLink, Minus, Plus, RotateCcw } from '@lucide/svelte';
  import type { WorkingFileEntry } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatAbsoluteTime } from '../../lib/utils/format';
  import FileTreeList, { type DisplayFileItem } from '../common/FileTreeList.svelte';
  import ConflictResolver from './ConflictResolver.svelte';
  import DiffViewer from './DiffViewer.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let copiedHash = $state(false);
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

  export function focusDiffSearch() {
    diffViewerRef?.openSearch();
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

<section
  class="flex h-full min-h-0 flex-1 overflow-hidden border-t"
  style="background: var(--bg-surface); border-color: var(--border-strong);"
>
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
</section>
