<script lang="ts">
  import {
    FolderOpen,
    GitBranch,
    Plus,
    RefreshCw,
    Search,
    Settings,
    Terminal,
    X,
    PanelLeft,
  } from '@lucide/svelte';
  import { graftStore } from '../../lib/stores/app.svelte';
</script>

<header
  class="flex h-9 shrink-0 items-center justify-between border-b px-2 select-none"
  style="background: var(--bg-surface); border-color: var(--border-subtle);"
>
  <div class="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto">
    <button
      class="flex h-7 w-7 shrink-0 items-center justify-center rounded transition-colors hover:bg-[var(--bg-hover)]"
      style="color: {graftStore.sidebarOpen ? 'var(--accent)' : 'var(--text-secondary)'};"
      title="Toggle Sidebar (Ctrl+B)"
      onclick={() => (graftStore.sidebarOpen = !graftStore.sidebarOpen)}
    >
      <PanelLeft size={15} />
    </button>

    <div class="mx-1 h-4 w-px shrink-0" style="background: var(--border-subtle);"></div>

    {#each graftStore.tabs as tab (tab.info.id)}
      {@const active = tab.info.id === graftStore.activeTabId}
      <div
        role="tab"
        tabindex="0"
        aria-selected={active}
        class="group flex h-7 max-w-[220px] shrink-0 cursor-pointer items-center gap-1.5 rounded px-2.5 text-xs transition-colors"
        style="
          background: {active ? 'var(--bg-elevated)' : 'transparent'};
          color: {active ? 'var(--text-primary)' : 'var(--text-secondary)'};
          border: 1px solid {active ? 'var(--border-strong)' : 'transparent'};
        "
        onclick={() => graftStore.switchTab(tab.info.id)}
        onkeydown={(e) => {
          if (e.key === 'Enter' || e.key === ' ') graftStore.switchTab(tab.info.id);
        }}
        title={tab.info.path}
      >
        <GitBranch size={13} style="color: {active ? 'var(--accent)' : 'var(--text-muted)'};" />
        <span class="truncate font-medium">{tab.info.name}</span>
        {#if tab.info.headRef}
          <span
            class="max-w-[78px] truncate rounded px-1 py-0.5 text-[0.65rem]"
            style="background: var(--bg-canvas); color: var(--text-muted);"
          >
            {tab.info.headRef}
          </span>
        {/if}
        <button
          class="ml-0.5 rounded p-0.5 opacity-60 transition-opacity hover:bg-[var(--bg-hover)] hover:opacity-100"
          title="Close Repository Tab (Ctrl+W)"
          onclick={(e) => {
            e.stopPropagation();
            graftStore.closeTab(tab.info.id);
          }}
        >
          <X size={12} />
        </button>
      </div>
    {/each}

    <button
      class="flex h-7 shrink-0 items-center gap-1 rounded px-2 text-xs transition-colors hover:bg-[var(--bg-hover)]"
      style="color: var(--text-secondary);"
      title="Open Git Repository (Ctrl+O)"
      onclick={() => graftStore.openRepoDialog()}
    >
      <Plus size={14} />
      {#if graftStore.tabs.length === 0}
        <span>Open Repository</span>
      {/if}
    </button>
  </div>

  <div class="ml-2 flex shrink-0 items-center gap-1">
    {#if graftStore.activeTab}
      <button
        class="flex h-7 items-center gap-1 rounded px-2 text-xs transition-colors hover:bg-[var(--bg-hover)]"
        style="color: var(--text-secondary);"
        title="Refresh Repository (F5)"
        onclick={() => graftStore.activeTab && graftStore.refreshRepo(graftStore.activeTab)}
      >
        <RefreshCw size={13} class={graftStore.activeTab.streaming ? 'animate-spin' : ''} />
        <span class="hidden sm:inline">Refresh</span>
      </button>
    {/if}

    <button
      class="flex h-7 items-center gap-1.5 rounded px-2 text-xs transition-colors hover:bg-[var(--bg-hover)]"
      style="color: var(--text-secondary); background: var(--bg-canvas); border: 1px solid var(--border-subtle);"
      title="Command Palette (Ctrl+Shift+P)"
      onclick={() => (graftStore.commandPaletteOpen = true)}
    >
      <Search size={12} />
      <span class="hidden md:inline">Commands</span>
      <kbd class="text-[0.65rem]" style="color: var(--text-muted);">Ctrl+Shift+P</kbd>
    </button>

    {#if graftStore.activeTab}
      <button
        class="flex h-7 w-7 items-center justify-center rounded transition-colors hover:bg-[var(--bg-hover)]"
        style="color: {graftStore.activeTab.viewMode === 'history' && graftStore.detailTab === 'terminal' ? 'var(--accent)' : 'var(--text-secondary)'};"
        title="Toggle Embedded Terminal Tab (Ctrl+`)"
        onclick={() => graftStore.toggleTerminalTab()}
      >
        <Terminal size={14} />
      </button>
    {/if}

    <button
      class="flex h-7 w-7 items-center justify-center rounded transition-colors hover:bg-[var(--bg-hover)]"
      style="color: var(--text-secondary);"
      title="Open Repository Folder"
      onclick={() => graftStore.openRepoDialog()}
    >
      <FolderOpen size={14} />
    </button>

    <button
      class="flex h-7 w-7 items-center justify-center rounded transition-colors hover:bg-[var(--bg-hover)]"
      style="color: var(--text-secondary);"
      title="Settings & Appearance (Ctrl+,)"
      onclick={() => (graftStore.settingsOpen = true)}
    >
      <Settings size={14} />
    </button>
  </div>
</header>
