/* OpenDither web app: reading video frames one by one, and writing MP4 files with the browser's own encoders. */
(function (root, factory) {
  var api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.OpenDitherVideo = api;
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  // ------------------------------------------------------------------ MP4 container (ISO 14496-12 and -14)

  function n16(v) { return [v >>> 8 & 255, v & 255]; }
  function n32(v) { return [v >>> 24 & 255, v >>> 16 & 255, v >>> 8 & 255, v & 255]; }
  function cat(parts) {
    parts = parts.map(function (p) { return typeof p === 'string' ? Array.from(p, function (c) { return c.charCodeAt(0); }) : p; });
    var out = new Uint8Array(parts.reduce(function (n, p) { return n + p.length; }, 0)), at = 0;
    parts.forEach(function (p) { out.set(p, at); at += p.length; });
    return out;
  }
  function box(type) {
    var body = cat(Array.prototype.slice.call(arguments, 1));
    return cat([n32(body.length + 8), type, body]);
  }
  function table(rows) { // rows of 32-bit numbers, after their count
    var out = new Uint8Array(4 + rows.length * (rows.length ? rows[0].length : 0) * 4), v = new DataView(out.buffer), at = 4;
    v.setUint32(0, rows.length);
    rows.forEach(function (r) { r.forEach(function (x) { v.setInt32(at, x | 0); at += 4; }); });
    return out;
  }
  function runs(list) { // [a, a, b] -> [[2, a], [1, b]]
    var out = [];
    list.forEach(function (x) { if (out.length && out[out.length - 1][1] === x) out[out.length - 1][0]++; else out.push([1, x]); });
    return out;
  }
  var ZERO4 = [0, 0, 0, 0], MATRIX = [].concat(n32(65536), ZERO4, ZERO4, ZERO4, n32(65536), ZERO4, ZERO4, ZERO4, n32(1 << 30));

  function sampleEntry(t) {
    if (t.kind === 'video') {
      return box('avc1', [0, 0, 0, 0, 0, 0, 0, 1], new Uint8Array(16), n16(t.width), n16(t.height), n32(72 << 16), n32(72 << 16), ZERO4,
        [0, 1], new Uint8Array(32), [0, 24, 255, 255], box('avcC', t.config));
    }
    var head = [[0, 0, 0, 0, 0, 0, 0, 1], new Uint8Array(8), n16(t.channels), n16(16), ZERO4, n32(t.rate * 65536)];
    if (t.codec === 'opus') {
      return box.apply(null, ['Opus'].concat(head, [box('dOps', [0, t.channels], n16(t.skip), n32(t.rate), [0, 0, 0])]));
    }
    var tag = function (id, body) { return cat([[id, body.length], body]); };
    var dec = tag(4, cat([[0x40, 0x15, 0, 0, 0], n32(256000), n32(192000), tag(5, t.config)]));
    return box.apply(null, ['mp4a'].concat(head, [box('esds', ZERO4, tag(3, cat([[0, 0, 0], dec, tag(6, [2])])))]));
  }

  /**
   * The parts of an MP4 file, for a Blob. A track: {kind: 'video', timescale, width, height, config} or
   * {kind: 'audio', timescale, rate, channels, codec, config, skip}, both with samples
   * [{data, duration, key, pts}] in decoding order (times in the track's timescale).
   */
  function muxMp4(tracks) {
    tracks.forEach(function (t) {
      var dts = 0;
      t.chunks = [];
      t.samples.forEach(function (s, i) {
        var c = t.chunks[t.chunks.length - 1], sec = dts / t.timescale;
        s.dts = dts; dts += s.duration;
        // both tracks change place about every second, so players can read them together
        if (!c || sec - c.time >= 1) t.chunks.push(c = { time: sec, first: i, samples: [], size: 0 });
        c.samples.push(s); c.size += s.data.length;
      });
      t.duration = dts;
    });
    var chunks = [].concat.apply([], tracks.map(function (t) { return t.chunks; })).sort(function (a, b) { return a.time - b.time; });
    var length = Math.max.apply(null, tracks.map(function (t) { return (t.duration - (t.skip || 0)) / t.timescale; }));

    function trak(t, i) {
      var shown = Math.round((t.duration - (t.skip || 0)) / t.timescale * 1000), video = t.kind === 'video';
      var keys = [], shifted = t.samples.some(function (s) { return s.pts !== s.dts; });
      t.samples.forEach(function (s, k) { if (s.key) keys.push([k + 1]); });
      var stbl = box('stbl', box('stsd', ZERO4, n32(1), sampleEntry(t)),
        box('stts', ZERO4, table(runs(t.samples.map(function (s) { return s.duration; })))),
        shifted ? box('ctts', [1, 0, 0, 0], table(runs(t.samples.map(function (s) { return s.pts - s.dts; })))) : [],
        video ? box('stss', ZERO4, table(keys)) : [],
        box('stsc', ZERO4, table(t.chunks.map(function (c, k) { return [k + 1, c.samples.length, 1]; }))),
        box('stsz', ZERO4, ZERO4, table(t.samples.map(function (s) { return [s.data.length]; }))),
        box('stco', ZERO4, table(t.chunks.map(function (c) { return [c.offset]; }))));
      return box('trak',
        box('tkhd', [0, 0, 0, 3], ZERO4, ZERO4, n32(i + 1), ZERO4, n32(shown), new Uint8Array(12), video ? [0, 0] : [1, 0], [0, 0], MATRIX,
          n32((t.width || 0) * 65536), n32((t.height || 0) * 65536)),
        box('edts', box('elst', ZERO4, table([[shown, t.skip || 0, 65536]]))),
        box('mdia', box('mdhd', ZERO4, ZERO4, ZERO4, n32(t.timescale), n32(t.duration), [0x55, 0xc4, 0, 0]),
          box('hdlr', ZERO4, ZERO4, video ? 'vide' : 'soun', new Uint8Array(12), 'OpenDither\0'),
          box('minf', video ? box('vmhd', [0, 0, 0, 1], new Uint8Array(8)) : box('smhd', ZERO4, ZERO4),
            box('dinf', box('dref', ZERO4, n32(1), box('url ', [0, 0, 0, 1]))), stbl)));
    }
    var ftyp = box('ftyp', 'isom', n32(512), 'isomiso2avc1mp41');
    var moov = function (base) {
      var at = base;
      chunks.forEach(function (c) { c.offset = at; at += c.size; });
      if (at > 0xffffffff) throw new Error('The video is larger than 4 GB');
      return box.apply(null, ['moov', box('mvhd', ZERO4, ZERO4, ZERO4, n32(1000), n32(Math.round(length * 1000)), n32(65536), [1, 0], new Uint8Array(10),
        MATRIX, new Uint8Array(24), n32(tracks.length + 1))].concat(tracks.map(trak)));
    };
    var head = ftyp.length + moov(0).length + 8, size = chunks.reduce(function (n, c) { return n + c.size; }, 8);
    var parts = [ftyp, moov(head), cat([n32(size), 'mdat'])];
    chunks.forEach(function (c) { c.samples.forEach(function (s) { parts.push(s.data); }); });
    return parts;
  }

  // ------------------------------------------------------------------ encoding

  // timers are slow in a hidden tab, events are not
  function dequeued(enc) { return new Promise(function (r) { enc.addEventListener('dequeue', r, { once: true }); setTimeout(r, 250); }); }
  function copyOf(chunk) { var d = new Uint8Array(chunk.byteLength); chunk.copyTo(d); return d; }
  function bytesOf(b) { return b ? ArrayBuffer.isView(b) ? new Uint8Array(b.buffer, b.byteOffset, b.byteLength).slice() : new Uint8Array(b).slice() : null; }

  /** An H.264 encoder for frames of this size, or null if the browser has none. Sizes are made even. */
  async function openWriter(o) {
    if (typeof VideoEncoder === 'undefined') return null;
    var W = o.width + o.width % 2, H = o.height + o.height % 2, config = null, error = null, samples = [], avcC = null;
    // dithered pictures are nearly noise: they need far more bits than ordinary video
    var bitrate = Math.min(100e6, Math.max(4e6, W * H * o.fps * 0.6));
    for (var codec of ['avc1.640033', 'avc1.640034', 'avc1.4d0033', 'avc1.42e033']) {
      var c = { codec: codec, width: W, height: H, bitrate: Math.round(bitrate), framerate: o.fps, avc: { format: 'avc' } };
      try { if ((await VideoEncoder.isConfigSupported(c)).supported) { config = c; break; } } catch (e) { /* try the next one */ }
    }
    if (!config) return null;
    var STEP = 1000, scale = Math.round(o.fps * STEP);
    var enc = new VideoEncoder({
      output: function (chunk, meta) {
        if (meta && meta.decoderConfig && meta.decoderConfig.description) avcC = bytesOf(meta.decoderConfig.description);
        samples.push({ data: copyOf(chunk), duration: STEP, key: chunk.type === 'key', pts: Math.round(chunk.timestamp * o.fps / 1e6) * STEP });
      },
      error: function (e) { error = e; }
    });
    enc.configure(config);
    var canvas = new OffscreenCanvas(W, H), g = canvas.getContext('2d', { alpha: false }), n = 0, every = Math.max(1, Math.round(o.fps * 2));
    g.imageSmoothingEnabled = false;
    return {
      /** Adds a frame: a canvas, enlarged to the video's size. */
      add: async function (source) {
        g.drawImage(source, 0, 0, o.width, o.height);
        while (enc.encodeQueueSize > 4 && !error) await dequeued(enc);
        if (error) throw error;
        var f = new VideoFrame(canvas, { timestamp: Math.round(n * 1e6 / o.fps), duration: Math.round(1e6 / o.fps) });
        enc.encode(f, { keyFrame: n % every === 0 });
        f.close();
        n++;
      },
      /** The finished file as a Blob. `sound`: {rate, channels: [Int16Array, ...]} or null. */
      finish: async function (sound) {
        await enc.flush();
        if (error) throw error;
        enc.close();
        var tracks = [{ kind: 'video', timescale: scale, width: W, height: H, config: avcC, samples: samples }];
        var audio = sound && sound.channels.length ? await encodeSound(sound, Math.round(n / o.fps * sound.rate)) : null;
        if (audio) tracks.push(audio);
        var blob = new Blob(muxMp4(tracks), { type: 'video/mp4' });
        blob.silent = !!sound && !audio;
        return blob;
      },
      close: function () { if (enc.state !== 'closed') enc.close(); }
    };
  }

  /** The sound as an AAC track (Opus where the browser has no AAC encoder), cut to `length` samples. */
  async function encodeSound(sound, length) {
    if (typeof AudioEncoder === 'undefined') return null;
    var ch = sound.channels.length, total = Math.min(length, sound.channels[0].length), error = null, samples = [], info = null, codec = null;
    for (var id of ['mp4a.40.2', 'opus']) {
      var config = { codec: id, sampleRate: sound.rate, numberOfChannels: ch, bitrate: 192000 };
      try { if ((await AudioEncoder.isConfigSupported(config)).supported) { codec = id; break; } } catch (e) { /* try the next one */ }
    }
    if (!codec || total <= 0) return null;
    var enc = new AudioEncoder({
      output: function (chunk, meta) {
        if (meta && meta.decoderConfig && meta.decoderConfig.description) info = bytesOf(meta.decoderConfig.description);
        samples.push({ data: copyOf(chunk), duration: Math.round((chunk.duration || 0) * sound.rate / 1e6) });
      },
      error: function (e) { error = e; }
    });
    enc.configure(config);
    for (var at = 0; at < total && !error; at += 4800) {
      var m = Math.min(4800, total - at), data = new Int16Array(m * ch);
      sound.channels.forEach(function (c, i) { data.set(c.subarray(at, at + m), i * m); });
      var a = new AudioData({ format: 's16-planar', sampleRate: sound.rate, numberOfFrames: m, numberOfChannels: ch, timestamp: Math.round(at / sound.rate * 1e6), data: data });
      enc.encode(a);
      a.close();
      while (enc.encodeQueueSize > 50 && !error) await dequeued(enc);
    }
    await enc.flush();
    if (error) throw error;
    enc.close();
    var opus = codec === 'opus', dts = 0;
    samples.forEach(function (s) { if (!opus) s.duration = 1024; s.key = true; s.pts = dts; dts += s.duration; });
    return { kind: 'audio', timescale: sound.rate, rate: sound.rate, channels: ch, codec: opus ? 'opus' : 'aac', config: info, samples: samples,
      skip: opus ? (info && info.length > 11 ? info[10] | info[11] << 8 : 312) : 0 };
  }

  // ------------------------------------------------------------------ reading frames

  /** The boxes between two offsets of a DataView: [{type, at, end}]. */
  function boxes(v, at, end) {
    var out = [];
    while (at + 8 <= end) {
      var size = v.getUint32(at), head = 8, type = String.fromCharCode(v.getUint8(at + 4), v.getUint8(at + 5), v.getUint8(at + 6), v.getUint8(at + 7));
      if (size === 1 && at + 16 <= end) { size = Number(v.getBigUint64(at + 8)); head = 16; }
      if (size === 0) size = end - at;
      if (size < head || at + size > end) break;
      out.push({ type: type, at: at + head, end: at + size });
      at += size;
    }
    return out;
  }
  function find(v, box, path) {
    path.split('/').forEach(function (t) { box = box && boxes(v, box.at, box.end).filter(function (b) { return b.type === t; })[0]; });
    return box;
  }

  /** What VideoDecoder needs for a sample entry (H.264, H.265, VP9, AV1), or null. */
  function codecOf(v, entry) {
    var hex = function (n) { return ('0' + n.toString(16)).slice(-2); }, two = function (n) { return ('0' + n).slice(-2); };
    var size = { codedWidth: v.getUint16(entry.at + 24), codedHeight: v.getUint16(entry.at + 26) };
    var inner = boxes(v, entry.at + 78, entry.end), c = null;
    var get = function (t) { c = inner.filter(function (b) { return b.type === t; })[0]; return c && function (i) { return v.getUint8(c.at + i); }; };
    var b, raw = function () { return new Uint8Array(v.buffer.slice(v.byteOffset + c.at, v.byteOffset + c.end)); };
    if ((b = get('avcC'))) return Object.assign(size, { codec: 'avc1.' + hex(b(1)) + hex(b(2)) + hex(b(3)), description: raw() });
    if ((b = get('hvcC'))) {
      var flags = v.getUint32(c.at + 2), turned = 0, limits = '';
      for (var i = 0; i < 32; i++) if (flags >>> i & 1) turned += Math.pow(2, 31 - i);
      for (i = 11; i > 5; i--) if (b(i) || limits) limits = '.' + b(i).toString(16) + limits;
      return Object.assign(size, { codec: entry.type + '.' + ['', 'A', 'B', 'C'][b(1) >> 6] + (b(1) & 31) + '.' + turned.toString(16) + '.' + (b(1) & 32 ? 'H' : 'L') + b(12) + limits, description: raw() });
    }
    if ((b = get('vpcC'))) return Object.assign(size, { codec: 'vp09.' + two(b(4)) + '.' + two(b(5)) + '.' + two(b(6) >> 4) });
    if ((b = get('av1C'))) return Object.assign(size, { codec: 'av01.' + (b(1) >> 5) + '.' + two(b(1) & 31) + (b(2) & 128 ? 'H' : 'M') + '.' + (b(2) & 64 ? b(2) & 32 ? '12' : '10' : '08') });
    return null;
  }

  /** The video track of an MP4 or MOV file: {config, samples: [{offset, size, time, key}], duration, angle}, or null. */
  async function readTrack(file) {
    var at = 0, v = null;
    while (at + 8 <= file.size && !v) {
      var h = new DataView(await file.slice(at, at + 16).arrayBuffer()), size = h.getUint32(0);
      if (size === 1 && h.byteLength >= 16) size = Number(h.getBigUint64(8));
      if (size === 0) size = file.size - at;
      if (size < 8) return null;
      if (h.getUint32(4) === 0x6d6f6f76) { // moov
        if (size > 256e6) return null;
        v = new DataView(await file.slice(at, at + size).arrayBuffer());
      }
      at += size;
    }
    var moov = v && boxes(v, 0, v.byteLength)[0];
    if (!moov) return null;
    var trak = boxes(v, moov.at, moov.end).filter(function (b) {
      var hd = b.type === 'trak' && find(v, b, 'mdia/hdlr');
      return hd && v.getUint32(hd.at + 8) === 0x76696465; // vide
    })[0];
    var stbl = trak && find(v, trak, 'mdia/minf/stbl'), mdhd = trak && find(v, trak, 'mdia/mdhd'), mvhd = find(v, moov, 'mvhd');
    if (!stbl) return null;
    var get = function (t) { return find(v, stbl, t); }, u32 = function (b, i) { return v.getUint32(b.at + 4 + i * 4); };
    var stsd = get('stsd'), stts = get('stts'), stsc = get('stsc'), stsz = get('stsz'), stco = get('stco'), co64 = get('co64'), stss = get('stss'), ctts = get('ctts');
    if (!stsd || !stts || !stsc || !stsz || !(stco || co64) || !u32(stsz, 1)) return null; // fragmented files have empty tables
    var config = codecOf(v, boxes(v, stsd.at + 8, stsd.end)[0]);
    if (!config) return null;
    var scale = v.getUint32(mdhd.at + (v.getUint8(mdhd.at) ? 20 : 12)), whole = v.getUint32(mvhd.at + (v.getUint8(mvhd.at) ? 20 : 12));
    var n = u32(stsz, 1), one = u32(stsz, 0), samples = [], i, k, s = 0;
    // sizes and places
    for (var c = 0, run = 0, chunks = u32(stco || co64, 0); c < chunks && s < n; c++) {
      while (run + 1 < u32(stsc, 0) && u32(stsc, 1 + (run + 1) * 3) <= c + 1) run++;
      var offset = stco ? u32(stco, 1 + c) : Number(v.getBigUint64(co64.at + 8 + c * 8));
      for (k = u32(stsc, 2 + run * 3); k > 0 && s < n; k--, s++) {
        var bytes = one || u32(stsz, 2 + s);
        samples.push({ offset: offset, size: bytes, time: 0, key: !stss });
        offset += bytes;
      }
    }
    // times
    for (i = 0, s = 0, k = 0; i < u32(stts, 0); i++) {
      for (var r = u32(stts, 1 + i * 2); r > 0 && s < samples.length; r--, s++) { samples[s].time = k; k += u32(stts, 2 + i * 2); }
    }
    var length = k / scale, shift = 0;
    if (ctts) for (i = 0, s = 0; i < u32(ctts, 0); i++) for (r = u32(ctts, 1 + i * 2); r > 0 && s < samples.length; r--, s++) samples[s].time += u32(ctts, 2 + i * 2) | 0;
    if (stss) for (i = 0; i < u32(stss, 0); i++) if (samples[u32(stss, 1 + i) - 1]) samples[u32(stss, 1 + i) - 1].key = true;
    // the edit list: what is shown first, and for how long
    var elst = find(v, trak, 'edts/elst');
    if (elst && !v.getUint8(elst.at)) {
      for (i = 0; i < u32(elst, 0); i++) {
        var media = u32(elst, 2 + i * 3) | 0, shown = u32(elst, 1 + i * 3) / whole;
        if (media < 0) { shift += shown; continue; }
        shift -= media / scale;
        length = Math.min(length, shown || length) + Math.max(0, shift + media / scale);
        break; // ponytail: only the first cut of an edited file; others play on from there
      }
    }
    samples.forEach(function (x) { x.time = x.time / scale + shift; });
    var tkhd = find(v, trak, 'tkhd'), m = tkhd.at + (v.getUint8(tkhd.at) ? 52 : 40);
    var angle = Math.round(Math.atan2(v.getInt32(m + 4), v.getInt32(m)) * 180 / Math.PI);
    return { config: config, samples: samples, duration: length, angle: angle };
  }

  /** Decodes the frames of a track in order, as fast as the machine can. */
  function decodeFrames(file, track, draw) {
    var ready = [], next = 0, ended = false, flushing = false, error = null, wake = null, now = null;
    var stir = function () { if (wake) { wake(); wake = null; } };
    var dec = new VideoDecoder({
      output: function (f) { ready.push({ time: f.timestamp / 1e6, image: draw(f, track.angle) }); f.close(); stir(); },
      error: function (e) { error = e; stir(); }
    });
    dec.addEventListener('dequeue', stir);
    dec.configure(track.config);
    // the average rate: files with an uneven one (phones) come out even
    var fps = 30, times = track.samples.map(function (s) { return s.time; }).sort(function (a, b) { return a - b; });
    if (times.length > 1) {
      fps = (times.length - 1) / (times[times.length - 1] - times[0]);
      if (Math.abs(fps - Math.round(fps)) < 0.01) fps = Math.round(fps);
      fps = Math.min(120, Math.max(1, fps));
    }
    return {
      fps: fps,
      count: Math.max(1, Math.round(track.duration * fps)),
      frame: async function (i) {
        var t = (i + 0.5) / fps;
        for (;;) {
          if (error) throw error;
          while (ready.length && ready[0].time <= t) now = ready.shift();
          if (ready.length || ended) {
            var got = now || ready[0];
            if (!got) throw new Error('No picture could be read');
            return new ImageData(new Uint8ClampedArray(got.image.data), got.image.width, got.image.height);
          }
          if (next < track.samples.length && dec.decodeQueueSize < 8) {
            var s = track.samples[next++];
            dec.decode(new EncodedVideoChunk({ type: s.key ? 'key' : 'delta', timestamp: Math.round(s.time * 1e6), data: await file.slice(s.offset, s.offset + s.size).arrayBuffer() }));
            continue;
          }
          if (next >= track.samples.length && !flushing) {
            flushing = true;
            dec.flush().then(function () { ended = true; stir(); }, function (e) { error = e; stir(); });
          }
          if (!ready.length && !ended && !error) await new Promise(function (r) { wake = r; });
        }
      },
      close: function () { if (dec.state !== 'closed') dec.close(); ready = []; }
    };
  }

  /** For the files the decoder cannot open (WebM...): one seek per frame, slower but it reads all the browser plays. */
  async function seekFrames(url, draw) {
    var v = document.createElement('video'), fps = 30, times = [], closed = false;
    var once = function (ev, ms) {
      return new Promise(function (ok, no) {
        if (ms) setTimeout(ok, ms);
        v.addEventListener(ev, ok, { once: true });
        v.addEventListener('error', function () { no(new Error('The video could not be read')); }, { once: true });
      });
    };
    v.muted = true; v.playsInline = true; v.preload = 'auto'; v.src = url;
    await once('loadeddata');
    if (v.requestVideoFrameCallback && !document.hidden) { // the frame rate, from the times of the first frames
      await new Promise(function (done) {
        setTimeout(done, 1500);
        v.addEventListener('ended', done, { once: true });
        v.requestVideoFrameCallback(function next(_, meta) { times.push(meta.mediaTime); if (times.length > 24 || closed) done(); else v.requestVideoFrameCallback(next); });
        v.play().catch(done);
      });
      closed = true;
      v.pause();
      var gaps = times.slice(1).map(function (t, i) { return t - times[i]; }).filter(function (d) { return d > 0; }).sort(function (a, b) { return a - b; });
      // ponytail: a rough rate (30 when too few frames were seen); reading it exactly needs a WebM parser
      if (gaps.length > 5) fps = Math.min(120, Math.max(1, Math.round(1 / gaps[gaps.length >> 1])));
    }
    return {
      fps: fps,
      count: Math.max(1, Math.round(v.duration * fps)),
      frame: async function (i) {
        var done = once('seeked', 10000);
        v.currentTime = Math.min((i + 0.5) / fps, Math.max(0, v.duration - 0.001));
        await done;
        return draw(v, 0);
      },
      close: function () { v.removeAttribute('src'); v.load(); }
    };
  }

  /**
   * Every frame of a video at an even rate, as ImageData of `w` × `h`: {fps, count, frame(i), close()}.
   * Call frame() in order. `video` is the element that already plays the file.
   */
  async function openFrames(file, video, w, h) {
    var canvas = document.createElement('canvas'), g = canvas.getContext('2d', { willReadFrequently: true });
    canvas.width = w; canvas.height = h;
    var draw = function (picture, angle) {
      var side = angle % 180 !== 0, dw = side ? h : w, dh = side ? w : h;
      g.setTransform(1, 0, 0, 1, w / 2, h / 2);
      g.rotate(angle * Math.PI / 180);
      g.drawImage(picture, -dw / 2, -dh / 2, dw, dh);
      return g.getImageData(0, 0, w, h);
    };
    if (typeof VideoDecoder !== 'undefined') {
      var frames = null;
      try {
        var track = await readTrack(file);
        if (track) { // the same colors as the element, which guesses them when the file does not say
          var shown = new VideoFrame(video);
          track.config.colorSpace = shown.colorSpace.toJSON();
          shown.close();
        }
        if (track && (await VideoDecoder.isConfigSupported(track.config)).supported) {
          frames = decodeFrames(file, track, draw);
          await frames.frame(0);
          return frames;
        }
      } catch (e) { if (frames) frames.close(); } // read it the slow way
    }
    return seekFrames(video.src, draw);
  }

  /** 16-bit samples as a WAV file, for an <audio> element. */
  function wav(sound) {
    var ch = sound.channels.length, n = sound.channels[0].length, out = new DataView(new ArrayBuffer(44 + n * ch * 2));
    var put = function (at, text) { for (var i = 0; i < 4; i++) out.setUint8(at + i, text.charCodeAt(i)); };
    put(0, 'RIFF'); out.setUint32(4, 36 + n * ch * 2, true); put(8, 'WAVE'); put(12, 'fmt '); out.setUint32(16, 16, true);
    out.setUint16(20, 1, true); out.setUint16(22, ch, true); out.setUint32(24, sound.rate, true); out.setUint32(28, sound.rate * ch * 2, true);
    out.setUint16(32, ch * 2, true); out.setUint16(34, 16, true); put(36, 'data'); out.setUint32(40, n * ch * 2, true);
    var pcm = new Int16Array(out.buffer, 44);
    sound.channels.forEach(function (c, k) { for (var i = 0; i < n; i++) pcm[i * ch + k] = c[i]; });
    return new Blob([out], { type: 'audio/wav' });
  }

  return { muxMp4: muxMp4, readTrack: readTrack, openWriter: openWriter, openFrames: openFrames, wav: wav };
});
