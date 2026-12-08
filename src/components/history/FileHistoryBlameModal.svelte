<script lang="ts">
  import { ExternalLink, FileCode2, History, UserCheck, X } from '@lucide/svelte';
  import {
    api,
    type BlameLine,
    type FileDiff,
    type FileHistoryEntry,
  } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import { formatAbsoluteTime, formatRelativeTime } from '../../lib/utils/format';
  import DiffViewer from '../diff/DiffViewer.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let activeTab = $state<'history' | 'blame'>('history');
  let historyItems = $state<FileHistoryEntry[]>([]);
  let loadingHistory = $state(false);
  let selectedEntry = $state<FileHistoryEntry | null>(null);
  let entryDiff = $state<FileDiff | null>(null);
  let loadingDiff = $state(false);

  let blameLines = $state<BlameLine[]>([]);
  let loadingBlame = $state(false);
  let loadError = $state<string | null>(null);

  const modal = $derived(graftStore.fileInspectorModal);

  $effect(() => {
    const req = modal;
    if (!req) return;
    activeTab = req.initialTab;
    historyItems = [];
    selectedEntry = null;
    entryDiff = null;
    blameLines = [];
    loadError = null;

    loadHistory(req.path);
    loadBlame(req.path, req.rev);
  });

  async function loadHistory(filePath: string) {
    loadingHistory = true;
    try {
      const items = await api.getFileHistory(tab.info.id, filePath, 200);
      historyItems = items;
      if (items.length > 0) {
        selectHistoryEntry(items[0]);
      }
    } catch (err) {
      loadError =
        err && typeof err === 'object' && 'message' in err
          ? String((err as { message: unknown }).message)
          : String(err);
    } finally {
      loadingHistory = false;
    }
  }

  async function selectHistoryEntry(entry: FileHistoryEntry) {
    selectedEntry = entry;
    loadingDiff = true;
    try {
      entryDiff = await api.getCommitFileDiff(
        tab.info.id,
        entry.hash,
        entry.filePath,
        null,
        graftStore.settings.diffContextLines,
        graftStore.settings.ignoreWhitespace,
      );
    } catch {
      entryDiff = null;
    } finally {
      loadingDiff = false;
    }
  }

  async function loadBlame(filePath: string, rev: string | null) {
    loadingBlame = true;
    try {
      blameLines = await api.getFileBlame(tab.info.id, filePath, rev);
    } catch (err) {
      if (!loadError) {
        loadError =
          err && typeof err === 'object' && 'message' in err
            ? String((err as { message: unknown }).message)
            : String(err);
      }
    } finally {
      loadingBlame = false;
    }
  }

  function jumpToHash(hash: string) {
    graftStore.fileInspectorModal = null;
    graftStore.jumpToCommitHash(tab, hash);
  }
</script>

{#if modal}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.56);"
    onclick={() => (graftStore.fileInspectorModal = null)}
  >
    <div
      class="flex h-[84vh] w-[92vw] max-w-[1360px] flex-col overflow-hidden rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div
        class="flex shrink-0 items-center justify-between gap-3 border-b px-4 py-2.5"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex min-w-0 items-center gap-3">
          <div class="flex items-center gap-1.5 font-mono text-xs font-medium" style="color: var(--text-primary);">
            <FileCode2 size={15} style="color: var(--accent);" class="shrink-0" />
            <span class="truncate">{modal.path}</span>
          </div>

          <div
            class="flex shrink-0 overflow-hidden rounded border"
            style="border-color: var(--border-strong); background: var(--bg-canvas);"
          >
            <button
              class="flex items-center gap-1.5 px-3 py-1 text-xs font-medium"
              style="
                background: {activeTab === 'history' ? 'var(--bg-active)' : 'transparent'};
                color: {activeTab === 'history' ? 'var(--text-primary)' : 'var(--text-secondary)'};
              "
              onclick={() => (activeTab = 'history')}
            >
              <History size={13} />
              <span>File History ({historyItems.length})</span>
            </button>
            <button
              class="flex items-center gap-1.5 border-l px-3 py-1 text-xs font-medium"
              style="
                border-color: var(--border-subtle);
                background: {activeTab === 'blame' ? 'var(--bg-active)' : 'transparent'};
                color: {activeTab === 'blame' ? 'var(--text-primary)' : 'var(--text-secondary)'};
              "
              onclick={() => (activeTab = 'blame')}
            >
              <UserCheck size={13} />
              <span>Blame ({blameLines.length} lines)</span>
            </button>
          </div>
        </div>

        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.fileInspectorModal = null)}
        >
          <X size={16} />
        </button>
      </div>

      <!-- Body -->
      {#if activeTab === 'history'}
        <div class="flex min-h-0 flex-1 overflow-hidden">
          <!-- Commits touching file -->
          <div
            class="flex w-96 max-w-[40%] shrink-0 flex-col border-r"
            style="border-color: var(--border-subtle);"
          >
            <div class="min-h-0 flex-1 overflow-y-auto p-1.5 text-xs">
              {#if loadingHistory}
                <div class="p-4 text-center" style="color: var(--text-muted);">
                  Loading file history (--follow)…
                </div>
              {:else if historyItems.length === 0}
                <div class="p-4 text-center" style="color: var(--text-muted);">
                  No commit history found for this path.
                </div>
              {:else}
                {#each historyItems as entry (entry.hash)}
                  {@const active = selectedEntry?.hash === entry.hash}
                  <button
                    class="mb-1 flex w-full flex-col gap-0.5 rounded px-2.5 py-2 text-left transition-colors hover:bg-[var(--bg-hover)]"
                    style="background: {active ? 'var(--bg-selection)' : 'transparent'};"
                    onclick={() => selectHistoryEntry(entry)}
                  >
                    <div class="flex items-center justify-between gap-2">
                      <span class="truncate font-medium" style="color: var(--text-primary);">
                        {entry.subject}
                      </span>
                      <span class="shrink-0 font-mono text-[0.65rem]" style="color: var(--accent);">
                        {entry.shortHash}
                      </span>
                    </div>
                    <div class="flex items-center justify-between text-[0.72rem]" style="color: var(--text-muted);">
                      <span class="truncate">{entry.authorName}</span>
                      <span title={formatAbsoluteTime(entry.authorTime)}>
                        {formatRelativeTime(entry.authorTime)}
                      </span>
                    </div>
                    {#if entry.filePath !== modal.path}
                      <div class="truncate font-mono text-[0.65rem]" style="color: var(--info);">
                        at path: {entry.filePath}
                      </div>
                    {/if}
                  </button>
                {/each}
              {/if}
            </div>

            {#if selectedEntry}
              <div
                class="flex shrink-0 items-center justify-between border-t px-3 py-2 text-[0.72rem]"
                style="border-color: var(--border-subtle);"
              >
                <span class="font-mono" style="color: var(--text-muted);">
                  {selectedEntry.shortHash}
                </span>
                <button
                  class="flex items-center gap-1 rounded px-2 py-1 font-medium hover:bg-[var(--bg-hover)]"
                  style="color: var(--accent); border: 1px solid var(--border-strong);"
                  onclick={() => selectedEntry && jumpToHash(selectedEntry.hash)}
                >
                  <ExternalLink size={11} />
                  <span>Jump in Graph</span>
                </button>
              </div>
            {/if}
          </div>

          <DiffViewer {tab} diffOverride={entryDiff} loadingOverride={loadingDiff} />
        </div>
      {:else}
        <!-- Blame View -->
        <div
          class="font-mono-code min-h-0 flex-1 overflow-auto"
          style="background: var(--bg-canvas);"
        >
          {#if loadingBlame}
            <div class="p-6 text-center text-xs" style="color: var(--text-muted);">
              Running git blame…
            </div>
          {:else if blameLines.length === 0}
            <div class="p-6 text-center text-xs" style="color: var(--text-muted);">
              {loadError ?? 'No blame data available for this file.'}
            </div>
          {:else}
            <div class="min-w-max">
              {#each blameLines as line (line.lineNumber)}
                <div
                  class="flex whitespace-pre hover:bg-[var(--bg-hover)]"
                  style="
                    line-height: 1.65;
                    border-top: {line.isGroupStart && line.lineNumber > 1
                      ? '1px solid var(--border-subtle)'
                      : 'none'};
                  "
                >
                  <!-- Blame Annotation Gutter -->
                  <div
                    class="flex w-72 shrink-0 items-center gap-2 border-r px-2.5 text-[0.72rem] select-none"
                    style="background: var(--bg-surface); border-color: var(--border-subtle);"
                    title="{line.shortHash} — {line.summary} ({line.author}, {formatAbsoluteTime(line.authorTime)})"
                  >
                    {#if line.isGroupStart}
                      <button
                        class="w-14 shrink-0 text-left font-mono hover:underline"
                        style="color: var(--accent);"
                        onclick={() => jumpToHash(line.hash)}
                      >
                        {line.shortHash}
                      </button>
                      <span class="min-w-0 flex-1 truncate font-sans" style="color: var(--text-secondary);">
                        {line.author}
                      </span>
                      <span class="w-14 shrink-0 text-right font-sans" style="color: var(--text-muted);">
                        {formatRelativeTime(line.authorTime)}
                      </span>
                    {/if}
                  </div>

                  <!-- Line Number -->
                  <span
                    class="w-12 shrink-0 border-r pr-2 text-right text-[0.72rem] select-none"
                    style="border-color: var(--border-subtle); color: var(--text-muted);"
                  >
                    {line.lineNumber}
                  </span>

                  <!-- Syntax-Highlighted Code -->
                  <span class="selectable px-3">
                    {#each line.tokens as tok, ti (ti)}
                      <span class="tok-{tok.cls}">{tok.text}</span>
                    {/each}
                  </span>
                </div>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </div>
  </div>
{/if}
