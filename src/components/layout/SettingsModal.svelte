<script lang="ts">
  import {
    CheckCircle2,
    FolderOpen,
    Keyboard,
    Palette,
    Plus,
    RefreshCw,
    Terminal,
    Wrench,
    X,
  } from '@lucide/svelte';
  import { graftStore } from '../../lib/stores/app.svelte';
  import KeybindingsEditor from '../settings/KeybindingsEditor.svelte';

  let activeSection = $state<'appearance' | 'keybindings' | 'tools' | 'terminal'>('appearance');

  $effect(() => {
    if (graftStore.settingsOpen) {
      graftStore.refreshExternalTools();
    }
  });

  const tools = $derived(graftStore.externalTools);
</script>

{#if graftStore.settingsOpen}
  <!-- svelte-ignore a11y_click_events_have_key_events -->
  <!-- svelte-ignore a11y_no_static_element_interactions -->
  <div
    class="fixed inset-0 z-50 flex items-center justify-center"
    style="background: rgba(0, 0, 0, 0.5);"
    onclick={() => (graftStore.settingsOpen = false)}
  >
    <div
      class="flex max-h-[86vh] w-[720px] max-w-[95vw] flex-col rounded-lg shadow-2xl"
      style="background: var(--bg-surface); border: 1px solid var(--border-strong);"
      onclick={(e) => e.stopPropagation()}
    >
      <!-- Header + Tabs -->
      <div
        class="flex shrink-0 items-center justify-between border-b px-4 py-3"
        style="border-color: var(--border-subtle);"
      >
        <div class="flex flex-wrap items-center gap-1">
          <button
            class="flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-semibold"
            style="
              background: {activeSection === 'appearance' ? 'var(--bg-active)' : 'transparent'};
              color: {activeSection === 'appearance' ? 'var(--text-primary)' : 'var(--text-secondary)'};
            "
            onclick={() => (activeSection = 'appearance')}
          >
            <Palette size={13} />
            <span>Appearance</span>
          </button>
          <button
            class="flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-semibold"
            style="
              background: {activeSection === 'keybindings' ? 'var(--bg-active)' : 'transparent'};
              color: {activeSection === 'keybindings' ? 'var(--text-primary)' : 'var(--text-secondary)'};
            "
            onclick={() => (activeSection = 'keybindings')}
          >
            <Keyboard size={13} />
            <span>Keybindings</span>
          </button>
          <button
            class="flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-semibold"
            style="
              background: {activeSection === 'tools' ? 'var(--bg-active)' : 'transparent'};
              color: {activeSection === 'tools' ? 'var(--text-primary)' : 'var(--text-secondary)'};
            "
            onclick={() => (activeSection = 'tools')}
          >
            <Wrench size={13} />
            <span>External Tools</span>
          </button>
          <button
            class="flex items-center gap-1.5 rounded px-2.5 py-1 text-xs font-semibold"
            style="
              background: {activeSection === 'terminal' ? 'var(--bg-active)' : 'transparent'};
              color: {activeSection === 'terminal' ? 'var(--text-primary)' : 'var(--text-secondary)'};
            "
            onclick={() => (activeSection = 'terminal')}
          >
            <Terminal size={13} />
            <span>Terminal</span>
          </button>
        </div>

        <button
          class="rounded p-1 hover:bg-[var(--bg-hover)]"
          style="color: var(--text-secondary);"
          onclick={() => (graftStore.settingsOpen = false)}
        >
          <X size={15} />
        </button>
      </div>

      <!-- Body -->
      <div class="min-h-0 flex-1 space-y-4 overflow-y-auto p-4 text-xs">
        {#if activeSection === 'appearance'}
          <!-- Visual Theme Swatches -->
          <div>
            <div class="mb-2 flex items-center justify-between gap-2">
              <span class="font-semibold" style="color: var(--text-secondary);">Color Theme</span>
              <div class="flex items-center gap-1.5">
                <button
                  class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                  style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
                  title="Reload custom JSON themes from themes/ folder"
                  onclick={() => graftStore.reloadCustomThemes()}
                >
                  <RefreshCw size={11} />
                  <span>Reload</span>
                </button>
                <button
                  class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                  style="color: var(--accent); border: 1px solid var(--border-subtle);"
                  title="Generate a starter custom theme JSON in themes/"
                  onclick={() => graftStore.createSampleCustomTheme()}
                >
                  <Plus size={11} />
                  <span>Sample Theme</span>
                </button>
                <button
                  class="flex items-center gap-1 rounded px-2 py-0.5 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                  style="color: var(--text-secondary); border: 1px solid var(--border-subtle);"
                  title="Open custom themes folder"
                  onclick={() => graftStore.openConfigFolder('themes')}
                >
                  <FolderOpen size={11} />
                  <span>Themes Folder</span>
                </button>
              </div>
            </div>

            <div class="grid grid-cols-2 gap-2 sm:grid-cols-3">
              {#each graftStore.themes as t (t.id)}
                {@const active = !graftStore.settings.followSystemTheme && graftStore.settings.theme === t.id}
                <button
                  class="flex flex-col gap-1.5 rounded-md border p-2 text-left transition-all hover:opacity-95"
                  style="
                    background: {t.tokens['--bg-surface'] ?? 'var(--bg-canvas)'};
                    border-color: {active ? 'var(--accent)' : t.tokens['--border-strong'] ?? 'var(--border-subtle)'};
                    box-shadow: {active ? '0 0 0 1px var(--accent)' : 'none'};
                  "
                  onclick={() => graftStore.updateSettings({ theme: t.id, followSystemTheme: false })}
                >
                  <div class="flex items-center justify-between gap-1">
                    <span
                      class="truncate text-[0.72rem] font-semibold"
                      style="color: {t.tokens['--text-primary'] ?? 'var(--text-primary)'};"
                    >
                      {t.name}
                    </span>
                    <span
                      class="h-2.5 w-2.5 shrink-0 rounded-full"
                      style="background: {t.tokens['--accent'] ?? 'var(--accent)'};"
                    ></span>
                  </div>
                  <div class="flex items-center gap-1">
                    <span
                      class="h-2 flex-1 rounded-sm"
                      style="background: {t.tokens['--bg-canvas'] ?? '#000'};"
                    ></span>
                    <span
                      class="h-2 w-4 rounded-sm"
                      style="background: {t.tokens['--success'] ?? '#22c55e'};"
                    ></span>
                    <span
                      class="h-2 w-4 rounded-sm"
                      style="background: {t.tokens['--warning'] ?? '#f59e0b'};"
                    ></span>
                    <span
                      class="h-2 w-4 rounded-sm"
                      style="background: {t.tokens['--danger'] ?? '#ef4444'};"
                    ></span>
                  </div>
                </button>
              {/each}
            </div>
          </div>

          <label class="flex cursor-pointer items-center justify-between">
            <span style="color: var(--text-secondary);">Sync with OS Light / Dark theme</span>
            <input
              type="checkbox"
              checked={graftStore.settings.followSystemTheme}
              onchange={(e) =>
                graftStore.updateSettings({
                  followSystemTheme: (e.currentTarget as HTMLInputElement).checked,
                })}
            />
          </label>

          <div class="grid grid-cols-2 items-center gap-3">
            <label for="ui-zoom" style="color: var(--text-secondary);">
              High-DPI UI Scale ({Math.round(graftStore.settings.uiZoom * 100)}%) — Ctrl+Scroll / Ctrl+/-
            </label>
            <input
              id="ui-zoom"
              type="range"
              min="0.8"
              max="2.0"
              step="0.05"
              value={graftStore.settings.uiZoom}
              oninput={(e) =>
                graftStore.updateSettings({
                  uiZoom: parseFloat((e.currentTarget as HTMLInputElement).value),
                })}
            />
          </div>

          <div class="grid grid-cols-2 items-center gap-3">
            <label for="ui-font" style="color: var(--text-secondary);">
              UI Font Size ({graftStore.settings.uiFontSize}px)
            </label>
            <input
              id="ui-font"
              type="range"
              min="11"
              max="20"
              step="1"
              value={graftStore.settings.uiFontSize}
              oninput={(e) =>
                graftStore.updateSettings({
                  uiFontSize: parseInt((e.currentTarget as HTMLInputElement).value, 10),
                })}
            />
          </div>

          <div class="grid grid-cols-2 items-center gap-3">
            <label for="mono-font" style="color: var(--text-secondary);">
              Code / Diff / Terminal Font Size ({graftStore.settings.monoFontSize}px)
            </label>
            <input
              id="mono-font"
              type="range"
              min="10"
              max="22"
              step="1"
              value={graftStore.settings.monoFontSize}
              oninput={(e) =>
                graftStore.updateSettings({
                  monoFontSize: parseInt((e.currentTarget as HTMLInputElement).value, 10),
                })}
            />
          </div>

          <div class="grid grid-cols-2 items-center gap-3">
            <label for="diff-ctx" style="color: var(--text-secondary);">
              Default Diff Context Lines
            </label>
            <select
              id="diff-ctx"
              class="rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
              value={String(graftStore.settings.diffContextLines)}
              onchange={(e) =>
                graftStore.updateSettings({
                  diffContextLines: parseInt((e.currentTarget as HTMLSelectElement).value, 10),
                })}
            >
              <option value="3">3 lines</option>
              <option value="5">5 lines</option>
              <option value="10">10 lines</option>
              <option value="20">20 lines</option>
            </select>
          </div>
        {:else if activeSection === 'keybindings'}
          <KeybindingsEditor />
        {:else if activeSection === 'tools'}
          <div
            class="rounded border p-3 text-[0.72rem]"
            style="background: var(--bg-canvas); border-color: var(--border-subtle); color: var(--text-secondary);"
          >
            <div>
              Active <code class="font-mono">.gitconfig</code> diff.tool:
              <strong style="color: var(--text-primary);">
                {tools?.gitDiffTool ?? '(not set)'}
              </strong>
            </div>
            <div class="mt-1">
              Active <code class="font-mono">.gitconfig</code> merge.tool:
              <strong style="color: var(--text-primary);">
                {tools?.gitMergeTool ?? '(not set)'}
              </strong>
            </div>
          </div>

          <div class="space-y-2">
            <div class="grid grid-cols-2 items-center gap-3">
              <label for="ext-diff-tool" style="color: var(--text-secondary);">
                External Diff Tool
              </label>
              <div class="flex gap-1.5">
                <select
                  id="ext-diff-tool"
                  class="min-w-0 flex-1 rounded px-2 py-1.5 outline-none"
                  style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
                  value={graftStore.settings.externalDiffTool ?? ''}
                  onchange={(e) => {
                    const v = (e.currentTarget as HTMLSelectElement).value;
                    graftStore.updateSettings({ externalDiffTool: v || null });
                  }}
                >
                  <option value="">Use .gitconfig default</option>
                  {#each tools?.presets ?? [] as p (p.id)}
                    <option value={p.id}>
                      {p.name}{p.detectedPath ? ' (detected)' : ''}
                    </option>
                  {/each}
                  <option value="custom">Custom command…</option>
                </select>
                {#if graftStore.settings.externalDiffTool && graftStore.settings.externalDiffTool !== 'custom'}
                  <button
                    class="shrink-0 rounded px-2 py-1 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                    style="border: 1px solid var(--border-strong); color: var(--accent);"
                    title="Write selected tool to ~/.gitconfig"
                    onclick={() =>
                      graftStore.settings.externalDiffTool &&
                      graftStore.writeGitToolConfig(
                        true,
                        'diff',
                        graftStore.settings.externalDiffTool,
                      )}
                  >
                    Write to .gitconfig
                  </button>
                {/if}
              </div>
            </div>

            {#if graftStore.settings.externalDiffTool === 'custom'}
              <input
                value={graftStore.settings.customDiffCommand ?? ''}
                placeholder='e.g. code --wait --diff "$LOCAL" "$REMOTE"'
                class="w-full rounded px-2.5 py-1.5 font-mono text-[0.72rem] outline-none"
                style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
                onchange={(e) =>
                  graftStore.updateSettings({
                    customDiffCommand: (e.currentTarget as HTMLInputElement).value || null,
                  })}
              />
            {/if}
          </div>

          <div class="space-y-2">
            <div class="grid grid-cols-2 items-center gap-3">
              <label for="ext-merge-tool" style="color: var(--text-secondary);">
                External Merge Tool
              </label>
              <div class="flex gap-1.5">
                <select
                  id="ext-merge-tool"
                  class="min-w-0 flex-1 rounded px-2 py-1.5 outline-none"
                  style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
                  value={graftStore.settings.externalMergeTool ?? ''}
                  onchange={(e) => {
                    const v = (e.currentTarget as HTMLSelectElement).value;
                    graftStore.updateSettings({ externalMergeTool: v || null });
                  }}
                >
                  <option value="">Use .gitconfig default</option>
                  {#each tools?.presets ?? [] as p (p.id)}
                    <option value={p.id}>
                      {p.name}{p.detectedPath ? ' (detected)' : ''}
                    </option>
                  {/each}
                  <option value="custom">Custom command…</option>
                </select>
                {#if graftStore.settings.externalMergeTool && graftStore.settings.externalMergeTool !== 'custom'}
                  <button
                    class="shrink-0 rounded px-2 py-1 text-[0.72rem] hover:bg-[var(--bg-hover)]"
                    style="border: 1px solid var(--border-strong); color: var(--accent);"
                    title="Write selected tool to ~/.gitconfig"
                    onclick={() =>
                      graftStore.settings.externalMergeTool &&
                      graftStore.writeGitToolConfig(
                        true,
                        'merge',
                        graftStore.settings.externalMergeTool,
                      )}
                  >
                    Write to .gitconfig
                  </button>
                {/if}
              </div>
            </div>

            {#if graftStore.settings.externalMergeTool === 'custom'}
              <input
                value={graftStore.settings.customMergeCommand ?? ''}
                placeholder='e.g. code --wait --merge "$REMOTE" "$LOCAL" "$BASE" "$MERGED"'
                class="w-full rounded px-2.5 py-1.5 font-mono text-[0.72rem] outline-none"
                style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
                onchange={(e) =>
                  graftStore.updateSettings({
                    customMergeCommand: (e.currentTarget as HTMLInputElement).value || null,
                  })}
              />
            {/if}
          </div>

          <div>
            <div class="mb-1.5 text-[0.72rem] font-semibold uppercase" style="color: var(--text-muted);">
              Auto-Detected Tools on This Machine
            </div>
            <div class="space-y-1">
              {#each (tools?.presets ?? []).filter((p) => p.detectedPath) as p (p.id)}
                <div
                  class="flex items-center justify-between gap-2 rounded px-2.5 py-1.5 text-[0.72rem]"
                  style="background: var(--bg-canvas); border: 1px solid var(--border-subtle);"
                >
                  <span class="flex items-center gap-1.5 font-medium">
                    <CheckCircle2 size={12} style="color: var(--success);" />
                    {p.name}
                  </span>
                  <span class="truncate font-mono text-[0.65rem]" style="color: var(--text-muted);">
                    {p.detectedPath}
                  </span>
                </div>
              {:else}
                <div class="text-[0.72rem]" style="color: var(--text-muted);">
                  No preset diff/merge tools auto-detected on PATH — configure a custom command above or in ~/.gitconfig.
                </div>
              {/each}
            </div>
          </div>
        {:else}
          <div class="grid grid-cols-2 items-center gap-3">
            <label for="default-shell" style="color: var(--text-secondary);">
              Default Embedded Shell
            </label>
            <select
              id="default-shell"
              class="rounded px-2.5 py-1.5 outline-none"
              style="background: var(--bg-canvas); color: var(--text-primary); border: 1px solid var(--border-strong);"
              value={graftStore.settings.defaultShell ?? ''}
              onchange={(e) =>
                graftStore.updateSettings({
                  defaultShell: (e.currentTarget as HTMLSelectElement).value || null,
                })}
            >
              <option value="">System Auto-Detect</option>
              {#each graftStore.shells as sh (sh.id)}
                <option value={sh.id}>{sh.name}</option>
              {/each}
            </select>
          </div>

          <div
            class="rounded border p-3 text-[0.72rem]"
            style="background: var(--bg-canvas); border-color: var(--border-subtle); color: var(--text-secondary);"
          >
            Graft uses native <strong>ConPTY</strong> on Windows and native <strong>PTY</strong> on Linux with <code class="font-mono">xterm.js</code>. Shells are lazy-spawned per repository tab only when you open the terminal drawer (<code>Ctrl+`</code>) and automatically start in the repository root.
          </div>
        {/if}
      </div>

      <div
        class="flex shrink-0 items-center justify-between border-t px-4 py-2.5 text-[0.72rem]"
        style="border-color: var(--border-subtle); color: var(--text-muted);"
      >
        <span>Settings & keybindings are saved automatically to your Graft config directory.</span>
        <button
          class="rounded px-3 py-1 font-medium"
          style="background: var(--accent); color: var(--accent-contrast);"
          onclick={() => (graftStore.settingsOpen = false)}
        >
          Done
        </button>
      </div>
    </div>
  </div>
{/if}
