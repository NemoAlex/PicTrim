#!/usr/bin/env node
// Regenerate the tracked NSH icon and README header after editing design/logo.svg.
// Requires rsvg-convert (brew install librsvg) and Helvetica Neue for the wordmark.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const root = fileURLToPath(new URL('../', import.meta.url));
const logo = readFileSync(new URL('../design/logo.svg', import.meta.url), 'utf8');
const header = `<svg xmlns="http://www.w3.org/2000/svg" width="644" height="260" viewBox="0 0 644 260">
  <g transform="translate(19 45) scale(0.33203125)">${logo}</g>
  <g font-family="Helvetica Neue, Arial, sans-serif">
    <text x="219" y="142" font-size="70" font-weight="500" fill="#13192f">PicTrim</text>
    <text x="222" y="181" font-size="28" fill="#596278">Ultra-fast image processing tool</text>
  </g>
</svg>`;

function render(input, width, output) {
  execFileSync('rsvg-convert', ['--width', String(width), '--output', output], { cwd: root, input });
}

render(logo, 1024, 'assets/icon.png');
render(header, 1288, 'docs/readme/assets/pictrim-logo.png');
