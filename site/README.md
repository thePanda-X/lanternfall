# Lanternfall website

The game's site, <https://rust.panda-studio.net>: one page in English (`/`), Spanish (`/es/`)
and Brazilian Portuguese (`/pt-br/`). Astro (static output) with Bun. Deployed by Cloudflare Pages.

```
bun install
bun run dev       # http://localhost:4321
bun run build     # astro check + static build into dist/
bun run preview   # serve dist/
```

## What's where

| Path | What |
|---|---|
| `src/i18n/en.ts` | All English copy. `es.ts` and `pt-br.ts` must match its shape (the `Dict` type enforces it). Inline `` `code` ``, `**bold**`, `*italics*` and `[links](https://...)` are allowed (`rich()` in `src/i18n/index.ts`). |
| `src/components/` | One component per section; `Home.astro` puts them together. |
| `src/scripts/` | Client code: the night-sea canvas (`sea.ts`), opt-in sound, scroll progress (the header's beacons), the forge replay, and the download button (`download.ts`, reads the latest GitHub release). |
| `src/lib/sprites.ts` | Sprite sheets imported straight from the game's `../assets/sprites`, so the site always uses the game's current art. |
| `src/assets/shots/<lang>/` | Screenshots taken with the game itself (see below). |
| `public/audio/` | MP3s converted from the game's `assets/audio` WAVs (see below). |
| `public/og/` | Social-card images (from each language's title screen). |
| `public/favicon-32.png`, `public/apple-touch-icon.png` | The game's app icon (a lit beacon, `art/icon/`): the favicon is the 32 px icon, the touch icon a full-bleed 180 px night tile. The header and footer mark is `art/icon/lanternfall.png` too. |

## Rules for the copy

- **No spoilers.** Show only what the first islands show: the premise, Ferrous, Wreck Shore,
  Tidewater, Warden's Isle, the first editor upgrades. Never later island names, characters, what
  the Static is, what happened to the Keepers, or how the story ends. What you *learn* (chapter
  topics, building a TCP server) is fine.
- **Same words as the game.** Translations follow `content/lang/<lang>/GLOSSARY.md` (Vigía/Vigia,
  la/a Estática, la/a forja, baliza...), and in-game strings are quoted exactly as the game shows
  them (`content/lang/*/ui.toml`, `upgrades.toml`, the challenge files).
- The forge replay rebuilds the real `rustc` output for the `moved_lantern` challenge from each
  language's strings (`ForgeReplay.astro`); if that challenge or rustc's wording changes, update it there.

## Refreshing assets

Screenshots (from the repo root, with a release build of the game):

```
exe=./target/release/lanternfall.exe
shot() { lang=$1 name=$2; shift 2; out="site/src/assets/shots/$lang/$name.png"; mkdir -p "$(dirname "$out")"
  env LF_SAVE_DIR="$(mktemp -d)" LF_LANG=$lang LF_UI_SCALE=100 LF_SHOT="$PWD/$out" "$@" $exe; }
for lang in en es pt-BR; do
  shot $lang title LF_SCENE=title LF_FRAMES=90
  shot $lang explore_wreck_shore LF_ISLAND=wreck_shore LF_SCENE=explore
  shot $lang explore_tidewater LF_ISLAND=tidewater LF_SCENE=explore
  shot $lang dialogue LF_ISLAND=wardens_isle LF_SCENE=dialogue LF_FRAMES=400
  shot $lang coding_error LF_ISLAND=wardens_isle LF_SCENE=coding:moved_lantern LF_RUN=1
  shot $lang unlock LF_ISLAND=wreck_shore LF_SCENE=unlock:auto_pairs LF_FRAMES=90
done
```

Social cards: `ffmpeg -i site/src/assets/shots/<lang>/title.png -vf "crop=1280:672:0:0,scale=1200:630" site/public/og/<code>.png`
(`<code>` is `en`, `es` or `pt-br`).

Audio: `ffmpeg -i assets/audio/<name>.wav -codec:a libmp3lame -q:a 5 site/public/audio/<name>.mp3`
for each name used in `src/scripts/` (music_title, amb_waves, sfx_*, ui_toggle, type_click_0-2,
voice_ferrous_0-2).

## Deploying (Cloudflare Pages)

Workers & Pages → Create → Pages → Connect to Git → `thePanda-X/lanternfall`, then:

| Setting | Value |
|---|---|
| Production branch | `master` |
| Framework preset | None |
| Root directory | `site` |
| Build command | `bun install --frozen-lockfile && bun run build` |
| Build output directory | `dist` |
| Environment variables | `BUN_VERSION` = `1.3.10` (Node comes from `site/.node-version`) |
| Build watch paths (Settings → Builds) | `site/*`, `assets/sprites/*` |

Then Custom domains → `rust.panda-studio.net` (the DNS record is created for you, since the
domain is on Cloudflare).

Optional: Cloudflare Web Analytics (cookie-free). Create a site in Analytics & Logs → Web
Analytics and set its token as `PUBLIC_CF_BEACON_TOKEN` in the Pages project's variables;
without it, no analytics script is added.

The download button needs no setup: it reads
`https://api.github.com/repos/thePanda-X/lanternfall/releases/latest` in the browser and picks
the installer for the visitor's system by file name (`*-setup.exe`, `*.dmg`, `*.AppImage`, as
`scripts/package.*` name them). Until there's a public release it points to the repository.
