LANTERNFALL
===========

A pixel-art adventure that teaches Rust. Relight the beacons of a storm-wrecked
archipelago by writing real Rust code with Ferrous, a clockwork crab.

Languages: English, Spanish (Spain) and Brazilian Portuguese. The game starts
in your system's language; switch any time with L on the title screen or in
Settings > Language.


1. INSTALL RUST FIRST
---------------------
Lanternfall compiles the code you write with your own Rust toolchain, so you
need it installed before you play.

  Go to https://rustup.rs and follow the instructions there.

The default install includes everything the game uses (rustc and rustfmt).
Afterwards, open a new terminal and check that this prints a version:

  rustc --version

(Windows: rustup may ask you to install the Visual Studio C++ Build Tools.
Say yes - rustc needs them to link programs.)


2. UNZIP AND RUN
----------------
  Windows:  unzip anywhere and double-click lanternfall.exe. Keep the
            "assets" and "content" folders next to it - the game needs them.

  macOS:    unzip and drag Lanternfall.app into your Applications folder,
            then open it. One app runs natively on both Apple Silicon and
            Intel Macs. See section 3 the first time you open it.

  Linux:    unpack anywhere and run ./lanternfall from the unpacked folder
            (keep "assets" and "content" next to it). It needs X11 or a
            Wayland desktop with XWayland (the default on GNOME and KDE),
            OpenGL, and these runtime libraries, which most desktops already
            have:
              Debian/Ubuntu:  libasound2 (libasound2t64 on Ubuntu 24.04+),
                              libgl1, libx11-6, libxi6
              Fedora:         alsa-lib, mesa-libGL, libX11, libXi
              Arch:           alsa-lib, libglvnd, libx11, libxi


3. "THIS APP IS NOT SIGNED" WARNINGS
-----------------------------------
The game isn't signed with a paid developer certificate, so your OS may warn
you the first time.

  Windows SmartScreen ("Windows protected your PC"):
    click "More info", then "Run anyway".

  macOS ("Apple could not verify Lanternfall is free of malware..."):
    1. Open Lanternfall once and click Done on the warning.
    2. Open System Settings > Privacy & Security and scroll down to
       Security: you'll see "Lanternfall was blocked...". Click
       "Open Anyway" and confirm with your password.
    3. Open Lanternfall again and choose "Open Anyway".
    (Right-click > Open no longer skips the warning since macOS 15.)
    Or, in Terminal, remove the download quarantine and open it normally:
      xattr -dr com.apple.quarantine /Applications/Lanternfall.app

  Linux: if it won't start, make it executable:  chmod +x lanternfall


4. FIREWALL PROMPT
------------------
In the last chapters you build a TCP server. The game only ever runs those
servers on 127.0.0.1 (your own computer). If your firewall asks whether to
allow network access, it's fine to deny public network access - nothing in
the game needs it.


5. PRIVACY
----------
Lanternfall plays fully offline and has no telemetry. To check your
solutions it runs rustc locally on the code you write, on your own computer.

Its only network request: when it starts, it asks GitHub's public API for
the latest Lanternfall release, to tell you on the title screen if a newer
version is out. Nothing about you, your code or your saves is sent. Turn it
off in Settings > Gameplay > Check for updates.


6. WHERE YOUR SAVES LIVE
------------------------
Progress (3 save slots: slot1, slot2, slot3), settings, the code you wrote
and the log file are saved here:

  Windows:  %APPDATA%\Lanternfall
  macOS:    ~/Library/Application Support/Lanternfall
  Linux:    $XDG_DATA_HOME/lanternfall  (usually ~/.local/share/lanternfall)

Delete that folder (and the build cache below) to start completely fresh, or
erase a single slot from the slot picker on the title screen (Del).

Your compiled code is cached separately, and can be deleted at any time
(unused parts are cleaned up automatically):

  Windows:  %LOCALAPPDATA%\Lanternfall\build
  macOS:    ~/Library/Caches/Lanternfall/build
  Linux:    $XDG_CACHE_HOME/lanternfall/build  (usually ~/.cache/lanternfall/build)

Saves from older builds (a "save" folder next to the game) are copied there
automatically the first time. To keep saves next to the game instead (e.g. on
a USB stick), create an empty file called portable.txt beside the executable
(Windows and Linux).


7. TROUBLESHOOTING
------------------
  - The title screen tells you whether Rust was found. Press H there for
    setup help (it also checks that Rust can build programs).
  - Language: English, Español (Spain) or Português (Brasil). Press L on the
    title screen, or Settings > Language. Code you already started keeps
    its language until you press "Reset code".
  - Text too small or too big? Pause menu > Settings > Display > Interface
    size. F11 toggles fullscreen.
  - Want your own coding font (Fira Code, JetBrains Mono...)? Settings >
    Editor font lists every monospace font installed on your computer. You
    can also put .ttf/.otf files in a "fonts" folder inside the save folder.
  - AZERTY keyboard? ZQSD works for walking as well as WASD and the arrows.
  - Something went wrong? The game writes a log to lanternfall.log in the
    save folder above (the previous run is lanternfall.prev.log). Please
    attach it to bug reports.


CONTROLS (the basics)
---------------------
  Exploring:  WASD / arrows move, E / Space talk, C codex, Esc pause menu
  Coding:     Ctrl+Enter or F5 run, F1 hint, F2 editor settings (vim mode!),
              Ctrl+F find (Enter / F3 next), Ctrl+G go to line, Esc back,
              F8 next error or todo!(), Alt+Up/Down move lines,
              F4 maximize the editor, Ctrl+= / Ctrl+- code size

New editor tools unlock as you play; each one tells you its keys when you get
it, and you can review them in the F2 settings panel.


LICENCES
--------
The game's code is MIT OR Apache-2.0 (LICENSE-MIT, LICENSE-APACHE); its art,
audio, story and challenges are (c) 2026 Panda Studios, all rights reserved
(ASSETS-LICENSE.md). Open-source components: THIRD-PARTY-NOTICES.txt.
On macOS these files are next to Lanternfall.app in the download.
