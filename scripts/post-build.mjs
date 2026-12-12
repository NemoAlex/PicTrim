#!/usr/bin/env node
// Post-build: assembles a self-contained portable release directory with all required shared libraries.

import fs from 'fs';
import os from 'os';
import path from 'path';
import { execFileSync } from 'child_process';
import { fileURLToPath } from 'url';
import { copyWindowsVipsDlls } from './libvips-windows.mjs';
import {
  bundleMacOSDylibs,
  findMacOSAppExecutable,
} from './macos-dylibs.mjs';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const nshOutDir = path.join(root, '.nsh', 'out');
const releaseDir = path.join(root, 'release');
const outDir = path.join(releaseDir, 'PicTrim');
const version = JSON.parse(fs.readFileSync(path.join(root, 'nsh.json'), 'utf8')).version;

fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });

if (process.platform === 'win32') {
  buildWindows();
} else if (process.platform === 'darwin') {
  buildMacOS();
} else {
  console.error(`Unsupported platform: ${process.platform}`);
  process.exit(1);
}

console.log(`\nPortable build ready: ${outDir}`);

// ── Helpers ──────────────────────────────────────────────────────────

function findEntryRecursive(rootDir, predicate) {
  if (!fs.existsSync(rootDir)) return null;
  const queue = [rootDir];
  while (queue.length > 0) {
    const current = queue.shift();
    for (const entry of fs.readdirSync(current, { withFileTypes: true })) {
      const fullPath = path.join(current, entry.name);
      if (predicate(entry, fullPath)) {
        return fullPath;
      }
      if (entry.isDirectory()) {
        queue.push(fullPath);
      }
    }
  }
  return null;
}

function normalizeArch(value) {
  if (value === 'x64') return 'x64';
  if (value === 'arm64') return 'arm64';
  return value;
}

function psQuote(value) {
  return `'${value.replaceAll("'", "''")}'`;
}

// ── Windows ──────────────────────────────────────────────────────────

function findWindowsOutputDir() {
  const candidates = [
    path.join(nshOutDir, 'PicTrim'),
    path.join(nshOutDir, 'windows', 'PicTrim'),
    path.join(nshOutDir, 'windows'),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(path.join(candidate, 'PicTrim.exe'))) {
      return candidate;
    }
  }
  const exePath = findEntryRecursive(
    nshOutDir,
    (entry) => entry.isFile() && entry.name.toLowerCase() === 'pictrim.exe',
  );
  return exePath ? path.dirname(exePath) : null;
}

function buildWindows() {
  const srcDir = findWindowsOutputDir();
  if (!srcDir) {
    console.error('PicTrim.exe not found under .nsh/out. Run "nsh package --target windows" first.');
    process.exit(1);
  }

  fs.cpSync(srcDir, outDir, { recursive: true });

  try {
    const { count, sourceDir } = copyWindowsVipsDlls(outDir);
    console.log(`Copied ${count} DLLs from ${sourceDir}`);
  } catch (err) {
    console.error(err instanceof Error ? err.message : String(err));
    process.exit(1);
  }

  createWindowsZip();
}

function createWindowsZip() {
  const arch = normalizeArch(os.arch());
  const zipPath = path.join(releaseDir, `PicTrim-${version}-Windows-${arch}.zip`);
  fs.rmSync(zipPath, { force: true });

  const command = [
    '$ErrorActionPreference = "Stop";',
    `Compress-Archive -Path ${psQuote(outDir)} -DestinationPath ${psQuote(zipPath)} -Force`,
  ].join(' ');

  execFileSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-Command', command], {
    stdio: 'inherit',
  });
  console.log(`Windows archive ready: ${zipPath}`);
}

// ── macOS ────────────────────────────────────────────────────────────

function findMacOSAppBundle() {
  const candidates = [
    path.join(nshOutDir, 'PicTrim.app'),
    path.join(nshOutDir, 'macos', 'PicTrim.app'),
  ];
  for (const candidate of candidates) {
    if (fs.existsSync(candidate)) {
      return candidate;
    }
  }
  return findEntryRecursive(
    nshOutDir,
    (entry) => entry.isDirectory() && entry.name === 'PicTrim.app',
  );
}

function buildMacOS() {
  const appSrc = findMacOSAppBundle();
  if (!appSrc) {
    console.error('PicTrim.app not found under .nsh/out. Run "nsh package --target macos" first.');
    process.exit(1);
  }

  const appDest = path.join(outDir, 'PicTrim.app');
  execFileSync('cp', ['-R', appSrc, appDest], { stdio: 'inherit' });

  const binary = findMacOSAppExecutable(appDest);
  const frameworksDir = path.join(appDest, 'Contents', 'Frameworks');
  const count = bundleMacOSDylibs(binary, frameworksDir);
  console.log(`Copied, relinked, and verified ${count} external dylibs`);

  execFileSync('codesign', ['--force', '--deep', '--sign', '-', appDest], {
    stdio: 'inherit',
  });
  console.log(`Ad-hoc re-signed local bundle: ${appDest}`);
}
