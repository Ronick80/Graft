<script lang="ts">
  import { Check, CheckCircle2, Copy, Trash2, XCircle, Terminal } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatClockTime, formatDuration, formatGitCommand } from '../../lib/utils/format';

  let {
    tab,
    embedded = false,
    mode = 'user',
  }: {
    tab: RepoTabState | null;
    embedded?: boolean;
    mode?: 'user' | 'dev';
  } = $props();

  let expandedId = $state<string | null>(null);
  let copiedId = $state<string | null>(null);

  const entries = $derived(
    [...(mode === 'dev' ? tab?.devCommandLog ?? [] : tab?.commandLog ?? [])].reverse(),
  );

  async function copyCommand(id: string, args: string[]) {
    try {
      await navigator.clipboard.writeText(formatGitCommand(args));
      copiedId = id;
      setTimeout(() => {
        if (copiedId === id) copiedId = null;
      }, 1400);
    } catch {
      // Clipboard may be unavailable in restricted contexts
    }
  }
</script>

<div class="flex h-full min-h-0 flex-col" style="background: var(--bg-surface);">
  {#if !embedded}
    <div
      class="flex h-8 shrink-0 items-center justify-between border-b px-3 text-xs select-none"
      style="background: var(--bg-elevated); border-color: var(--border-subtle);"
    >
      <div class="flex items-center gap-1.5 font-medium" style="color: var(--accent);">
        <Terminal size={13} />
        <span>{mode === 'dev' ? 'Developer Git Command Log' : 'Git Command Log'}</span>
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
          onclick={() => graftStore.clearActiveCommandLog(mode)}
        >
          <Trash2 size={12} />
          <span>Clear</span>
        </button>
      </div>
    </div>
  {/if}

  <div class="font-mono-code min-h-0 flex-1 overflow-y-auto p-1.5">
    {#if entries.length === 0}
      <div class="p-4 text-center text-xs" style="color: var(--text-muted);">
        {#if mode === 'dev'}
          No Git commands recorded yet for this repository.
        {:else}
          No Git actions run yet. Commands triggered by your actions (stage, commit, checkout, push, etc.) will appear here.
        {/if}
      </div>
    {:else}
      {#each entries as entry (entry.id)}
        {@const open = expandedId === entry.id}
        {@const cmdText = formatGitCommand(entry.args)}
        <div
          class="mb-1 rounded border"
          style="background: var(--bg-canvas); border-color: var(--border-subtle);"
        >
          <div class="flex items-center gap-1 pr-1">
            <button
              class="flex min-w-0 flex-1 items-center gap-2 px-2 py-1 text-left text-[0.72rem] hover:bg-[var(--bg-hover)]"
              onclick={() => (expandedId = open ? null : entry.id)}
            >
              {#if entry.success}
                <CheckCircle2 size={13} style="color: var(--success);" class="shrink-0" />
              {:else}
                <XCircle size={13} style="color: var(--danger);" class="shrink-0" />
              {/if}
              {#if mode === 'dev'}
                <span
                  class="shrink-0 rounded px-1 py-0.2 text-[0.62rem] font-semibold uppercase"
                  style="
                    background: {entry.userInitiated ? 'rgba(56, 189, 248, 0.16)' : 'var(--bg-elevated)'};
                    color: {entry.userInitiated ? 'var(--accent)' : 'var(--text-muted)'};
                  "
                >
                  {entry.userInitiated ? 'Action' : 'UI'}
                </span>
              {/if}
              <span class="min-w-0 flex-1 truncate" style="color: var(--text-primary);" title={cmdText}>
                {cmdText}
              </span>
              <span class="shrink-0 text-[0.68rem]" style="color: var(--text-muted);">
                {formatClockTime(entry.startedAtMs)}
              </span>
              <span class="shrink-0 text-[0.68rem]" style="color: var(--text-muted);">
                {formatDuration(entry.durationMs)}
              </span>
            </button>

            <button
              class="shrink-0 rounded p-1 opacity-60 transition-opacity hover:bg-[var(--bg-hover)] hover:opacity-100"
              style="color: var(--text-secondary);"
              title="Copy git command"
              onclick={() => copyCommand(entry.id, entry.args)}
            >
              {#if copiedId === entry.id}
                <Check size={12} style="color: var(--success);" />
              {:else}
                <Copy size={12} />
              {/if}
            </button>
          </div>

          {#if open}
            <div
              class="selectable border-t px-2.5 py-2 text-[0.72rem]"
              style="border-color: var(--border-subtle); color: var(--text-secondary);"
            >
              <div class="mb-1 break-all font-medium" style="color: var(--text-primary);">
                {cmdText}
              </div>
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
