# Lanternfall -- itch.io store page (draft)

## Short pitch (tagline)

Relight a storm-wrecked archipelago by writing real Rust -- and finish by building your
own TCP server.

## Description

The Lantern Network once linked every island in the archipelago to the great Lighthouse
at its center. Then a storm-creature of pure noise, **the Static**, garbled every signal.
The beacons went dark and the Keepers vanished.

You wash up on Wreck Shore and meet **Ferrous**, a clockwork crab who can read the
machine-tongue *Rust* -- but whose claws are rusted shut. You become his hands. Island by
island, you help the locals with problems that are secretly coding challenges, and every
solution changes the world: a bridge lowers, a gearbox spins, a beacon relights.

**Lanternfall teaches Rust to programmers who already know another language.** It moves
quickly through the basics and spends its time on what's genuinely new: ownership and
borrowing, enums and `match`, `Option`/`Result` and the `?` operator, traits and
generics, iterators, and concurrency. Lessons compare Rust with Python, JavaScript and C++
where it helps.

**Real Rust, real compiler.** Every line you write is compiled by your own `rustc`.
Compiler errors are shown verbatim -- reading them is a skill worth having -- and Ferrous
translates them into plain advice.

**An editor that grows with you.** All code is written in the game's own editor:
syntax highlighting, undo/redo, auto-indent, and a full **vim mode** available from the
start. As the story progresses, Ferrous builds new tools into your workbench, IDE-style:
bracket pairs, inline error lens, word completion, a background language server that
checks your code as you type, hover docs, quick fixes from the compiler's suggestions,
go to definition, a symbol outline, rename symbol, a runner for your own `#[test]`s,
signature hints and `rustfmt` on save.

**Eleven islands, one real project.** From Wreck Shore through Tidewater, Warden's Isle,
the Cartographers' Guild, the Wreckyard, the Archive, the Clockwork Foundry, the Signal
Tower and the Hive, you build the pieces of the Lantern Protocol: a `Message` enum, error
types, a parser, a worker pool. At the Lighthouse it all comes together -- a concurrent
TCP server and beacon clients that parse a line-based protocol and shrug off the Static's
flood of garbage input. An epilogue at Dawn Harbor adds thread pools, `Drop` and trait
objects, and points you at what to learn next (Cargo, `serde`, `async`/`tokio`).

## Features

- 50 coding challenges across 10 chapters and an epilogue, 11 islands in all
- Compiled and tested by the real Rust compiler on your machine
- Ferrous explains compiler errors in plain language next to the real `rustc` output
- Hints when you're stuck; your code is saved per challenge
- In-game code editor with a vim mode (operators, motions, text objects, registers,
  search, `.` repeat, `:w`/`:q`/`:run`) and rebindable leader mappings
- 13 unlockable editor upgrades, including an LSP-style background checker, hover docs,
  go to definition, rename, quick fixes, a test runner and format on save
- A Codex that collects every lesson you've learned
- Ends with a real, concurrent TCP server and client speaking a text protocol you designed
- Cozy hand-made pixel art, music and sound; adjustable volumes and dialogue speed

## System requirements

- **A Rust toolchain is required.** Install it from https://rustup.rs (the default
  install includes `rustc` and `rustfmt`, which the game uses). On Windows, rustup will
  also ask for the Visual Studio C++ Build Tools.
- Windows 10/11 (x86_64), macOS (Apple Silicon or Intel), or Linux (x86_64, X11)
- OpenGL-capable graphics, 1280x720 or larger display
- Keyboard and mouse
- Familiarity with at least one other programming language is assumed
- The networking chapter only runs servers on 127.0.0.1; no internet connection needed

## Screenshot shot list

Captured with the debug hooks (`LF_SCENE`, `LF_ISLAND`, `LF_DONE`, `LF_SHOT`,
`LF_FRAMES`); current captures are in `store/screenshots/`.

| # | File | Shows |
|---|---|---|
| 1 | `01_title.png` | Title screen: night sea, sailboat, the dark Lighthouse |
| 2 | `02_explore_hive.png` | Exploring the Hive (ch8) with Ferrous; an automaton with a `!` quest marker |
| 3 | `03_explore_signal_tower.png` | Signal Tower (ch7) village and dock |
| 4 | `04_dialogue.png` | Dialogue box with Ferrous's portrait on Warden's Isle |
| 5 | `05_coding_ferrous_explains_error.png` | Coding screen: lesson on ownership, a moved-value error, Ferrous's explanation above the real E0382 output |
| 6 | `06_coding_tests_pass.png` | The Lantern Protocol capstone: enum code, "All 18 checks passed!" |
| 7 | `07_unlock_card.png` | "NEW ITEM UNLOCKED" card for the Navigator's Compass (go to definition) |
| 8 | `08_credits.png` | Credits: every beacon lit, the Lighthouse beam sweeping |

Still wanted (need manual setup or a capture of live interaction):

- Vim mode in action (`LF_VIM=1` plus `LF_KEYS`), showing the mode in the status bar
- Hover docs tooltip or the completion popup over code
- The Lighthouse finale challenge with a passing server test run
- The Codex screen
- A short GIF: run code -> beacon relights
