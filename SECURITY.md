# Security

## Reporting a vulnerability

Please report security issues privately through GitHub:
**Security → Report a vulnerability** on this repository. Don't open a public issue for them.

## What OpenDither trusts, and what it doesn't

Images, recipe files, pasted palettes and `<open-dither>` attributes are treated as untrusted input.

- **Web app**: runs entirely in the browser. A Content-Security-Policy allows only the app's own
  scripts and blocks every network request (`connect-src 'none'`), so images and recipes cannot be
  sent anywhere. User text (file names, recipes, palettes) is never inserted as HTML.
- **Recipes**: parsed as JSON, never evaluated. Every value is validated or clamped, unknown keys
  are ignored, and palettes are limited to 256 colors so a recipe cannot request unbounded work.
- **Desktop apps and CLIs** (Python and Rust): refuse decompression-bomb images (over ~89 megapixels), show file names
  and errors as plain text, and never execute code from files.
- **Website component**: reads only its own attributes. Cross-origin images without CORS headers
  are shown undithered rather than failing.
- **CI**: the test workflow has read-only repository access. Only the release workflow, which runs
  on version tags, can publish releases.
