<script lang="ts">
  import { ExternalLink, GitBranchPlus, History, RotateCcw, X } from '@lucide/svelte';
  import { api, type ReflogEntry } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatAbsoluteTime, formatRelativeTime } from '../../lib/utils/format';
  import type { BranchTagModalRequest } from '../modals/BranchTagModal.svelte';

  let {
    tab,
    onOpenModal,
  }: {
    tab: RepoTabState;
    onOpenModal: (req: BranchTagModalRequest) => void;
  } = $props();

  let entries = $state<ReflogEntry[]>([]);
  let loading = $state(false);

  $effect(() => {
    if (!graftStore.reflogOpen) return;
    loading = true;
    api
      .getReflog(tab.info.id, 150)
      .then((res) => (entries = res))
      .catch(() => (entries = []))
      .finally(() => (loading = false));
  });
</script>

{#if graftStore.reflogOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.55);"
    onclick={() => (graftStore.reflogOpen = false)}
  >
    <div
      class="flex max-h-[82vh] w-[820px] max-w-[95vw] flex-col overflow-hidden rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <div
        class="flex shrink-0 items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2 text-sm font-semibold">
          <History size={16} style="color: var(--accent);" />
          <span>Reflog (HEAD History)</span>
        </div>
        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.reflogOpen = false)}
        >
          <X size={15} />
        </button>
      </div>

      <div class="min-h-0 flex-1 overflow-y-auto p-2 text-xs">
        {#if loading}
          <div class="p-6 text-center" style="color: var(--text-muted);">Loading reflog…</div>
        {:else if entries.length === 0}
          <div class="p-6 text-center" style="color: var(--text-muted);">No reflog entries found.</div>
        {:else}
          {#each entries as entry (entry.index + ':' + entry.hash)}
            <div
              class="group mb-1 flex items-center gap-2 rounded border px-3 py-1.5 transition-colors hover:bg-[var(--bg-hover)]"
              style="background: var(--bg-canvas); border-color: var(--border-subtle);"
            >
              <span class="w-20 shrink-0 font-mono text-[0.72rem] font-semibold" style="color: var(--info);">
                {entry.selector}
              </span>
              <span class="w-16 shrink-0 font-mono text-[0.72rem]" style="color: var(--accent);">
                {entry.shortHash}
              </span>
              <span class="min-w-0 flex-1 truncate" style="color: var(--text-primary);">
                {entry.message}
              </span>
              <span
                class="w-20 shrink-0 text-right text-[0.72rem]"
                style="color: var(--text-muted);"
                title={formatAbsoluteTime(entry.timestamp)}
              >
                {formatRelativeTime(entry.timestamp)}
              </span>

              <div class="flex shrink-0 items-center gap-1 opacity-0 transition-opacity group-hover:opacity-100">
                <button
                  class="rounded p-1 hover:bg-[var(--bg-active)]"
                  style="color: var(--accent);"
                  title="Jump to commit in graph"
                  onclick={() => {
                    graftStore.reflogOpen = false;
                    graftStore.jumpToCommitHash(tab, entry.hash);
                  }}
                >
                  <ExternalLink size={12} />
                </button>
                <button
                  class="rounded p-1 hover:bg-[var(--bg-active)]"
                  style="color: var(--success);"
                  title="Create recovery branch here"
                  onclick={() => {
                    graftStore.reflogOpen = false;
                    onOpenModal({ kind: 'create-branch', startPoint: entry.hash });
                  }}
                >
                  <GitBranchPlus size={12} />
                </button>
                <button
                  class="rounded p-1 hover:bg-[var(--bg-active)]"
                  style="color: var(--warning);"
                  title="Reset current branch here (mixed)"
                  onclick={() => {
                    if (!window.confirm(`Reset (mixed) current branch to ${entry.selector} (${entry.shortHash})?`)) return;
                    graftStore.reflogOpen = false;
                    graftStore.resetToCommit(tab, entry.hash, 'mixed');
                  }}
                >
                  <RotateCcw size={12} />
                </button>
              </div>
            </div>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}
