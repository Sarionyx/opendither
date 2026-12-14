# winget

OpenDither is published to [winget](https://learn.microsoft.com/windows/package-manager/) as
`Sarionyx.OpenDither`. The package installs the three Windows programs from
`OpenDither-Windows.zip` as commands: `OpenDither` (the app), `opendither-cli` and `opendither-mcp`.

## Publishing a new version

After the GitHub release is out:

1. Write the manifests from the release's checksums:

   ```powershell
   python packaging/winget/make_manifest.py 0.4.0
   ```

2. Check them and try the install locally (the second command needs an administrator terminal once):

   ```powershell
   winget validate --manifest packaging/winget/manifests/s/Sarionyx/OpenDither/0.4.0
   winget settings --enable LocalManifestFiles
   winget install --manifest packaging/winget/manifests/s/Sarionyx/OpenDither/0.4.0
   ```

3. Submit them to [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) with a pull request
   from your GitHub account, either:
   - with [wingetcreate](https://github.com/microsoft/winget-create):
     `wingetcreate submit --prtitle "New version: Sarionyx.OpenDither 0.4.0" packaging/winget/manifests/s/Sarionyx/OpenDither/0.4.0`
     (it asks you to sign in to GitHub), or
   - by hand: fork winget-pkgs, copy the version folder to the same path under `manifests/`, and open
     a pull request.

   Microsoft's bots validate and scan the package; a moderator then merges it, usually within a few
   days. After that, `winget install Sarionyx.OpenDither` works for everyone, and later versions only
   need steps 1 to 3 again (`wingetcreate update` can do them in one go).
