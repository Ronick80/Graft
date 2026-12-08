<script lang="ts">
  import { AlertTriangle, Check, ExternalLink, Save } from '@lucide/svelte';
  import { api, type ConflictChoice, type ConflictDocument } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  let { tab, path }: { tab: RepoTabState; path: string } = $props();

  let doc = $state<ConflictDocument | null>(null);
  let loading = $state(false);
  let loadError = $state<string | null>(null);
  let choices = $state<Record<number, ConflictChoice>>({});

  const resolvedCount = $derived(Object.keys(choices).length);
  const totalConflicts = $derived(doc?.conflictCount ?? 0);
  const allResolved = $derived(totalConflicts > 0 && resolvedCount >= totalConflicts);

  $effect(() => {
    const repoId = tab.info.id;
    const filePath = path;
    loading = true;
    loadError = null;
    choices = {};

    api
      .getConflictDocument(repoId, filePath)
      .then((loaded) => {
        if (path !== filePath) return;
        doc = loaded;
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

  function choose(
    id: number,
    resolution: ConflictChoice['resolution'],
    customText?: string,
  ) {
    choices = {
      ...choices,
      [id]: { id, resolution, customText: customText ?? null },
    };
  }

  async function saveResolutions(markResolved: boolean) {
    const list = Object.values(choices);
    await graftStore.applyConflictResolutions(tab, path, list, markResolved);
  }
</script>

<div class="flex h-full min-h-0 flex-1 flex-col" style="background: var(--bg-canvas);">
  <!-- Conflict Resolver Header -->
  <div
    class="flex h-10 shrink-0 items-center justify-between gap-2 border-b px-3 text-xs select-none"
    style="background: var(--bg-surface); border-color: var(--border-subtle);"
  >
    <div class="flex min-w-0 items-center gap-2">
      <AlertTriangle size={14} style="color: var(--danger);" class="shrink-0" />
      <span class="truncate font-mono text-[0.78rem] font-medium" style="color: var(--text-primary);">
        {path}
      </span>
      {#if doc}
        <span
          class="shrink-0 rounded px-1.5 py-0.5 text-[0.65rem] font-semibold"
          style="
            background: {allResolved ? 'var(--success)' : 'rgba(248, 113, 113, 0.2)'};
            color: {allResolved ? 'var(--accent-contrast)' : 'var(--danger)'};
          "
        >
          {resolvedCount} / {totalConflicts} resolved
        </span>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-1.5">
      <button
        class="rounded px-2 py-1 text-[0.72rem] font-medium hover:bg-[var(--bg-hover)]"
        style="color: var(--success); border: 1px solid var(--border-strong);"
        title="Checkout entire file from HEAD (Ours) and mark resolved"
        onclick={() => graftStore.resolveConflictWholeFile(tab, path, 'ours')}
      >
        Use Ours
      </button>
      <button
        class="rounded px-2 py-1 text-[0.72rem] font-medium hover:bg-[var(--bg-hover)]"
        style="color: var(--info); border: 1px solid var(--border-strong);"
        title="Checkout entire file from Incoming (Theirs) and mark resolved"
        onclick={() => graftStore.resolveConflictWholeFile(tab, path, 'theirs')}
      >
        Use Theirs
      </button>
      <button
        class="flex items-center gap-1 rounded px-2 py-1 text-[0.72rem] font-medium hover:bg-[var(--bg-hover)]"
        style="color: var(--accent); border: 1px solid var(--border-strong);"
        title="Open configured external merge tool (git mergetool)"
        onclick={() => graftStore.launchExternalMerge(tab, path)}
      >
        <ExternalLink size={12} />
        <span>External Merge Tool</span>
      </button>
      {#if totalConflicts === 0}
        <button
          class="flex items-center gap-1 rounded px-2.5 py-1 text-[0.72rem] font-semibold"
          style="background: var(--success); color: var(--accent-contrast);"
          onclick={() => graftStore.resolveConflictWholeFile(tab, path, 'mark-resolved')}
        >
          <Check size={12} />
          <span>Mark Resolved</span>
        </button>
      {:else}
        <button
          disabled={resolvedCount === 0}
          class="flex items-center gap-1 rounded px-2 py-1 text-[0.72rem] hover:bg-[var(--bg-hover)] disabled:opacity-45"
          style="color: var(--text-primary); border: 1px solid var(--border-subtle);"
          onclick={() => saveResolutions(false)}
        >
          <Save size={12} />
          <span>Save</span>
        </button>
        <button
          disabled={!allResolved}
          class="flex items-center gap-1 rounded px-2.5 py-1 text-[0.72rem] font-semibold disabled:opacity-45"
          style="background: var(--success); color: var(--accent-contrast);"
          onclick={() => saveResolutions(true)}
        >
          <Check size={12} />
          <span>Save & Mark Resolved</span>
        </button>
      {/if}
    </div>
  </div>

  <!-- Conflict Hunk Cards -->
  <div class="font-mono-code min-h-0 flex-1 overflow-y-auto p-3 space-y-3">
    {#if loading}
      <div class="p-6 text-center text-xs" style="color: var(--text-muted);">
        Parsing conflict markers…
      </div>
    {:else if loadError}
      <div class="rounded p-4 text-xs" style="background: rgba(248, 113, 113, 0.14); color: var(--danger);">
        Could not parse file as text ({loadError}). Use <strong>Use Ours</strong>, <strong>Use Theirs</strong>, or <strong>External Merge Tool</strong> above.
      </div>
    {:else if doc}
      {#if doc.conflictCount === 0}
        <div
          class="rounded-md border p-4 text-xs"
          style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-secondary);"
        >
          No conflict markers remain in <code>{doc.path}</code>. Click <strong>Mark Resolved</strong> to stage it.
        </div>
      {/if}

      {#each doc.segments as seg, sIdx (sIdx)}
        {#if seg.kind === 'context'}
          <pre
            class="selectable overflow-x-auto rounded border px-3 py-1.5 text-[0.78rem] leading-relaxed"
            style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-muted);"
          >{seg.lines.slice(0, 8).join('\n')}{#if seg.lines.length > 8}\n… ({seg.lines.length - 8} unchanged context lines){/if}</pre>
        {:else}
          {@const choice = choices[seg.id]}
          <div
            class="overflow-hidden rounded-lg border"
            style="
              background: var(--bg-surface);
              border-color: {choice ? 'var(--success)' : 'var(--danger)'};
            "
          >
            <!-- Conflict Block Action Bar -->
            <div
              class="flex flex-wrap items-center justify-between gap-2 border-b px-3 py-1.5 font-sans text-xs"
              style="background: var(--bg-elevated); border-color: var(--border-subtle);"
            >
              <span class="font-semibold" style="color: {choice ? 'var(--success)' : 'var(--danger)'};">
                Conflict #{seg.id + 1} (line {seg.startLine})
                {#if choice}
                  — Selected: {choice.resolution}
                {/if}
              </span>

              <div class="flex flex-wrap items-center gap-1">
                <button
                  class="rounded px-2 py-0.5 text-[0.72rem] font-medium"
                  style="
                    background: {choice?.resolution === 'ours' ? 'var(--success)' : 'var(--bg-canvas)'};
                    color: {choice?.resolution === 'ours' ? 'var(--accent-contrast)' : 'var(--success)'};
                    border: 1px solid var(--border-strong);
                  "
                  onclick={() => choose(seg.id, 'ours')}
                >
                  Accept Ours
                </button>
                <button
                  class="rounded px-2 py-0.5 text-[0.72rem] font-medium"
                  style="
                    background: {choice?.resolution === 'theirs' ? 'var(--info)' : 'var(--bg-canvas)'};
                    color: {choice?.resolution === 'theirs' ? 'var(--accent-contrast)' : 'var(--info)'};
                    border: 1px solid var(--border-strong);
                  "
                  onclick={() => choose(seg.id, 'theirs')}
                >
                  Accept Theirs
                </button>
                <button
                  class="rounded px-2 py-0.5 text-[0.72rem] font-medium"
                  style="
                    background: {choice?.resolution === 'both-ours-first' ? 'var(--accent)' : 'var(--bg-canvas)'};
                    color: {choice?.resolution === 'both-ours-first' ? 'var(--accent-contrast)' : 'var(--text-primary)'};
                    border: 1px solid var(--border-strong);
                  "
                  onclick={() => choose(seg.id, 'both-ours-first')}
                >
                  Both (Ours → Theirs)
                </button>
                <button
                  class="rounded px-2 py-0.5 text-[0.72rem] font-medium"
                  style="
                    background: {choice?.resolution === 'both-theirs-first' ? 'var(--accent)' : 'var(--bg-canvas)'};
                    color: {choice?.resolution === 'both-theirs-first' ? 'var(--accent-contrast)' : 'var(--text-primary)'};
                    border: 1px solid var(--border-strong);
                  "
                  onclick={() => choose(seg.id, 'both-theirs-first')}
                >
                  Both (Theirs → Ours)
                </button>
              </div>
            </div>

            <!-- Side-by-Side Ours vs Theirs Preview -->
            <div class="grid grid-cols-2 divide-x" style="border-color: var(--border-subtle);">
              <div class="min-w-0">
                <div
                  class="border-b px-3 py-1 font-sans text-[0.72rem] font-semibold"
                  style="background: var(--diff-add-gutter); border-color: var(--border-subtle); color: var(--success);"
                >
                  Ours: {seg.oursLabel}
                </div>
                <pre
                  class="selectable overflow-x-auto p-3 text-[0.78rem] leading-relaxed"
                  style="background: var(--diff-add-bg); color: var(--text-primary);"
                >{seg.oursLines.length > 0 ? seg.oursLines.join('\n') : '(empty)'}</pre>
              </div>

              <div class="min-w-0">
                <div
                  class="border-b px-3 py-1 font-sans text-[0.72rem] font-semibold"
                  style="background: rgba(129, 140, 248, 0.22); border-color: var(--border-subtle); color: var(--info);"
                >
                  Theirs: {seg.theirsLabel}
                </div>
                <pre
                  class="selectable overflow-x-auto p-3 text-[0.78rem] leading-relaxed"
                  style="background: rgba(129, 140, 248, 0.10); color: var(--text-primary);"
                >{seg.theirsLines.length > 0 ? seg.theirsLines.join('\n') : '(empty)'}</pre>
              </div>
            </div>
          </div>
        {/if}
      {/each}
    {/if}
  </div>
</div>
