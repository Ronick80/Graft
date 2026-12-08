<script lang="ts">
  import {
    ChevronDown,
    ChevronUp,
    Columns2,
    Expand,
    ExternalLink,
    History,
    Minus,
    Plus,
    RotateCcw,
    Rows3,
    Search,
    UserCheck,
    X,
  } from '@lucide/svelte';
  import type { DiffLine, FileDiff } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import {
    buildSplitRows,
    buildUnifiedRows,
    findDiffMatches,
    mergeLineSegments,
  } from '../../lib/utils/diff';

  interface Props {
    tab: RepoTabState;
    diffOverride?: FileDiff | null;
    loadingOverride?: boolean;
    stagingArea?: 'unstaged' | 'staged' | null;
    isUntracked?: boolean;
    onApplyPatch?: (
      hunkIndex: number,
      lineIndices: number[] | null,
      action: 'stage' | 'unstage' | 'discard',
    ) => void | Promise<void>;
  }

  let {
    tab,
    diffOverride = undefined,
    loadingOverride = undefined,
    stagingArea = null,
    isUntracked = false,
    onApplyPatch = undefined,
  }: Props = $props();

  const ROW_HEIGHT = $derived(Math.max(23, Math.round(graftStore.settings.monoFontSize * 1.72)));
  const OVERSCAN = 24;

  let scrollEl = $state<HTMLDivElement | null>(null);
  let searchInputEl = $state<HTMLInputElement | null>(null);
  let viewportHeight = $state(360);
  let scrollTop = $state(0);

  let searchOpen = $state(false);
  let searchQuery = $state('');
  let caseSensitive = $state(false);
  let activeMatchIdx = $state(0);
  let splitSelectSide = $state<'left' | 'right' | null>(null);

  // Interactive line selection for hunk/line staging (scoped to one hunk at a time)
  let selectedHunkIndex = $state<number | null>(null);
  let selectedLineIndices = $state<number[]>([]);
  let lastClickedLineIndex = $state<number | null>(null);

  const mode = $derived(graftStore.settings.diffMode);
  const diff = $derived(diffOverride !== undefined ? diffOverride : tab.fileDiff);
  const loading = $derived(loadingOverride !== undefined ? loadingOverride : tab.loadingDiff);
  const canPatch = $derived(stagingArea !== null && !isUntracked && !!onApplyPatch && !diff?.isBinary);

  const unifiedRows = $derived(diff ? buildUnifiedRows(diff.hunks) : []);
  const splitRows = $derived(diff ? buildSplitRows(diff.hunks) : []);
  const activeRowCount = $derived(mode === 'unified' ? unifiedRows.length : splitRows.length);

  const selectedSet = $derived(new Set(selectedLineIndices));

  const matches = $derived(
    searchOpen && searchQuery
      ? findDiffMatches(mode, unifiedRows, splitRows, searchQuery, caseSensitive)
      : [],
  );

  const matchesByCell = $derived.by(() => {
    const map = new Map<string, Array<{ start: number; end: number; active: boolean }>>();
    matches.forEach((m, idx) => {
      const key = `${m.rowIndex}:${m.side}`;
      const list = map.get(key) ?? [];
      list.push({ start: m.start, end: m.end, active: idx === activeMatchIdx });
      map.set(key, list);
    });
    return map;
  });

  const totalHeight = $derived(activeRowCount * ROW_HEIGHT);
  const startIdx = $derived(Math.max(0, Math.floor(scrollTop / ROW_HEIGHT) - OVERSCAN));
  const endIdx = $derived(
    Math.min(activeRowCount, Math.ceil((scrollTop + viewportHeight) / ROW_HEIGHT) + OVERSCAN),
  );

  $effect(() => {
    const el = scrollEl;
    if (!el) return;
    viewportHeight = el.clientHeight || 360;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        viewportHeight = entry.contentRect.height || 360;
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  // Reset scroll & line selection when diff file or hunk count changes
  $effect(() => {
    void diff?.path;
    void stagingArea;
    clearLineSelection();
    if (scrollEl) {
      scrollEl.scrollTop = 0;
      scrollTop = 0;
    }
    activeMatchIdx = 0;
  });

  $effect(() => {
    if (activeMatchIdx >= matches.length) {
      activeMatchIdx = 0;
    }
  });

  export function openSearch() {
    searchOpen = true;
    queueMicrotask(() => {
      searchInputEl?.focus();
      searchInputEl?.select();
    });
  }

  function clearLineSelection() {
    selectedHunkIndex = null;
    selectedLineIndices = [];
    lastClickedLineIndex = null;
  }

  function toggleLineSelection(hunkIdx: number, lineIdx: number, line: DiffLine, shiftKey: boolean) {
    if (!canPatch || line.kind === 'context') return;
    if (selectedHunkIndex !== null && selectedHunkIndex !== hunkIdx) {
      selectedHunkIndex = hunkIdx;
      selectedLineIndices = [lineIdx];
      lastClickedLineIndex = lineIdx;
      return;
    }

    selectedHunkIndex = hunkIdx;
    const hunk = diff?.hunks[hunkIdx];
    if (shiftKey && lastClickedLineIndex !== null && hunk) {
      const lo = Math.min(lastClickedLineIndex, lineIdx);
      const hi = Math.max(lastClickedLineIndex, lineIdx);
      const next = new Set(selectedLineIndices);
      for (let i = lo; i <= hi; i++) {
        if (hunk.lines[i] && hunk.lines[i].kind !== 'context') {
          next.add(i);
        }
      }
      selectedLineIndices = Array.from(next).sort((a, b) => a - b);
    } else {
      const next = new Set(selectedLineIndices);
      if (next.has(lineIdx)) {
        next.delete(lineIdx);
      } else {
        next.add(lineIdx);
      }
      selectedLineIndices = Array.from(next).sort((a, b) => a - b);
      if (selectedLineIndices.length === 0) {
        selectedHunkIndex = null;
      }
    }
    lastClickedLineIndex = lineIdx;
  }

  async function triggerPatch(
    hunkIdx: number,
    lineIndices: number[] | null,
    action: 'stage' | 'unstage' | 'discard',
  ) {
    if (!onApplyPatch) return;
    await onApplyPatch(hunkIdx, lineIndices, action);
    clearLineSelection();
  }

  function jumpToMatch(idx: number) {
    if (matches.length === 0) return;
    const wrapped = ((idx % matches.length) + matches.length) % matches.length;
    activeMatchIdx = wrapped;
    const targetRow = matches[wrapped].rowIndex;
    if (scrollEl) {
      const top = Math.max(0, targetRow * ROW_HEIGHT - viewportHeight / 3);
      scrollEl.scrollTop = top;
      scrollTop = top;
    }
  }

  function handleContainerKeydown(e: KeyboardEvent) {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'f') {
      e.preventDefault();
      e.stopPropagation();
      openSearch();
    } else if (e.key === 'Escape') {
      if (searchOpen) {
        e.preventDefault();
        searchOpen = false;
      } else if (selectedLineIndices.length > 0) {
        e.preventDefault();
        clearLineSelection();
      }
    }
  }

  function handleSearchKeydown(e: KeyboardEvent) {
    if (e.key === 'Enter') {
      e.preventDefault();
      jumpToMatch(e.shiftKey ? activeMatchIdx - 1 : activeMatchIdx + 1);
    } else if (e.key === 'Escape') {
      e.preventDefault();
      searchOpen = false;
    }
  }

  function lineBg(kind: DiffLine['kind'] | undefined, isSelected = false): string {
    if (isSelected) return 'var(--bg-selection)';
    if (kind === 'add') return 'var(--diff-add-bg)';
    if (kind === 'del') return 'var(--diff-del-bg)';
    return 'transparent';
  }

  function gutterBg(kind: DiffLine['kind'] | undefined, isSelected = false): string {
    if (isSelected) return 'var(--accent)';
    if (kind === 'add') return 'var(--diff-add-gutter)';
    if (kind === 'del') return 'var(--diff-del-gutter)';
    return 'transparent';
  }

  function wordBg(kind: DiffLine['kind']): string {
    return kind === 'add' ? 'var(--diff-add-word)' : 'var(--diff-del-word)';
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
<div
  role="region"
  aria-label="File diff viewer"
  tabindex="-1"
  class="flex h-full min-h-0 flex-1 flex-col outline-none"
  style="background: var(--bg-canvas);"
  onkeydown={handleContainerKeydown}
>
  <!-- Diff Header Toolbar -->
  <div
    class="flex h-9 shrink-0 items-center justify-between gap-2 border-b px-3 text-xs select-none"
    style="background: var(--bg-surface); border-color: var(--border-subtle);"
  >
    <div class="flex min-w-0 items-center gap-2">
      {#if diff}
        <span
          class="truncate font-mono text-[0.72rem]"
          style="color: var(--text-primary);"
          title={diff.path}
        >
          {#if diff.oldPath}
            <span style="color: var(--text-muted);">{diff.oldPath} → </span>
          {/if}
          {diff.path}
        </span>
        <span
          class="shrink-0 rounded px-1.5 py-0.5 text-[0.65rem]"
          style="background: var(--bg-elevated); color: var(--text-muted);"
        >
          {diff.language}
        </span>
        <span class="shrink-0 font-mono text-[0.72rem]" style="color: var(--success);">
          +{diff.totalAdditions}
        </span>
        <span class="shrink-0 font-mono text-[0.72rem]" style="color: var(--danger);">
          -{diff.totalDeletions}
        </span>
      {:else}
        <span style="color: var(--text-muted);">Select a file to inspect its diff</span>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-1.5">
      {#if canPatch && selectedHunkIndex !== null && selectedLineIndices.length > 0}
        <div class="flex items-center gap-1">
          {#if stagingArea === 'unstaged'}
            <button
              class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] font-medium"
              style="background: var(--success); color: var(--accent-contrast);"
              onclick={() =>
                selectedHunkIndex !== null &&
                triggerPatch(selectedHunkIndex, selectedLineIndices, 'stage')}
            >
              <Plus size={11} />
              <span>Stage {selectedLineIndices.length} line{selectedLineIndices.length === 1 ? '' : 's'}</span>
            </button>
            <button
              class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] font-medium"
              style="background: rgba(248, 113, 113, 0.2); color: var(--danger); border: 1px solid var(--danger);"
              onclick={() =>
                selectedHunkIndex !== null &&
                triggerPatch(selectedHunkIndex, selectedLineIndices, 'discard')}
            >
              <RotateCcw size={11} />
              <span>Discard</span>
            </button>
          {:else}
            <button
              class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] font-medium"
              style="background: var(--warning); color: var(--accent-contrast);"
              onclick={() =>
                selectedHunkIndex !== null &&
                triggerPatch(selectedHunkIndex, selectedLineIndices, 'unstage')}
            >
              <Minus size={11} />
              <span>Unstage {selectedLineIndices.length} line{selectedLineIndices.length === 1 ? '' : 's'}</span>
            </button>
          {/if}
          <button
            class="rounded p-0.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-muted);"
            title="Clear line selection (Esc)"
            onclick={clearLineSelection}
          >
            <X size={12} />
          </button>
        </div>
      {/if}

      <button
        class="rounded px-1.5 py-0.5 text-[0.72rem] transition-colors hover:bg-[var(--bg-hover)]"
        style="
          background: {graftStore.settings.ignoreWhitespace ? 'var(--bg-selection)' : 'transparent'};
          color: {graftStore.settings.ignoreWhitespace ? 'var(--accent)' : 'var(--text-secondary)'};
        "
        title="Ignore whitespace changes (-w)"
        onclick={() =>
          graftStore.updateSettings({ ignoreWhitespace: !graftStore.settings.ignoreWhitespace })}
      >
        Ignore WS
      </button>

      <div class="flex overflow-hidden rounded border" style="border-color: var(--border-subtle);">
        <button
          class="flex items-center gap-1 px-2 py-0.5 text-[0.72rem]"
          style="
            background: {mode === 'unified' ? 'var(--bg-active)' : 'transparent'};
            color: {mode === 'unified' ? 'var(--text-primary)' : 'var(--text-secondary)'};
          "
          title="Unified Diff (supports click-to-select line staging)"
          onclick={() => graftStore.updateSettings({ diffMode: 'unified' })}
        >
          <Rows3 size={12} />
          <span>Unified</span>
        </button>
        <button
          class="flex items-center gap-1 border-l px-2 py-0.5 text-[0.72rem]"
          style="
            border-color: var(--border-subtle);
            background: {mode === 'split' ? 'var(--bg-active)' : 'transparent'};
            color: {mode === 'split' ? 'var(--text-primary)' : 'var(--text-secondary)'};
          "
          title="Side-by-Side Diff"
          onclick={() => graftStore.updateSettings({ diffMode: 'split' })}
        >
          <Columns2 size={12} />
          <span>Split</span>
        </button>
      </div>

      <button
        class="flex h-6 w-6 items-center justify-center rounded hover:bg-[var(--bg-hover)]"
        style="color: {searchOpen ? 'var(--accent)' : 'var(--text-secondary)'};"
        title="Find in Diff (Ctrl+F)"
        onclick={openSearch}
      >
        <Search size={13} />
      </button>

      {#if diff && !isUntracked}
        <button
          class="flex h-6 items-center gap-1 rounded px-1.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
          title="View File History (--follow)"
          onclick={() =>
            graftStore.openFileInspector(
              diff.path,
              'history',
              stagingArea === null ? tab.selectedHash : null,
            )}
        >
          <History size={12} />
          <span class="hidden 2xl:inline">History</span>
        </button>

        <button
          class="flex h-6 items-center gap-1 rounded px-1.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
          title="View Line Blame"
          onclick={() =>
            graftStore.openFileInspector(
              diff.path,
              'blame',
              stagingArea === null ? tab.selectedHash : null,
            )}
        >
          <UserCheck size={12} />
          <span class="hidden 2xl:inline">Blame</span>
        </button>

        <button
          class="flex h-6 items-center gap-1 rounded px-1.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
          title="Open in External Diff Tool (git difftool)"
          onclick={() => {
            const modeArg =
              stagingArea === 'staged'
                ? 'staged'
                : stagingArea === 'unstaged'
                  ? 'worktree'
                  : 'commit';
            graftStore.launchExternalDiff(
              tab,
              diff.path,
              modeArg,
              modeArg === 'commit' ? tab.selectedHash : null,
            );
          }}
        >
          <ExternalLink size={12} />
          <span class="hidden xl:inline">External</span>
        </button>
      {/if}
    </div>
  </div>

  <!-- In-Diff Search Bar (Ctrl+F) -->
  {#if searchOpen}
    <div
      class="flex h-8 shrink-0 items-center gap-2 border-b px-3 text-xs"
      style="background: var(--bg-elevated); border-color: var(--border-subtle);"
    >
      <Search size={12} style="color: var(--text-muted);" />
      <input
        bind:this={searchInputEl}
        bind:value={searchQuery}
        onkeydown={handleSearchKeydown}
        placeholder="Find in diff..."
        class="w-56 bg-transparent text-xs outline-none"
        style="color: var(--text-primary);"
      />
      <button
        class="rounded px-1.5 py-0.5 font-mono text-[0.65rem]"
        style="
          background: {caseSensitive ? 'var(--bg-selection)' : 'var(--bg-canvas)'};
          color: {caseSensitive ? 'var(--accent)' : 'var(--text-muted)'};
          border: 1px solid var(--border-subtle);
        "
        title="Match Case"
        onclick={() => (caseSensitive = !caseSensitive)}
      >
        Aa
      </button>
      <span class="min-w-[64px] text-[0.72rem]" style="color: var(--text-muted);">
        {#if searchQuery}
          {matches.length === 0 ? '0 results' : `${activeMatchIdx + 1} / ${matches.length}`}
        {/if}
      </span>
      <button
        class="rounded p-0.5 hover:bg-[var(--bg-hover)]"
        style="color: var(--text-secondary);"
        title="Previous Match (Shift+Enter)"
        onclick={() => jumpToMatch(activeMatchIdx - 1)}
      >
        <ChevronUp size={13} />
      </button>
      <button
        class="rounded p-0.5 hover:bg-[var(--bg-hover)]"
        style="color: var(--text-secondary);"
        title="Next Match (Enter)"
        onclick={() => jumpToMatch(activeMatchIdx + 1)}
      >
        <ChevronDown size={13} />
      </button>
      <button
        class="ml-auto rounded p-0.5 hover:bg-[var(--bg-hover)]"
        style="color: var(--text-muted);"
        title="Close Search (Esc)"
        onclick={() => (searchOpen = false)}
      >
        <X size={13} />
      </button>
    </div>
  {/if}

  {#if canPatch && mode === 'unified' && diff && diff.hunks.length > 0 && selectedLineIndices.length === 0}
    <div
      class="shrink-0 border-b px-3 py-1 text-[0.72rem]"
      style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-muted);"
    >
      Tip: Click or Shift-click any <code class="font-mono">+</code>/<code class="font-mono">-</code> line gutter to {stagingArea === 'unstaged' ? 'stage or discard' : 'unstage'} individual lines.
    </div>
  {/if}

  <!-- Virtualized Diff Body -->
  <div
    bind:this={scrollEl}
    class="font-mono-code relative min-h-0 flex-1 overflow-auto"
    onscroll={(e) => (scrollTop = (e.currentTarget as HTMLDivElement).scrollTop)}
  >
    {#if loading}
      <div class="p-6 text-center text-xs" style="color: var(--text-muted);">Loading diff…</div>
    {:else if !diff}
      <div class="p-6 text-center text-xs" style="color: var(--text-muted);">
        Select a changed file to view syntax-highlighted diff.
      </div>
    {:else if diff.isBinary}
      <div class="p-6 text-center text-xs" style="color: var(--text-secondary);">
        Binary file changed ({diff.path}) — preview unavailable in text diff.
      </div>
    {:else if activeRowCount === 0}
      <div class="p-6 text-center text-xs" style="color: var(--text-muted);">
        No textual diff hunks (empty file or mode/rename-only change).
      </div>
    {:else if mode === 'unified'}
      <div class="relative min-w-full" style="height: {totalHeight}px;">
        <div
          class="absolute left-0 right-0"
          style="transform: translateY({startIdx * ROW_HEIGHT}px);"
        >
          {#each unifiedRows.slice(startIdx, endIdx) as row, localIdx (row.id)}
            {@const absIdx = startIdx + localIdx}
            {#if row.kind === 'expand' && row.expandInfo && stagingArea === null}
              <button
                class="flex w-full items-center gap-2 px-3 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                style="height: {ROW_HEIGHT}px; background: var(--diff-hunk-bg); color: var(--accent);"
                onclick={() =>
                  row.expandInfo &&
                  graftStore.expandContext(
                    tab,
                    row.hunkIndex,
                    row.expandInfo.startLine,
                    row.expandInfo.endLine,
                    row.expandInfo.oldLineOffset,
                  )}
              >
                <Expand size={11} />
                <span>
                  Expand up to {Math.min(20, row.expandInfo.hiddenCount)} of {row.expandInfo.hiddenCount} hidden lines
                </span>
              </button>
            {:else if row.kind === 'hunk' && row.hunk}
              <div
                class="flex items-center justify-between gap-2 px-3 text-[0.72rem] select-none"
                style="height: {ROW_HEIGHT}px; background: var(--diff-hunk-bg); color: var(--text-muted);"
              >
                <span class="truncate">{row.hunk.header}</span>
                {#if canPatch}
                  <div class="flex shrink-0 items-center gap-1 font-sans">
                    {#if stagingArea === 'unstaged'}
                      <button
                        class="rounded px-1.5 py-0.2 text-[0.65rem] font-medium hover:opacity-90"
                        style="background: var(--success); color: var(--accent-contrast);"
                        onclick={() => triggerPatch(row.hunkIndex, null, 'stage')}
                      >
                        Stage Hunk
                      </button>
                      <button
                        class="rounded px-1.5 py-0.2 text-[0.65rem] font-medium hover:bg-[var(--bg-hover)]"
                        style="color: var(--danger); border: 1px solid var(--border-strong);"
                        onclick={() => triggerPatch(row.hunkIndex, null, 'discard')}
                      >
                        Discard Hunk
                      </button>
                    {:else}
                      <button
                        class="rounded px-1.5 py-0.2 text-[0.65rem] font-medium hover:opacity-90"
                        style="background: var(--warning); color: var(--accent-contrast);"
                        onclick={() => triggerPatch(row.hunkIndex, null, 'unstage')}
                      >
                        Unstage Hunk
                      </button>
                    {/if}
                  </div>
                {/if}
              </div>
            {:else if row.kind === 'line' && row.line}
              {@const line = row.line}
              {@const isLineSelected =
                canPatch &&
                selectedHunkIndex === row.hunkIndex &&
                row.lineIndex !== undefined &&
                selectedSet.has(row.lineIndex)}
              {@const segs = mergeLineSegments(
                line.tokens,
                line.wordHighlights,
                matchesByCell.get(`${absIdx}:unified`) ?? [],
              )}
              <div
                class="flex whitespace-pre"
                style="height: {ROW_HEIGHT}px; line-height: {ROW_HEIGHT}px; background: {lineBg(line.kind, isLineSelected)};"
              >
                <!-- Interactive Line-Staging Gutter -->
                <!-- svelte-ignore a11y_click_events_have_key_events -->
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div
                  class="flex shrink-0 select-none {canPatch && line.kind !== 'context' ? 'cursor-pointer' : ''}"
                  title={canPatch && line.kind !== 'context' ? 'Click or Shift-click to select line' : ''}
                  onclick={(e) =>
                    row.lineIndex !== undefined &&
                    toggleLineSelection(row.hunkIndex, row.lineIndex, line, e.shiftKey)}
                >
                  <span
                    class="w-12 shrink-0 pr-2 text-right text-[0.72rem]"
                    style="
                      background: {gutterBg(line.kind, isLineSelected)};
                      color: {isLineSelected ? 'var(--accent-contrast)' : 'var(--text-muted)'};
                    "
                  >
                    {line.oldLine ?? ''}
                  </span>
                  <span
                    class="w-12 shrink-0 border-r pr-2 text-right text-[0.72rem]"
                    style="
                      background: {gutterBg(line.kind, isLineSelected)};
                      border-color: var(--border-subtle);
                      color: {isLineSelected ? 'var(--accent-contrast)' : 'var(--text-muted)'};
                    "
                  >
                    {line.newLine ?? ''}
                  </span>
                  <span
                    class="w-5 shrink-0 text-center"
                    style="color: {line.kind === 'add'
                      ? 'var(--success)'
                      : line.kind === 'del'
                        ? 'var(--danger)'
                        : 'var(--text-muted)'};"
                  >
                    {line.kind === 'add' ? '+' : line.kind === 'del' ? '-' : ' '}
                  </span>
                </div>
                <span class="selectable min-w-0 flex-1 pr-4">
                  {#each segs as seg, si (si)}
                    <span
                      class="tok-{seg.cls}"
                      style="
                        background: {seg.searchHighlight === 'active'
                          ? 'var(--diff-search-active)'
                          : seg.searchHighlight === 'match'
                            ? 'var(--diff-search-match)'
                            : seg.wordHighlight
                              ? wordBg(line.kind)
                              : 'transparent'};
                      "
                    >{seg.text}</span>
                  {/each}
                </span>
              </div>
            {/if}
          {/each}
        </div>
      </div>
    {:else}
      <!-- Side-by-Side Split Diff -->
      <div class="relative min-w-full" style="height: {totalHeight}px;">
        <div
          class="absolute left-0 right-0"
          style="transform: translateY({startIdx * ROW_HEIGHT}px);"
        >
          {#each splitRows.slice(startIdx, endIdx) as row, localIdx (row.id)}
            {@const absIdx = startIdx + localIdx}
            {#if row.kind === 'expand' && row.expandInfo && stagingArea === null}
              <button
                class="flex w-full items-center gap-2 px-3 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                style="height: {ROW_HEIGHT}px; background: var(--diff-hunk-bg); color: var(--accent);"
                onclick={() =>
                  row.expandInfo &&
                  graftStore.expandContext(
                    tab,
                    row.hunkIndex,
                    row.expandInfo.startLine,
                    row.expandInfo.endLine,
                    row.expandInfo.oldLineOffset,
                  )}
              >
                <Expand size={11} />
                <span>
                  Expand up to {Math.min(20, row.expandInfo.hiddenCount)} of {row.expandInfo.hiddenCount} hidden lines
                </span>
              </button>
            {:else if row.kind === 'hunk' && row.hunk}
              <div
                class="flex items-center justify-between gap-2 px-3 text-[0.72rem] select-none"
                style="height: {ROW_HEIGHT}px; background: var(--diff-hunk-bg); color: var(--text-muted);"
              >
                <span class="truncate">{row.hunk.header}</span>
                {#if canPatch}
                  <div class="flex shrink-0 items-center gap-1 font-sans">
                    {#if stagingArea === 'unstaged'}
                      <button
                        class="rounded px-1.5 py-0.2 text-[0.65rem] font-medium"
                        style="background: var(--success); color: var(--accent-contrast);"
                        onclick={() => triggerPatch(row.hunkIndex, null, 'stage')}
                      >
                        Stage Hunk
                      </button>
                      <button
                        class="rounded px-1.5 py-0.2 text-[0.65rem] font-medium"
                        style="color: var(--danger); border: 1px solid var(--border-strong);"
                        onclick={() => triggerPatch(row.hunkIndex, null, 'discard')}
                      >
                        Discard Hunk
                      </button>
                    {:else}
                      <button
                        class="rounded px-1.5 py-0.2 text-[0.65rem] font-medium"
                        style="background: var(--warning); color: var(--accent-contrast);"
                        onclick={() => triggerPatch(row.hunkIndex, null, 'unstage')}
                      >
                        Unstage Hunk
                      </button>
                    {/if}
                  </div>
                {/if}
              </div>
            {:else if row.kind === 'pair'}
              {@const leftSegs = row.left
                ? mergeLineSegments(
                    row.left.tokens,
                    row.left.wordHighlights,
                    matchesByCell.get(`${absIdx}:left`) ?? [],
                  )
                : []}
              {@const rightSegs = row.right
                ? mergeLineSegments(
                    row.right.tokens,
                    row.right.wordHighlights,
                    matchesByCell.get(`${absIdx}:right`) ??
                      (row.right === row.left ? matchesByCell.get(`${absIdx}:left`) ?? [] : []),
                  )
                : []}
              <div
                class="grid grid-cols-2 whitespace-pre"
                style="height: {ROW_HEIGHT}px; line-height: {ROW_HEIGHT}px;"
              >
                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div
                  class="flex min-w-0 overflow-hidden border-r"
                  style="border-color: var(--border-subtle); background: {lineBg(row.left?.kind)};"
                  onmousedown={() => (splitSelectSide = 'left')}
                >
                  <span
                    class="w-11 shrink-0 border-r pr-2 text-right text-[0.72rem] select-none"
                    style="background: {gutterBg(row.left?.kind)}; border-color: var(--border-subtle); color: var(--text-muted);"
                  >
                    {row.left?.oldLine ?? ''}
                  </span>
                  <span
                    class="min-w-0 flex-1 overflow-hidden px-2"
                    style="user-select: {splitSelectSide === 'right' ? 'none' : 'text'};"
                  >
                    {#each leftSegs as seg, si (si)}
                      <span
                        class="tok-{seg.cls}"
                        style="
                          background: {seg.searchHighlight === 'active'
                            ? 'var(--diff-search-active)'
                            : seg.searchHighlight === 'match'
                              ? 'var(--diff-search-match)'
                              : seg.wordHighlight && row.left
                                ? wordBg(row.left.kind)
                                : 'transparent'};
                        "
                      >{seg.text}</span>
                    {/each}
                  </span>
                </div>

                <!-- svelte-ignore a11y_no_static_element_interactions -->
                <div
                  class="flex min-w-0 overflow-hidden"
                  style="background: {lineBg(row.right?.kind)};"
                  onmousedown={() => (splitSelectSide = 'right')}
                >
                  <span
                    class="w-11 shrink-0 border-r pr-2 text-right text-[0.72rem] select-none"
                    style="background: {gutterBg(row.right?.kind)}; border-color: var(--border-subtle); color: var(--text-muted);"
                  >
                    {row.right?.newLine ?? ''}
                  </span>
                  <span
                    class="min-w-0 flex-1 overflow-hidden px-2"
                    style="user-select: {splitSelectSide === 'left' ? 'none' : 'text'};"
                  >
                    {#each rightSegs as seg, si (si)}
                      <span
                        class="tok-{seg.cls}"
                        style="
                          background: {seg.searchHighlight === 'active'
                            ? 'var(--diff-search-active)'
                            : seg.searchHighlight === 'match'
                              ? 'var(--diff-search-match)'
                              : seg.wordHighlight && row.right
                                ? wordBg(row.right.kind)
                                : 'transparent'};
                        "
                      >{seg.text}</span>
                    {/each}
                  </span>
                </div>
              </div>
            {/if}
          {/each}
        </div>
      </div>
    {/if}
  </div>
</div>
