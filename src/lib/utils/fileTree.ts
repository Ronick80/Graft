export interface FileTreeItemBase {
  path: string;
}

export interface FileTreeFolderNode<T extends FileTreeItemBase> {
  kind: 'folder';
  id: string;
  name: string;
  fullPath: string;
  children: Array<FileTreeNode<T>>;
  fileCount: number;
  allPaths: string[];
}

export interface FileTreeFileNode<T extends FileTreeItemBase> {
  kind: 'file';
  id: string;
  name: string;
  fullPath: string;
  item: T;
}

export type FileTreeNode<T extends FileTreeItemBase> =
  | FileTreeFolderNode<T>
  | FileTreeFileNode<T>;

export type FlatTreeRow<T extends FileTreeItemBase> =
  | {
      kind: 'folder';
      id: string;
      name: string;
      fullPath: string;
      depth: number;
      collapsed: boolean;
      fileCount: number;
      allPaths: string[];
    }
  | {
      kind: 'file';
      id: string;
      name: string;
      fullPath: string;
      depth: number;
      item: T;
    };

interface MutableDir<T extends FileTreeItemBase> {
  name: string;
  fullPath: string;
  dirs: Map<string, MutableDir<T>>;
  files: Array<{ name: string; fullPath: string; item: T }>;
}

function createDir<T extends FileTreeItemBase>(name: string, fullPath: string): MutableDir<T> {
  return { name, fullPath, dirs: new Map(), files: [] };
}

function finalizeDir<T extends FileTreeItemBase>(
  dir: MutableDir<T>,
  compact: boolean,
): FileTreeFolderNode<T> {
  // Compact single-child directory chains (e.g. Source -> FighterSimulation => Source/FighterSimulation)
  let current = dir;
  let displayName = dir.name;
  let displayPath = dir.fullPath;

  if (compact) {
    while (current.files.length === 0 && current.dirs.size === 1) {
      const onlyChild = Array.from(current.dirs.values())[0];
      displayName = `${displayName}/${onlyChild.name}`;
      displayPath = onlyChild.fullPath;
      current = onlyChild;
    }
  }

  const subFolders = Array.from(current.dirs.values())
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }))
    .map((child) => finalizeDir(child, compact));

  const files: FileTreeFileNode<T>[] = [...current.files]
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }))
    .map((f) => ({
      kind: 'file',
      id: `file:${f.fullPath}`,
      name: f.name,
      fullPath: f.fullPath,
      item: f.item,
    }));

  const children: Array<FileTreeNode<T>> = [...subFolders, ...files];
  const allPaths: string[] = [];
  for (const child of children) {
    if (child.kind === 'folder') {
      allPaths.push(...child.allPaths);
    } else {
      allPaths.push(child.item.path);
    }
  }

  return {
    kind: 'folder',
    id: `dir:${displayPath}`,
    name: displayName,
    fullPath: displayPath,
    children,
    fileCount: allPaths.length,
    allPaths,
  };
}

/**
 * Convert a flat list of repo-relative file paths into a sorted, optionally compacted tree
 * matching Git Extensions' folder-compacting hierarchy.
 */
export function buildFileTree<T extends FileTreeItemBase>(
  items: T[],
  compact = true,
): Array<FileTreeNode<T>> {
  const root = createDir<T>('', '');

  for (const item of items) {
    const normalized = item.path.replace(/\\/g, '/').replace(/^\/+/, '');
    const segments = normalized.split('/').filter(Boolean);
    if (segments.length === 0) continue;

    let cursor = root;
    let accum = '';
    for (let i = 0; i < segments.length - 1; i++) {
      const seg = segments[i];
      accum = accum ? `${accum}/${seg}` : seg;
      let next = cursor.dirs.get(seg);
      if (!next) {
        next = createDir<T>(seg, accum);
        cursor.dirs.set(seg, next);
      }
      cursor = next;
    }

    const fileName = segments[segments.length - 1];
    cursor.files.push({
      name: fileName,
      fullPath: normalized,
      item,
    });
  }

  const folders = Array.from(root.dirs.values())
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }))
    .map((d) => finalizeDir(d, compact));

  const rootFiles: FileTreeFileNode<T>[] = [...root.files]
    .sort((a, b) => a.name.localeCompare(b.name, undefined, { sensitivity: 'base' }))
    .map((f) => ({
      kind: 'file',
      id: `file:${f.fullPath}`,
      name: f.name,
      fullPath: f.fullPath,
      item: f.item,
    }));

  return [...folders, ...rootFiles];
}

export function flattenVisibleTree<T extends FileTreeItemBase>(
  nodes: Array<FileTreeNode<T>>,
  collapsedIds: Set<string>,
  depth = 0,
): Array<FlatTreeRow<T>> {
  const rows: Array<FlatTreeRow<T>> = [];

  for (const node of nodes) {
    if (node.kind === 'folder') {
      const collapsed = collapsedIds.has(node.id);
      rows.push({
        kind: 'folder',
        id: node.id,
        name: node.name,
        fullPath: node.fullPath,
        depth,
        collapsed,
        fileCount: node.fileCount,
        allPaths: node.allPaths,
      });
      if (!collapsed) {
        rows.push(...flattenVisibleTree(node.children, collapsedIds, depth + 1));
      }
    } else {
      rows.push({
        kind: 'file',
        id: node.id,
        name: node.name,
        fullPath: node.fullPath,
        depth,
        item: node.item,
      });
    }
  }

  return rows;
}

/**
 * Filter file items by case-insensitive regex (falling back gracefully to substring match if regex syntax is incomplete).
 */
export function filterFileItems<T extends FileTreeItemBase>(items: T[], query: string): T[] {
  const q = query.trim();
  if (!q) return items;
  try {
    const re = new RegExp(q, 'i');
    return items.filter((item) => re.test(item.path));
  } catch {
    const lower = q.toLowerCase();
    return items.filter((item) => item.path.toLowerCase().includes(lower));
  }
}
