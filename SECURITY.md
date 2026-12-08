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
- **Videos** (desktop apps and CLIs): decoded and encoded by FFmpeg, which you install yourself.
  OpenDither runs `ffmpeg` and `ffprobe` as separate processes with an argument list, never through
  a shell, and passes file names as `file:` URLs so a file name can't be read as an option or a
  network protocol. Keep FFmpeg up to date, since it parses the video files.
- **MCP server**: runs on your computer with your permissions and only when your AI assistant
  starts it. It reads the files it is asked to dither, writes only image, text or video files with
  an allowed extension into folders that already exist, never writes over its input, and never
  replaces an existing file unless the request says `overwrite: true`. It makes no network
  requests. Your assistant can still ask it to read any image you can read, so keep your
  assistant's usual permission prompts on.
- **Camera and microphone**: used only while you have them turned on, processed locally, and never
  recorded unless you press *Record*. The web app asks the browser for permission each time.
- **Website component**: reads only its own attributes. Cross-origin images without CORS headers
  are shown undithered rather than failing.
- **CI**: the test workflow has read-only repository access. Only the release workflow, which runs
  on version tags, can publish releases.
