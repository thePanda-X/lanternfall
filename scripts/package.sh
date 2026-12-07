#!/usr/bin/env bash
# Build a release and package it into dist/.
#
#   Linux / other:  dist/lanternfall-<version>-<platform>.tar.gz
#                   (binary + assets/ + content/ + README-PLAYERS.txt + licences + CHANGELOG.md)
#   macOS:          dist/lanternfall-<version>-<platform>.zip holding Lanternfall.app
#                   (+ README-PLAYERS.txt, licences, CHANGELOG.md next to it)
#
# With --installer, also:
#   macOS:          dist/lanternfall-<version>-<platform>.dmg (the same files plus an
#                   Applications shortcut to drag the app onto; hdiutil)
#   Linux:          dist/lanternfall-<version>-<platform>.AppImage (one file to download and
#                   run; needs appimagetool on PATH or in $APPIMAGETOOL)
#
# Usage: scripts/package.sh [--target <triple>] [--universal] [--platform <name>] [--no-build] [--installer]
#   --target     cross-compile for this triple (e.g. x86_64-apple-darwin)
#   --universal  macOS only: build aarch64 + x86_64 and merge them with lipo (platform
#                defaults to macos-universal)
#   --platform   archive suffix (default: guessed from the OS/arch, e.g. linux-x86_64)
#   --no-build   package an existing build instead of running cargo build
#   --installer  also make the .dmg (macOS) or .AppImage (Linux)
# Env: VERSION overrides the version (default: Cargo.toml's package version).
set -euo pipefail

cd "$(dirname "$0")/.."

target=""
platform=""
universal=0
build=1
installer=0
while [ $# -gt 0 ]; do
    case "$1" in
        --target) target="$2"; shift 2 ;;
        --universal) universal=1; shift ;;
        --platform) platform="$2"; shift 2 ;;
        --no-build) build=0; shift ;;
        --installer) installer=1; shift ;;
        -h|--help) sed -n '2,25p' "$0"; exit 0 ;;
        *) echo "unknown argument: $1" >&2; exit 1 ;;
    esac
done

version="${VERSION:-$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -n1)}"
version="${version#v}"
os="$(uname -s)"

if [ "$universal" = 1 ]; then
    if [ "$os" != Darwin ]; then echo "--universal needs macOS (lipo)" >&2; exit 1; fi
    if [ -n "$target" ]; then echo "--universal and --target don't mix" >&2; exit 1; fi
    platform="${platform:-macos-universal}"
fi

if [ -z "$platform" ]; then
    arch="$(uname -m)"
    if [ -n "$target" ]; then arch="${target%%-*}"; fi
    case "$arch" in arm64) arch="aarch64" ;; amd64) arch="x86_64" ;; esac
    case "$os" in
        Linux) platform="linux-$arch" ;;
        Darwin) platform="macos-$arch" ;;
        MINGW*|MSYS*|CYGWIN*) platform="windows-$arch" ;;
        *) platform="$(echo "$os" | tr '[:upper:]' '[:lower:]')-$arch" ;;
    esac
fi

# Build (unless --no-build) and print the path of the built binary for one target ("" = host).
built_binary() {
    local t="$1" dir args=()
    if [ -n "$t" ]; then dir="target/$t/release"; args=(--target "$t"); else dir="target/release"; fi
    if [ "$build" = 1 ]; then
        cargo build --release --locked ${args[@]+"${args[@]}"} >&2
    fi
    if [ -f "$dir/lanternfall.exe" ]; then echo "$dir/lanternfall.exe"; return; fi
    if [ ! -f "$dir/lanternfall" ]; then echo "binary not found: $dir/lanternfall" >&2; exit 1; fi
    echo "$dir/lanternfall"
}

# The game data, copied into $1: assets/ and content/, without the writer-only docs
# (content/STORY.md, content/lang/TRANSLATING.md, content/lang/*/GLOSSARY.md -- the game
# never reads Markdown files).
copy_data() {
    cp -R assets content "$1/"
    find "$1/content" -name '*.md' -type f -delete
}

# What the player gets to read: README, licences, notices, changelog. Copied into $1.
copy_docs() {
    cp README-PLAYERS.txt CHANGELOG.md THIRD-PARTY-NOTICES.txt ASSETS-LICENSE.md "$1/"
    for f in LICENSE*; do
        [ -e "$f" ] && cp "$f" "$1/"
    done
}

name="lanternfall-$version-$platform"
stage="dist/$name"
rm -rf "$stage"
mkdir -p "$stage"

if [ "$os" = Darwin ]; then
    # Lanternfall.app/Contents/
    #   Info.plist
    #   MacOS/lanternfall           (universal binary with --universal)
    #   MacOS/assets -> ../Resources/assets, MacOS/content -> ../Resources/content
    #   Resources/assets/, Resources/content/, Resources/lanternfall.icns
    # The game looks for assets/ and content/ next to its executable; the symlinks keep the
    # data in Resources/, where codesign expects it (it rejects folders in MacOS/).
    app="$stage/Lanternfall.app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    exe="$app/Contents/MacOS/lanternfall"
    if [ "$universal" = 1 ]; then
        arm="$(built_binary aarch64-apple-darwin)"
        x86="$(built_binary x86_64-apple-darwin)"
        lipo -create "$arm" "$x86" -output "$exe"
        lipo -info "$exe"
    else
        bin="$(built_binary "$target")"
        cp "$bin" "$exe"
    fi
    chmod +x "$exe"
    copy_data "$app/Contents/Resources"
    ln -s ../Resources/assets "$app/Contents/MacOS/assets"
    ln -s ../Resources/content "$app/Contents/MacOS/content"

    icon_key=""
    if [ -f art/icon/lanternfall_1024.png ] && command -v iconutil >/dev/null && command -v sips >/dev/null; then
        iconset="$(mktemp -d)/lanternfall.iconset"
        mkdir -p "$iconset"
        for s in 16 32 128 256 512; do
            sips -z "$s" "$s" art/icon/lanternfall_1024.png --out "$iconset/icon_${s}x${s}.png" >/dev/null
            sips -z "$((s * 2))" "$((s * 2))" art/icon/lanternfall_1024.png --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
        done
        iconutil -c icns "$iconset" -o "$app/Contents/Resources/lanternfall.icns"
        rm -rf "$(dirname "$iconset")"
        icon_key="	<key>CFBundleIconFile</key>
	<string>lanternfall</string>"
    else
        echo "note: no icon (needs art/icon/lanternfall_1024.png, sips and iconutil)" >&2
    fi

    # CFBundleVersion must be numbers and dots only.
    bundle_version="${version%%[-+]*}"
    cat > "$app/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>CFBundleDevelopmentRegion</key>
	<string>en</string>
	<key>CFBundleDisplayName</key>
	<string>Lanternfall</string>
	<key>CFBundleExecutable</key>
	<string>lanternfall</string>
	<key>CFBundleIdentifier</key>
	<string>com.pandastudios.lanternfall</string>
	<key>CFBundleInfoDictionaryVersion</key>
	<string>6.0</string>
	<key>CFBundleName</key>
	<string>Lanternfall</string>
	<key>CFBundlePackageType</key>
	<string>APPL</string>
	<key>CFBundleShortVersionString</key>
	<string>$version</string>
	<key>CFBundleVersion</key>
	<string>$bundle_version</string>
$icon_key
	<key>LSApplicationCategoryType</key>
	<string>public.app-category.educational-games</string>
	<key>LSMinimumSystemVersion</key>
	<string>10.12</string>
	<key>NSHighResolutionCapable</key>
	<true/>
	<key>NSHumanReadableCopyright</key>
	<string>Copyright (c) 2026 Panda Studios</string>
</dict>
</plist>
EOF
    plutil -lint "$app/Contents/Info.plist"

    # Ad-hoc sign the whole bundle (no Apple Developer ID): Apple Silicon refuses unsigned
    # code, and a bundle whose signature doesn't cover its Info.plist/resources is reported
    # as "damaged" instead of offering System Settings > Privacy & Security > Open Anyway.
    if codesign --force --sign - --timestamp=none "$app"; then
        codesign --verify --strict --verbose=2 "$app"
    else
        echo "warning: ad-hoc codesign of $app failed; shipping it unsigned" >&2
    fi
    copy_docs "$stage"

    archive="dist/$name.zip"
    rm -f "$archive"
    # ditto keeps the executable bit, symlinks and the signature's extended attributes.
    ditto -c -k --keepParent "$stage" "$archive"

    if [ "$installer" = 1 ]; then
        # The disk image: open it, drag Lanternfall onto Applications (replacing an older
        # version there; saves live in ~/Library/Application Support, so they stay).
        ln -s /Applications "$stage/Applications"
        dmg="dist/$name.dmg"
        rm -f "$dmg"
        # hdiutil now and then fails with "Resource busy" on CI machines: retry.
        for try in 1 2 3; do
            hdiutil create -volname Lanternfall -srcfolder "$stage" -fs HFS+ -format UDZO -ov "$dmg" >&2 && break
            [ "$try" = 3 ] && { echo "hdiutil failed" >&2; exit 1; }
            sleep 5
        done
        rm "$stage/Applications"
        echo "$dmg"
    fi
else
    bin="$(built_binary "$target")"
    cp "$bin" "$stage/"
    copy_data "$stage"
    copy_docs "$stage"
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

    if [ "$installer" = 1 ]; then
        if [ "$os" != Linux ]; then echo "--installer: only macOS (.dmg) and Linux (.AppImage)" >&2; exit 1; fi
        # AppDir layout: the game folder as-is in usr/lib/lanternfall (it finds assets/ and
        # content/ next to its binary), started by AppRun. Saves go to ~/.local/share.
        appdir="dist/$name.AppDir"
        rm -rf "$appdir"
        mkdir -p "$appdir/usr/lib"
        cp -R "$stage" "$appdir/usr/lib/lanternfall"
        printf '%s\n' '#!/bin/sh' \
            'here="$(dirname "$(readlink -f "$0")")"' \
            'exec "$here/usr/lib/lanternfall/lanternfall" "$@"' > "$appdir/AppRun"
        chmod +x "$appdir/AppRun"
        cat > "$appdir/lanternfall.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Lanternfall
Comment=Relight the islands. Learn Rust.
Comment[es]=Vuelve a encender las islas. Aprende Rust.
Comment[pt_BR]=Reacenda as ilhas. Aprenda Rust.
Exec=lanternfall
Icon=lanternfall
Terminal=false
Categories=Game;Education;
X-AppImage-Version=$version
DESKTOP
        # The icon at 256 px if ImageMagick is around (it's on GitHub's Ubuntu runners). It's
        # a 64 px pixel-art grid, so a point filter keeps it crisp (an exact 4x).
        if command -v magick >/dev/null; then
            magick art/icon/lanternfall_1024.png -filter point -resize 256x256 "$appdir/lanternfall.png"
        elif [ "$os" = Linux ] && command -v convert >/dev/null; then
            convert art/icon/lanternfall_1024.png -filter point -resize 256x256 "$appdir/lanternfall.png"
        else
            cp art/icon/lanternfall_1024.png "$appdir/lanternfall.png"
        fi
        tool="${APPIMAGETOOL:-appimagetool}"
        appimage="dist/$name.AppImage"
        rm -f "$appimage"
        case "$platform" in *aarch64*) arch=aarch64 ;; *) arch=x86_64 ;; esac
        # No FUSE on CI machines: the tool (itself an AppImage) runs extracted instead of mounted.
        APPIMAGE_EXTRACT_AND_RUN=1 ARCH="$arch" "$tool" --no-appstream "$appdir" "$appimage" >&2
        rm -rf "$appdir"
        echo "$appimage"
    fi
fi
rm -rf "$stage"
echo "$archive"
