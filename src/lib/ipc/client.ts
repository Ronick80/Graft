import { invoke, Channel } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import { open } from '@tauri-apps/plugin-dialog';

export interface AppSettings {
  theme: string;
  followSystemTheme: boolean;
  uiFontSize: number;
  monoFontSize: number;
  monoFontFamily: string;
  uiZoom: number;
  diffMode: 'unified' | 'split';
  diffContextLines: number;
  ignoreWhitespace: boolean;
  keymapPreset: 'modern' | 'git-extensions';
  showCommandLogOnError: boolean;
  devMode: boolean;
  sidebarOpen: boolean;
  defaultShell: string | null;
  externalDiffTool: string | null;
  externalMergeTool: string | null;
  customDiffCommand: string | null;
  customMergeCommand: string | null;
}

export interface OpenTabState {
  path: string;
  name: string;
}

export interface SessionState {
  openTabs: OpenTabState[];
  activeTabPath: string | null;
  recentRepos: string[];
  sidebarWidth?: number;
  detailHeightRatio?: number;
  bottomDrawerOpen?: boolean;
  bottomDrawerHeight?: number;
}

export interface CustomThemeDefinition {
  id: string;
  name: string;
  base: 'dark' | 'light';
  tokens: Record<string, string>;
}

export interface KeybindingsConfig {
  preset: 'modern' | 'git-extensions';
  overrides: Record<string, string>;
}

export interface ConfigPathsInfo {
  configDir: string;
  themesDir: string;
  settingsPath: string;
  keybindingsPath: string;
}

export interface RepoInfo {
  id: string;
  path: string;
  name: string;
  headRef: string | null;
  headHash: string | null;
  isDetached: boolean;
  isBare: boolean;
}

export interface RefItem {
  fullName: string;
  shortName: string;
  kind: 'local' | 'remote' | 'tag';
  targetHash: string;
  isHead: boolean;
  upstream: string | null;
  ahead: number;
  behind: number;
  remote: string | null;
  commitTime: number;
}

export interface RepoRefs {
  headRef: string | null;
  headHash: string | null;
  isDetached: boolean;
  localBranches: RefItem[];
  remoteBranches: RefItem[];
  tags: RefItem[];
}

export interface GraphFilter {
  refName?: string | null;
  search?: string | null;
  author?: string | null;
  path?: string | null;
  maxCount?: number | null;
}

export interface GraphRefBadge {
  name: string;
  kind: 'head' | 'local' | 'remote' | 'tag';
}

export interface GraphEdge {
  fromLane: number;
  toLane: number;
  color: number;
}

export interface GraphRow {
  index: number;
  hash: string;
  shortHash: string;
  parents: string[];
  authorName: string;
  authorEmail: string;
  authorTime: number;
  subject: string;
  refs: GraphRefBadge[];
  lane: number;
  color: number;
  laneCount: number;
  topEdges: GraphEdge[];
  bottomEdges: GraphEdge[];
}

export interface GraphStreamEvent {
  totalLoaded: number;
  done: boolean;
  maxLanes: number;
}

export interface GraphSliceResponse {
  total: number;
  start: number;
  rows: GraphRow[];
}

export interface CommitFileChange {
  path: string;
  oldPath: string | null;
  status: string;
  additions: number;
  deletions: number;
  isBinary: boolean;
}

export interface CommitDetail {
  hash: string;
  parents: string[];
  authorName: string;
  authorEmail: string;
  authorTime: number;
  committerName: string;
  committerEmail: string;
  committerTime: number;
  subject: string;
  body: string;
  files: CommitFileChange[];
}

export interface TokenSpan {
  cls: string;
  text: string;
}

export interface HighlightRange {
  start: number;
  end: number;
}

export interface DiffLine {
  kind: 'context' | 'add' | 'del';
  oldLine: number | null;
  newLine: number | null;
  content: string;
  tokens: TokenSpan[];
  wordHighlights: HighlightRange[];
}

export interface DiffHunk {
  header: string;
  oldStart: number;
  oldCount: number;
  newStart: number;
  newCount: number;
  lines: DiffLine[];
}

export interface FileDiff {
  path: string;
  oldPath: string | null;
  isBinary: boolean;
  language: string;
  totalAdditions: number;
  totalDeletions: number;
  hunks: DiffHunk[];
}

export interface WorkingFileEntry {
  path: string;
  oldPath: string | null;
  indexStatus: string;
  worktreeStatus: string;
  staged: boolean;
  unstaged: boolean;
  untracked: boolean;
  conflicted: boolean;
}

export interface RepoOperationState {
  kind: 'none' | 'merge' | 'rebase' | 'cherry-pick' | 'revert';
  step: number | null;
  total: number | null;
}

export interface WorkingTreeStatus {
  branch: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  staged: WorkingFileEntry[];
  unstaged: WorkingFileEntry[];
  conflicted: WorkingFileEntry[];
  operation: RepoOperationState;
}

export interface RemoteItem {
  name: string;
  fetchUrl: string;
  pushUrl: string;
}

export interface AskpassUiRequest {
  requestId: string;
  prompt: string;
  isSecret: boolean;
}

export interface RepoChangedEvent {
  repoId: string;
  kind: string;
}

export interface ShellProfile {
  id: string;
  name: string;
  program: string;
  args: string[];
  isDefault: boolean;
}

export interface PlatformInfo {
  os: string;
  windowsBuild: number | null;
}

export interface PtySpawnInfo {
  ptyId: string;
  repoId: string;
  shell: ShellProfile;
}

export interface PtyExitEvent {
  ptyId: string;
  repoId: string;
}

export interface ExternalToolPreset {
  id: string;
  name: string;
  detectedPath: string | null;
  diffCmd: string;
  mergeCmd: string;
  supportsDiff: boolean;
  supportsMerge: boolean;
}

export interface ExternalToolsStatus {
  gitDiffTool: string | null;
  gitMergeTool: string | null;
  presets: ExternalToolPreset[];
}

export type ConflictSegment =
  | {
      kind: 'context';
      startLine: number;
      lines: string[];
    }
  | {
      kind: 'conflict';
      id: number;
      startLine: number;
      oursLabel: string;
      baseLabel: string | null;
      theirsLabel: string;
      oursLines: string[];
      baseLines: string[] | null;
      theirsLines: string[];
    };

export interface ConflictDocument {
  path: string;
  eol: string;
  trailingNewline: boolean;
  conflictCount: number;
  segments: ConflictSegment[];
}

export interface ConflictChoice {
  id: number;
  resolution: 'ours' | 'theirs' | 'both-ours-first' | 'both-theirs-first' | 'custom';
  customText?: string | null;
}

export interface RebaseCommitItem {
  hash: string;
  shortHash: string;
  subject: string;
  body: string;
  authorName: string;
  authorTime: number;
}

export interface RebasePlanEntry {
  hash: string;
  action: 'pick' | 'reword' | 'edit' | 'squash' | 'fixup' | 'drop';
  subject: string;
  newMessage?: string | null;
}

export interface StashItem {
  index: number;
  refName: string;
  hash: string;
  shortHash: string;
  timestamp: number;
  message: string;
}

export interface WorktreeItem {
  path: string;
  head: string;
  branch: string | null;
  isBare: boolean;
  isDetached: boolean;
  isLocked: boolean;
  prunable: boolean;
  isMain: boolean;
}

export interface SubmoduleItem {
  path: string;
  absPath: string;
  hash: string;
  describe: string | null;
  status: 'clean' | 'uninitialized' | 'modified' | 'conflict';
}

export interface FileHistoryEntry {
  hash: string;
  shortHash: string;
  authorName: string;
  authorEmail: string;
  authorTime: number;
  subject: string;
  filePath: string;
}

export interface BlameLine {
  lineNumber: number;
  hash: string;
  shortHash: string;
  author: string;
  authorTime: number;
  summary: string;
  isGroupStart: boolean;
  content: string;
  tokens: TokenSpan[];
}

export interface ReflogEntry {
  index: number;
  hash: string;
  shortHash: string;
  selector: string;
  message: string;
  timestamp: number;
  authorName: string;
}

export interface GitCommandLogEntry {
  id: string;
  repoId: string | null;
  args: string[];
  cwd: string;
  startedAtMs: number;
  durationMs: number;
  exitCode: number | null;
  success: boolean;
  stdoutPreview: string;
  stderrPreview: string;
  userInitiated: boolean;
}

export function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

export async function pickRepositoryFolder(title = 'Open Git Repository'): Promise<string | null> {
  if (!isTauriRuntime()) return null;
  const selected = await open({
    directory: true,
    multiple: false,
    title,
  });
  return typeof selected === 'string' ? selected : null;
}

export const api = {
  openRepository: (path: string) => invoke<RepoInfo>('open_repository', { path }),
  closeRepository: (repoId: string) => invoke<void>('close_repository', { repoId }),
  getRepoRefs: (repoId: string) => invoke<RepoRefs>('get_repo_refs', { repoId }),

  startGraphStream: (
    repoId: string,
    filter: GraphFilter,
    onProgress: (ev: GraphStreamEvent) => void,
  ) => {
    const channel = new Channel<GraphStreamEvent>();
    channel.onmessage = onProgress;
    return invoke<GraphStreamEvent>('start_graph_stream', {
      repoId,
      filter,
      onEvent: channel,
    });
  },

  getGraphSlice: (repoId: string, start: number, count: number) =>
    invoke<GraphSliceResponse>('get_graph_slice', { repoId, start, count }),

  findCommitRowIndex: (repoId: string, hash: string) =>
    invoke<number | null>('find_commit_row_index', { repoId, hash }),

  getCommitDetail: (repoId: string, hash: string) =>
    invoke<CommitDetail>('get_commit_detail', { repoId, hash }),

  getCommitFileDiff: (
    repoId: string,
    hash: string,
    path: string,
    oldPath: string | null,
    contextLines: number,
    ignoreWhitespace: boolean,
  ) =>
    invoke<FileDiff>('get_commit_file_diff', {
      repoId,
      hash,
      path,
      oldPath,
      contextLines,
      ignoreWhitespace,
    }),

  getExpandedDiffContext: (
    repoId: string,
    rev: string,
    path: string,
    startLine: number,
    endLine: number,
    oldLineOffset: number,
  ) =>
    invoke<DiffLine[]>('get_expanded_diff_context', {
      repoId,
      rev,
      path,
      startLine,
      endLine,
      oldLineOffset,
    }),

  // Milestone 2: Working tree, staging, commit, branch/tag/remote, clone/init, askpass
  getWorkingStatus: (repoId: string) => invoke<WorkingTreeStatus>('get_working_status', { repoId }),

  getWorkingFileDiff: (
    repoId: string,
    path: string,
    oldPath: string | null,
    staged: boolean,
    untracked: boolean,
    contextLines: number,
    ignoreWhitespace: boolean,
  ) =>
    invoke<FileDiff>('get_working_file_diff', {
      repoId,
      path,
      oldPath,
      staged,
      untracked,
      contextLines,
      ignoreWhitespace,
    }),

  stageFiles: (repoId: string, paths: string[]) => invoke<void>('stage_files', { repoId, paths }),
  stageAll: (repoId: string) => invoke<void>('stage_all', { repoId }),
  unstageFiles: (repoId: string, paths: string[]) =>
    invoke<void>('unstage_files', { repoId, paths }),
  unstageAll: (repoId: string) => invoke<void>('unstage_all', { repoId }),
  discardFiles: (repoId: string, trackedPaths: string[], untrackedPaths: string[]) =>
    invoke<void>('discard_files', { repoId, trackedPaths, untrackedPaths }),

  applyHunkOrLines: (
    repoId: string,
    path: string,
    oldPath: string | null,
    hunkIndex: number,
    lineIndices: number[] | null,
    contextLines: number,
    action: 'stage' | 'unstage' | 'discard',
  ) =>
    invoke<void>('apply_hunk_or_lines', {
      repoId,
      path,
      oldPath,
      hunkIndex,
      lineIndices,
      contextLines,
      action,
    }),

  createCommit: (
    repoId: string,
    message: string,
    amend: boolean,
    signOff: boolean,
    gpgSign: boolean,
  ) => invoke<void>('create_commit', { repoId, message, amend, signOff, gpgSign }),

  getCommitTemplate: (repoId: string) =>
    invoke<string | null>('get_commit_template', { repoId }),
  getLastCommitMessage: (repoId: string) =>
    invoke<string | null>('get_last_commit_message', { repoId }),

  checkoutRef: (repoId: string, target: string, createLocalName: string | null = null) =>
    invoke<void>('checkout_ref', { repoId, target, createLocalName }),
  createBranch: (
    repoId: string,
    name: string,
    startPoint: string | null = null,
    checkout = true,
  ) => invoke<void>('create_branch', { repoId, name, startPoint, checkout }),
  renameBranch: (repoId: string, oldName: string, newName: string) =>
    invoke<void>('rename_branch', { repoId, oldName, newName }),
  deleteBranch: (repoId: string, name: string, force = false) =>
    invoke<void>('delete_branch', { repoId, name, force }),
  mergeBranch: (repoId: string, branchName: string, noFf = false) =>
    invoke<void>('merge_branch', { repoId, branchName, noFf }),

  createTag: (
    repoId: string,
    name: string,
    target: string | null = null,
    message: string | null = null,
  ) => invoke<void>('create_tag', { repoId, name, target, message }),
  deleteTag: (repoId: string, name: string) => invoke<void>('delete_tag', { repoId, name }),

  listRemotes: (repoId: string) => invoke<RemoteItem[]>('list_remotes', { repoId }),
  addRemote: (
    repoId: string,
    name: string,
    url: string,
    pushUrl: string | null = null,
    fetchAfter = true,
  ) => invoke<void>('add_remote', { repoId, name, url, pushUrl, fetchAfter }),
  updateRemote: (
    repoId: string,
    oldName: string,
    newName: string,
    url: string,
    pushUrl: string | null = null,
  ) => invoke<void>('update_remote', { repoId, oldName, newName, url, pushUrl }),
  removeRemote: (repoId: string, name: string) => invoke<void>('remove_remote', { repoId, name }),
  setBranchUpstream: (repoId: string, branchName: string, upstream: string | null) =>
    invoke<void>('set_branch_upstream', { repoId, branchName, upstream }),
  fetchRemote: (repoId: string, remote: string | null = null, prune = true) =>
    invoke<void>('fetch_remote', { repoId, remote, prune }),
  pullRemote: (
    repoId: string,
    remote: string | null = null,
    branch: string | null = null,
    rebase = false,
  ) => invoke<void>('pull_remote', { repoId, remote, branch, rebase }),
  pushRemote: (
    repoId: string,
    remote: string | null = null,
    branch: string | null = null,
    setUpstream = false,
    forceWithLease = false,
    pushTags = false,
  ) =>
    invoke<void>('push_remote', {
      repoId,
      remote,
      branch,
      setUpstream,
      forceWithLease,
      pushTags,
    }),

  cloneRepository: (url: string, destination: string) =>
    invoke<string>('clone_repository', { url, destination }),
  initRepository: (path: string, defaultBranch: string | null = 'main') =>
    invoke<string>('init_repository', { path, defaultBranch }),

  respondAskpass: (requestId: string, value: string | null) =>
    invoke<void>('respond_askpass', { requestId, value }),

  // Milestone 3: PTY terminal, external diff/merge tools, conflict resolver
  listShells: () => invoke<ShellProfile[]>('list_shells'),
  getPlatform: () => invoke<PlatformInfo>('get_platform'),
  setWebviewZoom: (zoom: number) => invoke<void>('set_webview_zoom', { zoom }),

  ptySpawn: (
    repoId: string,
    shellId: string | null,
    cols: number,
    rows: number,
    onData: (chunk: number[]) => void,
  ) => {
    const channel = new Channel<number[]>();
    channel.onmessage = onData;
    return invoke<PtySpawnInfo>('pty_spawn', {
      repoId,
      shellId,
      cols,
      rows,
      onData: channel,
    });
  },

  ptyWrite: (ptyId: string, data: number[]) => invoke<void>('pty_write', { ptyId, data }),
  ptyResize: (ptyId: string, cols: number, rows: number) =>
    invoke<void>('pty_resize', { ptyId, cols, rows }),
  ptyKill: (ptyId: string) => invoke<void>('pty_kill', { ptyId }),

  getExternalToolsStatus: (repoId: string | null = null) =>
    invoke<ExternalToolsStatus>('get_external_tools_status', { repoId }),

  writeGitToolConfig: (
    repoId: string | null,
    global: boolean,
    kind: 'diff' | 'merge',
    toolId: string,
    customCmd: string | null = null,
  ) => invoke<void>('write_git_tool_config', { repoId, global, kind, toolId, customCmd }),

  launchExternalDiff: (
    repoId: string,
    path: string,
    mode: 'worktree' | 'staged' | 'commit',
    commitHash: string | null = null,
  ) => invoke<void>('launch_external_diff', { repoId, path, mode, commitHash }),

  launchExternalMerge: (repoId: string, path: string) =>
    invoke<void>('launch_external_merge', { repoId, path }),

  getConflictDocument: (repoId: string, path: string) =>
    invoke<ConflictDocument>('get_conflict_document', { repoId, path }),

  applyConflictResolutions: (
    repoId: string,
    path: string,
    choices: ConflictChoice[],
    markResolved: boolean,
  ) => invoke<void>('apply_conflict_resolutions', { repoId, path, choices, markResolved }),

  resolveConflictWholeFile: (
    repoId: string,
    path: string,
    strategy: 'ours' | 'theirs' | 'mark-resolved',
  ) => invoke<void>('resolve_conflict_whole_file', { repoId, path, strategy }),

  runOperationAction: (
    repoId: string,
    kind: 'merge' | 'rebase' | 'cherry-pick' | 'revert',
    action: 'continue' | 'skip' | 'abort',
  ) => invoke<void>('run_operation_action', { repoId, kind, action }),

  // Milestone 4: Interactive Rebase, Stashes, Worktrees, Submodules, History/Blame/Reflog
  prepareInteractiveRebase: (repoId: string, baseHash: string) =>
    invoke<RebaseCommitItem[]>('prepare_interactive_rebase', { repoId, baseHash }),

  executeInteractiveRebase: (
    repoId: string,
    baseHash: string,
    entries: RebasePlanEntry[],
    autosquash: boolean,
    rebaseMerges: boolean,
  ) =>
    invoke<void>('execute_interactive_rebase', {
      repoId,
      baseHash,
      entries,
      autosquash,
      rebaseMerges,
    }),

  cherryPickCommit: (repoId: string, hash: string, noCommit = false) =>
    invoke<void>('cherry_pick_commit', { repoId, hash, noCommit }),
  revertCommit: (repoId: string, hash: string, noCommit = false) =>
    invoke<void>('revert_commit', { repoId, hash, noCommit }),
  resetToCommit: (repoId: string, hash: string, mode: 'soft' | 'mixed' | 'hard') =>
    invoke<void>('reset_to_commit', { repoId, hash, mode }),

  listStashes: (repoId: string) => invoke<StashItem[]>('list_stashes', { repoId }),
  createStash: (
    repoId: string,
    message: string | null,
    includeUntracked: boolean,
    keepIndex: boolean,
    paths: string[] | null = null,
  ) =>
    invoke<void>('create_stash', {
      repoId,
      message,
      includeUntracked,
      keepIndex,
      paths,
    }),
  applyStash: (repoId: string, refName: string, pop: boolean) =>
    invoke<void>('apply_stash', { repoId, refName, pop }),
  dropStash: (repoId: string, refName: string) => invoke<void>('drop_stash', { repoId, refName }),
  branchFromStash: (repoId: string, branchName: string, refName: string) =>
    invoke<void>('branch_from_stash', { repoId, branchName, refName }),

  listWorktrees: (repoId: string) => invoke<WorktreeItem[]>('list_worktrees', { repoId }),
  addWorktree: (
    repoId: string,
    path: string,
    branch: string,
    createNewBranch: boolean,
    startPoint: string | null = null,
  ) => invoke<void>('add_worktree', { repoId, path, branch, createNewBranch, startPoint }),
  removeWorktree: (repoId: string, path: string, force = false) =>
    invoke<void>('remove_worktree', { repoId, path, force }),
  pruneWorktrees: (repoId: string) => invoke<void>('prune_worktrees', { repoId }),

  listSubmodules: (repoId: string) => invoke<SubmoduleItem[]>('list_submodules', { repoId }),
  submoduleUpdate: (
    repoId: string,
    path: string | null = null,
    init = true,
    recursive = true,
  ) => invoke<void>('submodule_update', { repoId, path, init, recursive }),
  submoduleSync: (repoId: string, path: string | null = null, recursive = true) =>
    invoke<void>('submodule_sync', { repoId, path, recursive }),

  getFileHistory: (repoId: string, path: string, maxCount = 200) =>
    invoke<FileHistoryEntry[]>('get_file_history', { repoId, path, maxCount }),
  getFileBlame: (repoId: string, path: string, rev: string | null = null) =>
    invoke<BlameLine[]>('get_file_blame', { repoId, path, rev }),
  getReflog: (repoId: string, maxCount = 150) =>
    invoke<ReflogEntry[]>('get_reflog', { repoId, maxCount }),

  getCommandLog: (repoId: string, scope?: 'user' | 'dev') =>
    invoke<GitCommandLogEntry[]>('get_command_log', { repoId, scope: scope ?? null }),
  clearCommandLog: (repoId: string, scope?: 'user' | 'dev') =>
    invoke<void>('clear_command_log', { repoId, scope: scope ?? null }),
  loadSettings: () => invoke<AppSettings>('load_settings'),
  saveSettings: (settings: AppSettings) => invoke<void>('save_settings', { settings }),
  loadSession: () => invoke<SessionState>('load_session'),
  saveSession: (session: SessionState) => invoke<void>('save_session', { session }),
  loadCustomThemes: () => invoke<CustomThemeDefinition[]>('load_custom_themes'),
  loadKeybindings: () => invoke<KeybindingsConfig>('load_keybindings'),
  saveKeybindings: (keybindings: KeybindingsConfig) =>
    invoke<void>('save_keybindings', { keybindings }),
  getConfigPaths: () => invoke<ConfigPathsInfo>('get_config_paths'),
  exportSampleTheme: () => invoke<string>('export_sample_theme'),
  openPathInOs: (path: string) => invoke<void>('open_path_in_os', { path }),

  onCommandLog: (cb: (entry: GitCommandLogEntry) => void): Promise<UnlistenFn> =>
    listen<GitCommandLogEntry>('git-cmd-log', (event) => cb(event.payload)),
  onRepoChanged: (cb: (ev: RepoChangedEvent) => void): Promise<UnlistenFn> =>
    listen<RepoChangedEvent>('repo-changed', (event) => cb(event.payload)),
  onAskpassRequest: (cb: (req: AskpassUiRequest) => void): Promise<UnlistenFn> =>
    listen<AskpassUiRequest>('git-askpass-request', (event) => cb(event.payload)),
  onPtyExit: (cb: (ev: PtyExitEvent) => void): Promise<UnlistenFn> =>
    listen<PtyExitEvent>('pty-exit', (event) => cb(event.payload)),
};
