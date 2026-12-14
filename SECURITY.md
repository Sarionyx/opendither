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
- **Videos** (desktop apps and CLIs): decoded and encoded by FFmpeg, which you install yourself
  (OpenDither never downloads it for you).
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
- **Updates**: the apps never connect to the internet. *Help → Check for Updates* only opens the
  releases page in your browser.
- **CI**: the test workflow has read-only repository access. Only the release workflow, which runs
  on version tags, can publish releases. Dependabot proposes dependency updates weekly, and the
  audit workflow checks every Rust and Python dependency against the public advisory databases.

## Verifying a download

OpenDither's apps are not code-signed: the project has no paid certificate. Windows SmartScreen may
warn the first time (*More info → Run anyway*), and macOS needs *right-click → Open* the first time.
To make sure a file really comes from this repository and wasn't changed, every release has:

- **`SHA256SUMS.txt`**: the SHA-256 of every file. Compare it with your download:
  - Windows (PowerShell): `Get-FileHash OpenDither-Windows.exe`
  - macOS: `shasum -a 256 OpenDither-macOS.zip`
  - Linux: `sha256sum -c SHA256SUMS.txt --ignore-missing`
- **Build attestations**: a signed record, kept by GitHub, that the file was built by this
  repository's release workflow from the release's tag. With the GitHub CLI:
  `gh attestation verify OpenDither-Windows.exe --repo Sarionyx/opendither`.
  The repository's *Attestations* page lists them too.
- **Software bills of materials**: `opendither-source.spdx.json` lists the Rust crates and the
  other packages the source uses, with their versions; `OpenDither-Python-apps.cdx.json` lists the
  Python packages, with exact versions, of the environment the Python apps were built from.

The install scripts in `packaging/` check every file against `SHA256SUMS.txt` before installing.
