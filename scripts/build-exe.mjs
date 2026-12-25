#!/usr/bin/env node
/**
 * Build Graft into a Windows executable (.exe).
 *
 * Modes:
 *   Default (no flags)  Builds a standalone portable `release/Graft.exe`
 *                       (runs `tauri build --no-bundle` and stages the binary).
 *   --installer         Also builds the Windows NSIS setup installer (`*-setup.exe`)
 *                       and copies it into `release/`.
 *   --debug             Build a faster unoptimized debug binary instead of release.
 *   --check             Run frontend type-check (`check`) and unit tests (`test`) first.
 *   --out <dir>         Custom output directory (default: `release`).
 *   -h, --help          Show usage instructions.
 */

import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);
const ROOT_DIR = path.resolve(__dirname, '..');

function printHelp() {
  console.log(`
Graft Windows .exe Builder

Usage:
  node scripts/build-exe.mjs [options]
  npm run build:exe [-- options]
  .\\build-exe.cmd [options]

Options:
  --installer     Build both standalone Graft.exe and the NSIS setup installer (.exe)
  --debug         Build a faster debug executable instead of an optimized release build
  --check         Run TypeScript/Svelte type-check and unit tests before building
  --out <dir>     Output directory for built .exe files (default: release)
  -h, --help      Show this help message
`.trim());
}

function parseArgs(argv) {
  const opts = {
    installer: false,
    debug: false,
    check: false,
    outDir: path.join(ROOT_DIR, 'release'),
    help: false,
  };

  for (let i = 0; i < argv.length; i++) {
    const arg = argv[i];
    if (arg === '--installer') {
      opts.installer = true;
    } else if (arg === '--debug') {
      opts.debug = true;
    } else if (arg === '--check') {
      opts.check = true;
    } else if (arg === '--out') {
      const next = argv[++i];
      if (!next) {
        console.error('Error: --out requires a directory path.');
        process.exit(1);
      }
      opts.outDir = path.resolve(ROOT_DIR, next);
    } else if (arg === '-h' || arg === '--help') {
      opts.help = true;
    } else {
      console.error(`Unknown option: ${arg}`);
      printHelp();
      process.exit(1);
    }
  }

  return opts;
}

function buildEnvWithCargo() {
  const env = { ...process.env };
  const cargoBin = path.join(os.homedir(), '.cargo', 'bin');
  const pathKey = Object.keys(env).find((k) => k.toLowerCase() === 'path') || 'PATH';
  const currentPath = env[pathKey] || '';
  if (fs.existsSync(cargoBin) && !currentPath.toLowerCase().includes(cargoBin.toLowerCase())) {
    env[pathKey] = `${cargoBin}${path.delimiter}${currentPath}`;
  }
  return env;
}

function runCommand(command, args, env, label) {
  console.log(`\n==> ${label}`);
  const isWindowsBatch = process.platform === 'win32' && /\.(cmd|bat)$/i.test(command);
  const execCmd = isWindowsBatch ? process.env.ComSpec || 'cmd.exe' : command;
  const execArgs = isWindowsBatch ? ['/d', '/c', command, ...args] : args;

  const result = spawnSync(execCmd, execArgs, {
    cwd: ROOT_DIR,
    env,
    stdio: 'inherit',
    shell: false,
  });

  if (result.error) {
    console.error(`Failed to execute "${command}": ${result.error.message}`);
    process.exit(1);
  }
  if (result.status !== 0) {
    console.error(`\nStep failed with exit code ${result.status}: ${label}`);
    process.exit(result.status ?? 1);
  }
}

function commandExists(command, env) {
  const result = spawnSync(command, ['--version'], {
    cwd: ROOT_DIR,
    env,
    stdio: 'ignore',
    shell: false,
  });
  return !result.error && result.status === 0;
}

function formatBytes(bytes) {
  const mb = bytes / (1024 * 1024);
  return `${mb.toFixed(2)} MB`;
}

function main() {
  const opts = parseArgs(process.argv.slice(2));
  if (opts.help) {
    printHelp();
    return;
  }

  if (process.platform !== 'win32') {
    console.error('Error: build-exe targets Windows (.exe) and must be run on Windows.');
    console.error('For Linux builds, run `npm run tauri build` instead.');
    process.exit(1);
  }

  const env = buildEnvWithCargo();
  const npmCmd = 'npm.cmd';
  const tauriCliJs = path.join(ROOT_DIR, 'node_modules', '@tauri-apps', 'cli', 'tauri.js');

  if (!fs.existsSync(tauriCliJs)) {
    console.error('Error: Local Tauri CLI not found in node_modules. Run `npm install` first.');
    process.exit(1);
  }

  if (!commandExists('cargo', env)) {
    console.error('Error: `cargo` was not found on PATH (also checked %USERPROFILE%\\.cargo\\bin).');
    console.error('Install Rust via https://rustup.rs/ and Visual Studio C++ Build Tools, then retry.');
    process.exit(1);
  }

  const pkg = JSON.parse(fs.readFileSync(path.join(ROOT_DIR, 'package.json'), 'utf8'));
  const tauriConf = JSON.parse(
    fs.readFileSync(path.join(ROOT_DIR, 'src-tauri', 'tauri.conf.json'), 'utf8')
  );
  const productName = tauriConf.productName || 'Graft';
  const version = tauriConf.version || pkg.version || '0.1.0';
  const profile = opts.debug ? 'debug' : 'release';

  console.log(`Building ${productName} v${version} (${profile}${opts.installer ? ' + NSIS installer' : ', standalone .exe'})...`);

  if (opts.check) {
    runCommand(npmCmd, ['run', 'check'], env, 'Type-checking Svelte & TypeScript');
    runCommand(npmCmd, ['run', 'test'], env, 'Running frontend unit tests');
  }

  const tauriArgs = ['build'];
  if (opts.debug) {
    tauriArgs.push('--debug');
  }
  if (opts.installer) {
    tauriArgs.push('--bundles', 'nsis');
  } else {
    tauriArgs.push('--no-bundle');
  }

  runCommand(
    process.execPath,
    [tauriCliJs, ...tauriArgs],
    env,
    `Running Tauri build (${tauriArgs.join(' ')})`
  );

  const targetDir = path.join(ROOT_DIR, 'src-tauri', 'target', profile);
  const builtExe = path.join(targetDir, 'graft.exe');

  if (!fs.existsSync(builtExe)) {
    console.error(`Error: Expected built executable not found at ${builtExe}`);
    process.exit(1);
  }

  fs.mkdirSync(opts.outDir, { recursive: true });

  const outputs = [];
  const stagedExeName = opts.debug ? `${productName}-debug.exe` : `${productName}.exe`;
  const stagedExe = path.join(opts.outDir, stagedExeName);
  fs.copyFileSync(builtExe, stagedExe);
  outputs.push(stagedExe);

  if (opts.installer) {
    const nsisDir = path.join(targetDir, 'bundle', 'nsis');
    if (fs.existsSync(nsisDir)) {
      const setupFiles = fs
        .readdirSync(nsisDir)
        .filter((f) => f.toLowerCase().endsWith('.exe'))
        .sort();
      for (const file of setupFiles) {
        const src = path.join(nsisDir, file);
        const dst = path.join(opts.outDir, file);
        fs.copyFileSync(src, dst);
        outputs.push(dst);
      }
    }
  }

  console.log('\nBuild complete! Generated executable(s):');
  for (const outPath of outputs) {
    const stat = fs.statSync(outPath);
    console.log(`  - ${outPath} (${formatBytes(stat.size)})`);
  }
}

main();
