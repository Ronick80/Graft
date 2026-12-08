<script lang="ts">
  import { onMount } from 'svelte';
  import {
    AlertCircle,
    Clock,
    Download,
    FolderOpen,
    FolderPlus,
    GitBranch,
    X,
  } from '@lucide/svelte';
  import { commandRegistry, type CommandScope } from './lib/commands/registry';
  import { graftStore } from './lib/stores/app.svelte';
  import RepoTabBar from './components/layout/RepoTabBar.svelte';
  import RepoActionBar from './components/layout/RepoActionBar.svelte';
  import OperationBanner from './components/layout/OperationBanner.svelte';
  import CommandPalette from './components/layout/CommandPalette.svelte';
  import SettingsModal from './components/layout/SettingsModal.svelte';
  import RefsSidebar from './components/sidebar/RefsSidebar.svelte';
  import CommitGraph from './components/graph/CommitGraph.svelte';
  import CommitDetailPanel from './components/diff/CommitDetailPanel.svelte';
  import WorkingTreeView from './components/staging/WorkingTreeView.svelte';
  import BottomDrawer from './components/terminal/BottomDrawer.svelte';
  import AskpassModal from './components/modals/AskpassModal.svelte';
  import CloneInitModal from './components/modals/CloneInitModal.svelte';
  import StashModal from './components/modals/StashModal.svelte';
  import WorktreeModal from './components/modals/WorktreeModal.svelte';
  import ManageRemotesModal from './components/modals/ManageRemotesModal.svelte';
  import PushModal from './components/modals/PushModal.svelte';
  import InteractiveRebaseModal from './components/rebase/InteractiveRebaseModal.svelte';
  import FileHistoryBlameModal from './components/history/FileHistoryBlameModal.svelte';
  import ReflogModal from './components/history/ReflogModal.svelte';
  import BranchTagModal, {
    type BranchTagModalRequest,
  } from './components/modals/BranchTagModal.svelte';

  let detailPanelRef = $state<{ focusDiffSearch: () => void } | null>(null);
  let workingTreeRef = $state<{ focusDiffSearch: () => void } | null>(null);
  let workspaceEl = $state<HTMLDivElement | null>(null);
  let mainPaneEl = $state<HTMLDivElement | null>(null);

  let dragging = $state<'sidebar' | 'detail' | 'drawer' | null>(null);
  let branchTagModal = $state<BranchTagModalRequest>(null);

  onMount(() => {
    const cleanups = [
      commandRegistry.register({
        id: 'app.commandPalette',
        title: 'Open Command Palette',
        category: 'General',
        scope: 'global',
        defaultBinding: 'ctrl+shift+p',
        run: () => {
          graftStore.commandPaletteOpen = !graftStore.commandPaletteOpen;
        },
      }),
      commandRegistry.register({
        id: 'repo.open',
        title: 'Open Repository...',
        category: 'Repository',
        scope: 'global',
        defaultBinding: 'ctrl+o',
        run: () => graftStore.openRepoDialog(),
      }),
      commandRegistry.register({
        id: 'repo.clone',
        title: 'Clone Repository...',
        category: 'Repository',
        scope: 'global',
        run: () => {
          graftStore.repoCreateModal = 'clone';
        },
      }),
      commandRegistry.register({
        id: 'repo.init',
        title: 'Initialize New Repository...',
        category: 'Repository',
        scope: 'global',
        run: () => {
          graftStore.repoCreateModal = 'init';
        },
      }),
      commandRegistry.register({
        id: 'repo.closeTab',
        title: 'Close Active Repository Tab',
        category: 'Repository',
        scope: 'global',
        defaultBinding: 'ctrl+w',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.closeTab(graftStore.activeTab.info.id);
        },
      }),
      commandRegistry.register({
        id: 'repo.refresh',
        title: 'Refresh Active Repository',
        category: 'Repository',
        scope: 'global',
        defaultBinding: 'f5',
        gitExtensionsBinding: 'f5',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.refreshRepo(graftStore.activeTab);
        },
      }),
      commandRegistry.register({
        id: 'repo.manageRemotes',
        title: 'Manage Remote Repositories...',
        category: 'Remote',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          graftStore.remotesModalOpen = true;
        },
      }),
      commandRegistry.register({
        id: 'repo.fetch',
        title: 'Fetch All Remotes (--prune)',
        category: 'Remote',
        scope: 'global',
        defaultBinding: 'ctrl+shift+f',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.fetch(graftStore.activeTab, null, true);
        },
      }),
      commandRegistry.register({
        id: 'repo.pull',
        title: 'Pull Current Branch',
        category: 'Remote',
        scope: 'global',
        defaultBinding: 'ctrl+down',
        gitExtensionsBinding: 'ctrl+down',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.pull(graftStore.activeTab, false);
        },
      }),
      commandRegistry.register({
        id: 'repo.push',
        title: 'Push Current Branch',
        category: 'Remote',
        scope: 'global',
        defaultBinding: 'ctrl+up',
        gitExtensionsBinding: 'ctrl+up',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.smartPush(graftStore.activeTab);
        },
      }),
      commandRegistry.register({
        id: 'repo.pushOptions',
        title: 'Push with Options & Tracking Setup...',
        category: 'Remote',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          graftStore.pushModalOpen = true;
        },
      }),
      commandRegistry.register({
        id: 'branch.create',
        title: 'Create New Branch...',
        category: 'Branch',
        scope: 'global',
        defaultBinding: 'ctrl+shift+b',
        when: () => graftStore.activeTab !== null,
        run: () => {
          branchTagModal = { kind: 'create-branch' };
        },
      }),
      commandRegistry.register({
        id: 'stash.create',
        title: 'Stash Working Changes...',
        category: 'Stash',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          graftStore.stashModalOpen = true;
        },
      }),
      commandRegistry.register({
        id: 'worktree.add',
        title: 'Add Linked Worktree...',
        category: 'Worktree',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          graftStore.worktreeModalOpen = true;
        },
      }),
      commandRegistry.register({
        id: 'submodule.updateAll',
        title: 'Init & Update All Submodules',
        category: 'Submodule',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.updateSubmodules(graftStore.activeTab, null, true, true);
        },
      }),
      commandRegistry.register({
        id: 'view.reflog',
        title: 'Open Reflog (HEAD History)',
        category: 'History',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          graftStore.reflogOpen = true;
        },
      }),
      commandRegistry.register({
        id: 'view.history',
        title: 'Switch to Commit History View',
        category: 'View',
        scope: 'global',
        defaultBinding: 'ctrl+1',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) graftStore.activeTab.viewMode = 'history';
        },
      }),
      commandRegistry.register({
        id: 'view.changes',
        title: 'Switch to Working Changes / Staging View',
        category: 'View',
        scope: 'global',
        defaultBinding: 'ctrl+2',
        gitExtensionsBinding: 'ctrl+space',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) {
            graftStore.activeTab.viewMode = 'changes';
            graftStore.refreshWorkingStatus(graftStore.activeTab);
          }
        },
      }),
      commandRegistry.register({
        id: 'staging.stageAll',
        title: 'Stage All Unstaged Changes',
        category: 'Staging',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.stageAll(graftStore.activeTab);
        },
      }),
      commandRegistry.register({
        id: 'staging.unstageAll',
        title: 'Unstage All Staged Changes',
        category: 'Staging',
        scope: 'global',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) return graftStore.unstageAll(graftStore.activeTab);
        },
      }),
      commandRegistry.register({
        id: 'view.toggleSidebar',
        title: 'Toggle Refs Sidebar',
        category: 'View',
        scope: 'global',
        defaultBinding: 'ctrl+b',
        run: () => {
          graftStore.sidebarOpen = !graftStore.sidebarOpen;
        },
      }),
      commandRegistry.register({
        id: 'view.toggleTerminal',
        title: 'Toggle Embedded Terminal Drawer',
        category: 'Terminal',
        scope: 'global',
        defaultBinding: 'ctrl+`',
        run: () => {
          graftStore.openBottomDrawer();
        },
      }),
      commandRegistry.register({
        id: 'terminal.new',
        title: 'New Embedded Terminal Tab',
        category: 'Terminal',
        scope: 'global',
        defaultBinding: 'ctrl+shift+t',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab) {
            graftStore.bottomDrawerTab = 'terminal';
            graftStore.bottomDrawerOpen = true;
            graftStore.createTerminalTab(graftStore.activeTab);
          }
        },
      }),
      commandRegistry.register({
        id: 'view.openCommandLog',
        title: 'Open Git Command Log',
        category: 'View',
        scope: 'global',
        run: () => {
          graftStore.openBottomDrawer('log');
        },
      }),
      commandRegistry.register({
        id: 'view.openSettings',
        title: 'Open Settings & Appearance',
        category: 'General',
        scope: 'global',
        defaultBinding: 'ctrl+,',
        run: () => {
          graftStore.settingsOpen = true;
        },
      }),
      commandRegistry.register({
        id: 'view.zoomIn',
        title: 'Zoom In UI Scale',
        category: 'View',
        scope: 'global',
        defaultBinding: 'ctrl+=',
        run: () => graftStore.zoomBy(0.1),
      }),
      commandRegistry.register({
        id: 'view.zoomInPlus',
        title: 'Zoom In UI Scale (+)',
        category: 'View',
        scope: 'global',
        defaultBinding: 'ctrl+shift+plus',
        run: () => graftStore.zoomBy(0.1),
      }),
      commandRegistry.register({
        id: 'view.zoomOut',
        title: 'Zoom Out UI Scale',
        category: 'View',
        scope: 'global',
        defaultBinding: 'ctrl+-',
        run: () => graftStore.zoomBy(-0.1),
      }),
      commandRegistry.register({
        id: 'view.zoomReset',
        title: 'Reset UI Scale to 100%',
        category: 'View',
        scope: 'global',
        defaultBinding: 'ctrl+0',
        run: () => graftStore.resetZoom(),
      }),
      commandRegistry.register({
        id: 'diff.toggleMode',
        title: 'Toggle Unified / Side-by-Side Diff',
        category: 'Diff',
        scope: 'global',
        defaultBinding: 'ctrl+shift+d',
        run: () => {
          const next = graftStore.settings.diffMode === 'unified' ? 'split' : 'unified';
          return graftStore.updateSettings({ diffMode: next });
        },
      }),
      commandRegistry.register({
        id: 'diff.find',
        title: 'Find in Current Diff',
        category: 'Diff',
        scope: 'global',
        defaultBinding: 'ctrl+f',
        when: () => graftStore.activeTab !== null,
        run: () => {
          if (graftStore.activeTab?.viewMode === 'changes') {
            workingTreeRef?.focusDiffSearch();
          } else {
            detailPanelRef?.focusDiffSearch();
          }
        },
      }),
    ];

    // Ctrl + Mouse Wheel zooms UI scale cleanly
    const onWheel = (e: WheelEvent) => {
      if (e.ctrlKey || e.metaKey) {
        e.preventDefault();
        graftStore.zoomBy(e.deltaY < 0 ? 0.05 : -0.05);
      }
    };
    window.addEventListener('wheel', onWheel, { passive: false });

    graftStore.init();

    return () => {
      window.removeEventListener('wheel', onWheel);
      cleanups.forEach((fn) => fn());
      graftStore.destroy();
    };
  });

  function handleWindowKeydown(e: KeyboardEvent) {
    if (
      graftStore.commandPaletteOpen ||
      graftStore.settingsOpen ||
      graftStore.askpassRequest ||
      graftStore.repoCreateModal ||
      graftStore.interactiveRebaseBase ||
      graftStore.fileInspectorModal ||
      graftStore.reflogOpen ||
      graftStore.stashModalOpen ||
      graftStore.worktreeModalOpen ||
      graftStore.remotesModalOpen ||
      graftStore.pushModalOpen ||
      branchTagModal
    ) {
      return;
    }

    const target = e.target as HTMLElement | null;
    // Let xterm.js handle normal terminal keys (Ctrl+C, Ctrl+D, Ctrl+R, etc.) directly,
    // while still allowing Ctrl+` (toggle terminal) and Ctrl+Shift+P (Command Palette).
    if (target?.closest('.xterm')) {
      const lower = e.key.toLowerCase();
      const allowThrough =
        (e.ctrlKey && lower === '`') || (e.ctrlKey && e.shiftKey && lower === 'p');
      if (!allowThrough) return;
    }

    const isInput =
      target &&
      (target.tagName === 'INPUT' || target.tagName === 'TEXTAREA' || target.isContentEditable);

    if (isInput && !e.ctrlKey && !e.metaKey && !e.altKey && e.key !== 'F5') {
      return;
    }

    // Handle numpad '+'/'-' zoom shortcuts in addition to CommandRegistry bindings
    if ((e.ctrlKey || e.metaKey) && (e.key === '+' || e.key === '=')) {
      e.preventDefault();
      graftStore.zoomBy(0.1);
      return;
    }
    if ((e.ctrlKey || e.metaKey) && e.key === '-') {
      e.preventDefault();
      graftStore.zoomBy(-0.1);
      return;
    }

    const scopes: CommandScope[] = ['global', 'graph', 'diff', 'staging'];
    const matched = commandRegistry.findMatch(e, scopes);
    if (matched) {
      e.preventDefault();
      commandRegistry.execute(matched.id);
    }
  }

  function handlePointerMove(e: PointerEvent) {
    if (!dragging) return;
    if (dragging === 'sidebar' && workspaceEl) {
      const rect = workspaceEl.getBoundingClientRect();
      graftStore.sidebarWidth = Math.max(180, Math.min(440, Math.round(e.clientX - rect.left)));
    } else if (dragging === 'detail' && mainPaneEl) {
      const rect = mainPaneEl.getBoundingClientRect();
      const fromBottom = rect.bottom - e.clientY;
      const ratio = fromBottom / Math.max(1, rect.height);
      graftStore.detailHeightRatio = Math.max(0.2, Math.min(0.75, ratio));
    } else if (dragging === 'drawer') {
      const fromBottom = window.innerHeight - e.clientY;
      const maxH = Math.max(300, Math.round(window.innerHeight * 0.75));
      graftStore.bottomDrawerHeight = Math.max(120, Math.min(maxH, Math.round(fromBottom)));
    }
  }

  function stopDragging() {
    if (dragging) {
      dragging = null;
      graftStore.persistSession();
    }
  }
</script>

<svelte:window
  onkeydown={handleWindowKeydown}
  onpointermove={handlePointerMove}
  onpointerup={stopDragging}
/>

<div
  class="flex h-full w-full flex-col overflow-hidden"
  style="background: var(--bg-canvas); color: var(--text-primary);"
>
  <RepoTabBar />

  {#if graftStore.activeTab}
    <RepoActionBar
      tab={graftStore.activeTab}
      onCreateBranch={() => (branchTagModal = { kind: 'create-branch' })}
      onCreateTag={() =>
        (branchTagModal = {
          kind: 'create-tag',
          target: graftStore.activeTab?.selectedHash ?? null,
        })}
    />
    <OperationBanner tab={graftStore.activeTab} />
  {/if}

  {#if graftStore.errorBanner}
    <div
      class="flex shrink-0 items-center justify-between gap-2 border-b px-3 py-1.5 text-xs"
      style="background: rgba(248, 113, 113, 0.14); border-color: var(--danger); color: var(--text-primary);"
    >
      <div class="flex items-center gap-2">
        <AlertCircle size={14} style="color: var(--danger);" class="shrink-0" />
        <span class="selectable">{graftStore.errorBanner}</span>
      </div>
      <button
        class="rounded p-0.5 hover:bg-[var(--bg-hover)]"
        onclick={() => (graftStore.errorBanner = null)}
      >
        <X size={13} />
      </button>
    </div>
  {/if}

  <!-- Main Workspace -->
  <div bind:this={workspaceEl} class="flex min-h-0 flex-1 overflow-hidden">
    {#if graftStore.activeTab}
      {@const tab = graftStore.activeTab}

      {#if graftStore.sidebarOpen}
        <RefsSidebar {tab} onOpenModal={(req) => (branchTagModal = req)} />
        <!-- svelte-ignore a11y_no_static_element_interactions -->
        <div
          class="w-1 shrink-0 cursor-col-resize transition-colors hover:bg-[var(--accent)]"
          style="background: transparent;"
          onpointerdown={() => (dragging = 'sidebar')}
        ></div>
      {/if}

      {#if tab.viewMode === 'changes'}
        <WorkingTreeView bind:this={workingTreeRef} {tab} />
      {:else}
        <div bind:this={mainPaneEl} class="flex min-h-0 min-w-0 flex-1 flex-col overflow-hidden">
          <div
            class="min-h-0 overflow-hidden"
            style="flex: {1 - graftStore.detailHeightRatio} 1 0%;"
          >
            <CommitGraph {tab} onOpenModal={(req) => (branchTagModal = req)} />
          </div>

          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="h-1 shrink-0 cursor-row-resize transition-colors hover:bg-[var(--accent)]"
            style="background: var(--border-subtle);"
            onpointerdown={() => (dragging = 'detail')}
          ></div>

          <div
            class="flex min-h-0 overflow-hidden"
            style="flex: {graftStore.detailHeightRatio} 1 0%;"
          >
            <CommitDetailPanel bind:this={detailPanelRef} {tab} />
          </div>
        </div>
      {/if}
    {:else}
      <!-- Welcome / Empty State -->
      <div class="flex flex-1 flex-col items-center justify-center p-8 text-center">
        <div
          class="mb-4 flex h-14 w-14 items-center justify-center rounded-2xl"
          style="background: var(--bg-elevated); border: 1px solid var(--border-strong);"
        >
          <GitBranch size={28} style="color: var(--accent);" />
        </div>
        <h1 class="mb-1 text-xl font-semibold tracking-tight">Graft</h1>
        <p class="mb-6 max-w-md text-xs" style="color: var(--text-secondary);">
          Fast, low-memory cross-platform Git client powered by Tauri, Rust, and your native
          <code class="font-mono">git</code> CLI.
        </p>

        <div class="mb-8 flex flex-wrap items-center justify-center gap-2.5">
          <button
            class="flex items-center gap-2 rounded-md px-4 py-2 text-xs font-semibold shadow-sm transition-opacity hover:opacity-90"
            style="background: var(--accent); color: var(--accent-contrast);"
            onclick={() => graftStore.openRepoDialog()}
          >
            <FolderOpen size={15} />
            <span>Open Local Repository</span>
          </button>

          <button
            class="flex items-center gap-2 rounded-md px-3.5 py-2 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style="background: var(--bg-surface); color: var(--text-primary); border: 1px solid var(--border-strong);"
            onclick={() => (graftStore.repoCreateModal = 'clone')}
          >
            <Download size={14} />
            <span>Clone</span>
          </button>

          <button
            class="flex items-center gap-2 rounded-md px-3.5 py-2 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
            style="background: var(--bg-surface); color: var(--text-primary); border: 1px solid var(--border-strong);"
            onclick={() => (graftStore.repoCreateModal = 'init')}
          >
            <FolderPlus size={14} />
            <span>Init New</span>
          </button>
        </div>

        {#if graftStore.recentRepos.length > 0}
          <div class="w-full max-w-lg text-left">
            <div
              class="mb-2 flex items-center gap-1.5 text-[0.72rem] font-semibold uppercase tracking-wide"
              style="color: var(--text-muted);"
            >
              <Clock size={12} />
              <span>Recent Repositories</span>
            </div>
            <div
              class="divide-y overflow-hidden rounded-lg border"
              style="background: var(--bg-surface); border-color: var(--border-subtle);"
            >
              {#each graftStore.recentRepos as repoPath (repoPath)}
                <button
                  class="flex w-full items-center justify-between px-3 py-2 text-left text-xs transition-colors hover:bg-[var(--bg-hover)]"
                  onclick={() => graftStore.openRepoPath(repoPath, true)}
                >
                  <span class="truncate font-medium" style="color: var(--text-primary);">
                    {repoPath.split(/[\\/]/).filter(Boolean).pop() ?? repoPath}
                  </span>
                  <span class="ml-3 truncate font-mono text-[0.72rem]" style="color: var(--text-muted);">
                    {repoPath}
                  </span>
                </button>
              {/each}
            </div>
          </div>
        {/if}
      </div>
    {/if}
  </div>

  <!-- Collapsible Bottom Drawer: Embedded ConPTY/PTY Terminal + Git Command Log -->
  {#if graftStore.bottomDrawerOpen}
    <!-- svelte-ignore a11y_no_static_element_interactions -->
    <div
      class="h-1 shrink-0 cursor-row-resize transition-colors hover:bg-[var(--accent)]"
      style="background: var(--border-subtle);"
      onpointerdown={() => (dragging = 'drawer')}
    ></div>
  {/if}
  <BottomDrawer tab={graftStore.activeTab} />

  <!-- Status Bar -->
  <footer
    class="flex h-6 shrink-0 items-center justify-between border-t px-3 text-[0.72rem] select-none"
    style="background: var(--bg-surface); border-color: var(--border-subtle); color: var(--text-muted);"
  >
    <div class="flex items-center gap-3">
      {#if graftStore.activeTab}
        <span style="color: var(--text-secondary);">
          {graftStore.activeTab.info.headRef
            ? `HEAD: ${graftStore.activeTab.info.headRef}`
            : graftStore.activeTab.info.isDetached
              ? `Detached @ ${graftStore.activeTab.info.headHash?.slice(0, 7) ?? ''}`
              : 'Unborn HEAD'}
        </span>
        <span class="hidden truncate sm:inline">{graftStore.activeTab.info.path}</span>
      {:else}
        <span>Ready</span>
      {/if}
    </div>
    <div class="flex items-center gap-3">
      <button
        class="hover:underline"
        title="Click to reset UI zoom (Ctrl+0, Ctrl+Scroll, Ctrl+/-)"
        onclick={() => graftStore.resetZoom()}
      >
        {Math.round(graftStore.settings.uiZoom * 100)}%
      </button>
      <span>Graft v0.1.0</span>
    </div>
  </footer>

  <!-- Toast Notification -->
  {#if graftStore.toastMessage}
    <div
      class="pointer-events-none fixed bottom-9 right-4 z-50 rounded-md px-3 py-1.5 text-xs font-medium shadow-lg"
      style="background: var(--bg-elevated); color: var(--text-primary); border: 1px solid var(--border-strong);"
    >
      {graftStore.toastMessage}
    </div>
  {/if}

  <CommandPalette />
  <SettingsModal />
  <AskpassModal />
  <CloneInitModal />
  {#if graftStore.activeTab}
    <BranchTagModal
      tab={graftStore.activeTab}
      request={branchTagModal}
      onClose={() => (branchTagModal = null)}
    />
    <InteractiveRebaseModal tab={graftStore.activeTab} />
    <StashModal tab={graftStore.activeTab} />
    <WorktreeModal tab={graftStore.activeTab} />
    <PushModal tab={graftStore.activeTab} />
    <ManageRemotesModal tab={graftStore.activeTab} />
    <FileHistoryBlameModal tab={graftStore.activeTab} />
    <ReflogModal tab={graftStore.activeTab} onOpenModal={(req) => (branchTagModal = req)} />
  {/if}
</div>
