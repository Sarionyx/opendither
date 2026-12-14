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
    const data = new Uint8ClampedArray(Buffer.from(c.rgba, 'hex'));
    const res = OD.dither({ data, width: c.width, height: c.height }, c.recipe);
    out = { sha256: hash(Buffer.from(res.data.buffer, res.data.byteOffset, res.data.byteLength)) };
    if (res.text !== null) out.text_sha256 = hash(Buffer.from(res.text, 'utf8'));
  } catch (e) {
    out = { error: String(e.message || e) };
  }
  process.stdout.write(JSON.stringify(out) + '\n');
}
