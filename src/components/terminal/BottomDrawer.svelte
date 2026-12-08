<script lang="ts">
  import { ChevronDown, Plus, ScrollText, Terminal, Trash2, X } from '@lucide/svelte';
  import { graftStore, type RepoTabState } from '../../lib/stores/app.svelte';
  import GitCommandLog from './GitCommandLog.svelte';
  import XtermPane from './XtermPane.svelte';

  let { tab }: { tab: RepoTabState | null } = $props();

  let shellMenuOpen = $state(false);

  // Lazy-spawn a default terminal tab only when user opens the Terminal tab for a repo
  $effect(() => {
    if (
      graftStore.bottomDrawerOpen &&
      graftStore.bottomDrawerTab === 'terminal' &&
      tab &&
      tab.terminals.length === 0
    ) {
      graftStore.ensureTerminalTab(tab);
    }
  });
</script>

<svelte:window onclick={() => (shellMenuOpen = false)} />

<section
  class="flex shrink-0 flex-col border-t"
  style="
    height: {graftStore.bottomDrawerHeight}px;
    background: var(--bg-surface);
    border-color: var(--border-strong);
    display: {graftStore.bottomDrawerOpen ? 'flex' : 'none'};
  "
>
  <!-- Drawer Header -->
  <div
    class="flex h-8 shrink-0 items-center justify-between gap-2 border-b px-2 text-xs select-none"
    style="background: var(--bg-elevated); border-color: var(--border-subtle);"
  >
    <div class="flex min-w-0 items-center gap-1">
      <button
        class="flex items-center gap-1.5 rounded px-2 py-1 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
        style="
          background: {graftStore.bottomDrawerTab === 'terminal' ? 'var(--bg-active)' : 'transparent'};
          color: {graftStore.bottomDrawerTab === 'terminal' ? 'var(--accent)' : 'var(--text-secondary)'};
        "
        onclick={() => {
          graftStore.bottomDrawerTab = 'terminal';
          if (tab) graftStore.ensureTerminalTab(tab);
        }}
      >
        <Terminal size={13} />
        <span>Terminal</span>
      </button>

      <button
        class="flex items-center gap-1.5 rounded px-2 py-1 text-xs font-medium transition-colors hover:bg-[var(--bg-hover)]"
        style="
          background: {graftStore.bottomDrawerTab === 'log' ? 'var(--bg-active)' : 'transparent'};
          color: {graftStore.bottomDrawerTab === 'log' ? 'var(--accent)' : 'var(--text-secondary)'};
        "
        onclick={() => (graftStore.bottomDrawerTab = 'log')}
      >
        <ScrollText size={13} />
        <span>Git Command Log</span>
        <span
          class="rounded px-1 py-0.2 text-[0.65rem]"
          style="background: var(--bg-canvas); color: var(--text-muted);"
        >
          {tab?.commandLog.length ?? 0}
        </span>
      </button>

      <!-- Per-Repo Terminal Sub-Tabs -->
      {#if graftStore.bottomDrawerTab === 'terminal' && tab}
        <div class="mx-1 h-4 w-px" style="background: var(--border-subtle);"></div>
        <div class="flex min-w-0 items-center gap-1 overflow-x-auto">
          {#each tab.terminals as term, idx (term.id)}
            {@const active = tab.activeTerminalId === term.id}
            <div
              role="tab"
              tabindex="0"
              aria-selected={active}
              class="flex h-6 shrink-0 cursor-pointer items-center gap-1.5 rounded px-2 text-[0.72rem]"
              style="
                background: {active ? 'var(--bg-canvas)' : 'transparent'};
                color: {active ? 'var(--text-primary)' : 'var(--text-secondary)'};
                border: 1px solid {active ? 'var(--border-strong)' : 'transparent'};
              "
              onclick={() => (tab.activeTerminalId = term.id)}
              onkeydown={(e) => e.key === 'Enter' && (tab.activeTerminalId = term.id)}
            >
              <span>{term.title} {tab.terminals.length > 1 ? `#${idx + 1}` : ''}</span>
              {#if term.exited}
                <span class="text-[0.65rem]" style="color: var(--warning);">(exited)</span>
              {/if}
              <button
                class="rounded p-0.5 opacity-60 hover:bg-[var(--bg-hover)] hover:opacity-100"
                title="Close terminal"
                onclick={(e) => {
                  e.stopPropagation();
                  graftStore.closeTerminalTab(tab, term.id);
                }}
              >
                <X size={11} />
              </button>
            </div>
          {/each}

          <!-- New Terminal + Shell Picker -->
          <div class="relative flex items-center">
            <button
              class="flex h-6 items-center rounded-l px-1.5 hover:bg-[var(--bg-hover)]"
              style="color: var(--text-secondary);"
              title="New Terminal"
              onclick={() => graftStore.createTerminalTab(tab)}
            >
              <Plus size={13} />
            </button>
            {#if graftStore.shells.length > 1}
              <button
                class="flex h-6 items-center rounded-r px-1 hover:bg-[var(--bg-hover)]"
                style="color: var(--text-muted);"
                title="Choose shell profile"
                onclick={(e) => {
                  e.stopPropagation();
                  shellMenuOpen = !shellMenuOpen;
                }}
              >
                <ChevronDown size={11} />
              </button>
              {#if shellMenuOpen}
                <div
                  class="absolute bottom-full left-0 z-50 mb-1 w-48 rounded-md py-1 shadow-xl"
                  style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
                >
                  {#each graftStore.shells as sh (sh.id)}
                    <button
                      class="flex w-full items-center justify-between px-3 py-1.5 text-left text-xs hover:bg-[var(--bg-hover)]"
                      onclick={() => {
                        shellMenuOpen = false;
                        graftStore.createTerminalTab(tab, sh.id);
                      }}
                    >
                      <span>{sh.name}</span>
                      {#if sh.isDefault}
                        <span class="text-[0.65rem]" style="color: var(--accent);">default</span>
                      {/if}
                    </button>
                  {/each}
                </div>
              {/if}
            {/if}
          </div>
        </div>
      {/if}
    </div>

    <div class="flex shrink-0 items-center gap-1">
      {#if graftStore.bottomDrawerTab === 'log'}
        <button
          class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => graftStore.clearActiveCommandLog()}
        >
          <Trash2 size={12} />
          <span>Clear</span>
        </button>
      {/if}
      <button
        class="rounded p-1 hover:bg-[var(--bg-hover)]"
        style="color: var(--text-secondary);"
        title="Hide Drawer (Ctrl+`)"
        onclick={() => {
          graftStore.bottomDrawerOpen = false;
          graftStore.persistSession();
        }}
      >
        <X size={13} />
      </button>
    </div>
  </div>

  <!-- Drawer Body: Keep spawned xterm instances alive per repo tab across tab switches -->
  <div class="relative min-h-0 flex-1 overflow-hidden">
    {#if graftStore.bottomDrawerTab === 'log'}
      <GitCommandLog {tab} embedded={true} />
    {:else if !tab}
      <div class="flex h-full items-center justify-center text-xs" style="color: var(--text-muted);">
        Open a repository to launch an embedded terminal in its root directory.
      </div>
    {/if}

    {#each graftStore.tabs as repoTab (repoTab.info.id)}
      {#each repoTab.terminals as term (term.id)}
        {@const showThis =
          graftStore.bottomDrawerOpen &&
          graftStore.bottomDrawerTab === 'terminal' &&
          graftStore.activeTabId === repoTab.info.id &&
          repoTab.activeTerminalId === term.id}
        <XtermPane repoId={repoTab.info.id} {term} visible={showThis} />
      {/each}
    {/each}
  </div>
</section>
