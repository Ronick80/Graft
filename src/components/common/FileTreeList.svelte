<script lang="ts">
  import {
    ChevronDown,
    ChevronRight,
    FileCode2,
    Folder,
    FolderOpen,
    FolderTree,
    List,
    Minus,
    Plus,
    Search,
    X,
  } from '@lucide/svelte';
  import {
    buildFileTree,
    filterFileItems,
    flattenVisibleTree,
    type FileTreeItemBase,
  } from '../../lib/utils/fileTree';
  import { computeNextSelection } from '../../lib/utils/selection';

  export interface DisplayFileItem extends FileTreeItemBase {
    path: string;
    oldPath?: string | null;
    status: string;
    additions?: number;
    deletions?: number;
    isBinary?: boolean;
    untracked?: boolean;
  }

  interface Props {
    items: DisplayFileItem[];
    mode: 'readonly' | 'unstaged' | 'staged';
    focusedPath?: string | null;
    selectedPaths?: string[];
    emptyText?: string;
    showControls?: boolean;
    onSelectionChange?: (paths: string[]) => void;
    onFocusFile?: (item: DisplayFileItem) => void;
    onDoubleClickFile?: (item: DisplayFileItem) => void;
    onContextMenuFile?: (item: DisplayFileItem, e: MouseEvent) => void;
    onQuickAction?: (paths: string[], action: 'stage' | 'unstage') => void;
  }

  let {
    items,
    mode,
    focusedPath = null,
    selectedPaths = [],
    emptyText = 'No files',
    showControls = true,
    onSelectionChange = undefined,
    onFocusFile = undefined,
    onDoubleClickFile = undefined,
    onContextMenuFile = undefined,
    onQuickAction = undefined,
  }: Props = $props();

  let viewStyle = $state<'tree' | 'flat'>('tree');
  let filterQuery = $state('');
  let collapsedIds = $state<Set<string>>(new Set());
  let anchorIndex = $state<number | null>(null);

  const filteredItems = $derived(filterFileItems(items, filterQuery));
  const treeRoots = $derived(buildFileTree(filteredItems, true));
  const flatRows = $derived(
    viewStyle === 'tree'
      ? flattenVisibleTree(treeRoots, collapsedIds)
      : [...filteredItems]
          .sort((a, b) => a.path.localeCompare(b.path, undefined, { sensitivity: 'base' }))
          .map((item) => ({
            kind: 'file' as const,
            id: `flat:${item.path}`,
            name: item.path,
            fullPath: item.path,
            depth: 0,
            item,
          })),
  );

  // Ordered visible file paths for accurate Shift+Click range selection
  const visibleFilePaths = $derived(
    flatRows.filter((r) => r.kind === 'file').map((r) => r.item.path),
  );
  const selectedSet = $derived(new Set(selectedPaths));

  function toggleFolder(folderId: string) {
    const next = new Set(collapsedIds);
    if (next.has(folderId)) {
      next.delete(folderId);
    } else {
      next.add(folderId);
    }
    collapsedIds = next;
  }

  function handleFileClick(item: DisplayFileItem, e: MouseEvent) {
    if (onSelectionChange) {
      const idx = visibleFilePaths.indexOf(item.path);
      const res = computeNextSelection(visibleFilePaths, selectedPaths, anchorIndex, idx, {
        ctrlKey: e.ctrlKey,
        metaKey: e.metaKey,
        shiftKey: e.shiftKey,
      });
      anchorIndex = res.anchorIndex;
      onSelectionChange(res.selected);
    }
    onFocusFile?.(item);
  }

  function handleFolderClick(folderId: string, folderPaths: string[], e: MouseEvent) {
    if (mode === 'readonly' || !onSelectionChange) {
      toggleFolder(folderId);
      return;
    }

    if (e.ctrlKey || e.metaKey) {
      const next = new Set(selectedPaths);
      const allAlreadySelected = folderPaths.every((p) => next.has(p));
      if (allAlreadySelected) {
        folderPaths.forEach((p) => next.delete(p));
      } else {
        folderPaths.forEach((p) => next.add(p));
      }
      onSelectionChange(visibleFilePaths.filter((p) => next.has(p)));
    } else {
      onSelectionChange([...folderPaths]);
      const firstFile = filteredItems.find((f) => f.path === folderPaths[0]);
      if (firstFile) onFocusFile?.(firstFile);
    }
  }

  function handleListKeydown(e: KeyboardEvent) {
    if (onSelectionChange && (e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') {
      e.preventDefault();
      onSelectionChange([...visibleFilePaths]);
      anchorIndex = 0;
    }
  }

  function statusColor(ch: string): string {
    switch (ch) {
      case 'A':
      case '?':
        return 'var(--success)';
      case 'D':
      case 'U':
        return 'var(--danger)';
      case 'R':
      case 'C':
        return 'var(--info)';
      default:
        return 'var(--warning)';
    }
  }
</script>

<div class="flex min-h-0 flex-1 flex-col overflow-hidden">
  {#if showControls && items.length > 0}
    <div
      class="flex h-7 shrink-0 items-center gap-1.5 border-b px-2 select-none"
      style="background: var(--bg-canvas); border-color: var(--border-subtle);"
    >
      <div class="flex min-w-0 flex-1 items-center gap-1">
        <Search size={11} style="color: var(--text-muted);" class="shrink-0" />
        <input
          bind:value={filterQuery}
          placeholder="Filter files (regex)..."
          class="w-full bg-transparent text-[0.72rem] outline-none"
          style="color: var(--text-primary);"
        />
        {#if filterQuery}
          <button
            class="rounded p-0.5 hover:bg-[var(--bg-hover)]"
            style="color: var(--text-muted);"
            onclick={() => (filterQuery = '')}
          >
            <X size={10} />
          </button>
        {/if}
      </div>

      <div
        class="flex shrink-0 overflow-hidden rounded border"
        style="border-color: var(--border-subtle);"
      >
        <button
          class="flex h-5 w-5 items-center justify-center"
          style="
            background: {viewStyle === 'tree' ? 'var(--bg-active)' : 'transparent'};
            color: {viewStyle === 'tree' ? 'var(--accent)' : 'var(--text-muted)'};
          "
          title="Tree View (compacted folders)"
          onclick={() => (viewStyle = 'tree')}
        >
          <FolderTree size={11} />
        </button>
        <button
          class="flex h-5 w-5 items-center justify-center border-l"
          style="
            border-color: var(--border-subtle);
            background: {viewStyle === 'flat' ? 'var(--bg-active)' : 'transparent'};
            color: {viewStyle === 'flat' ? 'var(--accent)' : 'var(--text-muted)'};
          "
          title="Flat List View"
          onclick={() => (viewStyle = 'flat')}
        >
          <List size={11} />
        </button>
      </div>
    </div>
  {/if}

  <!-- svelte-ignore a11y_no_noninteractive_element_interactions -->
  <div
    role="listbox"
    aria-multiselectable={mode !== 'readonly'}
    aria-label="File tree"
    tabindex="0"
    class="min-h-0 flex-1 overflow-y-auto px-1 py-1 text-xs outline-none select-none"
    onkeydown={handleListKeydown}
  >
    {#if flatRows.length === 0}
      <div class="p-3 text-center text-[0.72rem]" style="color: var(--text-muted);">
        {items.length > 0 && filterQuery ? 'No files match filter.' : emptyText}
      </div>
    {:else}
      {#each flatRows as row (row.id)}
        {#if row.kind === 'folder'}
          {@const allFolderSelected =
            mode !== 'readonly' &&
            row.allPaths.length > 0 &&
            row.allPaths.every((p) => selectedSet.has(p))}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="group relative flex cursor-pointer items-center gap-1 rounded py-0.5 pr-1.5 transition-colors hover:bg-[var(--bg-hover)]"
            style="
              padding-left: {4 + row.depth * 14}px;
              background: {allFolderSelected ? 'var(--bg-selection)' : 'transparent'};
            "
            onclick={(e) => handleFolderClick(row.id, row.allPaths, e)}
            ondblclick={() => toggleFolder(row.id)}
            title={row.fullPath}
          >
            <!-- Subtle vertical indent guides -->
            {#each Array.from({ length: row.depth }) as _, d (d)}
              <span
                class="pointer-events-none absolute bottom-0 top-0"
                style="
                  left: {10 + d * 14}px;
                  border-left: 1px dotted var(--border-strong);
                  opacity: 0.6;
                "
              ></span>
            {/each}

            <button
              class="flex h-4 w-4 shrink-0 items-center justify-center rounded hover:bg-[var(--bg-active)]"
              style="color: var(--text-muted);"
              onclick={(e) => {
                e.stopPropagation();
                toggleFolder(row.id);
              }}
            >
              {#if row.collapsed}
                <ChevronRight size={12} />
              {:else}
                <ChevronDown size={12} />
              {/if}
            </button>

            {#if row.collapsed}
              <Folder size={13} style="color: var(--warning);" class="shrink-0" />
            {:else}
              <FolderOpen size={13} style="color: var(--warning);" class="shrink-0" />
            {/if}

            <span class="min-w-0 flex-1 truncate text-[0.78rem] font-medium" style="color: var(--text-secondary);">
              {row.name}
            </span>

            <span class="shrink-0 text-[0.65rem]" style="color: var(--text-muted);">
              {row.fileCount}
            </span>

            {#if mode === 'unstaged' && onQuickAction}
              <button
                class="rounded p-0.5 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-[var(--bg-active)]"
                style="color: var(--success);"
                title="Stage all files in '{row.fullPath}'"
                onclick={(e) => {
                  e.stopPropagation();
                  onQuickAction(row.allPaths, 'stage');
                }}
              >
                <Plus size={12} />
              </button>
            {:else if mode === 'staged' && onQuickAction}
              <button
                class="rounded p-0.5 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-[var(--bg-active)]"
                style="color: var(--warning);"
                title="Unstage all files in '{row.fullPath}'"
                onclick={(e) => {
                  e.stopPropagation();
                  onQuickAction(row.allPaths, 'unstage');
                }}
              >
                <Minus size={12} />
              </button>
            {/if}
          </div>
        {:else}
          {@const file = row.item}
          {@const isFocused = focusedPath === file.path}
          {@const isSelected = selectedSet.has(file.path)}
          <!-- svelte-ignore a11y_click_events_have_key_events -->
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          <div
            class="group relative flex cursor-pointer items-center gap-1.5 rounded py-0.5 pr-1.5 transition-colors hover:bg-[var(--bg-hover)]"
            style="
              padding-left: {viewStyle === 'tree' ? 20 + row.depth * 14 : 6}px;
              background: {isSelected || isFocused ? 'var(--bg-selection)' : 'transparent'};
              outline: {isFocused ? '1px solid var(--accent)' : 'none'};
            "
            onclick={(e) => handleFileClick(file, e)}
            ondblclick={() => onDoubleClickFile?.(file)}
            oncontextmenu={(e) => onContextMenuFile?.(file, e)}
            title={file.oldPath ? `${file.oldPath} → ${file.path}` : file.path}
          >
            {#if viewStyle === 'tree'}
              {#each Array.from({ length: row.depth }) as _, d (d)}
                <span
                  class="pointer-events-none absolute bottom-0 top-0"
                  style="
                    left: {10 + d * 14}px;
                    border-left: 1px dotted var(--border-strong);
                    opacity: 0.6;
                  "
                ></span>
              {/each}
            {/if}

            <span
              class="w-3 shrink-0 text-center font-mono text-[0.72rem] font-bold"
              style="color: {statusColor(file.status)};"
            >
              {file.status}
            </span>
            <FileCode2 size={12} style="color: var(--text-muted);" class="shrink-0" />
            <span class="min-w-0 flex-1 truncate text-[0.78rem]" style="color: var(--text-primary);">
              {row.name}
            </span>

            {#if file.isBinary}
              <span class="shrink-0 text-[0.65rem]" style="color: var(--text-muted);">bin</span>
            {:else if file.additions !== undefined || file.deletions !== undefined}
              <span class="shrink-0 font-mono text-[0.65rem]">
                {#if (file.additions ?? 0) > 0}
                  <span style="color: var(--success);">+{file.additions}</span>
                {/if}
                {#if (file.deletions ?? 0) > 0}
                  <span class="ml-1" style="color: var(--danger);">-{file.deletions}</span>
                {/if}
              </span>
            {/if}

            {#if mode === 'unstaged' && onQuickAction}
              <button
                class="rounded p-0.5 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-[var(--bg-active)]"
                style="color: var(--success);"
                title="Stage file"
                onclick={(e) => {
                  e.stopPropagation();
                  onQuickAction([file.path], 'stage');
                }}
              >
                <Plus size={12} />
              </button>
            {:else if mode === 'staged' && onQuickAction}
              <button
                class="rounded p-0.5 opacity-0 transition-opacity group-hover:opacity-100 hover:bg-[var(--bg-active)]"
                style="color: var(--warning);"
                title="Unstage file"
                onclick={(e) => {
                  e.stopPropagation();
                  onQuickAction([file.path], 'unstage');
                }}
              >
                <Minus size={12} />
              </button>
            {/if}
          </div>
        {/if}
      {/each}
    {/if}
  </div>
</div>
