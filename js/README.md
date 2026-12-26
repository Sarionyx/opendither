# OpenDither for JavaScript

Zero-dependency dithering library and web component. Works in browsers (plain `<script>`), Web
Workers, bundlers and Node.

## `<open-dither>` element

```html
<script src="opendither.js"></script>
<script src="opendither-element.js"></script>

<open-dither src="photo.jpg" algorithm="atkinson" palette="newsprint" scale="2" alt="Portrait"></open-dither>
```

| attribute | values | default |
|---|---|---|
| `src` | image URL (same origin, or served with CORS headers) | |
| `alt` | accessible description | |
| `look` | start from a ready-made look (see `OpenDither.looks`); other attributes override it | |
| `algorithm` | see `OpenDither.algorithms` | `floyd-steinberg` |
| `palette` | preset id (`1-bit`, `newsprint`, `vapor`…) or `#hex,#hex,…` | `1-bit` |
| `color-mode` | `luminance`, `rgb`, or `original` (keep the image's colors: pixelate) | `luminance` |
| `ascii` | `true` renders ASCII art (each 8×8 block becomes a character) | `false` |
| `chars` | ASCII ramp from dark to light, 2–64 printable characters | ` .:-=+*#%@` |
| `lowpoly` | 2–64: flat triangles of this size before dithering (experimental), 0 = off | `0` |
| `scale` | pixel size, 1–64 | `1` |
| `strength` | 0–2 | `1` |
| `serpentine` | `true` / `false` | `true` |
| `seed` | integer (noise, glitch and low-poly) | `1` |
| `brightness`, `contrast`, `saturation` | -100–100 | `0` |
| `gamma` | 0.1–5 | `1` |
| `sharpen` | 0–100, unsharp mask before dithering | `0` |
| `invert` | `true` / `false` | `false` |
| `adaptive` | 2–256 to extract a palette from the image, 0 = off | `0` |
| `settings` | a full JSON recipe, e.g. with `layers` or layered passes in `then` | |
| `max-size` | limit the long side before dithering (faster on big photos) | |
| `reveal` | `hover` shows the original under the cursor | |

Changing an attribute re-renders. Images render when they scroll near the viewport. Events: `render`
(`detail.ms`, `detail.palette`) and `error`. Method: `element.toBlob()`.

## `OpenDither.auto()`

Upgrade ordinary images in place, keeping your existing CSS and layout:

```html
<img src="hero.jpg" alt="…" data-dither="bayer-4" data-palette="sepia" data-scale="2" data-color-mode="rgb">
<script>OpenDither.auto()</script>
```

`data-dither` is the algorithm id or a full JSON recipe. Other settings use `data-*` names from the
table above. `OpenDither.auto(selector, defaults)` accepts a custom selector and default settings.

## Library API

```js
const OpenDither = require('opendither');        // Node / bundlers; in browsers it's a global

const result = OpenDither.dither(imageData, {    // anything with {data: RGBA, width, height}
  algorithm: 'jarvis-judice-ninke',
  colorMode: 'rgb',
  palette: ['#0f380f', '#306230', '#8bac0f', '#9bbc0f'],
  scale: 2
});
// result: { data: Uint8ClampedArray, width, height, palette: ['#…'], text (ASCII only), settings, ms }

const canvas = OpenDither.ditherToCanvas(document.querySelector('img'), { algorithm: 'atkinson' });
```

`ditherToCanvas` also takes a `<video>`: call it per frame for live video.

Layers give parts of the image their own style. Each layer selects cells by brightness, edges, hue or
color group, and runs its own recipe there (see `spec/ALGORITHMS.md` §13):

```js
OpenDither.dither(imageData, {
  algorithm: 'bayer-4',
  layers: [
    { select: 'edge', min: 24, max: 255, recipe: { look: 'neon-edges' } },
    { select: 'group', groups: 4, group: 0, recipe: { algorithm: 'halftone-8', scale: 2 } }
  ]
});
OpenDither.detectGroups(imageData, 4); // the 4 group colors, as hex
```

Animation and sound work on plain data too (see `spec/ALGORITHMS.md` §14 and §16):

```js
OpenDither.recipeAt(recipe, 1.5);              // the recipe with its keyframes applied at 1.5 s
OpenDither.applyAudio([left, right], 48000, { echo: 40, bitcrush: 60 }, seed); // Int16Array channels
OpenDither.toSVG(result);
OpenDither.paletteFile(['#000000', '#ffffff'], 'gpl');  // and readPaletteFile(text)
```

Also exported: `audioEffects`, `steady`, `duration`, `algorithms`, `looks`, `palettes`, `defaults`, `kernels`, `normalizeSettings`,
`resolvePalette`, `parseColor`, `toHex`, `medianCut`, `detectGroups`, `getMatrix`.

## Tests

```bash
npm test   # checks spec/test-vectors.json and behaviour tests
```
