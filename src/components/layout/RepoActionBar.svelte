<script lang="ts">
  import {
    Archive,
    ArrowDown,
    ArrowUp,
    ChevronDown,
    Clock,
    Cloud,
    Download,
    FileDiff as FileDiffIcon,
    GitBranchPlus,
    History,
    Loader2,
    Tag,
  } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';

  let {
    tab,
    onCreateBranch,
    onCreateTag,
  }: {
    tab: RepoTabState;
    onCreateBranch: () => void;
    onCreateTag: () => void;
  } = $props();

  let pushMenuOpen = $state(false);
  let pullMenuOpen = $state(false);

  const dirtyCount = $derived(
    (tab.workingStatus?.staged.length ?? 0) +
      (tab.workingStatus?.unstaged.length ?? 0) +
      (tab.workingStatus?.conflicted.length ?? 0),
  );
  const ahead = $derived(tab.workingStatus?.ahead ?? 0);
  const behind = $derived(tab.workingStatus?.behind ?? 0);
  const busy = $derived(tab.busyMessage !== null);

  function closeMenus() {
    pushMenuOpen = false;
    pullMenuOpen = false;
  }
</script>

<svelte:window onclick={closeMenus} />

<div
  class="flex h-10 shrink-0 items-center justify-between gap-2 border-b px-3 text-xs select-none"
  style="background: var(--bg-surface); border-color: var(--border-subtle);"
>
  <!-- Left: View Mode Switcher (History vs Working Changes) -->
  <div
    class="flex overflow-hidden rounded-md border"
    style="border-color: var(--border-strong); background: var(--bg-canvas);"
  >
    <button
      class="flex items-center gap-1.5 px-3 py-1 text-xs font-medium transition-colors"
      style="
        background: {tab.viewMode === 'history' ? 'var(--bg-active)' : 'transparent'};
        color: {tab.viewMode === 'history' ? 'var(--text-primary)' : 'var(--text-secondary)'};
      "
      onclick={() => (tab.viewMode = 'history')}
    >
      <History size={13} />
      <span>History</span>
    </button>
    <button
      class="flex items-center gap-1.5 border-l px-3 py-1 text-xs font-medium transition-colors"
      style="
        border-color: var(--border-subtle);
        background: {tab.viewMode === 'changes' ? 'var(--bg-active)' : 'transparent'};
        color: {tab.viewMode === 'changes' ? 'var(--text-primary)' : 'var(--text-secondary)'};
      "
      onclick={() => {
        tab.viewMode = 'changes';
        graftStore.refreshWorkingStatus(tab);
      }}
    >
      <FileDiffIcon size={13} />
      <span>Changes</span>
      {#if dirtyCount > 0}
        <span
          class="rounded-full px-1.5 py-0.2 font-mono text-[0.65rem] font-semibold"
          style="background: var(--accent); color: var(--accent-contrast);"
        >
          {dirtyCount}
        </span>
      {/if}
    </button>
  </div>

  <!-- Center/Right: Remote Sync & Branch/Tag Actions -->
  <div class="flex items-center gap-1.5">
    {#if tab.busyMessage}
      <div
        class="mr-2 flex items-center gap-1.5 rounded px-2 py-1 text-[0.72rem]"
        style="background: var(--bg-elevated); color: var(--accent);"
      >
        <Loader2 size={12} class="animate-spin" />
        <span>{tab.busyMessage}</span>
      </div>
    {/if}

    <button
      disabled={busy}
      class="flex items-center gap-1.5 rounded px-2.5 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
      style="
        color: {tab.remotes.length === 0 ? 'var(--accent)' : 'var(--text-secondary)'};
        border: 1px solid {tab.remotes.length === 0 ? 'var(--accent)' : 'var(--border-subtle)'};
      "
      title="Manage Remote Repositories (Add / Edit / Remove)"
      onclick={() => (graftStore.remotesModalOpen = true)}
    >
      <Cloud size={13} />
      <span>{tab.remotes.length === 0 ? 'Add Remote' : 'Remotes'}</span>
    </button>

    <button
      disabled={busy}
      class="flex items-center gap-1.5 rounded px-2.5 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
      style="color: var(--text-primary); border: 1px solid var(--border-subtle);"
      title="Fetch all remotes (--prune)"
      onclick={() => graftStore.fetch(tab, null, true)}
    >
      <Download size={13} style="color: var(--accent);" />
      <span>Fetch</span>
    </button>

    <!-- Pull split button -->
    <div class="relative flex items-center">
      <button
        disabled={busy}
        class="flex items-center gap-1 rounded-l px-2.5 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
        style="color: var(--text-primary); border: 1px solid var(--border-subtle);"
        title="Pull from upstream"
        onclick={() => graftStore.pull(tab, false)}
      >
        <ArrowDown size={13} style="color: var(--info);" />
        <span>Pull</span>
        {#if behind > 0}
          <span
            class="rounded px-1 font-mono text-[0.65rem]"
            style="background: var(--bg-elevated); color: var(--info);"
          >
            {behind}
          </span>
        {/if}
      </button>
      <button
        disabled={busy}
        class="flex items-center rounded-r border-y border-r px-1 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-50"
        style="border-color: var(--border-subtle); color: var(--text-secondary);"
        onclick={(e) => {
          e.stopPropagation();
          pullMenuOpen = !pullMenuOpen;
          pushMenuOpen = false;
        }}
      >
        <ChevronDown size={12} />
      </button>
      {#if pullMenuOpen}
        <div
          class="absolute right-0 top-full z-40 mt-1 w-44 rounded-md py-1 shadow-xl"
          style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
        >
          <button
            class="flex w-full items-center px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
            onclick={() => graftStore.pull(tab, false)}
          >
            Pull (Merge)
          </button>
          <button
            class="flex w-full items-center px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
            onclick={() => graftStore.pull(tab, true)}
          >
            Pull (--rebase)
          </button>
        </div>
      {/if}
    </div>

    <!-- Push split button -->
    <div class="relative flex items-center">
      <button
        disabled={busy}
        class="flex items-center gap-1 rounded-l px-2.5 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
        style="color: var(--text-primary); border: 1px solid var(--border-subtle);"
        title="Push current branch"
        onclick={() =>
          graftStore.push(tab, {
            setUpstream: !tab.workingStatus?.upstream && !!tab.info.headRef,
            remote: !tab.workingStatus?.upstream ? tab.remotes[0]?.name ?? 'origin' : null,
            branch: !tab.workingStatus?.upstream ? tab.info.headRef : null,
          })}
      >
        <ArrowUp size={13} style="color: var(--success);" />
        <span>Push</span>
        {#if ahead > 0}
          <span
            class="rounded px-1 font-mono text-[0.65rem]"
            style="background: var(--bg-elevated); color: var(--success);"
          >
            {ahead}
          </span>
        {/if}
      </button>
      <button
        disabled={busy}
        class="flex items-center rounded-r border-y border-r px-1 py-1 hover:bg-[var(--bg-hover)] disabled:opacity-50"
        style="border-color: var(--border-subtle); color: var(--text-secondary);"
        onclick={(e) => {
          e.stopPropagation();
          pushMenuOpen = !pushMenuOpen;
          pullMenuOpen = false;
        }}
      >
        <ChevronDown size={12} />
      </button>
      {#if pushMenuOpen}
        <div
          class="absolute right-0 top-full z-40 mt-1 w-52 rounded-md py-1 shadow-xl"
          style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
        >
          <button
            class="flex w-full items-center px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
            onclick={() => graftStore.push(tab)}
          >
            Push
          </button>
          <button
            class="flex w-full items-center px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
            onclick={() =>
              graftStore.push(tab, {
                setUpstream: true,
                remote: tab.remotes[0]?.name ?? 'origin',
                branch: tab.info.headRef,
              })}
          >
            Push & Set Upstream (-u)
          </button>
          <button
            class="flex w-full items-center px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
            style="color: var(--warning);"
            onclick={() => graftStore.push(tab, { forceWithLease: true })}
          >
            Force Push (--force-with-lease)
          </button>
          <button
            class="flex w-full items-center px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
            onclick={() => graftStore.push(tab, { pushTags: true })}
          >
            Push Including Tags (--tags)
          </button>
        </div>
      {/if}
    </div>

    <div class="mx-1 h-4 w-px" style="background: var(--border-subtle);"></div>

    <button
      disabled={busy}
      class="flex items-center gap-1 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
      style="color: var(--text-secondary);"
      title="Create New Branch"
      onclick={onCreateBranch}
    >
      <GitBranchPlus size={13} />
      <span>Branch</span>
    </button>

    <button
      disabled={busy}
      class="flex items-center gap-1 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
      style="color: var(--text-secondary);"
      title="Create New Tag"
      onclick={onCreateTag}
    >
      <Tag size={13} />
      <span>Tag</span>
    </button>

    <button
      disabled={busy}
      class="flex items-center gap-1 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
      style="color: var(--text-secondary);"
      title="Stash Working Changes"
      onclick={() => (graftStore.stashModalOpen = true)}
    >
      <Archive size={13} />
      <span>Stash</span>
    </button>

    <button
      disabled={busy}
      class="flex items-center gap-1 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)] disabled:opacity-50"
      style="color: var(--text-secondary);"
      title="Open Reflog (HEAD history)"
      onclick={() => (graftStore.reflogOpen = true)}
    >
      <Clock size={13} />
      <span>Reflog</span>
    </button>
  </div>
</div>
