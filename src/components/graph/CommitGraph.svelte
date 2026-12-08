<script lang="ts">
  import {
    Copy,
    Filter,
    GitBranchPlus,
    GitCommitHorizontal,
    GitCompareArrows,
    GitPullRequestArrow,
    RotateCcw,
    Search,
    Tag,
    Undo2,
    X,
  } from '@lucide/svelte';
  import { api, type GraphRow } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatAbsoluteTime, formatRelativeTime } from '../../lib/utils/format';
  import type { BranchTagModalRequest } from '../modals/BranchTagModal.svelte';

  let {
    tab,
    onOpenModal = undefined,
  }: {
    tab: RepoTabState;
    onOpenModal?: (req: BranchTagModalRequest) => void;
  } = $props();

  interface SyntheticRow {
    kind: 'worktree' | 'index';
    label: string;
    badge: string;
    detail: string;
    color: string;
    hasTopRail: boolean;
    hasBottomRail: boolean;
  }

  const ROW_HEIGHT = $derived(Math.max(30, Math.round(graftStore.settings.uiFontSize * 2.25)));
  const OVERSCAN = 20;
  const LANE_SPACING = 15;
  const GRAPH_PADDING_X = 14;

  let scrollEl = $state<HTMLDivElement | null>(null);
  let viewportHeight = $state(420);
  let scrollTop = $state(0);
  let searchMode = $state<'message' | 'author' | 'path' | 'hash'>('message');
  let searchInput = $state('');
  let searchTimer: ReturnType<typeof setTimeout> | null = null;
  let commitMenu = $state<{ x: number; y: number; row: GraphRow } | null>(null);

  let sliceStart = $state(0);
  let sliceRows = $state<GraphRow[]>([]);
  let lastFetchKey = '';

  const unstagedCount = $derived(
    (tab.workingStatus?.unstaged.length ?? 0) + (tab.workingStatus?.conflicted.length ?? 0),
  );
  const stagedCount = $derived(tab.workingStatus?.staged.length ?? 0);

  const syntheticRows = $derived.by((): SyntheticRow[] => {
    const list: SyntheticRow[] = [];
    const hasWorktree = unstagedCount > 0;
    const hasIndex = stagedCount > 0;

    if (hasWorktree) {
      const conflicts = tab.workingStatus?.conflicted.length ?? 0;
      const parts = [`${tab.workingStatus?.unstaged.length ?? 0} unstaged`];
      if (conflicts > 0) parts.push(`${conflicts} conflicted`);
      list.push({
        kind: 'worktree',
        label: `Working directory (${parts.join(', ')})`,
        badge: 'Working Dir',
        detail: 'Unstaged changes',
        color: 'var(--danger)',
        hasTopRail: false,
        hasBottomRail: hasIndex || tab.totalCommits > 0,
      });
    }

    if (hasIndex) {
      list.push({
        kind: 'index',
        label: `Commit index (${stagedCount} staged file${stagedCount === 1 ? '' : 's'})`,
        badge: 'Staged',
        detail: 'Ready to commit',
        color: 'var(--success)',
        hasTopRail: hasWorktree,
        hasBottomRail: tab.totalCommits > 0,
      });
    }

    return list;
  });

  const syntheticOffsetPx = $derived(syntheticRows.length * ROW_HEIGHT);
  const totalHeight = $derived((syntheticRows.length + tab.totalCommits) * ROW_HEIGHT);
  const commitScrollTop = $derived(Math.max(0, scrollTop - syntheticOffsetPx));
  const visibleStart = $derived(Math.max(0, Math.floor(commitScrollTop / ROW_HEIGHT) - OVERSCAN));
  const visibleCount = $derived(Math.ceil(viewportHeight / ROW_HEIGHT) + OVERSCAN * 2);
  const graphColWidth = $derived(
    Math.min(240, Math.max(54, tab.maxLanes * LANE_SPACING + GRAPH_PADDING_X * 2)),
  );

  $effect(() => {
    const el = scrollEl;
    if (!el) return;
    viewportHeight = el.clientHeight || 420;
    const ro = new ResizeObserver((entries) => {
      for (const entry of entries) {
        viewportHeight = entry.contentRect.height || 420;
      }
    });
    ro.observe(el);
    return () => ro.disconnect();
  });

  $effect(() => {
    const repoId = tab.info.id;
    const version = tab.graphVersion;
    const total = tab.totalCommits;
    const start = visibleStart;
    const count = visibleCount;

    if (total === 0) {
      sliceRows = [];
      sliceStart = 0;
      lastFetchKey = '';
      return;
    }

    const fetchKey = `${repoId}:${version}:${start}:${count}`;
    if (fetchKey === lastFetchKey) return;
    lastFetchKey = fetchKey;

    let cancelled = false;
    api
      .getGraphSlice(repoId, start, count)
      .then((res) => {
        if (cancelled) return;
        sliceStart = res.start;
        sliceRows = res.rows;
      })
      .catch(() => {});

    return () => {
      cancelled = true;
    };
  });

  $effect(() => {
    const target = tab.jumpToRowIndex;
    if (target === null || !scrollEl) return;
    const top = Math.max(0, (syntheticRows.length + target) * ROW_HEIGHT - viewportHeight / 3);
    scrollEl.scrollTop = top;
    scrollTop = top;
    tab.jumpToRowIndex = null;
  });

  function onScroll(e: Event) {
    scrollTop = (e.currentTarget as HTMLDivElement).scrollTop;
  }

  function applySearch(val: string, mode = searchMode) {
    const clean = val.trim();
    if (mode === 'hash') {
      if (clean.length >= 4) {
        graftStore.jumpToCommitHash(tab, clean);
      }
      return;
    }
    graftStore.applyGraphFilter(tab, {
      search: mode === 'message' ? clean || null : null,
      author: mode === 'author' ? clean || null : null,
      path: mode === 'path' ? clean || null : null,
    });
  }

  function onSearchInput(val: string) {
    searchInput = val;
    if (searchTimer) clearTimeout(searchTimer);
    searchTimer = setTimeout(() => applySearch(val), 240);
  }

  function clearSearch() {
    searchInput = '';
    graftStore.applyGraphFilter(tab, { search: null, author: null, path: null });
  }

  function openCommitContextMenu(row: GraphRow, e: MouseEvent) {
    e.preventDefault();
    graftStore.selectCommit(tab, row.hash, row.index);
    const x = Math.min(e.clientX, window.innerWidth - 240);
    const y = Math.min(e.clientY, window.innerHeight - 310);
    commitMenu = { x: Math.max(8, x), y: Math.max(8, y), row };
  }

  function laneX(lane: number): number {
    return GRAPH_PADDING_X + lane * LANE_SPACING;
  }

  function laneColor(colorIdx: number): string {
    return `var(--graph-lane-${colorIdx % 8})`;
  }

  function edgePath(fromLane: number, toLane: number, half: 'top' | 'bottom'): string {
    const x1 = laneX(fromLane);
    const x2 = laneX(toLane);
    const midY = ROW_HEIGHT / 2;
    if (half === 'top') {
      if (fromLane === toLane) return `M ${x1} 0 L ${x1} ${midY}`;
      return `M ${x1} 0 C ${x1} ${midY * 0.65}, ${x2} ${midY * 0.35}, ${x2} ${midY}`;
    } else {
      if (fromLane === toLane) return `M ${x1} ${midY} L ${x1} ${ROW_HEIGHT}`;
      return `M ${x1} ${midY} C ${x1} ${midY + midY * 0.65}, ${x2} ${midY + midY * 0.35}, ${x2} ${ROW_HEIGHT}`;
    }
  }

  async function moveSelection(delta: number) {
    const totalCombined = syntheticRows.length + tab.totalCommits;
    if (totalCombined === 0) return;

    let currentCombined = 0;
    if (tab.selectedSynthetic !== null) {
      const sIdx = syntheticRows.findIndex((r) => r.kind === tab.selectedSynthetic);
      currentCombined = sIdx >= 0 ? sIdx : 0;
    } else if (tab.selectedRowIndex !== null) {
      currentCombined = syntheticRows.length + tab.selectedRowIndex;
    }

    const nextCombined = Math.max(0, Math.min(totalCombined - 1, currentCombined + delta));

    if (nextCombined < syntheticRows.length) {
      await graftStore.selectSynthetic(tab, syntheticRows[nextCombined].kind);
    } else {
      const commitIdx = nextCombined - syntheticRows.length;
      const localRow = sliceRows.find((r) => r.index === commitIdx);
      if (localRow) {
        await graftStore.selectCommit(tab, localRow.hash, commitIdx);
      } else {
        const res = await api.getGraphSlice(tab.info.id, commitIdx, 1);
        if (res.rows[0]) {
          await graftStore.selectCommit(tab, res.rows[0].hash, commitIdx);
        }
      }
    }

    if (scrollEl) {
      const rowTop = nextCombined * ROW_HEIGHT;
      const rowBottom = rowTop + ROW_HEIGHT;
      if (rowTop < scrollEl.scrollTop) {
        scrollEl.scrollTop = rowTop;
      } else if (rowBottom > scrollEl.scrollTop + viewportHeight) {
        scrollEl.scrollTop = rowBottom - viewportHeight;
      }
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') {
      e.preventDefault();
      moveSelection(1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      moveSelection(-1);
    }
  }

  function confirmReset(row: GraphRow, mode: 'soft' | 'mixed' | 'hard') {
    commitMenu = null;
    if (mode === 'hard') {
      if (
        !window.confirm(
          `HARD reset current branch to ${row.shortHash} ("${row.subject}")?\n\nAll uncommitted working tree & staged changes will be permanently lost!`,
        )
      ) {
        return;
      }
    }
    graftStore.resetToCommit(tab, row.hash, mode);
  }
</script>

<svelte:window onclick={() => (commitMenu = null)} />

<section class="flex h-full min-h-0 flex-col" style="background: var(--bg-canvas);">
  <!-- Graph Multi-Field Search & Filter Toolbar -->
  <div
    class="flex h-9 shrink-0 items-center justify-between gap-2 border-b px-3 text-xs"
    style="background: var(--bg-surface); border-color: var(--border-subtle);"
  >
    <div class="flex min-w-0 flex-1 items-center gap-2">
      <div
        class="flex w-96 max-w-full items-center overflow-hidden rounded border"
        style="background: var(--bg-canvas); border-color: var(--border-subtle);"
      >
        <select
          class="border-r bg-transparent px-2 py-1 text-[0.72rem] outline-none"
          style="border-color: var(--border-subtle); color: var(--text-secondary);"
          value={searchMode}
          onchange={(e) => {
            searchMode = (e.currentTarget as HTMLSelectElement).value as typeof searchMode;
            if (searchInput.trim()) applySearch(searchInput, searchMode);
          }}
        >
          <option value="message">Message</option>
          <option value="author">Author</option>
          <option value="path">File Path</option>
          <option value="hash">Jump SHA</option>
        </select>
        <div class="flex min-w-0 flex-1 items-center gap-1.5 px-2 py-1">
          <Search size={12} style="color: var(--text-muted);" class="shrink-0" />
          <input
            value={searchInput}
            oninput={(e) => onSearchInput((e.currentTarget as HTMLInputElement).value)}
            onkeydown={(e) => e.key === 'Enter' && applySearch(searchInput)}
            placeholder={searchMode === 'message'
              ? 'Filter commit messages...'
              : searchMode === 'author'
                ? 'Filter by author name/email...'
                : searchMode === 'path'
                  ? 'Filter commits touching path...'
                  : 'Paste commit hash & press Enter...'}
            class="w-full bg-transparent text-xs outline-none"
            style="color: var(--text-primary);"
          />
          {#if searchInput}
            <button
              class="rounded p-0.5 hover:bg-[var(--bg-hover)]"
              style="color: var(--text-muted);"
              onclick={clearSearch}
            >
              <X size={11} />
            </button>
          {/if}
        </div>
      </div>

      {#if tab.filter.refName}
        <span
          class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem]"
          style="background: var(--bg-selection); color: var(--accent); border: 1px solid var(--border-strong);"
        >
          <Filter size={11} />
          <span>{tab.filter.refName.replace(/^refs\/(heads|remotes|tags)\//, '')}</span>
          <button
            class="ml-0.5 rounded hover:bg-[var(--bg-hover)]"
            onclick={() => graftStore.applyGraphFilter(tab, { refName: null })}
          >
            <X size={11} />
          </button>
        </span>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-2 text-[0.72rem]" style="color: var(--text-muted);">
      <GitCommitHorizontal size={13} />
      <span>
        {tab.totalCommits.toLocaleString()} commit{tab.totalCommits === 1 ? '' : 's'}
        {#if tab.streaming}
          (streaming…)
        {/if}
      </span>
    </div>
  </div>

  <!-- Column Header -->
  <div
    class="flex h-6 shrink-0 items-center border-b px-2 text-[0.72rem] font-medium select-none"
    style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-muted);"
  >
    <div style="width: {graphColWidth}px;" class="shrink-0 pl-1">Graph</div>
    <div class="min-w-0 flex-1 pl-2">Description</div>
    <div class="w-36 shrink-0 px-2">Author</div>
    <div class="w-24 shrink-0 px-2 text-right">Date</div>
    <div class="w-20 shrink-0 px-2 text-right">Hash</div>
  </div>

  <!-- Virtualized Scroll Area -->
  <div
    bind:this={scrollEl}
    role="listbox"
    aria-label="Commit history graph"
    tabindex="0"
    class="relative min-h-0 flex-1 overflow-y-auto outline-none"
    onscroll={onScroll}
    onkeydown={handleKeydown}
  >
    {#if tab.totalCommits === 0 && syntheticRows.length === 0 && !tab.streaming}
      <div
        class="flex h-full items-center justify-center text-xs"
        style="color: var(--text-muted);"
      >
        No commits match the current view.
      </div>
    {:else}
      <div class="relative w-full" style="height: {totalHeight}px;">
        <!-- Artificial Git Extensions Rows (Working directory + Commit index) -->
        {#if syntheticRows.length > 0}
          <div class="absolute left-0 right-0 top-0">
            {#each syntheticRows as srow (srow.kind)}
              {@const selected = tab.selectedSynthetic === srow.kind}
              <!-- svelte-ignore a11y_click_events_have_key_events -->
              <!-- svelte-ignore a11y_no_static_element_interactions -->
              <div
                class="flex cursor-pointer items-center border-b px-2 text-xs transition-colors"
                style="
                  height: {ROW_HEIGHT}px;
                  background: {selected ? 'var(--bg-selection)' : 'transparent'};
                  border-color: var(--border-subtle);
                "
                onclick={() => graftStore.selectSynthetic(tab, srow.kind)}
                ondblclick={() => {
                  tab.viewMode = 'changes';
                  graftStore.refreshWorkingStatus(tab);
                }}
                title="Click to inspect changes below; double-click to open full Commit view"
              >
                <div class="h-full shrink-0 overflow-hidden" style="width: {graphColWidth}px;">
                  <svg width={graphColWidth} height={ROW_HEIGHT} class="block">
                    {#if srow.hasTopRail}
                      <line
                        x1={laneX(0)}
                        y1="0"
                        x2={laneX(0)}
                        y2={ROW_HEIGHT / 2}
                        stroke={srow.color}
                        stroke-width="2"
                        stroke-dasharray="3 2"
                      />
                    {/if}
                    {#if srow.hasBottomRail}
                      <line
                        x1={laneX(0)}
                        y1={ROW_HEIGHT / 2}
                        x2={laneX(0)}
                        y2={ROW_HEIGHT}
                        stroke={srow.color}
                        stroke-width="2"
                        stroke-dasharray="3 2"
                      />
                    {/if}
                    <circle
                      cx={laneX(0)}
                      cy={ROW_HEIGHT / 2}
                      r="4.5"
                      fill="var(--bg-canvas)"
                      stroke={srow.color}
                      stroke-width="2"
                    />
                  </svg>
                </div>

                <div class="flex min-w-0 flex-1 items-center gap-1.5 pl-2">
                  <span
                    class="shrink-0 rounded px-1.5 py-0.5 text-[0.65rem] font-semibold leading-none"
                    style="background: {srow.color}; color: var(--accent-contrast);"
                  >
                    {srow.badge}
                  </span>
                  <span class="truncate font-medium italic" style="color: var(--text-primary);">
                    {srow.label}
                  </span>
                </div>

                <div class="w-36 shrink-0 truncate px-2 text-[0.72rem]" style="color: var(--text-muted);">
                  {srow.detail}
                </div>
                <div class="w-24 shrink-0 px-2 text-right text-[0.72rem]" style="color: var(--text-muted);">
                  Now
                </div>
                <div class="w-20 shrink-0 px-2 text-right font-mono text-[0.72rem]" style="color: var(--text-muted);">
                  {srow.kind === 'worktree' ? 'WORKTREE' : 'INDEX'}
                </div>
              </div>
            {/each}
          </div>
        {/if}

        <!-- Real Commits -->
        <div
          class="absolute left-0 right-0"
          style="transform: translateY({syntheticOffsetPx + sliceStart * ROW_HEIGHT}px);"
        >
          {#each sliceRows as row (row.hash)}
            {@const selected = tab.selectedSynthetic === null && tab.selectedHash === row.hash}
            {@const isHead = row.refs.some((r) => r.kind === 'head')}
            {@const isMerge = row.parents.length > 1}
            {@const connectFromSynthetic = row.index === 0 && syntheticRows.length > 0}
            <!-- svelte-ignore a11y_click_events_have_key_events -->
            <!-- svelte-ignore a11y_no_static_element_interactions -->
            <div
              class="flex cursor-pointer items-center border-b px-2 text-xs transition-colors"
              style="
                height: {ROW_HEIGHT}px;
                background: {selected ? 'var(--bg-selection)' : 'transparent'};
                border-color: transparent;
              "
              onclick={() => graftStore.selectCommit(tab, row.hash, row.index)}
              oncontextmenu={(e) => openCommitContextMenu(row, e)}
            >
              <div class="h-full shrink-0 overflow-hidden" style="width: {graphColWidth}px;">
                <svg width={graphColWidth} height={ROW_HEIGHT} class="block">
                  {#if connectFromSynthetic}
                    <line
                      x1={laneX(0)}
                      y1="0"
                      x2={laneX(row.lane)}
                      y2={ROW_HEIGHT / 2}
                      stroke={syntheticRows[syntheticRows.length - 1].color}
                      stroke-width="2"
                      stroke-dasharray="3 2"
                    />
                  {/if}
                  {#each row.topEdges as edge, ei (ei)}
                    <path
                      d={edgePath(edge.fromLane, edge.toLane, 'top')}
                      fill="none"
                      stroke={laneColor(edge.color)}
                      stroke-width="2"
                      stroke-linecap="round"
                    />
                  {/each}
                  {#each row.bottomEdges as edge, ei (ei)}
                    <path
                      d={edgePath(edge.fromLane, edge.toLane, 'bottom')}
                      fill="none"
                      stroke={laneColor(edge.color)}
                      stroke-width="2"
                      stroke-linecap="round"
                    />
                  {/each}
                  <circle
                    cx={laneX(row.lane)}
                    cy={ROW_HEIGHT / 2}
                    r={isHead ? 5 : isMerge ? 4.5 : 3.8}
                    fill={isMerge ? 'var(--bg-canvas)' : laneColor(row.color)}
                    stroke={isHead ? 'var(--text-primary)' : laneColor(row.color)}
                    stroke-width={isHead || isMerge ? 2 : 1.5}
                  />
                </svg>
              </div>

              <div class="flex min-w-0 flex-1 items-center gap-1.5 pl-2">
                {#each row.refs as badge (badge.kind + ':' + badge.name)}
                  <span
                    class="shrink-0 rounded px-1.5 py-0.5 text-[0.65rem] font-semibold leading-none"
                    style="
                      background: {badge.kind === 'head'
                        ? 'var(--success)'
                        : badge.kind === 'local'
                          ? 'var(--accent)'
                          : badge.kind === 'tag'
                            ? 'var(--warning)'
                            : 'var(--bg-elevated)'};
                      color: {badge.kind === 'remote'
                        ? 'var(--info)'
                        : 'var(--accent-contrast)'};
                      border: 1px solid {badge.kind === 'remote'
                        ? 'var(--border-strong)'
                        : 'transparent'};
                    "
                  >
                    {badge.name}
                  </span>
                {/each}
                <span
                  class="truncate {isHead ? 'font-semibold' : ''}"
                  style="color: var(--text-primary);"
                >
                  {row.subject}
                </span>
              </div>

              <div class="w-36 shrink-0 truncate px-2 text-[0.72rem]" style="color: var(--text-secondary);">
                {row.authorName}
              </div>

              <div
                class="w-24 shrink-0 truncate px-2 text-right text-[0.72rem]"
                style="color: var(--text-muted);"
                title={formatAbsoluteTime(row.authorTime)}
              >
                {formatRelativeTime(row.authorTime)}
              </div>

              <div
                class="w-20 shrink-0 px-2 text-right font-mono text-[0.72rem]"
                style="color: var(--text-muted);"
              >
                {row.shortHash}
              </div>
            </div>
          {/each}
        </div>
      </div>
    {/if}
  </div>

  <!-- Commit Row Right-Click Power Context Menu -->
  {#if commitMenu}
    {@const row = commitMenu.row}
    <div
      class="fixed z-50 w-56 rounded-md py-1 text-xs shadow-2xl"
      style="
        left: {commitMenu.x}px;
        top: {commitMenu.y}px;
        background: var(--bg-surface);
        border: 1px solid var(--border-strong);
      "
    >
      <div
        class="border-b px-3 py-1 font-mono text-[0.65rem]"
        style="border-color: var(--border-subtle); color: var(--text-muted);"
      >
        {row.shortHash} — {row.subject.slice(0, 28)}
      </div>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        style="color: var(--accent);"
        onclick={() => {
          commitMenu = null;
          graftStore.interactiveRebaseBase = row.hash;
        }}
      >
        <GitCompareArrows size={13} />
        <span>Interactive Rebase from here…</span>
      </button>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        onclick={() => {
          commitMenu = null;
          onOpenModal?.({ kind: 'create-branch', startPoint: row.hash });
        }}
      >
        <GitBranchPlus size={13} />
        <span>Create Branch here…</span>
      </button>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        onclick={() => {
          commitMenu = null;
          onOpenModal?.({ kind: 'create-tag', target: row.hash });
        }}
      >
        <Tag size={13} />
        <span>Create Tag here…</span>
      </button>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        onclick={() => {
          commitMenu = null;
          graftStore.checkoutRef(tab, row.hash);
        }}
      >
        <GitCommitHorizontal size={13} />
        <span>Checkout Commit (Detached)</span>
      </button>

      <div class="my-1 border-t" style="border-color: var(--border-subtle);"></div>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        onclick={() => {
          commitMenu = null;
          graftStore.cherryPick(tab, row.hash, false);
        }}
      >
        <GitPullRequestArrow size={13} style="color: var(--success);" />
        <span>Cherry-Pick Commit</span>
      </button>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        onclick={() => {
          commitMenu = null;
          graftStore.revertCommit(tab, row.hash, false);
        }}
      >
        <Undo2 size={13} style="color: var(--warning);" />
        <span>Revert Commit</span>
      </button>

      <div class="my-1 border-t" style="border-color: var(--border-subtle);"></div>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        onclick={() => confirmReset(row, 'soft')}
      >
        <RotateCcw size={13} />
        <span>Reset Branch Here (Soft)</span>
      </button>
      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        onclick={() => confirmReset(row, 'mixed')}
      >
        <RotateCcw size={13} style="color: var(--warning);" />
        <span>Reset Branch Here (Mixed)</span>
      </button>
      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        style="color: var(--danger);"
        onclick={() => confirmReset(row, 'hard')}
      >
        <RotateCcw size={13} />
        <span>Reset Branch Here (Hard)</span>
      </button>

      <div class="my-1 border-t" style="border-color: var(--border-subtle);"></div>

      <button
        class="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-[var(--bg-hover)]"
        style="color: var(--text-secondary);"
        onclick={() => {
          commitMenu = null;
          navigator.clipboard?.writeText(row.hash).catch(() => {});
          graftStore.notify(`Copied ${row.shortHash}`);
        }}
      >
        <Copy size={13} />
        <span>Copy Full SHA</span>
      </button>
    </div>
  {/if}
</section>
