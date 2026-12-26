// Generates / checks spec/test-vectors.json.
//   node test/vectors.cjs           -> check
//   node test/vectors.cjs --write   -> regenerate (only when the spec intentionally changes)
'use strict';
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');
const OD = require('../src/opendither.js');

const VECTORS = path.join(__dirname, '..', '..', 'spec', 'test-vectors.json');

function testImage(w, h) {
  const data = new Uint8ClampedArray(w * h * 4);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w; x++) {
      const i = (y * w + x) * 4;
      data[i] = Math.floor((x * 255) / (w - 1));
      data[i + 1] = Math.floor((y * 255) / (h - 1));
      data[i + 2] = (x * x + 3 * x * y) % 256;
      data[i + 3] = 255 - ((x * y) % 64);
    }
  }
  return { data, width: w, height: h };
}

const CASES = [];
for (const a of OD.algorithms) CASES.push({ algorithm: a.id });
CASES.push(
  { algorithm: 'floyd-steinberg', serpentine: false },
  { algorithm: 'atkinson', strength: 0.6, palette: 'gray-4' },
  { algorithm: 'floyd-steinberg', colorMode: 'rgb', palette: 'ega-16' },
  { algorithm: 'stucki', colorMode: 'rgb', palette: 'vapor', strength: 0.8 },
  { algorithm: 'bayer-8', colorMode: 'rgb', palette: 'rgb-8', scale: 3 },
  { algorithm: 'halftone-8', palette: 'newsprint', scale: 2 },
  { algorithm: 'atkinson', colorMode: 'rgb', adaptive: 8 },
  { algorithm: 'bayer-4', colorMode: 'rgb', adaptive: 5, scale: 2 },
  { algorithm: 'jarvis-judice-ninke', brightness: 20, contrast: 30, saturation: -20, gamma: 1.4, invert: true },
  { algorithm: 'random', seed: 42, strength: 1.5, palette: 'sunset' },
  { algorithm: 'ign', colorMode: 'rgb', palette: ['#102030', '#f0e0d0', '#ff0055'] },
  { algorithm: 'sierra', brightness: -35, contrast: 60, gamma: 0.7, colorMode: 'rgb', palette: 'pocket-green', scale: 5 },
  { algorithm: 'atkinson', sharpen: 60 },
  { algorithm: 'blue-noise', colorMode: 'rgb', palette: 'riso', sharpen: 100, scale: 2 },
  { algorithm: 'riemersma', colorMode: 'rgb', adaptive: 6, strength: 0.8 },
  { algorithm: 'dot-diffusion', palette: 'gray-4', contrast: 25, sharpen: 30 },
  { algorithm: 'knoll-8', colorMode: 'rgb', palette: 'ega-16' },
  { algorithm: 'knoll-8', colorMode: 'rgb', adaptive: 6, strength: 0.6, scale: 2 },
  { algorithm: 'rgb-noise', colorMode: 'rgb', palette: 'rgb-8', seed: 7 },
  { algorithm: 'triangular', colorMode: 'rgb', palette: 'vapor', seed: 3, strength: 1.4 },
  { algorithm: 'rings', colorMode: 'rgb', palette: 'sunset', scale: 3 },
  { algorithm: 'spiral-8', palette: 'cyanotype', contrast: 20 },
  { colorMode: 'original', scale: 4 },
  { colorMode: 'original', scale: 3, contrast: 30, sharpen: 50 },
  { ascii: true },
  { ascii: true, algorithm: 'bayer-4', palette: 'phosphor' },
  { ascii: true, colorMode: 'rgb', palette: 'ega-16', algorithm: 'atkinson' },
  { ascii: true, colorMode: 'original', algorithm: 'threshold' },
  { ascii: true, scale: 2, colorMode: 'rgb', adaptive: 4, algorithm: 'knoll-8' },
  { colorMode: 'original', scale: 4, then: [{ algorithm: 'halftone-8', palette: 'newsprint' }] },
  { look: 'newspaper', then: [{ ascii: true, colorMode: 'original' }, { colorMode: 'rgb', palette: 'vapor', algorithm: 'bayer-4' }] },
  // v0.3.0
  { algorithm: 'rgb-halftone', colorMode: 'rgb', palette: 'rgb-8' },
  { algorithm: 'floyd-noise', colorMode: 'rgb', palette: 'ega-16', seed: 9, serpentine: false },
  { algorithm: 'floyd-blue', palette: 'gray-4', strength: 0.7 },
  { algorithm: 'edge-floyd', colorMode: 'rgb', adaptive: 6 },
  { algorithm: 'pixel-sort-v', colorMode: 'rgb', adaptive: 8, brightness: 20 },
  { algorithm: 'row-shift', colorMode: 'rgb', palette: 'vapor', seed: 11 },
  { algorithm: 'clouds', colorMode: 'rgb', palette: 'sunset', seed: 4 },
  { algorithm: 'vortex', palette: 'cyanotype', scale: 2 },
  { algorithm: 'z-order', colorMode: 'rgb', palette: 'cga', strength: 0.9 },
  { algorithm: 'engrave', colorMode: 'rgb', palette: 'riso', contrast: 30 },
  { algorithm: 'knoll-4', colorMode: 'rgb', adaptive: 5 },
  { ascii: true, chars: ' .oO0@#' },
  { ascii: true, chars: ' /H4SX_IM8#0', colorMode: 'original', algorithm: 'bayer-4' },
  { ascii: true, chars: 'abé', palette: 'amber' },
  { colorMode: 'original', lowpoly: 6 },
  { colorMode: 'original', lowpoly: 9, seed: 3, scale: 2 },
  { lowpoly: 5, colorMode: 'rgb', palette: 'vapor', algorithm: 'bayer-4' },
  { colorMode: 'original', brightness: -100, layers: [
    { select: 'luminance', min: 150, max: 255, recipe: { ascii: true, chars: ' #0/H4SX', colorMode: 'original' } },
    { select: 'luminance', min: 200, max: 40, recipe: { algorithm: 'bayer-4', palette: 'phosphor', scale: 2 } }] },
  { algorithm: 'atkinson', layers: [{ select: 'edge', min: 12, recipe: { colorMode: 'original', scale: 3 } }] },
  { algorithm: 'threshold', layers: [{ select: 'hue', min: 300, max: 90, recipe: { algorithm: 'halftone-8', colorMode: 'rgb', palette: 'rgb-8' } }] },
  { colorMode: 'original', scale: 4, layers: [
    { select: 'group', groups: 3, group: 0, recipe: { algorithm: 'sunburst', palette: 'sunset' } },
    { select: 'group', groups: 3, group: 2, recipe: { ascii: true, palette: 'amber' } },
    { select: 'group', groups: 5, group: 4, recipe: { look: 'newspaper' } }],
    then: [{ algorithm: 'bayer-2', colorMode: 'rgb', palette: 'ega-16' }] },
  // v0.5.0: fixed group colors, keyframes (rendered at time 0)
  { colorMode: 'original', scale: 2, layers: [
    { select: 'group', colors: ['#ff0000', ' #0F0 ', 'nope', 7, '#123456'], group: 1, recipe: { algorithm: 'bayer-4', palette: 'phosphor' } },
    { select: 'group', colors: ['#000', '#fff'], group: 5, recipe: { ascii: true, palette: 'amber' } }] },
  { algorithm: 'atkinson', keyframes: [{ time: 0, set: { scale: 3, contrast: 40, palette: 'sunset', colorMode: 'rgb' } },
    { time: 2, set: { scale: 9 } }] }
);

// Sequences (spec §14): frame k of the test image has its left half (x < 32) moved right by 2k
// pixels, wrapping: pixel (x, y) takes ((x - 2k) mod 32, y). Each frame renders the recipe at
// t = k / fps, adds k to the seed with boil, then applies steady. Hash = sha256 of all frames' RGBA.
const SEQUENCES = [
  { settings: { scale: 2, keyframes: [{ time: 1, ease: 'ease-in-out', set: { scale: 6, brightness: 40 } },
    { time: 1.5, set: { algorithm: 'bayer-4', palette: 'sunset' } }] }, anim: {} },
  { settings: { colorMode: 'rgb', palette: 'ega-16', loop: true, keyframes: [
    { time: 0.5, ease: 'ease-out', set: { contrast: 60, gamma: 2 } }, { time: 1, ease: 'step', set: { contrast: -20 } }] }, anim: {} },
  { settings: { colorMode: 'original', keyframes: [{ time: 2, ease: 'ease-in', set: { lowpoly: 12, seed: 50, saturation: 80 } }] }, anim: {} },
  { settings: { algorithm: 'atkinson', colorMode: 'rgb', palette: 'vapor' }, anim: { steady: 4 } },
  { settings: { algorithm: 'random', scale: 2 }, anim: { boil: true, steady: 2 } },
  { settings: { ascii: true, colorMode: 'original' }, anim: { steady: 8 } },
  { settings: { colorMode: 'original', layers: [{ select: 'group', colors: ['#ff0000', '#00ff00', '#0000ff'], group: 1,
    recipe: { algorithm: 'bayer-4', palette: 'phosphor' } }], keyframes: [{ time: 1, set: { scale: 4 } }] }, anim: { steady: 1 } }
];
const FRAMES = 8, FPS = 4;

// Sound (spec §16): two channels of 16-bit samples made from integers.
const SOUND_LENGTH = 30000;
function testSound() {
  const a = new Int16Array(SOUND_LENGTH), b = new Int16Array(SOUND_LENGTH);
  for (let i = 0; i < SOUND_LENGTH; i++) {
    a[i] = Math.abs(i * 7 % 800 - 400) * 60 - 12000 + (i * i) % 4001;
    b[i] = i % 12000 < 5000 ? (Math.abs(i * 37 % 400 - 200) - 100) * 320 : 0;
  }
  return [a, b];
}
const SOUNDS = [];
for (const e of OD.audioEffects) for (const [rate, v] of [[44100, 100], [8000, 37.5]]) SOUNDS.push({ rate, seed: 1, audio: { [e.id]: v } });
SOUNDS.push(
  { rate: 48000, seed: -7, audio: Object.fromEntries(OD.audioEffects.map((e) => [e.id, 50])) },
  { rate: 22050, seed: 42, audio: { reverb: '30', corrupt: 250, nope: 10, echo: -5, noise: true, drive: null } }
);
function soundHash(c) {
  const out = OD.applyAudio(testSound(), c.rate, c.audio, c.seed), all = Buffer.alloc(SOUND_LENGTH * 4);
  for (let i = 0; i < SOUND_LENGTH; i++) { all.writeInt16LE(out[0][i], i * 4); all.writeInt16LE(out[1][i], i * 4 + 2); }
  return crypto.createHash('sha256').update(all).digest('hex');
}

function frameOf(img, k) {
  const { width: w, height: h } = img, data = new Uint8ClampedArray(img.data);
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < 32; x++) {
      const sx = (((x - 2 * k) % 32) + 32) % 32, i = (y * w + x) * 4, j = (y * w + sx) * 4;
      for (let c = 0; c < 4; c++) data[i + c] = img.data[j + c];
    }
  }
  return { data, width: w, height: h };
}

function runSequence(img, seq) {
  const hash = crypto.createHash('sha256');
  let state = null;
  for (let k = 0; k < FRAMES; k++) {
    const frame = frameOf(img, k), r = OD.recipeAt(seq.settings, k / FPS);
    if (seq.anim.boil) r.seed += k;
    const res = OD.dither(frame, r);
    if (seq.anim.steady) state = OD.steady(state, frame, res, r, seq.anim.steady);
    hash.update(Buffer.from(res.data.buffer, res.data.byteOffset, res.data.byteLength));
  }
  return hash.digest('hex');
}

function sha(res) {
  return crypto.createHash('sha256').update(Buffer.from(res.data.buffer, res.data.byteOffset, res.data.byteLength)).digest('hex');
}

function run() {
  const img = testImage(64, 48);
  return CASES.map((settings) => {
    const res = OD.dither(img, settings), out = { settings, sha256: sha(res) };
    if (res.text !== null) out.text_sha256 = crypto.createHash('sha256').update(res.text, 'utf8').digest('hex');
    return out;
  });
}

if (process.argv.includes('--write')) {
  const out = {
    description: 'Reference outputs. Image: 64x48 RGBA, r=floor(x*255/63), g=floor(y*255/47), b=(x*x+3*x*y)%256, a=255-((x*y)%64). Hash = sha256 of output RGBA bytes.',
    width: 64,
    height: 48,
    cases: run(),
    sequences_description: 'Frame k (0-' + (FRAMES - 1) + ') at ' + FPS + ' fps: the left half (x < 32) of the image moved right by 2k pixels, wrapping. ' +
      'Each frame: recipe at t = k / fps (spec 14.1), seed + k with boil, steady (14.3). Hash = sha256 of every frame\'s RGBA, in order.',
    frames: FRAMES,
    fps: FPS,
    sequences: SEQUENCES.map((seq) => Object.assign({}, seq, { sha256: runSequence(testImage(64, 48), seq) })),
    sounds_description: 'Sound effects (spec 16) on ' + SOUND_LENGTH + ' stereo samples: left = |i*7 % 800 - 400|*60 - 12000 + i*i % 4001, ' +
      'right = (|i*37 % 400 - 200| - 100)*320 where i % 12000 < 5000, else 0. Hash = sha256 of the interleaved 16-bit little-endian result.',
    sound_length: SOUND_LENGTH,
    sounds: SOUNDS.map((c) => Object.assign({}, c, { sha256: soundHash(c) }))
  };
  fs.writeFileSync(VECTORS, JSON.stringify(out, null, 2) + '\n');
  console.log(`wrote ${out.cases.length} vectors to ${VECTORS}`);
} else {
  const ref = JSON.parse(fs.readFileSync(VECTORS, 'utf8'));
  const img = testImage(ref.width, ref.height);
  let fail = 0;
  for (const c of ref.cases) {
    const res = OD.dither(img, c.settings);
    const text = res.text === null ? undefined : crypto.createHash('sha256').update(res.text, 'utf8').digest('hex');
    if (sha(res) !== c.sha256 || text !== c.text_sha256) { fail++; console.log('FAIL', JSON.stringify(c.settings)); }
  }
  for (const q of ref.sequences) {
    if (runSequence(img, q) !== q.sha256) { fail++; console.log('FAIL sequence', JSON.stringify(q)); }
  }
  for (const c of ref.sounds) if (soundHash(c) !== c.sha256) { fail++; console.log('FAIL sound', JSON.stringify(c)); }
  const total = ref.cases.length + ref.sequences.length + ref.sounds.length;
  console.log(`${total - fail}/${total} vectors match (${ref.sequences.length} sequences, ${ref.sounds.length} sounds)`);
  process.exit(fail ? 1 : 0);
}
