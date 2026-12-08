import { describe, expect, it } from 'vitest';
import { computeNextSelection } from './selection';

describe('computeNextSelection', () => {
  const files = ['a.ts', 'b.ts', 'c.ts', 'd.ts', 'e.ts'];

  it('selects a single item on plain click and sets anchor', () => {
    const res = computeNextSelection(files, ['a.ts', 'b.ts'], 0, 3, {
      ctrlKey: false,
      shiftKey: false,
    });
    expect(res.selected).toEqual(['d.ts']);
    expect(res.anchorIndex).toBe(3);
  });

  it('toggles individual items on Ctrl+Click while preserving visual order', () => {
    const r1 = computeNextSelection(files, ['b.ts'], 1, 4, { ctrlKey: true, shiftKey: false });
    expect(r1.selected).toEqual(['b.ts', 'e.ts']);
    expect(r1.anchorIndex).toBe(4);

    const r2 = computeNextSelection(files, r1.selected, r1.anchorIndex, 1, {
      ctrlKey: true,
      shiftKey: false,
    });
    expect(r2.selected).toEqual(['e.ts']);
  });

  it('selects contiguous forward and backward ranges on Shift+Click', () => {
    const fwd = computeNextSelection(files, ['b.ts'], 1, 4, { ctrlKey: false, shiftKey: true });
    expect(fwd.selected).toEqual(['b.ts', 'c.ts', 'd.ts', 'e.ts']);
    expect(fwd.anchorIndex).toBe(1);

    const bwd = computeNextSelection(files, ['d.ts'], 3, 1, { ctrlKey: false, shiftKey: true });
    expect(bwd.selected).toEqual(['b.ts', 'c.ts', 'd.ts']);
    expect(bwd.anchorIndex).toBe(3);
  });

  it('merges a Shift range with existing selections on Ctrl+Shift+Click', () => {
    const merged = computeNextSelection(files, ['a.ts'], 2, 4, {
      ctrlKey: true,
      shiftKey: true,
    });
    expect(merged.selected).toEqual(['a.ts', 'c.ts', 'd.ts', 'e.ts']);
    expect(merged.anchorIndex).toBe(2);
  });
});
