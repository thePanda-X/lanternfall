// English copy for the site. es.ts and pt-br.ts must have the same shape (the Dict type
// enforces it). Inline `code` and **bold** are allowed (see rich() in i18n/index.ts).
//
// Spoiler rule: only what the first islands show. No later island names, characters,
// what the Static is, what happened to the Keepers, or how the story ends.

export const en = {
  htmlLang: "en",
  ogLocale: "en_US",
  meta: {
    title: "Lanternfall: learn Rust by relighting a pixel-art archipelago",
    description:
      "A cozy pixel-art adventure for programmers. Write real Rust, compiled by the real compiler, to relight the beacons of a storm-darkened archipelago. Free for Windows, macOS and Linux.",
  },
  nav: {
    skip: "Skip to content",
    story: "Story",
    forge: "The forge",
    learn: "What you learn",
    editor: "Editor",
    download: "Download",
    language: "Language",
    progress: "Beacons relit",
  },
  sound: { on: "Sound is on. Turn it off", off: "Sound is off. Turn it on" },
  hero: {
    tagline: "Relight the islands. Learn Rust.",
    intro:
      "A cozy pixel-art adventure for programmers who already know another language. Every puzzle is real Rust, compiled by the real compiler on your own machine.",
    cta: "Download free",
    platforms: "Windows · macOS · Linux",
    watch: "See how it plays",
  },
  premise: {
    heading: "The night the lights went out",
    beats: [
      {
        title: "The beacons went dark",
        body: "The Lantern Network once linked every island of the archipelago to the great Lighthouse at its center. Then a storm-creature of pure noise, **the Static**, garbled every signal. One by one, the beacons went dark.",
      },
      {
        title: "You wash up on Wreck Shore",
        body: "Your boat is in pieces. The shore is quiet, except for a small clockwork crab muttering at a broken lantern. His name is **Ferrous**.",
      },
      {
        title: "Be his hands",
        body: "Ferrous can read *Rust*, the machine-tongue, but his claws are rusted shut. So you write the code. Every solution changes the world: a bridge lowers, a gearbox spins, a beacon relights.",
      },
    ],
  },
  forge: {
    heading: "Real Rust. Real compiler. A patient crab.",
    body: "Every line you write is compiled by your own `rustc`. Errors appear exactly as the compiler prints them (reading them is a skill worth having), and Ferrous translates them into plain advice.",
    chapter: "Chapter 2: Ownership & Borrowing",
    challenge: "Customs: The Brass Lantern",
    run: "Run",
    rejected: "[X] The forge rejected your code: 1 error.",
    ferrous:
      "That value was *moved*: its ownership went somewhere else, so the old name can't be used any more. Either borrow it with `&` instead of moving it, or make an explicit copy with `.clone()`.",
    perfect: "[OK] Perfect -- that's exactly the right output!",
    relit: "A beacon flickers back to life.",
    code: {
      value: "brass lantern",
      line1: "I still hold my {lantern}",
      line2: "The Warden holds the {gift}",
    },
    replay: "Replay",
    pause: "Pause",
    play: "Play",
  },
  learn: {
    heading: "What you'll learn",
    body: "Quick through the basics, slow where Rust is genuinely new. Every chapter builds a piece of one real project.",
    items: [
      { title: "The basics", body: "Variables, functions and `println!`, at a programmer's pace." },
      { title: "Data & control flow", body: "Types, loops, `if` as an expression, your first `match`." },
      { title: "Ownership & borrowing", body: "The big idea: one owner, `&` and `&mut`, and why nothing is freed twice." },
      { title: "Structs & enums", body: "Model your data and let pattern matching do the work." },
      { title: "Option, Result & errors", body: "No nulls, no exceptions: errors are values, and `?` passes them on." },
      { title: "Collections & iterators", body: "`Vec`, `HashMap` and chains of `map`, `filter` and `collect`." },
      { title: "Traits, generics & modules", body: "Shared behavior, reusable code and a tidy crate." },
      { title: "Parsing & protocols", body: "Turn untrusted text into types, and reject what doesn't fit." },
      { title: "Concurrency", body: "Threads, channels and `Arc<Mutex<T>>`, with the compiler watching your back." },
      { title: "Networking", body: "The finale: you build your own concurrent TCP server and the clients that talk to it." },
    ],
    more: "…and a little more after that. We won't spoil it.",
  },
  editor: {
    heading: "An editor that grows with you",
    body: "You write every line in the game's own editor: syntax highlighting, undo, auto-indent and line comments from the first minute. As you relight beacons, Ferrous builds new tools into your workbench.",
    vim: {
      title: "Vim mode, from the start",
      body: "Operators, motions, text objects, registers, search, `.` repeat and `:w`. Press F2 in the editor whenever you like.",
    },
    unlocked: "Unlocked on the first islands",
    upgrades: [
      { id: "auto_pairs", name: "Bracket Pairs", body: "Typing ( [ { or \" adds the closing partner, and the matching bracket lights up." },
      { id: "error_lens", name: "Error Lens", body: "Compiler messages appear at the end of the line they belong to." },
      { id: "completion", name: "Word Completion", body: "Keywords, std items and your own names, as you type." },
      { id: "live_check", name: "Lantern Language Server", body: "Checks your code in the background and marks problems before you press Run." },
    ],
    locked: "Still in the dark",
    lockedBody: "Keep relighting beacons.",
    lockedCount: "9 more tools wait further out to sea.",
  },
  devs: {
    heading: "Made for programmers",
    body: "You already know a language, so Lanternfall skips \"what is a variable\" and spends its time on what's genuinely new in Rust. Lessons compare Rust with what you know.",
    compare: "Compare with",
    caption: {
      python: "In Python, `a` and `b` point to the same list. Rust does neither of these: exactly one variable owns the value.",
      javascript: "In JavaScript, `a` and `b` point to the same array. Rust does neither of these: exactly one variable owns the value.",
      cpp: "In C++, this silently copies the string. Rust does neither of these: exactly one variable owns the value.",
    },
    comments: {
      share: "both names share one list",
      shareArray: "both names share one array",
      copy: "a silent copy",
      fine: "fine",
      moves: "ownership moves to b",
      error: "error[E0382]",
    },
    facts: [
      { value: "50", label: "coding challenges" },
      { value: "11", label: "islands to relight" },
      { value: "15–25 h", label: "to finish, roughly" },
      { value: "3", label: "languages: English, Español, Português" },
    ],
  },
  gallery: {
    heading: "A closer look",
    shots: {
      explore_wreck_shore: "Wreck Shore, where it all begins. Ferrous has something to tell you.",
      coding_error: "The coding screen: the lesson on the left, your code on the right, the compiler and Ferrous below.",
      dialogue: "Every island has people with problems that are secretly coding challenges.",
      unlock: "Solve challenges and Ferrous builds new tools into your editor.",
      explore_tidewater: "Tidewater, the second island.",
      title: "The title screen. The Lighthouse is still dark.",
    },
    close: "Close",
    prev: "Previous screenshot",
    next: "Next screenshot",
  },
  download: {
    heading: "Light your first beacon",
    body: "Lanternfall is free. Install Rust, install the game, and Ferrous will meet you on the shore.",
    steps: [
      {
        title: "Install Rust",
        body: "Lanternfall compiles your code with the real Rust compiler (1.85 or newer), so you need it first. Get it from [rustup.rs](https://rustup.rs): the defaults are fine. On Windows, let it install the Visual Studio C++ Build Tools when it asks.",
      },
      { title: "Install Lanternfall", body: "Download the installer for your system and run it." },
      { title: "Play", body: "The title screen checks your Rust install and walks you through anything that's missing." },
    ],
    loading: "Finding the latest version…",
    cta: "Download for {os}",
    version: "Version {version}",
    other: "Other systems and portable versions",
    allReleases: "All releases on GitHub",
    notYet: "The first release is almost ready. Watch the project on GitHub to know when it lands.",
    notYetCta: "Watch on GitHub",
    unavailable: "Couldn't reach GitHub just now. The downloads are on the releases page.",
    kinds: {
      "windows-setup": "Windows installer",
      "windows-zip": "Windows, portable (.zip)",
      "macos-dmg": "macOS disk image (Apple Silicon & Intel)",
      "macos-zip": "macOS app (.zip)",
      "linux-appimage": "Linux AppImage",
      "linux-tar": "Linux, portable (.tar.gz)",
    },
    mobile: "Lanternfall runs on Windows, macOS and Linux. Send this page to your computer:",
    share: "Share link",
    copy: "Copy link",
    copied: "Link copied",
    warnings: {
      summary: "Seeing \"unknown publisher\" or \"can't be opened\"?",
      body: "Lanternfall isn't signed with a paid certificate yet, so your system may warn you the first time.",
      windows: "**Windows:** click *More info*, then *Run anyway*.",
      macos: "**macOS:** open it once and close the warning, then go to *System Settings → Privacy & Security* and click *Open Anyway*.",
      linux: "**Linux:** make the AppImage executable (`chmod +x`), then run it.",
    },
    requirements: {
      title: "Requirements",
      items: [
        "Windows 10/11 (64-bit), macOS 11 or later (Apple Silicon or Intel), or 64-bit Linux with X11 or XWayland",
        "Rust 1.85 or newer, installed with rustup",
        "OpenGL 2.1 graphics, a 1280×720 screen, keyboard and mouse",
      ],
    },
  },
  faq: {
    heading: "Questions",
    items: [
      {
        q: "Is it really free?",
        a: "Yes. No ads, no account, nothing to buy. The game's code is open source (MIT or Apache-2.0); the art, music and story are © Panda Studios.",
      },
      {
        q: "Do I need to know how to program?",
        a: "A little. Lanternfall is for people who can already write simple programs in another language: Python, JavaScript, C#, Java, C++, Go… You don't need to know any Rust. That's what the game is for.",
      },
      {
        q: "How long is it?",
        a: "Roughly 15 to 25 hours: 50 challenges across 11 islands. It depends on how much Rust you already know.",
      },
      {
        q: "Does it need an internet connection?",
        a: "No. Your code is compiled and run on your own computer, and there's no telemetry. The only network request is an optional check for new versions when the game starts; switch it off in Settings.",
      },
      {
        q: "How do updates work?",
        a: "When a new version is out, the title screen tells you. Download it and install it over the old one: your saves are kept.",
      },
      {
        q: "Which languages is it in?",
        a: "English, Spanish (Spain) and Brazilian Portuguese: story, lessons, challenges and interface. Switch any time. Code identifiers stay in English, as in real-world Rust.",
      },
      {
        q: "Can I play on a phone or tablet?",
        a: "No. You'll be writing real code for a real compiler, so Lanternfall needs Windows, macOS or Linux.",
      },
    ],
  },
  footer: {
    madeBy: "Lanternfall is made by Panda Studios.",
    source: "Source code",
    changelog: "Changelog",
    bugs: "Report a bug",
    licence: "Code: MIT or Apache-2.0. Art, music and story © 2026 Panda Studios.",
  },
  ferrous: {
    label: "Ferrous, the clockwork crab",
    lines: {
      top: "Oh! A visitor. Mind the wreckage.",
      story: "Rusted shut. Both claws. Don't ask.",
      forge: "The compiler grumbles, I translate, you fix. Teamwork!",
      learn: "We'll go quickly through the easy bits. Promise.",
      editor: "I keep tinkering with your workbench. You'll see.",
      devs: "Know Python already? Good. Rust will still surprise you.",
      gallery: "That's me! From my good side.",
      download: "Ready when you are, Keeper.",
    },
    click: ["*happy clicking*", "Careful, I'm delicate machinery.", "Click-clack!", "That tickles the gears."],
  },
};

export type Dict = typeof en;
