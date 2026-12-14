# OpenDither installer for Windows, for the current user (no administrator rights).
#
#   irm https://raw.githubusercontent.com/Sarionyx/opendither/main/packaging/install.ps1 | iex
#
# It downloads the latest release, checks every file against the release's SHA256SUMS.txt, and
# installs OpenDither.exe, opendither-cli.exe and opendither-mcp.exe in %LOCALAPPDATA%\Programs\OpenDither,
# with a Start menu entry, and adds that folder to your PATH.
#
# Options, with:  & ([scriptblock]::Create((irm https://raw.githubusercontent.com/Sarionyx/opendither/main/packaging/install.ps1))) -WithFFmpeg
#   -WithFFmpeg    also install FFmpeg, which video needs, with winget
#   -Uninstall     remove what this script installed (your settings are kept)
#   -Destination   install somewhere else, without a Start menu entry or PATH change (portable)
param([switch]$WithFFmpeg, [switch]$Uninstall, [string]$Destination)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'  # the progress bar makes downloads much slower in PowerShell 5
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

$release = if ($env:OPENDITHER_RELEASE) { $env:OPENDITHER_RELEASE } else { 'https://github.com/Sarionyx/opendither/releases/latest/download' }
$portable = [bool]$Destination
$dir = if ($portable) { $Destination } else { Join-Path $env:LOCALAPPDATA 'Programs\OpenDither' }
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'OpenDither.lnk'
$files = [ordered]@{
    'OpenDither-Windows.exe'     = 'OpenDither.exe'
    'opendither-cli-Windows.exe' = 'opendither-cli.exe'
    'opendither-mcp-Windows.exe' = 'opendither-mcp.exe'
}

function Get-UserPath { [Environment]::GetEnvironmentVariable('Path', 'User') }
function Set-UserPath([string]$value) { [Environment]::SetEnvironmentVariable('Path', $value, 'User') }

if ($Uninstall) {
    foreach ($name in $files.Values) { Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $dir $name) }
    if (-not $portable) {
        Remove-Item -Force -ErrorAction SilentlyContinue $shortcut
        if ((Test-Path $dir) -and -not (Get-ChildItem $dir)) { Remove-Item $dir }
        $kept = ((Get-UserPath) -split ';' | Where-Object { $_ -and $_ -ne $dir }) -join ';'
        Set-UserPath $kept
    }
    Write-Host 'OpenDither removed. Your settings are kept.'
    return
}

$tmp = Join-Path ([IO.Path]::GetTempPath()) ("opendither-" + [Guid]::NewGuid())
New-Item -ItemType Directory -Force $tmp | Out-Null
try {
    Invoke-WebRequest -UseBasicParsing "$release/SHA256SUMS.txt" -OutFile (Join-Path $tmp 'SHA256SUMS.txt')
    $sums = @{}
    foreach ($line in Get-Content (Join-Path $tmp 'SHA256SUMS.txt')) {
        $hash, $name = $line -split '\s+\*?', 2
        if ($name) { $sums[$name.Trim()] = $hash.ToLower() }
    }
    foreach ($asset in $files.Keys) {
        $out = Join-Path $tmp $asset
        Invoke-WebRequest -UseBasicParsing "$release/$asset" -OutFile $out
        $got = (Get-FileHash -Algorithm SHA256 $out).Hash.ToLower()
        if ($sums[$asset] -ne $got) { throw "$asset does not match its checksum; nothing was installed" }
    }
    New-Item -ItemType Directory -Force $dir | Out-Null
    foreach ($asset in $files.Keys) { Move-Item -Force (Join-Path $tmp $asset) (Join-Path $dir $files[$asset]) }
} finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $tmp
}

if ($portable) {
    Write-Host "Installed OpenDither in $dir."
} else {
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($shortcut)
    $link.TargetPath = Join-Path $dir 'OpenDither.exe'
    $link.WorkingDirectory = $dir
    $link.Save()
    $parts = (Get-UserPath) -split ';' | Where-Object { $_ }
    if ($parts -notcontains $dir) { Set-UserPath ((@($parts) + $dir) -join ';') }
    Write-Host "Installed OpenDither in $dir, with a Start menu entry."
    Write-Host 'opendither-cli and opendither-mcp work in new terminals.'
}

# FFmpeg is only needed for video; everything else works without it
if (Get-Command ffmpeg -ErrorAction SilentlyContinue) {
    Write-Host 'FFmpeg found: video works too.'
} elseif ($WithFFmpeg -and (Get-Command winget -ErrorAction SilentlyContinue)) {
    Write-Host 'Installing FFmpeg with winget...'
    winget install --id Gyan.FFmpeg --exact
} else {
    Write-Host 'Video needs FFmpeg, which is not installed. To add it:  winget install --id Gyan.FFmpeg --exact'
}
