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
    then: [{ algorithm: 'bayer-2', colorMode: 'rgb', palette: 'ega-16' }] }
);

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
    cases: run()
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
  console.log(`${ref.cases.length - fail}/${ref.cases.length} vectors match`);
  process.exit(fail ? 1 : 0);
}
