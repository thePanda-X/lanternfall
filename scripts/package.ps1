# Build a release and package it as dist\lanternfall-<version>-<platform>.zip
# (lanternfall.exe + assets\ + content\ + README-PLAYERS.txt + licences + notices + CHANGELOG.md).
#
# Usage: powershell -ExecutionPolicy Bypass -File scripts\package.ps1 [-Target <triple>] [-Platform <name>] [-NoBuild] [-Version <x.y.z>]
#   -Target    Rust target triple (default: host; e.g. x86_64-pc-windows-msvc)
#   -Platform  archive suffix (default: windows-x86_64 / windows-aarch64)
#   -NoBuild   package an existing build instead of running cargo build
#   -Version   default: $env:VERSION, else Cargo.toml's package version
param(
    [string]$Target = "",
    [string]$Platform = "",
    [switch]$NoBuild,
    [string]$Version = ""
)
$ErrorActionPreference = "Stop"

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

if (-not $Version) { $Version = $env:VERSION }
if (-not $Version) {
    $line = Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.*)"' | Select-Object -First 1
    $Version = $line.Matches[0].Groups[1].Value
}
$Version = $Version -replace '^v', ''

if (-not $Platform) {
    $arch = "x86_64"
    if ($Target) { $arch = $Target.Split('-')[0] }
    elseif ($env:PROCESSOR_ARCHITECTURE -eq "ARM64") { $arch = "aarch64" }
    $Platform = "windows-$arch"
}

if ($Target) { $binDir = "target\$Target\release" } else { $binDir = "target\release" }

if (-not $NoBuild) {
    if ($Target) { cargo build --release --target $Target } else { cargo build --release }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed" }
}

$exe = Join-Path $binDir "lanternfall.exe"
if (-not (Test-Path $exe)) { throw "binary not found: $exe" }

$name = "lanternfall-$Version-$Platform"
$stage = Join-Path "dist" $name
if (Test-Path $stage) { Remove-Item -Recurse -Force $stage }
New-Item -ItemType Directory -Force $stage | Out-Null

Copy-Item $exe $stage
Copy-Item -Recurse assets (Join-Path $stage "assets")
Copy-Item -Recurse content (Join-Path $stage "content")
# Writer-only docs (content\STORY.md, content\lang\TRANSLATING.md, content\lang\*\GLOSSARY.md)
# stay out: the game never reads Markdown files.
Get-ChildItem -Recurse -File -Filter "*.md" (Join-Path $stage "content") | Remove-Item -Force
Copy-Item README-PLAYERS.txt, CHANGELOG.md, THIRD-PARTY-NOTICES.txt, ASSETS-LICENSE.md $stage
Get-ChildItem -File -Filter "LICENSE*" | ForEach-Object { Copy-Item $_.FullName $stage }

$archive = Join-Path "dist" "$name.zip"
if (Test-Path $archive) { Remove-Item -Force $archive }
# Prefer Windows' bundled bsdtar: Windows PowerShell 5.1's Compress-Archive writes
# backslashes into zip paths, which other unzip tools mishandle.
$tar = Join-Path $env:SystemRoot "System32\tar.exe"
if (Test-Path $tar) {
    & $tar -a -c -f $archive -C dist $name
    if ($LASTEXITCODE -ne 0) { throw "tar failed" }
} else {
    Compress-Archive -Path $stage -DestinationPath $archive
}
Remove-Item -Recurse -Force $stage
Write-Output $archive
