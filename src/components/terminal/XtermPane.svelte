<script lang="ts">
  import { onMount } from 'svelte';
  import { Terminal, type ITheme } from '@xterm/xterm';
  import { FitAddon } from '@xterm/addon-fit';
  import { WebLinksAddon } from '@xterm/addon-web-links';
  import '@xterm/xterm/css/xterm.css';
  import { api, isTauriRuntime } from '../../lib/ipc/client';
  import { graftStore, type TerminalTabDescriptor } from '../../lib/stores/app.svelte';

  let {
    repoId,
    term,
    visible,
  }: {
    repoId: string;
    term: TerminalTabDescriptor;
    visible: boolean;
  } = $props();

  let containerEl = $state<HTMLDivElement | null>(null);
  let xterm: Terminal | null = null;
  let fitAddon: FitAddon | null = null;
  let ptyIdLocal: string | null = null;
  let lastSentCols = 0;
  let lastSentRows = 0;
  let ptyResizeTimer: ReturnType<typeof setTimeout> | null = null;

  function buildXtermTheme(): ITheme {
    const style = getComputedStyle(document.documentElement);
    const get = (v: string, fallback: string) => style.getPropertyValue(v).trim() || fallback;
    const isLight = document.documentElement.dataset.themeBase === 'light';
    return {
      background: get('--bg-canvas', '#0f131a'),
      foreground: get('--text-primary', '#e5edf7'),
      cursor: get('--accent', '#38bdf8'),
      cursorAccent: get('--bg-canvas', '#0f131a'),
      selectionBackground: get('--bg-selection', 'rgba(56, 189, 248, 0.25)'),
      black: isLight ? '#1e293b' : '#1c2430',
      red: get('--danger', '#f87171'),
      green: get('--success', '#34d399'),
      yellow: get('--warning', '#fbbf24'),
      blue: get('--accent', '#38bdf8'),
      magenta: get('--info', '#c084fc'),
      cyan: '#2dd4bf',
      white: get('--text-primary', '#e5edf7'),
      brightBlack: get('--text-muted', '#6c7f99'),
      brightRed: get('--danger', '#f87171'),
      brightGreen: get('--success', '#34d399'),
      brightYellow: get('--warning', '#fbbf24'),
      brightBlue: get('--accent-strong', '#60a5fa'),
      brightMagenta: '#e879f9',
      brightCyan: '#67e8f9',
      brightWhite: '#ffffff',
    };
  }

  function schedulePtyResize(cols: number, rows: number, immediate = false) {
    if (!ptyIdLocal || !isTauriRuntime()) return;
    if (cols < 10 || rows < 3) return;
    if (cols === lastSentCols && rows === lastSentRows) return;

    const send = () => {
      if (!ptyIdLocal) return;
      if (cols === lastSentCols && rows === lastSentRows) return;
      lastSentCols = cols;
      lastSentRows = rows;
      api.ptyResize(ptyIdLocal, cols, rows).catch(() => {});
    };

    if (ptyResizeTimer) {
      clearTimeout(ptyResizeTimer);
      ptyResizeTimer = null;
    }

    if (immediate) {
      send();
    } else {
      // Wait for drag/window resize to settle so ConPTY isn't flooded with ResizePseudoConsole bursts
      ptyResizeTimer = setTimeout(send, 160);
    }
  }

  function fitTerminal(immediatePtySync = false): { cols: number; rows: number } | null {
    if (!xterm || !fitAddon || !containerEl || !visible) return null;
    if (containerEl.clientWidth < 40 || containerEl.clientHeight < 24) return null;
    try {
      const proposed = fitAddon.proposeDimensions();
      if (!proposed || isNaN(proposed.cols) || isNaN(proposed.rows)) return null;
      const cols = Math.max(20, proposed.cols);
      const rows = Math.max(4, proposed.rows);
      if (xterm.cols !== cols || xterm.rows !== rows) {
        xterm.resize(cols, rows);
      }
      schedulePtyResize(cols, rows, immediatePtySync);
      return { cols, rows };
    } catch {
      return null;
    }
  }

  // React to theme / font / zoom changes dynamically
  $effect(() => {
    void graftStore.settings.theme;
    void graftStore.settings.followSystemTheme;
    void graftStore.settings.uiZoom;
    const fontSize = graftStore.settings.monoFontSize;
    const fontFamily = graftStore.settings.monoFontFamily;
    if (xterm) {
      xterm.options.theme = buildXtermTheme();
      xterm.options.fontSize = fontSize;
      xterm.options.fontFamily = fontFamily;
      requestAnimationFrame(() => fitTerminal(false));
    }
  });

  // Refit and focus whenever this terminal tab becomes visible
  $effect(() => {
    if (visible && xterm) {
      requestAnimationFrame(() => {
        fitTerminal(true);
        xterm?.focus();
      });
    }
  });

  onMount(() => {
    if (!containerEl) return;

    const isWindows =
      graftStore.platform?.os === 'windows' ||
      (typeof navigator !== 'undefined' && navigator.userAgent.toLowerCase().includes('windows'));

    const terminal = new Terminal({
      cursorBlink: true,
      fontSize: graftStore.settings.monoFontSize,
      fontFamily: graftStore.settings.monoFontFamily,
      theme: buildXtermTheme(),
      scrollback: 10000,
      allowProposedApi: true,
      convertEol: false,
      // Critical on Windows ConPTY: preserves scrollback history across vertical resizes
      // instead of letting ConPTY overwrite rows as the viewport grows.
      windowsPty: isWindows
        ? {
            backend: 'conpty',
            buildNumber: graftStore.platform?.windowsBuild ?? 22621,
          }
        : undefined,
    });

    const fit = new FitAddon();
    terminal.loadAddon(fit);
    terminal.loadAddon(new WebLinksAddon());
    terminal.open(containerEl);

    xterm = terminal;
    fitAddon = fit;

    const encoder = new TextEncoder();
    const dataDisposable = terminal.onData((data) => {
      if (ptyIdLocal && isTauriRuntime()) {
        api.ptyWrite(ptyIdLocal, Array.from(encoder.encode(data))).catch(() => {});
      }
    });

    let rafFitId: number | null = null;
    const ro = new ResizeObserver(() => {
      if (rafFitId !== null) cancelAnimationFrame(rafFitId);
      rafFitId = requestAnimationFrame(() => {
        rafFitId = null;
        fitTerminal(false);
      });
    });
    ro.observe(containerEl);

    // Wait one layout frame so the container has its true full width/height BEFORE spawning ConPTY
    let disposed = false;
    requestAnimationFrame(() => {
      if (disposed) return;
      const dims = fitTerminal(false) ?? { cols: 120, rows: 24 };
      lastSentCols = dims.cols;
      lastSentRows = dims.rows;

      if (isTauriRuntime()) {
        api
          .ptySpawn(repoId, term.shellId, dims.cols, dims.rows, (chunk) => {
            terminal.write(new Uint8Array(chunk));
          })
          .then((info) => {
            if (disposed) {
              api.ptyKill(info.ptyId).catch(() => {});
              return;
            }
            ptyIdLocal = info.ptyId;
            term.ptyId = info.ptyId;
            term.title = info.shell.name;
            // Re-check dimensions in case container resized while spawning
            fitTerminal(true);
            terminal.focus();
          })
          .catch((err) => {
            const msg =
              err && typeof err === 'object' && 'message' in err
                ? String((err as { message: unknown }).message)
                : String(err);
            terminal.writeln(`\r\n\x1b[31mFailed to spawn shell: ${msg}\x1b[0m`);
            term.exited = true;
          });
      } else {
        terminal.writeln('Graft embedded terminal (available inside Tauri runtime).');
      }
    });

    return () => {
      disposed = true;
      if (rafFitId !== null) cancelAnimationFrame(rafFitId);
      if (ptyResizeTimer) clearTimeout(ptyResizeTimer);
      ro.disconnect();
      dataDisposable.dispose();
      terminal.dispose();
      xterm = null;
      fitAddon = null;
    };
  });
</script>

<div
  class="graft-xterm-host absolute inset-0 overflow-hidden px-2 py-1"
  style="display: {visible ? 'block' : 'none'}; background: var(--bg-canvas);"
>
  <div bind:this={containerEl} class="h-full w-full overflow-hidden"></div>
</div>
