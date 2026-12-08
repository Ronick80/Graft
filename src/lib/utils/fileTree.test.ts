import { describe, expect, it } from 'vitest';
import { buildFileTree, filterFileItems, flattenVisibleTree } from './fileTree';

describe('fileTree utilities', () => {
  const sampleFiles = [
    { path: 'README.md' },
    { path: 'docs/architecture/sim-library.md' },
    { path: 'docs/STATUS.md' },
    { path: 'Source/FighterSimulation/main/cpp/controller/FighterSimulation.h' },
    { path: 'Source/FighterSimulation/main/cpp/service/action/ActionService.cpp' },
    { path: 'Source/FighterSimulation/main/cpp/service/collision/CollisionService.cpp' },
  ];

  it('compacts single-child directory chains like Git Extensions and sorts folders before files', () => {
    const tree = buildFileTree(sampleFiles, true);
    expect(tree.map((n) => n.name)).toEqual(['docs', 'Source/FighterSimulation/main/cpp', 'README.md']);

    const docs = tree[0];
    expect(docs.kind).toBe('folder');
    if (docs.kind === 'folder') {
      expect(docs.fileCount).toBe(2);
      expect(docs.children.map((c) => c.name)).toEqual(['architecture', 'STATUS.md']);
    }

    const src = tree[1];
    expect(src.kind).toBe('folder');
    if (src.kind === 'folder') {
      expect(src.fileCount).toBe(3);
      expect(src.children.map((c) => c.name)).toEqual(['controller', 'service']);
    }
  });

  it('flattens visible rows respecting collapsed folders', () => {
    const tree = buildFileTree(sampleFiles, true);
    const expanded = flattenVisibleTree(tree, new Set());
    expect(expanded.filter((r) => r.kind === 'file')).toHaveLength(6);

    const collapsed = flattenVisibleTree(tree, new Set(['dir:Source/FighterSimulation/main/cpp']));
    expect(collapsed.filter((r) => r.kind === 'file')).toHaveLength(3);
  });

  it('filters file items using regex and safely falls back on incomplete regex syntax', () => {
    expect(filterFileItems(sampleFiles, '\\.cpp$')).toHaveLength(2);
    expect(filterFileItems(sampleFiles, 'action|docs')).toHaveLength(3);
    expect(filterFileItems(sampleFiles, '[unclosed')).toHaveLength(0);
  });
});
