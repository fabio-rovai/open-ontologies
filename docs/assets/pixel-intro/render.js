// SPDX-FileCopyrightText: 2026 Fabio Rovai
// SPDX-License-Identifier: MIT

// Renders the pixel intro that opens the README, and the still mark, from intro.js.
//
//   node docs/assets/pixel-intro/render.js                  the three files below
//   node docs/assets/pixel-intro/render.js --mp4 out.mp4    also a video, with the chiptune
//
// Writes docs/assets/pixel-intro.webp (lossless, 960 x 640, looping),
// docs/assets/pixel-logo.svg and docs/assets/pixel-logo.png.
// Needs ffmpeg built with libwebp, and rsvg-convert.
//
// The WebP is the same loop as the video, started on the settled title screen
// instead of on the black frame the intro opens with. A viewer that shows only
// the first frame of an animation then shows the whole mark.
const L = require('./intro.js');
const fs = require('fs'), os = require('os'), path = require('path');
const { execFileSync } = require('child_process');

const ASSETS = path.resolve(__dirname, '..');
const argv = process.argv.slice(2);
const mp4 = argv.includes('--mp4') ? argv[argv.indexOf('--mp4') + 1] : null;
if (argv.includes('--mp4') && !mp4) { console.error('--mp4 needs a file name'); process.exit(2); }

const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'pixel-intro-'));
const ff = (args) => execFileSync('ffmpeg', ['-hide_banner', '-loglevel', 'error', '-y', ...args], { stdio: 'inherit' });

// every frame, as raw RGB
const N = Math.round(L.DUR * L.FPS), FRAME = L.W * L.H * 3;
const fb = new Uint8ClampedArray(L.W * L.H * 4);
const raw = Buffer.alloc(N * FRAME);
for (let f = 0; f < N; f++) {
  L.render(f / L.FPS, fb);
  for (let i = 0, o = f * FRAME; i < fb.length; i += 4) { raw[o++] = fb[i]; raw[o++] = fb[i + 1]; raw[o++] = fb[i + 2]; }
}
const rawArgs = (file) => ['-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', `${L.W}x${L.H}`, '-r', String(L.FPS), '-i', file];

// the README animation: the loop, rotated to start on the title with the prompt lit
const START = 287;   // 9.57 s
const rotated = Buffer.concat([raw.subarray(START * FRAME), raw.subarray(0, START * FRAME)]);
fs.writeFileSync(path.join(tmp, 'loop.rgb'), rotated);
ff([...rawArgs(path.join(tmp, 'loop.rgb')), '-vf', 'scale=960:640:flags=neighbor', '-c:v', 'libwebp_anim', '-lossless', '1',
  '-compression_level', '6', '-loop', '0', path.join(ASSETS, 'pixel-intro.webp')]);

// the still mark: the settled title screen without the prompt, as vector and as raster
L.render(0, fb, { still: true });
const Y0 = 6, Y1 = 136;
fs.writeFileSync(path.join(ASSETS, 'pixel-logo.svg'), L.toSVG(fb, L.W, Y0, Y1) + '\n');
execFileSync('rsvg-convert', ['-w', String(L.W * 5), '-h', String((Y1 - Y0) * 5), '-o', path.join(ASSETS, 'pixel-logo.png'), path.join(ASSETS, 'pixel-logo.svg')]);

// the video: square, triangle and noise voices from the event list in intro.js
if (mp4) {
  const SR = 44100, total = Math.round(L.DUR * SR), pcm = new Float32Array(total);
  let seed = 12345;
  const noise = () => { seed = (seed * 1664525 + 1013904223) >>> 0; return seed / 2147483648 - 1; };
  for (const e of L.SFX) {
    const n = Math.round(e.d * SR), start = Math.round(e.t * SR);
    let ph = 0;
    for (let i = 0; i < n && start + i < total; i++) {
      const u = i / n;
      ph += 2 * Math.PI * (e.f0 + (e.f1 - e.f0) * u) / SR;
      const s = e.w === 'noise' ? noise() : e.w === 'triangle' ? (2 / Math.PI) * Math.asin(Math.sin(ph)) : (Math.sin(ph) >= 0 ? 1 : -1);
      pcm[start + i] += s * e.v * Math.min(1, i / (0.003 * SR)) * Math.pow(1 - u, 1.2);
    }
  }
  let peak = 0;
  for (let i = 0; i < total; i++) peak = Math.max(peak, Math.abs(pcm[i]));
  const wav = Buffer.alloc(44 + total * 2);
  wav.write('RIFF', 0); wav.writeUInt32LE(36 + total * 2, 4); wav.write('WAVEfmt ', 8);
  wav.writeUInt32LE(16, 16); wav.writeUInt16LE(1, 20); wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(SR, 24); wav.writeUInt32LE(SR * 2, 28); wav.writeUInt16LE(2, 32); wav.writeUInt16LE(16, 34);
  wav.write('data', 36); wav.writeUInt32LE(total * 2, 40);
  for (let i = 0; i < total; i++) wav.writeInt16LE(Math.round(Math.max(-1, Math.min(1, pcm[i] * 0.6 / peak)) * 32767), 44 + i * 2);
  fs.writeFileSync(path.join(tmp, 'sound.wav'), wav);
  fs.writeFileSync(path.join(tmp, 'intro.rgb'), raw);
  ff([...rawArgs(path.join(tmp, 'intro.rgb')), '-i', path.join(tmp, 'sound.wav'), '-vf', 'scale=1200:800:flags=neighbor,format=yuv420p',
    '-c:v', 'libx264', '-preset', 'slow', '-crf', '15', '-c:a', 'aac', '-b:a', '160k', '-movflags', '+faststart', '-shortest', mp4]);
}

fs.rmSync(tmp, { recursive: true, force: true });
