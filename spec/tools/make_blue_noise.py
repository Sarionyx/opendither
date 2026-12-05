"""Regenerates spec/blue-noise-64.txt with Ulichney's void-and-cluster method.

The output is data: implementations embed the base64 string, they never run this script.
Usage: python spec/tools/make_blue_noise.py
"""
import base64
from pathlib import Path

import numpy as np

N, SIGMA, SEED = 64, 1.5, 7


def kernel():
    d = np.minimum(np.arange(N), N - np.arange(N))  # toroidal distance
    g = np.exp(-(d[:, None] ** 2 + d[None, :] ** 2) / (2 * SIGMA ** 2))
    return g


def main():
    G = kernel()
    shift = lambda p: np.roll(np.roll(G, p[0], 0), p[1], 1)
    rng = np.random.default_rng(SEED)
    B = np.zeros((N, N), bool)
    B.flat[rng.choice(N * N, N * N // 10, replace=False)] = True
    E = np.real(np.fft.ifft2(np.fft.fft2(B) * np.fft.fft2(G)))

    def tightest(B, E):
        return np.unravel_index(np.argmax(np.where(B, E, -np.inf)), B.shape)

    def largest_void(B, E):
        return np.unravel_index(np.argmin(np.where(B, np.inf, E)), B.shape)

    while True:  # make the initial pattern evenly spread
        c = tightest(B, E)
        B[c] = False
        E -= shift(c)
        v = largest_void(B, E)
        B[v] = True
        E += shift(v)
        if v == c:
            break

    rank = np.zeros((N, N), np.uint16)
    ones = int(B.sum())
    B1, E1 = B.copy(), E.copy()
    for r in range(ones - 1, -1, -1):  # phase 1: remove tightest clusters
        c = tightest(B1, E1)
        B1[c] = False
        E1 -= shift(c)
        rank[c] = r
    for r in range(ones, N * N):  # phases 2-3: fill largest voids
        v = largest_void(B, E)
        B[v] = True
        E += shift(v)
        rank[v] = r

    assert sorted(rank.ravel().tolist()) == list(range(N * N))
    out = Path(__file__).resolve().parents[1] / "blue-noise-64.txt"
    out.write_bytes(base64.b64encode(rank.astype("<u2").tobytes()) + b"\n")  # LF on every OS
    print("wrote", out)


if __name__ == "__main__":
    main()
