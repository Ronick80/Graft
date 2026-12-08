<script lang="ts">
  import { Search } from '@lucide/svelte';
  import { commandRegistry, formatBindingLabel } from '../../lib/commands/registry';
  import { graftStore } from '../../lib/stores/app.svelte';

  let query = $state('');
  let selectedIdx = $state(0);
  let inputEl = $state<HTMLInputElement | null>(null);

  const results = $derived(commandRegistry.search(query));

  $effect(() => {
    if (graftStore.commandPaletteOpen) {
      query = '';
      selectedIdx = 0;
      queueMicrotask(() => inputEl?.focus());
    }
  });

  $effect(() => {
    if (selectedIdx >= results.length) {
      selectedIdx = Math.max(0, results.length - 1);
    }
  });

  async function runSelected(index: number) {
    const cmd = results[index];
    if (!cmd) return;
    graftStore.commandPaletteOpen = false;
    await commandRegistry.execute(cmd.id);
  }

  function handleKeydown(e: KeyboardEvent) {
    if (e.key === 'Escape') {
      e.preventDefault();
      graftStore.commandPaletteOpen = false;
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (results.length > 0) selectedIdx = (selectedIdx + 1) % results.length;
    } else if (e.key === 'ArrowUp') {
      e.preventDefault();
      if (results.length > 0) selectedIdx = (selectedIdx - 1 + results.length) % results.length;
    } else if (e.key === 'Enter') {
      e.preventDefault();
      runSelected(selectedIdx);
    }
  }
</script>

{#if graftStore.commandPaletteOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-start justify-center pt-[12vh]"
    style="background: rgba(0, 0, 0, 0.45);"
    onclick={() => (graftStore.commandPaletteOpen = false)}
  >
    <div
      class="w-[560px] max-w-[92vw] overflow-hidden rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <div
        class="flex items-center gap-2 border-b px-3 py-2.5"
        style="border-color: var(--border-subtle);"
      >
        <Search size={15} style="color: var(--text-muted);" />
        <input
          bind:this={inputEl}
          bind:value={query}
          onkeydown={handleKeydown}
          placeholder="Type a command to run..."
          class="w-full bg-transparent text-sm outline-none"
          style="color: var(--text-primary);"
        />
      </div>

      <div class="max-h-[340px] overflow-y-auto py-1">
        {#if results.length === 0}
          <div class="px-4 py-6 text-center text-xs" style="color: var(--text-muted);">
            No matching commands
          </div>
        {:else}
          {#each results as cmd, i (cmd.id)}
            <button
              class="flex w-full items-center justify-between px-3 py-2 text-left text-xs transition-colors"
              style="
                background: {i === selectedIdx ? 'var(--bg-active)' : 'transparent'};
                color: var(--text-primary);
              "
              onmouseenter={() => (selectedIdx = i)}
              onclick={() => runSelected(i)}
            >
              <div class="flex items-center gap-2">
                <span
                  class="rounded px-1.5 py-0.5 text-[0.65rem] font-medium"
                  style="background: var(--bg-elevated); color: var(--text-secondary);"
                >
                  {cmd.category}
                </span>
                <span>{cmd.title}</span>
              </div>
              {#if cmd.binding}
                <kbd
                  class="rounded px-1.5 py-0.5 font-mono text-[0.65rem]"
                  style="background: var(--bg-canvas); color: var(--text-secondary); border: 1px solid var(--border-subtle);"
                >
                  {formatBindingLabel(cmd.binding)}
                </kbd>
              {/if}
            </button>
          {/each}
        {/if}
      </div>
    </div>
  </div>
{/if}
