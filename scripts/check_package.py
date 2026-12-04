#!/usr/bin/env python3
"""Smoke-test a release archive made by package.sh / package.ps1.

Checks that it holds the binary, assets/, content/, the licences, notices and changelog, and
none of the writer-only docs. Exits non-zero (listing the problems) if anything is off.

Usage: python scripts/check_package.py dist/lanternfall-<version>-<platform>.(zip|tar.gz)
"""
import stat
import sys
import tarfile
import zipfile

DOCS = ["README-PLAYERS.txt", "CHANGELOG.md", "THIRD-PARTY-NOTICES.txt", "ASSETS-LICENSE.md", "LICENSE-MIT", "LICENSE-APACHE"]
# Sample of game data that must be present (relative to the data folder).
DATA = ["content/world.toml", "content/credits.toml", "content/lang/es/ui.toml", "content/lang/pt-BR/ui.toml", "assets/sprites/crab.png", "assets/splash/splash_large.png"]
FORBIDDEN_SUFFIX = ".md"  # under content/


def entries(path):
    """{name: (is_dir, mode or None)} for every archive entry, names without a trailing slash."""
    out = {}
    if path.endswith(".zip"):
        with zipfile.ZipFile(path) as z:
            for i in z.infolist():
                mode = i.external_attr >> 16 if i.create_system == 3 else None  # 3 = Unix
                out[i.filename.rstrip("/")] = (i.is_dir(), mode)
    else:
        with tarfile.open(path) as t:
            for m in t.getmembers():
                kind = stat.S_IFLNK if m.issym() else stat.S_IFDIR if m.isdir() else stat.S_IFREG
                out[m.name.rstrip("/")] = (m.isdir(), kind | m.mode)
    return out


def main(path):
    names = entries(path)
    roots = {n.split("/")[0] for n in names}
    problems = []
    if len(roots) != 1:
        problems.append(f"expected one top-level folder, found {sorted(roots)}")
    root = sorted(roots)[0]

    def has(rel):
        # Directories may be implicit in zips (only their files are listed).
        full = f"{root}/{rel}"
        return full in names or any(n.startswith(full + "/") for n in names)

    if has("Lanternfall.app"):
        app = "Lanternfall.app/Contents"
        exe = f"{app}/MacOS/lanternfall"
        data = f"{app}/Resources"
        for rel in [f"{app}/Info.plist", f"{app}/MacOS/assets", f"{app}/MacOS/content"]:
            if not has(rel):
                problems.append(f"missing {rel}")
    elif has("lanternfall.exe"):
        exe, data = "lanternfall.exe", ""
    else:
        exe, data = "lanternfall", ""

    if not has(exe):
        problems.append(f"missing binary {exe}")
    else:
        mode = names.get(f"{root}/{exe}", (False, None))[1]
        if mode is not None and not exe.endswith(".exe") and not mode & 0o111:
            problems.append(f"{exe} is not executable (mode {oct(mode)})")
    for rel in DATA:
        rel = f"{data}/{rel}" if data else rel
        if not has(rel):
            problems.append(f"missing {rel}")
    for doc in DOCS:
        if not has(doc):
            problems.append(f"missing {doc}")
    content = f"{root}/{data}/content/" if data else f"{root}/content/"
    for n in names:
        if n.startswith(content) and n.endswith(FORBIDDEN_SUFFIX):
            problems.append(f"writer-only doc shipped: {n}")

    print(f"{path}: {len(names)} entries under {root}/")
    if problems:
        for p in problems:
            print(f"  FAIL {p}")
        sys.exit(1)
    print("  OK: binary, assets, content, licences, notices and changelog present; no writer docs")


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    main(sys.argv[1])
