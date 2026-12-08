import type { DiffHunk, DiffLine, HighlightRange, TokenSpan } from '../ipc/client';

export interface FlatUnifiedRow {
  kind: 'hunk' | 'line' | 'expand';
  id: string;
  hunkIndex: number;
  lineIndex?: number;
  hunk?: DiffHunk;
  line?: DiffLine;
  expandInfo?: {
    direction: 'up' | 'down' | 'between';
    startLine: number;
    endLine: number;
    oldLineOffset: number;
    hiddenCount: number;
  };
}

export interface SplitRow {
  kind: 'hunk' | 'pair' | 'expand';
  id: string;
  hunkIndex: number;
  hunk?: DiffHunk;
  left?: DiffLine | null;
  right?: DiffLine | null;
  expandInfo?: FlatUnifiedRow['expandInfo'];
}

export interface DiffSearchMatch {
  rowIndex: number;
  side: 'unified' | 'left' | 'right';
  start: number;
  end: number;
}

export interface RenderedSegment {
  cls: string;
  text: string;
  wordHighlight: boolean;
  searchHighlight: 'none' | 'match' | 'active';
}

export function buildUnifiedRows(hunks: DiffHunk[], expandChunk = 20): FlatUnifiedRow[] {
  const rows: FlatUnifiedRow[] = [];

  hunks.forEach((hunk, hIdx) => {
    // Expand-up control above first hunk if file starts after line 1
    if (hIdx === 0 && hunk.newStart > 1) {
      const hiddenCount = hunk.newStart - 1;
      const startLine = Math.max(1, hunk.newStart - expandChunk);
      const endLine = hunk.newStart - 1;
      rows.push({
        kind: 'expand',
        id: `exp-top-${hIdx}-${startLine}-${endLine}`,
        hunkIndex: hIdx,
        expandInfo: {
          direction: 'up',
          startLine,
          endLine,
          oldLineOffset: hunk.oldStart - hunk.newStart,
          hiddenCount,
        },
      });
    } else if (hIdx > 0) {
      const prev = hunks[hIdx - 1];
      const prevEndNew = prev.newStart + prev.newCount;
      if (hunk.newStart > prevEndNew) {
        const hiddenCount = hunk.newStart - prevEndNew;
        const endLine = hunk.newStart - 1;
        const startLine = Math.max(prevEndNew, hunk.newStart - expandChunk);
        rows.push({
          kind: 'expand',
          id: `exp-mid-${hIdx}-${startLine}-${endLine}`,
          hunkIndex: hIdx,
          expandInfo: {
            direction: 'between',
            startLine,
            endLine,
            oldLineOffset: hunk.oldStart - hunk.newStart,
            hiddenCount,
          },
        });
      }
    }

    rows.push({
      kind: 'hunk',
      id: `hunk-${hIdx}-${hunk.oldStart}-${hunk.newStart}`,
      hunkIndex: hIdx,
      hunk,
    });

    hunk.lines.forEach((line, lIdx) => {
      rows.push({
        kind: 'line',
        id: `l-${hIdx}-${lIdx}-${line.oldLine ?? 'x'}-${line.newLine ?? 'x'}`,
        hunkIndex: hIdx,
        lineIndex: lIdx,
        line,
      });
    });
  });

  return rows;
}

export function buildSplitRows(hunks: DiffHunk[], expandChunk = 20): SplitRow[] {
  const rows: SplitRow[] = [];

  hunks.forEach((hunk, hIdx) => {
    if (hIdx === 0 && hunk.newStart > 1) {
      const hiddenCount = hunk.newStart - 1;
      const startLine = Math.max(1, hunk.newStart - expandChunk);
      const endLine = hunk.newStart - 1;
      rows.push({
        kind: 'expand',
        id: `sexp-top-${hIdx}-${startLine}-${endLine}`,
        hunkIndex: hIdx,
        expandInfo: {
          direction: 'up',
          startLine,
          endLine,
          oldLineOffset: hunk.oldStart - hunk.newStart,
          hiddenCount,
        },
      });
    } else if (hIdx > 0) {
      const prev = hunks[hIdx - 1];
      const prevEndNew = prev.newStart + prev.newCount;
      if (hunk.newStart > prevEndNew) {
        const hiddenCount = hunk.newStart - prevEndNew;
        const endLine = hunk.newStart - 1;
        const startLine = Math.max(prevEndNew, hunk.newStart - expandChunk);
        rows.push({
          kind: 'expand',
          id: `sexp-mid-${hIdx}-${startLine}-${endLine}`,
          hunkIndex: hIdx,
          expandInfo: {
            direction: 'between',
            startLine,
            endLine,
            oldLineOffset: hunk.oldStart - hunk.newStart,
            hiddenCount,
          },
        });
      }
    }

    rows.push({
      kind: 'hunk',
      id: `shunk-${hIdx}-${hunk.oldStart}-${hunk.newStart}`,
      hunkIndex: hIdx,
      hunk,
    });

    const lines = hunk.lines;
    let i = 0;
    let pairId = 0;
    while (i < lines.length) {
      const line = lines[i];
      if (line.kind === 'context') {
        rows.push({
          kind: 'pair',
          id: `sp-${hIdx}-${pairId++}`,
          hunkIndex: hIdx,
          left: line,
          right: line,
        });
        i += 1;
        continue;
      }

      const dels: DiffLine[] = [];
      const adds: DiffLine[] = [];
      while (i < lines.length && lines[i].kind === 'del') {
        dels.push(lines[i++]);
      }
      while (i < lines.length && lines[i].kind === 'add') {
        adds.push(lines[i++]);
      }

      const maxLen = Math.max(dels.length, adds.length);
      for (let k = 0; k < maxLen; k++) {
        rows.push({
          kind: 'pair',
          id: `sp-${hIdx}-${pairId++}`,
          hunkIndex: hIdx,
          left: dels[k] ?? null,
          right: adds[k] ?? null,
        });
      }
    }
  });

  return rows;
}

export function findDiffMatches(
  mode: 'unified' | 'split',
  unifiedRows: FlatUnifiedRow[],
  splitRows: SplitRow[],
  query: string,
  caseSensitive = false,
): DiffSearchMatch[] {
  const needle = query;
  if (!needle) return [];
  const searchNeedle = caseSensitive ? needle : needle.toLowerCase();
  const matches: DiffSearchMatch[] = [];

  const scanLine = (
    text: string,
    rowIndex: number,
    side: 'unified' | 'left' | 'right',
  ) => {
    const hay = caseSensitive ? text : text.toLowerCase();
    let from = 0;
    while (from <= hay.length - searchNeedle.length) {
      const idx = hay.indexOf(searchNeedle, from);
      if (idx === -1) break;
      matches.push({ rowIndex, side, start: idx, end: idx + searchNeedle.length });
      from = idx + Math.max(1, searchNeedle.length);
    }
  };

  if (mode === 'unified') {
    unifiedRows.forEach((row, idx) => {
      if (row.kind === 'line' && row.line) {
        scanLine(row.line.content, idx, 'unified');
      }
    });
  } else {
    splitRows.forEach((row, idx) => {
      if (row.kind === 'pair') {
        if (row.left) scanLine(row.left.content, idx, 'left');
        if (row.right && row.right !== row.left) {
          scanLine(row.right.content, idx, 'right');
        }
      }
    });
  }

  return matches;
}

/**
 * Merge syntax token spans with word-level intraline highlights and active search matches
 * into flat, render-ready segments without mutating original token arrays.
 */
export function mergeLineSegments(
  tokens: TokenSpan[],
  wordHighlights: HighlightRange[],
  searchMatches: Array<{ start: number; end: number; active: boolean }>,
): RenderedSegment[] {
  if (tokens.length === 0) return [];

  // Fast path: no highlights at all
  if (wordHighlights.length === 0 && searchMatches.length === 0) {
    return tokens.map((t) => ({
      cls: t.cls,
      text: t.text,
      wordHighlight: false,
      searchHighlight: 'none',
    }));
  }

  // Collect split boundaries across character offsets
  const boundaries = new Set<number>([0]);
  let totalLen = 0;
  const tokenRanges: Array<{ start: number; end: number; cls: string; text: string }> = [];
  for (const t of tokens) {
    const start = totalLen;
    const end = start + t.text.length;
    tokenRanges.push({ start, end, cls: t.cls, text: t.text });
    boundaries.add(start);
    boundaries.add(end);
    totalLen = end;
  }

  for (const w of wordHighlights) {
    boundaries.add(Math.max(0, Math.min(totalLen, w.start)));
    boundaries.add(Math.max(0, Math.min(totalLen, w.end)));
  }
  for (const m of searchMatches) {
    boundaries.add(Math.max(0, Math.min(totalLen, m.start)));
    boundaries.add(Math.max(0, Math.min(totalLen, m.end)));
  }

  const sorted = Array.from(boundaries).sort((a, b) => a - b);
  const fullText = tokens.map((t) => t.text).join('');
  const result: RenderedSegment[] = [];

  for (let i = 0; i < sorted.length - 1; i++) {
    const s = sorted[i];
    const e = sorted[i + 1];
    if (e <= s) continue;

    const tok = tokenRanges.find((r) => s >= r.start && s < r.end);
    const cls = tok?.cls ?? 'plain';
    const wordHighlight = wordHighlights.some((w) => s >= w.start && e <= w.end);
    let searchHighlight: 'none' | 'match' | 'active' = 'none';
    for (const m of searchMatches) {
      if (s >= m.start && e <= m.end) {
        searchHighlight = m.active ? 'active' : searchHighlight === 'active' ? 'active' : 'match';
      }
    }

    result.push({
      cls,
      text: fullText.slice(s, e),
      wordHighlight,
      searchHighlight,
    });
  }

  return result;
}
