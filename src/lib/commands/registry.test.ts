import { describe, expect, it, vi } from 'vitest';
import {
  CommandRegistry,
  eventToBinding,
  formatBindingLabel,
  normalizeBinding,
} from './registry';

describe('CommandRegistry & keybinding matching', () => {
  it('normalizes modifier ordering and key aliases consistently', () => {
    expect(normalizeBinding('Shift+Ctrl+P')).toBe('ctrl+shift+p');
    expect(normalizeBinding('Control+ArrowUp')).toBe('ctrl+up');
    expect(normalizeBinding('Escape')).toBe('esc');
    expect(normalizeBinding('Ctrl+=')).toBe('ctrl+=');
    expect(normalizeBinding('Ctrl+Shift+Plus')).toBe('ctrl+shift+plus');
    expect(formatBindingLabel('ctrl+shift+plus')).toBe('Ctrl+Shift++');
  });

  it('converts keyboard events to normalized bindings and ignores bare modifiers', () => {
    expect(
      eventToBinding({ key: 'Control', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false }),
    ).toBeNull();
    expect(
      eventToBinding({ key: 'P', ctrlKey: true, altKey: false, shiftKey: true, metaKey: false }),
    ).toBe('ctrl+shift+p');
  });

  it('formats human-readable shortcut labels', () => {
    expect(formatBindingLabel('ctrl+shift+p')).toBe('Ctrl+Shift+P');
    expect(formatBindingLabel('alt+up')).toBe('Alt+↑');
  });

  it('prioritizes narrower active scope over global scope and respects overrides & presets', async () => {
    const reg = new CommandRegistry();
    const globalRun = vi.fn();
    const diffRun = vi.fn();

    reg.register({
      id: 'global.find',
      title: 'Global Search',
      category: 'General',
      scope: 'global',
      defaultBinding: 'ctrl+f',
      gitExtensionsBinding: 'ctrl+g',
      run: globalRun,
    });

    reg.register({
      id: 'diff.find',
      title: 'Find in Diff',
      category: 'Diff',
      scope: 'diff',
      defaultBinding: 'ctrl+f',
      run: diffRun,
    });

    const ev = { key: 'f', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false };
    const matched = reg.findMatch(ev, ['diff', 'global']);
    expect(matched?.id).toBe('diff.find');

    // Preset switching applies gitExtensionsBinding when no override is set
    reg.setPreset('git-extensions');
    const geMatch = reg.findMatch(
      { key: 'g', ctrlKey: true, altKey: false, shiftKey: false, metaKey: false },
      ['global'],
    );
    expect(geMatch?.id).toBe('global.find');

    // Explicit user override beats preset
    reg.setOverrides({ 'global.find': 'alt+k' });
    const overrideMatch = reg.findMatch(
      { key: 'k', ctrlKey: false, altKey: true, shiftKey: false, metaKey: false },
      ['global'],
    );
    expect(overrideMatch?.id).toBe('global.find');

    await reg.execute('global.find');
    expect(globalRun).toHaveBeenCalledOnce();
  });

  it('detects keybinding conflicts accurately across global and matching scopes', () => {
    const reg = new CommandRegistry();
    reg.register({
      id: 'a',
      title: 'Action A',
      category: 'Test',
      scope: 'global',
      defaultBinding: 'ctrl+k',
      run: () => {},
    });
    reg.register({
      id: 'b',
      title: 'Action B',
      category: 'Test',
      scope: 'graph',
      defaultBinding: 'ctrl+k',
      run: () => {},
    });
    const conflicts = reg.findConflicts('Ctrl+K', 'a', 'global');
    expect(conflicts.map((c) => c.id)).toEqual(['b']);
  });
});
