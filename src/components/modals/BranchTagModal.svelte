<script lang="ts">
  import { GitBranchPlus, Tag, Trash2, X } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  export type BranchTagModalRequest =
    | { kind: 'create-branch'; startPoint?: string | null }
    | { kind: 'rename-branch'; oldName: string }
    | { kind: 'delete-branch'; name: string }
    | { kind: 'create-tag'; target?: string | null }
    | { kind: 'delete-tag'; name: string }
    | null;

  let {
    tab,
    request,
    onClose,
  }: {
    tab: RepoTabState;
    request: BranchTagModalRequest;
    onClose: () => void;
  } = $props();

  let nameInput = $state('');
  let extraInput = $state('');
  let checkoutOnCreate = $state(true);
  let forceDelete = $state(false);
  let inputEl = $state<HTMLInputElement | null>(null);

  $effect(() => {
    if (!request) return;
    if (request.kind === 'create-branch') {
      nameInput = '';
      extraInput = request.startPoint ?? '';
      checkoutOnCreate = true;
    } else if (request.kind === 'rename-branch') {
      nameInput = request.oldName;
      extraInput = '';
    } else if (request.kind === 'create-tag') {
      nameInput = '';
      extraInput = '';
    } else if (request.kind === 'delete-branch') {
      forceDelete = false;
    }
    queueMicrotask(() => inputEl?.focus());
  });

  async function handleSubmit() {
    if (!request) return;
    const req = request;
    onClose();
    if (req.kind === 'create-branch' && nameInput.trim()) {
      await graftStore.createBranch(
        tab,
        nameInput.trim(),
        extraInput.trim() || null,
        checkoutOnCreate,
      );
    } else if (req.kind === 'rename-branch' && nameInput.trim()) {
      await graftStore.renameBranch(tab, req.oldName, nameInput.trim());
    } else if (req.kind === 'delete-branch') {
      await graftStore.deleteBranch(tab, req.name, forceDelete);
    } else if (req.kind === 'create-tag' && nameInput.trim()) {
      await graftStore.createTag(
        tab,
        nameInput.trim(),
        req.target ?? null,
        extraInput.trim() || null,
      );
    } else if (req.kind === 'delete-tag') {
      await graftStore.deleteTag(tab, req.name);
    }
  }
</script>

{#if request}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.5);"
    onclick={onClose}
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
          {#if request.kind === 'create-branch' || request.kind === 'rename-branch'}
            <GitBranchPlus size={15} style="color: var(--accent);" />
            <span>{request.kind === 'create-branch' ? 'Create New Branch' : 'Rename Branch'}</span>
          {:else if request.kind === 'create-tag'}
            <Tag size={15} style="color: var(--warning);" />
            <span>Create New Tag</span>
          {:else}
            <Trash2 size={15} style="color: var(--danger);" />
            <span>
              {request.kind === 'delete-branch' ? 'Delete Branch' : 'Delete Tag'}
            </span>
          {/if}
        </div>
        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={onClose}
        >
          <X size={15} />
        </button>
      </div>

      <form
        class="space-y-3 p-4 text-xs"
        onsubmit={(e) => {
          e.preventDefault();
          handleSubmit();
        }}
      >
        {#if request.kind === 'create-branch'}
          <div>
            <label for="br-name" class="mb-1 block" style="color: var(--text-secondary);">
              Branch Name
            </label>
            <input
              id="br-name"
              bind:this={inputEl}
              bind:value={nameInput}
              placeholder="feature/my-change"
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>
          <div>
            <label for="br-start" class="mb-1 block" style="color: var(--text-secondary);">
              Start Point (optional — defaults to HEAD)
            </label>
            <input
              id="br-start"
              bind:value={extraInput}
              placeholder="HEAD, branch name, or commit SHA"
              class="w-full rounded px-2.5 py-1.5 font-mono outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-subtle);"
            />
          </div>
          <label class="flex cursor-pointer items-center gap-2" style="color: var(--text-secondary);">
            <input type="checkbox" bind:checked={checkoutOnCreate} />
            <span>Switch to new branch immediately</span>
          </label>
        {:else if request.kind === 'rename-branch'}
          <div>
            <label for="br-rename" class="mb-1 block" style="color: var(--text-secondary);">
              New name for <code class="font-mono">{request.oldName}</code>
            </label>
            <input
              id="br-rename"
              bind:this={inputEl}
              bind:value={nameInput}
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>
        {:else if request.kind === 'create-tag'}
          <div>
            <label for="tag-name" class="mb-1 block" style="color: var(--text-secondary);">
              Tag Name
            </label>
            <input
              id="tag-name"
              bind:this={inputEl}
              bind:value={nameInput}
              placeholder="v1.0.0"
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
            />
          </div>
          <div>
            <label for="tag-msg" class="mb-1 block" style="color: var(--text-secondary);">
              Annotation Message (leave blank for lightweight tag)
            </label>
            <input
              id="tag-msg"
              bind:value={extraInput}
              placeholder="Release notes..."
              class="w-full rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-subtle);"
            />
          </div>
        {:else if request.kind === 'delete-branch'}
          <p style="color: var(--text-secondary);">
            Delete local branch <strong style="color: var(--text-primary);">{request.name}</strong>?
          </p>
          <label class="flex cursor-pointer items-center gap-2" style="color: var(--warning);">
            <input type="checkbox" bind:checked={forceDelete} />
            <span>Force delete unmerged branch (-D)</span>
          </label>
        {:else if request.kind === 'delete-tag'}
          <p style="color: var(--text-secondary);">
            Delete local tag <strong style="color: var(--text-primary);">{request.name}</strong>?
          </p>
        {/if}

        <div class="flex justify-end gap-2 pt-2">
          <button
            type="button"
            class="rounded px-3 py-1.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
            onclick={onClose}
          >
            Cancel
          </button>
          <button
            type="submit"
            class="rounded px-4 py-1.5 font-semibold"
            style="
              background: {request.kind.startsWith('delete') ? 'var(--danger)' : 'var(--accent)'};
              color: var(--accent-contrast);
            "
          >
            {request.kind.startsWith('delete') ? 'Delete' : 'Confirm'}
          </button>
        </div>
      </form>
    </div>
  </div>
{/if}
