# Lanternfall — chapter bible (chapters 3-9 + epilogue)

Shared brief for everyone writing island content. Chapters 0-2 (Wreck Shore, Tidewater,
Warden's Isle) are finished: read them as the reference for tone, pacing, file format and
lesson style (`content/islands/*.toml`, `content/challenges/0*-2*.toml`). In ch1,
`launch_counter` recommends `loop` + `break value` for the step count (a `while` also passes;
forbid rules are plain substrings, so it isn't enforced).

House rules for every challenge: **hints** go from vague to concrete: hint 1 points at the
problem (which compiler error or check to read, and what it means) without solving code,
hint 2 names the API or concept, hint 3 may be the full solution. **Rewards** vary: a gate
tile is drawn as a broken bridge that mends, so only say "bridge" when the challenge really
opens a `[gates]` entry; otherwise use other beats (a lantern relit, a ferry, a rope ladder, a
path cleared, a map fragment...), and don't open every intro with "since the Static...".

## The arc

The **Lantern Network** linked the archipelago: every island's beacon talked to the great
**Lighthouse** at the center. A storm-creature of noise, **the Static**, garbled every
signal; the beacons went dark and the Keepers vanished. The player (the new Keeper) and
**Ferrous** (clockwork crab mentor, claws rusted shut — the player is his hands) relight one
island at a time. Every island teaches the Rust the final project needs, and the pieces are
literally carried forward: the `Message` enum (ch3) → error types (ch4) → collections
(ch5) → traits/modules (ch6) → the protocol parser (ch7) → threads (ch8) → the Lighthouse
server + beacon client (ch9).

- The Static is felt from ch3 on (garbled charts, scrambled signals, corrupted records,
  automatons acting erratically) and **appears in person in ch8** (The Hive) before the
  **finale in ch9**, where the player's concurrent server withstands its flood of
  connections and garbage lines.
- **The Keepers' fate** (revealed in ch9): they sealed themselves in the Lighthouse to keep
  its last ember alive. **Keeper Ilse**, the last of them, waits there. She names the player
  a true Keeper. When the Lighthouse relights, its light un-rusts **Ferrous's claws** — he
  can finally hold a pen, and decides he'd rather keep pair-programming.
- **The Borrow Warden** returns in ch9 as an ally ("the law protects your threads too").
  **Captain Brine** sails the fleet in for the finale. Small callbacks to earlier NPCs are
  welcome.
- **Tone:** cozy, warm, funny, never mean. Ferrous is curious and encouraging. Lessons
  respect experienced programmers: compare with other languages, then focus on what's
  genuinely Rust-specific.

## The Lantern Protocol (the final project's data)

Line-based text, one message per line:

```
REPORT island=Tidewater wind=12 tide=HIGH
PING
ACK 42
QUIT
```

- `REPORT` has `key=value` fields: `island` (string, no spaces), `wind` (u32), `tide`
  (`HIGH` | `LOW`). Field order may vary; unknown keys are an error.
- `ACK <n>` acknowledges message number `n` (u32).
- Servers answer bad lines with `ERR <reason>` and keep going (the Static sends garbage).

The canonical Rust model (introduced in ch3, parsed in ch7, served in ch9) — keep these exact
names so later chapters can build on earlier ones:

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
enum Tide { High, Low }

#[derive(Debug, Clone, PartialEq)]
enum Message {
    Report { island: String, wind: u32, tide: Tide },
    Ping,
    Ack(u32),
    Quit,
}
```

ch4 introduces `ParseError` (see ch4 below). Later chapters' starters may include earlier
pieces as given code ("from your chart table", "from the Wreckyard").

## Chapters

Each island: id, display name, chapter label, cast (sprite kind + optional tint + voice),
challenges in order (ids are fixed where an editor upgrade or later chapter depends on them;
the rest are suggestions you may rename), capstone, and the next island. Sprite kinds:
`keeper crab villager fisher elder captain warden clerk gears boat sign salvager smith
automaton static` (villager/fisher/elder can take a `tint`). Voice defaults by sprite
(`voice = "kid"` etc. to override; available: keeper ferrous villager kid fisher elder
captain warden clerk gears salvager smith automaton static). Every island has a boat NPC
(`sprite = "boat"`, `action = "sail"`) at a dock and a beacon `L` tile.

### Ch3 — Cartographers' Guild (`cartographers`)
"Chapter 3: Structs & Enums". The guild's charts are scrambled; data needs *shape*.
Cast: Guildmaster Orla (elder, tint), Apprentice Tam (villager, `voice = "kid"`),
Surveyor Juno (villager, tint), a sign.
1. `chart_coord` — structs, field init, methods with `&self`/`&mut self`.
2. `compass_rose` — enums + `match`, exhaustiveness. **(unlocks Go to Definition)**
3. `weather_glass` — enums carrying data, destructuring, match guards, `if let`.
4. `guild_ledger` — `impl` blocks, associated fns (`new`), `#[derive(Debug, Clone, PartialEq)]`.
5. `lantern_message` — capstone: the `Tide` + `Message` enums above, constructors and a
   `describe()`/`to_line()` method with match; `needs_reply` is true for `Report`/`Ping`,
   false for `Ack`/`Quit`. Protocol values never contain spaces, so tests and examples use
   spaceless islands (`Tidewater`, `Cartographers`). Beacon relights.

### Ch4 — The Wreckyard (`wreckyard`)
"Chapter 4: Option, Result & Errors". A salvage yard of wrecked ships; nothing is
guaranteed to be there or to work. Cast: Salvager Rusk (salvager), Tallykeeper Pell
(clerk or villager), the Crane (gears).
1. `empty_crates` — `Option`, `match`, `if let`, `unwrap_or`, `map`.
2. `cracked_gauges` — `Result`, `parse` errors, `match` on `Ok`/`Err`.
3. `chain_hoist` — the `?` operator, early returns, `ok_or` (and `ok_or_else`: the lazy
   version, which builds the error only on `None`).
4. `salvage_error` — a custom error enum, `impl Display`, `impl From<ParseIntError>`.
5. `salvage_manifest` — capstone: parse a multi-line manifest into `Vec<Item>` returning
   `Result<_, ParseError>`; when to `panic!` vs return errors. Define the protocol-ready
   `ParseError` enum (`Empty`, `UnknownCommand(String)`, `MissingField(&'static str)`,
   `BadNumber(String)`, `BadTide(String)`, `UnknownField(String)`) — or a subset, but keep
   these names for what you include. The starter gives `ParseError` and its `Display`
   (`empty line`, `unknown command: X`, `missing field: X`, `bad number: X`, `bad tide: X`,
   `unknown field: X`; chapters 7-9 rely on these texts); the player writes `parse_tide`,
   `parse_item` (first problem left to right, then missing fields in name/weight/tide order),
   `parse_manifest` (skips blank lines) and `share_per_boat` (`panic!` on zero boats).
   `Box<dyn Error>` comes later, in ch9. **(unlocks Format on Save)**

### Ch5 — The Archive (`archive`)
"Chapter 5: Collections & Iterators". The great library of Keeper logs, shuffled by the
Static. Cast: Archivist Moth (elder, tint), Page Lio (villager, `voice = "kid"`), a sign.
1. `shelf_order` — `Vec`: push, index, `get`, sort, dedup, `contains`, slices.
2. `card_catalog` — `HashMap`: insert, get, `entry().or_insert`; `HashSet` in
   `first_repeat` (the first title borrowed twice). **(unlocks Symbol Outline)**
3. `reading_lamps` — iterator adapters: `map`, `filter`, `sum`, `count`, `collect`, `enumerate`;
   `zip` + `fold`/`filter` in `dimmed(yesterday, today)`.
4. `keepers_index` — closures (capture, `move`), `sort_by_key`, `max_by_key`, grouping into
   `HashMap<String, Vec<_>>`. Introduces `Fn`/`FnMut`/`FnOnce` (it returns `impl Fn`), so the
   hive's `thread::spawn` (`FnOnce + Send + 'static`) builds on it.
5. `the_index` — capstone: index the Keeper logs (word counts / per-island reports, top-N).

### Ch6 — Clockwork Foundry (`foundry`)
"Chapter 6: Traits, Generics & Modules". The foundry makes machine parts that must be
interchangeable. Cast: Smith Brann (smith), Apprentice Ivy (villager, tint), the
Assembly Line (gears).
1. `part_trait` — define and implement a trait for several structs.
2. `generic_crate` — generic functions and structs with trait bounds, `where` clauses.
3. `standard_fittings` — default methods, `impl Display`, derives, `PartialOrd`. The
   `Copy` rule: every field must be `Copy`, and the type can't own heap data or implement
   `Drop`. `Washer::fits` must work at `0` and at `u32::MAX` (tested), teaching
   `checked_`/`saturating_` arithmetic.
4. `lifetime_tongs` — lifetimes: functions returning references, a struct holding `&str`.
   Ferrous's E0106 advice explains `<'a>` on functions and structs first, an owned `String`
   second.
5. `assembly_line` — capstone: inline `mod` with `pub`, `use`, trait objects
   (`Vec<Box<dyn Part>>`) vs generics. **(unlocks Rename Symbol)**

### Ch7 — Signal Tower (`signal_tower`)
"Chapter 7: Parsing & Protocols". The tower that used to relay every beacon's messages.
Cast: Operator Wren (villager, tint), the old Keeper's log (sign), Ferrous.
1. `split_signals` — `split`, `split_whitespace`, `trim`, `parse`, `splitn`/`split_once`;
   writing your own `#[test]`s. **(unlocks Test Runner)**
2. `key_values` — parsing `key=value` fields into a struct/HashMap with errors.
3. `tide_from_str` — `impl FromStr` (for `Tide`), `str::parse::<T>()`.
4. `round_trip` — `impl Display` so `parse(display(x)) == x`; protocol design notes.
5. `lantern_protocol` — capstone: `impl FromStr for Message` (all four commands, the ch4
   `ParseError`), plus `Display` back to the wire format.

### Ch8 — The Hive (`hive`)
"Chapter 8: Concurrency". Worker automatons used to run the network in parallel; the
Static has scrambled them — and here it appears in person. Cast: Queen Cogsworth
(automaton, tint), Worker Nine (automaton), the Static (static), Ferrous.
1. `spawn_workers` — `thread::spawn`, `join`, `move` closures (`FnOnce + Send + 'static`),
   `JoinHandle<T>`.
2. `message_tubes` — `mpsc` channels, multiple producers, `recv` loops. **(unlocks Inlay Hints)**
3. `shared_honey` — `Arc<Mutex<T>>`, lock scope, `Send`/`Sync` intuition. Opens by recalling
   the `Rc` from the Signal Tower (`Rc<RefCell>`, ch7) and why it can't cross threads.

The hive's checks require real concurrency, not just correct results: given helpers
(`inspect`, `taste`, `sniff`) record a roll call of which threads did the work and how many
ran at once, so spawning-then-joining one at a time, or doing the work on the caller's
thread, fails with a clear message (no tight timing; safe on 2-core CI).
4. `scoped_swarm` — `thread::scope` borrowing, avoiding deadlocks.
5. `coordinate_hive` — capstone: a worker pool over a job channel that processes protocol
   lines, rejects garbage ("the Static's noise"), and collects results. The Static retreats
   toward the Lighthouse.

### Ch9 — The Lighthouse (`lighthouse`)
"Chapter 9: The Lighthouse (Networking)". `beacon_sprite = "lighthouse"`,
`music = "music_lighthouse"`, `finale = true`. Cast: Keeper Ilse (elder, tint), the Borrow
Warden (warden), Captain Brine (captain), the Static (static), Ferrous.
1. `first_light` — `TcpListener::bind("127.0.0.1:0")`, `accept`, write a greeting.
2. `line_by_line` — `BufReader::lines` over a `TcpStream`, answering each line using the
   protocol parser (`ACK`/`ERR`).
3. `beacon_client` — `TcpStream::connect`, send a `REPORT`, read the reply.
4. `many_beacons` — a thread per connection, shared state `Arc<Mutex<...>>`.
5. `defeat_the_static` — capstone: the robust concurrent Lighthouse server: many clients,
   garbage lines get `ERR`, `QUIT` closes, reports are aggregated. The Static is defeated,
   the Lighthouse relights, Ferrous's claws un-rust; the credits roll.
   **(unlocks Lantern Theme)**

Networking rules for tests: bind `127.0.0.1:0` only, give every socket a read timeout,
join threads, and finish well under the 5 s run limit.

### Epilogue — Dawn Harbor (`dawn_harbor`)
"Epilogue: Beyond the Lighthouse". After the credits, the boat takes you to Dawn Harbor,
where new apprentice Keepers gather. Cast: Keeper Ilse (elder, tint), Apprentice Tam
(villager, `voice = "kid"`, visiting from the Guild), Captain Brine (captain).
1. `thread_pool` — a fixed worker pool with graceful shutdown via `Drop`.
2. `handler_table` — routing commands with trait objects / `Box<dyn Fn(&str) -> String>`.
3. `next_horizons` — a gentle send-off challenge tying the whole journey together. Its
   lesson introduces what to learn next (Cargo and crates.io, `serde`, `async`/`tokio`)
   as reading — the game compiles with plain `rustc` and no crates, so challenges stay std-only.

## Island chaining

`wardens_isle → cartographers → wreckyard → archive → foundry → signal_tower → hive →
lighthouse → dawn_harbor` (each island's `next`).

## Authoring rules

- **One author per island.** Only touch your own files: `content/islands/<id>.toml`,
  `content/challenges/<chapter digit><n>_<id>.toml` (e.g. `30_chart_coord.toml`; the epilogue
  uses `e0_`, `e1_`...), `content/docs/<island id>.toml` (hover docs for std items your
  lessons introduce, same format as `content/docs.toml`), `content/errors/<island id>.toml`
  (Ferrous's advice for compiler error codes your chapter makes likely and that aren't in
  `content/ferrous_errors.toml` yet).
- Do **not** edit `content/upgrades.toml`, `content/world.toml`, other islands, or Rust code.
  Editor-upgrade story lines are written separately.
- ASCII only in content. Lessons use the same light markdown as existing ones.
- Every challenge has `solution`, and the test suite checks that every solution passes and
  every starter fails: `LF_ONLY=<island id> cargo test` runs just your island
  (`solutions_pass_and_starters_fail`, `islands_are_connected`, `content_loads_and_validates`).
