// Behavioural checks that don't depend on exact hashes.
'use strict';
const assert = require('assert');
const OD = require('../src/opendither.js');

function flat(w, h, v) {
  const d = new Uint8ClampedArray(w * h * 4);
  for (let i = 0; i < d.length; i += 4) { d[i] = d[i + 1] = d[i + 2] = v; d[i + 3] = 255; }
  return { data: d, width: w, height: h };
}
const mean = (r) => { let s = 0; for (let i = 0; i < r.data.length; i += 4) s += r.data[i]; return s / (r.data.length / 4); };

let n = 0;
function test(name, fn) { fn(); n++; console.log('ok  ', name); }

test('every algorithm outputs only palette colors and keeps mid-gray near 50%', () => {
  for (const a of OD.algorithms) {
    const r = OD.dither(flat(256, 256, 128), { algorithm: a.id });
    for (let i = 0; i < r.data.length; i += 4) assert.ok(r.data[i] === 0 || r.data[i] === 255, a.id);
    // threshold and isolines are not tone-preserving by design
    if (a.id !== 'threshold' && a.id !== 'isolines') assert.ok(Math.abs(mean(r) - 128) < 20, `${a.id} mean ${mean(r)}`);
  }
});

test('matrices are permutations of (k+0.5)/n²', () => {
  for (const id of ['bayer-2', 'bayer-4', 'bayer-8', 'bayer-16', 'cluster-4', 'halftone-8', 'lines-h', 'lines-v', 'diagonal', 'blue-noise', 'halftone-16', 'diamond-8', 'square-8', 'cross-8', 'grid-8', 'crosshatch-8', 'zigzag-8', 'spiral-8', 'bricks-8',
    'bayer-32', 'ordered-3', 'cluster-8', 'lines-h-8', 'lines-v-8', 'anti-diagonal', 'dots-offset-8', 'donut-8', 'star-8', 'triangle-8', 'weave-8', 'waves-16', 'scales-16', 'bubbles-16', 'stairs-8', 'heart-16']) {
    const m = OD.getMatrix(id), seen = new Set();
    for (const t of m.t) seen.add(Math.round(t * m.n * m.n - 0.5));
    assert.strictEqual(seen.size, m.n * m.n, id);
  }
});

test('pixel scale makes square blocks and keeps size', () => {
  const r = OD.dither(flat(10, 7, 100), { algorithm: 'bayer-4', scale: 4 });
  assert.strictEqual(r.width, 10); assert.strictEqual(r.height, 7);
  for (let y = 0; y < 7; y++) for (let x = 0; x < 10; x++) {
    const a = (y * 10 + x) * 4, b = ((y - (y % 4)) * 10 + (x - (x % 4))) * 4;
    assert.strictEqual(r.data[a], r.data[b]);
  }
});

test('adaptive palette has requested size', () => {
  const img = flat(32, 32, 0);
  for (let i = 0; i < img.data.length; i += 4) { img.data[i] = i % 255; img.data[i + 1] = (i / 7) % 255; }
  const r = OD.dither(img, { adaptive: 6, colorMode: 'rgb' });
  assert.strictEqual(r.palette.length, 6);
});

test('palette parsing', () => {
  assert.deepStrictEqual(OD.parseColor('#fa0'), [255, 170, 0]);
  assert.deepStrictEqual(OD.resolvePalette('#000, #fff'), [[0, 0, 0], [255, 255, 255]]);
  assert.strictEqual(OD.resolvePalette('ega-16').length, 16);
});

test('built-in palettes match spec/palettes.json', () => {
  const spec = JSON.parse(require('fs').readFileSync(require('path').join(__dirname, '..', '..', 'spec', 'palettes.json'), 'utf8'));
  assert.deepStrictEqual(OD.palettes, spec);
});

test('embedded blue-noise table matches spec', () => {
  const spec = require('fs').readFileSync(require('path').join(__dirname, '..', '..', 'spec', 'blue-noise-64.txt'), 'utf8').trim();
  assert.ok(require('fs').readFileSync(require('path').join(__dirname, '..', 'src', 'opendither.js'), 'utf8').includes("'" + spec + "'"));
});

test('looks match spec/looks.json and act as an overridable base', () => {
  const spec = JSON.parse(require('fs').readFileSync(require('path').join(__dirname, '..', '..', 'spec', 'looks.json'), 'utf8'));
  assert.deepStrictEqual(OD.looks, spec);
  const s = OD.normalizeSettings({ look: 'newspaper', contrast: -5 });
  assert.strictEqual(s.algorithm, 'halftone-8'); assert.strictEqual(s.contrast, -5);
});

test('hostile recipes are bounded or ignored', () => {
  assert.throws(() => OD.resolvePalette(new Array(257).fill('#000')));
  assert.throws(() => OD.parseColor('red; background: url(x)'));
  const s = OD.normalizeSettings(JSON.parse('{"algorithm": "<script>", "scale": 1e9, "__proto__": {"invert": true}}'));
  assert.strictEqual(s.algorithm, 'floyd-steinberg'); assert.strictEqual(s.scale, 64);
  assert.strictEqual({}.invert, undefined); // no prototype pollution
});

test('ascii font matches spec, original mode keeps colors, then is bounded', () => {
  const spec = JSON.parse(require('fs').readFileSync(require('path').join(__dirname, '..', '..', 'spec', 'ascii-font.json'), 'utf8'));
  assert.strictEqual(OD.asciiChars, spec.chars); assert.deepStrictEqual(OD.asciiGlyphs, spec.glyphs);
  assert.strictEqual(OD.asciiRamp, spec.ramp); assert.strictEqual(spec.glyphs.length, 95);
  const r = OD.dither(flat(16, 16, 77), { colorMode: 'original', scale: 4 });
  assert.deepStrictEqual(r.palette, []); assert.strictEqual(r.data[0], 77);
  const a = OD.dither(flat(32, 16, 200), { ascii: true });
  assert.strictEqual(a.text.split('\n').length, 2);
  assert.strictEqual(OD.normalizeSettings({ then: new Array(20).fill({ ascii: true, then: [{}] }) }).then.length, 8);
});

test('chars, lowpoly and layers are normalized and bounded', () => {
  assert.strictEqual(OD.normalizeSettings({ chars: 'aé' }).chars, ' .:-=+*#%@');
  assert.strictEqual(OD.normalizeSettings({ chars: 'x'.repeat(100) }).chars.length, 64);
  assert.strictEqual(OD.normalizeSettings({ lowpoly: 1 }).lowpoly, 0);
  assert.strictEqual(OD.normalizeSettings({ lowpoly: 999 }).lowpoly, 64);
  const s = OD.normalizeSettings({ layers: new Array(20).fill({ select: 'nope', group: 99, recipe: { layers: [{}], then: [{}] } }) });
  assert.strictEqual(s.layers.length, 8);
  assert.strictEqual(s.layers[0].select, 'luminance'); assert.strictEqual(s.layers[0].group, 3);
  assert.deepStrictEqual(s.layers[0].recipe.layers, []); assert.deepStrictEqual(s.layers[0].recipe.then, []);
  assert.strictEqual(OD.normalizeSettings({ layers: [{ select: 'hue' }] }).layers[0].max, 360);
});

test('detectGroups finds the colors of a two-color image', () => {
  const img = flat(8, 8, 0);
  for (let i = 0; i < 32; i++) img.data[i * 4] = 255;
  assert.deepStrictEqual(OD.detectGroups(img, 2).sort(), ['#000000', '#ff0000']);
});

console.log(`${n} sanity tests passed`);
