#!/usr/bin/env node
/**
 * Bump Graft version across package.json, src-tauri/tauri.conf.json, and
 * src-tauri/Cargo.toml, commit if changed, tag v<version>, and push to origin
 * to trigger the GitHub Release workflow.
 *
 * Usage:
 *   node scripts/release.mjs <version> [--no-push] [--dry-run]
 *   npm run release -- 0.2.0
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

function printHelp() {
  console.log(`
Graft Release Helper

Usage:
  node scripts/release.mjs <version> [options]
  npm run release -- <version> [options]

Examples:
  npm run release -- 0.1.0
  npm run release -- 0.2.0-beta.1

Options:
  --no-push    Create commit & tag locally without pushing to origin
  --dry-run    Print actions without modifying files, committing, or pushing
  -h, --help   Show this help message
`.trim());
}

function runGit(args, { capture = false } = {}) {
  const res = spawnSync('git', args, {
    cwd: ROOT_DIR,
    stdio: capture ? ['ignore', 'pipe', 'pipe'] : 'inherit',
    encoding: 'utf8',
    shell: false,
  });
  if (res.error) {
    console.error(`Failed to run git ${args.join(' ')}: ${res.error.message}`);
    process.exit(1);
  }
  if (res.status !== 0) {
    if (capture && res.stderr) console.error(res.stderr.trim());
    process.exit(res.status ?? 1);
  }
  return capture ? (res.stdout ?? '').trim() : '';
}

function main() {
  const args = process.argv.slice(2);
  let versionArg = null;
  let noPush = false;
  let dryRun = false;

  for (const arg of args) {
    if (arg === '-h' || arg === '--help') {
      printHelp();
      return;
    } else if (arg === '--no-push') {
      noPush = true;
    } else if (arg === '--dry-run') {
      dryRun = true;
    } else if (!arg.startsWith('-') && !versionArg) {
      versionArg = arg;
    } else {
      console.error(`Unknown argument: ${arg}`);
      printHelp();
      process.exit(1);
    }
  }

  if (!versionArg) {
    console.error('Error: Please provide a version (e.g. 0.1.0 or 0.2.0-rc.1).');
    printHelp();
    process.exit(1);
  }

  const version = versionArg.replace(/^v/, '');
  if (!/^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?$/.test(version)) {
    console.error(`Error: Invalid semantic version "${version}". Expected format like 0.1.0.`);
    process.exit(1);
  }
  const tag = `v${version}`;

  const status = runGit(['status', '--porcelain'], { capture: true });
  if (status) {
    console.error('Error: Working tree has uncommitted changes. Commit or stash them first.');
    process.exit(1);
  }

  const existingTag = runGit(['tag', '-l', tag], { capture: true });
  if (existingTag === tag) {
    console.error(`Error: Git tag "${tag}" already exists locally.`);
    process.exit(1);
  }

  const pkgPath = path.join(ROOT_DIR, 'package.json');
  const tauriConfPath = path.join(ROOT_DIR, 'src-tauri', 'tauri.conf.json');
  const cargoTomlPath = path.join(ROOT_DIR, 'src-tauri', 'Cargo.toml');

  const pkg = JSON.parse(fs.readFileSync(pkgPath, 'utf8'));
  const tauriConf = JSON.parse(fs.readFileSync(tauriConfPath, 'utf8'));
  const cargoToml = fs.readFileSync(cargoTomlPath, 'utf8');

  const needsBump =
    pkg.version !== version ||
    tauriConf.version !== version ||
    !new RegExp(`^version\\s*=\\s*"${version.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}"`, 'm').test(
      cargoToml,
    );

  console.log(`Preparing release ${tag}${dryRun ? ' (dry-run)' : ''}...`);

  if (needsBump) {
    console.log(`- Updating version to ${version} in package.json, tauri.conf.json, Cargo.toml`);
    if (!dryRun) {
      pkg.version = version;
      fs.writeFileSync(pkgPath, `${JSON.stringify(pkg, null, 2)}\n`);

      tauriConf.version = version;
      fs.writeFileSync(tauriConfPath, `${JSON.stringify(tauriConf, null, 2)}\n`);

      const updatedCargo = cargoToml.replace(
        /^(version\s*=\s*")[^"]+(")/m,
        `$1${version}$2`,
      );
      fs.writeFileSync(cargoTomlPath, updatedCargo);

      const cargoLockPath = path.join(ROOT_DIR, 'src-tauri', 'Cargo.lock');
      const filesToStage = ['package.json', 'src-tauri/tauri.conf.json', 'src-tauri/Cargo.toml'];
      if (fs.existsSync(cargoLockPath)) {
        const cargoLock = fs.readFileSync(cargoLockPath, 'utf8');
        const updatedLock = cargoLock.replace(
          /(name = "graft"\r?\nversion = ")[^"]+(")/,
          `$1${version}$2`,
        );
        if (updatedLock !== cargoLock) {
          fs.writeFileSync(cargoLockPath, updatedLock);
          filesToStage.push('src-tauri/Cargo.lock');
        }
      }

      runGit(['add', ...filesToStage]);
      runGit(['commit', '-m', `chore(release): ${tag}`]);
    }
  } else {
    console.log(`- Version files already at ${version}; tagging current HEAD`);
  }

  console.log(`- Creating annotated tag ${tag}`);
  if (!dryRun) {
    runGit(['tag', '-a', tag, '-m', `Graft ${tag}`]);
  }

  if (noPush) {
    console.log(`\nTag ${tag} created locally (--no-push). Push with: git push origin main --follow-tags`);
    return;
  }

  console.log(`- Pushing branch and tag ${tag} to origin`);
  if (!dryRun) {
    runGit(['push', 'origin', 'HEAD']);
    runGit(['push', 'origin', tag]);
  }

  console.log(`\nDone! GitHub Actions will now build and publish release ${tag}.`);
}

main();
