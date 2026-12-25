export function formatRelativeTime(unixSeconds: number, nowMs = Date.now()): string {
  if (!unixSeconds) return '';
  const diffSec = Math.max(0, Math.floor(nowMs / 1000) - unixSeconds);
  if (diffSec < 60) return 'just now';
  if (diffSec < 3600) return `${Math.floor(diffSec / 60)}m ago`;
  if (diffSec < 86400) return `${Math.floor(diffSec / 3600)}h ago`;
  if (diffSec < 86400 * 30) return `${Math.floor(diffSec / 86400)}d ago`;
  if (diffSec < 86400 * 365) return `${Math.floor(diffSec / (86400 * 30))}mo ago`;
  return `${Math.floor(diffSec / (86400 * 365))}y ago`;
}

export function formatAbsoluteTime(unixSeconds: number): string {
  if (!unixSeconds) return '';
  return new Date(unixSeconds * 1000).toLocaleString();
}

export function formatDuration(ms: number): string {
  if (ms < 1000) return `${ms}ms`;
  return `${(ms / 1000).toFixed(2)}s`;
}

export function formatClockTime(epochMs: number): string {
  if (!epochMs) return '';
  return new Date(epochMs).toLocaleTimeString([], {
    hour: '2-digit',
    minute: '2-digit',
    second: '2-digit',
  });
}

function quoteGitArg(arg: string): string {
  if (arg === '') return '""';
  if (/^[A-Za-z0-9_./:@+=,-]+$/.test(arg)) return arg;
  return `"${arg.replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\r?\n/g, '\\n')}"`;
}

export function formatGitCommand(args: string[]): string {
  if (args.length === 0) return 'git';
  return `git ${args.map(quoteGitArg).join(' ')}`;
}

export function formatGitStatusLabel(status: string): { label: string; colorVar: string } {
  switch (status) {
    case 'A':
      return { label: 'Added', colorVar: 'var(--success)' };
    case 'D':
      return { label: 'Deleted', colorVar: 'var(--danger)' };
    case 'R':
      return { label: 'Renamed', colorVar: 'var(--info)' };
    case 'C':
      return { label: 'Copied', colorVar: 'var(--info)' };
    case 'T':
      return { label: 'Type', colorVar: 'var(--warning)' };
    default:
      return { label: 'Modified', colorVar: 'var(--warning)' };
  }
}
