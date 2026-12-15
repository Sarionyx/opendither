// Runs the cases of spec/tools/differential.py through the JavaScript engine.
//   node test/run-cases.cjs cases.json  -> prints one JSON line per case: {"sha256", "text_sha256"} or {"error"}
'use strict';
const fs = require('fs');
const crypto = require('crypto');
const OD = require('../src/opendither.js');

const hash = (b) => crypto.createHash('sha256').update(b).digest('hex');
for (const c of JSON.parse(fs.readFileSync(process.argv[2], 'utf8'))) {
  let out;
  try {
    if (c.frames) { // a sequence: keyframes, boil and steady (spec §14)
      const h = crypto.createHash('sha256');
      let state = null;
      c.frames.forEach((fr, k) => {
        const img = { data: new Uint8ClampedArray(Buffer.from(fr, 'hex')), width: c.width, height: c.height };
        const r = OD.recipeAt(c.recipe, k / c.fps);
        if (c.boil) r.seed += k;
        const res = OD.dither(img, r);
        state = OD.steady(state, img, res, r.ascii ? 8 * r.scale : r.scale, c.steady);
        h.update(Buffer.from(res.data.buffer, res.data.byteOffset, res.data.byteLength));
      });
      out = { sha256: h.digest('hex') };
    } else {
      const data = new Uint8ClampedArray(Buffer.from(c.rgba, 'hex'));
      const r = OD.recipeAt(c.recipe, c.time || 0);
      const res = OD.dither({ data, width: c.width, height: c.height }, r);
      out = { sha256: hash(Buffer.from(res.data.buffer, res.data.byteOffset, res.data.byteLength)), recipe: r };
      if (res.text !== null) out.text_sha256 = hash(Buffer.from(res.text, 'utf8'));
    }
  } catch (e) {
    out = { error: String(e.message || e) };
  }
  process.stdout.write(JSON.stringify(out) + '\n');
}
