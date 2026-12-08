<script lang="ts">
  import { AlertTriangle, FolderOpen, RotateCcw, Search } from '@lucide/svelte';
  import {
    commandRegistry,
    eventToBinding,
    formatBindingLabel,
  } from '../../lib/commands/registry';
  import { graftStore } from '../../lib/stores/app.svelte';

  let search = $state('');
  let recordingId = $state<string | null>(null);

  const commands = $derived.by(() => {
    // Re-evaluate reactively whenever preset or overrides change
    void graftStore.keybindingsVersion;
    const q = search.trim().toLowerCase();
    return commandRegistry
      .listAll()
      .filter((cmd) => {
        if (!q) return true;
        const hay = `${cmd.category} ${cmd.title} ${cmd.id} ${cmd.binding ?? ''}`.toLowerCase();
        return hay.includes(q);
      })
      .sort((a, b) => a.category.localeCompare(b.category) || a.title.localeCompare(b.title));
  });

  const overrideCount = $derived(Object.keys(graftStore.keybindings.overrides).length);

  function handleRecordKeydown(e: KeyboardEvent) {
    if (!recordingId) return;
    e.preventDefault();
    e.stopPropagation();

    if (e.key === 'Escape') {
      recordingId = null;
      return;
    }

    const combo = eventToBinding(e);
    if (!combo) return;

    const targetId = recordingId;
    recordingId = null;
    graftStore.setKeybindingOverride(targetId, combo);
  }
</script>

<svelte:window onkeydown={handleRecordKeydown} />

<div class="flex h-full min-h-0 flex-col space-y-3 text-xs">
  <!-- Preset + Search + Reset All -->
  <div class="flex flex-wrap items-center justify-between gap-2">
    <div class="flex items-center gap-2">
      <label for="kb-preset" style="color: var(--text-secondary);">Preset:</label>
      <select
        id="kb-preset"
        class="rounded px-2 py-1 outline-none"
        style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
        value={graftStore.keybindings.preset}
        onchange={(e) =>
          graftStore.setKeymapPreset(
            (e.currentTarget as HTMLSelectElement).value as 'modern' | 'git-extensions',
          )}
      >
        <option value="modern">Modern Default</option>
        <option value="git-extensions">Git Extensions Classic</option>
      </select>
    </div>

    <div
      class="flex min-w-[200px] flex-1 items-center gap-1.5 rounded border px-2 py-1"
      style="background: var(--bg-canvas); border-color: var(--border-subtle);"
    >
      <Search size={12} style="color: var(--text-muted);" />
      <input
        bind:value={search}
        placeholder="Filter commands or shortcuts..."
        class="w-full bg-transparent text-xs outline-none"
        style="color: var(--text-primary);"
      />
    </div>

    {#if overrideCount > 0}
      <button
        class="flex items-center gap-1 rounded px-2 py-1 text-[0.72rem] hover:bg-[var(--bg-hover)]"
        style="color: var(--warning); border: 1px solid var(--border-strong);"
        onclick={() => graftStore.resetAllKeybindings()}
      >
        <RotateCcw size={11} />
        <span>Reset All ({overrideCount})</span>
      </button>
    {/if}
  </div>

  <!-- Commands List -->
  <div
    class="max-h-[340px] divide-y overflow-y-auto rounded-md border"
    style="background: var(--bg-canvas); border-color: var(--border-subtle);"
  >
    {#each commands as cmd (cmd.id)}
      {@const isRecording = recordingId === cmd.id}
      {@const hasOverride = cmd.id in graftStore.keybindings.overrides}
      {@const conflicts = cmd.binding
        ? commandRegistry.findConflicts(cmd.binding, cmd.id, cmd.scope)
        : []}
      <div
        class="flex items-center justify-between gap-2 px-3 py-1.5"
        style="background: {isRecording ? 'var(--bg-selection)' : 'transparent'};"
      >
        <div class="min-w-0 flex-1">
          <div class="flex items-center gap-2">
            <span
              class="rounded px-1.5 py-0.2 text-[0.65rem] font-medium"
              style="background: var(--bg-elevated); color: var(--text-muted);"
            >
              {cmd.category}
            </span>
            <span class="truncate font-medium" style="color: var(--text-primary);">
              {cmd.title}
            </span>
            {#if hasOverride}
              <span class="text-[0.65rem]" style="color: var(--accent);">(custom)</span>
            {/if}
          </div>
          {#if conflicts.length > 0}
            <div class="mt-0.5 flex items-center gap-1 text-[0.65rem]" style="color: var(--warning);">
              <AlertTriangle size={11} />
              <span>Conflicts with: {conflicts.map((c) => c.title).join(', ')}</span>
            </div>
          {/if}
        </div>

        <div class="flex shrink-0 items-center gap-1.5">
          <button
            class="min-w-[116px] rounded px-2.5 py-1 text-center font-mono text-[0.72rem] transition-colors hover:bg-[var(--bg-hover)]"
            style="
              background: {isRecording ? 'var(--accent)' : 'var(--bg-surface)'};
              color: {isRecording ? 'var(--accent-contrast)' : cmd.binding ? 'var(--text-primary)' : 'var(--text-muted)'};
              border: 1px solid {isRecording
                ? 'var(--accent)'
                : conflicts.length > 0
                  ? 'var(--warning)'
                  : 'var(--border-strong)'};
            "
            title="Click and press your desired key combination (Esc to cancel)"
            onclick={() => (recordingId = isRecording ? null : cmd.id)}
          >
            {#if isRecording}
              Press keys…
            {:else if cmd.binding}
              {formatBindingLabel(cmd.binding)}
            {:else}
              Unbound
            {/if}
          </button>

          {#if hasOverride}
            <button
              class="rounded p-1 hover:bg-[var(--bg-hover)]"
              style="color: var(--text-muted);"
              title="Reset to preset default"
              onclick={() => graftStore.setKeybindingOverride(cmd.id, null)}
            >
              <RotateCcw size={12} />
            </button>
          {/if}
        </div>
      </div>
    {/each}
  </div>

  <!-- Footer Path Info -->
  {#if graftStore.configPaths}
    <div
      class="flex items-center justify-between gap-2 text-[0.72rem]"
      style="color: var(--text-muted);"
    >
      <span class="truncate font-mono" title={graftStore.configPaths.keybindingsPath}>
        Saved to: {graftStore.configPaths.keybindingsPath}
      </span>
      <button
        class="flex shrink-0 items-center gap-1 rounded px-2 py-0.5 hover:bg-[var(--bg-hover)]"
        style="color: var(--accent); border: 1px solid var(--border-subtle);"
        onclick={() => graftStore.openConfigFolder('config')}
      >
        <FolderOpen size={11} />
        <span>Open Config Folder</span>
      </button>
    </div>
  {/if}
</div>
