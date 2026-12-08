<script lang="ts">
  import { Archive, X } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let message = $state('');
  let includeUntracked = $state(true);
  let keepIndex = $state(false);
  let inputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    if (graftStore.stashModalOpen) {
      message = '';
      includeUntracked = true;
      keepIndex = false;
      queueMicrotask(() => inputEl?.focus());
    }
  });

  async function submit() {
    const ok = await graftStore.createStash(
      tab,
      message.trim() || null,
      includeUntracked,
      keepIndex,
      null,
    );
    if (ok) {
      graftStore.stashModalOpen = false;
    }
  }
</script>

{#if graftStore.stashModalOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.5);"
    onclick={() => (graftStore.stashModalOpen = false)}
  >
    <div
      class="w-[440px] max-w-[92vw] rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <div
        class="flex items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2 text-sm font-semibold">
          <Archive size={15} style="color: var(--accent);" />
          <span>Stash Working Changes</span>
        </div>
        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.stashModalOpen = false)}
        >
          <X size={15} />
        </button>
      </div>

      <form
        class="space-y-3 p-4 text-xs"
        onsubmit={(e) => {
          e.preventDefault();
          submit();
        }}
      >
        <div>
          <label for="stash-msg" class="mb-1 block" style="color: var(--text-secondary);">
            Stash Message (optional)
          </label>
          <input
            id="stash-msg"
            bind:this={inputEl}
            bind:value={message}
            placeholder="WIP: description of changes..."
            class="w-full rounded px-2.5 py-1.5 outline-none"
            style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
          />
        </div>

        <label class="flex cursor-pointer items-center gap-2" style="color: var(--text-secondary);">
          <input type="checkbox" bind:checked={includeUntracked} />
          <span>Include untracked files (--include-untracked)</span>
        </label>

        <label class="flex cursor-pointer items-center gap-2" style="color: var(--text-secondary);">
          <input type="checkbox" bind:checked={keepIndex} />
          <span>Keep staged index intact (--keep-index)</span>
        </label>

        <div class="flex justify-end gap-2 pt-2">
          <button
            type="button"
            class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
            onclick={() => (graftStore.stashModalOpen = false)}
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!!tab.busyMessage}
            class="rounded px-4 py-1.5 font-semibold disabled:opacity-45"
            style="background: var(--accent); color: var(--accent-contrast);"
          >
            Create Stash
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
