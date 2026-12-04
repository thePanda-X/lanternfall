# Build a release and package it as dist\lanternfall-<version>-<platform>.zip
# (lanternfall.exe + assets\ + content\ + README-PLAYERS.txt + licences + notices + CHANGELOG.md).
# With -Installer, also dist\lanternfall-<version>-<platform>-setup.exe (Inno Setup 6, see
# installer\windows\lanternfall.iss) holding the same files.
#
# Usage: powershell -ExecutionPolicy Bypass -File scripts\package.ps1 [-Target <triple>] [-Platform <name>] [-NoBuild] [-Version <x.y.z>] [-Installer]
#   -Target    Rust target triple (default: host; e.g. x86_64-pc-windows-msvc)
#   -Platform  archive suffix (default: windows-x86_64 / windows-aarch64)
#   -NoBuild   package an existing build instead of running cargo build
#   -Version   default: $env:VERSION, else Cargo.toml's package version
#   -Installer also build the setup .exe (needs Inno Setup 6's ISCC.exe: on PATH, in
#              $env:ISCC, or in its default install folders)
param(
    [string]$Target = "",
    [string]$Platform = "",
    [switch]$NoBuild,
    [string]$Version = "",
    [switch]$Installer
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
Write-Output $archive

if ($Installer) {
    $iscc = $env:ISCC
    if (-not $iscc) { $iscc = (Get-Command ISCC.exe -ErrorAction SilentlyContinue).Source }
    if (-not $iscc) {
        $iscc = @(
            "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe",
            "$env:ProgramFiles\Inno Setup 6\ISCC.exe",
            "$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe"
        ) | Where-Object { Test-Path $_ } | Select-Object -First 1
    }
    if (-not $iscc) { throw "Inno Setup 6 (ISCC.exe) not found: install it or set `$env:ISCC" }

    $defines = @(
        "/DStageDir=$((Resolve-Path $stage).Path)",
        "/DVersion=$Version",
        "/DOutputDir=$((Resolve-Path dist).Path)",
        "/DOutputName=$name-setup"
    )
    # The .ico build.rs made for the .exe (newest build of this target), for the setup's icon.
    $ico = Get-ChildItem -Path (Join-Path $binDir "build") -Filter lanternfall.ico -Recurse -ErrorAction SilentlyContinue |
        Sort-Object LastWriteTime -Descending | Select-Object -First 1
    if ($ico) { $defines += "/DIconFile=$($ico.FullName)" } else { Write-Warning "no lanternfall.ico under $binDiruild: the setup gets Inno's default icon" }

    & $iscc /Q @defines installer\windows\lanternfall.iss
    if ($LASTEXITCODE -ne 0) { throw "ISCC failed" }
    Write-Output (Join-Path "dist" "$name-setup.exe")
}
Remove-Item -Recurse -Force $stage
