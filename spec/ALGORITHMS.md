# OpenDither algorithm specification

This document is the contract every OpenDither implementation (JavaScript, Python, and any future
port) follows. Two implementations given the same image and the same **recipe** must produce the
same pixels. `spec/test-vectors.json` holds SHA-256 hashes of reference outputs; a port is
conformant when it reproduces them.

All arithmetic is IEEE-754 double precision unless stated otherwise. When an expression is written
below, evaluate it in the order written (left to right) so results match bit for bit.

## 1. Recipe (settings)

A recipe is a JSON object. Missing keys take the default.

| key           | type                     | default             | range / values |
|---------------|--------------------------|---------------------|----------------|
| `algorithm`   | string                   | `"floyd-steinberg"` | see §6 |
| `strength`    | number                   | `1`                 | 0 – 2. Error-diffusion amount, or pattern spread for ordered/noise |
| `serpentine`  | boolean                  | `true`              | error diffusion only |
| `seed`        | integer                  | `1`                 | `random` only |
| `scale`       | integer                  | `1`                 | 1 – 64. Pixel size |
| `brightness`  | number                   | `0`                 | -100 – 100 |
| `contrast`    | number                   | `0`                 | -100 – 100 |
| `saturation`  | number                   | `0`                 | -100 – 100 |
| `gamma`       | number                   | `1`                 | 0.1 – 5 |
| `invert`      | boolean                  | `false`             | |
| `colorMode`   | string                   | `"luminance"`       | `"luminance"`, `"rgb"` or `"original"` (keep the image's own colors: pixelate, §9) |
| `palette`     | string or array          | `"1-bit"`           | preset id (`spec/palettes.json`) or array of `"#rrggbb"` / `"#rgb"` strings |
| `adaptive`    | integer                  | `0`                 | 0 = off, 2 – 256 = build palette from the image with median cut (§5) |
| `sharpen`     | number                   | `0`                 | 0 – 100. Unsharp mask before dithering (§4) |
| `ascii`       | boolean                  | `false`             | render as ASCII art (§10) |
| `then`        | array of recipes         | `[]`                | further passes, each applied to the previous output (§11) |

`look` (optional): the id of an entry in `spec/looks.json`. Its `recipe` is applied first and every
other key in the recipe overrides it.

Numbers outside their range are clamped. `scale`, `seed` and `adaptive` are truncated to integers
(`adaptive` of 1 counts as 0).

## 2. Pipeline

(`colorMode: "original"` and `ascii` change steps 3 to 6, see §9 and §10.)

1. **Downscale** by `scale` (§3) → working buffer `W` of RGB doubles, size `w2 × h2`.
2. **Adjust** every pixel of `W` (§4).
3. **Palette**: if `adaptive ≥ 2`, median cut on `W` (§5); otherwise the recipe palette.
4. **Channels**: in `luminance` mode replace each pixel by `L = 0.299*r + 0.587*g + 0.114*b`
   (one channel), and each palette color by the same formula. In `rgb` mode keep three channels.
5. **Dither + quantize** into palette indices (§6–§8).
6. **Upscale** with nearest neighbour: output pixel `(x, y)` takes index
   `I[floor(y/scale) * w2 + floor(x/scale)]`, writes that palette color's RGB, and keeps the
   **source alpha** of pixel `(x, y)`.

## 3. Downscale

`w2 = ceil(w / scale)`, `h2 = ceil(h / scale)`. Working pixel `(bx, by)` is the mean of source pixels
`x ∈ [bx*scale, min((bx+1)*scale, w))`, `y ∈ [by*scale, min((by+1)*scale, h))` per channel
(sum of integer values divided by the pixel count). With `scale = 1` the buffer is the source RGB.

## 4. Adjustments

Applied per pixel to `r, g, b` in this order. Steps whose parameter is at its neutral value are
skipped.

1. brightness `b ≠ 0`: `v = v + b * 2.55`
2. contrast `c ≠ 0`: `k = (100 + c) / 100`, `f = k * k`, `v = (v - 127.5) * f + 127.5`
3. saturation `s ≠ 0`: `L = 0.299*r + 0.587*g + 0.114*b` (from the current values),
   `k = 1 + s / 100`, `v = L + (v - L) * k`
4. gamma `g ≠ 1`: clamp `v` to [0, 255], `ig = 1 / g`, `v = 255 * pow(v / 255, ig)`
5. invert: `v = 255 - v`
6. clamp `v` to [0, 255]
7. sharpen `k > 0` (a second pass over the clamped buffer, reading only pre-sharpen values):
   `blur = sum / 9`, where `sum = 0; sum += v(x+dx, y+dy)` for `dy = -1, 0, 1`, then
   `dx = -1, 0, 1`, coordinates clamped to the image edge; `v = v + (v - blur) * (k / 50)`;
   clamp to [0, 255]

## 5. Adaptive palette (median cut)

1. Samples: let `n = w2*h2`. If `n ≤ 65536`, use every pixel, else every `ceil(n / 65536)`-th
   pixel in raster order starting at index 0.
2. Start with one box holding all samples (in raster order).
3. Repeat while the number of boxes is below `adaptive`:
   - For every box with at least 2 samples, compute per-channel `range = max - min`; the box's
     score is its largest range and its split channel is the lowest channel index (r, g, b) that has
     that range.
   - Pick the box with the highest score (ties: lowest box index). Stop if no box has score > 0.
   - Stable-sort that box's samples by the split channel. Let `m = floor(len / 2)`. The first `m`
     samples replace the box at its index; the rest are appended as a new box.
4. Each box's color is, per channel, `floor(mean + 0.5)` where `mean` is the sum of the box's
   samples in box order, added sequentially, divided by the count.

## 6. Algorithms

| id | group | notes |
|----|-------|-------|
| `threshold` | none | nearest palette color, no dithering |
| `floyd-steinberg`, `false-floyd-steinberg`, `jarvis-judice-ninke`, `stucki`, `burkes`, `sierra`, `sierra-two-row`, `sierra-lite`, `atkinson`, `stevenson-arce`, `fan`, `shiau-fan`, `shiau-fan-2` | error diffusion | §7 |
| `riemersma`, `dot-diffusion` | error diffusion | §7.1, §7.2 |
| `simple-2d`, `horizontal` | error diffusion | §7 |
| `knoll-8` | pattern | §7.3 |
| `bayer-2`, `bayer-4`, `bayer-8`, `bayer-16`, `cluster-4`, `halftone-8`, `lines-h`, `lines-v`, `diagonal`, `blue-noise`, `halftone-16`, `diamond-8`, `square-8`, `cross-8`, `grid-8`, `crosshatch-8`, `zigzag-8`, `spiral-8`, `bricks-8` | ordered | §8 |
| `rings` | ordered | §8, concentric rings around the image centre |
| `random` | noise | seeded hash noise |
| `ign` | noise | interleaved gradient noise |
| `triangular`, `rgb-noise` | noise | §8 |

**Nearest color**: squared Euclidean distance over the active channels, accumulated as
`d = 0; d += dd*dd` per channel in order. Ties go to the lowest palette index.

## 7. Error diffusion

Kernels are lists of `(dx, dy, weight)` with a divisor. The coefficient is `weight / divisor`.

| kernel | divisor | entries `(dx,dy,w)` |
|---|---|---|
| floyd-steinberg | 16 | (1,0,7) (-1,1,3) (0,1,5) (1,1,1) |
| false-floyd-steinberg | 8 | (1,0,3) (0,1,3) (1,1,2) |
| jarvis-judice-ninke | 48 | (1,0,7) (2,0,5) (-2,1,3) (-1,1,5) (0,1,7) (1,1,5) (2,1,3) (-2,2,1) (-1,2,3) (0,2,5) (1,2,3) (2,2,1) |
| stucki | 42 | (1,0,8) (2,0,4) (-2,1,2) (-1,1,4) (0,1,8) (1,1,4) (2,1,2) (-2,2,1) (-1,2,2) (0,2,4) (1,2,2) (2,2,1) |
| burkes | 32 | (1,0,8) (2,0,4) (-2,1,2) (-1,1,4) (0,1,8) (1,1,4) (2,1,2) |
| sierra | 32 | (1,0,5) (2,0,3) (-2,1,2) (-1,1,4) (0,1,5) (1,1,4) (2,1,2) (-1,2,2) (0,2,3) (1,2,2) |
| sierra-two-row | 16 | (1,0,4) (2,0,3) (-2,1,1) (-1,1,2) (0,1,3) (1,1,2) (2,1,1) |
| sierra-lite | 4 | (1,0,2) (-1,1,1) (0,1,1) |
| atkinson | 8 | (1,0,1) (2,0,1) (-1,1,1) (0,1,1) (1,1,1) (0,2,1) |
| stevenson-arce | 200 | (2,0,32) (-3,1,12) (-1,1,26) (1,1,30) (3,1,16) (-2,2,12) (0,2,26) (2,2,12) (-3,3,5) (-1,3,12) (1,3,12) (3,3,5) |
| fan | 16 | (1,0,7) (-2,1,1) (-1,1,3) (0,1,5) |
| shiau-fan | 8 | (1,0,4) (-3,1,1) (-2,1,1) (-1,1,2) |
| shiau-fan-2 | 16 | (1,0,8) (-4,1,1) (-3,1,1) (-2,1,2) (-1,1,4) |
| simple-2d | 2 | (1,0,1) (0,1,1) |
| horizontal | 1 | (1,0,1) |

Rows are processed top to bottom. With `serpentine`, odd rows (`y % 2 == 1`) run right to left and
every `dx` is negated. For each pixel: pick the nearest palette color `p` for the current values
`v`, then for each channel `e = (v - p) * strength` and for each kernel entry inside the image
`buf[neighbor] += e * coef`. Values are **not** clamped during propagation.

### 7.1 Riemersma (`riemersma`)

Pixels are visited along a Hilbert curve. Let `n` be the smallest power of two with `n ≥ w` and
`n ≥ h`. For `d = 0 … n²-1`, compute `(x, y)` with integer arithmetic:

```
x = y = 0; t = d; s = 1
while s < n:
    rx = 1 & (t >> 1);  ry = 1 & (t ^ rx)
    if ry == 0:
        if rx == 1: x = s-1-x; y = s-1-y
        swap(x, y)
    x += s*rx; y += s*ry; t >>= 2; s <<= 1
```

and skip points outside the image. A queue holds the last 16 errors per channel (initially 0),
oldest first, with weights `w_j = (j + 1) / 136` for `j = 0 … 15`. For each pixel and channel:
`acc = 0; acc += w_j * q_j` for `j = 0 … 15`, then `v = buf + acc`. Pick the nearest color `p` for
`v`, push `e = (v - p) * strength` as the newest entry and drop the oldest. `serpentine` is ignored.

### 7.2 Dot diffusion (`dot-diffusion`)

Knuth's 8×8 class matrix, `class(x, y) = CM[y mod 8][x mod 8]`:

```
34 48 40 32 29 15 23 31
42 58 56 53 21  5  7 10
50 62 61 45 13  1  2 18
38 46 54 37 25 17  9 26
28 14 22 30 35 49 41 33
20  4  6 11 43 59 57 52
12  0  3 19 51 63 60 44
24 16  8 27 39 47 55 36
```

For each class `c = 0 … 63`, process its pixels in raster order. Pick the nearest color `p` for the
current `v` and compute `e = (v - p) * strength`. The neighbours are, in this order,
`(-1,-1,1) (0,-1,2) (1,-1,1) (-1,0,2) (1,0,2) (-1,1,1) (0,1,2) (1,1,1)` as `(dx, dy, weight)`.
A neighbour is eligible when it is inside the image and its class is greater than `c`. `W` is the
sum of eligible weights. If `W > 0`, each eligible neighbour gets `buf += e * (weight / W)`.
Same-class pixels are 8 apart, so the order within a class cannot change the result.

### 7.3 Knoll pattern dithering (`knoll-8`)

For each pixel independently (no error leaves the pixel), with `goal = v` and `err = 0` per channel,
build 16 candidates: for `i = 0 … 15`, `attempt = goal + err * strength`, `c_i = nearest(attempt)`,
then `err = err + (goal - p(c_i))`. Stable-sort the candidates by the luminance of their palette
color (`0.299*r + 0.587*g + 0.114*b`; in `luminance` mode the palette value itself). With `B` the
`bayer-8` value at `(x mod 8, y mod 8)`, the pixel takes candidate number `floor(B * 16 / 64)`.

## 8. Ordered and noise dithering

Each pixel gets a threshold `t ∈ [0, 1)`. Every channel becomes `v + (t - 0.5) * strength * spread`,
then the nearest palette color is chosen. `threshold` uses no offset.

**Spread**: for each palette color, the distance to its nearest *other* palette color (Euclidean in
`rgb` mode, absolute luminance difference in `luminance` mode). `spread` is the mean of those
distances (summed in palette order, divided by count), divided by `sqrt(3)` in `rgb` mode. A
one-color palette has spread 0.

**Matrices** (`t = M[y mod n][x mod n]`):

- `bayer-n` (n = 2, 4, 8, 16): `B1 = [[0]]`, `B2k = [[4B, 4B+2], [4B+3, 4B+1]]`;
  `t = (B + 0.5) / n²`.
- Generated matrices rank the `n²` cells by `(f, bayer_n value, y*n + x)` ascending and set
  `t = (rank + 0.5) / n²`. With `X = 2x + 1`, `Y = 2y + 1` (integers):
  - `cluster-4` (n=4): `f = (X - n)² + (Y - n)²`
  - `halftone-8` (n=8): `f = min((X - n)² + (Y - n)², min(X², (2n - X)²) + min(Y², (2n - Y)²))`
  - `lines-h` (n=4): `f = |Y - n|`
  - `lines-v` (n=4): `f = |X - n|`
  - `diagonal` (n=8): `f = |2*((x + y) mod n) + 1 - n|`
  - `halftone-16` (n=16): same `f` as `halftone-8`
  - `diamond-8` (n=8): `f = |X - n| + |Y - n|`
  - `square-8` (n=8): `f = max(|X - n|, |Y - n|)`
  - `grid-8` (n=8): `f = min(|X - n|, |Y - n|)`
  - `cross-8` (n=8): `f = max(|X - n|, |Y - n|) + 2*min(|X - n|, |Y - n|)`
  - `crosshatch-8` (n=8): `f = min(|2*((x + y) mod n) + 1 - n|, |2*((x - y + n) mod n) + 1 - n|)`
  - `zigzag-8` (n=8): with `z = |(x mod n) - n/2|`, `f = |2*((y + z) mod n) + 1 - n|`
  - `spiral-8` (n=8): with `u = X - n`, `v = Y - n`, `r = max(|u|, |v|)` and the clockwise
    position `p = u + r` if `v = -r`, else `2r + v + r` if `u = r`, else `4r + r - u` if `v = r`,
    else `6r + r - v`; `f = r * 8n + p`
  - `bricks-8` (n=8): `a = min(y mod 4, 3 - y mod 4)`, `b = (x + 4*((y div 4) mod 2)) mod 8`,
    `f = min(2a, min(b, 7 - b))`
- `blue-noise` (n=64): ranks `R` are data, stored in `spec/blue-noise-64.txt` as base64 of 4096
  little-endian uint16 values in raster order; `t = (R + 0.5) / 4096`. The table was produced by
  `spec/tools/make_blue_noise.py` (void-and-cluster); implementations embed the data, they do not
  regenerate it.

**Noise**:

- `random`: with 32-bit unsigned arithmetic and
  `lowbias32(x) = x ^= x>>16; x *= 0x7feb352d; x ^= x>>15; x *= 0x846ca68b; x ^= x>>16`,
  `h = lowbias32(lowbias32(lowbias32(seed) ^ y) ^ x)`, `t = h / 2³²`.
- `ign`: `t = fract(52.9829189 * fract(0.06711056*x + 0.00583715*y))`, `fract(v) = v - floor(v)`.
- `rings`: `cx = (w - 1) / 2`, `cy = (h - 1) / 2`, `dx = x - cx`, `dy = y - cy`,
  `d = sqrt(dx*dx + dy*dy)`, `t = fract(d / 8)` (`w, h` of the working buffer).
- `triangular`: `t = (u1 + u2) * 0.5` where `u1` is the `random` value for `seed` and `u2` the
  `random` value for `seed XOR 0x9E3779B9` (both as 32-bit unsigned).
- `rgb-noise`: each channel `c` gets its own threshold, the `random` value for `(seed + c) mod 2³²`.
  In `luminance` mode it equals `random`.

`x, y` are working-buffer coordinates (after downscale).

## 9. Original colors (`colorMode: "original"`)

No palette and no dithering: steps 3 to 5 are skipped and each working pixel keeps its adjusted
color, rounded per channel as `floor(v + 0.5)`. With `scale > 1` this pixelates the image in its own
colors. The reported palette is empty.

## 10. ASCII art (`ascii: true`)

Each character covers an `8·scale × 8·scale` block of the image.

1. Downscale by `S = 8 * scale` instead of `scale` (§3), then adjust (§4). Each working pixel is one
   character cell.
2. Resolve the palette as usual (§2 step 3) unless `colorMode` is `"original"`.
3. Dither the luminance `L` of every cell (§2 step 4 formula, whatever the `colorMode`) against the
   ten levels `255 * i / 9` for `i = 0 … 9`, with the recipe's algorithm. The resulting index picks
   a character from the ramp in `spec/ascii-font.json` (`" .:-=+*#%@"`, lightest first).
4. Colors per cell. Background: black in `original` mode, otherwise the palette color with the
   lowest luminance (first one on ties). Foreground: in `luminance` mode the palette color with the
   highest luminance (first one on ties); in `rgb` mode the nearest palette color (§6) to the cell's
   adjusted RGB; in `original` mode the cell's adjusted color rounded with `floor(v + 0.5)`.
5. Output pixel `(x, y)` lies in cell `(floor(x / S), floor(y / S))` at glyph position
   `gx = floor((x mod S) / scale)`, `gy = floor((y mod S) / scale)`; it takes the foreground color
   when bit `7 - gx` of row `gy` of the glyph is set, else the background. Alpha is the source alpha.
6. Implementations also return the text: one line per cell row, joined with `
`, no trailing newline.

## 11. Layered recipes (`then`)

`then` is a list of recipes applied in order, each to the RGBA output of the previous pass. Each
entry is normalized on its own (it may use `look`); `then` inside an entry is ignored, and only the
first 8 entries are used. The result's palette and text are those of the last pass.
