<div align="center">

<img src="art/icon/lanternfall_1024.png" alt="Lanternfall icon: a lit lighthouse at night" width="128" height="128">

# Lanternfall

**Relight the islands. Learn Rust.**

A cozy pixel-art adventure for programmers. Write real Rust, compiled by the real
compiler, to relight the beacons of a storm-darkened archipelago.

[![Latest release](https://img.shields.io/github/v/release/thePanda-X/lanternfall?style=flat-square&color=e0a040&label=download)](https://github.com/thePanda-X/lanternfall/releases/latest)
[![CI](https://img.shields.io/github/actions/workflow/status/thePanda-X/lanternfall/ci.yml?branch=master&style=flat-square&label=tests)](https://github.com/thePanda-X/lanternfall/actions/workflows/ci.yml)
![Platforms](https://img.shields.io/badge/Windows%20%C2%B7%20macOS%20%C2%B7%20Linux-1d3552?style=flat-square)
[![Licence](https://img.shields.io/badge/code-MIT%20%2F%20Apache--2.0-1d3552?style=flat-square)](#licence)

[**Download**](https://github.com/thePanda-X/lanternfall/releases/latest) ·
[Website](https://rust.panda-studio.net) ·
[How it plays](#how-it-plays) ·
[Build from source](#build-from-source)

<br>

<img src="site/src/assets/shots/en/explore_wreck_shore.png" alt="Wreck Shore: the player and Ferrous, a clockwork crab, on a sandy beach" width="820">

</div>

## The night the lights went out

The Lantern Network once linked every island of the archipelago to a great Lighthouse at
its center. Then a storm of pure noise, **the Static**, garbled every signal, and one by
one the beacons went dark.

You wash up on Wreck Shore with your boat in pieces. The beach is quiet, except for a small
clockwork crab muttering at a broken lantern. His name is **Ferrous**. He can read Rust,
the machine-tongue, but his claws are rusted shut. So you write the code.

Every solution changes the world: a bridge lowers, a gearbox spins, a beacon relights.
By the end you've built your own concurrent TCP server and the clients that talk to it.

<table>
  <tr>
    <td width="50%"><img src="site/src/assets/shots/en/dialogue.png" alt="Ferrous introducing Warden's Isle in a dialogue box"></td>
    <td width="50%"><img src="site/src/assets/shots/en/explore_tidewater.png" alt="Tidewater, a village with a wooden dock"></td>
  </tr>
  <tr>
    <td align="center"><sub>Every island has people whose problems are secretly coding challenges.</sub></td>
    <td align="center"><sub>Tidewater, the second island.</sub></td>
  </tr>
</table>

## How it plays

<img src="site/src/assets/shots/en/coding_error.png" alt="The coding screen: lesson on the left, editor top right, compiler output and Ferrous's advice bottom right">

1. **Explore** a top-down island. Anyone with work for you shows a `!`.
2. **Talk** to them. Their problem turns into a coding challenge, with a short lesson
   beside the editor.
3. **Run** your code. It's compiled by your own `rustc` and checked against the task.
4. **Read the errors.** The compiler's output appears exactly as rustc prints it, because
   reading it is a skill worth having. Ferrous explains it in plain words.
5. **Pass**, and the world changes. The lesson goes into your Codex, and sometimes Ferrous
   builds a new tool into your editor.

Stuck? Every challenge has hints, plus worked examples of valid and invalid inputs.

## What you'll learn

Lanternfall is for people who can already program in another language (Python, JavaScript,
C#, Java, Go, C++...). It moves quickly through the basics and slows down where Rust is
genuinely new. Lessons compare Rust with the languages you already know.

| | Chapter | |
|---|---|---|
| 0 | **The basics** | Variables, functions and `println!`, at a programmer's pace |
| 1 | **Data & control flow** | Types, loops, `if` as an expression, your first `match` |
| 2 | **Ownership & borrowing** | One owner, `&` and `&mut`, and why nothing is freed twice |
| 3 | **Structs & enums** | Model your data and let pattern matching do the work |
| 4 | **Option, Result & errors** | No nulls, no exceptions: errors are values, and `?` passes them on |
| 5 | **Collections & iterators** | `Vec`, `HashMap`, closures and chains of `map`, `filter`, `collect` |
| 6 | **Traits, generics & modules** | Shared behavior, lifetimes and a tidy crate |
| 7 | **Parsing & protocols** | Turn untrusted text into types, and reject what doesn't fit |
| 8 | **Concurrency** | Threads, channels and `Arc<Mutex<T>>`, with the compiler watching your back |
| 9 | **Networking** | The finale: your own concurrent TCP server and client |

...and a little more after that. We won't spoil it.

Every chapter builds a piece of one real project: a text protocol, its parser and the server
that speaks it. **50 challenges** across **11 islands**, roughly **15–25 hours** to finish.

## An editor that grows with you

<img src="site/src/assets/shots/en/unlock.png" alt="A NEW ITEM UNLOCKED card for the Bracket Pairs upgrade" align="right" width="420">

You write every line in the game's own editor. Syntax highlighting, undo, auto-indent and
find are there from the first minute, and so is a **full vim mode** (press F2).

As you relight beacons, Ferrous builds **13 upgrades** into your workbench, among them:

- **Bracket Pairs** and **Error Lens**
- **Word Completion** and hover docs
- **Lantern Language Server**, which checks your code in the background as you type
- **Quick fixes** from rustc's own suggestions

The rest are out to sea.

You can use any installed monospace font, at any weight and size.

<br clear="right">

## Get started

1. **Install Rust** (1.85 or newer) from [rustup.rs](https://rustup.rs); the defaults are
   fine. On Windows, let it install the Visual Studio C++ Build Tools when it asks.
2. **[Download Lanternfall](https://github.com/thePanda-X/lanternfall/releases/latest)**
   for your system:

   | System | Installer | Portable |
   |---|---|---|
   | Windows 10/11 (64-bit) | `...-windows-x86_64-setup.exe` | `.zip` |
   | macOS 11+ (Apple Silicon & Intel) | `...-macos-universal.dmg` | `.zip` |
   | Linux (x86_64, X11 or XWayland) | `...-linux-x86_64.AppImage` | `.tar.gz` |

3. **Play.** The title screen checks your Rust install and walks you through anything
   that's missing.

The game isn't signed with a paid certificate yet, so your system may warn you the first
time. On **Windows**, click *More info* → *Run anyway*. On **macOS**, open it once, then
go to *System Settings → Privacy & Security* and click *Open Anyway*.

Lanternfall is free: no ads, no account and no telemetry. It plays offline. The only network
request is an optional check for new versions at startup, which you can turn off in
Settings → Gameplay. It speaks **English**, **Español** and **Português (Brasil)**; press L
on the title screen to switch.

<details>
<summary><b>Controls</b></summary>

| Where | Keys |
|---|---|
| Anywhere | F11: fullscreen. Interface size: pause menu > Settings > Display. Code font, weight and size: Settings > Editor font (any installed monospace font, or put `.ttf`/`.otf` files in the `fonts` folder inside the save folder) |
| Exploring | WASD / ZQSD / arrows: move, E / Space: talk, C: codex, Esc: pause menu (settings: audio, text speed, editor tools) |
| Dialogue | E / Space / Enter / click: next |
| Coding | Ctrl+Enter or F5: run, F1: hint, F2: editor settings (vim mode, upgrades), Esc: back, Ctrl+Z/Y: undo/redo, Ctrl+/: comment, Tab / Shift+Tab: indent, Ctrl+F: find (Enter / F3 next, Shift+Enter / Shift+F3 previous), Ctrl+G: go to line, F8 / Shift+F8: next / previous error or `todo!()`, Alt+Up/Down: move lines, Shift+Alt+Up/Down: copy lines, Ctrl+D: duplicate line, Ctrl+= / Ctrl+- / Ctrl+0: code size, F4: maximize the editor, Ctrl+J: show/hide the console (maximized), Shift+wheel: scroll sideways, double / triple click: select word / line |
| Coding (vim) | the usual vim keys (`/` search, `:<line>` go to line, Ctrl+F/B page); `:w` save, `:q` back, `:run` run. Ctrl+C / Ctrl+X / Ctrl+/ act on the visual selection. Unlocked tools get leader mappings (leader = Space by default): `<leader>x` run, `<leader>gd` go to definition, `<C-o>` jump back, `K` docs, `<leader>o` outline, `<leader>rn` rename, `<leader>ca` quick fix, `<leader>t` my tests, `<leader>f` format. Rebind them (and the leader) in Settings (F2 or the pause menu) |
| Unlocked upgrades | Ctrl+Space: completion, Ctrl+.: quick fix, hover for docs, F12 / Ctrl+click: go to definition (Alt+Left back), Ctrl+O: symbol outline, Ctrl+Shift+R: rename, Ctrl+T: run your own tests, Ctrl+S: save (+ format) |

</details>

## Build from source

Lanternfall is written in Rust with [macroquad](https://macroquad.rs). With Rust 1.85 or newer:

```
git clone https://github.com/thePanda-X/lanternfall.git
cd lanternfall
cargo run --release
```

On Linux you'll also need the X11, OpenGL and ALSA headers
(`libx11-dev libxi-dev libgl1-mesa-dev libasound2-dev` on Debian/Ubuntu).

`cargo test` compiles every challenge's reference solution and starter code with the real
`rustc`, in every language. See **[DEVELOPMENT.md](DEVELOPMENT.md)** for tests, translations,
art and audio pipelines, and packaging, and **[DESIGN.md](DESIGN.md)** for the design and
architecture (it contains spoilers).

## Licence

The **source code** is dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE),
at your option. The **art, audio and story content** (`assets/`, `audio/`, `art/`, `content/`)
are all rights reserved; see [ASSETS-LICENSE.md](ASSETS-LICENSE.md). Dependency licences are
in [THIRD-PARTY-NOTICES.txt](THIRD-PARTY-NOTICES.txt).

<div align="center">
<sub>Copyright © 2026 Panda Studios</sub>
</div>
