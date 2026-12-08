<script lang="ts">
  import { AlertTriangle, Play, SkipForward, XOctagon } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  const op = $derived(tab.workingStatus?.operation);
  const conflicted = $derived(tab.workingStatus?.conflicted ?? []);
  const showBanner = $derived((op && op.kind !== 'none') || conflicted.length > 0);
  const opKind = $derived(op && op.kind !== 'none' ? op.kind : null);

  function labelForOp(kind: string): string {
    switch (kind) {
      case 'rebase':
        return 'Rebase in progress';
      case 'merge':
        return 'Merge in progress';
      case 'cherry-pick':
        return 'Cherry-pick in progress';
      case 'revert':
        return 'Revert in progress';
      default:
        return 'Conflicts detected';
    }
  }

  function inspectFirstConflict() {
    tab.viewMode = 'changes';
    if (conflicted[0]) {
      graftStore.selectWorkingFile(tab, conflicted[0], 'unstaged');
    }
  }

  function abortOperation() {
    if (!opKind) return;
    if (!window.confirm(`Abort the active ${opKind} and restore the previous state?`)) return;
    graftStore.runOperationAction(tab, opKind, 'abort');
  }
</script>

{#if showBanner}
  <div
    class="flex shrink-0 flex-wrap items-center justify-between gap-2 border-b px-3 py-1.5 text-xs"
    style="background: rgba(251, 191, 36, 0.14); border-color: var(--warning); color: var(--text-primary);"
  >
    <div class="flex items-center gap-2">
      <AlertTriangle size={14} style="color: var(--warning);" class="shrink-0" />
      <span class="font-semibold">
        {labelForOp(opKind ?? 'none')}
        {#if op?.step && op?.total}
          ({op.step} / {op.total})
        {/if}
      </span>
      {#if conflicted.length > 0}
        <span
          class="rounded px-1.5 py-0.5 text-[0.72rem] font-semibold"
          style="background: rgba(248, 113, 113, 0.22); color: var(--danger);"
        >
          {conflicted.length} conflicted file{conflicted.length === 1 ? '' : 's'}
        </span>
      {:else}
        <span style="color: var(--success);">All conflicts resolved — ready to continue.</span>
      {/if}
    </div>

    <div class="flex items-center gap-1.5">
      {#if conflicted.length > 0}
        <button
          class="rounded px-2.5 py-0.5 text-[0.72rem] font-medium hover:bg-[var(--bg-hover)]"
          style="background: var(--bg-surface); color: var(--accent); border: 1px solid var(--border-strong);"
          onclick={inspectFirstConflict}
        >
          Inspect Conflicts
        </button>
      {/if}

      {#if opKind}
        <button
          disabled={conflicted.length > 0 || !!tab.busyMessage}
          class="flex items-center gap-1 rounded px-2.5 py-0.5 text-[0.72rem] font-semibold disabled:opacity-45"
          style="background: var(--success); color: var(--accent-contrast);"
          onclick={() => graftStore.runOperationAction(tab, opKind, 'continue')}
        >
          <Play size={11} />
          <span>Continue</span>
        </button>

        {#if opKind === 'rebase' || opKind === 'cherry-pick' || opKind === 'revert'}
          <button
            disabled={!!tab.busyMessage}
            class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)] disabled:opacity-45"
            style="background: var(--bg-surface); color: var(--text-primary); border: 1px solid var(--border-strong);"
            onclick={() => graftStore.runOperationAction(tab, opKind, 'skip')}
          >
            <SkipForward size={11} />
            <span>Skip</span>
          </button>
        {/if}

        <button
          disabled={!!tab.busyMessage}
          class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)] disabled:opacity-45"
          style="background: var(--bg-surface); color: var(--danger); border: 1px solid var(--danger);"
          onclick={abortOperation}
        >
          <XOctagon size={11} />
          <span>Abort</span>
        </button>
      {/if}
    </div>
  </div>
{/if}
