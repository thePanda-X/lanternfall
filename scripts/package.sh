#!/usr/bin/env bash
# Build a release and package it as dist/lanternfall-<version>-<platform>.tar.gz
# (binary + assets/ + content/ + README-PLAYERS.txt + LICENSE*).
#
# Usage: scripts/package.sh [--target <rust target triple>] [--platform <name>] [--no-build]
#   --target    cross-compile for this triple (e.g. x86_64-apple-darwin)
#   --platform  archive suffix (default: guessed from the OS/arch, e.g. linux-x86_64)
#   --no-build  package an existing build instead of running cargo build
# Env: VERSION overrides the version (default: Cargo.toml's package version).
set -euo pipefail

cd "$(dirname "$0")/.."

target=""
platform=""
build=1
while [ $# -gt 0 ]; do
    case "$1" in
        --target) target="$2"; shift 2 ;;
        --platform) platform="$2"; shift 2 ;;
        --no-build) build=0; shift ;;
        -h|--help) sed -n '2,10p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 1 ;;
    esac
done

version="${VERSION:-$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)}"
version="${version#v}"

if [ -z "$platform" ]; then
    os="$(uname -s)"; arch="$(uname -m)"
    if [ -n "$target" ]; then arch="${target%%-*}"; fi
    case "$arch" in arm64) arch="aarch64" ;; amd64) arch="x86_64" ;; esac
    case "$os" in
        Linux) platform="linux-$arch" ;;
        Darwin) platform="macos-$arch" ;;
        MINGW*|MSYS*|CYGWIN*) platform="windows-$arch" ;;
        *) platform="$(echo "$os" | tr '[:upper:]' '[:lower:]')-$arch" ;;
    esac
fi

if [ -n "$target" ]; then
    bin_dir="target/$target/release"
    target_args=(--target "$target")
else
    bin_dir="target/release"
    target_args=()
fi

if [ "$build" = 1 ]; then
    cargo build --release ${target_args[@]+"${target_args[@]}"}
fi

exe="lanternfall"
if [ -f "$bin_dir/lanternfall.exe" ]; then exe="lanternfall.exe"; fi
if [ ! -f "$bin_dir/$exe" ]; then
    echo "binary not found: $bin_dir/$exe" >&2
    exit 1
fi

name="lanternfall-$version-$platform"
stage="dist/$name"
rm -rf "$stage"
mkdir -p "$stage"
cp "$bin_dir/$exe" "$stage/"
cp -R assets content "$stage/"
cp README-PLAYERS.txt "$stage/"
for f in LICENSE*; do
    [ -e "$f" ] && cp "$f" "$stage/"
done

case "$platform" in
    windows-*)
        archive="dist/$name.zip"
        rm -f "$archive"
        (cd dist && zip -qr "$name.zip" "$name")
        ;;
    *)
        archive="dist/$name.tar.gz"
        rm -f "$archive"
        tar -C dist -czf "$archive" "$name"
        ;;
esac
rm -rf "$stage"
echo "$archive"
