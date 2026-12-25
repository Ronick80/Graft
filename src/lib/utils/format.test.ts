import { describe, expect, it } from 'vitest';
import { formatGitCommand } from './format';

describe('formatGitCommand', () => {
  it('formats simple git commands without extra quoting', () => {
    expect(formatGitCommand(['checkout', 'feature/login'])).toBe('git checkout feature/login');
    expect(formatGitCommand(['add', '--', 'src/App.svelte'])).toBe('git add -- src/App.svelte');
  });

  it('quotes arguments containing spaces, quotes, or newlines', () => {
    expect(formatGitCommand(['commit', '-m', 'Fix login bug'])).toBe(
      'git commit -m "Fix login bug"',
    );
    expect(formatGitCommand(['commit', '-m', 'Title\n\nBody "quoted"'])).toBe(
      'git commit -m "Title\\n\\nBody \\"quoted\\""',
    );
    expect(formatGitCommand(['add', '--', 'path with spaces/file.ts'])).toBe(
      'git add -- "path with spaces/file.ts"',
    );
  });

  it('handles empty arguments cleanly', () => {
    expect(formatGitCommand(['commit', '-m', ''])).toBe('git commit -m ""');
    expect(formatGitCommand([])).toBe('git');
  });
});
