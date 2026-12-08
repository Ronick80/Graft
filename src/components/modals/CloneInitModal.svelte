<script lang="ts">
  import { FolderOpen, GitBranch, Loader2, X } from '@lucide/svelte';
  import { api, pickRepositoryFolder } from '../../lib/ipc/client';
  import { graftStore } from '../../lib/stores/app.svelte';

  let mode = $state<'clone' | 'init'>('clone');
  let url = $state('');
  let parentDir = $state('');
  let folderName = $state('');
  let initPath = $state('');
  let defaultBranch = $state('main');
  let running = $state(false);
  let localError = $state<string | null>(null);

  $effect(() => {
    if (graftStore.repoCreateModal) {
      mode = graftStore.repoCreateModal;
      localError = null;
      running = false;
    }
  });

  function deriveRepoName(repoUrl: string): string {
    const clean = repoUrl.trim().replace(/\/+$/, '').replace(/\.git$/i, '');
    const last = clean.split(/[/:]/).filter(Boolean).pop() ?? '';
    return last;
  }

  async function browseParent() {
    const picked = await pickRepositoryFolder('Select Parent Folder for Clone');
    if (picked) parentDir = picked;
  }

  async function browseInitFolder() {
    const picked = await pickRepositoryFolder('Select Folder to Initialize Git Repository');
    if (picked) initPath = picked;
  }

  async function submitClone() {
    localError = null;
    const cleanUrl = url.trim();
    const cleanParent = parentDir.trim();
    const name = folderName.trim() || deriveRepoName(cleanUrl);
    if (!cleanUrl || !cleanParent || !name) {
      localError = 'Please enter a repository URL and select a destination folder.';
      return;
    }
    const sep = cleanParent.includes('\\') ? '\\' : '/';
    const dest = `${cleanParent.replace(/[\\/]+$/, '')}${sep}${name}`;

    running = true;
    try {
      await api.cloneRepository(cleanUrl, dest);
      graftStore.repoCreateModal = null;
      await graftStore.openRepoPath(dest, true);
      graftStore.notify(`Cloned ${name}`);
    } catch (err) {
      localError = err && typeof err === 'object' && 'message' in err ? String((err as { message: unknown }).message) : String(err);
    } finally {
      running = false;
    }
  }

  async function submitInit() {
    localError = null;
    const target = initPath.trim();
    if (!target) {
      localError = 'Please choose a folder path to initialize.';
      return;
    }
    running = true;
    try {
      await api.initRepository(target, defaultBranch.trim() || 'main');
      graftStore.repoCreateModal = null;
      await graftStore.openRepoPath(target, true);
      graftStore.notify('Initialized new Git repository');
    } catch (err) {
      localError = err && typeof err === 'object' && 'message' in err ? String((err as { message: unknown }).message) : String(err);
    } finally {
      running = false;
    }
  }
</script>

{#if graftStore.repoCreateModal}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.52);"
    onclick={() => !running && (graftStore.repoCreateModal = null)}
  >
    <div
      class="w-[520px] max-w-[94vw] rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <div
        class="flex items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2">
          <GitBranch size={15} style="color: var(--accent);" />
          <div class="flex gap-1">
            <button
              class="rounded px-2.5 py-1 text-xs font-semibold"
              style="
                background: {mode === 'clone' ? 'var(--bg-active)' : 'transparent'};
                color: {mode === 'clone' ? 'var(--text-primary)' : 'var(--text-secondary)'};
              "
              onclick={() => (mode = 'clone')}
            >
              Clone Repository
            </button>
            <button
              class="rounded px-2.5 py-1 text-xs font-semibold"
              style="
                background: {mode === 'init' ? 'var(--bg-active)' : 'transparent'};
                color: {mode === 'init' ? 'var(--text-primary)' : 'var(--text-secondary)'};
              "
              onclick={() => (mode = 'init')}
            >
              Init New Repository
            </button>
          </div>
        </div>
        <button
          disabled={running}
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.repoCreateModal = null)}
        >
          <X size={15} />
        </button>
      </div>

      {#if mode === 'clone'}
        <form
          class="space-y-3 p-4 text-xs"
          onsubmit={(e) => {
            e.preventDefault();
            submitClone();
          }}
        >
          <div>
            <label for="clone-url" class="mb-1 block" style="color: var(--text-secondary);">
              Repository URL (HTTPS or SSH)
            </label>
            <input
              id="clone-url"
              value={url}
              oninput={(e) => {
                url = (e.currentTarget as HTMLInputElement).value;
                if (!folderName) folderName = deriveRepoName(url);
              }}
              placeholder="https://github.com/org/repo.git or git@github.com:org/repo.git"
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>

          <div>
            <label for="clone-parent" class="mb-1 block" style="color: var(--text-secondary);">
              Parent Directory
            </label>
            <div class="flex gap-2">
              <input
                id="clone-parent"
                bind:value={parentDir}
                placeholder="C:\coding"
                class="min-w-0 flex-1 rounded px-2.5 py-1.5 outline-none"
                style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
              />
              <button
                type="button"
                class="flex items-center gap-1 rounded px-2.5 py-1.5 hover:bg-[var(--bg-hover)]"
                style="border: 1px solid var(--border-strong); color: var(--text-secondary);"
                onclick={browseParent}
              >
                <FolderOpen size={13} />
                <span>Browse</span>
              </button>
            </div>
          </div>

          <div>
            <label for="clone-name" class="mb-1 block" style="color: var(--text-secondary);">
              Folder Name
            </label>
            <input
              id="clone-name"
              bind:value={folderName}
              placeholder="Derived automatically from URL"
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>

          {#if localError}
            <div
              class="rounded p-2 text-[0.72rem]"
              style="background: rgba(248, 113, 113, 0.14); color: var(--danger);"
            >
              {localError}
            </div>
          {/if}

          <div class="flex justify-end gap-2 pt-2">
            <button
              type="button"
              disabled={running}
              class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
              onclick={() => (graftStore.repoCreateModal = null)}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={running}
              class="flex items-center gap-1.5 rounded px-4 py-1.5 font-semibold disabled:opacity-50"
              style="background: var(--accent); color: var(--accent-contrast);"
            >
              {#if running}
                <Loader2 size={13} class="animate-spin" />
                <span>Cloning…</span>
              {:else}
                <span>Clone & Open</span>
              {/if}
            </button>
          </div>
        </form>
      {:else}
        <form
          class="space-y-3 p-4 text-xs"
          onsubmit={(e) => {
            e.preventDefault();
            submitInit();
          }}
        >
          <div>
            <label for="init-path" class="mb-1 block" style="color: var(--text-secondary);">
              Directory Path
            </label>
            <div class="flex gap-2">
              <input
                id="init-path"
                bind:value={initPath}
                placeholder="C:\coding\new-project"
                class="min-w-0 flex-1 rounded px-2.5 py-1.5 outline-none"
                style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
              />
              <button
                type="button"
                class="flex items-center gap-1 rounded px-2.5 py-1.5 hover:bg-[var(--bg-hover)]"
                style="border: 1px solid var(--border-strong); color: var(--text-secondary);"
                onclick={browseInitFolder}
              >
                <FolderOpen size={13} />
                <span>Browse</span>
              </button>
            </div>
          </div>

          <div>
            <label for="init-branch" class="mb-1 block" style="color: var(--text-secondary);">
              Initial Branch Name
            </label>
            <input
              id="init-branch"
              bind:value={defaultBranch}
              placeholder="main"
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>

          {#if localError}
            <div
              class="rounded p-2 text-[0.72rem]"
              style="background: rgba(248, 113, 113, 0.14); color: var(--danger);"
            >
              {localError}
            </div>
          {/if}

          <div class="flex justify-end gap-2 pt-2">
            <button
              type="button"
              disabled={running}
              class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
              onclick={() => (graftStore.repoCreateModal = null)}
            >
              Cancel
            </button>
            <button
              type="submit"
              disabled={running}
              class="flex items-center gap-1.5 rounded px-4 py-1.5 font-semibold disabled:opacity-50"
              style="background: var(--accent); color: var(--accent-contrast);"
            >
              {#if running}
                <Loader2 size={13} class="animate-spin" />
                <span>Initializing…</span>
              {:else}
                <span>Initialize & Open</span>
              {/if}
            </button>
          </div>
        </form>
      {/if}
    </div>
  </div>
{/if}
