/*!
 * OpenDither core — https://github.com/ (your repo here)
 * MIT License. Zero dependencies. Works in browsers (<script>), Web Workers and Node (require).
 * Implements spec/ALGORITHMS.md; outputs must match spec/test-vectors.json.
 */
(function (root, factory) {
  var api = factory();
  // Lets the web app build a Web Worker from this file even when opened from file://
  api.__factorySource = factory.toString();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.OpenDither = api;
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';

  var VERSION = '0.2.0';

  // ---------------------------------------------------------------- data

  var PALETTES = [
    { id: '1-bit', name: '1-bit', colors: ['#000000', '#ffffff'] },
    { id: 'gray-4', name: 'Gray 4', colors: ['#000000', '#555555', '#aaaaaa', '#ffffff'] },
    { id: 'gray-8', name: 'Gray 8', colors: ['#000000', '#242424', '#494949', '#6d6d6d', '#929292', '#b6b6b6', '#dbdbdb', '#ffffff'] },
    { id: 'pocket-green', name: 'Pocket Green', colors: ['#0f380f', '#306230', '#8bac0f', '#9bbc0f'] },
    { id: 'amber', name: 'Amber Terminal', colors: ['#1a0f00', '#ffb000'] },
    { id: 'phosphor', name: 'Green Phosphor', colors: ['#001a00', '#33ff33'] },
    { id: 'newsprint', name: 'Newsprint', colors: ['#1b1b1b', '#f2ecd9'] },
    { id: 'blueprint', name: 'Blueprint', colors: ['#0b3d91', '#e6f0ff'] },
    { id: 'riso', name: 'Riso Pink', colors: ['#1d1d1b', '#ff48b0', '#f6f1e7'] },
    { id: 'cyanotype', name: 'Cyanotype', colors: ['#0d1f3c', '#1f4e8c', '#5b8fc7', '#dfeaf5'] },
    { id: 'sepia', name: 'Sepia', colors: ['#2b1d0e', '#7a5230', '#c49a6c', '#f3e3c3'] },
    { id: 'sunset', name: 'Sunset', colors: ['#2b0f3a', '#a4245f', '#f2643a', '#fdd56b'] },
    { id: 'vapor', name: 'Vapor', colors: ['#1a1033', '#ff71ce', '#01cdfe', '#05ffa1', '#fffb96'] },
    { id: 'cga', name: 'CGA Mode 1', colors: ['#000000', '#55ffff', '#ff55ff', '#ffffff'] },
    { id: 'rgb-8', name: 'RGB 8', colors: ['#000000', '#ff0000', '#00ff00', '#0000ff', '#00ffff', '#ff00ff', '#ffff00', '#ffffff'] },
    { id: 'ega-16', name: 'EGA 16', colors: ['#000000', '#0000aa', '#00aa00', '#00aaaa', '#aa0000', '#aa00aa', '#aa5500', '#aaaaaa', '#555555', '#5555ff', '#55ff55', '#55ffff', '#ff5555', '#ff55ff', '#ffff55', '#ffffff'] }
  ];

  // Ready-made partial recipes (copy of spec/looks.json)
  var LOOKS = [
    {"id": "classic-1bit", "name": "Classic 1-bit", "recipe": {"algorithm": "atkinson", "palette": "1-bit", "contrast": 10, "sharpen": 40}},
    {"id": "newspaper", "name": "Newspaper", "recipe": {"algorithm": "halftone-8", "palette": "newsprint", "contrast": 15, "sharpen": 20}},
    {"id": "pocket-console", "name": "Pocket Console", "recipe": {"algorithm": "bayer-4", "palette": "pocket-green", "scale": 3, "contrast": 10}},
    {"id": "riso-print", "name": "Riso Print", "recipe": {"algorithm": "blue-noise", "palette": "riso", "scale": 2, "contrast": 10}},
    {"id": "blueprint", "name": "Blueprint", "recipe": {"algorithm": "stucki", "palette": "blueprint", "contrast": 20, "sharpen": 30}},
    {"id": "amber-crt", "name": "Amber CRT", "recipe": {"algorithm": "lines-h", "palette": "amber", "scale": 2, "contrast": 20}},
    {"id": "vaporwave", "name": "Vaporwave", "recipe": {"algorithm": "bayer-8", "palette": "vapor", "colorMode": "rgb", "scale": 3, "saturation": 30}},
    {"id": "cyanotype", "name": "Cyanotype", "recipe": {"algorithm": "riemersma", "palette": "cyanotype", "contrast": 10}},
    {"id": "pixel-art", "name": "Pixel Art", "recipe": {"algorithm": "bayer-4", "colorMode": "rgb", "adaptive": 12, "scale": 4, "saturation": 15}},
    {"id": "sunset-poster", "name": "Sunset Poster", "recipe": {"algorithm": "dot-diffusion", "palette": "sunset", "scale": 2, "contrast": 15}},
    {"id": "ega-retro", "name": "EGA Retro", "recipe": {"algorithm": "floyd-steinberg", "palette": "ega-16", "colorMode": "rgb", "scale": 2}},
    {"id": "old-photo", "name": "Old Photo", "recipe": {"algorithm": "jarvis-judice-ninke", "palette": "sepia", "contrast": 10, "sharpen": 20}},
    {"id": "ascii-terminal", "name": "ASCII Terminal", "recipe": {"ascii": true, "algorithm": "floyd-steinberg", "palette": "phosphor", "contrast": 10}},
    {"id": "ascii-color", "name": "ASCII Color", "recipe": {"ascii": true, "algorithm": "threshold", "colorMode": "original", "saturation": 20}},
    {"id": "ascii-amber", "name": "ASCII Amber", "recipe": {"ascii": true, "algorithm": "bayer-4", "palette": "amber", "contrast": 15}},
    {"id": "mosaic", "name": "Mosaic", "recipe": {"colorMode": "original", "scale": 12, "saturation": 10}},
    {"id": "halftone-mosaic", "name": "Halftone Mosaic", "recipe": {"colorMode": "original", "scale": 10, "then": [{"algorithm": "halftone-8", "palette": "newsprint"}]}},
    {"id": "pop-mosaic", "name": "Pop Mosaic", "recipe": {"colorMode": "original", "scale": 8, "saturation": 30, "then": [{"algorithm": "bayer-4", "colorMode": "rgb", "palette": "vapor", "scale": 2}]}},
    {"id": "knoll-poster", "name": "Knoll Poster", "recipe": {"algorithm": "knoll-8", "colorMode": "rgb", "palette": "ega-16", "scale": 2}},
    {"id": "crosshatch-ink", "name": "Crosshatch Ink", "recipe": {"algorithm": "crosshatch-8", "palette": "newsprint", "contrast": 15, "sharpen": 30}},
    {"id": "op-art", "name": "Op Art", "recipe": {"algorithm": "rings", "palette": "1-bit", "contrast": 20}},
    {"id": "film-grain", "name": "Film Grain", "recipe": {"algorithm": "triangular", "palette": "sepia", "strength": 0.8}},
    {"id": "rgb-glitch", "name": "RGB Glitch", "recipe": {"algorithm": "rgb-noise", "colorMode": "rgb", "palette": "rgb-8", "saturation": 40}},
    {"id": "blueprint-grid", "name": "Blueprint Grid", "recipe": {"algorithm": "grid-8", "palette": "blueprint", "contrast": 20}}
  ];

  var KERNELS = {
    'floyd-steinberg': [16, [[1, 0, 7], [-1, 1, 3], [0, 1, 5], [1, 1, 1]]],
    'false-floyd-steinberg': [8, [[1, 0, 3], [0, 1, 3], [1, 1, 2]]],
    'jarvis-judice-ninke': [48, [[1, 0, 7], [2, 0, 5], [-2, 1, 3], [-1, 1, 5], [0, 1, 7], [1, 1, 5], [2, 1, 3], [-2, 2, 1], [-1, 2, 3], [0, 2, 5], [1, 2, 3], [2, 2, 1]]],
    'stucki': [42, [[1, 0, 8], [2, 0, 4], [-2, 1, 2], [-1, 1, 4], [0, 1, 8], [1, 1, 4], [2, 1, 2], [-2, 2, 1], [-1, 2, 2], [0, 2, 4], [1, 2, 2], [2, 2, 1]]],
    'burkes': [32, [[1, 0, 8], [2, 0, 4], [-2, 1, 2], [-1, 1, 4], [0, 1, 8], [1, 1, 4], [2, 1, 2]]],
    'sierra': [32, [[1, 0, 5], [2, 0, 3], [-2, 1, 2], [-1, 1, 4], [0, 1, 5], [1, 1, 4], [2, 1, 2], [-1, 2, 2], [0, 2, 3], [1, 2, 2]]],
    'sierra-two-row': [16, [[1, 0, 4], [2, 0, 3], [-2, 1, 1], [-1, 1, 2], [0, 1, 3], [1, 1, 2], [2, 1, 1]]],
    'sierra-lite': [4, [[1, 0, 2], [-1, 1, 1], [0, 1, 1]]],
    'atkinson': [8, [[1, 0, 1], [2, 0, 1], [-1, 1, 1], [0, 1, 1], [1, 1, 1], [0, 2, 1]]],
    'stevenson-arce': [200, [[2, 0, 32], [-3, 1, 12], [-1, 1, 26], [1, 1, 30], [3, 1, 16], [-2, 2, 12], [0, 2, 26], [2, 2, 12], [-3, 3, 5], [-1, 3, 12], [1, 3, 12], [3, 3, 5]]],
    'fan': [16, [[1, 0, 7], [-2, 1, 1], [-1, 1, 3], [0, 1, 5]]],
    'shiau-fan': [8, [[1, 0, 4], [-3, 1, 1], [-2, 1, 1], [-1, 1, 2]]],
    'shiau-fan-2': [16, [[1, 0, 8], [-4, 1, 1], [-3, 1, 1], [-2, 1, 2], [-1, 1, 4]]],
    'simple-2d': [2, [[1, 0, 1], [0, 1, 1]]],
    'horizontal': [1, [[1, 0, 1]]]
  };

  var ALGORITHMS = [
    { id: 'threshold', name: 'Threshold', group: 'None' },
    { id: 'floyd-steinberg', name: 'Floyd–Steinberg', group: 'Error diffusion' },
    { id: 'false-floyd-steinberg', name: 'False Floyd–Steinberg', group: 'Error diffusion' },
    { id: 'jarvis-judice-ninke', name: 'Jarvis–Judice–Ninke', group: 'Error diffusion' },
    { id: 'stucki', name: 'Stucki', group: 'Error diffusion' },
    { id: 'burkes', name: 'Burkes', group: 'Error diffusion' },
    { id: 'sierra', name: 'Sierra', group: 'Error diffusion' },
    { id: 'sierra-two-row', name: 'Sierra Two-Row', group: 'Error diffusion' },
    { id: 'sierra-lite', name: 'Sierra Lite', group: 'Error diffusion' },
    { id: 'atkinson', name: 'Atkinson', group: 'Error diffusion' },
    { id: 'stevenson-arce', name: 'Stevenson–Arce', group: 'Error diffusion' },
    { id: 'fan', name: 'Fan', group: 'Error diffusion' },
    { id: 'shiau-fan', name: 'Shiau–Fan', group: 'Error diffusion' },
    { id: 'shiau-fan-2', name: 'Shiau–Fan 2', group: 'Error diffusion' },
    { id: 'riemersma', name: 'Riemersma (Hilbert)', group: 'Error diffusion' },
    { id: 'dot-diffusion', name: 'Dot Diffusion (Knuth)', group: 'Error diffusion' },
    { id: 'simple-2d', name: 'Simple 2D', group: 'Error diffusion' },
    { id: 'horizontal', name: 'Horizontal (1D)', group: 'Error diffusion' },
    { id: 'knoll-8', name: 'Knoll Pattern 8×8', group: 'Pattern' },
    { id: 'bayer-2', name: 'Bayer 2×2', group: 'Ordered' },
    { id: 'bayer-4', name: 'Bayer 4×4', group: 'Ordered' },
    { id: 'bayer-8', name: 'Bayer 8×8', group: 'Ordered' },
    { id: 'bayer-16', name: 'Bayer 16×16', group: 'Ordered' },
    { id: 'cluster-4', name: 'Clustered Dot 4×4', group: 'Ordered' },
    { id: 'halftone-8', name: 'Halftone 8×8', group: 'Ordered' },
    { id: 'lines-h', name: 'Lines Horizontal', group: 'Ordered' },
    { id: 'lines-v', name: 'Lines Vertical', group: 'Ordered' },
    { id: 'diagonal', name: 'Diagonal Lines', group: 'Ordered' },
    { id: 'blue-noise', name: 'Blue Noise', group: 'Ordered' },
    { id: 'halftone-16', name: 'Halftone 16×16', group: 'Ordered' },
    { id: 'diamond-8', name: 'Diamonds', group: 'Ordered' },
    { id: 'square-8', name: 'Squares', group: 'Ordered' },
    { id: 'cross-8', name: 'Crosses', group: 'Ordered' },
    { id: 'grid-8', name: 'Grid', group: 'Ordered' },
    { id: 'crosshatch-8', name: 'Crosshatch', group: 'Ordered' },
    { id: 'zigzag-8', name: 'Zigzag', group: 'Ordered' },
    { id: 'spiral-8', name: 'Spiral', group: 'Ordered' },
    { id: 'bricks-8', name: 'Bricks', group: 'Ordered' },
    { id: 'rings', name: 'Rings', group: 'Ordered' },
    { id: 'random', name: 'Random Noise', group: 'Noise' },
    { id: 'ign', name: 'Interleaved Gradient', group: 'Noise' },
    { id: 'triangular', name: 'Triangular Noise', group: 'Noise' },
    { id: 'rgb-noise', name: 'RGB Noise', group: 'Noise' }
  ];

  // 64x64 void-and-cluster blue-noise ranks, uint16 LE, base64 (copy of spec/blue-noise-64.txt)
  var BLUE_NOISE_64 = 'nAU4DL4OCwqoAAYNLwStDioHRAl4DigNSwprBnwAcgnKAqYHvgqVDEMBEg99AowKfQWqBukBYw1mBwUAXwWbB0QNIQtGCNYJ1QIVDjcEMwmBCxcGewybD6oAjAhcAnELpg0RBR0A3wOdCyUJigxUBEUAewugD/wIbwc9C1EC5A29Ad4I7QLkBEMIPAavCeYCcwxjASAGWgIxBPsLZwMtDgoNyAUPAKwDAwpsBLIIlw0xA2MPKwn7A/sJpg8oDG4JJwO5ACAErg0LBgQLqgfnAFIOxAHiCBYExgvJBksOhQNZAcwIowqCD34FCgGZBvAO0AniBcUBbwMhDdIOSglSBMUPQAfzDOEKEA6VAf8PfwUgCK0Kcg91C68IIQ9PBQUHxwGcC1sPIwf1DSkG3Qt3AagHXAzFAO0NvAJIBogBggSICgQPIQcyDCIAsw4HBW0KywMYDWEFgAoMAvkMqAm9BTgPNQwrArkHmgkwDm4CZgg9A/sNHAcvChkFWABXBnUKqQvZABQGFALCAwwHQgsmAOMNPwP/BIgAJwdXAaUMhwhACogEMgmgAjcIsADYDzkFRwpKBOcKagUKCGULSg6gCIkNdwVfAnMJhAPrCAkC+w/cBmUIMQCwDtAHqwTLABgLQQcuBDoGGw1RA+wKsQwABQgM4wBUCx4PdQJyCOUMZgMhBdoNwwnuDuYL7whIDVcEFQq3BtcMoQmtDXIKjQLdA64OzQCnDVkF+wwKCwkDDAlgDW8C8wYrD6sMfgCcA78G5gHuBxULQg9WBjMN+AcODPcC3A01C48GWQO0D1wI+g2+AiEKUQ5gAcAE2gaLAPIPhAd7CcUDwgXPCzMOhAG2B/0IzQIkBN0HnAA/BbUCrwe/Dt0BcwjYAl8EHAZSD9ILRgbgByEMrAEUCjUEqA6SBo0AUw6tCaEBswRpCbAK4w8JDJoAEA2dBC0BXAuCBW8BEwqEBB8CxAyLCdcKzgFkBYEMowAKCa0LVA9+CPEJSAL9Bb0NqAEBCUQHeQSmCj4PJwAMDWcKZAaRDDwPswkXAQMM0QWXD4ILSQ4hCC8AUAkoAqoKXwOLD/sFrgfzAcwMDQi1BfgLAwNLB5IOvwWEAvsE4Qg4A0IKjgevDQUE5g5NBt8INw9HBaEANgZ6DZUDsQfXDpcFegfPAkIN9wM+DsAKnAT1DKUPgACvDJ0ChAaVC2AFqw9cAfEKXQMxBnkNpQrTA7cA9ga2AckKewXTDMMEFw7KBtIIXQBYDHQJvgRFC6sDqA/YCJINSQFHCDcN9QkNDoMGhw+VAmwJagDbCngMFAGHB30LAQPADrUI1wveCSAC4APkCkYANQbWCysBpwjBAswHYQqNA5oFvAmMDsMDUAhhAhkJmQTSDX0IEALOBBUJAA34CR4Ecg0kA/EPoAdYAfwLDgRwCsgNJgPZDoABGApSAFoF/gpBBIkLKQBTB/kD8AC8C2UFTg7BBjMI0gIBDtcDIgkIDQIHhQQkAOEPwAayDZsM5Aj9DvIE4wY5D2EMBAF9Bp8Lzg1fB3MB0wqaBrIMdQ5tBzsA3AvaD8wGdw67As0HCA8yBvsIxwBdC78JlgIbDzUFRAHQBpQIZQ1cBtEH8QxjAvIGeA8RAzEM7Q6RCmQIqwFVDJADXA8oBfQJKAaRD0cBMgqSAvcKPQWQCPcAxQRDCq8BEggIC5MDgwnXBHsO4wHZCJ8EJQ34DqYB7AmbA/MFigr+At4HcgFfC28FbQClCwoCfwzuBkIEpw4hBrAMfAeTC74PaQWxAu4Luw7qA1gKvg3yBfMIFgUxAv4Fiw2wBCMJpwrwATENmwACDGUC9ATlB4QM7w1CAxIMhQ4/B2ADSw2jAiAOVADxBeoMFwo5A4UPmQAGCMkCFwWoC+AAHw0XD2MFxAmTDLgDLgqKDZkItQQQCkcO2QJLCCgAGgkXAtwDsQkIAdEKiwTnAUcJtQAlCLkB3wo4DsgJpwcvA94PCgDOB/YFYwtYB6oIoQ3PCgIPpwUVAXgJOQaWAUgLqQ8GBsIJDAxQB9cPkwEcCM4GnwpTDPAF1Q3FCMAPowcnCSQCEgRWDuoAWAY0Dw8H8QKADwkBbQXpDBQL1QR/DZoKGQ7KB50MTw7BCBgH2Q+oDOkEDA/1A3cABA1fAW0LiAaIDAQOrwPEDtwCQwR6BmcAlgMbCRoHeg+CCpkC8QcoBKwINQEwBeYDwwh/C14Ehw1AAg8EuQkMAHAGIwR1AR4MfAYRC3UIWg1ICc8BMwTGCrAHugsRCdEBBwdwDzcDcQaTAAYF/AI+BjcAngp8BToDYAtcB20MngaPCPsOTwSUCeIB2QTjCT4BDgnPD00MyQlrDkUCPg2zA/YERg4JDQQAZAzpDpIKHQ3LAsYObACoBScPRQeFC2kD4wzDCqQNAgXdDk8ANgeaAggFRAx8Dg0AMg1iBoED2g7GCSIBLwyOCLEOowtTCWoP3gMFDLQNIQFnCSkCPQoNA1YFlwpqAnEOZwjtC6AGUA26CpQF/QGXB6wE7wsPCIQArgvyCKEF/AnIBoACqwebAZkJsAbVCrwM5ghLAYIOxwdlCT0CPQcjA9gJsgvlA7UPZAoHCPUFjAnvBEkClg3kBzAEAgY6CooEmAIbB2cB+gzfB1kCowaDCE0O2QU2Db0P5gAbDJYH0AWUAHkPuALoBz8AzAMDDg0LRQHcBfkJFA+pBmsBNgNiD4cEmQuzDeUFVQ6PBAIIBgK9A2sKSwXIAQsOngV1D54ITQHdDcsFiwzTACIDcwt9AdMPEwxJCt4AGA6pDMMB5w8fC8INkAV6CrIE2wk6D6AD4QsaAHsEIgfRCEQOcANfDXwKGQRyC/8FDg/HDFYIaAZVD/wMaQLrA60MrAcyCzgNBwFVCMcDlgBOChgD1QsGDnYG9A9ADF0EWwvAAH0KdAy5BCoICwJWCVUHYw5UDdcGqAMyCEQFqwb7CisDJAiKBq4A3QgUAwoPlQBCDJIBTQW3B7wOiAkNAjsL2gRiAVEJCQcEAjsOfgmQBIUCDAq9AGQDxwhXC4oFlgmODgMCHgmFBrkKog80DJsIIw8TAd0EtQlhAHkI2Qa6DqIDSgaRAsoO4gbpCiAPLQRbBT8CPQkqC3sA5A6TAuMIhA4rBS4N/glRBKwMRQgDBgIO0whLC60CjwrsDK4DSQ+nBtYN+gsPBb4MigjkACMLKQcrDBUFuQ01B4oB4g1lAO4EfwOvBRsOpgItBTcH7QEWBhoNUQehCzsDUw1wAnkJuAcDDQgJ+gANDI4DNgDdDJsK4QdHD5sEJA2pCV8MpgSSAIsLLwIkD04HpwFkC44COwcVBP4PewYuASoFUwieAAgKugIvCCEA6A9aA2sFzQ16AXcPBAmvChgE9Q9jBo4KWwguDxIKfgwwAIkJfg5VBP0KQgk8Am0O0gWsCvoEFQwjAMcPbwRFCr4FyQ3OCI0GtAERDB0BQwbzAmsHpQGyDyAHaAkJBqkDtgpyDhIFWQ1XCkwAfAxBCZQNcAemCycNqgX5DiYEzgowBkQKqQdnDLkDLQa2AlMAdgwRCBID8gtJDSQBvAYhBMgHegtDA5QMgQCvD9QDYQjJADsPiQG/DaQFEAsHA0UO2QdCAscE/A+jCdEDqw3VCH8OoguYBW4KSgPsDXkMAwC4CKwGTgFOCQAPSwPBBUYCPARkD/QCMQkTAoML+AZuDZ4BmQ5SAqAJyw5NCMcLWA6WBc4J4QFjBEwHkALgCsIP2AGiDTsG6gjYB5UFbAqzDAsHMAl8C4wHSgKkCLQGPAGeDHAJcAvsAh0OWgcaBX4KKwAHBLAIwQwpATEIvARWD8ILHQPIDE0EagY4CHYLlw42CmIAxAa2BOANwwB3CTQDeAj1C3AE0QbUAOAEVApdBzMBfA0YDwkJfQ4dBckMvAhxBTcKGQH3Du4Ctg1VAaoEFg5iA5UPZQT2CeAO9gscBWsPbgAeB88FzgDLC1AC2AyoBjIP7wEqDpQGLQt8As8JeQXbB7EPpACDCt8NLAHrBqIIOgxMDrgKLAj0BbUMPw8zBV8AIw4CC3gNMAKPD1UDkgTHCugFNACNC9IJsQCSA6IOoQISDcYEHQuABrELiwIACioGwgimAFsNmgPCAYkHfwoBBHMOEw0RCoAIjQ92A40J8wdBBeUJ2QPoDnIHDAH0DSECHAnsCzsFqQK2DHME+gGLBXwDmgHUD+8DXQJzB9oKXwY5CZcDpQg5DEUGPwn0DPQHxAL7Bs4D2A1UBvsH/QveBnoJoQcOAAYJRQ8ECBoM1gGZDNUGJAvtBekN+AiKAh8MIwguA+YEkAEPBjgLvgBkDcACBAxmAM4FPw3kCx0E1grfBp4D3A6YB8cJjA8zC1INVQmRByoMzQlaCwEB2w3aAsYPOgEmBcUHQgC0DtcBZgvMD2oMcAg6AnYPaQFgCuwDowHvD30MFQMpBcgAUA5cBbcO1wJICBsBzQtQBB8PAQa4AdwKqw5BDJ0H6A3LBMUKbAaSD1gIhQoWA88IUwapDnQB7wyzCB8AswU+AyUH0gB5DjMGOQAgBf8OkgiRBCUKQwcWDU8LQA4QAxYKiQUKBOUAtAmjBAsN6golBaAMXw4FBhoKOAT5DWkKZQc1A2AJLgA1CvEE5A+CCfcGxAAFCoEN6QYLAP8IygP/AQcPnQg2AX4EsA3JAQMF8A9IAOoJ0QRRC2sCyg14CmsMegi/AkoKLATrDHgCdQZdDZEBqgzHBU8C3wlEBM8G5wvEDQsJZwaJDn4BVAdBAxIJ7QBqCOQCpwsOB9AB6QWDDQ8LOwQQB5gNYguyAyICTwxaDhMFiwgGBNUPsQUqDQ0KKAdFA7cMpwnHBogL4wePDOMCvA0nCBEGEw8DB4EEZAGQDSQFUA+EC0oIlA6ACVwD5geeC/MD+g64ANQImA8WAdQH5wKODBkLogX9CaANcwbNDt8E+AxoAL4IXQ8nDBABNAh9D44FsAGiBx8ODAYoCE4DHAv5Ad4LlQnWAmsL0ACDBcMLbw5UAqcDGg/uALsJHwfEC8kDogBiCX4DvQviD0sJxQauAU8D9QYyAQsLhgWZDxsAVAl7B28NIgZyArIKgAQiDwkAKQirAkEPcQCGCzgCdge4CdENfAS9ApsJ4gRWAsELiAO5DEkJ9ACuChcNVgBlD50G/Q0gAbwHIg54BKQPFwkFAcYHlArhBfgNFwR2BcABbQ9fCjsN5QH5B/gFVwAWCzwN8gn/DZcEjAwcAmMKogZlDggDeAu/BGYMkQ0RB1EKQwVhDQQEPAyWCDYEdAqcD3MDGQYXC48HYQ5/BlwN+QiyDlUG3QJ0D/0DRgW+CZ8HpAP8BOYM4wVxCnEIfwJJBhMLNgXyDNwILAJQC2QOugh6DFYHWAWvDr8K5QI3DgkEHQjJBXIAAAnyDggIEwRgDCMFIwEECgEIWgHtCEwD2gFmDm8JKwezAT0GJA6dBQ8Bpwz2AfwOrwDpC7YDkwqdALcEMAqYC+wGjQjMDnEBlgzLCg0JTAJRD5gDSwBKDHUN9ANZDywAWANoDZkH2AAnBrQCWgRdAdsI2Qy7BGQHaQxXAp4P4gsMAwcGwgAJDnQCpggCDb8PtANIDtMFXg/aC34G9QBAC9sP8wn9AvEL9wcvCbsGGwpKBXQIqQGhD78H9AERDhQASg0BAj4LUQbhAqYOmABqB6QLrgakDnwJSgdwAV0IJQx5Bk0K7ATND+MKwQkDD8wLdwarAB4K2w55AWQJDQWBCpIHDw0uC4EJBAf6ChAGPgItBx4LeQDRCaQEhAiJAyMNrwQaCIMAtQ2YBJoOnwNUDKUCMQ6lCXIFWgxcCRkIwwV7A3EJpwSPDQkIkQUmDMwJkwRMAfQKHwUlA9QN3AmgBNgOjwEWCbcDuwwTALQHdQN9DY8CkQhuBVgLAQedA/EN6AHKBOAPUwGMBOUOUACdCTAMGwX2B8IMnALDDWYK5wUjAsUOYQswB9wBogoYAOsPdAdiBAEN2AYCA04LRgStD3IMEwd6Dm8AXQrnA/YPdgL9DAgOwQcWAsQPEgazC0ECYAdJC8cNbQIABzEF8A1YCfgKuQ/4AxENLQBKDyIM2wDnCIkG4gJPCFIMKANYDWgEKA/vAgUOnQHqBoEPQAAdDEMJgQa6A64JowViDR4I3gW7C08B1Ap2AAUPPAfrAFIKhwGPC7ACzQi4DMEBBgerCAoGtQMQCQYMKQqOABsI0gP2DGkA/AV8CDAPlAsHAqkE8QAIBogHqQroAhsGAwgzCusOpAydCmoOqQUGChcIvQZsATgJ2QoMBPoJdQU5CFYDNQ4AAeQMYQ/DAocLKgQ7CWcC8w2hCLEDgA1iAs0MOAY/CHEEGQ+TBkgFYA50CxIBqwpTD90AkAZsA0YN6g5wBZMJpw9uBGoKKgEdCW0G4g5iCEgM2wGfDrcIVw1tBDICegXQAxEAPgfsAeAL1QDuDbcLnwVGB4YOAQxQAXQNSAeoCmkEdwhlAbUHPw78AFkK7w4OBYYGDwrlBA8J0w5GA8UN2gnXAN4KTQN9CXYExg31AkwFogyTDtAEywiXAaQKqALtByQMBQNRDQAExQy0CmEDzw3jBJ4JxAMeAUcL/g1xB6sLYwlsDQ0Ehg9QBfcIwQPfD/YAwgLgCMQETQtVAsoPqwVGDOIKjgSxBmUMdwM5B/ALsQG6DxQMjwWUBygL8gHKBWcNwAeEDx4AQQgZDB0HTAr+BwgCGwsvB3UMWgalDcYA1gajDogFrQdJAGACJgcfCowA8QZdDMMPeAayCX8BTw96Au4FRgrwB9QCQwv4AaYMVwiFDYsGBg+UAyQJuwAUBw8D1g7KCRkCcQ+VCIkAjA08AwUITgBoDkYBuATdD+wIwAPFC3MC1AwfBiUCtQ6RACkEdgkpDgAAAgRnD+sEmgttCdQB6AolDtQJ+Q8XDK4FKg/tCnsCQAVvCEADzgweBcYIQQ6XAIcMwg7/BtUJHgaWBLUKEABwDGwFWw5TCu4MyQg1AA0GFQ1FBfkK6gUhCVYLSARvCt8CUAwHCr4GhgxtAS8FMwfFCQ4O8AT1CJcLyw8kBgQDygvhCcoBqAj6AjYPVgRsCN4CRAa9BLYIoAH/A9oHNA7hALcK4Q51AKUHdAMHC5wG2ARSAfEDEg6tAC8PbgOAB+QJhQF0BkwEEQIKDvwDaAsmCDEBzwNpDhICLQ/gBkEN+gUtCJkDOgCHDmAInArODuIDQQHdCi0D2waDAWoNVAgLBZAOhgcmCykNlwYCAdIMjAu/ACsNHgOBDpsLFQYoCUANUwRMBrQLAQruD7UBTw1oCPMLjQq7ByAMEwluCzsCig9tCFUNzgvrB7EKuAa7D7IC0A23CVcMsgc6BdwAWwm6AVgPiA1BC7gF8AJ2DYoAYAZODMQHDQ/LDIkEmQo1ApAMcgaGA3AAeAViClkO6ARuBxAPZgnCBloKFQDGDFsDmQF3BxMOQwKwBUsMSQSfCYcCfA/WBRwDpAHnBOsNzQUbBJYKAAN9AMcOIgUYATwJ5QsBBfAGPQCgChcDHg55C2MHCgUmCS4CugccDJQELAmzDwkKDgK5BT4ApAmLB1oP6ABFCZsN3A8TCOQBOgkZA4cKbgHyAzMMWAJCCMEEyA55CjYMTwm7A1kI4gA4B5gOUQWFANoIIA3xDhcHlwiDDDQBbg6eB9oFwAmJAm0NsAPLB40BjQ45BPcPkwicDP4D0Q7sALMKPwR/D+IJsgFPB2MD/gSxDb0I9wv2DVIDxAXmCqIEZgKAC9gDkgzdBpQP3QVODfwHQg7FBX4P1wmMBoECTgVDALYO7QxcCqoNSQNZCwoHOwo6BPMKzAJRANMJpAaSC4YEqg+uDOcGNgssD6wFwAzrClIJYQY0AtgFLQrpAi8N6AaCDHQAhwYvDlIL2wy2APUKrAI0BPwGnAGqDjwIPgzmBugJUgUrDqcAAQtHAu4IGAWfAG8LrQOBARwN7weaD+4K7QbcBAICBAYfCYkMGwLTDRwBDgbaDO0PgANzDTMCLQkmAWoDNQgXAAoKHQJJCFQD+QA9DKkNJwEuCF4LsgXXCFcDoQ5JBZ8C1gitBQsIVw5BBvMPfgs3CecM1QMlAIMOewHICOsCzwdnBFEMwQ5IAyQKVwe4DfQILwscBDkByggKA+MLMw/yBwgAvA/eBCsIyQ5fCYMHyQQaC4QFDggMDlYKIwwEBZoNKwSVBjUNTg8nBWgHBQvWAzoOAgC4D+4BKQsUCCIKHg0vAWwPBgMZCosBiAiCAFUFggI/CskHLA3sBW8PPwuoDboJBgE0BqwLQA83Ai4GXABoBWIOowzmBecN7wDLCT0EzQr7ApsGoAvGA14ChApmAa0IHQ9zABQEGAZMD2oBBQnsDmcLpQBbCgcJngJ7D0AJMgXDB+sJjQReDVQBowPJC7UGQAR3CywHugQ6DXsKXg6lBp8P9QRNAokK+gNjADgFCAciDW4IdgGaBFcJOwzRD30HrwKHCb8DoQo0B2wCZw66BWsN+gjBABQNjAUtDDkO9gKfDA0H3wtoAl4HIguHBUsCnAeqA+AF6g10BGEBmAYuDGsD0QytBhYPaQf3BI8OhQmfDRYAdwygDvgCpAfpA4UMugCQCwIJuQZbDEwIuA4YArwDwgoUDuoHfg0aA3IESAoKDLcBOwhmD6gE4QyYCGkLvwERD2gKLgduDyoAWwZkBCwKzQFaCawNmghQAz0O3QnrC3QO0wGYDLMHOQp3DS0Cww7+CKAA0QLECqkIswB+AukHgAU+CesBJgYADFsBlwkWCDMD4w44AdcNRwO2CyYK6Q9nBdsCoQYDATkLXghRAfQONwacDUoAtQtLBhoBpQOTBzcFtwJ6BIUIsAlqC/UHbA6TBckPfwQwARkN0wZkAOoEuQiCBv8KVQD2DvgEEgvrBfAD2Qu0BcANTAxPBqwPvAptAw8PLAtfCGgP2wQaDtsFRw13BOkJZgVNBx8BLAbECE0AkQslD/AJzAXVDO8GpgPwChAFigcgAygK+A80DawJWQyIDiUBcA1xA0QCBQ3KAHoDuwpQBrgLnAlOBLYPcQzyAjUPIgSQCSwDawhCASAKggflD38JDgGRA0EKawSaDF4B/QZFBMwA4AnOAgYLBQJhBxgMlAJfDyAJcQ1HBOENJAffDM8EGgIHDhIAgA6/CHEC/gxeCZwO8QEVCFkEPABABvYKbAfYC/kFow/kBioJNwyVByAA0A7QAh8IqgFzCjoH8wDUC6AF0AzNBiwOMwAODSYCrgQ+CM8O3gF1Bw8Oowj0C7oNvAW9DLoGsQjQDw0ByAppCAcAlwzGAg4L0gG2CYID1wcpCRAE+Qs0BSsKsA/fACcEYwyNBTAL9AYLDxsD8Aj1AVQO0gSYCoIBWwQBD5cCiQjwDD4FSgu7DaUFYQlFDdIHxgGWD3kCvwtiBXgDIAvyDbYGzwxCBaoJRwD3BaQCNAp9A9UOMgDqC+EDhQUADl0GzAQ8CrIGkA9XBYsO0QArC8EPrwbTAv8HogEdBq8L1AZ2CKkAlQ1OAv8J3g2ZBeMD2QlbAJ8I5Q0xC+8FZg0fBDgKjgEWB4sD5w5TAq0EIQ7KCtAIWARdCVcPEAgABkoBXgqzAtELSw/aAwML7A+fAQMJ1QeVBI4NHQr9BxMDaAz+DowB+gehA64I/wsTBi0NfAF3CuYNbAswDYoDkQknDscCYA80CQkFugz/ALkLQw/WB94MIQNHBzkCawk/AaoLZgaDDxgJ6AvWAOEGHAplA0cGvABZB4YNmAFHDIoJJg8IBLQI8gA/BjoI9wzTBBIHLg7YCncCbwbVATEP2gDpCBEEwAtMDZAAlQo2AngHMAP9BJwIsgCDBBUHng49ATwFhgoLBBYMvgePA4IInwZ4AeUKGgbeDgcMXgXqD2cHHA4fA38Akw11BDYIvwz6D2gBSQxwDlML4ALLBp4EegDiDDIHpQ4nC54N/wJAAXUJLAzpAJIFaQ+OCzYJtAzlBjQLFQKECeQFPA7tBMMMFQ8OCjYOQgZGDzUJDwLSCj0I4Ax+B9kBLwZ4ANIPdgpqBLcNiAK0BPsAPgrNA0EACQvCBL0J0webBecJqgIAC/ME5weGCe0DtgX3CZUO6AhGCw4DuwX+AbEEWwdVCvUOIwa5Aj0N9gN7CIYADAW+AzIOcwWaB70O6gJJB00J6AM4AEQI/AEMC3IDbwzXBZMPXASHAPcNRAubDo4JJg3FAlYMkAeOD6sJQAiCDZEG6AxRCB4CPwy5DssBDQ2KDgEAKwbMDScCPQ9ZAP8MeQO+AdYPwgcxCigOWQlrAA8MJQQiCPIKwwYCCsENYgffDqcCUApEAG4MfQTMCigB/Q9MC7cFRQxhBE0NvQdgACMKgwJDDF4G9ghkAksE/gaUAaYFLgkGAFkGvgsyA50OvAFMCcAFRA+DA1IGVQsyBFIHjAMUCf4LZgQZB+8KMAiADG4GzQRDDQsBYgxoA64P1AUqAiYOHACdDyoD6gEQDKYJpgbbC04IiQ+7AaMNhghlBowCyw0xB5IJVgEJDwUF2Q1CB5gJXgMcD4EFjQ3QClII8w48CwMEOQ3fAVMFfwc6CxoEmQ3+AL0KfwisAEYJKQwpD4sKSAGBCGkNrgIuBY8JQw7BCoYCuwgsBcYGYwh7De8J0wtdBfEIjQyhBN8FEQGEDfsBVAVEA6IJFAXKDMgD5gn9AE0PKQNpBpAKwAjbA7AL+AAHDeIHKgpeAIcD1gzhBDcB/A3sB08KoQyPALcPogLuCfkG1ARWDcgPdAXgAY4GyAJdDsYFJwqIDzsB3AcZAO4D+gZID4oL9wH8Cs8AyARTA40HhgGsDhgIJQvmDz4E5QhcDpYGlguFB1oAlg7QC1oI1gQ3C9wMmwKRDswBJQbOD/kErQELDLMGcw9bAnkH7QkLA9UF1A5gBGoJTgYACGwMdg4AAoEH+QJlCp0NDAilBF4MtADkA9IGyAs=';

  // 8x8 glyphs for the ASCII ramp, lightest first (copy of spec/ascii-font.json)
  var ASCII_CHARS = " .:-=+*#%@";
  var ASCII_GLYPHS = [[0,0,0,0,0,0,0,0],[0,0,0,0,0,24,24,0],[0,24,24,0,0,24,24,0],[0,0,0,126,126,0,0,0],[0,0,255,0,0,255,0,0],[0,24,24,255,255,24,24,0],[0,153,90,60,255,60,90,153],[102,102,255,102,102,255,102,102],[227,231,238,60,60,119,231,199],[60,126,219,223,223,222,112,62]];

  var DEFAULTS = {
    algorithm: 'floyd-steinberg',
    strength: 1,
    serpentine: true,
    seed: 1,
    scale: 1,
    brightness: 0,
    contrast: 0,
    saturation: 0,
    gamma: 1,
    invert: false,
    colorMode: 'luminance',
    palette: '1-bit',
    adaptive: 0,
    sharpen: 0,
    ascii: false
  };

  // ---------------------------------------------------------------- helpers

  function clamp(v, lo, hi) { return v < lo ? lo : v > hi ? hi : v; }
  function num(v, d) { v = Number(v); return isFinite(v) ? v : d; }
  function bool(v, d) {
    if (v === undefined || v === null) return d;
    if (typeof v === 'string') return !(v === 'false' || v === '0' || v === 'off' || v === '');
    return !!v;
  }

  function parseColor(c) {
    if (Array.isArray(c)) return [clamp(c[0] | 0, 0, 255), clamp(c[1] | 0, 0, 255), clamp(c[2] | 0, 0, 255)];
    var s = String(c).trim().replace(/^#/, '');
    if (s.length === 3) s = s[0] + s[0] + s[1] + s[1] + s[2] + s[2];
    if (!/^[0-9a-fA-F]{6}$/.test(s)) throw new Error('OpenDither: invalid color "' + c + '"');
    var n = parseInt(s, 16);
    return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
  }

  function toHex(rgb) {
    return '#' + rgb.map(function (v) { return (v | 0).toString(16).padStart(2, '0'); }).join('');
  }

  function findPalette(id) {
    for (var i = 0; i < PALETTES.length; i++) if (PALETTES[i].id === id) return PALETTES[i];
    return null;
  }

  /** Accepts a preset id, an array of colors, or a comma/space separated string of hex colors. */
  function resolvePalette(p) {
    if (typeof p === 'string') {
      var preset = findPalette(p.trim());
      if (preset) return preset.colors.map(parseColor);
      p = p.split(/[\s,;]+/).filter(Boolean);
    }
    if (!Array.isArray(p) || p.length === 0) return findPalette('1-bit').colors.map(parseColor);
    // recipes can come from anyone: bound the work they can ask for
    if (p.length > 256) throw new Error('OpenDither: palettes are limited to 256 colors');
    return p.map(parseColor);
  }

  function findLook(id) {
    for (var i = 0; i < LOOKS.length; i++) if (LOOKS[i].id === id) return LOOKS[i];
    return null;
  }

  function normalizeSettings(s, nested) {
    s = s || {};
    var look = typeof s.look === 'string' ? findLook(s.look) : null;
    if (look) s = Object.assign({}, look.recipe, s); // the look is the base, explicit keys win
    var o = {};
    var algo = s.algorithm || DEFAULTS.algorithm;
    var known = ALGORITHMS.some(function (a) { return a.id === algo; });
    o.algorithm = known ? algo : DEFAULTS.algorithm;
    o.strength = clamp(num(s.strength, 1), 0, 2);
    o.serpentine = bool(s.serpentine, true);
    o.seed = Math.trunc(num(s.seed, 1));
    o.scale = clamp(Math.trunc(num(s.scale, 1)), 1, 64);
    o.brightness = clamp(num(s.brightness, 0), -100, 100);
    o.contrast = clamp(num(s.contrast, 0), -100, 100);
    o.saturation = clamp(num(s.saturation, 0), -100, 100);
    o.gamma = clamp(num(s.gamma, 1), 0.1, 5);
    o.invert = bool(s.invert, false);
    o.colorMode = s.colorMode === 'rgb' || s.colorMode === 'original' ? s.colorMode : 'luminance';
    o.palette = s.palette !== undefined ? s.palette : DEFAULTS.palette;
    var ad = clamp(Math.trunc(num(s.adaptive, 0)), 0, 256);
    o.adaptive = ad < 2 ? 0 : ad;
    o.sharpen = clamp(num(s.sharpen, 0), 0, 100);
    o.ascii = bool(s.ascii, false);
    // layered recipes: at most 8 further passes, never nested (spec §11)
    o.then = nested || !Array.isArray(s.then) ? [] : s.then.slice(0, 8)
      .filter(function (p) { return p && typeof p === 'object' && !Array.isArray(p); })
      .map(function (p) { return normalizeSettings(p, true); });
    return o;
  }

  // ---------------------------------------------------------------- matrices

  function bayer(n) {
    var m = [[0]];
    for (var size = 1; size < n; size *= 2) {
      var next = [];
      for (var y = 0; y < size * 2; y++) next.push(new Array(size * 2));
      for (var yy = 0; yy < size; yy++) {
        for (var xx = 0; xx < size; xx++) {
          var b = m[yy][xx] * 4;
          next[yy][xx] = b;
          next[yy][xx + size] = b + 2;
          next[yy + size][xx] = b + 3;
          next[yy + size][xx + size] = b + 1;
        }
      }
      m = next;
    }
    return m;
  }

  function rankedMatrix(n, f) {
    var b = bayer(n), cells = [];
    for (var y = 0; y < n; y++) for (var x = 0; x < n; x++) cells.push([f(x, y, n), b[y][x], y * n + x]);
    cells.sort(function (a, c) { return (a[0] - c[0]) || (a[1] - c[1]) || (a[2] - c[2]); });
    var t = new Float64Array(n * n);
    for (var r = 0; r < cells.length; r++) t[cells[r][2]] = (r + 0.5) / (n * n);
    return t;
  }

  function halftoneF(x, y, n) {
    var X = 2 * x + 1, Y = 2 * y + 1;
    var dc = (X - n) * (X - n) + (Y - n) * (Y - n);
    var dk = Math.min(X * X, (2 * n - X) * (2 * n - X)) + Math.min(Y * Y, (2 * n - Y) * (2 * n - Y));
    return Math.min(dc, dk);
  }

  var MATRIX_DEFS = {
    'bayer-2': 2, 'bayer-4': 4, 'bayer-8': 8, 'bayer-16': 16,
    'cluster-4': [4, function (x, y, n) { var X = 2 * x + 1, Y = 2 * y + 1; return (X - n) * (X - n) + (Y - n) * (Y - n); }],
    'halftone-8': [8, halftoneF],
    'lines-h': [4, function (x, y, n) { return Math.abs(2 * y + 1 - n); }],
    'lines-v': [4, function (x, y, n) { return Math.abs(2 * x + 1 - n); }],
    'diagonal': [8, function (x, y, n) { return Math.abs(2 * ((x + y) % n) + 1 - n); }],
    'blue-noise': BLUE_NOISE_64,
    'halftone-16': [16, halftoneF],
    'diamond-8': [8, function (x, y, n) { return Math.abs(2 * x + 1 - n) + Math.abs(2 * y + 1 - n); }],
    'square-8': [8, function (x, y, n) { return Math.max(Math.abs(2 * x + 1 - n), Math.abs(2 * y + 1 - n)); }],
    'grid-8': [8, function (x, y, n) { return Math.min(Math.abs(2 * x + 1 - n), Math.abs(2 * y + 1 - n)); }],
    'cross-8': [8, function (x, y, n) {
      var a = Math.abs(2 * x + 1 - n), b = Math.abs(2 * y + 1 - n);
      return Math.max(a, b) + 2 * Math.min(a, b);
    }],
    'crosshatch-8': [8, function (x, y, n) {
      return Math.min(Math.abs(2 * ((x + y) % n) + 1 - n), Math.abs(2 * ((x - y + n) % n) + 1 - n));
    }],
    'zigzag-8': [8, function (x, y, n) { var z = Math.abs((x % n) - n / 2); return Math.abs(2 * ((y + z) % n) + 1 - n); }],
    'spiral-8': [8, function (x, y, n) {
      var u = 2 * x + 1 - n, v = 2 * y + 1 - n, r = Math.max(Math.abs(u), Math.abs(v)), p;
      if (v === -r) p = u + r; else if (u === r) p = 2 * r + v + r; else if (v === r) p = 4 * r + r - u; else p = 6 * r + r - v;
      return r * 8 * n + p;
    }],
    'bricks-8': [8, function (x, y, n) {
      var a = Math.min(y % 4, 3 - (y % 4)), b = (x + 4 * (Math.floor(y / 4) % 2)) % 8;
      return Math.min(2 * a, Math.min(b, 7 - b));
    }]
  };
  var matrixCache = {};

  function getMatrix(id) {
    if (matrixCache[id]) return matrixCache[id];
    var def = MATRIX_DEFS[id], n, t;
    if (typeof def === 'number') {
      n = def;
      var b = bayer(n);
      t = new Float64Array(n * n);
      for (var y = 0; y < n; y++) for (var x = 0; x < n; x++) t[y * n + x] = (b[y][x] + 0.5) / (n * n);
    } else if (typeof def === 'string') { // precomputed ranks, uint16 little-endian
      var bin = atob(def);
      n = Math.round(Math.sqrt(bin.length / 2));
      t = new Float64Array(n * n);
      for (var i = 0; i < n * n; i++) t[i] = ((bin.charCodeAt(2 * i) | (bin.charCodeAt(2 * i + 1) << 8)) + 0.5) / (n * n);
    } else {
      n = def[0];
      t = rankedMatrix(n, def[1]);
    }
    return (matrixCache[id] = { n: n, t: t });
  }

  function lowbias32(x) {
    x = x >>> 0;
    x ^= x >>> 16; x = Math.imul(x, 0x7feb352d);
    x ^= x >>> 15; x = Math.imul(x, 0x846ca68b);
    x ^= x >>> 16;
    return x >>> 0;
  }

  function lum(r, g, b) { return 0.299 * r + 0.587 * g + 0.114 * b; }

  // ---------------------------------------------------------------- pipeline stages

  function downscale(src, w, h, s) {
    var w2 = Math.ceil(w / s), h2 = Math.ceil(h / s);
    var out = new Float64Array(w2 * h2 * 3);
    if (s === 1) {
      for (var i = 0, j = 0; i < w * h; i++, j += 4) {
        out[i * 3] = src[j]; out[i * 3 + 1] = src[j + 1]; out[i * 3 + 2] = src[j + 2];
      }
      return { buf: out, w: w2, h: h2 };
    }
    for (var by = 0; by < h2; by++) {
      var y1 = Math.min((by + 1) * s, h);
      for (var bx = 0; bx < w2; bx++) {
        var x1 = Math.min((bx + 1) * s, w), r = 0, g = 0, b = 0, c = 0;
        for (var y = by * s; y < y1; y++) {
          for (var x = bx * s; x < x1; x++) {
            var k = (y * w + x) * 4;
            r += src[k]; g += src[k + 1]; b += src[k + 2]; c++;
          }
        }
        var o = (by * w2 + bx) * 3;
        out[o] = r / c; out[o + 1] = g / c; out[o + 2] = b / c;
      }
    }
    return { buf: out, w: w2, h: h2 };
  }

  function adjust(buf, s, w, h) {
    var br = s.brightness, ct = s.contrast, sat = s.saturation, gm = s.gamma, inv = s.invert;
    var bOff = br * 2.55;
    var ck = (100 + ct) / 100, cf = ck * ck;
    var sk = 1 + sat / 100;
    var ig = 1 / gm;
    var n = buf.length;
    for (var i = 0; i < n; i += 3) {
      var r = buf[i], g = buf[i + 1], b = buf[i + 2];
      if (br !== 0) { r = r + bOff; g = g + bOff; b = b + bOff; }
      if (ct !== 0) { r = (r - 127.5) * cf + 127.5; g = (g - 127.5) * cf + 127.5; b = (b - 127.5) * cf + 127.5; }
      if (sat !== 0) {
        var L = 0.299 * r + 0.587 * g + 0.114 * b;
        r = L + (r - L) * sk; g = L + (g - L) * sk; b = L + (b - L) * sk;
      }
      if (gm !== 1) {
        r = 255 * Math.pow(clamp(r, 0, 255) / 255, ig);
        g = 255 * Math.pow(clamp(g, 0, 255) / 255, ig);
        b = 255 * Math.pow(clamp(b, 0, 255) / 255, ig);
      }
      if (inv) { r = 255 - r; g = 255 - g; b = 255 - b; }
      buf[i] = clamp(r, 0, 255); buf[i + 1] = clamp(g, 0, 255); buf[i + 2] = clamp(b, 0, 255);
    }
    if (s.sharpen > 0) { // unsharp mask, 3x3 box blur with clamped edges (spec §4 step 7)
      var src = buf.slice(), k = s.sharpen / 50;
      for (var y = 0; y < h; y++) {
        for (var x = 0; x < w; x++) {
          for (var c = 0; c < 3; c++) {
            var sum = 0;
            for (var dy = -1; dy <= 1; dy++) {
              var yy = clamp(y + dy, 0, h - 1);
              for (var dx = -1; dx <= 1; dx++) sum += src[(yy * w + clamp(x + dx, 0, w - 1)) * 3 + c];
            }
            var o = (y * w + x) * 3 + c, v = src[o];
            buf[o] = clamp(v + (v - sum / 9) * k, 0, 255);
          }
        }
      }
    }
  }

  /** Median-cut palette from an RGB Float64Array buffer. Returns [[r,g,b], ...]. */
  function medianCut(buf, count, n) {
    var stride = count <= 65536 ? 1 : Math.ceil(count / 65536);
    var first = [];
    for (var i = 0; i < count; i += stride) first.push(i);
    var boxes = [first];
    while (boxes.length < n) {
      var best = -1, bestScore = 0, bestCh = 0;
      for (var bi = 0; bi < boxes.length; bi++) {
        var box = boxes[bi];
        if (box.length < 2) continue;
        var score = -1, ch = 0;
        for (var c = 0; c < 3; c++) {
          var lo = Infinity, hi = -Infinity;
          for (var k = 0; k < box.length; k++) {
            var v = buf[box[k] * 3 + c];
            if (v < lo) lo = v;
            if (v > hi) hi = v;
          }
          if (hi - lo > score) { score = hi - lo; ch = c; }
        }
        if (score > bestScore) { bestScore = score; best = bi; bestCh = ch; }
      }
      if (best < 0) break;
      var target = boxes[best].slice();
      var sc = bestCh;
      target.sort(function (a, b) { return buf[a * 3 + sc] - buf[b * 3 + sc]; });
      var m = Math.floor(target.length / 2);
      boxes[best] = target.slice(0, m);
      boxes.push(target.slice(m));
    }
    return boxes.map(function (box) {
      var rgb = [0, 0, 0];
      for (var c = 0; c < 3; c++) {
        var sum = 0;
        for (var k = 0; k < box.length; k++) sum += buf[box[k] * 3 + c];
        rgb[c] = Math.floor(sum / box.length + 0.5);
      }
      return rgb;
    });
  }

  function spreadOf(pv, k, C) {
    if (k < 2) return 0;
    var total = 0;
    for (var i = 0; i < k; i++) {
      var best = Infinity;
      for (var j = 0; j < k; j++) {
        if (j === i) continue;
        var d = 0;
        for (var c = 0; c < C; c++) { var dd = pv[i * C + c] - pv[j * C + c]; d += dd * dd; }
        if (d < best) best = d;
      }
      total += Math.sqrt(best);
    }
    var mean = total / k;
    return C === 3 ? mean / Math.sqrt(3) : mean;
  }

  function nearest(v, o, pv, k, C) {
    var best = 0, bestD = Infinity;
    for (var i = 0; i < k; i++) {
      var d = 0;
      for (var c = 0; c < C; c++) { var dd = v[o + c] - pv[i * C + c]; d += dd * dd; }
      if (d < bestD) { bestD = d; best = i; }
    }
    return best;
  }

  function errorDiffuse(buf, w, h, C, pv, k, kernel, serpentine, strength, out) {
    var div = kernel[0], ent = kernel[1], ne = ent.length;
    var dxs = new Int32Array(ne), dys = new Int32Array(ne), cf = new Float64Array(ne);
    for (var q = 0; q < ne; q++) { dxs[q] = ent[q][0]; dys[q] = ent[q][1]; cf[q] = ent[q][2] / div; }
    var e = new Float64Array(C);
    for (var y = 0; y < h; y++) {
      var rev = serpentine && (y % 2 === 1);
      for (var i = 0; i < w; i++) {
        var x = rev ? w - 1 - i : i;
        var o = (y * w + x) * C;
        var p = nearest(buf, o, pv, k, C);
        out[y * w + x] = p;
        for (var c = 0; c < C; c++) e[c] = (buf[o + c] - pv[p * C + c]) * strength;
        for (q = 0; q < ne; q++) {
          var nx = x + (rev ? -dxs[q] : dxs[q]), ny = y + dys[q];
          if (nx < 0 || nx >= w || ny >= h) continue;
          var no = (ny * w + nx) * C, co = cf[q];
          for (c = 0; c < C; c++) buf[no + c] += e[c] * co;
        }
      }
    }
  }

  // Riemersma: error carried along a Hilbert curve with a 16-entry weighted queue (spec §7.1).
  function riemersma(buf, w, h, C, pv, k, strength, out) {
    var n = 1, Q = 16, head = 0;
    while (n < w || n < h) n *= 2;
    var q = new Float64Array(Q * C), v = new Float64Array(C), rw = new Float64Array(Q);
    for (var j = 0; j < Q; j++) rw[j] = (j + 1) / 136;
    for (var d = 0; d < n * n; d++) {
      var x = 0, y = 0, t = d, sz = 1;
      while (sz < n) {
        var rx = 1 & (t >> 1), ry = 1 & (t ^ rx);
        if (ry === 0) {
          if (rx === 1) { x = sz - 1 - x; y = sz - 1 - y; }
          var tmp = x; x = y; y = tmp;
        }
        x += sz * rx; y += sz * ry; t >>= 2; sz <<= 1;
      }
      if (x >= w || y >= h) continue;
      var o = (y * w + x) * C;
      for (var c = 0; c < C; c++) {
        var acc = 0;
        for (j = 0; j < Q; j++) acc += rw[j] * q[((head + j) % Q) * C + c];
        v[c] = buf[o + c] + acc;
      }
      var p = nearest(v, 0, pv, k, C);
      out[y * w + x] = p;
      for (c = 0; c < C; c++) q[head * C + c] = (v[c] - pv[p * C + c]) * strength;
      head = (head + 1) % Q;
    }
  }

  // Knuth's dot diffusion class matrix and neighbours (dx, dy, weight), spec §7.2.
  var DOT_CLASS = [
    34, 48, 40, 32, 29, 15, 23, 31, 42, 58, 56, 53, 21, 5, 7, 10, 50, 62, 61, 45, 13, 1, 2, 18,
    38, 46, 54, 37, 25, 17, 9, 26, 28, 14, 22, 30, 35, 49, 41, 33, 20, 4, 6, 11, 43, 59, 57, 52,
    12, 0, 3, 19, 51, 63, 60, 44, 24, 16, 8, 27, 39, 47, 55, 36
  ];
  var DOT_NEIGHBOURS = [[-1, -1, 1], [0, -1, 2], [1, -1, 1], [-1, 0, 2], [1, 0, 2], [-1, 1, 1], [0, 1, 2], [1, 1, 1]];

  function dotDiffuse(buf, w, h, C, pv, k, strength, out) {
    var e = new Float64Array(C);
    for (var cls = 0; cls < 64; cls++) {
      var pos = DOT_CLASS.indexOf(cls), cx = pos % 8, cy = (pos - cx) / 8;
      for (var y = cy; y < h; y += 8) {
        for (var x = cx; x < w; x += 8) {
          var o = (y * w + x) * C, p = nearest(buf, o, pv, k, C);
          out[y * w + x] = p;
          for (var c = 0; c < C; c++) e[c] = (buf[o + c] - pv[p * C + c]) * strength;
          var W = 0, q, nb, nx, ny;
          for (q = 0; q < 8; q++) {
            nb = DOT_NEIGHBOURS[q]; nx = x + nb[0]; ny = y + nb[1];
            if (nx >= 0 && nx < w && ny >= 0 && ny < h && DOT_CLASS[(ny % 8) * 8 + (nx % 8)] > cls) W += nb[2];
          }
          if (W === 0) continue;
          for (q = 0; q < 8; q++) {
            nb = DOT_NEIGHBOURS[q]; nx = x + nb[0]; ny = y + nb[1];
            if (!(nx >= 0 && nx < w && ny >= 0 && ny < h && DOT_CLASS[(ny % 8) * 8 + (nx % 8)] > cls)) continue;
            var no = (ny * w + nx) * C, co = nb[2] / W;
            for (c = 0; c < C; c++) buf[no + c] += e[c] * co;
          }
        }
      }
    }
  }

  // Knoll pattern dithering: 16 candidates per pixel, chosen by the Bayer 8x8 value (spec §7.3).
  function knoll(buf, w, h, C, pv, k, strength, out) {
    var N = 16, B = getMatrix('bayer-8'), lumP = new Float64Array(k);
    for (var i = 0; i < k; i++) lumP[i] = C === 1 ? pv[i] : lum(pv[i * 3], pv[i * 3 + 1], pv[i * 3 + 2]);
    var err = new Float64Array(C), att = new Float64Array(C), cand = new Int32Array(N);
    for (var y = 0; y < h; y++) {
      for (var x = 0; x < w; x++) {
        var o = (y * w + x) * C, c;
        for (c = 0; c < C; c++) err[c] = 0;
        for (var j = 0; j < N; j++) {
          for (c = 0; c < C; c++) att[c] = buf[o + c] + err[c] * strength;
          var p = nearest(att, 0, pv, k, C);
          cand[j] = p;
          for (c = 0; c < C; c++) err[c] = err[c] + (buf[o + c] - pv[p * C + c]);
        }
        for (j = 1; j < N; j++) { // stable insertion sort by palette luminance
          var key = cand[j], q = j - 1;
          while (q >= 0 && lumP[cand[q]] > lumP[key]) { cand[q + 1] = cand[q]; q--; }
          cand[q + 1] = key;
        }
        var bv = Math.round(B.t[(y % 8) * 8 + (x % 8)] * 64 - 0.5);
        out[y * w + x] = cand[Math.floor(bv * N / 64)];
      }
    }
  }

  function thresholdDither(buf, w, h, C, pv, k, s, out) {
    var algo = s.algorithm, spread = spreadOf(pv, k, C);
    var mat = MATRIX_DEFS[algo] !== undefined ? getMatrix(algo) : null;
    var seedHash = lowbias32(s.seed >>> 0), seedHash2 = lowbias32((s.seed ^ 0x9E3779B9) >>> 0);
    var chanHash = [];
    for (var c0 = 0; c0 < C; c0++) chanHash.push(lowbias32((s.seed + c0) >>> 0));
    var cx = (w - 1) / 2, cy = (h - 1) / 2;
    var v = new Float64Array(C);
    for (var y = 0; y < h; y++) {
      var rowHash = lowbias32((seedHash ^ y) >>> 0);
      for (var x = 0; x < w; x++) {
        var t, f;
        if (mat) t = mat.t[(y % mat.n) * mat.n + (x % mat.n)];
        else if (algo === 'random') t = lowbias32((rowHash ^ x) >>> 0) / 4294967296;
        else if (algo === 'ign') { f = 0.06711056 * x + 0.00583715 * y; f = 52.9829189 * (f - Math.floor(f)); t = f - Math.floor(f); }
        else if (algo === 'rings') { var dx = x - cx, dy = y - cy; f = Math.sqrt(dx * dx + dy * dy) / 8; t = f - Math.floor(f); }
        else if (algo === 'triangular') {
          var u1 = lowbias32((rowHash ^ x) >>> 0) / 4294967296;
          var u2 = lowbias32((lowbias32((seedHash2 ^ y) >>> 0) ^ x) >>> 0) / 4294967296;
          t = (u1 + u2) * 0.5;
        } else t = 0.5;
        var off = algo === 'threshold' ? 0 : (t - 0.5) * s.strength * spread;
        var o = (y * w + x) * C;
        for (var c = 0; c < C; c++) {
          if (algo === 'rgb-noise') { // one independent threshold per channel (spec §8)
            var tc = lowbias32((lowbias32((chanHash[c] ^ y) >>> 0) ^ x) >>> 0) / 4294967296;
            off = (tc - 0.5) * s.strength * spread;
          }
          v[c] = buf[o + c] + off;
        }
        out[y * w + x] = nearest(v, 0, pv, k, C);
      }
    }
  }

  // ---------------------------------------------------------------- public API

  function runAlgorithm(work, w2, h2, C, pv, k, s, idx) {
    if (KERNELS[s.algorithm]) errorDiffuse(work, w2, h2, C, pv, k, KERNELS[s.algorithm], s.serpentine, s.strength, idx);
    else if (s.algorithm === 'riemersma') riemersma(work, w2, h2, C, pv, k, s.strength, idx);
    else if (s.algorithm === 'dot-diffusion') dotDiffuse(work, w2, h2, C, pv, k, s.strength, idx);
    else if (s.algorithm === 'knoll-8') knoll(work, w2, h2, C, pv, k, s.strength, idx);
    else thresholdDither(work, w2, h2, C, pv, k, s, idx);
  }

  function round255(v) { return Math.floor(v + 0.5); }

  /** One pass of the pipeline over RGBA pixels, with normalized settings `s`. */
  function onePass(image, s) {
    var w = image.width, h = image.height, src = image.data;
    var sc = s.scale, cell = s.ascii ? 8 * sc : sc;
    var ds = downscale(src, w, h, cell);
    var buf = ds.buf, w2 = ds.w, h2 = ds.h, n = w2 * h2, i, c;
    adjust(buf, s, w2, h2);

    var original = s.colorMode === 'original';
    var pal = original ? [] : s.adaptive >= 2 ? medianCut(buf, n, s.adaptive) : resolvePalette(s.palette);
    var k = pal.length, idx = new Uint16Array(n), out = new Uint8ClampedArray(w * h * 4), text = null;
    var pv, work, x, y, j;

    if (s.ascii) { // spec §10: dither cell luminance against 10 glyph levels
      pv = new Float64Array(10);
      for (i = 0; i < 10; i++) pv[i] = 255 * i / 9;
      work = new Float64Array(n);
      for (i = 0; i < n; i++) work[i] = lum(buf[i * 3], buf[i * 3 + 1], buf[i * 3 + 2]);
      runAlgorithm(work, w2, h2, 1, pv, 10, s, idx);
      var lums = pal.map(function (p) { return lum(p[0], p[1], p[2]); }), lo = 0, hi = 0;
      for (i = 1; i < k; i++) { if (lums[i] < lums[lo]) lo = i; if (lums[i] > lums[hi]) hi = i; }
      var bg = original ? [0, 0, 0] : pal[lo], fg = new Uint8Array(n * 3), prgb = new Float64Array(k * 3);
      for (i = 0; i < k * 3; i++) prgb[i] = pal[(i - (i % 3)) / 3][i % 3];
      for (i = 0; i < n; i++) {
        var f = original ? [round255(buf[i * 3]), round255(buf[i * 3 + 1]), round255(buf[i * 3 + 2])]
          : s.colorMode === 'rgb' ? pal[nearest(buf, i * 3, prgb, k, 3)] : pal[hi];
        fg[i * 3] = f[0]; fg[i * 3 + 1] = f[1]; fg[i * 3 + 2] = f[2];
      }
      for (y = 0; y < h; y++) {
        var cy = Math.floor(y / cell), gy = Math.floor((y % cell) / sc);
        for (x = 0; x < w; x++) {
          var ci = cy * w2 + Math.floor(x / cell), gx = Math.floor((x % cell) / sc);
          var on = (ASCII_GLYPHS[idx[ci]][gy] >> (7 - gx)) & 1;
          j = (y * w + x) * 4;
          if (on) { out[j] = fg[ci * 3]; out[j + 1] = fg[ci * 3 + 1]; out[j + 2] = fg[ci * 3 + 2]; }
          else { out[j] = bg[0]; out[j + 1] = bg[1]; out[j + 2] = bg[2]; }
          out[j + 3] = src[j + 3];
        }
      }
      var lines = [];
      for (y = 0; y < h2; y++) {
        var line = '';
        for (x = 0; x < w2; x++) line += ASCII_CHARS[idx[y * w2 + x]];
        lines.push(line);
      }
      text = lines.join('\n');
    } else if (original) { // spec §9: pixelate in the image's own colors
      for (y = 0; y < h; y++) {
        var r0 = Math.floor(y / sc) * w2;
        for (x = 0; x < w; x++) {
          var b0 = (r0 + Math.floor(x / sc)) * 3;
          j = (y * w + x) * 4;
          out[j] = round255(buf[b0]); out[j + 1] = round255(buf[b0 + 1]); out[j + 2] = round255(buf[b0 + 2]); out[j + 3] = src[j + 3];
        }
      }
    } else {
      var C;
      if (s.colorMode === 'luminance') {
        C = 1;
        pv = new Float64Array(k);
        for (i = 0; i < k; i++) pv[i] = lum(pal[i][0], pal[i][1], pal[i][2]);
        work = new Float64Array(n);
        for (i = 0; i < n; i++) work[i] = lum(buf[i * 3], buf[i * 3 + 1], buf[i * 3 + 2]);
      } else {
        C = 3;
        pv = new Float64Array(k * 3);
        for (i = 0; i < k; i++) { pv[i * 3] = pal[i][0]; pv[i * 3 + 1] = pal[i][1]; pv[i * 3 + 2] = pal[i][2]; }
        work = buf;
      }
      runAlgorithm(work, w2, h2, C, pv, k, s, idx);
      for (y = 0; y < h; y++) {
        var row = Math.floor(y / sc) * w2;
        for (x = 0; x < w; x++) {
          var p = pal[idx[row + Math.floor(x / sc)]];
          j = (y * w + x) * 4;
          out[j] = p[0]; out[j + 1] = p[1]; out[j + 2] = p[2]; out[j + 3] = src[j + 3];
        }
      }
    }
    return { data: out, width: w, height: h, palette: pal.map(toHex), text: text };
  }

  /**
   * Dither an image.
   * @param {{data: Uint8ClampedArray|Uint8Array, width: number, height: number}} image RGBA pixels (ImageData works)
   * @param {object} options recipe, see spec/ALGORITHMS.md
   * @returns {{data: Uint8ClampedArray, width: number, height: number, palette: string[], text: ?string, settings: object, ms: number}}
   */
  function dither(image, options) {
    var t0 = (typeof performance !== 'undefined' ? performance : Date).now();
    var s = normalizeSettings(options);
    var w = image.width, h = image.height, src = image.data;
    if (!w || !h || !src || src.length < w * h * 4) throw new Error('OpenDither: expected RGBA image data');
    var res = onePass(image, s);
    for (var i = 0; i < s.then.length; i++) res = onePass(res, s.then[i]); // spec §11
    res.settings = s;
    res.ms = (typeof performance !== 'undefined' ? performance : Date).now() - t0;
    return res;
  }

  /** Browser helper: dither an <img>, <canvas>, ImageBitmap or <video> frame, returns a new canvas. */
  function ditherToCanvas(source, options, canvas) {
    var w = source.naturalWidth || source.videoWidth || source.width;
    var h = source.naturalHeight || source.videoHeight || source.height;
    var tmp = document.createElement('canvas');
    tmp.width = w; tmp.height = h;
    var tctx = tmp.getContext('2d', { willReadFrequently: true });
    tctx.drawImage(source, 0, 0, w, h);
    var res = dither(tctx.getImageData(0, 0, w, h), options);
    canvas = canvas || document.createElement('canvas');
    canvas.width = w; canvas.height = h;
    canvas.getContext('2d').putImageData(new ImageData(res.data, w, h), 0, 0);
    return canvas;
  }

  return {
    version: VERSION,
    dither: dither,
    ditherToCanvas: ditherToCanvas,
    normalizeSettings: normalizeSettings,
    resolvePalette: resolvePalette,
    parseColor: parseColor,
    toHex: toHex,
    medianCut: medianCut,
    getMatrix: getMatrix,
    lowbias32: lowbias32,
    algorithms: ALGORITHMS,
    palettes: PALETTES,
    looks: LOOKS,
    asciiChars: ASCII_CHARS,
    asciiGlyphs: ASCII_GLYPHS,
    kernels: KERNELS,
    defaults: DEFAULTS
  };
});
