export type CommandScope = 'global' | 'graph' | 'diff' | 'staging' | 'rebase' | 'terminal';

export interface CommandDefinition {
  id: string;
  title: string;
  category: string;
  scope: CommandScope;
  defaultBinding?: string;
  gitExtensionsBinding?: string;
  when?: () => boolean;
  run: () => void | Promise<void>;
}

export interface KeyEventLike {
  key: string;
  ctrlKey: boolean;
  altKey: boolean;
  shiftKey: boolean;
  metaKey: boolean;
}

const MODIFIER_ORDER = ['ctrl', 'alt', 'shift', 'meta'] as const;

export function normalizeBinding(binding: string): string {
  const parts = binding
    .split('+')
    .map((p) => p.trim().toLowerCase())
    .filter(Boolean);

  const mods = new Set<string>();
  let mainKey = '';

  for (const part of parts) {
    if (part === 'cmd' || part === 'command' || part === 'meta') {
      mods.add('meta');
    } else if (part === 'control' || part === 'ctrl') {
      mods.add('ctrl');
    } else if (part === 'option' || part === 'alt') {
      mods.add('alt');
    } else if (part === 'shift') {
      mods.add('shift');
    } else {
      mainKey = normalizeKeyName(part);
    }
  }

  const ordered = MODIFIER_ORDER.filter((m) => mods.has(m));
  if (mainKey) ordered.push(mainKey as never);
  return ordered.join('+');
}

function normalizeKeyName(key: string): string {
  const k = key.toLowerCase();
  if (k === ' ') return 'space';
  if (k === '+') return 'plus';
  if (k === 'escape') return 'esc';
  if (k === 'arrowup') return 'up';
  if (k === 'arrowdown') return 'down';
  if (k === 'arrowleft') return 'left';
  if (k === 'arrowright') return 'right';
  return k;
}

export function eventToBinding(ev: KeyEventLike): string | null {
  const raw = ev.key;
  if (!raw) return null;
  const lower = raw.toLowerCase();
  if (lower === 'control' || lower === 'shift' || lower === 'alt' || lower === 'meta') {
    return null;
  }

  const parts: string[] = [];
  if (ev.ctrlKey) parts.push('ctrl');
  if (ev.altKey) parts.push('alt');
  if (ev.shiftKey) parts.push('shift');
  if (ev.metaKey) parts.push('meta');
  parts.push(normalizeKeyName(raw));
  return parts.join('+');
}

export function formatBindingLabel(binding?: string): string {
  if (!binding) return '';
  return binding
    .split('+')
    .map((part) => {
      const p = part.trim().toLowerCase();
      if (p === 'ctrl') return 'Ctrl';
      if (p === 'alt') return 'Alt';
      if (p === 'shift') return 'Shift';
      if (p === 'meta') return 'Meta';
      if (p === 'esc') return 'Esc';
      if (p === 'up') return '↑';
      if (p === 'down') return '↓';
      if (p === 'left') return '←';
      if (p === 'right') return '→';
      if (p === 'plus') return '+';
      if (p === '`') return '`';
      return p.length === 1 ? p.toUpperCase() : p[0].toUpperCase() + p.slice(1);
    })
    .join('+');
}

export class CommandRegistry {
  private commands = new Map<string, CommandDefinition>();
  private overrides = new Map<string, string>();
  private preset: 'modern' | 'git-extensions' = 'modern';

  register(cmd: CommandDefinition): () => void {
    this.commands.set(cmd.id, cmd);
    return () => {
      if (this.commands.get(cmd.id) === cmd) {
        this.commands.delete(cmd.id);
      }
    };
  }

  setPreset(preset: 'modern' | 'git-extensions'): void {
    this.preset = preset;
  }

  setOverrides(overrides: Record<string, string>): void {
    this.overrides.clear();
    for (const [id, binding] of Object.entries(overrides)) {
      if (binding.trim()) {
        this.overrides.set(id, normalizeBinding(binding));
      }
    }
  }

  getOverrides(): Record<string, string> {
    const out: Record<string, string> = {};
    for (const [k, v] of this.overrides.entries()) {
      out[k] = v;
    }
    return out;
  }

  findConflicts(binding: string, excludeId?: string, scope?: CommandScope): CommandDefinition[] {
    const norm = normalizeBinding(binding);
    if (!norm) return [];
    const conflicts: CommandDefinition[] = [];
    for (const cmd of this.commands.values()) {
      if (excludeId && cmd.id === excludeId) continue;
      if (scope && cmd.scope !== scope && cmd.scope !== 'global' && scope !== 'global') continue;
      const eff = this.getEffectiveBinding(cmd);
      if (eff && eff === norm) {
        conflicts.push(cmd);
      }
    }
    return conflicts;
  }

  getEffectiveBinding(cmd: CommandDefinition): string | undefined {
    const custom = this.overrides.get(cmd.id);
    if (custom) return custom;
    if (this.preset === 'git-extensions' && cmd.gitExtensionsBinding) {
      return normalizeBinding(cmd.gitExtensionsBinding);
    }
    return cmd.defaultBinding ? normalizeBinding(cmd.defaultBinding) : undefined;
  }

  listAll(): Array<CommandDefinition & { binding?: string }> {
    return Array.from(this.commands.values()).map((cmd) => ({
      ...cmd,
      binding: this.getEffectiveBinding(cmd),
    }));
  }

  search(query: string): Array<CommandDefinition & { binding?: string }> {
    const q = query.trim().toLowerCase();
    const all = this.listAll().filter((c) => !c.when || c.when());
    if (!q) return all;
    const tokens = q.split(/\s+/);
    return all.filter((cmd) => {
      const hay = `${cmd.category} ${cmd.title} ${cmd.id}`.toLowerCase();
      return tokens.every((t) => hay.includes(t));
    });
  }

  findMatch(ev: KeyEventLike, activeScopes: CommandScope[]): CommandDefinition | null {
    const pressed = eventToBinding(ev);
    if (!pressed) return null;

    // Prefer narrower/active scopes first, then global
    const scopePriority: CommandScope[] = [...activeScopes.filter((s) => s !== 'global'), 'global'];
    for (const scope of scopePriority) {
      for (const cmd of this.commands.values()) {
        if (cmd.scope !== scope) continue;
        if (cmd.when && !cmd.when()) continue;
        const binding = this.getEffectiveBinding(cmd);
        if (binding && binding === pressed) {
          return cmd;
        }
      }
    }
    return null;
  }

  async execute(id: string): Promise<boolean> {
    const cmd = this.commands.get(id);
    if (!cmd) return false;
    if (cmd.when && !cmd.when()) return false;
    await cmd.run();
    return true;
  }
}

export const commandRegistry = new CommandRegistry();
