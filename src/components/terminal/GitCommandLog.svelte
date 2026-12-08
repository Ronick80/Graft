<script lang="ts">
  import { CheckCircle2, Trash2, X, XCircle, Terminal } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatDuration } from '../../lib/utils/format';

  let { tab, embedded = false }: { tab: RepoTabState | null; embedded?: boolean } = $props();
  let expandedId = $state<string | null>(null);

  const entries = $derived([...(tab?.commandLog ?? [])].reverse());
</script>

<div class="flex h-full min-h-0 flex-col" style="background: var(--bg-surface);">
  {#if !embedded}
    <div
      class="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs select-none"
      style="background: var(--bg-elevated); border-color: var(--border-subtle);"
    >
      <div class="flex items-center gap-1.5 font-medium" style="color: var(--accent);">
        <Terminal size={13} />
        <span>Git Command Log</span>
        <span
          class="rounded px-1.5 py-0.5 text-[0.65rem]"
          style="background: var(--bg-canvas); color: var(--text-muted);"
        >
          {entries.length}
        </span>
      </div>
      <div class="flex items-center gap-1">
        <button
          class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => graftStore.clearActiveCommandLog()}
        >
          <Trash2 size={12} />
          <span>Clear</span>
        </button>
        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => {
            graftStore.bottomDrawerOpen = false;
            graftStore.persistSession();
          }}
        >
          <X size={13} />
        </button>
      </div>
    </div>
  {/if}

  <div class="font-mono-code min-h-0 flex-1 overflow-y-auto p-1.5">
    {#if entries.length === 0}
      <div class="p-4 text-center text-xs" style="color: var(--text-muted);">
        No Git commands recorded yet for this repository.
      </div>
    {:else}
      {#each entries as entry (entry.id)}
        {@const open = expandedId === entry.id}
        <div
          class="mb-1 rounded border"
          style="background: var(--bg-canvas); border-color: var(--border-subtle);"
        >
          <button
            class="flex w-full items-center gap-2 px-2 py-1 text-left text-[0.72rem] hover:bg-[var(--bg-hover)]"
            onclick={() => (expandedId = open ? null : entry.id)}
          >
            {#if entry.success}
              <CheckCircle2 size={13} style="color: var(--success);" class="shrink-0" />
            {:else}
              <XCircle size={13} style="color: var(--danger);" class="shrink-0" />
            {/if}
            <span class="min-w-0 flex-1 truncate" style="color: var(--text-primary);">
              git {entry.args.join(' ')}
            </span>
            <span class="shrink-0" style="color: var(--text-muted);">
              {formatDuration(entry.durationMs)}
            </span>
          </button>

          {#if open}
            <div
              class="selectable border-t px-2.5 py-2 text-[0.72rem]"
              style="border-color: var(--border-subtle); color: var(--text-secondary);"
            >
              <div class="mb-1" style="color: var(--text-muted);">
                cwd: {entry.cwd} | exit: {entry.exitCode ?? 'signal'}
              </div>
              {#if entry.stderrPreview}
                <pre class="whitespace-pre-wrap" style="color: var(--danger);">{entry.stderrPreview}</pre>
              {/if}
              {#if entry.stdoutPreview}
                <pre class="whitespace-pre-wrap" style="color: var(--text-secondary);">{entry.stdoutPreview}</pre>
              {/if}
            </div>
          {/if}
        </div>
      {/each}
    {/if}
  </div>
</div>
