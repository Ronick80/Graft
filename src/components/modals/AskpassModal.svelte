<script lang="ts">
  import { Eye, EyeOff, KeyRound, X } from '@lucide/svelte';
  import { graftStore } from '../../lib/stores/app.svelte';

  let value = $state('');
  let showSecret = $state(false);
  let inputEl = $state<HTMLInputElement | null>(null);

  const req = $derived(graftStore.askpassRequest);

  $effect(() => {
    if (req) {
      value = '';
      showSecret = !req.isSecret;
      queueMicrotask(() => inputEl?.focus());
    }
  });

  function submit() {
    graftStore.respondAskpass(value);
  }

  function cancel() {
    graftStore.respondAskpass(null);
  }
</script>

{#if req}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.55);"
    onclick={cancel}
  >
    <div
      class="w-[460px] max-w-[92vw] rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <div
        class="flex items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2 text-sm font-semibold">
          <KeyRound size={15} style="color: var(--accent);" />
          <span>Git Authentication Required</span>
        </div>
        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={cancel}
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
        <p class="selectable leading-relaxed" style="color: var(--text-secondary);">
          {req.prompt}
        </p>

        <div
          class="flex items-center rounded border px-2.5 py-1.5"
          style="background: var(--bg-canvas); border-color: var(--border-strong);"
        >
          <input
            bind:this={inputEl}
            bind:value
            type={showSecret ? 'text' : 'password'}
            autocomplete="off"
            placeholder={req.isSecret ? 'Enter passphrase or token...' : 'Enter value...'}
            class="w-full bg-transparent text-xs outline-none"
            style="color: var(--text-primary);"
          />
          {#if req.isSecret}
            <button
              type="button"
              class="ml-2 rounded p-0.5 hover:bg-[var(--bg-hover)]"
              style="color: var(--text-muted);"
              onclick={() => (showSecret = !showSecret)}
            >
              {#if showSecret}
                <EyeOff size={14} />
              {:else}
                <Eye size={14} />
              {/if}
            </button>
          {/if}
        </div>

        <div class="flex justify-end gap-2 pt-1">
          <button
            type="button"
            class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
            onclick={cancel}
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded px-3.5 py-1.5 font-semibold"
            style="background: var(--accent); color: var(--accent-contrast);"
          >
            Submit
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
