<script lang="ts">
  import { Cloud, Download, Loader2, Plus, Save, Trash2, X } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let selectedRemoteName = $state<string | null>(null);
  let isNew = $state(false);
  let nameInput = $state('');
  let fetchUrlInput = $state('');
  let useSeparatePush = $state(false);
  let pushUrlInput = $state('');
  let fetchAfterAdd = $state(true);
  let upstreamSelection = $state('');
  let nameEl = $state<HTMLInputElement | null>(null);

  const busy = $derived(tab.busyMessage !== null);
  const currentBranch = $derived(tab.info.headRef);
  const remoteBranchOptions = $derived(tab.refs?.remoteBranches ?? []);

  function loadRemoteIntoForm(remoteName: string) {
    const found = tab.remotes.find((r) => r.name === remoteName);
    if (!found) return;
    selectedRemoteName = found.name;
    isNew = false;
    nameInput = found.name;
    fetchUrlInput = found.fetchUrl;
    const differs = !!found.pushUrl && found.pushUrl !== found.fetchUrl;
    useSeparatePush = differs;
    pushUrlInput = differs ? found.pushUrl : '';
  }

  function startNewRemote() {
    selectedRemoteName = null;
    isNew = true;
    nameInput = tab.remotes.some((r) => r.name === 'origin') ? '' : 'origin';
    fetchUrlInput = '';
    useSeparatePush = false;
    pushUrlInput = '';
    fetchAfterAdd = true;
    queueMicrotask(() => nameEl?.focus());
  }

  $effect(() => {
    if (!graftStore.remotesModalOpen) return;
    upstreamSelection = tab.workingStatus?.upstream ?? '';
    if (tab.remotes.length > 0) {
      loadRemoteIntoForm(tab.remotes[0].name);
    } else {
      startNewRemote();
    }
  });

  async function handleSave() {
    const cleanName = nameInput.trim();
    const cleanUrl = fetchUrlInput.trim();
    const pushUrl = useSeparatePush ? pushUrlInput.trim() || null : null;
    if (!cleanName || !cleanUrl) return;

    if (isNew) {
      const ok = await graftStore.addRemote(tab, cleanName, cleanUrl, pushUrl, fetchAfterAdd);
      if (ok) {
        loadRemoteIntoForm(cleanName);
      }
    } else if (selectedRemoteName) {
      const ok = await graftStore.updateRemote(
        tab,
        selectedRemoteName,
        cleanName,
        cleanUrl,
        pushUrl,
      );
      if (ok) {
        loadRemoteIntoForm(cleanName);
      }
    }
  }

  async function handleDelete() {
    if (!selectedRemoteName) return;
    if (
      !window.confirm(
        `Remove remote "${selectedRemoteName}"?\n\nLocal branches will be kept, but remote-tracking refs for "${selectedRemoteName}" will be removed.`,
      )
    ) {
      return;
    }
    const ok = await graftStore.removeRemote(tab, selectedRemoteName);
    if (ok) {
      if (tab.remotes.length > 0) {
        loadRemoteIntoForm(tab.remotes[0].name);
      } else {
        startNewRemote();
      }
    }
  }

  async function handleTestFetch() {
    if (!selectedRemoteName) return;
    await graftStore.fetch(tab, selectedRemoteName, true);
  }

  async function handleApplyUpstream() {
    if (!currentBranch) return;
    await graftStore.setBranchUpstream(tab, currentBranch, upstreamSelection.trim() || null);
  }
</script>

{#if graftStore.remotesModalOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.55);"
    onclick={() => !busy && (graftStore.remotesModalOpen = false)}
  >
    <div
      class="flex max-h-[86vh] w-[720px] max-w-[95vw] flex-col overflow-hidden rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header -->
      <div
        class="flex shrink-0 items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2 text-sm font-semibold">
          <Cloud size={16} style="color: var(--accent);" />
          <span>Remote Repositories — {tab.info.name}</span>
        </div>
        <button
          disabled={busy}
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.remotesModalOpen = false)}
        >
          <X size={15} />
        </button>
      </div>

      <!-- Two-Column Body (Git Extensions style) -->
      <div class="flex min-h-[340px] flex-1 overflow-hidden">
        <!-- Left: Remotes List -->
        <div
          class="flex w-52 shrink-0 flex-col border-r"
          style="background: var(--bg-canvas); border-color: var(--border-subtle);"
        >
          <div class="border-b p-2" style="border-color: var(--border-subtle);">
            <button
              class="flex w-full items-center justify-center gap-1.5 rounded px-2.5 py-1.5 text-xs font-semibold"
              style="background: var(--accent); color: var(--accent-contrast);"
              onclick={startNewRemote}
            >
              <Plus size={13} />
              <span>New Remote</span>
            </button>
          </div>

          <div class="flex-1 overflow-y-auto p-1.5 text-xs">
            {#if tab.remotes.length === 0}
              <div class="p-3 text-center text-[0.72rem]" style="color: var(--text-muted);">
                No remotes configured yet.
              </div>
            {:else}
              {#each tab.remotes as r (r.name)}
                {@const active = !isNew && selectedRemoteName === r.name}
                <button
                  class="mb-0.5 flex w-full items-center gap-2 rounded px-2.5 py-1.5 text-left transition-colors hover:bg-[var(--bg-hover)]"
                  style="
                    background: {active ? 'var(--bg-selection)' : 'transparent'};
                    color: {active ? 'var(--text-primary)' : 'var(--text-secondary)'};
                    outline: {active ? '1px solid var(--accent)' : 'none'};
                  "
                  onclick={() => loadRemoteIntoForm(r.name)}
                >
                  <Cloud size={13} style="color: {active ? 'var(--accent)' : 'var(--info)'};" />
                  <span class="truncate font-medium">{r.name}</span>
                </button>
              {/each}
            {/if}
          </div>
        </div>

        <!-- Right: Remote Editor + Upstream Mapping -->
        <div class="flex min-w-0 flex-1 flex-col justify-between overflow-y-auto p-4 text-xs">
          <form
            class="space-y-3"
            onsubmit={(e) => {
              e.preventDefault();
              handleSave();
            }}
          >
            <div class="text-xs font-semibold" style="color: var(--text-primary);">
              {isNew ? 'Add New Remote' : `Edit Remote "${selectedRemoteName}"`}
            </div>

            <div>
              <label for="rem-name" class="mb-1 block" style="color: var(--text-secondary);">
                Remote Name
              </label>
              <input
                id="rem-name"
                bind:this={nameEl}
                bind:value={nameInput}
                placeholder="origin"
                class="w-full rounded px-2.5 py-1.5 outline-none"
                style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
              />
            </div>

            <div>
              <label for="rem-url" class="mb-1 block" style="color: var(--text-secondary);">
                URL (HTTPS or SSH)
              </label>
              <input
                id="rem-url"
                bind:value={fetchUrlInput}
                placeholder="https://github.com/user/repo.git or git@github.com:user/repo.git"
                class="w-full rounded px-2.5 py-1.5 font-mono text-[0.75rem] outline-none"
                style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
              />
            </div>

            <label
              class="flex cursor-pointer items-center gap-2"
              style="color: var(--text-secondary);"
            >
              <input type="checkbox" bind:checked={useSeparatePush} />
              <span>Use a separate Push URL</span>
            </label>

            {#if useSeparatePush}
              <div>
                <label for="rem-push-url" class="mb-1 block" style="color: var(--text-secondary);">
                  Push URL
                </label>
                <input
                  id="rem-push-url"
                  bind:value={pushUrlInput}
                  placeholder="git@github.com:user/repo.git"
                  class="w-full rounded px-2.5 py-1.5 font-mono text-[0.75rem] outline-none"
                  style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
                />
              </div>
            {/if}

            {#if isNew}
              <label
                class="flex cursor-pointer items-center gap-2"
                style="color: var(--text-secondary);"
              >
                <input type="checkbox" bind:checked={fetchAfterAdd} />
                <span>Fetch remote branches immediately after adding</span>
              </label>
            {/if}

            <div class="flex flex-wrap items-center justify-between gap-2 pt-2">
              <div class="flex items-center gap-2">
                <button
                  type="submit"
                  disabled={busy || !nameInput.trim() || !fetchUrlInput.trim()}
                  class="flex items-center gap-1.5 rounded px-3.5 py-1.5 font-semibold disabled:opacity-45"
                  style="background: var(--accent); color: var(--accent-contrast);"
                >
                  {#if busy}
                    <Loader2 size={13} class="animate-spin" />
                  {:else}
                    <Save size={13} />
                  {/if}
                  <span>{isNew ? 'Add Remote' : 'Save Changes'}</span>
                </button>

                {#if !isNew && selectedRemoteName}
                  <button
                    type="button"
                    disabled={busy}
                    class="flex items-center gap-1.5 rounded px-3 py-1.5 hover:bg-[var(--bg-hover)] disabled:opacity-45"
                    style="color: var(--text-primary); border: 1px solid var(--border-strong);"
                    title="Test connection by running git fetch --prune on this remote"
                    onclick={handleTestFetch}
                  >
                    <Download size={13} style="color: var(--accent);" />
                    <span>Fetch Remote</span>
                  </button>
                {/if}
              </div>

              {#if !isNew && selectedRemoteName}
                <button
                  type="button"
                  disabled={busy}
                  class="flex items-center gap-1 rounded px-2.5 py-1.5 hover:bg-[var(--bg-hover)] disabled:opacity-45"
                  style="color: var(--danger); border: 1px solid var(--danger);"
                  onclick={handleDelete}
                >
                  <Trash2 size={12} />
                  <span>Delete</span>
                </button>
              {/if}
            </div>
          </form>

          <!-- Current Branch Upstream Tracking -->
          {#if currentBranch}
            <div
              class="mt-5 border-t pt-3.5"
              style="border-color: var(--border-subtle);"
            >
              <div class="mb-2 text-[0.72rem] font-semibold uppercase tracking-wide" style="color: var(--text-muted);">
                Default Upstream Tracking ({currentBranch})
              </div>
              <div class="flex items-center gap-2">
                <select
                  bind:value={upstreamSelection}
                  class="min-w-0 flex-1 rounded px-2.5 py-1.5 outline-none"
                  style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
                >
                  <option value="">(none — unset upstream)</option>
                  {#each remoteBranchOptions as rb (rb.fullName)}
                    <option value={rb.shortName}>{rb.shortName}</option>
                  {/each}
                </select>
                <button
                  type="button"
                  disabled={busy}
                  class="shrink-0 rounded px-3 py-1.5 font-medium hover:bg-[var(--bg-hover)] disabled:opacity-45"
                  style="color: var(--accent); border: 1px solid var(--border-strong);"
                  onclick={handleApplyUpstream}
                >
                  Apply Tracking
                </button>
              </div>
              {#if remoteBranchOptions.length === 0 && tab.remotes.length > 0}
                <p class="mt-1.5 text-[0.72rem]" style="color: var(--text-muted);">
                  Tip: Push this branch with <strong>Push &amp; Set Upstream (-u)</strong> or click <strong>Fetch Remote</strong> to populate remote branches.
                </p>
              {/if}
            </div>
          {/if}
        </div>
      </div>

      <!-- Footer -->
      <div
        class="flex shrink-0 items-center justify-end border-t px-4 py-2.5"
        style="border-color: var(--border-subtle);"
      >
        <button
          disabled={busy}
          class="rounded px-3.5 py-1 text-xs font-medium hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
          onclick={() => (graftStore.remotesModalOpen = false)}
        >
          Close
        </button>
      </div>
    </div>
  </div>
{/if}
