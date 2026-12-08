<script lang="ts">
  import {
    Archive,
    Box,
    ChevronDown,
    ChevronRight,
    Cloud,
    ExternalLink,
    FileDiff,
    Filter,
    FolderGit2,
    GitBranch,
    GitBranchPlus,
    GitMerge,
    Pencil,
    Play,
    Plus,
    RefreshCw,
    Search,
    Tag,
    Trash2,
  } from '@lucide/svelte';
  import type { RefItem } from '../../lib/ipc/client';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import type { BranchTagModalRequest } from '../modals/BranchTagModal.svelte';

  let {
    tab,
    onOpenModal,
  }: {
    tab: RepoTabState;
    onOpenModal: (req: BranchTagModalRequest) => void;
  } = $props();

  let refSearch = $state('');
  let openLocal = $state(true);
  let openRemote = $state(true);
  let openTags = $state(true);
  let openStashes = $state(true);
  let openWorktrees = $state(true);
  let openSubmodules = $state(true);

  const query = $derived(refSearch.trim().toLowerCase());

  const dirtyCount = $derived(
    (tab.workingStatus?.staged.length ?? 0) +
      (tab.workingStatus?.unstaged.length ?? 0) +
      (tab.workingStatus?.conflicted.length ?? 0),
  );

  const localBranches = $derived(
    (tab.refs?.localBranches ?? []).filter(
      (b) => !query || b.shortName.toLowerCase().includes(query),
    ),
  );

  const remoteGroups = $derived.by(() => {
    const map = new Map<string, RefItem[]>();
    for (const b of tab.refs?.remoteBranches ?? []) {
      if (query && !b.shortName.toLowerCase().includes(query)) continue;
      const remote = b.remote ?? 'origin';
      const list = map.get(remote) ?? [];
      list.push(b);
      map.set(remote, list);
    }
    return Array.from(map.entries());
  });

  const tags = $derived(
    (tab.refs?.tags ?? []).filter((t) => !query || t.shortName.toLowerCase().includes(query)),
  );

  function handleJump(item: RefItem) {
    graftStore.jumpToCommitHash(tab, item.targetHash);
  }

  function toggleFilterRef(item: RefItem, e: MouseEvent) {
    e.stopPropagation();
    const next = tab.filter.refName === item.fullName ? null : item.fullName;
    graftStore.applyGraphFilter(tab, { refName: next });
  }

  function checkoutRemoteBranch(branch: RefItem, remoteName: string) {
    const localName = branch.shortName.startsWith(remoteName + '/')
      ? branch.shortName.slice(remoteName.length + 1)
      : branch.shortName;
    const existsLocally = (tab.refs?.localBranches ?? []).some((b) => b.shortName === localName);
    if (existsLocally) {
      graftStore.checkoutRef(tab, localName, null);
    } else {
      graftStore.checkoutRef(tab, branch.shortName, localName);
    }
  }
</script>

<aside
  class="flex h-full shrink-0 flex-col border-r select-none"
  style="
    width: {graftStore.sidebarWidth}px;
    background: var(--bg-surface);
    border-color: var(--border-subtle);
  "
>
  <!-- Quick Working Tree Entry -->
  <div class="border-b p-2" style="border-color: var(--border-subtle);">
    <button
      class="mb-2 flex w-full items-center justify-between rounded px-2.5 py-1.5 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
      style="
        background: {tab.viewMode === 'changes' ? 'var(--bg-selection)' : 'var(--bg-canvas)'};
        color: {tab.viewMode === 'changes' ? 'var(--accent)' : 'var(--text-primary)'};
        border: 1px solid {tab.viewMode === 'changes' ? 'var(--accent)' : 'var(--border-subtle)'};
      "
      onclick={() => {
        tab.viewMode = 'changes';
        graftStore.refreshWorkingStatus(tab);
      }}
    >
      <span class="flex items-center gap-1.5">
        <FileDiff size={13} />
        <span>Working Changes</span>
      </span>
      <span
        class="rounded-full px-1.5 py-0.2 font-mono text-[0.65rem]"
        style="
          background: {dirtyCount > 0 ? 'var(--accent)' : 'var(--bg-elevated)'};
          color: {dirtyCount > 0 ? 'var(--accent-contrast)' : 'var(--text-muted)'};
        "
      >
        {dirtyCount}
      </span>
    </button>

    <div
      class="flex items-center gap-1.5 rounded px-2 py-1"
      style="background: var(--bg-canvas); border: 1px solid var(--border-subtle);"
    >
      <Search size={12} style="color: var(--text-muted);" />
      <input
        bind:value={refSearch}
        placeholder="Filter branches & tags..."
        class="w-full bg-transparent text-xs outline-none"
        style="color: var(--text-primary);"
      />
    </div>
  </div>

  <div class="flex-1 overflow-y-auto px-1.5 py-2 text-xs">
    <!-- Local Branches -->
    <div class="mb-2">
      <button
        class="flex w-full items-center gap-1 rounded px-1.5 py-1 text-[0.72rem] font-semibold uppercase tracking-wide hover:bg-[var(--bg-hover)]"
        style="color: var(--text-muted);"
        onclick={() => (openLocal = !openLocal)}
      >
        {#if openLocal}
          <ChevronDown size={13} />
        {:else}
          <ChevronRight size={13} />
        {/if}
        <span>Local Branches</span>
        <span class="ml-auto text-[0.65rem] font-normal">{localBranches.length}</span>
      </button>

      {#if openLocal}
        <div class="mt-0.5 space-y-0.5">
          {#each localBranches as branch (branch.fullName)}
            {@const isFiltered = tab.filter.refName === branch.fullName}
            <div
              role="button"
              tabindex="0"
              class="group flex cursor-pointer items-center gap-1.5 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)]"
              style="
                background: {isFiltered ? 'var(--bg-selection)' : 'transparent'};
                color: {branch.isHead ? 'var(--text-primary)' : 'var(--text-secondary)'};
              "
              onclick={() => handleJump(branch)}
              ondblclick={() => !branch.isHead && graftStore.checkoutRef(tab, branch.shortName)}
              onkeydown={(e) => e.key === 'Enter' && handleJump(branch)}
              title="{branch.shortName} ({branch.targetHash.slice(0, 7)}) — Double-click to checkout"
            >
              <GitBranch
                size={13}
                style="color: {branch.isHead ? 'var(--success)' : 'var(--text-muted)'};"
              />
              <span class="min-w-0 flex-1 truncate {branch.isHead ? 'font-semibold' : ''}">
                {branch.shortName}
              </span>
              {#if branch.ahead > 0 || branch.behind > 0}
                <span
                  class="shrink-0 rounded px-1 text-[0.65rem] font-mono group-hover:hidden"
                  style="background: var(--bg-canvas); color: var(--text-secondary);"
                >
                  {#if branch.ahead > 0}↑{branch.ahead}{/if}{#if branch.behind > 0}↓{branch.behind}{/if}
                </span>
              {/if}

              <div class="hidden shrink-0 items-center gap-0.5 group-hover:flex">
                {#if !branch.isHead}
                  <button
                    class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                    style="color: var(--info);"
                    title="Merge '{branch.shortName}' into HEAD"
                    onclick={(e) => {
                      e.stopPropagation();
                      graftStore.mergeBranch(tab, branch.shortName, false);
                    }}
                  >
                    <GitMerge size={11} />
                  </button>
                {/if}
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: var(--text-secondary);"
                  title="Rename branch"
                  onclick={(e) => {
                    e.stopPropagation();
                    onOpenModal({ kind: 'rename-branch', oldName: branch.shortName });
                  }}
                >
                  <Pencil size={11} />
                </button>
                {#if !branch.isHead}
                  <button
                    class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                    style="color: var(--danger);"
                    title="Delete branch"
                    onclick={(e) => {
                      e.stopPropagation();
                      onOpenModal({ kind: 'delete-branch', name: branch.shortName });
                    }}
                  >
                    <Trash2 size={11} />
                  </button>
                {/if}
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: {isFiltered ? 'var(--accent)' : 'var(--text-muted)'};"
                  title={isFiltered ? 'Clear branch filter' : 'Filter graph to this branch'}
                  onclick={(e) => toggleFilterRef(branch, e)}
                >
                  <Filter size={11} />
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Remote Branches -->
    <div class="mb-2">
      <div class="flex items-center gap-1 rounded px-1.5 py-1 hover:bg-[var(--bg-hover)]">
        <button
          class="flex min-w-0 flex-1 items-center gap-1 text-[0.72rem] font-semibold uppercase tracking-wide"
          style="color: var(--text-muted);"
          onclick={() => (openRemote = !openRemote)}
        >
          {#if openRemote}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
          <span>Remotes</span>
          <span class="ml-auto text-[0.65rem] font-normal">
            {tab.remotes.length}
          </span>
        </button>
        <button
          class="rounded p-0.5 hover:bg-[var(--bg-active)]"
          style="color: var(--accent);"
          title="Manage Remote Repositories"
          onclick={() => (graftStore.remotesModalOpen = true)}
        >
          <Plus size={12} />
        </button>
      </div>

      {#if openRemote}
        <div class="mt-0.5 space-y-1.5">
          {#if tab.remotes.length === 0 && remoteGroups.length === 0}
            <button
              class="w-full rounded px-2 py-1 text-left text-[0.72rem] italic hover:bg-[var(--bg-hover)]"
              style="color: var(--text-muted);"
              onclick={() => (graftStore.remotesModalOpen = true)}
            >
              + Configure a remote repository…
            </button>
          {:else}
            {#each tab.remotes as rem (rem.name)}
              {@const branches = remoteGroups.find(([n]) => n === rem.name)?.[1] ?? []}
              <div>
                <div
                  class="group flex items-center justify-between gap-1.5 rounded px-2 py-0.5 text-[0.72rem] font-medium hover:bg-[var(--bg-hover)]"
                  style="color: var(--text-muted);"
                  title={rem.fetchUrl}
                >
                  <span class="flex min-w-0 items-center gap-1.5">
                    <Cloud size={12} />
                    <span class="truncate">{rem.name}</span>
                  </span>
                  <button
                    class="rounded p-0.5 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-[var(--bg-active)]"
                    style="color: var(--text-secondary);"
                    title="Edit remote '{rem.name}'"
                    onclick={() => (graftStore.remotesModalOpen = true)}
                  >
                    <Pencil size={11} />
                  </button>
                </div>
                <div class="space-y-0.5 pl-2">
                  {#each branches as branch (branch.fullName)}
                    {@const isFiltered = tab.filter.refName === branch.fullName}
                    {@const displayName = branch.shortName.startsWith(rem.name + '/')
                      ? branch.shortName.slice(rem.name.length + 1)
                      : branch.shortName}
                    <div
                      role="button"
                      tabindex="0"
                      class="group flex cursor-pointer items-center gap-1.5 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)]"
                      style="
                        background: {isFiltered ? 'var(--bg-selection)' : 'transparent'};
                        color: var(--text-secondary);
                      "
                      onclick={() => handleJump(branch)}
                      ondblclick={() => checkoutRemoteBranch(branch, rem.name)}
                      onkeydown={(e) => e.key === 'Enter' && handleJump(branch)}
                      title="{branch.shortName} — Double-click to checkout tracking branch"
                    >
                      <GitBranch size={12} style="color: var(--info);" />
                      <span class="min-w-0 flex-1 truncate">{displayName}</span>
                      <button
                        class="rounded p-0.5 transition-opacity {isFiltered
                          ? 'opacity-100'
                          : 'opacity-0 group-hover:opacity-80'} hover:bg-[var(--bg-active)]"
                        style="color: {isFiltered ? 'var(--accent)' : 'var(--text-muted)'};"
                        title={isFiltered ? 'Clear branch filter' : 'Filter graph to this branch'}
                        onclick={(e) => toggleFilterRef(branch, e)}
                      >
                        <Filter size={11} />
                      </button>
                    </div>
                  {/each}
                </div>
              </div>
            {/each}
          {/if}
        </div>
      {/if}
    </div>

    <!-- Tags -->
    <div class="mb-2">
      <button
        class="flex w-full items-center gap-1 rounded px-1.5 py-1 text-[0.72rem] font-semibold uppercase tracking-wide hover:bg-[var(--bg-hover)]"
        style="color: var(--text-muted);"
        onclick={() => (openTags = !openTags)}
      >
        {#if openTags}
          <ChevronDown size={13} />
        {:else}
          <ChevronRight size={13} />
        {/if}
        <span>Tags</span>
        <span class="ml-auto text-[0.65rem] font-normal">{tags.length}</span>
      </button>

      {#if openTags && tags.length > 0}
        <div class="mt-0.5 space-y-0.5">
          {#each tags as tag (tag.fullName)}
            <div
              role="button"
              tabindex="0"
              class="group flex cursor-pointer items-center gap-1.5 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary);"
              onclick={() => handleJump(tag)}
              onkeydown={(e) => e.key === 'Enter' && handleJump(tag)}
              title="{tag.shortName} ({tag.targetHash.slice(0, 7)})"
            >
              <Tag size={12} style="color: var(--warning);" />
              <span class="min-w-0 flex-1 truncate">{tag.shortName}</span>
              <button
                class="rounded p-0.5 opacity-0 transition-opacity group-hover:opacity-90 hover:bg-[var(--bg-active)]"
                style="color: var(--danger);"
                title="Delete tag"
                onclick={(e) => {
                  e.stopPropagation();
                  onOpenModal({ kind: 'delete-tag', name: tag.shortName });
                }}
              >
                <Trash2 size={11} />
              </button>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Stashes -->
    <div class="mb-2">
      <div class="flex items-center gap-1 rounded px-1.5 py-1 hover:bg-[var(--bg-hover)]">
        <button
          class="flex min-w-0 flex-1 items-center gap-1 text-[0.72rem] font-semibold uppercase tracking-wide"
          style="color: var(--text-muted);"
          onclick={() => (openStashes = !openStashes)}
        >
          {#if openStashes}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
          <span>Stashes</span>
          <span class="ml-auto text-[0.65rem] font-normal">{tab.stashes.length}</span>
        </button>
        <button
          class="rounded p-0.5 hover:bg-[var(--bg-active)]"
          style="color: var(--accent);"
          title="Stash Working Changes"
          onclick={() => (graftStore.stashModalOpen = true)}
        >
          <Plus size={12} />
        </button>
      </div>

      {#if openStashes && tab.stashes.length > 0}
        <div class="mt-0.5 space-y-0.5">
          {#each tab.stashes as st (st.refName)}
            <div
              role="button"
              tabindex="0"
              class="group flex cursor-pointer items-center gap-1.5 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)]"
              style="
                background: {tab.selectedHash === st.hash ? 'var(--bg-selection)' : 'transparent'};
                color: var(--text-secondary);
              "
              onclick={() => graftStore.previewStash(tab, st)}
              onkeydown={(e) => e.key === 'Enter' && graftStore.previewStash(tab, st)}
              title="{st.refName}: {st.message} (Click to preview diff)"
            >
              <Archive size={12} style="color: var(--info);" class="shrink-0" />
              <span class="min-w-0 flex-1 truncate">{st.message}</span>
              <div class="hidden shrink-0 items-center gap-0.5 group-hover:flex">
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: var(--success);"
                  title="Apply stash (keep in list)"
                  onclick={(e) => {
                    e.stopPropagation();
                    graftStore.applyStash(tab, st.refName, false);
                  }}
                >
                  <Play size={11} />
                </button>
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: var(--accent);"
                  title="Pop stash (apply & drop)"
                  onclick={(e) => {
                    e.stopPropagation();
                    graftStore.applyStash(tab, st.refName, true);
                  }}
                >
                  <ExternalLink size={11} />
                </button>
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: var(--info);"
                  title="Create branch from stash"
                  onclick={(e) => {
                    e.stopPropagation();
                    const name = window.prompt(`Branch name to create from ${st.refName}:`);
                    if (name && name.trim()) graftStore.branchFromStash(tab, name.trim(), st.refName);
                  }}
                >
                  <GitBranchPlus size={11} />
                </button>
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: var(--danger);"
                  title="Drop stash"
                  onclick={(e) => {
                    e.stopPropagation();
                    if (!window.confirm(`Permanently drop ${st.refName} ("${st.message}")?`)) return;
                    graftStore.dropStash(tab, st.refName);
                  }}
                >
                  <Trash2 size={11} />
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Worktrees -->
    <div class="mb-2">
      <div class="flex items-center gap-1 rounded px-1.5 py-1 hover:bg-[var(--bg-hover)]">
        <button
          class="flex min-w-0 flex-1 items-center gap-1 text-[0.72rem] font-semibold uppercase tracking-wide"
          style="color: var(--text-muted);"
          onclick={() => (openWorktrees = !openWorktrees)}
        >
          {#if openWorktrees}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
          <span>Worktrees</span>
          <span class="ml-auto text-[0.65rem] font-normal">{tab.worktrees.length}</span>
        </button>
        <button
          class="rounded p-0.5 hover:bg-[var(--bg-active)]"
          style="color: var(--accent);"
          title="Add Linked Worktree"
          onclick={() => (graftStore.worktreeModalOpen = true)}
        >
          <Plus size={12} />
        </button>
        {#if tab.worktrees.some((w) => w.prunable)}
          <button
            class="rounded p-0.5 hover:bg-[var(--bg-active)]"
            style="color: var(--warning);"
            title="Prune stale worktrees"
            onclick={() => graftStore.pruneWorktrees(tab)}
          >
            <RefreshCw size={11} />
          </button>
        {/if}
      </div>

      {#if openWorktrees && tab.worktrees.length > 0}
        <div class="mt-0.5 space-y-0.5">
          {#each tab.worktrees as wt (wt.path)}
            {@const folder = wt.path.split(/[\\/]/).filter(Boolean).pop() ?? wt.path}
            <div
              role="button"
              tabindex="0"
              class="group flex cursor-pointer items-center gap-1.5 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary);"
              onclick={() => graftStore.openRepoPath(wt.path, true)}
              onkeydown={(e) => e.key === 'Enter' && graftStore.openRepoPath(wt.path, true)}
              title="{wt.path} ({wt.branch ?? wt.head.slice(0, 7)}) — Click to open in new tab"
            >
              <FolderGit2
                size={12}
                style="color: {wt.isMain ? 'var(--success)' : 'var(--accent)'};"
                class="shrink-0"
              />
              <span class="min-w-0 flex-1 truncate">{wt.branch ?? folder}</span>
              {#if wt.isMain}
                <span class="shrink-0 text-[0.65rem]" style="color: var(--text-muted);">main</span>
              {:else}
                <div class="hidden shrink-0 items-center gap-0.5 group-hover:flex">
                  <button
                    class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                    style="color: var(--accent);"
                    title="Open worktree in new tab"
                    onclick={(e) => {
                      e.stopPropagation();
                      graftStore.openRepoPath(wt.path, true);
                    }}
                  >
                    <ExternalLink size={11} />
                  </button>
                  <button
                    class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                    style="color: var(--danger);"
                    title="Remove linked worktree"
                    onclick={(e) => {
                      e.stopPropagation();
                      if (!window.confirm(`Remove worktree "${wt.path}"?`)) return;
                      graftStore.removeWorktree(tab, wt.path, false);
                    }}
                  >
                    <Trash2 size={11} />
                  </button>
                </div>
              {/if}
            </div>
          {/each}
        </div>
      {/if}
    </div>

    <!-- Submodules -->
    <div class="mb-2">
      <div class="flex items-center gap-1 rounded px-1.5 py-1 hover:bg-[var(--bg-hover)]">
        <button
          class="flex min-w-0 flex-1 items-center gap-1 text-[0.72rem] font-semibold uppercase tracking-wide"
          style="color: var(--text-muted);"
          onclick={() => (openSubmodules = !openSubmodules)}
        >
          {#if openSubmodules}
            <ChevronDown size={13} />
          {:else}
            <ChevronRight size={13} />
          {/if}
          <span>Submodules</span>
          <span class="ml-auto text-[0.65rem] font-normal">{tab.submodules.length}</span>
        </button>
        {#if tab.submodules.length > 0}
          <button
            class="rounded p-0.5 hover:bg-[var(--bg-active)]"
            style="color: var(--accent);"
            title="Init & Update All Submodules (--init --recursive)"
            onclick={() => graftStore.updateSubmodules(tab, null, true, true)}
          >
            <RefreshCw size={11} />
          </button>
        {/if}
      </div>

      {#if openSubmodules && tab.submodules.length > 0}
        <div class="mt-0.5 space-y-0.5">
          {#each tab.submodules as sm (sm.path)}
            <div
              role="button"
              tabindex="0"
              class="group flex cursor-pointer items-center gap-1.5 rounded px-2 py-1 transition-colors hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary);"
              ondblclick={() => graftStore.openRepoPath(sm.absPath, true)}
              onkeydown={(e) => e.key === 'Enter' && graftStore.openRepoPath(sm.absPath, true)}
              title="{sm.path} [{sm.status}] ({sm.hash.slice(0, 7)}) — Double-click to open in new tab"
            >
              <Box
                size={12}
                style="color: {sm.status === 'clean'
                  ? 'var(--success)'
                  : sm.status === 'modified'
                    ? 'var(--warning)'
                    : sm.status === 'conflict'
                      ? 'var(--danger)'
                      : 'var(--text-muted)'};"
                class="shrink-0"
              />
              <span class="min-w-0 flex-1 truncate">{sm.path}</span>
              {#if sm.status !== 'clean'}
                <span
                  class="shrink-0 rounded px-1 text-[0.65rem] group-hover:hidden"
                  style="background: var(--bg-canvas); color: {sm.status === 'conflict' ? 'var(--danger)' : 'var(--warning)'};"
                >
                  {sm.status === 'uninitialized' ? 'init' : sm.status}
                </span>
              {/if}
              <div class="hidden shrink-0 items-center gap-0.5 group-hover:flex">
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: var(--accent);"
                  title="Update submodule"
                  onclick={(e) => {
                    e.stopPropagation();
                    graftStore.updateSubmodules(tab, sm.path, true, true);
                  }}
                >
                  <RefreshCw size={11} />
                </button>
                <button
                  class="rounded p-0.5 hover:bg-[var(--bg-active)]"
                  style="color: var(--success);"
                  title="Open submodule in new tab"
                  onclick={(e) => {
                    e.stopPropagation();
                    graftStore.openRepoPath(sm.absPath, true);
                  }}
                >
                  <ExternalLink size={11} />
                </button>
              </div>
            </div>
          {/each}
        </div>
      {/if}
    </div>
  </div>
</aside>
