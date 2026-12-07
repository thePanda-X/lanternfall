# Lanternfall

A pixel-art adventure that teaches Rust. Relight the beacons of a storm-wrecked
archipelago by writing real Rust code with Ferrous, a clockwork crab. By the end,
you'll build a TCP server and client from scratch.

See [DESIGN.md](DESIGN.md) for the story, curriculum and architecture.

**Licence:** the source code is MIT OR Apache-2.0 ([LICENSE-MIT](LICENSE-MIT),
[LICENSE-APACHE](LICENSE-APACHE)). Art, audio and content (`assets/`, `audio/`, `art/`,
`content/`) are all rights reserved -- see [ASSETS-LICENSE.md](ASSETS-LICENSE.md).
Dependencies: [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt). Copyright (c) 2026 Panda Studios.

## Running

Requires a Rust toolchain, 1.85 or newer (the game compiles your code with `rustc`). If it's missing, the title screen offers setup help (H).

```
cargo run --release
```

Saves, settings and a log file (`lanternfall.log`) live in `%APPDATA%\Lanternfall` (Windows), `~/Library/Application Support/Lanternfall` (macOS) or `~/.local/share/lanternfall` (Linux).
Compiled challenges are a cache in `%LOCALAPPDATA%\Lanternfall\build` (Windows), `~/Library/Caches/Lanternfall/build` (macOS) or `$XDG_CACHE_HOME/lanternfall/build` (Linux, usually `~/.cache/lanternfall/build`); it's safe to delete, and folders unused for two weeks are removed at startup. With `LF_SAVE_DIR` or `portable.txt` the cache stays in the save folder (`build/`).

Release builds on Windows have no console window (log output goes to `lanternfall.log`), and `build.rs` embeds the lantern icon and version info in the .exe (it needs the Windows SDK's resource compiler, which the MSVC build tools include; without it the build only warns).

## Controls

| Where | Keys |
|---|---|
| Anywhere | F11: fullscreen. Interface size: pause menu > Settings > Display. Code font, weight and size: Settings > Editor font (any installed monospace font, or put `.ttf`/`.otf` files in the `fonts` folder inside the save folder) |
| Exploring | WASD / ZQSD / arrows: move, E / Space: talk, C: codex, Esc: pause menu (settings: audio, text speed, editor tools) |
| Dialogue | E / Space / Enter / click: next |
| Coding | Ctrl+Enter or F5: run, F1: hint, F2: editor settings (vim mode, upgrades), Esc: back, Ctrl+Z/Y: undo/redo, Ctrl+/: comment, Tab / Shift+Tab: indent, Ctrl+F: find (Enter / F3 next, Shift+Enter / Shift+F3 previous), Ctrl+G: go to line, F8 / Shift+F8: next / previous error or `todo!()`, Alt+Up/Down: move lines, Shift+Alt+Up/Down: copy lines, Ctrl+D: duplicate line, Ctrl+= / Ctrl+- / Ctrl+0: code size, F4: maximize the editor, Ctrl+J: show/hide the console (maximized), Shift+wheel: scroll sideways, double / triple click: select word / line |
| Coding (vim) | the usual vim keys (`/` search, `:<line>` go to line, Ctrl+F/B page); `:w` save, `:q` back, `:run` run. Ctrl+C / Ctrl+X / Ctrl+/ act on the visual selection. Unlocked tools get leader mappings (leader = Space by default): `<leader>x` run, `<leader>gd` go to definition, `<C-o>` jump back, `K` docs, `<leader>o` outline, `<leader>rn` rename, `<leader>ca` quick fix, `<leader>t` my tests, `<leader>f` format. Rebind them (and the leader) in Settings (F2 or the pause menu) |
| Unlocked upgrades | Ctrl+Space: completion, Ctrl+.: quick fix, hover for docs, F12 / Ctrl+click: go to definition (Alt+Left back), Ctrl+O: symbol outline, Ctrl+Shift+R: rename, Ctrl+T: run your own tests, Ctrl+S: save (+ format) |

## Development

```
cargo test
```

The tests check:
- every challenge's reference `solution` passes and every `starter` fails (real `rustc` runs),
  in every language,
- every NPC is reachable on its island, given the gates opened so far,
- translations are complete, keep the English code apart from text, and translate every
  interface string the code uses,
- editor editing behavior, the syntax highlighter, and the test-output parser.

Content lives in `content/` (TOML) — see DESIGN.md "Content authoring".

## Languages

English, Spanish (Spain) and Brazilian Portuguese. The game starts in the system language and
can be switched from Settings > Language or with L on the title screen. Translations live in
`content/lang/<code>/` — see `content/lang/TRANSLATING.md`. In code, wrap player-visible text in
`tr("...")` / `trf("... {name}", &[("name", &x)])` (`n_("...")` for constants) and add the
string to each `content/lang/*/ui.toml`. `LF_LANG=es` limits the content tests to a language
(and sets the language in debug runs).

## Art

Sprites and tiles are PNGs in `assets/`, loaded at startup (missing files fall back to
placeholder drawings). Only the finished sprites are tracked in git; the scripts that
generated them (`art/src/`, `art/pix.py`) are kept locally and are git-ignored.

`art/STYLE.md` is the style guide and the exact format contract, so replacement art
from any tool works as long as it follows the same sheet layouts and anchors.

The app icon, a lit beacon, is in `art/icon/`: `lanternfall.png` (32 px, transparent) is
built into the window icon and the Windows .exe by `build.rs`, and `lanternfall_1024.png`
(the night-sky tile) becomes the macOS and Linux icon in `scripts/package.sh`.

## Audio

Sounds work the same way: WAV/OGG files in `assets/audio/` are loaded at startup
(missing ones are silent), so you can drop in replacements without rebuilding.
`name_0.wav`, `name_1.wav`... are random variants of `name`; an optional `name.json`
(`{ "gain": 0.8 }`) adjusts the level. Each sound is generated by a script in
`audio/src/`, and `audio/SOUND.md` is the format contract and sound guide
(16-bit 44.1 kHz WAV, naming, loudness targets).

```
python audio/src/voices_a.py   # rebuilds the voice blips + audio/previews/*.png
```
Debug hooks for screenshots / jumping to scenes are listed in DESIGN.md.

## Releases

`.github/workflows/release.yml` builds, tests and packages Windows, macOS (one universal
`.app`) and Linux archives (binary + `assets/` + `content/` + licences + `README-PLAYERS.txt`),
plus an installer per platform, and smoke-tests each one:

| Platform | Installer | Built by |
|---|---|---|
| Windows | `lanternfall-<v>-windows-x86_64-setup.exe`: per-user install (no admin), Start menu entry, uninstaller; a newer setup upgrades in place | Inno Setup 6, `installer/windows/lanternfall.iss` |
| macOS | `lanternfall-<v>-macos-universal.dmg`: drag the app onto Applications | `hdiutil` |
| Linux | `lanternfall-<v>-linux-x86_64.AppImage`: one file, `chmod +x` and run | `appimagetool` |

Updates: the game checks `releases/latest` on GitHub at startup (`src/update.rs`) and shows
a notice on the title screen; the player installs the new version over the old one. Saves
live in the per-user data folder, so installs, upgrades and uninstalls never touch them.
Keep the Windows `AppId` in the `.iss` unchanged forever: it's how a new setup finds the old
install. Pre-release tags (`v0.2.0-beta.1`) are published as pre-releases, which the check
ignores. Push a tag to publish a GitHub Release:

```
git tag v0.1.0 && git push origin v0.1.0
```

Run it manually from the Actions tab (workflow_dispatch) to get the archives as build
artifacts without a release. To package locally into `dist/`:

```
scripts/package.sh                                  # macOS / Linux
powershell -ExecutionPolicy Bypass -File scripts\package.ps1   # Windows
```

Add `--installer` (`-Installer` on Windows) to also build the installer. Debug hook:
`LF_UPDATE=9.9.9` shows the update notice without asking GitHub.

## Website

`site/` is the game's website (Astro + Bun, deployed by Cloudflare Pages to
<https://rust.panda-studio.net>). See `site/README.md`.
