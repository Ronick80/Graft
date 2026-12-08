<script lang="ts">
  import {
    AlertTriangle,
    Check,
    Minus,
    Plus,
    RotateCcw,
  } from '@lucide/svelte';
  import { api, type WorkingFileEntry } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import FileTreeList, { type DisplayFileItem } from '../common/FileTreeList.svelte';
  import ConflictResolver from '../diff/ConflictResolver.svelte';
  import DiffViewer from '../diff/DiffViewer.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let subject = $state('');
  let body = $state('');
  let amend = $state(false);
  let signOff = $state(false);
  let gpgSign = $state(false);
  let loadedTemplateForRepo = '';
  let diffViewerRef = $state<{ openSearch: () => void } | null>(null);

  let selectedUnstaged = $state<string[]>([]);
  let selectedStaged = $state<string[]>([]);
  let contextMenu = $state<{ x: number; y: number; area: 'unstaged' | 'staged' } | null>(null);

  const status = $derived(tab.workingStatus);
  const unstagedFiles = $derived(status?.unstaged ?? []);
  const stagedFiles = $derived(status?.staged ?? []);
  const conflictedFiles = $derived(status?.conflicted ?? []);

  const unstagedByPath = $derived(new Map(unstagedFiles.map((f) => [f.path, f])));
  const stagedByPath = $derived(new Map(stagedFiles.map((f) => [f.path, f])));
  const conflictedByPath = $derived(new Map(conflictedFiles.map((f) => [f.path, f])));

  const unstagedItems = $derived<DisplayFileItem[]>(
    unstagedFiles.map((f) => ({
      path: f.path,
      oldPath: f.oldPath,
      status: f.worktreeStatus,
      untracked: f.untracked,
    })),
  );

  const stagedItems = $derived<DisplayFileItem[]>(
    stagedFiles.map((f) => ({
      path: f.path,
      oldPath: f.oldPath,
      status: f.indexStatus,
    })),
  );

  const conflictedItems = $derived<DisplayFileItem[]>(
    conflictedFiles.map((f) => ({
      path: f.path,
      oldPath: f.oldPath,
      status: 'U',
    })),
  );

  const selectedUnstagedSet = $derived(new Set(selectedUnstaged));
  const selectedStagedSet = $derived(new Set(selectedStaged));

  const canCommit = $derived(
    subject.trim().length > 0 && (stagedFiles.length > 0 || amend) && !tab.busyMessage,
  );

  $effect(() => {
    const validU = new Set(unstagedFiles.map((f) => f.path));
    const prunedU = selectedUnstaged.filter((p) => validU.has(p));
    if (prunedU.length !== selectedUnstaged.length) selectedUnstaged = prunedU;
  });

  $effect(() => {
    const validS = new Set(stagedFiles.map((f) => f.path));
    const prunedS = selectedStaged.filter((p) => validS.has(p));
    if (prunedS.length !== selectedStaged.length) selectedStaged = prunedS;
  });

  $effect(() => {
    const repoId = tab.info.id;
    if (loadedTemplateForRepo === repoId) return;
    loadedTemplateForRepo = repoId;
    api
      .getCommitTemplate(repoId)
      .then((tpl) => {
        if (tpl && !subject && !body) {
          const lines = tpl.replace(/\r\n/g, '\n').split('\n');
          subject = lines[0] ?? '';
          body = lines.slice(1).join('\n').trimStart();
        }
      })
      .catch(() => {});
  });

  export function focusDiffSearch() {
    diffViewerRef?.openSearch();
  }

  function focusEntry(entry: WorkingFileEntry | undefined, area: 'unstaged' | 'staged') {
    if (!entry) return;
    contextMenu = null;
    if (area === 'unstaged') selectedStaged = [];
    else selectedUnstaged = [];
    graftStore.selectWorkingFile(tab, entry, area);
  }

  function openContextMenu(area: 'unstaged' | 'staged', item: DisplayFileItem, e: MouseEvent) {
    e.preventDefault();
    if (area === 'unstaged') {
      if (!selectedUnstagedSet.has(item.path)) selectedUnstaged = [item.path];
      selectedStaged = [];
      const entry = unstagedByPath.get(item.path);
      if (entry) graftStore.selectWorkingFile(tab, entry, 'unstaged');
    } else {
      if (!selectedStagedSet.has(item.path)) selectedStaged = [item.path];
      selectedUnstaged = [];
      const entry = stagedByPath.get(item.path);
      if (entry) graftStore.selectWorkingFile(tab, entry, 'staged');
    }
    contextMenu = { x: e.clientX, y: e.clientY, area };
  }

  async function stageSelectedUnstaged() {
    if (selectedUnstaged.length === 0) return;
    const batch = [...selectedUnstaged];
    selectedUnstaged = [];
    await graftStore.stageFiles(tab, batch);
  }

  async function unstageSelectedStaged() {
    if (selectedStaged.length === 0) return;
    const batch = [...selectedStaged];
    selectedStaged = [];
    await graftStore.unstageFiles(tab, batch);
  }

  async function discardSelectedUnstaged() {
    if (selectedUnstaged.length === 0) return;
    const entries = unstagedFiles.filter((f) => selectedUnstagedSet.has(f.path));
    const tracked = entries.filter((f) => !f.untracked).map((f) => f.path);
    const untracked = entries.filter((f) => f.untracked).map((f) => f.path);
    const msg =
      entries.length === 1
        ? entries[0].untracked
          ? `Permanently delete untracked file "${entries[0].path}"?`
          : `Discard all unstaged changes in "${entries[0].path}"?`
        : `Discard changes in ${entries.length} selected files?${untracked.length > 0 ? ` (${untracked.length} untracked file(s) will be permanently deleted)` : ''}`;
    if (!window.confirm(msg)) return;
    selectedUnstaged = [];
    await graftStore.discardFiles(tab, tracked, untracked);
  }

  async function toggleAmend(checked: boolean) {
    amend = checked;
    if (checked && !subject.trim() && !body.trim()) {
      const last = await api.getLastCommitMessage(tab.info.id).catch(() => null);
      if (last) {
        const lines = last.replace(/\r\n/g, '\n').split('\n');
        subject = lines[0] ?? '';
        body = lines.slice(2).join('\n');
      }
    }
  }

  async function submitCommit() {
    if (!canCommit) return;
    const fullMessage = body.trim() ? `${subject.trim()}\n\n${body.trim()}` : subject.trim();
    const ok = await graftStore.commit(tab, fullMessage, amend, signOff, gpgSign);
    if (ok) {
      subject = '';
      body = '';
      amend = false;
    }
  }

  function handleMessageKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key === 'Enter') {
      e.preventDefault();
      submitCommit();
    }
  }
</script>

<svelte:window onclick={() => (contextMenu = null)} />

<section
  class="flex h-full min-h-0 flex-1 overflow-hidden"
  style="background: var(--bg-canvas);"
>
  <!-- Left Column: Unstaged Tree (TOP) -> Staged Tree (BOTTOM) -> Commit Composer -->
  <div
    class="flex w-[380px] max-w-[46%] shrink-0 flex-col border-r"
    style="background: var(--bg-surface); border-color: var(--border-subtle);"
  >
    <!-- Conflicted Files Tree (if any) -->
    {#if conflictedFiles.length > 0}
      <div
        class="flex max-h-40 shrink-0 flex-col border-b"
        style="background: rgba(248, 113, 113, 0.08); border-color: var(--danger);"
      >
        <div
          class="flex h-7 shrink-0 items-center gap-1.5 border-b px-3 text-[0.72rem] font-semibold"
          style="border-color: rgba(248, 113, 113, 0.3); color: var(--danger);"
        >
          <AlertTriangle size={12} />
          <span>Conflicted Files ({conflictedFiles.length})</span>
        </div>
        <FileTreeList
          items={conflictedItems}
          mode="readonly"
          showControls={false}
          focusedPath={tab.selectedWorkingFile?.entry.conflicted
            ? tab.selectedWorkingFile.entry.path
            : null}
          onFocusFile={(item) => focusEntry(conflictedByPath.get(item.path), 'unstaged')}
        />
      </div>
    {/if}

    <!-- TOP: Unstaged & Untracked Files Tree -->
    <div class="flex min-h-0 flex-1 flex-col border-b" style="border-color: var(--border-subtle);">
      <div
        class="flex h-8 shrink-0 items-center justify-between gap-2 border-b px-3 text-[0.72rem] font-semibold uppercase tracking-wide select-none"
        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-muted);"
      >
        <span>Unstaged ({unstagedFiles.length})</span>
        <div class="flex items-center gap-1.5 normal-case">
          {#if selectedUnstaged.length > 0}
            <button
              class="flex items-center gap-1 rounded px-1.5 py-0.5 text-[0.65rem] font-semibold"
              style="background: var(--success); color: var(--accent-contrast);"
              onclick={stageSelectedUnstaged}
            >
              <Plus size={10} />
              <span>Stage ({selectedUnstaged.length})</span>
            </button>
          {/if}
          {#if unstagedFiles.length > 0}
            <button
              class="rounded px-1.5 py-0.5 text-[0.65rem] font-medium hover:bg-[var(--bg-hover)]"
              style="color: var(--success);"
              onclick={() => graftStore.stageAll(tab)}
            >
              Stage All
            </button>
          {/if}
        </div>
      </div>

      <!-- Separated Discard Strip (safely away from Stage buttons) -->
      {#if selectedUnstaged.length > 0}
        <div
          class="flex h-7 shrink-0 items-center justify-between border-b px-3 text-[0.72rem] select-none"
          style="background: var(--bg-canvas); border-color: var(--border-subtle);"
        >
          <span style="color: var(--text-muted);">{selectedUnstaged.length} selected</span>
          <button
            class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.65rem] font-medium hover:bg-[var(--bg-hover)]"
            style="color: var(--danger); border: 1px solid var(--border-strong);"
            title="Discard unstaged changes in selected file(s)"
            onclick={discardSelectedUnstaged}
          >
            <RotateCcw size={10} />
            <span>Discard Selected</span>
          </button>
        </div>
      {/if}

      <FileTreeList
        items={unstagedItems}
        mode="unstaged"
        emptyText="Working tree clean"
        focusedPath={tab.selectedWorkingFile?.area === 'unstaged' &&
        !tab.selectedWorkingFile.entry.conflicted
          ? tab.selectedWorkingFile.entry.path
          : null}
        selectedPaths={selectedUnstaged}
        onSelectionChange={(paths) => {
          selectedUnstaged = paths;
          if (paths.length > 0) selectedStaged = [];
        }}
        onFocusFile={(item) => focusEntry(unstagedByPath.get(item.path), 'unstaged')}
        onDoubleClickFile={(item) => graftStore.stageFiles(tab, [item.path])}
        onContextMenuFile={(item, e) => openContextMenu('unstaged', item, e)}
        onQuickAction={(paths) => graftStore.stageFiles(tab, paths)}
      />
    </div>

    <!-- BOTTOM: Staged Files Tree -->
    <div class="flex min-h-0 flex-1 flex-col border-b" style="border-color: var(--border-subtle);">
      <div
        class="flex h-8 shrink-0 items-center justify-between gap-2 border-b px-3 text-[0.72rem] font-semibold uppercase tracking-wide select-none"
        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-muted);"
      >
        <span>Staged ({stagedFiles.length})</span>
        <div class="flex items-center gap-1.5 normal-case">
          {#if selectedStaged.length > 0}
            <button
              class="flex items-center gap-1 rounded px-1.5 py-0.5 text-[0.65rem] font-semibold"
              style="background: var(--warning); color: var(--accent-contrast);"
              onclick={unstageSelectedStaged}
            >
              <Minus size={10} />
              <span>Unstage ({selectedStaged.length})</span>
            </button>
          {/if}
          {#if stagedFiles.length > 0}
            <button
              class="rounded px-1.5 py-0.5 text-[0.65rem] font-medium hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary);"
              onclick={() => graftStore.unstageAll(tab)}
            >
              Unstage All
            </button>
          {/if}
        </div>
      </div>

      <FileTreeList
        items={stagedItems}
        mode="staged"
        emptyText="No staged changes"
        focusedPath={tab.selectedWorkingFile?.area === 'staged'
          ? tab.selectedWorkingFile.entry.path
          : null}
        selectedPaths={selectedStaged}
        onSelectionChange={(paths) => {
          selectedStaged = paths;
          if (paths.length > 0) selectedUnstaged = [];
        }}
        onFocusFile={(item) => focusEntry(stagedByPath.get(item.path), 'staged')}
        onDoubleClickFile={(item) => graftStore.unstageFiles(tab, [item.path])}
        onContextMenuFile={(item, e) => openContextMenu('staged', item, e)}
        onQuickAction={(paths) => graftStore.unstageFiles(tab, paths)}
      />
    </div>

    <!-- Commit Composer -->
    <div class="shrink-0 space-y-2 p-3 text-xs" style="background: var(--bg-surface);">
      <div class="relative">
        <input
          bind:value={subject}
          onkeydown={handleMessageKeydown}
          placeholder="Commit summary (required)"
          class="w-full rounded px-2.5 py-1.5 pr-10 text-xs outline-none"
          style="
            background: var(--bg-canvas);
            color: var(--text-primary);
            border: 1px solid var(--border-strong);
          "
        />
        <span
          class="pointer-events-none absolute right-2 top-1/2 -translate-y-1/2 font-mono text-[0.65rem]"
          style="color: {subject.length > 72 ? 'var(--warning)' : 'var(--text-muted)'};"
        >
          {subject.length}
        </span>
      </div>

      <textarea
        bind:value={body}
        onkeydown={handleMessageKeydown}
        rows="3"
        placeholder="Extended description (optional) — Ctrl+Enter to commit"
        class="w-full resize-none rounded px-2.5 py-1.5 text-xs outline-none"
        style="
          background: var(--bg-canvas);
          color: var(--text-primary);
          border: 1px solid var(--border-subtle);
        "
      ></textarea>

      <div class="flex flex-wrap items-center gap-3 text-[0.72rem]" style="color: var(--text-secondary);">
        <label class="flex cursor-pointer items-center gap-1">
          <input
            type="checkbox"
            checked={amend}
            onchange={(e) => toggleAmend((e.currentTarget as HTMLInputElement).checked)}
          />
          <span>Amend</span>
        </label>
        <label class="flex cursor-pointer items-center gap-1">
          <input type="checkbox" bind:checked={signOff} />
          <span>Sign-off</span>
        </label>
        <label class="flex cursor-pointer items-center gap-1">
          <input type="checkbox" bind:checked={gpgSign} />
          <span>GPG Sign</span>
        </label>
      </div>

      <button
        disabled={!canCommit}
        class="flex w-full items-center justify-center gap-1.5 rounded py-1.5 text-xs font-semibold transition-opacity disabled:cursor-not-allowed disabled:opacity-45"
        style="background: var(--accent); color: var(--accent-contrast);"
        onclick={submitCommit}
      >
        <Check size={14} />
        <span>
          {amend
            ? 'Amend Last Commit'
            : `Commit ${stagedFiles.length} Staged File${stagedFiles.length === 1 ? '' : 's'}`}
        </span>
      </button>
    </div>
  </div>

  <!-- Right Column: Conflict Hunk Picker or Interactive Diff Viewer -->
  {#if tab.selectedWorkingFile?.entry.conflicted}
    <ConflictResolver {tab} path={tab.selectedWorkingFile.entry.path} />
  {:else}
    <DiffViewer
      bind:this={diffViewerRef}
      {tab}
      diffOverride={tab.workingDiff}
      loadingOverride={tab.loadingWorkingDiff}
      stagingArea={tab.selectedWorkingFile?.area ?? null}
      isUntracked={tab.selectedWorkingFile?.entry.untracked ?? false}
      onApplyPatch={(hunkIdx, lines, action) => graftStore.applyHunkOrLines(tab, hunkIdx, lines, action)}
    />
  {/if}

  <!-- Context Menu -->
  {#if contextMenu}
    <div
      class="fixed z-50 w-48 rounded-md py-1 text-xs shadow-xl"
      style="
        left: {contextMenu.x}px;
        top: {contextMenu.y}px;
        background: var(--bg-surface);
        border: 1px solid var(--border-strong);
      "
    >
      {#if contextMenu.area === 'unstaged'}
        <button
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
          style="color: var(--success);"
          onclick={() => {
            contextMenu = null;
            stageSelectedUnstaged();
          }}
        >
          <Plus size={13} />
          <span>Stage Selected ({selectedUnstaged.length})</span>
        </button>
        <div class="my-1 border-t" style="border-color: var(--border-subtle);"></div>
        <button
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
          style="color: var(--danger);"
          onclick={() => {
            contextMenu = null;
            discardSelectedUnstaged();
          }}
        >
          <RotateCcw size={13} />
          <span>Discard Selected ({selectedUnstaged.length})</span>
        </button>
      {:else}
        <button
          class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
          style="color: var(--warning);"
          onclick={() => {
            contextMenu = null;
            unstageSelectedStaged();
          }}
        >
          <Minus size={13} />
          <span>Unstage Selected ({selectedStaged.length})</span>
        </button>
      {/if}
    </div>
  {/if}
</section>
