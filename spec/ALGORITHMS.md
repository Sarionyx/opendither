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
| `seed`        | integer                  | `1`                 | -2⁵³ – 2⁵³ (9007199254740992). Noise, glitch and low-poly |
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
| `chars`       | string                   | `" .:-=+*#%@"`      | ASCII ramp, lightest first: 2 – 64 printable ASCII characters (§10) |
| `lowpoly`     | integer                  | `0`                 | 0 = off, 2 – 64 = triangle size in working pixels (§12, experimental) |
| `then`        | array of recipes         | `[]`                | further passes, each applied to the previous output (§11) |
| `layers`      | array of layers          | `[]`                | regions of the image restyled with their own recipe (§13) |
| `keyframes`   | array of keyframes       | `[]`                | values that change over time, for videos and animations (§14.1) |
| `loop`        | boolean                  | `false`             | repeat the keyframes (§14.1) |
| `audio`       | object                   | `{}`                | sound effects of a video: effect id → amount, 0 – 100 (§16) |

`look` (optional): the id of an entry in `spec/looks.json`. Its `recipe` is applied first and every
other key in the recipe overrides it.

Recipes come from files, links, the command line and the MCP server, so every engine reads a value
of the wrong type the same way. "Spaces" below means leading and trailing spaces, tabs, CR and LF.

- **Numbers** (`strength`, `seed`, `scale`, …, and a layer's `min`, `max`, `groups`, `group`): a
  JSON number; `true` / `false` as 1 / 0; or a string that, without its spaces, is a decimal number
  `[+-]D[.D][(e|E)[+-]D]` or `[+-].D[(e|E)[+-]D]` (D: one or more of `0`–`9`). Anything else — null,
  a list, an object, any other string — or a value that is not finite means the default.
- **Booleans** (`serpentine`, `invert`, `ascii`, `loop`): `true` / `false`; a number (0 is false); or a
  string, false when, without its spaces and in ASCII lower case, it is `false`, `0`, `off`, `no` or
  empty, and true otherwise. Null, a list or an object means the default.
- **Strings** (`algorithm`, `colorMode`, `chars`, `look`, a layer's `select`, a keyframe's `ease`): any other type, or an
  unknown value, means the default.
- **Objects** (`audio`): any other type means `{}`. Unknown effects and amounts of 0 are dropped.
- **Lists** (`then`, `layers`, `keyframes`): any other type means `[]`; entries that are not objects
  are dropped. (A layer's `colors` is a list of colors, read as §13 says.)

Numbers outside their range are clamped. `scale`, `seed`, `adaptive` and `lowpoly` are truncated to
integers (`adaptive` and `lowpoly` of 1 count as 0). `chars` keeps only characters with codes 32 – 126,
then its first 64; fewer than 2 left means the default.

## 2. Pipeline

(`colorMode: "original"` and `ascii` change steps 3 to 6, see §9 and §10.)

1. **Downscale** by `scale` (§3) → working buffer `W` of RGB doubles, size `w2 × h2`.
2. **Adjust** every pixel of `W` (§4), then apply low-poly if `lowpoly ≥ 2` (§12).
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
4. gamma `g ≠ 1`: once per recipe, with `ig = 1 / g`, build the table
   `T[i] = floor(255 * pow(i / 255, ig) * 65536 + 0.5) / 65536` for `i = 0 … 255`, and let `T[256] = T[255]`.
   Then clamp `v` to [0, 255], `i = floor(v)`, `v = T[i] + (T[i + 1] - T[i]) * (v - i)`.
   (`pow` is the one function math libraries round differently. Rounding its 256 results to 1/65536
   makes a difference in the last bit almost never reach the table, so engines stay bit-exact.)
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
| `simple-2d`, `horizontal`, `vertical`, `diagonal-1d`, `wide-fan`, `cross-diffusion` | error diffusion | §7 |
| `rain`, `streaks`, `crisscross` | error diffusion | §7 |
| `floyd-noise`, `floyd-blue`, `edge-floyd` | error diffusion | §7.4 |
| `spiral-scan`, `z-order` | error diffusion | §7.1 queue along another path |
| `knoll-8`, `knoll-4` | pattern | §7.3 |
| `engrave`, `isolines` | pattern | §8 |
| `bayer-2`, `bayer-4`, `bayer-8`, `bayer-16`, `bayer-32`, `ordered-3`, `cluster-4`, `cluster-8`, `halftone-8`, `lines-h`, `lines-v`, `lines-h-8`, `lines-v-8`, `diagonal`, `anti-diagonal`, `blue-noise`, `halftone-16`, `diamond-8`, `square-8`, `cross-8`, `grid-8`, `crosshatch-8`, `zigzag-8`, `spiral-8`, `bricks-8`, `dots-offset-8`, `donut-8`, `star-8`, `triangle-8`, `weave-8`, `waves-16`, `scales-16`, `bubbles-16`, `stairs-8`, `heart-16` | ordered | §8 |
| `rings`, `sunburst`, `vortex`, `ripples` | ordered | §8, around the image centre |
| `rgb-halftone` | ordered | §8, one shifted screen per channel |
| `random` | noise | seeded hash noise |
| `ign` | noise | interleaved gradient noise |
| `triangular`, `rgb-noise`, `value-noise`, `clouds`, `block-noise`, `line-noise`, `column-noise`, `r2`, `truchet`, `cells`, `marble`, `brushed`, `zebra` | noise | §8 |
| `pixel-sort-h`, `pixel-sort-v`, `row-shift`, `column-shift`, `block-shift`, `wave-shift`, `melt` | glitch | §7.5 |

These were designed for OpenDither: `wide-fan`, `cross-diffusion`, `edge-floyd` (after
Eschbach–Knox edge enhancement), `spiral-scan`, `engrave`, `isolines`, `dots-offset-8`, `donut-8`,
`star-8`, `triangle-8`, `weave-8`, `waves-16`, `sunburst`, `vortex`, `rgb-halftone`, `clouds`,
`block-noise`, `line-noise`, `column-noise`, `row-shift` and every algorithm added in 0.5 (`rain` to
`melt` in `spec/algorithms.json`). The others follow published methods
(`r2` is Roberts' R2 sequence, `pixel-sort-*` the pixel-sorting glitch technique).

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
| vertical | 1 | (0,1,1) |
| diagonal-1d | 1 | (1,1,1) |
| wide-fan | 32 | (1,0,10) (2,0,4) (-3,1,2) (-2,1,3) (-1,1,5) (0,1,6) (1,1,2) |
| cross-diffusion | 4 | (1,0,1) (2,0,1) (0,1,1) (0,2,1) |
| rain | 8 | (0,1,4) (0,2,2) (0,3,1) (1,1,1) |
| streaks | 8 | (1,0,3) (2,0,2) (3,0,1) (4,0,1) (0,1,1) |
| crisscross | 4 | (-2,1,1) (-1,1,1) (1,1,1) (2,1,1) |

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

and skip points outside the image. (`spiral-scan` and `z-order` use the same queue along another
path, below.) A queue holds the last 16 errors per channel (initially 0),
oldest first, with weights `w_j = (j + 1) / 136` for `j = 0 … 15`. For each pixel and channel:
`acc = 0; acc += w_j * q_j` for `j = 0 … 15`, then `v = buf + acc`. Pick the nearest color `p` for
`v`, push `e = (v - p) * strength` as the newest entry and drop the oldest. `serpentine` is ignored.

**`z-order`**: same `n`; for `d = 0 … n²-1`, `x` is made of the even bits of `d` (bit `2i` of `d`
becomes bit `i` of `x`) and `y` of the odd bits (bit `2i+1` becomes bit `i`); points outside are
skipped.

**`spiral-scan`**: rings `k = 0, 1, …` with `x0 = k`, `y0 = k`, `x1 = w-1-k`, `y1 = h-1-k`, until
`x0 > x1` or `y0 > y1`. Each ring visits the top row `y0` for `x = x0 … x1`, then the right column
`x1` for `y = y0+1 … y1`, then, if `y1 > y0`, the bottom row `y1` for `x = x1-1` down to `x0`, then,
if `x1 > x0`, the left column `x0` for `y = y1-1` down to `y0+1`.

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
`knoll-4` is the same with the `bayer-4` value at `(x mod 4, y mod 4)` and candidate `floor(B * 16 / 16)`.

### 7.4 Threshold-modulated and edge-enhanced diffusion

`floyd-noise`, `floyd-blue` and `edge-floyd` run Floyd–Steinberg (§7, kernel and `serpentine` as for
`floyd-steinberg`), but the color is picked for a shifted value while the error still uses `v`:
`p = nearest(v + o)` per channel, then `e = (v - p) * strength`.

- `floyd-noise`: `o = (t - 0.5) * spread * 0.5` with `t` the `random` value (§8) at `(x, y)`.
- `floyd-blue`: the same with `t` from the `blue-noise` matrix.
- `edge-floyd`: before diffusing, keep a copy `a` of the buffer and compute its 3×3 box blur `blur`
  (sum order and edge clamping as §4 step 7, `blur = sum / 9`); `o = (a - blur) * 2`.

`spread` is defined in §8.

### 7.5 Glitch (`pixel-sort-*`, `*-shift`, `melt`)

The buffer is rearranged, then dithered with Floyd–Steinberg exactly as `floyd-steinberg`.
The key of a pixel is its value in `luminance` mode, and `0.299*r + 0.587*g + 0.114*b` in `rgb` mode.

- `pixel-sort-h`: in each row, find the maximal runs of consecutive pixels whose key is `≥ 64`.
  Stable-sort each run by key, ascending; all channels of a pixel move together.
- `pixel-sort-v`: the same on columns, top to bottom.
- `row-shift`: rows are grouped in bands of 4 (`b = floor(y / 4)`). With
  `u = lowbias32(lowbias32(lowbias32(seed) ^ b) ^ 1) / 2³²` (§8), a band moves by
  `s = floor(u * w / 4)` if `u ≥ 0.5`, else `s = 0`: pixel `(x, y)` takes the value of
  `((x - s) mod w, y)` (non-negative modulo) from the unshifted buffer.

The next ones also give each pixel the value of another one. `R(i, j)` is the `random` value (§8) at the
integer point `(i, j)`; coordinates wrap with a non-negative modulo unless stated.

- `column-shift`: like `row-shift` with columns: `u = R(floor(x / 4), 1)`, `s = floor(u * h / 4)` if
  `u ≥ 0.5`, else 0; takes `(x, y - s)`.
- `wave-shift`: takes `(x - |y mod 64 - 32| + 16, y)`.
- `melt`: takes `(x, max(0, y - floor(R(floor(x / 2), 2) * R(floor(x / 16), 3) * h / 2)))`.
- `block-shift`: with `i = floor(x / 16)`, `j = floor(y / 16)`: if `R(i, j) ≥ 0.6`, takes
  `(x + floor(R(i + 1000, j) * 65) - 32, y + floor(R(i, j + 1000) * 17) - 8)`, else `(x, y)`.

## 8. Ordered and noise dithering

Each pixel gets a threshold `t ∈ [0, 1)`. Every channel becomes `v + (t - 0.5) * strength * spread`,
then the nearest palette color is chosen. `threshold` uses no offset.

**Spread**: for each palette color, the distance to its nearest *other* palette color (Euclidean in
`rgb` mode, absolute luminance difference in `luminance` mode). `spread` is the mean of those
distances (summed in palette order, divided by count), divided by `sqrt(3)` in `rgb` mode. A
one-color palette has spread 0.

**Matrices** (`t = M[y mod n][x mod n]`):

- `bayer-n` (n = 2, 4, 8, 16, 32): `B1 = [[0]]`, `B2k = [[4B, 4B+2], [4B+3, 4B+1]]`;
  `t = (B + 0.5) / n²`.
- `ordered-3` (n=3): `M = [[0, 7, 3], [6, 5, 2], [4, 1, 8]]`, `t = (M + 0.5) / 9`.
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
  - `bayer-32` uses the Bayer rule above. With `u = X - n`, `v = Y - n`:
  - `cluster-8` (n=8): `f = u² + v²`
  - `lines-h-8` (n=8): `f = |v|`; `lines-v-8` (n=8): `f = |u|`
  - `anti-diagonal` (n=8): `f = |2*((x - y + n) mod n) + 1 - n|`
  - `dots-offset-8` (n=8): the smallest `(X - cx)² + (Y - cy)²` over the centres `(8, 4)`, `(0, 12)`,
    `(16, 12)`, `(8, 20)`, `(0, -4)`, `(16, -4)`
  - `donut-8` (n=8): `f = |u² + v² - 32|`
  - `star-8` (n=8): with `a = |u|`, `b = |v|`: `f = 4*min(min(a, b), |a - b|) + max(a, b)`
  - `triangle-8` (n=8): `f = max(2*|u| + v, -2*v)`
  - `weave-8` (n=8): if `(x div 4 + y div 4) mod 2 = 0`, `f = |2*(y mod 4) + 1 - 4|`, else
    `f = |2*(x mod 4) + 1 - 4|`
  - `waves-16` (n=16): `s = floor(((x mod 16) - 8)² / 8)`, `f = |2*((y + s) mod 16) + 1 - 16|`
  - `scales-16` (n=16): `a = 2*((x + 8*(y div 8)) mod 16) - 15`, `b = 2*(y mod 8) + 1`,
    `f = |a² + b² - 160|`
  - `bubbles-16` (n=16): `f = |(u² + v²) mod 128 - 64|`
  - `stairs-8` (n=8): `f = |2*((x + 2*(y div 2)) mod 8) - 7|`
  - `heart-16` (n=16): with `b = 4 - v`, `f = (u² + b² - 100)³ - 10*u²*b³`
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
- `rgb-halftone`: channel `c` reads the `halftone-8` matrix at `((x + 3c) mod 8, (y + 5c) mod 8)`.
  In `luminance` mode it equals `halftone-8`.
- `sunburst` and `vortex`: `dx`, `dy`, `d` as for `rings`. The pseudo-angle `q ∈ [0, 4)` is `0` when
  `dx = dy = 0`; otherwise, if `dy ≥ 0`: `q = dy / (dx + dy)` when `dx ≥ 0`, else
  `q = 1 - dx / (-dx + dy)`; if `dy < 0`: `q = 2 - dy / (-dx - dy)` when `dx < 0`, else
  `q = 3 + dx / (dx - dy)`. `sunburst`: `t = fract(q * 8)`. `vortex`: `t = fract(d / 8 + q / 4)`.
- `value-noise`: with `R(i, j)` the `random` value (above) at integer point `(i, j)` and spacing
  `S = 8`: `i = floor(x / S)`, `j = floor(y / S)`, `fx = (x - S*i) / S`, `fy = (y - S*j) / S`,
  `sx = fx*fx*(3 - 2*fx)`, `sy = fy*fy*(3 - 2*fy)`, `a = R(i,j) + (R(i+1,j) - R(i,j)) * sx`,
  `b = R(i,j+1) + (R(i+1,j+1) - R(i,j+1)) * sx`, `t = a + (b - a) * sy`.
- `clouds`: `t = (4*N1 + 2*N2 + N3) / 7`, where `N1`, `N2`, `N3` are `value-noise` with spacing 32,
  16, 8 and seeds `seed`, `seed + 1`, `seed + 2` (mod 2³²).
- `block-noise`: the `random` value at `(floor(x / 4), floor(y / 4))`.
- `line-noise`: the `random` value at `(0, y)`. `column-noise`: the `random` value at `(x, 0)`.
- `r2`: `t = fract(0.5 + x * 0.7548776662466927 + y * 0.5698402909980532)`.
- `engrave`: with `K` the pixel's key (§7.5), `t` is the `crosshatch-8` value if `K < 85`, the
  `diagonal` value if `K < 170`, else the `lines-h` value.
- `isolines`: `t = fract(K / 32)`, `K` the pixel's key.
- `ripples`: with `dy` as for `rings` and `D(a, b) = sqrt(a*a + b*b)`,
  `t = (fract(D(x - w / 4, dy) / 12) + fract(D(x - w * 3 / 4, dy) / 12)) * 0.5`.
- `marble`: `t = fract(4 * V)`, `zebra`: `t = fract((y + 24 * V) / 8)`, where `V` is `value-noise` with
  spacing 32.
- `brushed`: with `i = floor(x / 16)`: `a = R(i, y)`, `t = a + (R(i + 1, y) - a) * ((x - 16*i) / 16)`.
- `truchet`: `ux = x mod 8 + 0.5`, `uy = y mod 8 + 0.5`; if `R(floor(x / 8), floor(y / 8)) < 0.5`,
  `ux = 8 - ux`; `t = min(|min(D(ux, uy), D(8 - ux, 8 - uy)) - 4| * 0.375, 0.999999)`.
- `cells`: each 16 × 16 cell `(i, j)` has a point at `((i + R(i, j)) * 16, (j + R'(i, j)) * 16)`, `R'`
  being `R` with `seed + 1` (cells left of or above the picture have negative `i`, `j`, read as 32-bit
  unsigned in the hash). `b` is the smallest squared distance `dx*dx + dy*dy` from `(x, y)` to the points
  of the 3 × 3 cells around it; `t = b / (b + 46)`.

`x, y` are working-buffer coordinates (after downscale).

## 9. Original colors (`colorMode: "original"`)

No palette and no dithering: steps 3 to 5 are skipped and each working pixel keeps its adjusted
color, rounded per channel as `floor(v + 0.5)`. With `scale > 1` this pixelates the image in its own
colors. The reported palette is empty.

## 10. ASCII art (`ascii: true`)

Each character covers an `8·scale × 8·scale` block of the image. The ramp is `chars` (default
`" .:-=+*#%@"`, lightest first); `N` is its length. Glyphs come from `spec/ascii-font.json`, which
holds one 8×8 glyph for every character with code 32 – 126.

1. Downscale by `S = 8 * scale` instead of `scale` (§3), then adjust (§4). Each working pixel is one
   character cell.
2. Resolve the palette as usual (§2 step 3) unless `colorMode` is `"original"`.
3. Dither the luminance `L` of every cell (§2 step 4 formula, whatever the `colorMode`) against the
   `N` levels `255 * i / (N - 1)` for `i = 0 … N-1`, with the recipe's algorithm. The resulting index
   picks a character of the ramp.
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

## 12. Low-poly (`lowpoly`, experimental)

With `c = lowpoly ≥ 2`, the adjusted buffer `W` (`w2 × h2`) is replaced by flat triangles.

1. **Mesh**: `gw = ceil(w2 / c)`, `gh = ceil(h2 / c)`, vertices `(i, j)` for `i = 0 … gw`,
   `j = 0 … gh`. With `hv = lowbias32(lowbias32(lowbias32(seed) ^ j) ^ i)` (32-bit, §8) and
   `J = floor(c / 3)`: `jx = (hv & 0xFFFF) mod (2J + 1) - J` if `0 < i < gw`, else 0;
   `jy = (hv >> 16) mod (2J + 1) - J` if `0 < j < gh`, else 0. In doubled units the vertex is
   `VX = 2*(i*c + jx)`, `VY = 2*(j*c + jy)`.
2. **Quads**: quad `(i, j)` (`i < gw`, `j < gh`) has corners `A = (i, j)`, `B = (i+1, j)`,
   `C = (i, j+1)`, `D = (i+1, j+1)`. With `hq = lowbias32(hv of vertex (i, j))`, its triangles are
   `(A, B, D)` then `(A, D, C)` if `hq & 1 = 0`, else `(A, B, C)` then `(B, D, C)`. Triangle id is
   `2*(j*gw + i) + t`, `t` its position (0 or 1).
3. **Assignment**: the pixel `(x, y)` is the point `P = (2x + 1, 2y + 1)`. Try the quad
   `(floor(x / c), floor(y / c))` first, then its neighbours for `dj = -1 … 1`, `di = -1 … 1`
   (skipping `(0, 0)` and quads outside the mesh), each quad's triangles in order. The pixel belongs
   to the first triangle `(V0, V1, V2)` with `e0 = cross(V1 - V0, P - V0)`, `e1 = cross(V2 - V1, P - V1)`,
   `e2 = cross(V0 - V2, P - V2)` all `≥ 0` or all `≤ 0` (`cross(a, b) = a.x*b.y - a.y*b.x`, integers).
   A pixel in no triangle keeps its value.
4. **Fill**: each triangle's color is, per channel, the mean of its pixels (summed in raster order,
   divided by the count). Every assigned pixel takes its triangle's color.

The rest of the pipeline then runs on the new `W` (so `colorMode: "original"` gives flat low-poly).

## 13. Layers (`layers`)

A layer restyles part of the image with its own recipe. Each entry is an object:

| key      | default       | meaning |
|----------|---------------|---------|
| `select` | `"luminance"` | `"luminance"`, `"edge"`, `"hue"` or `"group"` |
| `min`    | 0             | lower bound (0 – 255; hue 0 – 360) |
| `max`    | 255 (hue 360) | upper bound |
| `groups` | 4             | `group` only: number of color groups to detect, 2 – 16 |
| `group`  | 0             | `group` only: which group, 0 – `groups-1` |
| `colors` | `[]`          | `group` only: fixed group colors, so the groups stay the same in every frame of a video |
| `recipe` | `{}`          | the layer's recipe (normalized on its own; its `layers` and `then` are ignored) |

Only the first 8 layers are used; entries that are not objects are skipped.

`colors` keeps, in order, its first 16 entries that are valid colors (a `"#rrggbb"` or `"#rgb"`
string, §1 `palette`), written as lower-case `"#rrggbb"`; anything else is dropped, and a value that is
not a list means `[]`. When `colors` is not empty, `groups` becomes its length and `group` is clamped
again to `0 – groups-1`. Apps that detect groups store the detected colors here, so a layer keeps
following the same colors as they move through a video.

1. The base output `R` is one pass of the recipe itself (§2–§10). Then for each layer in order:
2. Run one pass of the layer's recipe on the **source** image → `O`. Let `S = 8 * scale` if the layer
   recipe has `ascii`, else `scale` (the layer recipe's). Downscale the source by `S` (§3, no
   adjustments) → cells `M`.
3. Select cells. Range test: if `min ≤ max`, `min ≤ v ≤ max`; otherwise `v ≥ min` or `v ≤ max`.
   - `luminance`: `v = 0.299*r + 0.587*g + 0.114*b` of the cell.
   - `edge`: with `p(x, y)` the cell luminance (coordinates clamped to the grid),
     `gx = (p(x+1,y-1) + 2*p(x+1,y) + p(x+1,y+1)) - (p(x-1,y-1) + 2*p(x-1,y) + p(x-1,y+1))`,
     `gy = (p(x-1,y+1) + 2*p(x,y+1) + p(x+1,y+1)) - (p(x-1,y-1) + 2*p(x,y-1) + p(x+1,y-1))`,
     `v = (|gx| + |gy|) / 8`.
   - `hue`: `mx`, `mn` the largest and smallest of `r, g, b`, `d = mx - mn`. If `d < 8` the cell is
     never selected. Otherwise `h = (g - b) / d` (plus 6 if negative) when `mx = r`, else
     `h = (b - r) / d + 2` when `mx = g`, else `h = (r - g) / d + 4`; `v = 60 * h`.
   - `group`: the groups are the layer's `colors` if it has any, otherwise the median cut (§5) of the
     source at scale 1 with `groups` boxes. The cell is selected when its nearest group color (§6, RGB)
     has index `group`.
4. Every output pixel `(x, y)` whose cell `(floor(x / S), floor(y / S))` is selected takes the RGB of
   `O` at `(x, y)`; alpha stays the source alpha.

After the layers, `then` (§11) runs on the composite. The reported palette and text are the base
pass's.

## 14. Animation

A recipe can change over time in two ways. **Keyframes** are part of the recipe, so an animated look
travels with it like any other recipe. The **animation settings** (sound, beat, boil, steady) are
chosen in the apps and the CLI for one render.

Every frame has a time `t` in seconds: `i / fps` for frame `i` of a video; the sum of the earlier
frames' delays for an animated GIF; and the time since playback started for the camera or a still
image redrawn live. A still image exported as an animation of `D` seconds (by default the last
keyframe's time) at `fps` frames per second has `n = round(D * fps)` frames if the recipe loops, else
`n + 1` (at least 1), at `t = i / fps`. A frame's recipe is
built in this order: keyframes at `t` (§14.1), then the sound or beat (§14.2), then boil. After the
frame is rendered, steady frames may keep parts of the previous output (§14.3).

### 14.1 Keyframes (`keyframes`, `loop`)

`keyframes` is a list of objects; only its first 64 entries are used, and entries that are not
objects are skipped. Each keyframe has:

| key    | default    | meaning |
|--------|------------|---------|
| `time` | 0          | seconds, 0 – 3600 |
| `ease` | `"linear"` | how the values move towards this keyframe: `"linear"`, `"ease-in"`, `"ease-out"`, `"ease-in-out"` or `"step"` |
| `set`  | `{}`       | the recipe values at this time |

In `set`, only these keys are kept, and other keys are dropped:

- **Moving keys**, which glide from one keyframe to the next: `strength`, `seed`, `scale`,
  `brightness`, `contrast`, `saturation`, `gamma`, `sharpen`, `lowpoly`. A value is read as a number
  (§1); if it can't be, the key is dropped. It is then clamped to the key's range (§1), without
  truncating it to an integer.
- **Switching keys**, which change at the keyframe's time: `algorithm`, `colorMode`, `palette`,
  `invert`, `ascii`, `chars`, `serpentine`. A value is read the way a recipe reads it (§1): the kept
  value is that key of the normalized recipe `{key: value}`.

A `set` that is not an object means `{}`. The normalized keyframes are sorted by `time`, stably (equal
times keep their list order), and the normalized recipe shows them with `time`, `ease` and `set` (its
keys in the order of the two lists above). Keyframes apply only to the top-level recipe: inside `then`
and layer recipes, `keyframes` is `[]` and `loop` is false.

**The recipe at time `t`.** Let `N` be the normalized recipe. If it has no keyframes, the recipe is `N`.
Otherwise:

1. Let `t = max(t, 0)` and `T` the time of the last keyframe. If `loop` and `T > 0`,
   `t = t - T * floor(t / T)`, or 0 when `t / T` overflows.
2. For every key `k` set by at least one keyframe, its points are `(0, N[k])` followed by
   `(time, value, ease)` of each keyframe that sets `k`, in order. Let `i` be the last point with
   `time ≤ t`.
   - A switching key takes point `i`'s value.
   - A moving key takes point `i`'s value `a` if `i` is the last point. Otherwise, with the next point
     `(tj, b, ease)`, `p = (t - ti) / (tj - ti)` and `v = a + (b - a) * e`, where `e` is, by the next
     point's `ease`: `linear` `p`; `ease-in` `p * p`; `ease-out` `p * (2 - p)`; `ease-in-out`
     `2 * p * p` if `p < 0.5`, else `1 - 2 * (1 - p) * (1 - p)`; `step` `0`.
3. Normalize `N` with those values, `keyframes: []` and `loop: false` (§1, which truncates and clamps
   them).

Rendering a recipe (`dither`, §2) always renders its recipe at time 0. A recipe without keyframes is
rendered as it is.

### 14.2 Sound, beat and boil

| key      | default   | meaning |
|----------|-----------|---------|
| `source` | `"off"`   | `"off"`, `"mic"` (microphone), `"media"` (the video's own sound) or `"pulse"` |
| `target` | `"scale"` | the recipe key that moves (table below) |
| `amount` | 0.6       | 0 – 1 |
| `bpm`    | 120       | `pulse` only |
| `boil`   | false     | change the seed every frame |

**Level.** Every source gives a level `ℓ` from 0 to 1.

- Loudness of a block of float samples in −1…1: `min(1, 4 · sqrt(mean(s²)))`, and 0 for an empty
  block.
- Smoothing (fast attack, slow release): the new level is `raw` if `raw > ℓ`, else `0.88·ℓ + 0.12·raw`.
- `mic`: each block of microphone samples, smoothed.
- `media`: the sound mixed to mono at 8000 Hz. Frame `i` covers the samples `floor(i·8000/fps)` to
  `floor((i+1)·8000/fps)`, and those levels are smoothed in order.
- `pulse`: at time `t` seconds, `exp(−5 · frac(t · bpm / 60))`.

**Frame recipe.** Start from the recipe at time `t` (§14.1). Then:

1. If `source` is not `"off"`, let `L = ℓ · amount`, and move the target's value `v`
   (`round(x) = floor(x + 0.5)`):

| target       | new value |
|--------------|-----------|
| `scale`      | `v + round(15·L)` |
| `strength`   | `v + L` |
| `brightness` | `v + 80·L` |
| `contrast`   | `v + 80·L` |
| `gamma`      | `v · (1 + 2·L)` |
| `lowpoly`    | `n = round(v + 40·L)`; `n` if `n ≥ 2`, else 0 |
| `seed`       | `v + round(1000·L)` |
| `invert`     | `not v` if `L > 0.5`, else `v` |

2. With `boil`, `seed = seed + frame`, where `frame` counts from 0.

The result is rendered like any recipe, so normalization clamps it again (§1).

### 14.3 Steady frames (`steady`)

Error diffusion and noise make the dots of a video crawl even where nothing moves. With the animation
setting `steady` (a number, 0 – 64, default 0 = off), parts of the picture that did not change keep the
previous frame's output.

The picture is divided into cells of `S × S` pixels, where `S = 8 * scale` if the frame recipe has
`ascii`, else its `scale` (cells at the right and bottom edges may be smaller). For each cell, `sum`
is the sum of the source frame's integer values per channel (R, G, B) over its `n` pixels.

- On the first frame, or when the frame size changes, or the normalized frame recipe changes in any
  key but `seed`, the output is the frame's own, and every cell's **reference** becomes its `sum`. (A
  new setting or a keyframe shows everywhere at once; boil, which only changes the seed, is held.)
- Otherwise a cell is **held** when `|sum - reference| ≤ steady * n` for all three channels: its
  pixels take the RGB of the previous output, and its reference does not change. Any other cell takes
  the new frame's pixels, and its reference becomes its `sum`. Alpha is always the new frame's.
- The result is the previous output for the next frame.

## 15. Files

### 15.1 SVG

An image becomes SVG with one rectangle per area of identical color, which keeps dithered pictures
sharp at any size.

1. A pixel is **opaque** when its alpha is at least 128; other pixels are left out.
2. For each row `y` from the top, the row's **runs** are its longest stretches of opaque pixels with
   identical RGB, from left to right.
3. A run that has the same `x`, width and color as a rectangle whose last row is `y - 1` extends that
   rectangle down by one row. Any other run starts a new rectangle of height 1.
4. The file is the following lines, each ending with `\n`, with the rectangles sorted by their top row,
   then their left column (`W`, `H`: the image size; numbers as decimal integers; colors as lower-case
   `#rrggbb`):

```
<svg xmlns="http://www.w3.org/2000/svg" width="W" height="H" viewBox="0 0 W H" shape-rendering="crispEdges">
<rect x="X" y="Y" width="RW" height="RH" fill="#rrggbb"/>
</svg>
```

### 15.2 Palette files

Two text formats, encoded as ASCII with `\n` line ends:

- **GIMP** (`.gpl`): the lines `GIMP Palette`, `Name: OpenDither` and `#`, then one line per color:
  the red, green and blue values, each right-aligned in 3 characters and separated by a space, then a
  tab and the color as lower-case `#rrggbb`.
- **Hex** (`.hex`, the Lospec format): one line per color, its lower-case `rrggbb`.

Reading a palette file (any extension) gives at most 256 colors (later ones are ignored). Lines are
split at `\n`, and each line is trimmed of spaces (§1).

- If the first line that isn't empty is `GIMP Palette`, every later line that starts with three
  numbers made of digits, separated by spaces or tabs, is a color; each number is clamped to 255.
- Otherwise, each line that isn't empty and doesn't start with `;` is read without a leading `#`:
  6 hex digits are a color, 8 hex digits (paint.net's `AARRGGBB`) are a color made of the last 6;
  other lines are ignored.

A file with no colors is an error.

## 16. Sound effects (`audio`)

`audio` maps effect ids (`spec/audio-effects.json`) to amounts from 0 (off) to 100. The effects apply to
the sound of a video or of an audio file, always in the order of that file, whatever the order in the
recipe. They use the recipe's own `seed` (keyframes and boil don't change them).

The sound is `n` samples per channel, 16-bit integers, at `R` samples per second. Channels are processed
separately; `c` is the channel number from 0. For each effect that is on, `p = amount / 100`, every
sample `x[i]` gives `y[i]` below, and the next effect reads `floor(y[i] + 0.5)` clamped to
-32768 – 32767. `rnd(a, b)` is the `random` value (§8) at the point `(a, b)`.

`swing(t)`, with `t = fract(t)`: `16 * t * (0.5 - t)` if `t < 0.5`, else `-16 * (t - 0.5) * (1 - t)`.
`box(r)[i]`: the sum of `x[i - r]` … `x[i + r]` (samples outside the sound count as 0) divided by `2r + 1`.

- `corrupt`: blocks of `B = max(1, floor(R / 16))` samples; block `b` starts at `s = b * B` and has `len`
  samples (`B`, fewer for the last). It is left alone unless `rnd(b, 10) < p * 0.8`. Otherwise
  `kind = floor(rnd(b, 11) * 5)` and, for the sample `s + i`: 0 is silence; 1 is
  `x[s + i mod max(1, floor(B / 8))]`; 2 is `x[s + len - 1 - i]`; 3 is
  `x[max(0, b - 1 - floor(rnd(b, 12) * 8)) * B + i]`; 4 is `x[s + i - i mod 32]`.
- `loss`: overlapping transforms of 1024 samples starting at `s = -512, 0, 512, …` while `s < n`.
  With `W[k] = sin(π(k + 0.5) / 1024)` and the transform's cosines `C[k] = cos(2πk / 1024)`, both rounded
  as `floor(v * 2²⁴ + 0.5) / 2²⁴`: transform `x[s + k] * W[k]` (0 outside the sound); with
  `P[k] = re*re + im*im` for `k` = 0 … 512 and `top` the largest, clear the bins `k` and `1024 - k` where
  `k > floor(512 * (1 - 0.85 * p))` or `P[k] < 0.01 * p * p * top`; transform back; add
  `re[k] / 1024 * W[k]` to `y[s + k]`, in the order of `s`.
  The transform is radix-2, in place, after bit reversal: for `half` = 1, 2, 4 … 512 and `j < half`,
  `wr = C[j * 512 / half]`, `wi = ±C[(j * 512 / half + 768) mod 1024]` (minus forward, plus back); for each
  pair `a`, `b = a + half`: `tr = re[b]*wr - im[b]*wi`, `ti = re[b]*wi + im[b]*wr`, then `b` becomes
  `a - t` and `a` becomes `a + t`.
- `downsample`: `H = 1 + floor(p * p * R / 1600 + 0.5)`, `y[i] = x[i - i mod H]`.
- `bitcrush`: `q = 2^floor(13 * p + 0.5)`, `y[i] = floor(x[i] / q + 0.5) * q`.
- `drive`: `g = 40 * p * p`, `y[i] = x[i] * ((1 + g) * (1 - 0.5 * p)) / (1 + |x[i]| / 32768 * g)`.
- `robot`: `y[i] = x[i] * (1 - p) + x[i] * swing(i * 55 / R) * p`.
- `wobble`: `t = max(0, i - p * R * 0.012 * (0.5 + 0.4 * swing(i * 0.7 / R) + 0.1 * swing(i * 6 / R)))`,
  `j = floor(t)`, `y[i] = x[j] + (x[min(j + 1, n - 1)] - x[j]) * (t - j)`.
- `noise`: `u = rnd(i, 20 + c)`, `y[i] = x[i] + (u - 0.5) * 6000 * p`, plus `16000 * p` if `u < 0.0002 * p`.
- `telephone`: `y[i] = x[i] * (1 - p) + (box(floor(R / 12000))[i] - box(floor(R / 800))[i]) * 1.5 * p`.
- `muffle`: `y = box(floor(p * p * R / 700))`.
- `echo`: `D = max(1, floor(R * 0.28))`, `e[i] = x[i] + (0.3 + 0.35 * p) * e[i - D]`,
  `y[i] = x[i] + 0.7 * p * e[i - D]` (`e` is 0 before the start).
- `reverb`: for each `s` of 0.0297, 0.0371, 0.0411, 0.0437, with `D = max(1, floor(R * s)) + 23 * c`:
  `e[i] = x[i] + (0.7 + 0.2 * p) * (e[i - D] + e[i - D - 1]) * 0.5`; `w` is the sum of the four `e`, added
  in this order. Then for each `s` of 0.005, 0.0017, `D` alike: `a[i] = w[i] + 0.5 * a[i - D]` and `w[i]`
  becomes `a[i - D] - w[i]`. `y[i] = x[i] * (1 - 0.3 * p) + w[i] * 0.15 * p`.

The length never changes, so sound and picture stay together: echoes stop at the end.
