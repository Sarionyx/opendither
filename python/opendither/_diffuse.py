"""Error-diffusion inner loop.

The loop is inherently sequential, so it is compiled with numba when available (~100x faster).
Without numba the same code runs as plain Python on lists. Set OPENDITHER_NO_NUMBA=1 to force
the pure-Python path.
"""
import math
import os
import sys

import numpy as np


def _diffuse_impl(buf, w, h, C, pv, k, dxs, dys, cfs, ne, serpentine, strength, out, e):
    for y in range(h):
        rev = serpentine and (y % 2 == 1)
        for i in range(w):
            x = w - 1 - i if rev else i
            o = (y * w + x) * C
            best = 0
            bestd = math.inf
            for p in range(k):
                d = 0.0
                for c in range(C):
                    dd = buf[o + c] - pv[p * C + c]
                    d += dd * dd
                if d < bestd:
                    bestd = d
                    best = p
            out[y * w + x] = best
            for c in range(C):
                e[c] = (buf[o + c] - pv[best * C + c]) * strength
            for q in range(ne):
                nx = x - dxs[q] if rev else x + dxs[q]
                ny = y + dys[q]
                if nx < 0 or nx >= w or ny >= h:
                    continue
                no = (ny * w + nx) * C
                co = cfs[q]
                for c in range(C):
                    buf[no + c] += e[c] * co


def _riemersma_impl(buf, w, h, C, pv, k, rw, strength, out, q, v):
    """Error carried along a Hilbert curve through a 16-entry weighted queue (spec §7.1)."""
    n = 1
    while n < w or n < h:
        n *= 2
    head = 0
    for d in range(n * n):
        x = 0
        y = 0
        t = d
        s = 1
        while s < n:
            rx = 1 & (t >> 1)
            ry = 1 & (t ^ rx)
            if ry == 0:
                if rx == 1:
                    x = s - 1 - x
                    y = s - 1 - y
                x, y = y, x
            x += s * rx
            y += s * ry
            t >>= 2
            s <<= 1
        if x >= w or y >= h:
            continue
        o = (y * w + x) * C
        for c in range(C):
            acc = 0.0
            for j in range(16):
                acc += rw[j] * q[((head + j) % 16) * C + c]
            v[c] = buf[o + c] + acc
        best = 0
        bestd = math.inf
        for p in range(k):
            dist = 0.0
            for c in range(C):
                dd = v[c] - pv[p * C + c]
                dist += dd * dd
            if dist < bestd:
                bestd = dist
                best = p
        out[y * w + x] = best
        for c in range(C):
            q[head * C + c] = (v[c] - pv[best * C + c]) * strength
        head = (head + 1) % 16


ENGINE = "python"
_fast = _fast_riemersma = None
if os.environ.get("OPENDITHER_NO_NUMBA", "") not in ("1", "true", "yes"):
    try:
        from numba import njit

        # frozen apps (PyInstaller) have no writable source tree for numba's on-disk cache
        _jit = njit(cache=not getattr(sys, "frozen", False), nogil=True)
        _fast = _jit(_diffuse_impl)
        _fast_riemersma = _jit(_riemersma_impl)
        ENGINE = "numba"
    except Exception:  # numba missing or broken: fall back silently
        _fast = _fast_riemersma = None


def diffuse(work, w, h, C, pv, kernel, serpentine, strength):
    """Run error diffusion. `work` is a flat float64 array (modified), `pv` a flat palette array.
    Returns a flat int array of palette indices."""
    divisor, entries = kernel
    dxs = np.array([e[0] for e in entries], dtype=np.int64)
    dys = np.array([e[1] for e in entries], dtype=np.int64)
    cfs = np.array([e[2] / divisor for e in entries], dtype=np.float64)
    k = len(pv) // C
    if _fast is not None:
        out = np.zeros(w * h, dtype=np.int64)
        _fast(work, w, h, C, pv, k, dxs, dys, cfs, len(entries), bool(serpentine), float(strength), out, np.zeros(C))
        return out
    out = [0] * (w * h)
    _diffuse_impl(work.tolist(), w, h, C, pv.tolist(), k, dxs.tolist(), dys.tolist(), cfs.tolist(),
                  len(entries), bool(serpentine), float(strength), out, [0.0] * C)
    return np.array(out, dtype=np.int64)


def riemersma(work, w, h, C, pv, strength):
    """Riemersma dithering. Same conventions as diffuse()."""
    k = len(pv) // C
    rw = np.array([(j + 1) / 136 for j in range(16)])
    if _fast_riemersma is not None:
        out = np.zeros(w * h, dtype=np.int64)
        _fast_riemersma(work, w, h, C, pv, k, rw, float(strength), out, np.zeros(16 * C), np.zeros(C))
        return out
    out = [0] * (w * h)
    _riemersma_impl(work.tolist(), w, h, C, pv.tolist(), k, rw.tolist(), float(strength), out,
                    [0.0] * (16 * C), [0.0] * C)
    return np.array(out, dtype=np.int64)
