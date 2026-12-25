import {
  api,
  isTauriRuntime,
  pickRepositoryFolder,
  type AppSettings,
  type AskpassUiRequest,
  type CommitDetail,
  type CommitFileChange,
  type ConfigPathsInfo,
  type ConflictChoice,
  type ExternalToolsStatus,
  type FileDiff,
  type GitCommandLogEntry,
  type GraphFilter,
  type KeybindingsConfig,
  type PlatformInfo,
  type RebasePlanEntry,
  type RemoteItem,
  type RepoInfo,
  type RepoRefs,
  type SessionState,
  type ShellProfile,
  type StashItem,
  type SubmoduleItem,
  type WorkingFileEntry,
  type WorkingTreeStatus,
  type WorktreeItem,
} from '../ipc/client';
import { commandRegistry } from '../commands/registry';
import {
  applyThemeToDocument,
  BUILTIN_THEMES,
  type ThemeDefinition,
} from '../../styles/themes/builtin';

export type DetailPanelTab = 'commit' | 'diff' | 'terminal' | 'log' | 'dev-log';

export interface SelectedWorkingFile {
  entry: WorkingFileEntry;
  area: 'staged' | 'unstaged';
}

export interface TerminalTabDescriptor {
  id: string;
  title: string;
  shellId: string | null;
  ptyId: string | null;
  exited: boolean;
}

export interface RepoTabState {
  info: RepoInfo;
  viewMode: 'history' | 'changes';
  refs: RepoRefs | null;
  remotes: RemoteItem[];
  stashes: StashItem[];
  worktrees: WorktreeItem[];
  submodules: SubmoduleItem[];
  workingStatus: WorkingTreeStatus | null;
  busyMessage: string | null;

  // History / Commit Graph state
  filter: GraphFilter;
  totalCommits: number;
  maxLanes: number;
  streaming: boolean;
  graphVersion: number;
  selectedSynthetic: 'worktree' | 'index' | null;
  selectedHash: string | null;
  selectedRowIndex: number | null;
  jumpToRowIndex: number | null;
  commitDetail: CommitDetail | null;
  loadingDetail: boolean;
  selectedFile: CommitFileChange | null;
  fileDiff: FileDiff | null;
  loadingDiff: boolean;

  // Working Tree / Staging state
  selectedWorkingFile: SelectedWorkingFile | null;
  workingDiff: FileDiff | null;
  loadingWorkingDiff: boolean;

  // Lazy per-repo embedded terminal sub-tabs
  terminals: TerminalTabDescriptor[];
  activeTerminalId: string | null;

  commandLog: GitCommandLogEntry[];
  devCommandLog: GitCommandLogEntry[];
}

const DEFAULT_SETTINGS: AppSettings = {
  theme: 'graft-dark',
  followSystemTheme: false,
  uiFontSize: 14,
  monoFontSize: 14,
  monoFontFamily: "'Cascadia Code', 'JetBrains Mono', 'Fira Code', Consolas, monospace",
  uiZoom: 1.0,
  diffMode: 'unified',
  diffContextLines: 3,
  ignoreWhitespace: false,
  keymapPreset: 'modern',
  showCommandLogOnError: true,
  devMode: false,
  sidebarOpen: true,
  defaultShell: null,
  externalDiffTool: null,
  externalMergeTool: null,
  customDiffCommand: null,
  customMergeCommand: null,
};

class GraftStore {
  settings = $state<AppSettings>({ ...DEFAULT_SETTINGS });
  themes = $state<ThemeDefinition[]>([...BUILTIN_THEMES]);
  tabs = $state<RepoTabState[]>([]);
  activeTabId = $state<string | null>(null);
  recentRepos = $state<string[]>([]);

  sidebarOpen = $state(true);
  sidebarWidth = $state(280);
  detailHeightRatio = $state(0.42);
  detailTab = $state<DetailPanelTab>('diff');
  private lastNonTerminalDetailTab: DetailPanelTab = 'diff';
  shells = $state<ShellProfile[]>([]);
  platform = $state<PlatformInfo | null>(null);
  externalTools = $state<ExternalToolsStatus | null>(null);
  keybindings = $state<KeybindingsConfig>({ preset: 'modern', overrides: {} });
  keybindingsVersion = $state(0);
  configPaths = $state<ConfigPathsInfo | null>(null);
  commandPaletteOpen = $state(false);
  settingsOpen = $state(false);
  repoCreateModal = $state<'clone' | 'init' | null>(null);
  askpassRequest = $state<AskpassUiRequest | null>(null);
  fileInspectorModal = $state<{
    path: string;
    rev: string | null;
    initialTab: 'history' | 'blame';
  } | null>(null);
  reflogOpen = $state(false);
  interactiveRebaseBase = $state<string | null>(null);
  stashModalOpen = $state(false);
  worktreeModalOpen = $state(false);
  remotesModalOpen = $state(false);
  pushModalOpen = $state(false);
  errorBanner = $state<string | null>(null);
  toastMessage = $state<string | null>(null);

  private unlisteners: Array<() => void> = [];
  private initialized = false;
  private mediaQuery: MediaQueryList | null = null;
  private toastTimer: ReturnType<typeof setTimeout> | null = null;
  private watcherTimers = new Map<string, ReturnType<typeof setTimeout>>();

  get activeTab(): RepoTabState | null {
    if (!this.activeTabId) return null;
    return this.tabs.find((t) => t.info.id === this.activeTabId) ?? null;
  }

  async init(): Promise<void> {
    if (this.initialized) return;
    this.initialized = true;

    if (typeof window !== 'undefined' && window.matchMedia) {
      this.mediaQuery = window.matchMedia('(prefers-color-scheme: dark)');
      this.mediaQuery.addEventListener('change', () => {
        if (this.settings.followSystemTheme) {
          this.applyActiveTheme();
        }
      });
    }

    if (!isTauriRuntime()) {
      this.applyActiveTheme();
      return;
    }

    try {
      const [
        loadedSettings,
        customThemes,
        session,
        detectedShells,
        platformInfo,
        loadedKb,
        pathsInfo,
      ] = await Promise.all([
        api.loadSettings(),
        api.loadCustomThemes(),
        api.loadSession(),
        api.listShells().catch(() => [] as ShellProfile[]),
        api.getPlatform().catch(() => null),
        api.loadKeybindings().catch(() => ({ preset: 'modern' as const, overrides: {} })),
        api.getConfigPaths().catch(() => null),
      ]);

      this.settings = { ...DEFAULT_SETTINGS, ...loadedSettings };
      this.sidebarOpen = this.settings.sidebarOpen;
      this.themes = [...BUILTIN_THEMES, ...customThemes];
      this.shells = detectedShells;
      this.platform = platformInfo;
      this.configPaths = pathsInfo;
      this.keybindings = {
        preset: loadedKb.preset === 'git-extensions' ? 'git-extensions' : 'modern',
        overrides: loadedKb.overrides ?? {},
      };
      commandRegistry.setPreset(this.keybindings.preset);
      commandRegistry.setOverrides(this.keybindings.overrides);
      this.keybindingsVersion += 1;
      this.applyActiveTheme();

      this.recentRepos = session.recentRepos ?? [];
      if (session.sidebarWidth) this.sidebarWidth = session.sidebarWidth;
      if (session.detailHeightRatio) this.detailHeightRatio = session.detailHeightRatio;

      const u1 = await api.onCommandLog((entry) => {
        if (!entry.repoId) return;
        const tab = this.tabs.find((t) => t.info.id === entry.repoId);
        if (tab) {
          tab.devCommandLog = [...tab.devCommandLog.slice(-399), entry];
          if (entry.userInitiated) {
            tab.commandLog = [...tab.commandLog.slice(-299), entry];
          }
        }
        if (!entry.success && this.settings.showCommandLogOnError) {
          if (entry.userInitiated) {
            this.detailTab = 'log';
          } else if (this.settings.devMode) {
            this.detailTab = 'dev-log';
          }
        }
      });

      const u2 = await api.onRepoChanged((ev) => {
        const tab = this.tabs.find((t) => t.info.id === ev.repoId);
        if (!tab || tab.busyMessage) return;
        // Debounce watcher refreshes per repo
        const prev = this.watcherTimers.get(ev.repoId);
        if (prev) clearTimeout(prev);
        this.watcherTimers.set(
          ev.repoId,
          setTimeout(() => {
            this.watcherTimers.delete(ev.repoId);
            this.refreshRepo(tab, { preserveSelection: true });
          }, 350),
        );
      });

      const u3 = await api.onAskpassRequest((req) => {
        this.askpassRequest = req;
      });

      const u4 = await api.onPtyExit((ev) => {
        const tab = this.tabs.find((t) => t.info.id === ev.repoId);
        if (!tab) return;
        const term = tab.terminals.find((t) => t.ptyId === ev.ptyId);
        if (term) {
          term.exited = true;
        }
      });

      this.unlisteners.push(u1, u2, u3, u4);

      // Focus-based working-tree refresh so external edits appear immediately on Alt-Tab back
      let focusTimer: ReturnType<typeof setTimeout> | null = null;
      const onFocus = () => {
        if (focusTimer) clearTimeout(focusTimer);
        focusTimer = setTimeout(() => {
          const tab = this.activeTab;
          if (tab && !tab.busyMessage) {
            this.refreshWorkingStatus(tab);
          }
        }, 250);
      };
      window.addEventListener('focus', onFocus);
      this.unlisteners.push(() => window.removeEventListener('focus', onFocus));

      for (const saved of session.openTabs ?? []) {
        try {
          await this.openRepoPath(saved.path, false);
        } catch {
          // Ignore moved/deleted folders during session restore
        }
      }

      if (session.activeTabPath) {
        const match = this.tabs.find((t) => t.info.path === session.activeTabPath);
        if (match) {
          this.activeTabId = match.info.id;
        }
      }
      await this.persistSession();
    } catch (err) {
      this.reportError(err);
    }
  }

  destroy(): void {
    this.unlisteners.forEach((fn) => fn());
    this.unlisteners = [];
  }

  notify(message: string): void {
    this.toastMessage = message;
    if (this.toastTimer) clearTimeout(this.toastTimer);
    this.toastTimer = setTimeout(() => {
      this.toastMessage = null;
    }, 2800);
  }

  applyActiveTheme(): void {
    let themeId = this.settings.theme;
    if (this.settings.followSystemTheme && this.mediaQuery) {
      themeId = this.mediaQuery.matches ? 'graft-dark' : 'graft-light';
    }
    const found = this.themes.find((t) => t.id === themeId) ?? BUILTIN_THEMES[0];
    applyThemeToDocument(found, {
      uiFontSize: this.settings.uiFontSize,
      monoFontSize: this.settings.monoFontSize,
      monoFontFamily: this.settings.monoFontFamily,
    });
    if (isTauriRuntime()) {
      api.setWebviewZoom(this.settings.uiZoom).catch(() => {});
    }
  }

  async zoomBy(delta: number): Promise<void> {
    const next = Math.round(Math.max(0.8, Math.min(2.0, this.settings.uiZoom + delta)) * 20) / 20;
    if (next !== this.settings.uiZoom) {
      await this.updateSettings({ uiZoom: next });
      this.notify(`UI Scale: ${Math.round(next * 100)}%`);
    }
  }

  async resetZoom(): Promise<void> {
    await this.updateSettings({ uiZoom: 1.0 });
    this.notify('UI Scale: 100%');
  }

  async updateSettings(patch: Partial<AppSettings>): Promise<void> {
    const prevDiffKey = `${this.settings.diffContextLines}:${this.settings.ignoreWhitespace}`;
    this.settings = { ...this.settings, ...patch };
    commandRegistry.setPreset(this.settings.keymapPreset);
    this.applyActiveTheme();
    if (isTauriRuntime()) {
      await api.saveSettings(this.settings).catch((e) => this.reportError(e));
    }
    const nextDiffKey = `${this.settings.diffContextLines}:${this.settings.ignoreWhitespace}`;
    if (prevDiffKey !== nextDiffKey && this.activeTab) {
      if (this.activeTab.viewMode === 'changes' || this.activeTab.selectedSynthetic !== null) {
        if (this.activeTab.selectedWorkingFile) {
          await this.selectWorkingFile(
            this.activeTab,
            this.activeTab.selectedWorkingFile.entry,
            this.activeTab.selectedWorkingFile.area,
          );
        }
      } else if (this.activeTab.selectedFile) {
        await this.selectFile(this.activeTab, this.activeTab.selectedFile);
      }
    }
  }

  async openRepoDialog(): Promise<void> {
    const selected = await pickRepositoryFolder();
    if (selected) {
      await this.openRepoPath(selected, true);
    }
  }

  async openRepoPath(path: string, activate = true): Promise<void> {
    this.errorBanner = null;
    try {
      const info = await api.openRepository(path);
      const existing = this.tabs.find((t) => t.info.id === info.id);
      if (existing) {
        existing.info = info;
        if (activate) this.activeTabId = existing.info.id;
        await this.refreshRepo(existing);
        return;
      }

      const tab: RepoTabState = $state({
        info,
        viewMode: 'history',
        refs: null,
        remotes: [],
        stashes: [],
        worktrees: [],
        submodules: [],
        workingStatus: null,
        busyMessage: null,
        filter: {},
        totalCommits: 0,
        maxLanes: 1,
        streaming: false,
        graphVersion: 0,
        selectedSynthetic: null,
        selectedHash: null,
        selectedRowIndex: null,
        jumpToRowIndex: null,
        commitDetail: null,
        loadingDetail: false,
        selectedFile: null,
        fileDiff: null,
        loadingDiff: false,
        selectedWorkingFile: null,
        workingDiff: null,
        loadingWorkingDiff: false,
        terminals: [],
        activeTerminalId: null,
        commandLog: [],
        devCommandLog: [],
      });

      this.tabs = [...this.tabs, tab];
      if (activate || !this.activeTabId) {
        this.activeTabId = info.id;
      }

      this.recentRepos = [
        info.path,
        ...this.recentRepos.filter((r) => r.toLowerCase() !== info.path.toLowerCase()),
      ].slice(0, 15);

      await this.persistSession();
      const [userLogs, devLogs] = await Promise.all([
        api.getCommandLog(info.id, 'user'),
        api.getCommandLog(info.id, 'dev'),
      ]);
      tab.commandLog = userLogs;
      tab.devCommandLog = devLogs;
      await this.refreshRepo(tab);
    } catch (err) {
      this.reportError(err);
    }
  }

  async closeTab(repoId: string): Promise<void> {
    const idx = this.tabs.findIndex((t) => t.info.id === repoId);
    if (idx === -1) return;
    this.tabs = this.tabs.filter((t) => t.info.id !== repoId);
    if (this.activeTabId === repoId) {
      const next = this.tabs[Math.min(idx, this.tabs.length - 1)] ?? null;
      this.activeTabId = next?.info.id ?? null;
    }
    if (isTauriRuntime()) {
      await api.closeRepository(repoId).catch(() => {});
      await this.persistSession();
    }
  }

  async switchTab(repoId: string): Promise<void> {
    if (this.tabs.some((t) => t.info.id === repoId)) {
      this.activeTabId = repoId;
      await this.persistSession();
      const tab = this.activeTab;
      if (tab) {
        this.refreshWorkingStatus(tab);
      }
    }
  }

  async refreshWorkingStatus(tab: RepoTabState): Promise<void> {
    try {
      const status = await api.getWorkingStatus(tab.info.id);
      tab.workingStatus = status;

      // Keep selected working file diff synced if it still exists in that section
      if (tab.selectedWorkingFile) {
        const { area, entry } = tab.selectedWorkingFile;
        const pool = area === 'staged' ? status.staged : [...status.conflicted, ...status.unstaged];
        const stillThere = pool.find((f) => f.path === entry.path);
        if (stillThere) {
          await this.selectWorkingFile(tab, stillThere, area);
        } else {
          // If viewing a synthetic row in History, stay scoped to that synthetic row's pool
          if (tab.viewMode === 'history' && tab.selectedSynthetic !== null) {
            const firstInPool = pool[0] ?? null;
            if (firstInPool) {
              await this.selectWorkingFile(tab, firstInPool, area);
            } else {
              tab.selectedWorkingFile = null;
              tab.workingDiff = null;
            }
          } else {
            const fallback =
              pool[0] ??
              (area === 'staged' ? status.unstaged[0] : status.staged[0]) ??
              null;
            if (fallback) {
              const nextArea =
                pool[0] !== undefined ? area : area === 'staged' ? 'unstaged' : 'staged';
              await this.selectWorkingFile(tab, fallback, nextArea);
            } else {
              tab.selectedWorkingFile = null;
              tab.workingDiff = null;
            }
          }
        }
      } else if (tab.viewMode === 'changes') {
        const first = status.unstaged[0] ?? status.conflicted[0] ?? status.staged[0] ?? null;
        if (first) {
          const area = status.unstaged.includes(first) || status.conflicted.includes(first)
            ? 'unstaged'
            : 'staged';
          await this.selectWorkingFile(tab, first, area);
        }
      } else if (tab.selectedSynthetic !== null) {
        const area = tab.selectedSynthetic === 'index' ? 'staged' : 'unstaged';
        const pool = area === 'staged' ? status.staged : [...status.conflicted, ...status.unstaged];
        if (pool[0]) {
          await this.selectWorkingFile(tab, pool[0], area);
        }
      }
    } catch (err) {
      this.reportError(err);
    }
  }

  async refreshRepo(tab: RepoTabState, opts?: { preserveSelection?: boolean }): Promise<void> {
    try {
      const [refs, remotes, stashes, worktrees, submodules] = await Promise.all([
        api.getRepoRefs(tab.info.id),
        api.listRemotes(tab.info.id),
        api.listStashes(tab.info.id).catch(() => [] as StashItem[]),
        api.listWorktrees(tab.info.id).catch(() => [] as WorktreeItem[]),
        api.listSubmodules(tab.info.id).catch(() => [] as SubmoduleItem[]),
      ]);
      tab.refs = refs;
      tab.remotes = remotes;
      tab.stashes = stashes;
      tab.worktrees = worktrees;
      tab.submodules = submodules;
      tab.info = {
        ...tab.info,
        headRef: refs.headRef,
        headHash: refs.headHash,
        isDetached: refs.isDetached,
      };
      await Promise.all([
        this.refreshWorkingStatus(tab),
        this.streamGraph(tab, opts?.preserveSelection ?? false),
      ]);
    } catch (err) {
      this.reportError(err);
    }
  }

  async streamGraph(tab: RepoTabState, preserveSelection = false): Promise<void> {
    tab.streaming = true;
    tab.totalCommits = 0;
    tab.graphVersion += 1;

    try {
      const finalEvent = await api.startGraphStream(tab.info.id, tab.filter, (ev) => {
        tab.totalCommits = ev.totalLoaded;
        tab.maxLanes = Math.max(1, ev.maxLanes);
        tab.graphVersion += 1;
      });
      tab.totalCommits = finalEvent.totalLoaded;
      tab.maxLanes = Math.max(1, finalEvent.maxLanes);
      tab.graphVersion += 1;

      if (
        finalEvent.totalLoaded > 0 &&
        !tab.selectedSynthetic &&
        (!tab.selectedHash || !preserveSelection)
      ) {
        const firstSlice = await api.getGraphSlice(tab.info.id, 0, 1);
        if (firstSlice.rows.length > 0 && !tab.selectedHash && !tab.selectedSynthetic) {
          await this.selectCommit(tab, firstSlice.rows[0].hash, 0);
        }
      }
    } catch (err) {
      this.reportError(err);
    } finally {
      tab.streaming = false;
    }
  }

  async applyGraphFilter(tab: RepoTabState, patch: Partial<GraphFilter>): Promise<void> {
    tab.filter = { ...tab.filter, ...patch };
    tab.selectedHash = null;
    tab.selectedRowIndex = null;
    tab.commitDetail = null;
    tab.selectedFile = null;
    tab.fileDiff = null;
    await this.streamGraph(tab, false);
  }

  async jumpToCommitHash(tab: RepoTabState, hash: string): Promise<void> {
    tab.viewMode = 'history';
    try {
      const rowIdx = await api.findCommitRowIndex(tab.info.id, hash);
      if (rowIdx !== null) {
        tab.jumpToRowIndex = rowIdx;
        await this.selectCommit(tab, hash, rowIdx);
      }
    } catch (err) {
      this.reportError(err);
    }
  }

  async selectSynthetic(tab: RepoTabState, kind: 'worktree' | 'index'): Promise<void> {
    tab.selectedSynthetic = kind;
    tab.selectedHash = null;
    tab.selectedRowIndex = null;
    const area = kind === 'index' ? 'staged' : 'unstaged';
    const status = tab.workingStatus;
    const pool =
      area === 'staged'
        ? status?.staged ?? []
        : [...(status?.conflicted ?? []), ...(status?.unstaged ?? [])];

    if (pool.length > 0) {
      await this.selectWorkingFile(tab, pool[0], area);
    } else {
      tab.selectedWorkingFile = null;
      tab.workingDiff = null;
    }
  }

  async selectCommit(tab: RepoTabState, hash: string, rowIndex: number): Promise<void> {
    tab.selectedSynthetic = null;
    tab.selectedHash = hash;
    tab.selectedRowIndex = rowIndex;
    tab.loadingDetail = true;
    tab.selectedFile = null;
    tab.fileDiff = null;

    try {
      const detail = await api.getCommitDetail(tab.info.id, hash);
      if (tab.selectedHash !== hash) return;
      tab.commitDetail = detail;
      if (detail.files.length > 0) {
        await this.selectFile(tab, detail.files[0]);
      }
    } catch (err) {
      this.reportError(err);
    } finally {
      if (tab.selectedHash === hash) {
        tab.loadingDetail = false;
      }
    }
  }

  async selectFile(tab: RepoTabState, file: CommitFileChange): Promise<void> {
    if (!tab.selectedHash) return;
    const hash = tab.selectedHash;
    tab.selectedFile = file;
    tab.loadingDiff = true;

    try {
      const diff = await api.getCommitFileDiff(
        tab.info.id,
        hash,
        file.path,
        file.oldPath,
        this.settings.diffContextLines,
        this.settings.ignoreWhitespace,
      );
      if (tab.selectedHash !== hash || tab.selectedFile?.path !== file.path) return;
      tab.fileDiff = diff;
    } catch (err) {
      this.reportError(err);
    } finally {
      if (tab.selectedHash === hash && tab.selectedFile?.path === file.path) {
        tab.loadingDiff = false;
      }
    }
  }

  async selectWorkingFile(
    tab: RepoTabState,
    entry: WorkingFileEntry,
    area: 'staged' | 'unstaged',
  ): Promise<void> {
    tab.selectedWorkingFile = { entry, area };
    tab.loadingWorkingDiff = true;
    try {
      const diff = await api.getWorkingFileDiff(
        tab.info.id,
        entry.path,
        entry.oldPath,
        area === 'staged',
        entry.untracked,
        this.settings.diffContextLines,
        this.settings.ignoreWhitespace,
      );
      if (
        tab.selectedWorkingFile?.entry.path !== entry.path ||
        tab.selectedWorkingFile?.area !== area
      ) {
        return;
      }
      tab.workingDiff = diff;
    } catch (err) {
      this.reportError(err);
    } finally {
      if (
        tab.selectedWorkingFile?.entry.path === entry.path &&
        tab.selectedWorkingFile?.area === area
      ) {
        tab.loadingWorkingDiff = false;
      }
    }
  }

  // ---- Write / Staging / Branch / Remote Actions ----

  private async runWithBusy<T>(
    tab: RepoTabState,
    label: string,
    fn: () => Promise<T>,
  ): Promise<T | undefined> {
    this.errorBanner = null;
    tab.busyMessage = label;
    try {
      return await fn();
    } catch (err) {
      this.reportError(err);
      return undefined;
    } finally {
      tab.busyMessage = null;
    }
  }

  async stageFiles(tab: RepoTabState, paths: string[]): Promise<void> {
    await this.runWithBusy(tab, 'Staging files…', async () => {
      await api.stageFiles(tab.info.id, paths);
      await this.refreshWorkingStatus(tab);
    });
  }

  async stageAll(tab: RepoTabState): Promise<void> {
    await this.runWithBusy(tab, 'Staging all changes…', async () => {
      await api.stageAll(tab.info.id);
      await this.refreshWorkingStatus(tab);
    });
  }

  async unstageFiles(tab: RepoTabState, paths: string[]): Promise<void> {
    await this.runWithBusy(tab, 'Unstaging files…', async () => {
      await api.unstageFiles(tab.info.id, paths);
      await this.refreshWorkingStatus(tab);
    });
  }

  async unstageAll(tab: RepoTabState): Promise<void> {
    await this.runWithBusy(tab, 'Unstaging all changes…', async () => {
      await api.unstageAll(tab.info.id);
      await this.refreshWorkingStatus(tab);
    });
  }

  async discardFiles(
    tab: RepoTabState,
    trackedPaths: string[],
    untrackedPaths: string[],
  ): Promise<void> {
    await this.runWithBusy(tab, 'Discarding changes…', async () => {
      await api.discardFiles(tab.info.id, trackedPaths, untrackedPaths);
      await this.refreshWorkingStatus(tab);
      this.notify('Discarded working tree changes');
    });
  }

  async applyHunkOrLines(
    tab: RepoTabState,
    hunkIndex: number,
    lineIndices: number[] | null,
    action: 'stage' | 'unstage' | 'discard',
  ): Promise<void> {
    const sel = tab.selectedWorkingFile;
    if (!sel) return;
    await this.runWithBusy(tab, `${action === 'stage' ? 'Staging' : action === 'unstage' ? 'Unstaging' : 'Discarding'}…`, async () => {
      await api.applyHunkOrLines(
        tab.info.id,
        sel.entry.path,
        sel.entry.oldPath,
        hunkIndex,
        lineIndices,
        this.settings.diffContextLines,
        action,
      );
      await this.refreshWorkingStatus(tab);
    });
  }

  async commit(
    tab: RepoTabState,
    message: string,
    amend: boolean,
    signOff: boolean,
    gpgSign: boolean,
  ): Promise<boolean> {
    const ok = await this.runWithBusy(tab, amend ? 'Amending commit…' : 'Creating commit…', async () => {
      await api.createCommit(tab.info.id, message, amend, signOff, gpgSign);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(amend ? 'Commit amended' : 'Commit created');
      return true;
    });
    return ok === true;
  }

  async checkoutRef(
    tab: RepoTabState,
    target: string,
    createLocalName: string | null = null,
  ): Promise<void> {
    await this.runWithBusy(tab, `Checking out ${createLocalName ?? target}…`, async () => {
      await api.checkoutRef(tab.info.id, target, createLocalName);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(`Checked out ${createLocalName ?? target}`);
    });
  }

  async createBranch(
    tab: RepoTabState,
    name: string,
    startPoint: string | null = null,
    checkout = true,
  ): Promise<void> {
    await this.runWithBusy(tab, `Creating branch ${name}…`, async () => {
      await api.createBranch(tab.info.id, name, startPoint, checkout);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Branch '${name}' created`);
    });
  }

  async renameBranch(tab: RepoTabState, oldName: string, newName: string): Promise<void> {
    await this.runWithBusy(tab, `Renaming ${oldName}…`, async () => {
      await api.renameBranch(tab.info.id, oldName, newName);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Renamed '${oldName}' → '${newName}'`);
    });
  }

  async deleteBranch(tab: RepoTabState, name: string, force = false): Promise<void> {
    await this.runWithBusy(tab, `Deleting branch ${name}…`, async () => {
      await api.deleteBranch(tab.info.id, name, force);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Deleted branch '${name}'`);
    });
  }

  async mergeBranch(tab: RepoTabState, branchName: string, noFf = false): Promise<void> {
    await this.runWithBusy(tab, `Merging ${branchName}…`, async () => {
      await api.mergeBranch(tab.info.id, branchName, noFf);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(`Merged '${branchName}'`);
    });
  }

  async createTag(
    tab: RepoTabState,
    name: string,
    target: string | null = null,
    message: string | null = null,
  ): Promise<void> {
    await this.runWithBusy(tab, `Creating tag ${name}…`, async () => {
      await api.createTag(tab.info.id, name, target, message);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Tag '${name}' created`);
    });
  }

  async deleteTag(tab: RepoTabState, name: string): Promise<void> {
    await this.runWithBusy(tab, `Deleting tag ${name}…`, async () => {
      await api.deleteTag(tab.info.id, name);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Deleted tag '${name}'`);
    });
  }

  async fetch(tab: RepoTabState, remote: string | null = null, prune = true): Promise<void> {
    await this.runWithBusy(tab, 'Fetching remotes…', async () => {
      await api.fetchRemote(tab.info.id, remote, prune);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify('Fetch completed');
    });
  }

  async addRemote(
    tab: RepoTabState,
    name: string,
    url: string,
    pushUrl: string | null = null,
    fetchAfter = true,
  ): Promise<boolean> {
    const ok = await this.runWithBusy(
      tab,
      fetchAfter ? `Adding & fetching remote '${name}'…` : `Adding remote '${name}'…`,
      async () => {
        await api.addRemote(tab.info.id, name, url, pushUrl, fetchAfter);
        await this.refreshRepo(tab, { preserveSelection: true });
        this.notify(`Added remote '${name}'`);
        return true;
      },
    );
    return ok === true;
  }

  async updateRemote(
    tab: RepoTabState,
    oldName: string,
    newName: string,
    url: string,
    pushUrl: string | null = null,
  ): Promise<boolean> {
    const ok = await this.runWithBusy(tab, `Saving remote '${newName}'…`, async () => {
      await api.updateRemote(tab.info.id, oldName, newName, url, pushUrl);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Updated remote '${newName}'`);
      return true;
    });
    return ok === true;
  }

  async removeRemote(tab: RepoTabState, name: string): Promise<boolean> {
    const ok = await this.runWithBusy(tab, `Removing remote '${name}'…`, async () => {
      await api.removeRemote(tab.info.id, name);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Removed remote '${name}'`);
      return true;
    });
    return ok === true;
  }

  async setBranchUpstream(
    tab: RepoTabState,
    branchName: string,
    upstream: string | null,
  ): Promise<void> {
    await this.runWithBusy(tab, 'Updating upstream tracking…', async () => {
      await api.setBranchUpstream(tab.info.id, branchName, upstream);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(
        upstream
          ? `Branch '${branchName}' now tracks '${upstream}'`
          : `Unset upstream for '${branchName}'`,
      );
    });
  }

  async pull(tab: RepoTabState, rebase = false): Promise<void> {
    await this.runWithBusy(tab, rebase ? 'Pulling (rebase)…' : 'Pulling…', async () => {
      await api.pullRemote(tab.info.id, null, null, rebase);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify('Pull completed');
    });
  }

  async push(
    tab: RepoTabState,
    opts?: {
      remote?: string | null;
      branch?: string | null;
      setUpstream?: boolean;
      forceWithLease?: boolean;
      pushTags?: boolean;
    },
  ): Promise<boolean> {
    const ok = await this.runWithBusy(tab, 'Pushing to remote…', async () => {
      await api.pushRemote(
        tab.info.id,
        opts?.remote ?? null,
        opts?.branch ?? null,
        opts?.setUpstream ?? false,
        opts?.forceWithLease ?? false,
        opts?.pushTags ?? false,
      );
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify('Push completed');
      return true;
    });
    return ok === true;
  }

  /**
   * Smart Push: if the repo has no remotes or the current branch has no upstream tracking branch yet,
   * opens the Git Extensions-style Push & Tracking Setup modal; otherwise pushes directly.
   */
  async smartPush(tab: RepoTabState): Promise<void> {
    const needsSetup =
      tab.remotes.length === 0 || !tab.workingStatus?.upstream || !tab.info.headRef;
    if (needsSetup) {
      this.pushModalOpen = true;
      return;
    }
    await this.push(tab);
  }

  async respondAskpass(value: string | null): Promise<void> {
    const req = this.askpassRequest;
    this.askpassRequest = null;
    if (req && isTauriRuntime()) {
      await api.respondAskpass(req.requestId, value).catch(() => {});
    }
  }

  // ---- Milestone 3: Embedded Terminal, External Diff/Merge Tools & Conflicts ----

  setDetailTab(targetTab: DetailPanelTab): void {
    if (this.activeTab && this.activeTab.viewMode !== 'history') {
      this.activeTab.viewMode = 'history';
    }
    if (targetTab !== 'terminal') {
      this.lastNonTerminalDetailTab = targetTab;
    }
    this.detailTab = targetTab;
    if (targetTab === 'terminal' && this.activeTab) {
      this.ensureTerminalTab(this.activeTab);
    }
  }

  toggleTerminalTab(): void {
    const tab = this.activeTab;
    if (!tab) return;
    if (tab.viewMode !== 'history' || this.detailTab !== 'terminal') {
      this.setDetailTab('terminal');
    } else {
      this.detailTab = this.lastNonTerminalDetailTab;
    }
  }

  ensureTerminalTab(tab: RepoTabState): void {
    if (tab.terminals.length === 0) {
      this.createTerminalTab(tab, this.settings.defaultShell);
    } else if (!tab.activeTerminalId) {
      tab.activeTerminalId = tab.terminals[0].id;
    }
  }

  createTerminalTab(tab: RepoTabState, shellId: string | null = null): void {
    const resolvedShell =
      this.shells.find((s) => s.id === (shellId ?? this.settings.defaultShell)) ??
      this.shells.find((s) => s.isDefault) ??
      this.shells[0];
    const id = `term-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
    const desc: TerminalTabDescriptor = $state({
      id,
      title: resolvedShell?.name ?? 'Terminal',
      shellId: resolvedShell?.id ?? shellId,
      ptyId: null,
      exited: false,
    });
    tab.terminals = [...tab.terminals, desc];
    tab.activeTerminalId = id;
  }

  async closeTerminalTab(tab: RepoTabState, termId: string): Promise<void> {
    const idx = tab.terminals.findIndex((t) => t.id === termId);
    if (idx === -1) return;
    const removed = tab.terminals[idx];
    tab.terminals = tab.terminals.filter((t) => t.id !== termId);
    if (tab.activeTerminalId === termId) {
      const next = tab.terminals[Math.min(idx, tab.terminals.length - 1)] ?? null;
      tab.activeTerminalId = next?.id ?? null;
    }
    if (removed.ptyId && isTauriRuntime()) {
      await api.ptyKill(removed.ptyId).catch(() => {});
    }
  }

  async refreshExternalTools(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      this.externalTools = await api.getExternalToolsStatus(this.activeTab?.info.id ?? null);
    } catch (err) {
      this.reportError(err);
    }
  }

  async writeGitToolConfig(
    global: boolean,
    kind: 'diff' | 'merge',
    toolId: string,
    customCmd: string | null = null,
  ): Promise<void> {
    try {
      await api.writeGitToolConfig(
        this.activeTab?.info.id ?? null,
        global,
        kind,
        toolId,
        customCmd,
      );
      await this.refreshExternalTools();
      this.notify(`Saved ${kind}.tool = ${toolId} to ${global ? '~/.gitconfig' : '.git/config'}`);
    } catch (err) {
      this.reportError(err);
    }
  }

  async launchExternalDiff(
    tab: RepoTabState,
    path: string,
    mode: 'worktree' | 'staged' | 'commit',
    commitHash: string | null = null,
  ): Promise<void> {
    try {
      await api.launchExternalDiff(tab.info.id, path, mode, commitHash);
      this.notify(`Opened external diff for ${path}`);
    } catch (err) {
      this.reportError(err);
    }
  }

  async launchExternalMerge(tab: RepoTabState, path: string): Promise<void> {
    try {
      await api.launchExternalMerge(tab.info.id, path);
      this.notify(`Opened external merge tool for ${path}`);
    } catch (err) {
      this.reportError(err);
    }
  }

  async resolveConflictWholeFile(
    tab: RepoTabState,
    path: string,
    strategy: 'ours' | 'theirs' | 'mark-resolved',
  ): Promise<void> {
    await this.runWithBusy(tab, 'Resolving conflict…', async () => {
      await api.resolveConflictWholeFile(tab.info.id, path, strategy);
      await this.refreshWorkingStatus(tab);
      this.notify(
        strategy === 'ours'
          ? `Resolved '${path}' using Ours`
          : strategy === 'theirs'
            ? `Resolved '${path}' using Theirs`
            : `Marked '${path}' resolved`,
      );
    });
  }

  async applyConflictResolutions(
    tab: RepoTabState,
    path: string,
    choices: ConflictChoice[],
    markResolved: boolean,
  ): Promise<boolean> {
    const ok = await this.runWithBusy(tab, 'Saving conflict resolution…', async () => {
      await api.applyConflictResolutions(tab.info.id, path, choices, markResolved);
      await this.refreshWorkingStatus(tab);
      this.notify(markResolved ? `Resolved and staged '${path}'` : `Saved '${path}'`);
      return true;
    });
    return ok === true;
  }

  async runOperationAction(
    tab: RepoTabState,
    kind: 'merge' | 'rebase' | 'cherry-pick' | 'revert',
    action: 'continue' | 'skip' | 'abort',
  ): Promise<void> {
    await this.runWithBusy(tab, `Running git ${kind} --${action}…`, async () => {
      await api.runOperationAction(tab.info.id, kind, action);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(`${kind} --${action} completed`);
    });
  }

  // ---- Milestone 4: Interactive Rebase, Stashes, Worktrees, Submodules, Cherry-Pick/Revert/Reset ----

  async executeInteractiveRebase(
    tab: RepoTabState,
    baseHash: string,
    entries: RebasePlanEntry[],
    autosquash: boolean,
    rebaseMerges: boolean,
  ): Promise<boolean> {
    this.errorBanner = null;
    tab.busyMessage = 'Running interactive rebase…';
    try {
      await api.executeInteractiveRebase(tab.info.id, baseHash, entries, autosquash, rebaseMerges);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify('Interactive rebase completed');
      return true;
    } catch (err) {
      // Rebase may have paused on conflicts or `edit` — refresh status so OperationBanner takes over!
      await this.refreshRepo(tab, { preserveSelection: true });
      this.reportError(err);
      return false;
    } finally {
      tab.busyMessage = null;
    }
  }

  async cherryPick(tab: RepoTabState, hash: string, noCommit = false): Promise<void> {
    await this.runWithBusy(tab, `Cherry-picking ${hash.slice(0, 7)}…`, async () => {
      await api.cherryPickCommit(tab.info.id, hash, noCommit);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(`Cherry-picked ${hash.slice(0, 7)}`);
    });
    await this.refreshWorkingStatus(tab);
  }

  async revertCommit(tab: RepoTabState, hash: string, noCommit = false): Promise<void> {
    await this.runWithBusy(tab, `Reverting ${hash.slice(0, 7)}…`, async () => {
      await api.revertCommit(tab.info.id, hash, noCommit);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(`Reverted ${hash.slice(0, 7)}`);
    });
    await this.refreshWorkingStatus(tab);
  }

  async resetToCommit(
    tab: RepoTabState,
    hash: string,
    mode: 'soft' | 'mixed' | 'hard',
  ): Promise<void> {
    await this.runWithBusy(tab, `Resetting (${mode}) to ${hash.slice(0, 7)}…`, async () => {
      await api.resetToCommit(tab.info.id, hash, mode);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(`Reset (${mode}) to ${hash.slice(0, 7)}`);
    });
  }

  async createStash(
    tab: RepoTabState,
    message: string | null,
    includeUntracked: boolean,
    keepIndex: boolean,
    paths: string[] | null = null,
  ): Promise<boolean> {
    const ok = await this.runWithBusy(tab, 'Creating stash…', async () => {
      await api.createStash(tab.info.id, message, includeUntracked, keepIndex, paths);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify('Stash created');
      return true;
    });
    return ok === true;
  }

  async applyStash(tab: RepoTabState, refName: string, pop: boolean): Promise<void> {
    await this.runWithBusy(tab, `${pop ? 'Popping' : 'Applying'} ${refName}…`, async () => {
      await api.applyStash(tab.info.id, refName, pop);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`${pop ? 'Popped' : 'Applied'} ${refName}`);
    });
  }

  async dropStash(tab: RepoTabState, refName: string): Promise<void> {
    await this.runWithBusy(tab, `Dropping ${refName}…`, async () => {
      await api.dropStash(tab.info.id, refName);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(`Dropped ${refName}`);
    });
  }

  async branchFromStash(tab: RepoTabState, branchName: string, refName: string): Promise<void> {
    await this.runWithBusy(tab, `Creating branch '${branchName}' from ${refName}…`, async () => {
      await api.branchFromStash(tab.info.id, branchName, refName);
      await this.refreshRepo(tab, { preserveSelection: false });
      this.notify(`Created branch '${branchName}' from ${refName}`);
    });
  }

  async previewStash(tab: RepoTabState, stash: StashItem): Promise<void> {
    tab.viewMode = 'history';
    tab.selectedSynthetic = null;
    tab.selectedHash = stash.hash;
    tab.selectedRowIndex = null;
    tab.loadingDetail = true;
    tab.selectedFile = null;
    tab.fileDiff = null;
    try {
      const detail = await api.getCommitDetail(tab.info.id, stash.hash);
      tab.commitDetail = detail;
      if (detail.files.length > 0) {
        await this.selectFile(tab, detail.files[0]);
      }
    } catch (err) {
      this.reportError(err);
    } finally {
      tab.loadingDetail = false;
    }
  }

  async addWorktree(
    tab: RepoTabState,
    path: string,
    branch: string,
    createNewBranch: boolean,
    startPoint: string | null = null,
  ): Promise<boolean> {
    const ok = await this.runWithBusy(tab, 'Adding worktree…', async () => {
      await api.addWorktree(tab.info.id, path, branch, createNewBranch, startPoint);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify('Worktree added');
      return true;
    });
    return ok === true;
  }

  async removeWorktree(tab: RepoTabState, path: string, force = false): Promise<void> {
    await this.runWithBusy(tab, 'Removing worktree…', async () => {
      await api.removeWorktree(tab.info.id, path, force);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify('Worktree removed');
    });
  }

  async pruneWorktrees(tab: RepoTabState): Promise<void> {
    await this.runWithBusy(tab, 'Pruning worktrees…', async () => {
      await api.pruneWorktrees(tab.info.id);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify('Pruned stale worktrees');
    });
  }

  async updateSubmodules(
    tab: RepoTabState,
    path: string | null = null,
    init = true,
    recursive = true,
  ): Promise<void> {
    await this.runWithBusy(tab, 'Updating submodules…', async () => {
      await api.submoduleUpdate(tab.info.id, path, init, recursive);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify(path ? `Updated submodule '${path}'` : 'Updated all submodules');
    });
  }

  async syncSubmodules(tab: RepoTabState, path: string | null = null): Promise<void> {
    await this.runWithBusy(tab, 'Syncing submodules…', async () => {
      await api.submoduleSync(tab.info.id, path, true);
      await this.refreshRepo(tab, { preserveSelection: true });
      this.notify('Synced submodule URLs');
    });
  }

  openFileInspector(path: string, initialTab: 'history' | 'blame', rev: string | null = null): void {
    this.fileInspectorModal = { path, rev, initialTab };
  }

  // ---- Milestone 5: Keybindings Persistence & Custom Themes ----

  async setKeymapPreset(preset: 'modern' | 'git-extensions'): Promise<void> {
    this.keybindings = { ...this.keybindings, preset };
    this.settings = { ...this.settings, keymapPreset: preset };
    commandRegistry.setPreset(preset);
    this.keybindingsVersion += 1;
    if (isTauriRuntime()) {
      await Promise.all([
        api.saveKeybindings(this.keybindings),
        api.saveSettings(this.settings),
      ]).catch((e) => this.reportError(e));
    }
    this.notify(`Keymap preset: ${preset === 'git-extensions' ? 'Git Extensions Classic' : 'Modern Default'}`);
  }

  async setKeybindingOverride(commandId: string, binding: string | null): Promise<void> {
    const next = { ...this.keybindings.overrides };
    if (!binding || !binding.trim()) {
      delete next[commandId];
    } else {
      next[commandId] = binding;
    }
    this.keybindings = { ...this.keybindings, overrides: next };
    commandRegistry.setOverrides(next);
    this.keybindingsVersion += 1;
    if (isTauriRuntime()) {
      await api.saveKeybindings(this.keybindings).catch((e) => this.reportError(e));
    }
  }

  async resetAllKeybindings(): Promise<void> {
    this.keybindings = { ...this.keybindings, overrides: {} };
    commandRegistry.setOverrides({});
    this.keybindingsVersion += 1;
    if (isTauriRuntime()) {
      await api.saveKeybindings(this.keybindings).catch((e) => this.reportError(e));
    }
    this.notify('Reset all custom keybinding overrides');
  }

  async reloadCustomThemes(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      const custom = await api.loadCustomThemes();
      this.themes = [...BUILTIN_THEMES, ...custom];
      this.applyActiveTheme();
      this.notify(`Loaded ${custom.length} custom theme${custom.length === 1 ? '' : 's'}`);
    } catch (err) {
      this.reportError(err);
    }
  }

  async createSampleCustomTheme(): Promise<void> {
    if (!isTauriRuntime()) return;
    try {
      await api.exportSampleTheme();
      await this.reloadCustomThemes();
      await this.updateSettings({ theme: 'custom-emerald', followSystemTheme: false });
      this.notify('Created & activated sample custom theme (custom-emerald.json)');
    } catch (err) {
      this.reportError(err);
    }
  }

  async openConfigFolder(kind: 'config' | 'themes'): Promise<void> {
    if (!isTauriRuntime() || !this.configPaths) return;
    const path = kind === 'themes' ? this.configPaths.themesDir : this.configPaths.configDir;
    await api.openPathInOs(path).catch((e) => this.reportError(e));
  }

  async expandContext(
    tab: RepoTabState,
    hunkIndex: number,
    startLine: number,
    endLine: number,
    oldLineOffset: number,
  ): Promise<void> {
    if (!tab.selectedHash || !tab.fileDiff) return;
    try {
      const extraLines = await api.getExpandedDiffContext(
        tab.info.id,
        tab.selectedHash,
        tab.fileDiff.path,
        startLine,
        endLine,
        oldLineOffset,
      );
      if (extraLines.length === 0) return;

      const nextHunks = tab.fileDiff.hunks.map((h, i) => {
        if (i !== hunkIndex) return h;
        const added = extraLines.length;
        return {
          ...h,
          oldStart: Math.max(1, h.oldStart - added),
          oldCount: h.oldCount + added,
          newStart: startLine,
          newCount: h.newCount + added,
          lines: [...extraLines, ...h.lines],
        };
      });

      tab.fileDiff = {
        ...tab.fileDiff,
        hunks: nextHunks,
      };
    } catch (err) {
      this.reportError(err);
    }
  }

  async setSidebarOpen(open: boolean): Promise<void> {
    this.sidebarOpen = open;
    await this.updateSettings({ sidebarOpen: open });
  }

  async toggleSidebar(): Promise<void> {
    await this.setSidebarOpen(!this.sidebarOpen);
  }

  async toggleDevMode(): Promise<void> {
    const next = !this.settings.devMode;
    await this.updateSettings({ devMode: next });
    if (!next && this.detailTab === 'dev-log') {
      this.detailTab = 'diff';
    }
    this.notify(
      next
        ? 'Developer Mode enabled — Dev Git Log tab is now visible'
        : 'Developer Mode disabled',
    );
  }

  async openDevCommandLog(): Promise<void> {
    if (!this.settings.devMode) {
      await this.updateSettings({ devMode: true });
    }
    this.setDetailTab('dev-log');
  }

  async clearActiveCommandLog(scope: 'user' | 'dev' = 'user'): Promise<void> {
    const tab = this.activeTab;
    if (!tab) return;
    if (scope === 'dev') {
      tab.devCommandLog = [];
    } else {
      tab.commandLog = [];
    }
    if (isTauriRuntime()) {
      await api.clearCommandLog(tab.info.id, scope).catch(() => {});
    }
  }

  async persistSession(): Promise<void> {
    if (!isTauriRuntime()) return;
    const session: SessionState = {
      openTabs: this.tabs.map((t) => ({ path: t.info.path, name: t.info.name })),
      activeTabPath: this.activeTab?.info.path ?? null,
      recentRepos: this.recentRepos,
      sidebarWidth: this.sidebarWidth,
      detailHeightRatio: this.detailHeightRatio,
    };
    await api.saveSession(session).catch(() => {});
  }

  reportError(err: unknown): void {
    if (err && typeof err === 'object' && 'message' in err) {
      this.errorBanner = String((err as { message: unknown }).message);
    } else {
      this.errorBanner = String(err);
    }
  }
}

export const graftStore = new GraftStore();
