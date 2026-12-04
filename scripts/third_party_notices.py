#!/usr/bin/env python3
"""Regenerate THIRD-PARTY-NOTICES.txt from Cargo.lock (run after changing dependencies).

Lists every crate compiled into the shipped binaries (normal dependencies for the release
targets, proc-macros included), its licence, and the licence text it ships, read from the
crate sources in the local cargo registry. Needs `cargo fetch` to have run.

Usage: python scripts/third_party_notices.py   (writes THIRD-PARTY-NOTICES.txt)
"""
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TARGETS = ["x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-gnu"]
# For "A OR B" crates we redistribute under the first licence in this list.
PREFERENCE = ["MIT", "Zlib", "BSD-3-Clause", "BSD-2-Clause", "Apache-2.0", "Unlicense", "MPL-2.0"]
FILE_HINTS = {
    "MIT": ["MIT"],
    "Apache-2.0": ["APACHE"],
    "Zlib": ["ZLIB"],
    "BSD-3-Clause": ["BSD"],
    "BSD-2-Clause": ["BSD"],
    "Unlicense": ["UNLICENSE"],
    "Unicode-3.0": ["UNICODE"],
    "MPL-2.0": ["MPL"],
}
# Assets embedded in a crate's binary that carry their own licence.
MIT_BODY = (
        "Permission is hereby granted, free of charge, to any person obtaining a copy\n"
        "of this software and associated documentation files (the \"Software\"), to deal\n"
        "in the Software without restriction, including without limitation the rights\n"
        "to use, copy, modify, merge, publish, distribute, sublicense, and/or sell\n"
        "copies of the Software, and to permit persons to whom the Software is\n"
        "furnished to do so, subject to the following conditions:\n\n"
        "The above copyright notice and this permission notice shall be included in all\n"
        "copies or substantial portions of the Software.\n\n"
        "THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\n"
        "IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\n"
        "FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\n"
        "AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\n"
        "LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\n"
        "OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\n"
        "SOFTWARE.\n"
)
EXTRA = {
    "macroquad": (
        "ProggyClean.ttf (macroquad's built-in default font)",
        "MIT",
        "ProggyClean.ttf\nCopyright (c) 2004, 2005 Tristan Grimmer\n\n" + MIT_BODY,
    ),
}


def cargo(*args):
    return subprocess.run(["cargo", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def shipped_crates():
    """(name, version) of every crate in the release binaries, over all shipped targets."""
    found = set()
    for t in TARGETS:
        out = cargo("tree", "--locked", "-e", "normal", "--target", t, "--prefix", "none", "--no-dedupe")
        for line in out.splitlines():
            parts = line.split()
            if len(parts) >= 2 and parts[1].startswith("v"):
                found.add((parts[0], parts[1][1:]))
    return found


def choose(expr):
    """Licences we redistribute under, from an SPDX expression (AND keeps all, OR picks one)."""
    expr = expr.replace("/", " OR ")
    chosen = []
    for conj in re.split(r"\s+AND\s+", expr):
        alts = [a.strip(" ()") for a in re.split(r"\s+OR\s+", conj)]
        alts = [a for a in alts if a]
        for pref in PREFERENCE:
            if pref in alts:
                chosen.append(pref)
                break
        else:
            chosen.extend(alts)
    return chosen


def licence_files(directory):
    names = sorted(os.listdir(directory))
    return [n for n in names if re.match(r"(?i)^(licen[cs]e|copying|notice|unlicense)", n) and os.path.isfile(os.path.join(directory, n))]


def texts_for(directory, licences):
    files = licence_files(directory)
    picked = []
    for lic in licences:
        hints = FILE_HINTS.get(lic, [lic.upper()])
        match = [f for f in files if any(h in f.upper() for h in hints)]
        if not match and len(licences) == 1:
            # A plain LICENSE / COPYING file holds the single licence.
            match = [f for f in files if re.match(r"(?i)^(licen[cs]e|copying)(\.(md|txt))?$", f)]
        picked.extend(m for m in match if m not in picked)
    picked.extend(f for f in files if f.upper().startswith("NOTICE") and f not in picked)
    return [(f, open(os.path.join(directory, f), encoding="utf-8", errors="replace").read().strip() + "\n") for f in picked]


def main():
    meta = json.loads(cargo("metadata", "--format-version", "1", "--locked"))
    want = shipped_crates()
    root_name = meta["packages"][[p["id"] for p in meta["packages"]].index(meta["resolve"]["root"])]["name"]
    pkgs = sorted(
        (p for p in meta["packages"] if (p["name"], p["version"]) in want and p["name"] != root_name),
        key=lambda p: (p["name"], p["version"]),
    )
    missing = []
    seen = {}  # licence text -> first crate that printed it
    body = []
    for p in pkgs:
        expr = p.get("license") or "(see licence file)"
        chosen = choose(expr) if p.get("license") else []
        texts = texts_for(os.path.dirname(p["manifest_path"]), chosen)
        title = f"{p['name']} {p['version']}"
        body.append("=" * 78)
        body.append(title)
        body.append(f"Licence: {expr}" + (f"  (used under: {' AND '.join(chosen)})" if chosen and (" OR " in expr or "/" in expr) else ""))
        authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a).strip() for a in p.get("authors") or [])
        if authors:
            body.append(f"Authors: {authors}")
        if p.get("repository"):
            body.append(f"Source: {p['repository']}")
        body.append("=" * 78)
        if not texts and chosen == ["MIT"]:
            # Some crates don't include their licence file in the published package.
            texts = [("MIT licence (standard text; the crate package has no licence file)",
                      f"Copyright (c) {authors or p['name'] + ' developers'}\n\n" + MIT_BODY)]
        if not texts:
            missing.append(title)
        for fname, text in texts:
            key = re.sub(r"\s+", " ", text)
            if key in seen:
                body.append(f"[{fname}: identical to the text printed for {seen[key]}]\n")
            else:
                seen[key] = f"{title} ({fname})"
                body.append(f"--- {fname} ---\n")
                body.append(text)
        if p["name"] in EXTRA:
            what, lic, text = EXTRA[p["name"]]
            body.append(f"--- Embedded asset: {what}, licence: {lic} ---\n")
            body.append(text)
        body.append("")

    summary = []
    for p in pkgs:
        summary.append(f"  {p['name']:<22} {p['version']:<22} {p.get('license') or '(see text)'}")
    for name, (what, lic, _) in EXTRA.items():
        summary.append(f"  {what} (in {name}): {lic}")

    header = (
        "LANTERNFALL - THIRD-PARTY NOTICES\n"
        "=================================\n\n"
        "Lanternfall's program is built with the open-source Rust crates listed below.\n"
        "Each is used under the licence shown; where a crate offers a choice (\"A OR B\"),\n"
        "it is redistributed under the licence noted. The full licence texts and copyright\n"
        "notices, as shipped by each crate, follow the list.\n\n"
        "This file is generated by scripts/third_party_notices.py from Cargo.lock.\n\n"
        f"Crates ({len(pkgs)}):\n\n"
    )
    out = header + "\n".join(summary) + "\n\n\n" + "\n".join(body)
    with open(os.path.join(ROOT, "THIRD-PARTY-NOTICES.txt"), "w", encoding="utf-8", newline="\n") as f:
        f.write(out)
    print(f"{len(pkgs)} crates written to THIRD-PARTY-NOTICES.txt")
    if missing:
        print("No licence file found for: " + ", ".join(missing), file=sys.stderr)
        sys.exit(1)


if __name__ == "__main__":
    main()
