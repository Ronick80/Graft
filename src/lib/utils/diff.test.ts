import { describe, expect, it } from 'vitest';
import type { DiffHunk } from '../ipc/client';
import {
  buildSplitRows,
  buildUnifiedRows,
  findDiffMatches,
  mergeLineSegments,
} from './diff';

const sampleHunks: DiffHunk[] = [
  {
    header: '@@ -10,3 +10,3 @@ fn demo()',
    oldStart: 10,
    oldCount: 3,
    newStart: 10,
    newCount: 3,
    lines: [
      {
        kind: 'context',
        oldLine: 10,
        newLine: 10,
        content: 'let x = 1;',
        tokens: [
          { cls: 'kw', text: 'let' },
          { cls: 'plain', text: ' x = ' },
          { cls: 'num', text: '1' },
          { cls: 'plain', text: ';' },
        ],
        wordHighlights: [],
      },
      {
        kind: 'del',
        oldLine: 11,
        newLine: null,
        content: 'let label = "old";',
        tokens: [
          { cls: 'kw', text: 'let' },
          { cls: 'plain', text: ' label = ' },
          { cls: 'str', text: '"old"' },
          { cls: 'plain', text: ';' },
        ],
        wordHighlights: [{ start: 13, end: 16 }],
      },
      {
        kind: 'add',
        oldLine: null,
        newLine: 11,
        content: 'let label = "new";',
        tokens: [
          { cls: 'kw', text: 'let' },
          { cls: 'plain', text: ' label = ' },
          { cls: 'str', text: '"new"' },
          { cls: 'plain', text: ';' },
        ],
        wordHighlights: [{ start: 13, end: 16 }],
      },
    ],
  },
];

describe('diff utilities', () => {
  it('builds unified rows including top context expansion when hunk starts after line 1', () => {
    const rows = buildUnifiedRows(sampleHunks, 20);
    expect(rows[0].kind).toBe('expand');
    expect(rows[0].expandInfo?.startLine).toBe(1);
    expect(rows[0].expandInfo?.endLine).toBe(9);
    expect(rows[1].kind).toBe('hunk');
    expect(rows.filter((r) => r.kind === 'line')).toHaveLength(3);
  });

  it('aligns del/add blocks side-by-side in split mode', () => {
    const split = buildSplitRows(sampleHunks, 20);
    const pairs = split.filter((r) => r.kind === 'pair');
    expect(pairs).toHaveLength(2);
    expect(pairs[0].left?.kind).toBe('context');
    expect(pairs[0].right?.kind).toBe('context');
    expect(pairs[1].left?.kind).toBe('del');
    expect(pairs[1].right?.kind).toBe('add');
  });

  it('finds case-insensitive and case-sensitive matches across diff rows', () => {
    const unified = buildUnifiedRows(sampleHunks);
    const split = buildSplitRows(sampleHunks);

    const insens = findDiffMatches('unified', unified, split, 'LABEL', false);
    expect(insens).toHaveLength(2);

    const sens = findDiffMatches('unified', unified, split, 'LABEL', true);
    expect(sens).toHaveLength(0);

    const splitMatches = findDiffMatches('split', unified, split, 'new', false);
    expect(splitMatches).toHaveLength(1);
    expect(splitMatches[0].side).toBe('right');
  });

  it('merges syntax tokens with word highlights and active search highlights accurately', () => {
    const segs = mergeLineSegments(
      [
        { cls: 'kw', text: 'let' },
        { cls: 'plain', text: ' label = ' },
        { cls: 'str', text: '"new"' },
      ],
      [{ start: 13, end: 16 }],
      [{ start: 4, end: 9, active: true }],
    );

    expect(segs.map((s) => s.text).join('')).toBe('let label = "new"');
    const searchSeg = segs.find((s) => s.text === 'label');
    expect(searchSeg?.searchHighlight).toBe('active');
    const wordSeg = segs.find((s) => s.text === 'new');
    expect(wordSeg?.cls).toBe('str');
    expect(wordSeg?.wordHighlight).toBe(true);
  });
});
