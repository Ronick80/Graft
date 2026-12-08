export interface MultiSelectModifiers {
  ctrlKey: boolean;
  metaKey?: boolean;
  shiftKey: boolean;
}

export interface MultiSelectResult {
  selected: string[];
  anchorIndex: number;
}

/**
 * Compute standard desktop multi-selection (Click, Ctrl/Cmd+Click, Shift+Click, Ctrl+Shift+Click)
 * over an ordered list of unique item keys.
 */
export function computeNextSelection(
  keys: string[],
  currentSelected: string[],
  anchorIndex: number | null,
  clickedIndex: number,
  mods: MultiSelectModifiers,
): MultiSelectResult {
  if (clickedIndex < 0 || clickedIndex >= keys.length) {
    return { selected: currentSelected, anchorIndex: anchorIndex ?? 0 };
  }

  const clickedKey = keys[clickedIndex];
  const additive = mods.ctrlKey || !!mods.metaKey;

  if (mods.shiftKey) {
    const start = anchorIndex !== null && anchorIndex >= 0 && anchorIndex < keys.length
      ? anchorIndex
      : clickedIndex;
    const lo = Math.min(start, clickedIndex);
    const hi = Math.max(start, clickedIndex);
    const rangeKeys = keys.slice(lo, hi + 1);

    if (additive) {
      const merged = new Set(currentSelected);
      for (const k of rangeKeys) merged.add(k);
      // Preserve visual list order
      return {
        selected: keys.filter((k) => merged.has(k)),
        anchorIndex: start,
      };
    }

    return {
      selected: rangeKeys,
      anchorIndex: start,
    };
  }

  if (additive) {
    const next = new Set(currentSelected);
    if (next.has(clickedKey)) {
      next.delete(clickedKey);
    } else {
      next.add(clickedKey);
    }
    return {
      selected: keys.filter((k) => next.has(k)),
      anchorIndex: clickedIndex,
    };
  }

  return {
    selected: [clickedKey],
    anchorIndex: clickedIndex,
  };
}
