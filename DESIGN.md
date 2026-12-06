# Lanternfall — Design Document

A cozy pixel-art adventure that teaches Rust to developers who already know another
language (junior level). By the end, the player has written a working TCP server and
client that speak a text protocol — and understands every line.

## Pillars

1. **Immersive, not homework.** All code is written in an in-game editor. The player
   never has to leave the game.
2. **Real Rust, real compiler.** Code is compiled by the player's installed `rustc`.
   Compiler errors are shown verbatim *and* translated by Ferrous, the mentor.
3. **The world reacts.** Every solved challenge changes something visible: a bridge
   lowers, a gearbox spins, a beacon relights.
4. **Respect the player's experience.** Lessons compare Rust to other languages and
   move quickly through basics to spend time on what is actually new: ownership,
   borrowing, enums/match, error handling, traits, concurrency.

## Story

The **Lantern Network** once linked an archipelago: each island's beacon talked to the
great Lighthouse in the center. A storm called **the Static** wrecked it. The beacons
went dark, the islands lost contact, and the Keepers vanished.

The player washes up on **Wreck Shore** and meets **Ferrous**, a clockwork crab who
was the Keepers' assistant. Ferrous can read the machine-tongue *Rust* but its claws
are rusted shut. The player becomes its hands. Together they sail island to island,
relighting beacons, and finally rebuild the Lighthouse (server) so every beacon
(client) can reconnect.

### Characters

| Character | Role |
|---|---|
| **Ferrous** | Companion/mentor. Follows the player, explains compiler errors, gives hints. |
| **The Borrow Warden** | Magistrate of Warden's Isle. One law: every item has exactly one owner. Starts adversarial, becomes an ally — mirrors the player's relationship with the borrow checker. |
| **The Static** | Final antagonist: floods of connections and malformed data. Defeated by a robust, concurrent server. |
| Island NPCs | Each has a problem that is secretly a coding challenge. |

## Chapters

| # | Island | Concepts | Capstone |
|---|---|---|---|
| 0 | Wreck Shore | `main`, `println!`, `let`/`mut`, numeric types, `as`, functions, expressions, `if`, loops, ranges | Relight the first beacon |
| 1 | Tidewater | shadowing, `&str` parsing, `format!`, arrays, tuples, `loop` with break value | Launch Captain Brine's fleet |
| 2 | Warden's Isle | ownership, moves, `clone`, `&`/`&mut`, `String` vs `&str`, slices, scopes, NLL | Stand trial before the Warden |
| 3 | Cartographers' Guild | structs, enums, `impl`, `match`, patterns | Model the Lantern `Message` enum |
| 4 | The Wreckyard | `Option`, `Result`, `?`, `ok_or`/`ok_or_else`, custom error types, `panic!` vs recoverable | Salvage with fallible operations |
| 5 | The Archive | `Vec`, `HashMap`, `HashSet`, iterators (`zip`, `fold`), closures, `Fn`/`FnMut`/`FnOnce` | Index Keeper records |
| 6 | Clockwork Foundry | traits, generics, lifetimes, `Copy` rules, checked/saturating arithmetic, modules, crates | Interchangeable machine parts |
| 7 | Signal Tower | parsing, `FromStr`, `split`/`trim`/`parse`, `Box<T>`, `Rc<RefCell<T>>`, protocol design | The Lantern Protocol parser |
| 8 | The Hive | threads, `move`, channels, `Arc<Mutex<T>>` | Coordinate worker automatons |
| 9 | The Lighthouse | `TcpListener`, `TcpStream`, `BufReader`, `Box<dyn Error>`, `main() -> Result`, concurrent server + your own client | Defeat the Static |
| ★ | Dawn Harbor (epilogue) | worker pools + `Drop`, `Box<dyn Fn>`, extending the protocol (`ASK`); what's next: Cargo, `serde`, `async`/`tokio` | The new Keepers |

All chapters are implemented (50 challenges). The per-chapter bible — cast, challenge ids,
the canonical `Message`/`Tide`/`ParseError` model and continuity — is `content/STORY.md`.
The game compiles with plain `rustc` (no crates), so the epilogue presents Cargo, `serde`
and `tokio` as reading rather than challenges.

### The final project

The **Lantern Protocol** is line-based text, e.g.

```
REPORT island=Tidewater wind=12 tide=HIGH
```

The player's server accepts many beacon clients and broadcasts reports; the client
parses lines into typed structs and survives garbage input. Code from earlier chapters
carries forward: the `Message` enum (ch3), error types (ch4), parser (ch7), and
threading (ch8) all become part of the final project.

## Gameplay loop

1. Explore a top-down island; NPCs with work for you show a `!`.
2. Talk to them: story dialogue leads into a **coding challenge**.
3. The coding screen shows the lesson, the task, an editor, and a console.
4. Run (Ctrl+Enter): the game compiles with `rustc` and checks the result.
5. Errors → Ferrous explains them, plus the real compiler output (reading rustc
   errors is a skill we want players to build).
6. Pass → outro dialogue, world changes, lesson goes into the **Codex**.
7. Some challenges also **upgrade the editor** (see below), so the player's tools grow
   with their skills.

## Editor progression

The editor starts plain (highlighting, undo, auto-indent; vim keybindings are a
preference available from the start via F2). The story unlocks upgrades, defined in
`content/upgrades.toml` and toggleable in the F2 panel:

| After | Upgrade | What it does |
|---|---|---|
| The Rusted Gearbox | Bracket Pairs | auto-close `( [ { "`, matching bracket glow |
| The Signal Fire | Error Lens | compiler message at the end of the offending line |
| Mending the Nets | Word Completion | keywords, std items, own identifiers; doc preview |
| Launch Counter | Lantern Language Server (LSP) | background `rustc --emit=metadata` check while typing |
| The Borrowed Ledger | Hover Docs | docs for keywords/std items from `content/docs.toml` |
| The Trial | Quick Fixes | apply rustc's machine-applicable suggestions (Ctrl+.) |
| The Compass Rose | Navigator's Compass | Go to Definition (F12 / Ctrl+click, Alt+Left back) |
| The Salvage Manifest | Polishing Drum | `rustfmt` on Run / Ctrl+S |
| The Card Catalog | Card Catalog | symbol outline (Ctrl+O, type to filter) |
| The Assembly Line | Die Stamp | rename symbol (Ctrl+Shift+R) |
| Splitting Signals | Signal Tester | run your own `#[test]`s (Ctrl+T) |
| The Message Tubes | Hive Whisper | signature hints inside call parentheses |
| Defeat the Static | Lighthouse Lens | the warm Lighthouse editor theme |

Each upgrade is a physical item Ferrous builds into the workbench. After its story lines,
a **NEW ITEM UNLOCKED** card pops up (`unlock.rs`): the `sfx_item` fanfare, the item's
icon (`assets/sprites/icon_<id>.png`) popping in over golden rays, its name and summary,
then "Press E / Enter to continue". The icons also appear next to each upgrade in the
settings lists.


## Technical design

- **Engine:** Rust + macroquad. World rendered at 320×180 into a render target and
  scaled by an integer factor. UI (editor, dialogue) rendered at native resolution.
- **Art:** PNG sprite sheets and tile atlases in `assets/` with JSON sidecars, loaded
  at startup by `assets.rs`. Anything missing falls back to the procedural placeholder
  drawing in `sprites.rs` / `world.rs`, so art can be replaced one file at a time.
  Assets were generated by local scripts (`art/src/`, `art/pix.py`; git-ignored, only the
  PNG/JSON output is tracked); the shared palette, style rules and the exact asset contract (frame sizes, sheet layouts,
  anchors, tile names, tint keys) are in `art/STYLE.md`. Trees and roofs are y-sorted
  with characters so you can walk behind them.
- **Content is data:** `content/` holds TOML for islands (ASCII maps, NPCs, gates,
  dialogue) and challenges (lesson, task, starter code, hidden tests, hints).
  No engine changes needed to add challenges.
- **Challenge runner** (`runner.rs`): writes player code (+ hidden tests in a
  `mod hidden_tests`) to `<save dir>/build/<id>/main.rs`, compiles with
  `rustc --error-format=json`, then either runs the binary and compares stdout
  (`mode = "stdout"`) or runs the test harness (`mode = "test"`). Runs on a
  background thread with a timeout (infinite loops can't hang the game).
- **Audio** (`audio.rs`): same pattern as the art. WAV/OGG files in `assets/audio/` are
  validated and loaded at startup; `name_N` files are random variants; the name prefix picks
  the volume slider (`music_`, `amb_`, `voice_`, effects). Footsteps follow the ground
  under the player, NPCs "babble" a blip from their voice every few letters while dialogue
  types out (`voice` field on an NPC, default by sprite), dialogue lines can carry a
  `sound`, and music/ambience follow the screen. Sounds are generated by `audio/src/*.py`
  with `audio/sfx.py`; `audio/SOUND.md` is the contract.
- **Splash** (`Mode::Splash` in `main.rs`): at startup, the studio splash: every PNG in
  `assets/splash/`, in filename order, 2.8 s each (shrunk on load to fit 2048 px; the window
  around each is filled with its top-left pixel's color; none = skipped), then ~3.4 s of Ferrous beside a dark beacon: the
  lantern lights (`sfx_beacon`), "made with Rust", fade to the title. The studio logos can't be skipped; a key/click skips the lantern scene.
- **Pause menu** (`pause.rs`, Esc while exploring): resume, settings (volumes, typing
  sounds, dialogue speed, vim mode and editor upgrades), codex, save & quit. Settings live
  in `settings.json`, shared by all save slots, and survive a new game.
- **Editor** (`editor.rs`, `editor/vim.rs`): custom monospace code editor — syntax
  highlighting, selection, clipboard, undo/redo, auto-indent, error squiggles with
  hover tooltips, status bar, the unlockable upgrades above, and a vim mode (normal /
  insert / visual / visual-line, operators `d c y > <` with motions and text objects,
  counts, registers, `f/t`, `/` search, `.` repeat, `:w :q :wq :run :<line>`).
- **Saves:** up to 3 slots (`save::SLOTS`), picked on the title (Enter; Del erases a slot,
  twice). Each slot is `slot<n>/progress.json` plus `slot<n>/code/<id>.rs` (player code
  persists); a pre-slots save is moved into `slot1/` on startup. They live in the per-user data
  folder (`%APPDATA%\Lanternfall`, `~/Library/Application Support/Lanternfall`,
  `$XDG_DATA_HOME/lanternfall`); `portable.txt` next to the exe keeps them in `save/` beside it.
  An old `./save` is copied over once. `progress.json` has a `version` (`save::SAVE_VERSION`;
  add a step to `save::migrate` when the format changes), is written atomically, and an
  unreadable file is moved aside as `progress.broken-<time>.json` instead of being overwritten.
- **Log:** `lanternfall.log` in the save folder (previous run: `lanternfall.prev.log`): startup,
  toolchain check, asset/audio problems, save errors and panics with a backtrace (`src/log.rs`).
- **Toolchain check** (`runner::check_toolchain`): finds rustc on PATH or in `~/.cargo/bin`
  (a fresh rustup isn't on the running game's PATH), requires `runner::MIN_RUST`, and links a
  hello world to catch a missing linker. Problems open a setup help screen from the title (H).
- **Display:** `Settings::ui_scale` (0 = auto by window height) scales all screens through
  `ui::begin_frame`/`ui::ui_camera`; lay screens out with `ui::sw()`/`ui::sh()`/`ui::mouse()`,
  never `screen_width()`/`mouse_position()`. Text is rasterized at the on-screen size.
  F11 / the Fullscreen setting toggle fullscreen (also applied at startup).
- **Editor font** (`src/fonts.rs`): a background scan of the system font folders and
  `<save dir>/fonts` collects upright monospace TTF/OTF files (family, weight) with
  ttf-parser. Settings pick family, weight (from the files installed) and size; `fonts::apply`
  loads it each time the settings change. Draw editor text with `ui::CODE_FONT` (a marker
  "size" that resolves to that font and size); the status bar and lessons keep the UI font.
  Variable fonts render their default instance and there are no ligatures.

## Content authoring

When you change English text, update the translations in `content/lang/es` and
`content/lang/pt-BR` too (the coverage test reports new untranslated keys; changed English text
isn't detected, so mention it in the commit). Translated files hold only text fields and are
merged over the English ones — rules in `content/lang/TRANSLATING.md`.

Challenge TOML fields: `id, title, giver, mode ("stdout"|"test"), intro, outro,
lesson, task, examples, starter, tests | expected_stdout, hints, forbid`.
`examples` is required: a fenced block of concrete calls and their results
(`f("  42 ")  // 42`), covering valid input and every kind of invalid input the
tests check, so the player never has to guess what input to expect.
Hidden `tests` are placed inside `mod hidden_tests { use super::*; ... }`.
Use ASCII only in content (the pixel font has no glyphs for fancy punctuation;
the loader converts the common ones).

Island TOML: ASCII `map` (legend in `src/world.rs`), `spawn`, `challenges` (in order),
`[gates]` mapping digit tiles to the challenge that opens them, and `[[npc]]` entries
(`sprite`, optional `tint`, `voice`, `appears_after` / `leaves_after` a challenge).
Optional island fields: `beacon_sprite`, `music`, `finale` (roll the credits after it).
Extra hover docs and error advice go in `content/docs/<island>.toml` and
`content/errors/<island>.toml` (error codes must be unique across files — a test checks).
`LF_ONLY=<island>` limits `cargo test` to one island while authoring. Credits text lives in
`content/credits.toml`.

## Debug hooks

Environment variables for testing without playing through:

- `LF_SCENE=splash|title|setup|slots|explore|dialogue|coding:<id>|codex|pause|settings|unlock:<upgrade id>|credits`
- `LF_ISLAND=<island id>`, `LF_DONE=all|id1,id2`
- `LF_SHOT=out.png` — save a screenshot after a few frames and exit
- `LF_RUN=1` — with `coding:<id>`, press Run automatically (screenshot after result)
- `LF_SOLVE=1` — load the reference solution from the challenge's `solution` field
- `LF_VIM=1` — turn on vim mode
- `LF_MAXIMIZED=1` — open the coding screen with the editor maximized
- `LF_KEYS=...` — type keys into the editor on open (`<Esc>`, `<CR>`, `<BS>`, `<Tab>`,
  `<C-r>`, `<C-Space>`, `<C-.>`)
- `LF_SETTINGS=1` — open the F2 editor settings panel
- `LF_FRAMES=n` — frames to wait before `LF_SHOT` (default 45)
- `LF_SAVE_DIR=dir` — use a different save folder
- `LF_SLOT=1|2|3` — play in that save slot
- `LF_SPLASH_T=secs` — with `LF_SCENE=splash`, start the splash at that time (2.8 s per logo,
  then the lantern scene; with one logo it lights at 3.7)
- `LF_UI_SCALE=0|75|100|...|200` — interface size override
- `LF_CODE_FONT="JetBrains Mono"`, `LF_CODE_FONT_WEIGHT=700`, `LF_CODE_FONT_SIZE=24` — editor font
- `LF_SCENE=setup` with `LF_TOOLCHAIN=missing|nodefault|old|nolinker` — the Rust setup help screen
- `LF_CODEX_SEL=n` — with `LF_SCENE=codex`, open on the n-th entry
- `LF_SETTINGS_END=px` — open settings scrolled by `px` (no number: to the end)
