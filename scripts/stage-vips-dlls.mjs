#!/usr/bin/env node
// Stages libvips DLLs next to Windows Cargo targets for tests and local runs.

import fs from 'fs';
import path from 'path';
import { fileURLToPath } from 'url';
import { copyWindowsVipsDlls } from './libvips-windows.mjs';

if (process.platform !== 'win32') {
  process.exit(0);
}

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const targetDirs = [
  path.join(root, 'target', 'release'),
  path.join(root, 'target', 'debug'),
];

try {
  let lastResult = null;
  for (const dir of targetDirs) {
    fs.mkdirSync(dir, { recursive: true });
    lastResult = copyWindowsVipsDlls(dir);
  }
  if (lastResult) {
    console.log(`Staged ${lastResult.count} libvips DLLs from ${lastResult.sourceDir} into target/{release,debug}`);
  }
} catch (err) {
  console.error(err instanceof Error ? err.message : String(err));
  process.exit(1);
}
