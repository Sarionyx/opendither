"""Sound effects of a recipe's `audio` (spec §16), bit-exact with the other engines."""
import math

import numpy as np

from .core import MAX_SEED, _clamp, _fract, _normalize_audio, _num, _rnd, lowbias32


def _corrupt(x, p, R, h, c):
    n = len(x)
    B = max(1, R // 16)
    L = max(1, B // 8)
    pos = np.arange(n)
    b = pos // B
    i = pos - b * B
    s = pos - i
    size = np.minimum(B, n - s)
    k = np.arange(n // B + 1)
    hit = (_rnd(h, k, 10) < p * 0.8)[b]
    kind = np.floor(_rnd(h, k, 11) * 5).astype(np.int64)[b]
    back = (np.maximum(0, k - 1 - np.floor(_rnd(h, k, 12) * 8).astype(np.int64)) * B)[b]
    src = np.select([~hit, kind == 1, kind == 2, kind == 3], [pos, s + i % L, s + size - 1 - i, back + i], pos - i % 32)
    return np.where(hit & (kind == 0), 0.0, x[src])


_TWO24 = 16777216
_COS = np.array([math.floor(math.cos(2 * math.pi * i / 1024) * _TWO24 + 0.5) / _TWO24 for i in range(1024)])
_WIN = np.array([math.floor(math.sin(math.pi * (i + 0.5) / 1024) * _TWO24 + 0.5) / _TWO24 for i in range(1024)])
_REV = np.array([int(f"{i:010b}"[::-1], 2) for i in range(1024)])


def _fft(re, im, sign):
    """Radix-2 transform of every row (spec §16 gives the exact operations)."""
    re, im = np.take(re, _REV, axis=1), np.take(im, _REV, axis=1)
    half = 1
    while half < 1024:
        k = np.arange(half) * (512 // half)
        wr, wi = _COS[k], sign * _COS[(k + 768) % 1024]
        r, i = re.reshape(-1, 1024 // (2 * half), 2, half), im.reshape(-1, 1024 // (2 * half), 2, half)
        ar, ai, br, bi = r[:, :, 0], i[:, :, 0], r[:, :, 1], i[:, :, 1]
        tr, ti = br * wr - bi * wi, br * wi + bi * wr
        r[:, :, 1], i[:, :, 1] = ar - tr, ai - ti
        ar += tr
        ai += ti
        half *= 2
    return re, im


def _loss(x, p, R, h, c):
    n = len(x)
    keep = np.arange(513) <= math.floor(512 * (1 - 0.85 * p))
    lim = 0.01 * p * p
    count = -(-n // 512) + 1
    padded = np.zeros((count + 1) * 512)
    padded[512:512 + n] = x
    out = np.zeros_like(padded)
    for first in range(0, count, 512):  # a few seconds at a time, to bound the memory
        f = np.arange(first, min(first + 512, count))
        re = padded[f[:, None] * 512 + np.arange(1024)] * _WIN
        re, im = _fft(re, np.zeros_like(re), -1)
        P = re[:, :513] * re[:, :513] + im[:, :513] * im[:, :513]
        drop = ~(keep & (P >= lim * P.max(axis=1, keepdims=True)))
        drop = np.concatenate([drop, drop[:, 511:0:-1]], axis=1)
        re[drop] = im[drop] = 0
        re, im = _fft(re, im, 1)
        y = re / 1024 * _WIN
        at = first * 512
        out[at + 512:][:len(f) * 512] += y[:, 512:].reshape(-1)  # sums of two terms: the order is free
        out[at:][:len(f) * 512] += y[:, :512].reshape(-1)
    return out[512:512 + n]


def _downsample(x, p, R, h, c):
    i = np.arange(len(x))
    return x[i - i % (1 + math.floor(p * p * R / 1600 + 0.5))]


def _bitcrush(x, p, R, h, c):
    q = 2.0 ** math.floor(13 * p + 0.5)
    return np.floor(x / q + 0.5) * q


def _drive(x, p, R, h, c):
    g = 40 * p * p
    return x * ((1 + g) * (1 - 0.5 * p)) / (1 + np.abs(x) / 32768 * g)


def _swing(t):
    """A smooth wave in [-1, 1] with period 1, made of two parabolas."""
    t = _fract(t)
    return np.where(t < 0.5, 16 * t * (0.5 - t), -16 * (t - 0.5) * (1 - t))


def _robot(x, p, R, h, c):
    return x * (1 - p) + x * _swing(np.arange(len(x)) * 55 / R) * p


def _wobble(x, p, R, h, c):
    i = np.arange(len(x), dtype=np.float64)
    t = np.maximum(0, i - p * R * 0.012 * (0.5 + 0.4 * _swing(i * 0.7 / R) + 0.1 * _swing(i * 6 / R)))
    j = np.floor(t).astype(np.int64)
    return x[j] + (x[np.minimum(j + 1, len(x) - 1)] - x[j]) * (t - j)


def _noise(x, p, R, h, c):
    u = _rnd(h, np.arange(len(x)), 20 + c)
    return x + (u - 0.5) * 6000 * p + np.where(u < 0.0002 * p, 16000 * p, 0)


def _box(x, r):
    """Mean over the samples i - r … i + r, missing ones counting as 0 (sums of integers: exact)."""
    n = len(x)
    total = np.concatenate([[0.0], np.cumsum(x)])
    i = np.arange(n)
    return (total[np.minimum(i + r + 1, n)] - total[np.maximum(i - r, 0)]) / (2 * r + 1)


def _telephone(x, p, R, h, c):
    return x * (1 - p) + (_box(x, R // 12000) - _box(x, R // 800)) * 1.5 * p


def _muffle(x, p, R, h, c):
    return _box(x, math.floor(p * p * R / 700))


def _feedback(x, D, f):
    """y[i] = x[i] + f(y[i - D], y[i - D - 1]), D samples at a time. Returns (y, y delayed by D)."""
    y = np.zeros(len(x) + D + 1)  # y[i] is stored at i + D + 1
    for s in range(0, len(x), D):
        e = min(s + D, len(x))
        y[s + D + 1:e + D + 1] = x[s:e] + f(y[s + 1:e + 1], y[s:e])
    return y[D + 1:], y[1:len(x) + 1]


def _echo(x, p, R, h, c):
    fb = 0.3 + 0.35 * p
    old = _feedback(x, max(1, math.floor(R * 0.28)), lambda a, _: fb * a)[1]
    return x + 0.7 * p * old


def _reverb(x, p, R, h, c):
    g = 0.7 + 0.2 * p
    wet = np.zeros(len(x))
    for s in (0.0297, 0.0371, 0.0411, 0.0437):
        wet += _feedback(x, max(1, math.floor(R * s)) + 23 * c, lambda a, b: g * (a + b) * 0.5)[0]
    for s in (0.005, 0.0017):
        wet = _feedback(wet, max(1, math.floor(R * s)) + 23 * c, lambda a, _: 0.5 * a)[1] - wet
    return x * (1 - 0.3 * p) + wet * 0.15 * p


_EFFECTS = {"corrupt": _corrupt, "loss": _loss, "downsample": _downsample, "bitcrush": _bitcrush, "drive": _drive,
            "robot": _robot, "wobble": _wobble, "noise": _noise, "telephone": _telephone, "muffle": _muffle,
            "echo": _echo, "reverb": _reverb}


def apply_audio(samples, rate, effects, seed=1):
    """Apply a recipe's `audio` effects to int16 `samples` of shape (n, channels). Returns a new array."""
    out = np.array(samples, dtype=np.int16)
    h = lowbias32(int(_clamp(math.trunc(_num(seed, 1)), -MAX_SEED, MAX_SEED)) & 0xFFFFFFFF)
    if len(out):
        for c in range(out.shape[1]):
            for name, amount in _normalize_audio(effects).items():
                y = _EFFECTS[name](out[:, c].astype(np.float64), amount / 100, rate, h, c)
                out[:, c] = np.clip(np.floor(y + 0.5), -32768, 32767)
    return out
