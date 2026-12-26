# Roadmap

Plans change with feedback: [open an issue](https://github.com/Sarionyx/opendither/issues/new/choose)
to suggest something or to say what matters most to you. Within each stage, items are in order of
priority, judged by how many people they help against how much they cost to build and maintain.

## Now (0.5.x): make what exists solid

1. **Fix what testers find.** The [Help test OpenDither](https://github.com/Sarionyx/opendither/issues/new/choose)
   form collects reports from Windows, macOS and Linux; bugs found there come first.
2. **winget package**: `winget install Sarionyx.OpenDither`, once Microsoft approves it.
3. **Linux feedback**: 0.4.0 was the first native Linux build. Wayland, scaling and drivers need
   real-world testing.

## Next (0.6): finer control

1. **Keyframes for layers, stacked algorithms and sound**: they are fixed for the whole video today.
2. **Trim and crop** a video before exporting it.
3. **Edge-aware low-poly**, so it can leave *experimental*.
4. **ARM64 builds** for Linux and Windows.

## Later

- More packages: Homebrew, Flatpak, PyPI and npm, if people ask for them.
- Code-signed apps, if the project gets a sponsor for the certificates.
- Plugins: GIMP, Photoshop, Blender.
- Ports to other languages (Go, C#, Swift…): anyone can start one, see
  [CONTRIBUTING.md](CONTRIBUTING.md#porting-to-a-new-language).

## Principles

These don't change, and new features have to fit them:

- **One spec.** Every engine follows [`spec/`](spec) bit for bit, so a recipe looks the same everywhere.
- **Offline and private.** The apps never connect to the internet and collect nothing. The web app
  can't send data anywhere.
- **Untrusted input is expected.** Images, recipes and video are checked and bounded.
- **Few dependencies.** The JavaScript engine has none; the others keep theirs small.
