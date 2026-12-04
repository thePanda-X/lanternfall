# Translating Lanternfall

English is the source language. Each translation lives in `content/lang/<code>/`
(`es` = Spanish from Spain, `pt-BR` = Brazilian Portuguese) and mirrors `content/`:

```
content/lang/es/
  ui.toml                 interface strings ([ui]) and non-NPC speaker names ([speakers])
  GLOSSARY.md             names and terms -- use them exactly, everywhere
  world.toml  (none: no text)
  islands/<id>.toml       same file names as content/islands/
  challenges/<file>.toml  same file names as content/challenges/
  errors/*.toml, docs/*.toml, ferrous_errors.toml, docs.toml, upgrades.toml, credits.toml
```

## How a translated file works

It is merged over the English file. Write **only** the text keys, in the same structure:

- Tables merge key by key; arrays merge **element by element** and must have the **same
  number of entries** as the English (dialogue lines, hints, NPCs, forbid rules, credits).
- Text keys: `title name chapter say lesson task examples starter tests expected_stdout hints
  why solution summary doc lines`. Everything else (`id`, `who`, `sound`, `giver`, `mode`,
  `pos`, `map`, `gates`, `pattern`, `code_only`, `after`, ...) comes from English and must not
  appear. A key that isn't in the English file is an error.
- Dialogue: write `{ say = "..." }` only. The speaker comes from English and is renamed to
  the NPC's translated `name` automatically, so an NPC's `name` must be identical on every
  island (see the glossary).
- Every text key must be present (the coverage test lists what's missing), even if the text
  is unchanged.

Example (`content/lang/es/challenges/02_rope_line.toml`):

```toml
title = "La máquina de cuerdas de Marrow"
intro = [
  { say = "Hm. Un cangrejo que camina y un forastero. No tenía visitas desde la Estática." },
  { say = "..." },
  { say = "..." },
]
outro = [ ... ]
lesson = '''
# Funciones
...
'''
task = '''...'''
examples = '''...'''
starter = '''...'''
tests = '''...'''
solution = '''...'''
hints = [ "...", "..." ]
```

NPC arrays in island files: `[[npc]]` tables in the same order, each with `name` and its
`idle`/`done` lines, e.g.

```toml
[[npc]]
name = "Cartel"
idle = [ { say = "..." } ]
```

An NPC with no text keys still needs an (empty) `[[npc]]` entry to keep the order.

## Code: translate the text, never the code

`starter`, `solution`, `tests` (and code in `lesson`/`task`/`examples`) are Rust. Translate:

- comments (`//`, `///`, `/* */`)
- string literals that are human-readable text, e.g. `println!("The beacon is lit")`, and the
  matching `expected_stdout` / test expectations / solution, **consistently** (the solution must
  still pass and the starter must still fail)
- test assertion messages (`assert!(x, "need 13 m of rope")`)

Keep exactly as in English:

- every identifier: functions, variables, types, fields, enum variants, modules, `#[test]` names
- the **Lantern Protocol** wire format: `REPORT`/`PING`/`ACK`/`QUIT`/`ASK`/`ERR`, `key=value`
  fields, `HIGH`/`LOW`, island values (`island=Tidewater`) **and the protocol's error reasons**
  (`ParseError`'s `Display` text: `empty line`, `unknown command: {c}`, `bad tide: {s}`,
  `missing field: {k}`, `unknown field: {s}`, `bad number: {s}`, plus `unknown island: {s}` and
  `unexpected reply: {s}` -- they travel as `ERR <reason>`)
- data strings that code parses or compares structurally (`"crate:12"`, `"cog x3"`,
  `" ship bell : 40 "`), unless you change them consistently everywhere they're used
- text produced by Rust itself (`invalid digit found in string`, panic messages, `{:?}` output)
- string contents that code indexes by **byte** (`&s[0..5]`, `.len()` compared to a number,
  `.chars().nth`, `split_at`): accented letters are 2 bytes in UTF-8, so keep those strings ASCII
  or adjust every number that depends on them.

A test compares the translated starter/solution/tests with the English after blanking
comments and string contents: anything else that differs is reported.

## Style

- Spanish (Spain): `tú` to the player, `vosotros` for plural. Brazilian Portuguese: `você`.
- Cozy, warm, funny, never mean (see `content/STORY.md`). Keep the jokes: adapt puns rather
  than translating them literally.
- Keep the Markdown subset: `# Heading`, `- bullet`, `` `code` ``, ```` ``` ```` fences, `**bold**`.
- Keys in brackets (`[Enter]`, `Ctrl+Enter`, `F1`) stay as they are.
- Only Latin-1 characters (the pixel font has no others): á é í ó ú ü ñ ç ã õ â ê ô à ¿ ¡ « »
  are fine; no emoji, no curly quotes needed (they're converted), no combining accents.
- Lines of dialogue should stay about as long as the English (they fit a dialogue box).

## Checking your work

```
cargo test content::            # loads, coverage, speakers, drawable characters
cargo test translated_code      # code differs from English only in text
LF_LANG=es LF_ONLY=wreck_shore cargo test solutions_pass   # solutions pass, starters fail
```

`LF_LANG` limits the tests to some languages and `LF_ONLY` to some islands or challenges.
