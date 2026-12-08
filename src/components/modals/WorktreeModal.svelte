<script lang="ts">
  import { FolderGit2, FolderOpen, X } from '@lucide/svelte';
  import { pickRepositoryFolder } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  let { tab }: { tab: RepoTabState } = $props();

  let targetPath = $state('');
  let branchName = $state('');
  let createNewBranch = $state(true);
  let startPoint = $state('');
  let openInNewTab = $state(true);

  $effect(() => {
    if (graftStore.worktreeModalOpen) {
      targetPath = '';
      branchName = '';
      createNewBranch = true;
      startPoint = '';
      openInNewTab = true;
    }
  });

  async function browseDir() {
    const picked = await pickRepositoryFolder('Select Folder for New Worktree');
    if (picked) targetPath = picked;
  }

  async function submit() {
    if (!targetPath.trim()) return;
    const ok = await graftStore.addWorktree(
      tab,
      targetPath.trim(),
      branchName.trim(),
      createNewBranch,
      startPoint.trim() || null,
    );
    if (ok) {
      const created = targetPath.trim();
      graftStore.worktreeModalOpen = false;
      if (openInNewTab) {
        await graftStore.openRepoPath(created, true);
      }
    }
  }
</script>

{#if graftStore.worktreeModalOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.5);"
    onclick={() => (graftStore.worktreeModalOpen = false)}
  >
    <div
      class="w-[500px] max-w-[94vw] rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <div
        class="flex items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex items-center gap-2 text-sm font-semibold">
          <FolderGit2 size={15} style="color: var(--accent);" />
          <span>Add Linked Worktree</span>
        </div>
        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.worktreeModalOpen = false)}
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
          <label for="wt-path" class="mb-1 block" style="color: var(--text-secondary);">
            Worktree Directory Path
          </label>
          <div class="flex gap-2">
            <input
              id="wt-path"
              bind:value={targetPath}
              placeholder="C:\coding\my-repo-feature"
              class="min-w-0 flex-1 rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
            <button
              type="button"
              class="flex items-center gap-1 rounded px-2.5 py-1.5 hover:bg-[var(--bg-hover)]"
              style="border: 1px solid var(--border-strong); color: var(--text-secondary);"
              onclick={browseDir}
            >
              <FolderOpen size={13} />
              <span>Browse</span>
            </button>
          </div>
        </div>

        <label class="flex cursor-pointer items-center gap-2" style="color: var(--text-secondary);">
          <input type="checkbox" bind:checked={createNewBranch} />
          <span>Create a new branch (-b)</span>
        </label>

        {#if createNewBranch}
          <div>
            <label for="wt-new-br" class="mb-1 block" style="color: var(--text-secondary);">
              New Branch Name
            </label>
            <input
              id="wt-new-br"
              bind:value={branchName}
              placeholder="feature/parallel-work"
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>
          <div>
            <label for="wt-start" class="mb-1 block" style="color: var(--text-secondary);">
              Start Point (optional — defaults to HEAD)
            </label>
            <input
              id="wt-start"
              bind:value={startPoint}
              placeholder="main, origin/main, or commit SHA"
              class="w-full rounded px-2.5 py-1.5 font-mono outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-subtle);"
            />
          </div>
        {:else}
          <div>
            <label for="wt-existing-br" class="mb-1 block" style="color: var(--text-secondary);">
              Existing Branch or Commit
            </label>
            <select
              id="wt-existing-br"
              bind:value={branchName}
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            >
              <option value="">-- Select branch --</option>
              {#each tab.refs?.localBranches ?? [] as b (b.fullName)}
                <option value={b.shortName}>{b.shortName}</option>
              {/each}
            </select>
          </div>
        {/if}

        <label class="flex cursor-pointer items-center gap-2" style="color: var(--text-secondary);">
          <input type="checkbox" bind:checked={openInNewTab} />
          <span>Open worktree immediately in a new Graft tab</span>
        </label>

        <div class="flex justify-end gap-2 pt-2">
          <button
            type="button"
            class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
            onclick={() => (graftStore.worktreeModalOpen = false)}
          >
            Cancel
          </button>
          <button
            type="submit"
            disabled={!targetPath.trim() || !!tab.busyMessage}
            class="rounded px-4 py-1.5 font-semibold disabled:opacity-45"
            style="background: var(--accent); color: var(--accent-contrast);"
          >
            Add Worktree
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
