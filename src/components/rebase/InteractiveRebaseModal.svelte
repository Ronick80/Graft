<script lang="ts">
  import { ArrowDown, ArrowUp, GitCompareArrows, GripVertical, Loader2, Play, X } from '@lucide/svelte';
  import { api, type RebaseCommitItem, type RebasePlanEntry } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatRelativeTime } from '../../lib/utils/format';

  let { tab }: { tab: RepoTabState } = $props();

  type RebaseAction = RebasePlanEntry['action'];
  interface PlanRow extends RebaseCommitItem {
    action: RebaseAction;
    newMessage: string;
  }

  let rows = $state<PlanRow[]>([]);
  let loading = $state(false);
  let running = $state(false);
  let loadError = $state<string | null>(null);
  let selectedIdx = $state(0);
  let dragFromIdx = $state<number | null>(null);
  let autosquash = $state(false);
  let rebaseMerges = $state(false);

  const baseHash = $derived(graftStore.interactiveRebaseBase);

  $effect(() => {
    const base = baseHash;
    if (!base) return;
    loading = true;
    loadError = null;
    rows = [];
    selectedIdx = 0;

    api
      .prepareInteractiveRebase(tab.info.id, base)
      .then((items) => {
        rows = items.map((c) => ({
          ...c,
          action: 'pick',
          newMessage: c.body ? `${c.subject}\n\n${c.body}` : c.subject,
        }));
      })
      .catch((err) => {
        loadError =
          err && typeof err === 'object' && 'message' in err
            ? String((err as { message: unknown }).message)
            : String(err);
      })
      .finally(() => {
        loading = false;
      });
  });

  function moveRow(from: number, to: number) {
    if (to < 0 || to >= rows.length || from === to) return;
    const next = [...rows];
    const [moved] = next.splice(from, 1);
    next.splice(to, 0, moved);
    rows = next;
    selectedIdx = to;
  }

  function setAction(idx: number, action: RebaseAction) {
    if (!rows[idx]) return;
    // First commit in a rebase cannot be squash/fixup
    if (idx === 0 && (action === 'squash' || action === 'fixup')) return;
    rows[idx].action = action;
  }

  function actionColor(action: RebaseAction): string {
    switch (action) {
      case 'pick':
        return 'var(--accent)';
      case 'reword':
        return 'var(--info)';
      case 'edit':
        return 'var(--warning)';
      case 'squash':
      case 'fixup':
        return 'var(--success)';
      case 'drop':
        return 'var(--danger)';
    }
  }

  function handleKeydown(e: KeyboardEvent) {
    const target = e.target as HTMLElement | null;
    if (target && (target.tagName === 'TEXTAREA' || target.tagName === 'INPUT' || target.tagName === 'SELECT')) {
      return;
    }
    if (e.key === 'Escape') {
      e.preventDefault();
      if (!running) graftStore.interactiveRebaseBase = null;
      return;
    }
    if (rows.length === 0) return;

    if (e.altKey && e.key === 'ArrowUp') {
      e.preventDefault();
      moveRow(selectedIdx, selectedIdx - 1);
    } else if (e.altKey && e.key === 'ArrowDown') {
      e.preventDefault();
      moveRow(selectedIdx, selectedIdx + 1);
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      selectedIdx = Math.max(0, selectedIdx - 1);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      selectedIdx = Math.min(rows.length - 1, selectedIdx + 1);
    } else {
      const k = e.key.toLowerCase();
      if (k === 'p') setAction(selectedIdx, 'pick');
      else if (k === 'r') setAction(selectedIdx, 'reword');
      else if (k === 'e') setAction(selectedIdx, 'edit');
      else if (k === 's') setAction(selectedIdx, 'squash');
      else if (k === 'f') setAction(selectedIdx, 'fixup');
      else if (k === 'd') setAction(selectedIdx, 'drop');
    }
  }

  async function startRebase() {
    if (!baseHash || rows.length === 0) return;
    running = true;
    const plan: RebasePlanEntry[] = rows.map((r) => ({
      hash: r.hash,
      action: r.action,
      subject: r.subject,
      newMessage: r.action === 'reword' || r.action === 'squash' ? r.newMessage : null,
    }));
    await graftStore.executeInteractiveRebase(tab, baseHash, plan, autosquash, rebaseMerges);
    running = false;
    graftStore.interactiveRebaseBase = null;
  }
</script>

{#if baseHash}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.56);"
    onclick={() => !running && (graftStore.interactiveRebaseBase = null)}
    onkeydown={handleKeydown}
  >
    <div
      class="flex max-h-[86vh] w-[820px] max-w-[95vw] flex-col rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div
        class="flex shrink-0 items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2 text-sm font-semibold">
          <GitCompareArrows size={16} style="color: var(--accent);" />
          <span>Interactive Rebase</span>
          <span
            class="rounded px-2 py-0.5 font-mono text-[0.72rem]"
            style="background: var(--bg-canvas); color: var(--text-secondary);"
          >
            onto {baseHash.slice(0, 8)}
          </span>
        </div>
        <button
          disabled={running}
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.interactiveRebaseBase = null)}
        >
          <X size={15} />
        </button>
      </div>

      <!-- Hotkey Hints Bar -->
      <div
        class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b px-4 py-1.5 text-[0.72rem]"
        style="background: var(--bg-elevated); border-color: var(--border-subtle); color: var(--text-muted);"
      >
        <span>
          Order: oldest (top) → newest (bottom). Drag rows or press <kbd class="font-mono">Alt+↑/↓</kbd> to reorder;
          <kbd class="font-mono">p</kbd> pick, <kbd class="font-mono">r</kbd> reword,
          <kbd class="font-mono">e</kbd> edit, <kbd class="font-mono">s</kbd> squash,
          <kbd class="font-mono">f</kbd> fixup, <kbd class="font-mono">d</kbd> drop.
        </span>
      </div>

      <!-- Rebase Plan Rows -->
      <div class="min-h-0 flex-1 overflow-y-auto p-3 space-y-1.5">
        {#if loading}
          <div class="p-8 text-center text-xs" style="color: var(--text-muted);">
            Loading commits since {baseHash.slice(0, 8)}…
          </div>
        {:else if loadError}
          <div
            class="rounded p-4 text-xs"
            style="background: rgba(248, 113, 113, 0.14); color: var(--danger);"
          >
            {loadError}
          </div>
        {:else if rows.length === 0}
          <div class="p-8 text-center text-xs" style="color: var(--text-muted);">
            No commits found between <code class="font-mono">{baseHash.slice(0, 8)}</code> and HEAD.
            Select an ancestor commit of your current branch.
          </div>
        {:else}
          {#each rows as row, idx (row.hash)}
            {@const isSelected = idx === selectedIdx}
            <div
              draggable="true"
              class="rounded-md border transition-colors"
              style="
                background: {isSelected ? 'var(--bg-selection)' : 'var(--bg-canvas)'};
                border-color: {isSelected ? 'var(--accent)' : 'var(--border-subtle)'};
                opacity: {row.action === 'drop' ? 0.55 : 1};
              "
              onclick={() => (selectedIdx = idx)}
              ondragstart={() => (dragFromIdx = idx)}
              ondragover={(e) => e.preventDefault()}
              ondrop={() => {
                if (dragFromIdx !== null) moveRow(dragFromIdx, idx);
                dragFromIdx = null;
              }}
            >
              <div class="flex items-center gap-2 px-2.5 py-2 text-xs">
                <span class="cursor-grab" style="color: var(--text-muted);" title="Drag to reorder">
                  <GripVertical size={14} />
                </span>

                <select
                  class="w-24 shrink-0 rounded px-2 py-1 font-semibold outline-none"
                  style="
                    background: var(--bg-surface);
                    color: {actionColor(row.action)};
                    border: 1px solid var(--border-strong);
                  "
                  value={row.action}
                  onchange={(e) =>
                    setAction(idx, (e.currentTarget as HTMLSelectElement).value as RebaseAction)}
                >
                  <option value="pick">pick</option>
                  <option value="reword">reword</option>
                  <option value="edit">edit</option>
                  <option value="squash" disabled={idx === 0}>squash</option>
                  <option value="fixup" disabled={idx === 0}>fixup</option>
                  <option value="drop">drop</option>
                </select>

                <span class="w-16 shrink-0 font-mono text-[0.72rem]" style="color: var(--text-muted);">
                  {row.shortHash}
                </span>

                <span
                  class="min-w-0 flex-1 truncate {row.action === 'drop' ? 'line-through' : ''}"
                  style="color: var(--text-primary);"
                >
                  {row.subject}
                </span>

                <span class="hidden w-28 shrink-0 truncate text-[0.72rem] sm:inline" style="color: var(--text-secondary);">
                  {row.authorName}
                </span>
                <span class="hidden w-16 shrink-0 text-right text-[0.72rem] md:inline" style="color: var(--text-muted);">
                  {formatRelativeTime(row.authorTime)}
                </span>

                <div class="flex shrink-0 items-center gap-0.5">
                  <button
                    disabled={idx === 0}
                    class="rounded p-1 hover:bg-[var(--bg-hover)] disabled:opacity-30"
                    style="color: var(--text-secondary);"
                    title="Move Up (Alt+↑)"
                    onclick={(e) => {
                      e.stopPropagation();
                      moveRow(idx, idx - 1);
                    }}
                  >
                    <ArrowUp size={12} />
                  </button>
                  <button
                    disabled={idx === rows.length - 1}
                    class="rounded p-1 hover:bg-[var(--bg-hover)] disabled:opacity-30"
                    style="color: var(--text-secondary);"
                    title="Move Down (Alt+↓)"
                    onclick={(e) => {
                      e.stopPropagation();
                      moveRow(idx, idx + 1);
                    }}
                  >
                    <ArrowDown size={12} />
                  </button>
                </div>
              </div>

              {#if row.action === 'reword' || row.action === 'squash'}
                <div
                  class="border-t px-3 py-2"
                  style="border-color: var(--border-subtle); background: var(--bg-surface);"
                >
                  <label
                    for="rebase-msg-{row.hash}"
                    class="mb-1 block text-[0.72rem]"
                    style="color: var(--text-secondary);"
                  >
                    {row.action === 'reword' ? 'New commit message:' : 'Combined squash commit message:'}
                  </label>
                  <textarea
                    id="rebase-msg-{row.hash}"
                    bind:value={row.newMessage}
                    rows="2"
                    class="w-full resize-y rounded px-2.5 py-1.5 text-xs outline-none"
                    style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
                  ></textarea>
                </div>
              {/if}
            </div>
          {/each}
        {/if}
      </div>

      <!-- Footer Options + Start Rebase -->
      <div
        class="flex shrink-0 flex-wrap items-center justify-between gap-3 border-t px-4 py-3 text-xs"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-4" style="color: var(--text-secondary);">
          <label class="flex cursor-pointer items-center gap-1.5">
            <input type="checkbox" bind:checked={autosquash} />
            <span>--autosquash</span>
          </label>
          <label class="flex cursor-pointer items-center gap-1.5">
            <input type="checkbox" bind:checked={rebaseMerges} />
            <span>--rebase-merges</span>
          </label>
        </div>

        <div class="flex items-center gap-2">
          <button
            disabled={running}
            class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
            onclick={() => (graftStore.interactiveRebaseBase = null)}
          >
            Cancel
          </button>
          <button
            disabled={running || rows.length === 0}
            class="flex items-center gap-1.5 rounded px-4 py-1.5 font-semibold disabled:opacity-45"
            style="background: var(--accent); color: var(--accent-contrast);"
            onclick={startRebase}
          >
            {#if running}
              <Loader2 size={13} class="animate-spin" />
              <span>Rebasing…</span>
            {:else}
              <Play size={13} />
              <span>Start Rebase ({rows.length} commit{rows.length === 1 ? '' : 's'})</span>
            {/if}
          </button>
        </div>
      </div>
    </div>
  </div>
{/if}
