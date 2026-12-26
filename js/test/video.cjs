'use strict';
// The web app's MP4 writer and reader (web/video.js): what one writes, the other finds again.
const assert = require('assert');
const V = require('../../web/video.js');

(async () => {
  const sample = (n, i) => new Uint8Array(20 + (i * 7) % 50).fill((n * 100 + i) % 256);
  const video = { kind: 'video', timescale: 25000, width: 64, height: 48, config: new Uint8Array([1, 0x64, 0, 0x33, 255]),
    samples: Array.from({ length: 80 }, (_, i) => ({ data: sample(1, i), duration: 1000, key: i % 50 === 0, pts: i * 1000 })) };
  const audio = { kind: 'audio', timescale: 48000, rate: 48000, channels: 2, codec: 'aac', config: new Uint8Array([0x11, 0x90]),
    samples: Array.from({ length: 150 }, (_, i) => ({ data: sample(2, i), duration: 1024, key: true, pts: i * 1024 })) };
  const file = new Blob(V.muxMp4([video, audio]));
  const t = await V.readTrack(file);
  assert.strictEqual(t.config.codec, 'avc1.640033');
  assert.strictEqual(t.config.codedWidth, 64);
  assert.strictEqual(t.duration, 3.2);
  assert.strictEqual(t.angle, 0);
  assert.strictEqual(t.samples.length, 80);
  for (let i = 0; i < 80; i++) {
    const s = t.samples[i];
    assert.strictEqual(s.key, i % 50 === 0);
    assert.ok(Math.abs(s.time - i / 25) < 1e-9);
    assert.deepStrictEqual(new Uint8Array(await file.slice(s.offset, s.offset + s.size).arrayBuffer()), sample(1, i));
  }
  // damaged or foreign files are refused, never a crash
  const bytes = new Uint8Array(await file.arrayBuffer());
  for (let cut = 0; cut < bytes.length; cut += 97) await V.readTrack(new Blob([bytes.slice(0, cut)])).catch((e) => assert.ok(e instanceof RangeError || e instanceof TypeError));
  assert.strictEqual(await V.readTrack(new Blob(['not a video, only some text'])), null);

  const w = new DataView(await V.wav({ rate: 48000, channels: [new Int16Array([1, -2]), new Int16Array([3, 4])] }).arrayBuffer());
  assert.deepStrictEqual([w.byteLength, w.getUint32(24, true), w.getInt16(44, true), w.getInt16(46, true), w.getInt16(48, true)], [52, 48000, 1, 3, -2]);
  console.log('MP4 and WAV files: ok');
})().catch((e) => { console.error(e); process.exit(1); });
