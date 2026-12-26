"""Write the winget manifests of a published release, for a pull request to microsoft/winget-pkgs.

    python packaging/winget/make_manifest.py 0.4.0

It reads the SHA-256 of OpenDither-Windows.zip from the release's SHA256SUMS.txt and writes
packaging/winget/manifests/s/Sarionyx/OpenDither/<version>/. To submit them, see packaging/winget/README.md.
"""
import sys
import urllib.request
from pathlib import Path

ID = "Sarionyx.OpenDither"
SCHEMA = "1.10.0"
REPO = "https://github.com/Sarionyx/opendither"
HERE = Path(__file__).resolve().parent


def main(version):
    base = f"{REPO}/releases/download/v{version}"
    with urllib.request.urlopen(f"{base}/SHA256SUMS.txt", timeout=30) as r:
        sums = dict(reversed(line.split(maxsplit=1)) for line in r.read().decode().splitlines() if line.strip())
    sha = sums.get("OpenDither-Windows.zip") or sums.get("*OpenDither-Windows.zip")
    if not sha:
        sys.exit("OpenDither-Windows.zip is not in the release's SHA256SUMS.txt")
    head = lambda kind: f"# yaml-language-server: $schema=https://aka.ms/winget-manifest.{kind}.{SCHEMA}.schema.json\n\n"  # noqa: E731
    files = {
        f"{ID}.yaml": head("version") + f"""PackageIdentifier: {ID}
PackageVersion: {version}
DefaultLocale: en-US
ManifestType: version
ManifestVersion: {SCHEMA}
""",
        f"{ID}.installer.yaml": head("installer") + f"""PackageIdentifier: {ID}
PackageVersion: {version}
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
- RelativeFilePath: OpenDither.exe
  PortableCommandAlias: OpenDither
- RelativeFilePath: opendither-cli.exe
  PortableCommandAlias: opendither-cli
- RelativeFilePath: opendither-mcp.exe
  PortableCommandAlias: opendither-mcp
Installers:
- Architecture: x64
  InstallerUrl: {base}/OpenDither-Windows.zip
  InstallerSha256: {sha.upper()}
ManifestType: installer
ManifestVersion: {SCHEMA}
""",
        f"{ID}.locale.en-US.yaml": head("defaultLocale") + f"""PackageIdentifier: {ID}
PackageVersion: {version}
PackageLocale: en-US
Publisher: Sarionyx
PublisherUrl: https://github.com/Sarionyx
PublisherSupportUrl: {REPO}/issues
PackageName: OpenDither
PackageUrl: {REPO}
License: MIT
LicenseUrl: {REPO}/blob/main/LICENSE
ShortDescription: Free and open-source dithering for images, videos and your camera.
Description: >-
  OpenDither turns images, videos and your camera into dithered art: 96 algorithms, palettes,
  layers, ASCII art and low-poly. It installs the desktop app (OpenDither), the command-line tool
  (opendither-cli) and an MCP server for AI assistants (opendither-mcp). Video needs FFmpeg.
Moniker: opendither
Tags:
- dither
- dithering
- pixel-art
- image
- halftone
- ascii-art
ReleaseNotesUrl: {REPO}/releases/tag/v{version}
ManifestType: defaultLocale
ManifestVersion: {SCHEMA}
""",
    }
    out = HERE / "manifests" / "s" / "Sarionyx" / "OpenDither" / version
    out.mkdir(parents=True, exist_ok=True)
    for name, text in files.items():
        (out / name).write_text(text, encoding="utf-8", newline="\n")
        print("wrote", out / name)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1].lstrip("v"))
