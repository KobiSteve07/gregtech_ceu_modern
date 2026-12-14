# gtceu — validation

## SDK format (2026-11-18)

Flat `.hmod` at SDK nightly **`0b14f8acfd97fa2c750e42795249dcc981178ca4`**, mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`, game 26.3. Every build step ran inside a
`ports/tools/build-slot.sh` lease with `CARGO_INCREMENTAL=0` and `BUILD_LOCAL=1` (the
port lives at `external/gtceu`, which the remote sync does not mirror). Logs:
`ports/_shared/evidence/gtceu/sdk-*`.

| Step | Command | Result |
|---|---|---|
| Runtime tests (before glue) | `cargo test` | **29 passed, 0 failed** — the byte-identical `runtime.rs` |
| Runtime tests (after glue) | `cargo test` | **29 passed, 0 failed** (`sdk-runtime-test.log`) |
| Formatting | `cargo fmt --check` | clean |
| Lints | `cargo clippy --all-targets -- -D warnings` | exit 0, 0 warnings (`sdk-clippy.log`) |
| Package | `cargo horizon-mod build` | `target/horizon-mod/gtceu.hmod`; two builds, same bytes |
| Deliverable | copied beside the sources | `gtceu.hmod` **84,804 B**, 67 entries, SHA-256 `6c0b06f360d564069a6dbe2696425d06bce604ef4fe7803949487a84fffe9778` (`sdk-package.txt`) |
| Format check | `cargo horizon-mod check gtceu.hmod` | `native-mod, format native-1/0b14f8a…/e59da90…, for 26.3`, exit 0 (`sdk-package-check.log`) |
| Fit | `cargo horizon-mod fits gtceu.hmod` | `0b14f8a  made for`, exit 0 |
| In game | — | **not run**: no game or shared binary built at `0b14f8a` and no `horizon-launcher` on this machine; the e2e below is the retired bundle's evidence |

The runtime tests include the rules the migration had to keep: the dry-spell explosion
(`water_returning_after_a_dry_spell_explodes_the_boiler`), the full-buffer stall
(`the_turbine_stalls_while_its_buffer_cannot_take_a_tick`), the 640 mB / 320 EU operation,
the 800 EU ore and the two adjacency moves. The glue compiles against the exact SDK
(`cargo check --all-targets`); its in-game re-measurement is the open item in `notes.md`.

## Retired `.hnmod` record (2026-11-13)

The sections below are the previous bundle's evidence, kept as the behaviour contract the
migration preserves. Its paths (`mixins/`, `content/`, `gtceu.hnmod`) were moved out of
the package on 2026-11-18.

Pin: Horizon `1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9`, horizon-mixins
`5a64af938ec86b00d53d16a408aabc0038fb3e57` (schema 6). Every command ran inside a
`ports/tools/build-slot.sh` lease; `CARGO_INCREMENTAL=0` everywhere; no bare `cargo` in
a port except through the runner, no `--target-dir` of our own.

## 1. The pure runtime (standalone crate)

```
cd external/gtceu && cargo fmt --check && cargo clippy --all-targets --locked --offline -- -D warnings
cargo test --locked --offline
```

- `cargo fmt --check`: clean.
- `cargo clippy --all-targets -- -D warnings`: **0 warnings, 0 errors**.
- `cargo test`: **29 passed; 0 failed; 0 ignored** (`mixins/gtceu/runtime.rs`,
  `#[cfg(test)] mod tests`).

The tests were written first and watched fail: the first run had **26 failures** with
`not implemented`, then three assertions were corrected against the real tick arithmetic
(the boiler starts at 1 °C on its first working tick, so 100 °C lands on tick 2,380, not
2,400), and the run went green at 29. Every test names the upstream number it pins
(`FINDINGS.md` has the `file:line`).

## 2. The ladder at the pin

`python3 tools/horizon.py stage|check|test|build` (through the slot runner):

| Step | Result |
|---|---|
| `stage` | ok (`stage_changed: true`, the pinned `git archive` + mixin plan/apply) |
| `check` | `cargo_exit 0`, **0 warnings** (`target/horizon-check.log`) |
| `test` | `cargo_exit 0`, **29 passed**, `game::gtceu::tests`, 1240 filtered out |
| `build` | `cargo_exit 0`, `.../fast/horizon-client` |

## 3. Packages

`tools/package.sh` (in a slot):

| Artifact | Size | Entries | SHA-256 |
|---|---:|---:|---|
| `content/gtceu.hmod` | 33,575 B | 58 | `f0ba59127c06e6ebc83d31b711b0e6baaf7155a544e277f0bb94c129ec3076ad` |
| `gtceu.hnmod` | 62,890 B | 20 | `397f5b1cf8b0342ff1b1b08ed61aa95f5a02c47c1e64a071244505d6bbf86b9b` |

- `cargo horizon-mod build` prints **"no code: content only, nothing to run"** for the
  content half, and `horizon-mod check gtceu.hmod` passes; `horizon-mod check gtceu.hnmod
  --kind native-mod` passes.
- The `.hnmod` is **reproducible**: `python3 tools/package.py` run twice gives the same
  bytes (`cmp` clean).
- The archive carries **`mixins/gtceu/LICENSE`** (LGPL-3.0), **`LICENSE-GPL-3.0`**
  (GPL-3.0) and **`LICENSE-NOTICE.md`**, plus the embedded
  `mixins/gtceu/data/gtceu-content.hmod` (33,575 B, byte-identical to
  `content/gtceu.hmod`).

## 4. The e2e (fail-capable, in game)

`ports/tools/build-slot.sh e2e --job … --port external/gtceu -- tools/e2e.sh`, logs in
`ports/_shared/evidence/gtceu/`. The scenario runs in the End's void at x=200 with
`/tick rate 200` (the tick arithmetic is unchanged; only the wall time is), drives the
real game through `horizon-ctl`, and every mod command goes through `ctl chat` so
`perform_command` hears it.

| Log | Verdict | What it shows |
|---|---|---|
| `e2e.log` | **PASS + EXIT:0** | the whole chain and every control |
| `e2e-selftest.log` | **FAIL + EXIT:1** | the same run with F's assertion flipped (`:3` instead of `:2`) — the scenario really fails when the behaviour is wrong |
| `e2e-embedded.log` | **PASS + EXIT:0** | the same run with **no `--dev-mod`**, content from the bundle, and a control leg first |

All three legs were re-run **after the final `cargo fmt`**, i.e. on exactly the sources
the delivered `.hnmod` carries (`cmp` of every `.rs`/`.toml` in the archive against the
tree: no difference).

Quoted from `e2e.log` (the numbers are the mod's):

```
the boiler is burning: 19090/19200 ticks            # one coal = 1600 × 12
watered boiler: temp 428, water 211 mB, steam 280 mB
dry boiler: temp 409 and steam 0 mB — the fuelled no-water control
turbine: steam 16000 mB, EU 2048, progress 8
macerator: EU 2048/2048, progress 290/400, state gtceu:lv_macerator[facing=west,recipe_logic_status=working]
the macerator holds gtceu:crushed_iron_ore:2 and /gtceu take put them in the inventory
the unpowered macerator: EU 0, progress 0, its ore still in the slot
minecraft:gold_ore is outside the recipe table and was refused
the dry boiler is gone: water after a dry spell explodes it, as upstream does
```

The legs, in the script's own words: **A** the three items place and the boiler's
`facing` comes from the placer; **B** no fuel → nothing burns, nothing is made;
**C** one coal each, water in one boiler only → the watered one heats past 100 °C and
makes steam (12 mB at 100 °C, rising with temperature), the dry one heats but makes
none and reports `dry=1` (the control); **D** the steam reaches the turbine and becomes
EU; **E** the EU reaches the macerator and it starts to grind, its blockstate reading
`recipe_logic_status=working`; **F** one `gtceu:iron_ore` becomes exactly two
`gtceu:crushed_iron_ore` and `/gtceu take` puts them in the inventory; **G** an
unpowered macerator spends nothing, makes no progress, keeps its ore and reads `idle`,
and `minecraft:gold_ore` is refused by the recipe table; **H** water into the dry boiler
explodes it (the block is gone).

The **control for the embedded leg** (inside `e2e-embedded.log`) launches the same binary
with `.horizon-cache` unusable: no macerator item and the block id unknown — so the
success is not independent of the embedded file. The run then checks the written file is
byte-identical to `content/gtceu.hmod`.

## 5. Gates

| Gate | Result |
|---|---|
| `python3 ports/tools/check-e2e-logs.py gtceu --strict` | **exit 0** — `logs=3 ok=3 missing-exit=0 bad-exit=0` (`PASS + EXIT:0`, `FAIL + EXIT:1`, `PASS + EXIT:0`) |
| `python3 ports/tools/check-skills.py --notes external/gtceu` | **PASS**, exit 0 |
| `python3 ports/tools/upstream_ready.py gtceu --copyleft` | **cannot pass yet**: the tool answers `{"blockers":["not in ledger"],"ready":false}` because `gtceu` has no `ports/ledger.csv` row and no `ports/_shared/licence-audit.csv` row — both are the orchestrator's to add (this port may not edit them). Everything else it checks is green: the artifact is in the port root, `notes.md` has the `Skills:` line, an e2e log is `PASS + EXIT:0`, and `compatibility.json` is pinned to `1d63e0a`. The licence for the row, read from the jar: **LGPL-3.0** (`META-INF/neoforge.mods.toml`, `license = "LGPL-3.0 license"`), class `content`, tier `deep`, status `ported-partial`, directory `external/gtceu`. |

## 6. Content

`python3 tools/assemble_content.py --check` — the tree is exactly what the jar gives
(23 carried files byte for byte, 35 generated JSONs). `cargo horizon-mod check` reports
the content mod as registering blocks and items and holding **no code**.

## 7. Disk

`target/` holds only the slot caches' symlinks and the ladder logs; the staged trees
live under `ports/_shared/build-slots/slot-N/`. The delivered `content/gtceu.hmod` and
`gtceu.hnmod` are in the port, not in `target/`. The upstream clone was deleted after
`FINDINGS.md` was written; the jar stays in `ports/_shared/licence-cache/` as licence
evidence.

## 8. The tool increment on Sunrise (2026-12-09)

The hand-tool progression (32 tools + 7 ingredients, `tools/assemble_tools.py`) on the
Sunrise port, build `814d486` (SDK `dev-2026-12-02-814d486`), world "Gtceu Test"
(creative), driven headless through `sunrise-ctl`:

- **Load**: the mod loads with **zero refusals** — 39 new item declarations, 32
  recipes, 3 `crafting_tools` tags.
- **Crafting chain**: file (`" P "/" P "/" S "`) → hammer (`"II "/"IIS"/"II "`) →
  pickaxe (`"PII"/"fSh"/" S "`) at the crafting table. Tag ingredients
  (`#gtceu:crafting_tools/file`, `/hammer`) matched and were **consumed with vanilla
  crafting semantics**: ingot 10→8, and the plate/stick/file/hammer counts all exact.
- **Durability**: all 16 bronze tool types read the designed values in game
  (191; 575 for the 3× types).
- **Wrench**: right-click rotates the boiler's `facing` (north→east), persisted
  across a restart.
- **Hammer `setActive`**: halting a burning boiler set `recipe_logic_status=idle` and
  froze the burn counter (10601 constant across 4 s); resuming restored ticking
  (10556 after 2 s); halting a **running** turbine flipped `working`→`idle`
  (`changed:true`). The `active` NBT flag **survived quit → rejoin** (re-verified
  across a clean quit, rebuild and rejoin on 2026-12-09: turbine still `active: 0`,
  `idle`).
- **Textures**: no missing-texture (magenta) pixel in any screenshot. Per-material
  tints are baked into the layer PNGs; A/B in the hotbar (same frame, adjacent
  slots): bronze hammer icon R−B ≈ +33 (warm), iron hammer ≈ +4 (neutral), with the
  bronze ingot (+30) and crushed iron ore (+5) as references. The first in-game pass
  showed all tools reading as iron — the shared grayscale masks carried verbatim had
  no tint; fixed by baking per-material copies (`tint_png`) and re-verified.
- **Gates**: `cargo sunrise-mod check` passes; the package installs as
  `native-814d486-7e4b6dcf3048`.

## 9. The bronze alloying increment on Sunrise (2026-12-10)

The alloy chain (dusts, mortars, `lv_mixer`, `tools/assemble_alloy.py`) on the Sunrise
port, build `814d486` (SDK `dev-2026-12-02-814d486`), world "Gtceu Test" (creative),
driven through `sunrise-ctl`:

- **Load**: the mod loads with **zero refusals** — the alloy items, the recipes and the
  `crafting_tools/mortar` tag all register (1718 items, 41 recipes, 4 item tags).
- **Runtime tests**: `cargo test` → **35 passed, 0 failed** (up from 29; the new
  `the_mixer_*` family — `finishes_a_bronze_operation_when_fed`,
  `spends_eight_eu_a_tick`, `does_not_start_without_energy`, `does_nothing_without_a_recipe`,
  `clamps_like_the_macerator`).
- **Grind**: the `"X"/"m"` recipe matched at the crafting table — the
  `#gtceu:crafting_tools/mortar` tag ingredient matched the bronze mortar and gave copper
  dust (ingot + mortar → dust in the 2×2 grid).
- **Mix**: the `lv_mixer` placed above the turbine took **3 copper dust + 1 tin dust** on
  right-click, flipped to `recipe_logic_status=working`, and after 400 ticks held
  **`gtceu:bronze_dust:4`** — driven by EU the turbine transferred from its steam (the
  mixer's energy rose 0→2048 while the turbine's steam fell 16000→13440). `/gtceu take`
  emptied the output slot.
- **Known engine issues** (not mod bugs; worked around): `/give` and `/gtceu take` report
  success but **silently drop the stack** for some mod-content items (no item event,
  nothing enters the inventory, no drop entity) — `/item replace entity ... with <id>` is
  the reliable surgical tool. The `sunrise-ctl` `place`/`open` subcommands and the furnace
  UI do not work headless; `/setblock` + the `/gtceu` commands stand in.
- **Fidelity item, now closed**: whether GTM's grind consumes the mortar — resolved
  against a sparse clone of `v7.0.2-1.21.1`: `VanillaRecipeHelper` defines tool symbols
  (`'m'` = mortar) as ordinary ingredients, so vanilla shaped-craft semantics consume it,
  as observed in game. See section 10.
- **Gates**: `cargo sunrise-mod check`/`build` pass; the package installs and the world
  joins with `--offscreen` (the locked-session frame-loop fix — see the handoff notes).

## 10. The crafting-table bronze path on Sunrise (2026-12-10)

Follow-up to section 9, after checking the GTM wiki's Steam/Bronze page against the
7.0.2 source (sparse clone of tag `v7.0.2-1.21.1` at `/tmp/opencode/gtm-src`):

- **New recipe** `craft_dust_bronze.json`: shapeless `minecraft:crafting_shapeless`,
  3 copper dust + 1 tin dust → 3 bronze dust — GTM's `dust_bronze` (`MixerRecipes.java`).
  This is the wiki's "crush the ingots with a mortar, mix in a crafting table 3 to 1":
  the machine-free survival bootstrap. **Verified in game**: in the survival inventory's
  2×2 grid the four inputs produced `gtceu:bronze_dust ×3` in the result slot (slot 200);
  taking the result consumed the grid.
- **EUt fix**: the mixer's bronze recipe runs at `VA[ULV]`, which GTM 7.0.2's
  `GTValues.VA = {7, 30, 120, ...}` puts at **7**, not the 8 the port carried;
  `MIXER_EUT` corrected and the tests updated (`cargo test` → 35 passed).
- **Source facts recorded**: GTM 7.0.2 alloys bronze in three places — the shapeless
  crafting recipe (3 dust), the mixer (4 dust, 400 t, 7 EU/t) and the alloy smelter
  (4, 200 t, 16 EU/t, ingot/dust variants). *(Correction, 2026-12-10: an earlier note
  here claimed the wiki's "steam alloy smelter" was 1.20.1-era and that 7.0.2's steam
  tier was boilers/macerator/miner/turbine only. That was a truncated-grep error —
  7.0.2 does register a steam alloy smelter (`GTMachines.registerSimpleSteamMachines`
  covers extractor, macerator, compressor, forge hammer, furnace, alloy smelter, rock
  crusher and the LP/HP miners). The wiki is accurate for 7.0.2 after all.)*
- **Operational lessons**: the launcher did **not** rebuild the smod on `play` this run —
  the installed `gtceu.smod` was stale (41 recipes). Rebuild with `cargo sunrise-mod
  build` (`target/sunrise-mod/gtceu.smod`) and copy over
  `~/.local/share/sunrise/game/sunrise-native-mods/gtceu.smod`, then relaunch. An idle
  player can die to mobs mid-verification and the death screen swallows GUI clicks
  (`gamerule keepInventory true`, respawn via the on-screen button, tight scripted click
  pass). And in creative mode `open-inventory` opens the tabbed creative screen, whose
  slot 200 is not the crafting result — run GUI craft tests in survival.

## 11. The steam-tier increment on Sunrise (2026-12-10)

The LP steam macerator (`gtceu:lp_steam_macerator`), GTM's first workable steam machine,
verified in game against the boiler chain at 9,68,0 (boiler) / 9,69,0 (macerator):

- **Steam supply**: a fresh boiler (water 16,000, coal, lit) heated to 100 °C and began
  pushing steam into the macerator's tank through `push_steam` — the tank filled
  0 → 16,000 across a game restart (the state persists in NBT), with the boiler keeping
  its own surplus once the macerator was full.
- **Operation**: right-click inserted 3 iron ores (`input=gtceu:iron_ore:3`), the
  blockstate flipped `idle` → `working`, and the machine ran at 2 mB of steam a tick for
  the doubled 800-tick duration. The steam arithmetic came out exact: 16,000 − 1,600
  (operation one) − 988 (494 ticks of operation two) = 13,412, the tank reading at the
  check. `/gtceu take` pulled the output — `crushed_iron_ore ×4` once two operations had
  finished (1 ore → 2 crushed ore each), the output slot clearing and the next operation
  starting on its own.
- **Crafting**: the recipe is GTM's `steam_macerator_bronze` (`DXD/XMX/PXP`, pistons via
  the port's `#gtceu:pistons` tag); 43 recipes load with no startup refusal.

Operational lessons from this pass:

- **A new machine must be added to every machine list.** The increment's first live run
  silently did nothing on right-click: `is_machine` still listed only the four original
  machines, so `right_click_block` returned `Flow::Continue` — and the vanilla fallback
  then *placed the held iron ore against the machine* (a stray `gtceu:iron_ore` block at
  9,70,0) whose body blocked the click ray for every later attempt. Grep for the machine
  constants (`MACERATOR |`, `MIXER)`) whenever a machine is added; the lists are
  `is_machine`, the tick dispatch, `push_steam`, `status_text`, `fill_tank` and
  `take_output` (the turbine's EU push must *not* take a steam machine).
- **A dry boiler that gets water explodes.** The old chain died mid-verification: the
  previous session left the boiler burning and dry, and refilling it tripped the
  `dry && drained` explosion rule (water meeting a superheated dry boiler — faithful to
  GT) on the next steam step. `EXPLOSION_POWER = 2.0` took the boiler, the crafting
  table, the turbine and the mixer with no crater log — `explode()` is silent. Fill
  boilers before lighting them, or let them cool first.
- **Trust `block`, not the interact error, after a restart.** A `setblock` right after a
  fresh launch can report success while the client's view still shows the old block; the
  interact raycast kept seeing the removed ore for a minute while `block` said air. Query
  the block before believing an interact error.

## 12. The steam alloy smelter on Sunrise (2026-12-10)

The LP steam alloy smelter (`gtceu:lp_steam_alloy_smelter`), verified in game at
9,68,0 (boiler) / 10,68,0 (smelter), east of a freshly placed boiler:

- **Steam supply**: the new boiler started with an empty tank (the old one had been left
  full, and a full tank never changes, so `push_steam` never fires — see the lesson
  below). Its first production after reaching 100 °C pushed straight into the smelter's
  tank — 567 mB within seconds of steam, and the tank kept climbing through the whole
  verification (8,831 → 13,121 → 13,502) as the boiler's temperature rose.
- **Operation**: `/gtceu fill` topped the tank up (the fill arm works on steam), then
  right-click inserted 4 copper dust into slot A and 4 tin dust into slot B — the
  A-then-B fallback routing put them in the right slots. The machine ran its doubled
  400-tick duration at 16 mB a tick and produced **4 bronze ingots** out of 3 copper
  and 1 tin (the slots kept their remainders: copper 4→1, tin 4→3), the blockstate
  flipping `working` → `idle` as the operation finished and the remaining inputs no
  longer matched. `/gtceu take` pulled the `bronze_ingot ×4`.
- **Recipe**: GTM's `steam_alloy_smelter_bronze` (`XXX/FMF/XXX`, six bronze small fluid
  pipes, two furnaces, the bricked bronze hull) loads with no startup refusal — 44
  recipes now.

Operational lessons from this pass:

- **A full boiler tank deadlocks the push.** `push_steam` fires only when the boiler's
  steam amount *changes*; a full tank produces into the void (venting, faithfully) and
  never changes, so no adjacent machine ever receives steam. To verify a push, the
  boiler must start with room — place it fresh, or drain it first.
- **Stray placed blocks block click rays.** A previous session's vanilla-fallback
  placement (see section 11) had left an iron ore block at 10,69,0; the interact
  raycast refused every click until it was removed. When an interact says "no face is
  visible", check the blocks between the player and the target.

## 13. The five simple steam machines on Sunrise (2026-12-10)

The five `registerSimpleSteamMachines` machines, verified in game around a freshly
placed boiler at 9,68,0 — the compressor at 8,68,0 (west), the extractor at 8,69,0
(north), the forge hammer at 8,67,0 (south), the furnace at 10,67,0 and the rock
crusher at 10,69,0:

- **Startup**: 49 recipes load with no startup refusal; 51 unit tests pass.
- **Boiler push**: the old boiler had burnt out with a full tank (the §12 deadlock
  again); the fresh one's production pushed into the adjacent compressor until its tank
  read 16,000/16,000, and that tank survived a quit → rejoin.
- **Extractor**: poppy ×2 inserted → 2 red dye an operation at the doubled 800 ticks,
  2 mB a tick (1,600 mB); two operations ran back-to-back (the input slot stepped 2 → 1
  → 0) and `/gtceu take` pulled **red dye ×4**.
- **Compressor**: sand ×8 inserted → 4 sand an operation into sandstone at the doubled
  600 ticks, 2 mB a tick (1,200 mB); the steam spend matched the recipe exactly (2,292
  mB = 1,200 for the first operation + 1,092 at progress 546/600 of the second) and
  **two sandstones** were taken.
- **Forge hammer**: hay block → **9 wheat** at the doubled 400 ticks, 2 mB a tick
  (800 mB); the tank stopped at exactly 800 mB after the one operation.
- **Furnace and rock crusher**: right-click with sand was refused — `input=none`, tank
  untouched — their tables are empty (GTM registers nothing to `FURNACE_RECIPES`; the
  rock crusher's 15 `MiscRecipeLoader` entries are `notConsumable` + fluid recipes that
  do not fit the item-in, item-out model).

Bug found and fixed during this pass:

- **The recipe lookup must be machine-keyed.** A first cut matched inputs across all
  five tables regardless of the machine, so the furnace — whose GTM table is empty —
  happily processed the compressor's sand. GTM's machines each run their own recipe
  type; `simple_steam_recipe` now keys on `(machine, input)`, a regression test locks
  the furnace's and the rock crusher's empty-table case, and the fix was re-verified in
  game: both refuse sand.

Operational lessons from this pass:

- **`goto` reports arrival without moving the player.** `{"arrived":true,…}` yet Pos
  never changed — a ctl quirk on this build. Use vanilla `tp @s X Y Z` instead; it
  works, but the player falls to the terrain afterwards.
- **`tp` into a machine's column traps the player inside the block.** Feet at y=69.0
  inside the extractor: every interact then failed with "no face … is in the way"
  (the raycast starts inside the neighbour). Check Pos after teleporting.
- **A machine above or below another shadows it.** The extractor at 8,69,0 blocked
  every ray to the compressor at 8,68,0 from any standing spot. Workaround:
  `setblock` the shadowing machine to air, interact, verify, `setblock` it back (its
  NBT is lost — fine once its work has been taken).
- **`gtceu fill` adds, it does not set.** It moved 800 mB into a tank that already
  held 800 (the status math — 800 + 800 − 12 spent = 1,588 — confirmed it). Verify
  spend rates from tank *deltas*, not tank values.

## 14. The machine UIs on Sunrise (2026-12-11)

The ten slot-bearing machines' screens, verified in game on the final (diagnostics-
removed) build against the same site:

- **Startup**: the three menu types register (`slots` 1/2/3, `data_slots` 3 each);
  51 unit tests and `cargo sunrise-mod check` pass; an engine-side probe confirmed
  the parsed declaration reads back as **3** data slots (an earlier "2" was hotbar
  sprite occlusion in the probe screenshot, not a parse).
- **`machine_2` (forge hammer)**: the empty-hand right click opens the screen; the
  bar and the steam gauge tracked the machine **live** mid-run (bar extended
  2 → 8 → 14 px across three 7-second captures while the tank drained); output-full
  stall still faithful (63 wheat + 9 > 64 refuses the fourth hay).
- **The duration fix, measured**: with hay (a 400-tick recipe) the bar completed one
  operation in **exactly 20 s** — t0 empty, 54% at ~9 s, 90% at ~18 s, wrapped to
  27% at ~25 s — and the slot math closed (hay 8 → 5, output 9 → 36 wheat = 3×9).
  The first cut synced the 800-tick table maximum for every machine and ran the bar
  at half speed; the sync now reads the running recipe's duration, as the status
  line does.
- **`machine_1` (boiler)**: steam gauge filled to 98% of the well (the last pixel
  row is the border — a full 16,000-mB tank renders exactly so), water gauge empty,
  temperature gauge dark (no fuel, cooled to 0) — all three against `/gtceu status`.
- **`machine_3` (alloy smelter)**: both input icons drew (copper ×1 at (35,17),
  tin ×3 at (35,39)), the output slot empty, the bar background unfilled (idle — 1+3
  is not the 3+1 recipe), and the steam gauge a full #D8D8D8 column (tank 16,000,
  well fully covered). The mixer was re-placed nowhere: it shares this menu type and
  UI path with the alloy smelter (and had vanished from the world — see below).
- **Turbine fallback**: an empty-hand click opens no menu and keeps the action-bar
  line — `gtceu turbine x=7 y=68 z=0 steam=0/16000 energy=0/2048 progress=0/10
  water=0/16000`.

How the live numbers ride, after this pass's debugging:

- **Two channels, both needed.** The entity's data slots (`set_data_slots`, the
  explicit-sizing writer — the per-slot writer is a noop on an entity that was never
  sized, and the menu type's declaration does not size them) are the **open-time
  snapshot**; every tick's values are also published to each viewer's open menu via
  `MenuRef::set_data_slot` (found through `entity.viewers` → `player.container_menu`)
  — the engine's live channel. Writing the entity's slots issues no notification, a
  block-state change (`switch_status`) empties the client's copy, and reopening the
  menu does not re-deliver it: the live push is what keeps a running machine's
  screen honest. `MenuScreenFrame.data` may also arrive a frame late on a fresh
  open.

Operational lessons from this pass:

- **The action bar is `actionbar` in `messages`**, not `action_bar` — a wrong key
  reads as "no message" twice before the raw dump shows it.
- **Chat lines arrive stale and out of order.** `/gtceu status` echoed pre-insertion
  state repeatedly; the machine's own container slots (`$CTL screen`, indices
  100000+) are the ground truth for state, screenshots for the client's view.
- **Close the menu before a world interact.** With the alloy smelter's screen still
  open, the interact went to the screen and the turbine click never reached the
  world — `screen: container` in `state` gives it away.
- **`ctl tp` can silently no-op** (position unchanged, no error). Use `/tp @s X Y Z`
  — and check `looking-at` after: tp'ing onto the site's hillside once put the
  player's head inside a grass block, which breaks every raycast from it.
- **A machine that vanished is not a bug to chase.** The mixer and the turbine were
  gone from the world (the §13 site had creepers around); `find-block` confirmed
  count 0, and the turbine was `setblock`ed back for the fallback test.

## 15. The bronze fluid pipes on Sunrise (2026-12-11)

The two bronze fluid pipes, verified in game on the pipe build against a fresh site —
boiler `9,68,0` → small pipe `9,68,1` → small pipe `9,68,2` → forge hammer `9,68,3`:

- **Registration**: both pipe ids resolve as blocks (no mod refusals at startup); the
  `bronze_pipe` block-entity type carries both, the tick reading the block id to find
  the pipe's capacity. 58 unit tests (7 over `pipe_distribution`) and
  `cargo sunrise-mod check` pass.
- **The flow, measured**: the boiler lit (coal, temp climbing to 500/500) and the
  hammer's steam tank climbed **0 → 4012 → ~7400 mB** while both pipes ran empty
  (`fluid=none amount=0/800 received=-1`) — the steam passed straight through, each
  pipe exporting its half-capacity on and the tank never holding. The boiler's water
  drained (7664 → 7639) with its own steam tank staying 0 (pushed straight on, never
  deadlocking).
- **The full chain**: feeding the hammer four hay bales processed **all four into 36
  wheat** (4×9) off the pipe-delivered steam — input slot 100000 hay 4 → 0, output
  100001 wheat 0 → 36, the hammer's steam refilling from the line as it ran. The
  boiler → pipe → pipe → machine chain closes end to end.
- **The missing-key default, fixed and measured**: a fresh pipe placed away from the
  line (`15,68,15`, no fluid neighbour) read `received=-1` before any flow reached it.
  The first cut read the missing `pipe_received` key as `read_int`'s `0` — the Down
  face — so a pipe whose only candidate is Down would skip it forever (the pass
  early-returns before writing `-1`); the get-based `read_pipe_received` default of
  `-1` closes that. The line kept flowing on the fixed build (the hammer's tank at
  13000/16000, the boiler actively producing).
- **The export cycle, fixed and re-measured**: the first cut distributed *every tick* —
  the `pipe_ticks` counter was written but never read as a gate, and `PIPE_FREQUENCY`
  sat unused. GTM distributes on `getOffsetTimer() % FREQUENCY == 0` (every 5 ticks,
  with a random per-pipe phase). The `ticks % PIPE_FREQUENCY != 0 → return` gate was
  added (no per-pipe phase — a recorded deviation, `notes.md` 9); re-verified on the
  fixed build: the boiler (temp 296 and climbing, water draining 16000 → 15678) pushed
  steam through the line and the hammer's tank climbed **0 → 2101 → 5512 mB** with both
  pipes still passing empty.
- **The recipes, crafted in game**: both pipe recipes were crafted at a table — the
  small `"wXh"` (wrench + plate + hammer) yielded `bronze_pipe_small_fluid`, the medium
  `"XXX"`/`"w h"` (3 plates + wrench + hammer) yielded `bronze_pipe_normal_fluid`. The
  patterns match GTM's `PipeRecipeHandler` vanilla fallbacks, and the tools are consumed
  as ordinary ingredients: GTM's `VanillaRecipeHelper.addShapedRecipe` defines the `w`/`h`
  symbols through the same `define` as any ingredient (no `notConsumable`), which is what
  the engine did (wrench and hammer gone from the grid, one plate per matched cell). A
  fresh normal pipe placed in open ground read `amount=0/2400 received=-1` — the normal
  tank is throughput × 20, and the missing-key default holds on both tiers.

How the distribution rides, after this pass:

- **Deferred through the `Push` queue, on GT's cycle.** The `PipePart` queues each
  pipe's pass every tick; the pass runs at `level_tick_post`, after every machine's
  tick, and gives out only on `pipe_ticks % PIPE_FREQUENCY == 0` (every fifth tick, as
  GTM's `update` does) — the same deferred pattern as `push_steam`, so a pipe exports
  what the machines' ticks have just left in it.
- **Direct NBT, one tank.** The pipe's fluid is its engine `fluids` list's first tank,
  read and written directly (`read_tanks`/`set_tank`/`write_tanks`), as the machines'
  steam tanks are; a pipe target records `pipe_received` as the opposite face so a line
  does not slosh, reset to `-1` after each pass.
- **The boiler is no target.** `push_steam` fills pipes and steam-input machines but
  never the boiler's own steam tank, and the pipe's candidate scan skips the boiler —
  steam only ever flows away from the boiler, never back into it.

Operational lessons from this pass:

- **A pipe's `received` is written by its neighbour, not itself.** The first "fresh"
  pipe tested read `received=0` — but it had been placed on top of a full pipe, which
  pushed steam up and wrote `received=0` (Down) legitimately. The missing-key default
  only shows on a pipe with **no fluid neighbour**; place one in open ground to test it.
- **Chat lines arrive stale** (the §14 lesson again): a `/gtceu status` echoed the
  pre-restart line at the wrong coordinates before the fresh one landed; re-query and
  filter on the position (`y=69`) to be sure.
- **The hammer's status `input`/`output` read `none` while it ran.** The status line's
  recipe fields lag the container; the slots (`$CTL screen`, 100000+) are the truth —
  hay 4 → 2 and wheat 18 mid-run proved the machine working regardless.
- **The offscreen game can pause mid-test** (`pause_on_lost_focus`): `screen: paused`
  with `day_time` frozen while `uptime` climbs — every reading identical until `$CTL
  resume` brought the ticks back. Check `day_time` advances before trusting a "nothing
  changed" result.

## 16. The pipe connections, the pipe looks and the boiler's water input (2026-12-11)

The two player-reported faults, fixed and re-verified in game: the pipes had no neighbour
detection (their texture showed them attached to all surrounding blocks, culled the
neighbours' faces) and the boiler had no water input (no slot, and right-clicking with
anything — fuel included — did nothing sensible).

- **The connections, read back**: after a place or a neighbour update the line reads
  `[9,68,1]` south+up, `[9,68,2]` north+south, `[9,68,3]` north only and `[9,69,1]` down
  only — six side properties from the chorus template, joined through
  `connects_to: "#gtceu:fluid_pipes"`. The boiler at 9,68,0 is never a connection
  (the tag holds pipes only) while steam still flows into it as a target. The states
  survived a world reload unchanged.
- **The looks, in daylight**: a screenshot from the pit shows arms only on the joined
  sides — `[9,68,3]`'s south end a recessed core face with no arm stub, the vertical arm
  present only between `[9,68,1]` and `[9,69,1]` — and the dirt walls and the boiler face
  behind the line draw normally (nothing culled, `properties.occludes: false`).
- **The multipart schema trap**: the first generated blockstate put the conditions under
  `apply` and the model at the entry level. The engine's parser
  (`sunrise-assets/src/blockstate.rs`: every selector needs an `apply` carrying a
  `model`) refused the whole file, and an unpicked state "draws no model" — the pipes
  rendered as nothing but their selection outline, which is what the first screenshot
  showed. `tools/assemble_pipes.py` now writes the vanilla form
  (`{"when": {...}, "apply": {"model": ...}}`); rebuilt, reinstalled, re-shot. Note
  `cargo sunrise-mod check` did **not** catch it: it validates the references it can
  parse, and this file's `apply` held none.
- **The boiler's water input, in game**: right-click with a water bucket (survival)
  swapped the held stack water bucket → bucket; the cold boiler survived the fill (the
  dry flag only latches at or above 100 °C); the boiler menu's middle (water) gauge shows
  the blue 1000 mB sliver at the bottom of its well; right-click with coal opens the menu
  and inserts nothing (fuel goes in the fuel slot the tick reads).
- **The explosion is upstream's, proved the hard way**: refilling the burned-dry boiler
  from the previous session exploded it on the next steam step — `hasNoWater &&
  hasDrainedWater → doExplosion(2.0f)` (`api/machine/steam/SteamBoilerMachine.java:
  192-231`), power 2.0 the port's `EXPLOSION_POWER` — taking the boiler and the machines
  beside it. The rig was restored (fresh boiler at 9,68,0, both pipes) and the cold fill
  re-verified. Water goes in **before** lighting, or the boiler is allowed to cool first.

Operational lessons from this pass:

- **The creative inventory screen remaps the slot ids**: `click-slot` 9-35 hit the
  creative grid, not the player inventory, and shuffled a log into the hotbar. Use the
  survival inventory screen for slot moves, or clear a hotbar slot (`drop`) and `give`
  into it.
- **`time 6000` drifts back to night**: the world keeps ticking, so re-set the time in
  the same breath as the screenshot; an underground pit at night reads as a black frame.
- **`tp` does not grant flight** in this build: a teleport to y=71.5 falls to the pit
  floor; check `state`'s `position` before trusting a viewpoint.

## 17. One bake, no cullface, and the grass question (2026-12-11)

The three follow-up reports, and what each turned out to be:

- **The tiers' colours**: the normal pipe's item sprite had been baked ad hoc with a
  different tint than the small pipe's and the block side's. `tools/assemble_pipes.py`
  now bakes both item sprites from the jar's grey in-sprites on the one bronze constant;
  the three PNGs share a palette pixel-for-pixel (`collections.Counter` over the
  pixels). The shade was then corrected on report — the first cut's rose-dark tint came
  from misreading `0xffc370`'s alpha-leading word, and the player asked for the light
  bronze: both scripts carry `(0xFF, 0xC3, 0x70)` now, all three sprites re-baked on it,
  and the pipes read light bronze in game.
- **Faces against neighbours**: `cullface` is gone from every core and arm face — the
  engine's cullface was the only mechanism that could hide a pipe face because of a
  neighbour block, and with it the reported "face disappears against the block" cannot
  occur. Full neighbours hide the face anyway; the rebuild loaded clean.
- **Grass under the pipe**: reported as "the pipe acts as a normal block, the grass block
  directly under it turns into dirt over time", then as a chorus-template suspicion.
  Neither holds in this engine: the random tick dispatches crops, bamboo, beetroot,
  cactus, chorus flowers, cocoa, budding amethyst, farmland and portals only
  (`tick.rs` `random_tick_block`); the `Grass` class appears in the engine only for bone
  meal; the chorus template's own tick grows chorus upward and its survival rules remove
  unsupported chorus — nothing converts the block under anything. The world scan agrees
  with the code: the one grass block with a pipe on it (`15,67,15`) was still grass after
  two game sessions while the pipe-on-dirt controls stayed dirt. Recorded in `notes.md`
  as unreproducible here; if a patch turns to dirt again, its coordinates would locate
  it, and the port's lever (`occludes: false`, light passes as through leaves) is already
  set. The chorus template is not implicated.

## 18. Machine faces: the bricked bronze hull and the protruding overlay (2026-12-11)

The report was "add machine textures and faces to the bronze machines", and both halves
were port defects:

- **The hull**: the LP steam machines' models carried the electric machines' grey
  `voltage/lv` casing. GTM's `GTMachineModels.java` parents every LP steam machine at
  `block/casings/steam/bricked_bronze` (`LP_STEAM_HULL_MODEL`), and the jar's own
  `lp_steam_*` models confirm it per machine. All eight bronze machines — the solid
  boiler already carried it — are on the bricked bronze hull now; the three electric
  machines keep `voltage/lv`, which is what GT's `TIERED_HULL_MODELS` gives them.
- **The faces**: the overlay cube was written *inset* (`0.01..15.99`), so it sat behind
  the hull cube's faces and the machine's front, top and sides never drew. GT's
  `machine/template/sided` template protrudes it (`-0.01..16.01`), and so do all the
  models now: front everywhere, top on the macerator, the LP macerator, the mixer and
  the extractor and the compressor, sides on the turbine and — carried new from the jar,
  with the compressor's working-side animation — the extractor and the compressor.

Verified in game: a row of placed bronze machines (macerator, furnace, extractor,
compressor, beside the boiler) shows the bricked bronze hull with its front panel and,
on the two with them, the top and side overlays; the boiler shows its coal door on the
bricked hull; the electric machines keep their grey hulls with their overlays. The
`assemble_content.py` generator that owned the first three models was writing to a
legacy `content/` staging tree and a pre-rename `data/.../horizon/` layout, and its jar
path never existed here; it now owns the live tree (`sunrise/` declarations, merged lang,
jar fallback), its overlay depths mean outward protrusion, and the pipe increment's
dropped data-side item declaration stays dropped (the script was writing it back).

Session notes: `tp` silently no-oped in this session while `goto`, `look`, `setblock`
and screenshots worked, and the offscreen game paused on lost focus mid-verification
(`resume` cleared it); the wide daylight shots above were taken after both. The flat
-looking plate and the banded faces in early shots are camera angles on the machines'
own top and side overlays at the pit rim, not missing geometry.

The first face pass missed the base cube's own top face: the hull loop set `bottom`,
`side` and `particle` but left `top` on the grey LV casing, and because the jar's top
overlays are mostly transparent (156 of 256 pixels on the macerator's), the grey showed
through them too. The loop carries `top` now; in game the bronze machines' tops read
bricked bronze with the jar's grille over them, and the only grey tops left are the
electric machines', which GT gives them.

## 19. The piping logic: steam between machines, water into the boiler (2026-12-11)

The increment the pipe scaffolding waited for: the boiler's steam now reaches the
machines through the pipe line, and water reaches the boiler through it.

Grounding (GTM 7.0.2 source, cross-checked against the wiki):

- `SteamBoilerMachine` declares its steam tank `IO.OUT` and its water tank `IO.IN`
  (`api/machine/steam/SteamBoilerMachine.java:98-102`), and `autoOutput` exports steam
  on a five-tick cycle to every adjacent fluid handler except the front and the bottom.
  The wiki's machine-logistics page says the same in player terms: "All Boilers which
  contain Steam will attempt to push Steam out into any fluid pipes or machines adjacent
  to them, on all sides *except below*."
- `FluidPipeBlockEntity.update` (`common/blockentity/FluidPipeBlockEntity.java:63+`)
  distributes on its five-tick cycle, at most half its capacity, skipping the face it
  last received from (`lastReceivedFrom`) — the port's `push_pipe` already matched both,
  and the dead-end pipe's `received=2` below shows the skip live.
- GTM's pipes carry no bucket use of their own; their water source is the primitive water
  pump's output hatch, a multiblock this slice does not carry. The port keeps its own
  fluid idiom instead: the bucket, as the boiler's arm already used.

What the increment added to `src/lib.rs`:

- The pipe arm of `right_click_block`: a water bucket fills the pipe's one tank
  (`fill_pipe_water`, 1000 mB, capped at the pipe's 800/2400, refusing any other fluid)
  and swaps to the empty bucket (`give_empty_bucket`, now shared with the boiler's arm,
  skipped in creative); every other held item is claimed and cancelled — a pipe has no
  screen and no facing to turn.
- The boiler as a pipe target in `push_pipe`: water only, into the water tank, with the
  two-tank list rewritten whole so the steam tank survives; a pipe holding steam finds
  no taker there, as GT's does not.

Verified in game (world "Gtceu Test"):

- **Water**: a water bucket on the pipe at 10,68,0 read 800/800 on the status line; ten
  seconds later the pipe was empty and the boiler's water tank had risen by the pour
  (2821 → 3197, while steam production kept eating water). An earlier pour had already
  lifted the tank to 2066/16000 with every pipe empty — the water went in and stayed in
  the boiler.
- **Steam**: coal in the boiler menu's fuel slot lit it (burn 19200/19200); at temp 106
  it began producing, and the line 9,68,1 → 8,68,1 / 9,68,2 → 7,68,1 / 6,68,1 carried
  the steam to the LP steam macerator at 6,68,0 (steam 258/16000) and the steam turbine
  at 7,68,0 (steam 321/16000), while the dead-end pipe at 9,68,3 held 614/800 with
  `received=2`. The mid-line pipes read empty between passes — they forward, not store.
  Screenshots: the burning boiler with its firebox lit, and the pipe line joining the
  machines.
- `cargo test` 58/58; `cargo sunrise-mod check` exit 0.

Session notes: the control socket's `interact` needs the target's face visible from the
crosshair and within reach — the first attempts at the pipe under the boiler and behind
the lv macerator failed with visibility errors, and `tp` still no-ops, so the player was
walked with `goto`. The machine menus are container-type screens that append the
machine's slots after the player's inventory (the boiler's fuel slot is 100000), and
`click-slot` moves the cursor stack, so the coal had to be picked up from its hotbar
slot first. `say` writes to the action bar, not chat, which is where the fill messages
read from.

## 20. The pipes connect to the boiler and the steam machines (2026-12-11)

The request: a pipe should connect — in state and in looks — to boiler blocks and
steam machines, not only pipe-to-pipe.

Grounding: GTM's `FluidPipeBlockEntity.canAttachTo`
(`common/blockentity/FluidPipeBlockEntity.java`) answers false for an adjacent fluid
pipe — the net joins pipes itself — and otherwise `GTTransferUtils.hasAdjacentFluidHandler
(level, pos, side)`: a side attaches to a neighbour that has a fluid handler on that
face. The port's fluid-handler blocks are exactly the boiler, the turbine and the eight
steam machines (the electric machines carry none), and the wiki's placement page agrees
that a pipe placed against a machine ends up connected to it.

What the increment does:

- **The join tag**: `data/gtceu/tags/block/pipe_connections.json` now holds the two
  pipes plus the nine handler blocks (the first cut's `fluid_pipes`, pipes only, is
  gone), and both pipe declarations carry `connects_to: "#gtceu:pipe_connections"`.
  The engine's own mechanism for this is the chorus template's `connects_to`:
  `pipe_connects` is "same block, or the neighbour in the tag". The compiled behaviour
  cache resolves it (class `PipeBlock`, the tag with its eleven members, and the
  engine's headless mod-content test passes on the same declaration shape) — but in
  world the direction properties did not follow it: flags appeared and vanished across
  sessions and placements (a setblock replacement reset a pipe to all-false, a
  neighbour update set only the trigger direction, and a fresh pipe above the boiler
  kept `down=false` with the boiler in the tag). Recorded as an engine quirk and an
  upstream-report candidate.
- **The port computes the connections**, the way GTM computes them, in mod code:
  `pipe_connections` runs on every pipe tick, masks the six neighbour lookups against
  `PIPE_JOIN_BLOCKS` (the tag's list, in code) and writes only the disagreeing
  direction properties with `set_block_property` (`NEIGHBORS | CLIENTS`). The
  multipart arms follow the properties, and an engine rewrite cannot leave a stale
  state because the pass re-reads the properties every tick.

Verified in game (headed session, world "Gtceu Test"):

- 9,68,1, boiler to its north: `north=true` beside its pipe joins south/up/west.
- 6,68,1, the LP steam macerator to its north: `north=true`; 7,68,1, the steam
  turbine: `north=true`.
- 11,68,1 beside the lv electric macerator: all false — the electric machine has no
  fluid handler and joins nothing, as GT's does not.
- Screenshot: the run joins the machines with arms, cores and arms meeting the hulls.
- `cargo test` 58/58; `cargo sunrise-mod check` exit 0.

Session notes: the user asked for headed mode while the laptop is unlocked; `loginctl`
reported `LockedHint=no` on the active Wayland session, so the relaunch dropped
`--offscreen`. The headed window starts paused on lost focus (`resume` plus
`window-focus true` clears it, and the `pause_menu` debug flag stayed True while the
world ticked at 20 t/s — stale). `place` needs a target cell and refuses a machine
block; `interact` and the machine arms of `right_click_block` claim machine clicks, so
a pipe in hand does not place against a machine by hand.

## 21. The LP steam pump: water from the world into the boiler (2026-12-12)

The request: a pump steam machine that pulls water from a source and pushes it
into a pipe to a boiler.

Grounding: GTM 7.0.2 carries no steam pump — its pumps are the electric
`PumpMachine` (`common/machine/electric/PumpMachine.java`: a radius scan over
fluid source blocks, a `16 * BUCKET_VOLUME * tier` `IO.OUT` cache, one pump per
`getPumpingCycleLength()` = 80 ticks at LV at `pumpsPerCycle` = 1, each pump
draining a source with `Integer.MAX_VALUE` and setting the block to air, spending
`V[LV] * 2` = 32 EU, and `cache.exportToNearby(getOutputFacingFluids())` every
tick) and the primitive pump multiblock. The port grounds a steam pump in the
electric pump's behaviour, in the `lp_steam` family: two 16-bucket tanks (the
family's steam input, GTM's pump-cache water as the output), one pump per
eighty-tick cycle spending the block below for a bucket at the family's 1 mB/EU
of GTM's 32 EU, and the cache given out to the face the pump's `facing` names.
The engine carries vanilla fluid flow (`level/fluids.rs`, water tick delay 5), so
the drained block below refills from the surrounding body and the pump keeps
drawing, as GT's does.

What the increment adds:

- **The machine**: `gtceu:lp_steam_pump`, block entity, container of zero slots
  with the new zero-slot `machine_0` menu, two fluid tanks (`IO.IN` steam,
  `IO.OUT` water), the bricked-bronze hull with the jar's one pump overlay
  (`block/overlay/machine/overlay_adv_pump.png`), recipe, loot and lang.
- **The join tag**: `#gtceu:pipe_connections` gains the pump (twelve ids now) —
  its water tank is the handler GTM's pump carries on its output face — and
  `PIPE_JOIN_BLOCKS` matches.
- **The flows**: `tick_pump` pulls on the cycle and `push_pump_water` gives the
  cache out the front; `push_pipe` and `push_steam` learn the pump's steam tank
  as a taker (two-tank rewrites so the water cache survives), and `fill_tank`
  and `status_text` learn the pump.

Verified in game (headed session, world "Gtceu Test"), pump at 9,69,-1 over the
water at 9,68,-1, its south face into the pipe at 9,69,0 that stands on the
boiler at 9,68,0:

- With no steam the pump ticks its cycle and pumps nothing (`steam=0`,
  `water=0`) — the cycle gate holds.
- After `gtceu fill 9 69 -1 5000` (twice, 10000 mB): the pump draws —
  `water=15201/16000`, `steam=8848/16000`, 101 cycles — and the block below
  refills with water (`minecraft:water[level=1]`), the flow working.
- The water reaches the boiler: the pipe at 9,69,0 fills (`fluid=water
  800/800`) and the boiler's water tank goes 0 → 16000/16000 — the full
  world → pump → pipe → boiler leg.
- The pipe's connection flags join the pump (`north=true`) and the boiler
  (`down=true`), and the pump's zero-slot screen opens on an empty-hand click:
  the title, the steam/water/cycle gauges and the player inventory, no machine
  slots.
- `cargo test` 58/58; `cargo sunrise-mod check` exit 0.

Session notes: the headed window again starts paused on lost focus and the
`pause_menu` debug flag stays True while the world ticks at 20 t/s (the tick
counter is the tell); `ctl interact` needs the block coordinates, not just the
crosshair.

## 22. The pipe places against a pipe face, and the bucket leaves the pipe (2026-12-12)

Two reported changes: a fluid pipe would not place against another fluid pipe's
face, and the bucket should no longer put water into a pipe now that the pump
exists.

**The diagnosis.** The pipe arm of `right_click_block` claimed *every* click on a
pipe — `event.cancelled = true`, `SuccessServer`, `Flow::Cancel` — before it read
the held item, so a pipe in hand was never handed to the engine's placement path
(`pipe_with_connections`) and nothing appeared on the clicked face. The bucket arm
(`fill_pipe_water`) was the port's own pipe-water feature, superseded by the pump.

**The fix.** The arm now claims only an empty-hand click (the pipe's status line)
and returns `Flow::Continue` for anything held, so the engine places a pipe in hand
against the clicked face. `fill_pipe_water` is removed.

Verified in game (headed session, world "Gtceu Test"):

- Right-clicking the **west face** of the boiler pipe at 9,69,0 with a pipe in hand
  places a new pipe at 8,69,0; the two pipes' arms update to join (`west=true` /
  `east=true`). Right-clicking its **up face** places one at 9,70,0 (`down=true`).
- The empty-hand click still reads the status line (`gtceu small pipe … fluid=water
  amount=800/800`), and the pump-fed line still runs 800/800.
- The bucket no longer fills a pipe: `fill_pipe_water` is gone, so a bucket
  right-clicked on a pipe leaves the pipe's tank empty.

**The bucket's world water, traced.** A bucket right-clicked on a pipe still puts
water in the *world*, and it took a clean test (an isolated pipe on dry ground, all
neighbours air) to place it: the water appeared on the clicked face and flowed. It is
the engine's own `BucketItem` behaviour, not the port's — the engine carries no
`BucketItem.useOn` ("a bucket clicked on a block passes"), so the block click is left
running and the bucket empties by its `Item.use` ray, placing a water source where the
player looks. That item use rides a separate packet from the `RightClickBlock` this hook
answers, so no claim in the pipe's click handler gates it; the pipe's tank is untouched
either way. It is left as the engine's, since gating it would mean gating every
bucket's item use, which is not the pipe's to gate.

`cargo test` 58/58; `cargo sunrise-mod check` exit 0.

Session notes: `ctl tp` silently refuses a target whose chunk is not loaded (the player
stays put) — `goto` walks there and loads the chunks instead; a pipe's connection flags
only correct while its chunk ticks, so a pipe read from across the map can show stale
arms until the player draws near.

## 23. Shift-click places against a machine face again (2026-12-12)

Reported: shift-clicking a steam machine with a block in hand opened the machine's
UI instead of placing the block on the machine's face.

**The diagnosis.** The machine arm of `right_click_block` claimed *every* click
(`event.cancelled = true`, `SuccessServer`, `Flow::Cancel`) before reading anything
else, and the boiler branch opened its menu for any non-bucket item. Vanilla's rule
— a sneaking player skips the block's use and places the held block against the
clicked face — therefore never ran on a machine, and the claim actively fought it.

**The fix.** The handler reads the clicker's sneak flag first
(`PlayerRef::is_secondary_use_active`, side: both — the server's copy of the shift
state) and returns `Flow::Continue` for a sneak click, before any machine or pipe
branch claims anything. The engine's own placement then runs; the screen stays shut.
An un-sneaked click behaves exactly as before.

Verified in game (headed session, world "Gtceu Test"), on the steam compressor at
14,68,0 — every other face of it borders grass or another machine, so the up face
was the test bed:

- **Sneak + cobblestone, un-sneaked A/B on one face.** A sneak-clicked right mouse
  button placed the cobblestone on the compressor's up face (14,69,0) with the
  screen still `playing`; breaking it and repeating the *same* click un-sneaked
  placed nothing (face still air, hotbar still 64) — the claim, not luck; sneaking
  again placed it once more. Screenshot: `sneak-place-compressor.png`.
- **The screen still opens un-sneaked.** An empty-hand un-sneaked click on the same
  face opened the compressor's container screen (`screen: container`), and Escape
  closed it back to `playing`.
- **No regression on the pipe arm.** The sneak pass-through sits above both arms, so
  a held pipe still places through the engine and the empty-hand status line still
  claims (unchanged from §22, re-exercised by the build's tests).

`cargo test` 58/58; `cargo sunrise-mod check` exit 0.

Session notes: `ctl look-at` refuses a face another block covers (the compressor's
sides are all grassed in), so a clean face test needs the neighbour broken or a
standing spot with line of sight; `ctl key esc` takes down/up arguments, and a
headed window started paused on lost focus ticks on regardless (the tick counter is
the tell).

## 24. The click matrix: sneak inspects, plain use acts (2026-12-13)

Four reported items: a forge hammer in hand halted machines; un-sneaked, holding a
block showed the status line instead of opening the screen (the boiler excepted);
the status text should belong to shift-right-click with an empty hand alone; and
which side of the pump takes a pipe.

**The fixes.** The hammer halt matched `ends_with("_hammer")`, catching the forge
hammer *machine's* block item; it now excludes machine blocks. The click matrix is
rebuilt around the sneak flag and the hand: sneak + item passes through (vanilla's
place-against-the-face), sneak + empty hand claims for the status line, un-sneaked
+ empty hand opens the screen, un-sneaked + item is the plain use — wrench, hammer,
insertion, and otherwise the screen (the boiler's behaviour, extended). The
"has no recipe in this slice" lines are gone. The pump's cache leaves through the
face its `facing` names, water from below, wrench-aimable (answered, not changed).

Verified in game (headed session, world "Gtceu Test", compressor at 14,68,0):

- **Hammer parity.** Bronze hammer → "The gtceu:lp_steam_compressor is now working";
  forge-hammer machine item → the message stands (no halt); bronze hammer again →
  "…is now idle". A toggling forge item would have inverted the last message.
- **The screen opens un-sneaked, holding a block** (`screen: container`), and an
  empty-hand un-sneaked click opens it too.
- **The status line is the sneak click's**: sneak + empty hand reads
  `…steam compressor x=14 y=68 z=0 steam=0/16000 …` on the machine and
  `gtceu small pipe x=9 y=69 z=0 fluid=minecraft:water amount=800/800` on the
  boiler pipe — the pump-fed line still full.
- **Sneak + cobblestone still places** on the up face (14,69,0), screen shut.

`cargo test` 58/58; `cargo sunrise-mod check` exit 0.

Session notes: `ctl interact` without `--sneak` yields two block uses per call —
press with the held stack, then a release empty-handed — so a tool click appears to
halt *and* open the screen at once; the doubling is the harness's, not the engine's
or the port's, and tool branches were checked by message parity instead. The action
bar keeps its last message until replaced (useful for parity reads), and chat is not
drawn while a menu is open.

## 25. The pump's cycle stops when it cannot pump (2026-12-13)

Reported: the pump's progress bar runs even when no steam is provided.

**The diagnosis.** `tick_pump` advanced its saved cycle counter every tick
unconditionally, while both the screen's cycle bar and the status line read
`ticks % 80` from it — so a pump with an empty steam tank (or no water below, or
a full cache with nowhere to drain) still showed its bar travelling. GT's
progress follows work done, not world time.

**The fix.** The counter advances only on ticks where the pump is ready — water
below, steam at its threshold, room in the cache — and resumes from where it
stood otherwise; the pump event fires on the accumulated cycle as before.

Verified in game (headed session, world "Gtceu Test"):

- **Zero steam, frozen.** A test pump placed over placed water at 16,69,2 with
  `steam=0/16000`: two sneak-click reads six seconds (120 ticks) apart return
  identical lines — `water=0/16000 steam=0/16000 cycle=0/80 pumped=0`. Before
  the fix the second read would have shown the counter 120 ticks on.
- **Not-ready mid-cycle, frozen.** The rig pump at 9,69,-1 stood at
  `cycle=71/80` with a full cache (15801/16000) and a full boiler behind a full
  pipe — no drain anywhere — across reads minutes apart.
- **The ready path is untouched**: the increment-on-ready-tick is the same code
  that pumped the world → pump → pipe → boiler leg in §21 when steam flowed; a
  live re-demo was not run because firing the boiler would first push steam into
  the water pipe sitting on its top face (the placement hazard of §24's
  predecessor question), corrupting the leg before any drain could free the
  cache. The gate itself is one conjunct — steam is one of its terms, and the
  zero-steam read above exercises exactly the reported case.

`cargo test` 58/58; `cargo sunrise-mod check` exit 0.

Session notes: placing a pump over water needs a solid neighbour first (a cobble
chained from shore), `place` refuses a cell holding a block, and a stray test
pump one block away silently blocked two faces — `looking-at` before each aim
saves a round trip.

## 26. Recipe verification through the built-in JEI (2026-12-13)

Asked: push the session's increments, and enable JEI so recipes can be verified in
game. The push landed first (`521b27b..f07a3ff`); this section records the JEI half.

**What Sunrise offers.** A built-in extra, not an external mod: `extras/mods/jei`
(MIT, ported from JEI 26.3 onto the typed API) ships as `libjei.so` in every version
dir with `builtin = true, default_enabled = false` in its manifest. Enabling is one
line — `mod.jei:true` in `sunrise-mods.txt` beside `options.txt` (the `ModList`),
resolved at startup — added here; the port's code is untouched. An earlier attempt at
a custom viewer on the engine's `panel_recipes` item-panel API was built, compiled,
tested and **reverted** once the built-in was found: same recipe table underneath,
real JEI search and bookmarks on top.

Verified in game (headed session, world "Gtceu Test", ctl dir
`native-814d486-5c14a4841cf2`):

- **Loaded.** `.sunrise-cache/mod-content/<stamp>/sunrise-enabled-mods.json` lists
  `"jei":"both"` beside `gtceu`.
- **Overlay.** The creative inventory (`open-inventory`) draws it beside the window:
  page arrows (1/35), the ingredient grid and the Ingredient Filter box. The overlay
  only draws on screens with slots or a menu (`is_jei_overlay_screen`), never in
  first person; O toggles it there.
- **Our content.** `@gtceu` in the filter narrows the list to **2 pages of the
  port's items** — bronze and iron tools, plates, dusts, pipes, the machine blocks.
  Search prefixes work as in JEI (`@mod`, `&namespace:path`, `$tag`, `%tab`).
- **The machine workflow.** `interact` on the LV macerator at 11,68,0 opens its
  "Basic Macerator" screen with the filtered panel beside it; the filter survives
  the screen change.
- **Recipe indexing (source).** JEI's vanilla plugin feeds `host.recipes_of_type`
  for crafting, cooking, stonecutting, smithing and brewing into its registry — the
  same table that carries this mod's `data/gtceu/recipe/*.json` — so the 52 files
  are browsable, and clicking an ingredient opens its recipe page. The steam
  machines' processing tables are runtime constants in `src/runtime.rs`, not recipe
  files, so they do not appear yet (notes.md carries the gap).

**Harness gap.** ctl's synthetic screen input does not reach screen handlers:
`click-at` moves the cursor and even focuses widgets (the search box took focus),
but presses read `screen.mouse`, which stays stale inside the synthesised burst —
slot and page-button clicks never land, on the JEI overlay *or* the creative
screen's own slots — and character key taps do not type into focused text fields
(clipboard paste with ctrl+v does). The recipe-page render was therefore not
captured headless; a real mouse in the headed window finishes the check.

No code change: `cargo test` 58/58 and `cargo sunrise-mod check` exit 0 on the
untouched tree at `f07a3ff`; the smod was rebuilt from it and reinstalled.

## 27. The machine tables as JEI categories — built, gated by launcher #734 (2026-12-13)

Asked to link the machine processing tables to JEI "just like most modpacks do".
The tables are runtime constants, not data-pack files, so the link is a JEI
plugin: `src/machine_jei.rs`, one category per machine whose table the slice
carries — LV macerator, LV mixer, steam macerator, steam alloy smelter,
extractor, compressor, forge hammer — each entry read from the same constant the
machine ticks against (`SIMPLE_STEAM_RECIPES` for the three simple machines;
the hand-carried macerator/mixer/alloy tables otherwise), so a listed recipe can
never be listed without being runnable, nor run without being listed. Cards show
the inputs and output with a duration-and-rate line in the machine's own unit;
tab icons resolve from the machine-block ids in the registration phase that has
a host. The furnace's and rock crusher's tables are empty and get no category.

**Wiring** — the sanctioned add-on shape: a Cargo path dependency on the SDK's
`builtin/jei` crate (the native builder recognises that path and links the SDK's
`libjei.so` slice dynamically — `$ORIGIN` rpath, one shared instance, as JEI's
runtime API documents), an optional `[dependencies] jei = { version = "^26.3.0",
optional = true }` in the manifest (the builder refuses an undeclared built-in
link with `E_BUILTIN_DEP_UNDECLARED`), and a `#[subscribe]` listener on `Mod`'s
`impl Hooks` for `RegisterJeiPluginsEvent`. With the extra disabled the event
never posts and the port stays inert.

**Gates passed:** `cargo test` 58/58; `cargo sunrise-mod check` exit 0 (the
built-in link validates); `cargo sunrise-mod build` produces the smod.

**The gate that holds it back:** the installed launcher (AppImage 2026-12-08)
cannot install *any* mod linking a built-in. Its build verification requires
every dependency identity the built `.so` declares to have a record row from the
same build (`sunrise-launcher` `src/native_mods/workspace.rs:611`: "A library
links only mods of this build…") — built-ins ship with the engine and are never
compiled inside a mod build, so the check fails with `invalid native SDK output
(check at line 611)`; a required declaration fails earlier in the resolver
("gtceu requires missing mod jei"), which — unlike `cargo sunrise-mod`'s own
library resolution — does not consult the SDK's built-ins. The engine side fully
supports the link: its `dependencies.rs` carries
`third_party_mod_may_depend_on_builtin_and_fails_when_absent`, built-in
identities are seeded by the shared `library_identity` crate, and the check
stands on upstream main (`0d784ba`). Filed with the full diagnosis and repro as
**sunrise-org/sunrise-launcher#734**.

Tried and rejected on the way: staging a copy of the built-in package where the
launcher's resolver looks (game-level `sunrise-native-mods/jei`) — the check is
about same-build records, not resolver visibility; hand-installing the
JEI-linked `.so` and patched `native-mods.json` into the version dir — `play`
re-resolves from the smod and rebuilds regardless, so it does not survive a
launch. The game was restored to the working pre-increment build (backup kept at
`/tmp/opencode/backup-afaece/`); the increment commits with the gate documented.
When #734 ships, reinstalling is: copy `target/sunrise-mod/gtceu.smod` over
`~/.local/share/sunrise/game/sunrise-native-mods/gtceu.smod`, `native-build`,
then verify the categories beside the machine screens in game.

## 28. The recipe dependency tree — every item an obtaining route, as far as GTM allows (2026-12-13)

Asked to "port the recipe dependency tree for items without recipes, and add
recipes for the respective machines (for example, plates can't be made with the
forge hammer right now, nor can dust be made with the macerator)". The survey
first: of the 56 declared items, the whole tool line stalled on `*_plate`,
`*_rod`, `*_screw` (no route anywhere), the LV machines and turbine stalled on
their components, and — found on reading the recipe files rather than guessed —
**nothing wrote the hulls either**, while every steam machine's recipe reads
`bronze_hull`. CONTENT.md had flagged the components as "creative-mode
ingredients until that lands"; this is that landing, as far as the slice's
machines allow. `tools/assemble_parts.py` writes it, every entry transcribed:

- **Plates** — `MaterialRecipeHandler.processIngot`'s GENERATE_PLATE branch
  registers three routes; the slice takes the two its machines allow: the
  vanilla shaped `plate_<mat>` (`"h"`,`"I"`,`"I"` — hammer over two ingots) and
  the forge hammer's `hammer_<mat>_to_plate` (**3 ingots → 2 plates**, EUt 16,
  duration the material's mass — `GTElements` iron 26+30 = 56 ticks, bronze's
  component average (118+3×63)/4 = 76). The bender's route needs a machine the
  slice does not carry. The hammer route joins `SIMPLE_STEAM_RECIPES` doubled
  (112/152 ticks at 16 mB), unit-tested, and the JEI category inherits it from
  the same table — listed equals runnable, still.
- **Rods** — the same method's `stick_<mat>` shaped recipe (`"f "`,`" X"`);
  the extruder variant is out of slice.
- **Bolts** — `PartsRecipeHandler`'s `bolt_saw_<mat>` (`"s "`,`" X"` — saw and
  a rod, **two bolts out**). The bolts are this increment's two new items,
  baked from the jar's metallic mask pair under `bake_mask` with GT's own
  colours; the cutter's rod→bolt×4 needs its machine.
- **Screws** — `PartsRecipeHandler`'s `screw_<mat>` (`"fX"`,`"X "` — file over
  two bolts); the lathe's bolt→screw is out of slice. This is what finally makes
  the **wire cutters** craftable — their recipe has read `*_screw` all along.
- **Smeltings** — `MaterialRecipeHandler`'s INGOT branch `smelt_<mat>_to_ingot`
  (dust → ingot, vanilla 200 ticks): copper and tin qualify (non-magnetic, no
  blast temperature); iron's blast temperature sends it to the EBF, and the
  slice's iron arrives by the vanilla furnace's own ore smelting. Bronze shipped
  its own with the alloy increment.
- **Hulls** — `MetaTileEntityLoader`'s `"PPP"`,`"PhP"`,`"PPP"` bronze-plate
  casing and the bricked variant's vanilla-brick bottom row. With these, the
  whole steam-machine line is survival-craftable once metals are seeded.

**The macerator's dust, answered from the source**: GTM 7.0.2 registers no
metal-dust maceration at all — its macerator dusts are stone, quartz sand,
cocoa and wood dusts (`VanillaStandardRecipes`; none carried as items), and
metal dusts are born from the mortar's grind, the mixer and the crushing line,
not from smashing ingots (pre-7.x GTCE's behaviour). The ore line's
`crushed_ore → impure_dust` continuation needs items the slice does not
declare, so `crushed_iron_ore` ends here; `macerator_output`'s doc now says so
verbatim. The furnace's and rock crusher's tables stay empty, as §27 recorded.

**Still creative-only, each behind a gate named in the source**: the LV electric
motor, piston and machine hull (assembler-only recipes — `ComponentRecipes`,
`MachineRecipeLoader`; the piston's also want steel), the basic electronic
circuit (the circuit assembler's board/resistor chain, `CircuitRecipes:1011`),
the tin rotor (`processRotor`'s shaped recipe wants a **ring**, and rings are
extruder-only — `PartsRecipeHandler:382`), the tin cable (its shaped recipe
wants a **tin plate**, which the item registry does not declare —
`WireRecipeHandler:129`). The first copper/tin needs an ore: worldgen remains
the missing increment, so those two metals stay seeded until it lands.

**The strict loader earned its keep**: the first launch of the increment
crashed the client — `bolt_*.json refused: invalid ingredient:
"#gtceu:crafting_tools/saw"` — the saw tag had never been declared (the tool
writer emits tags only for symbols earlier recipes consumed). `assemble_parts.py`
now writes `crafting_tools/saw.json` itself; the relaunch loaded all 64 recipe
files clean.

**#734's shape, in production**: the launcher passes `--extern
…/libjei.so` from the *manifest* declaration alone — cargo features do not sway
it — so the stamped identity carries `jei=<digest>` and the same-build check
(`workspace.rs:611`) rejects the build even with the code gated off. Both
declarations (Cargo.toml's path dep, the manifest's `[dependencies]`) therefore
sit commented out, and the plugin module sits behind the matching `jei` cargo
feature: a default build compiles nothing JEI-wise and links nothing built-in —
`readelf -d` on the installed `.so` shows engine libraries only, zero `jei`
references — and `play` **built, verified and installed it**: version dir
`native-814d486-61517741a09a`, world up, screen `playing`. When #734 ships,
uncommenting the two declarations and building with `--features jei` is the
whole re-enablement (`cargo check --features jei` passes on the gated tree
today).

**Gates**: `cargo test` 59/59 (new: the forge hammer's two metal entries, their
counts/durations/rates, and the neighbouring tables staying untouched);
`cargo sunrise-mod check` exit 0; `cargo sunrise-mod build` ✓. **In game**: all
64 recipes load (the loader hard-fails on any refusal, so a clean boot is the
proof); `give gtceu:iron_bolt`/`bronze_bolt` resolve and show in the inventory.
The craft-and-run demo itself waits on a real mouse: `click-slot` reaches *some*
UI this session (a creative-screen left click moved the carried stack) but the
creative screen's slot ids are not the menu numbering and a shift-click did not
traverse as expected — automating grids and machine slots remains unsolved, as
§26 recorded. The test world's inventory carries the verification seeds
(bolts, ingots, a file, a crafting table) alongside the rig.

## 29. The ore-vein increment — copper and tin reach survival (2026-12-14)

Asked to "port vein-based ore gen". GTM's worldgen is datapack-driven (48 vein
JSONs, `VeinedVeinGenerator`, a per-cell weighted lottery); the engine gives mods
no density functions, no noise evaluator and no worldgen hooks beyond feature
types, so the two overworld veins whose every ore the slice carries — `copper`
(deepslate, y −40..10) and `cassiterite` (stone, y 10..80) — ported as native
feature types (`src/worldgen.rs`) with the algorithm, constants and draw orders
transcribed, plus the ore family's content (`tools/assemble_ores.py`: 6 ore
blocks, 5 crushed items, 11 smeltings, the `c:ores` subtree) and the crushing
table's new rows (`MACERATOR_ORES`, the hammer's ore entries). The three forced
deviations — self-contained noise, per-position hash streams, the lottery sliced
to the ported veins' true pool shares (80/340, 80/860 over all 48 upstream files)
— are argued in the module header and SOURCE.md.

- **Load**: zero refusals, zero warnings — after one caught bug. The first boot
  warned `couldn't bind block tag c:ores/tin: missing required member`: the
  engine treats a **plain tag member as required**, and my tin subtag listed the
  engine's nonexistent `minecraft:tin_ore`, failing the subtag and cascading into
  `c:ores` itself. Fixed (the subtag carries only `gtceu:tin_ore`; the engine's
  real copper/iron ores stay mapped); the relaunch booted clean.
- **Items**: all 11 new ids resolve through `/item replace` with their display
  names ("Deepslate Chalcopyrite Ore" … "Crushed Cassiterite Ore").
- **Worldgen, fresh chunks** (teleported to untouched terrain at 3000/3000,
  ~1,274 chunks generated, `find-block` radius 64): every ore placed.
  - The **copper vein's mix** over ~6,100 visible blocks: chalcopyrite 44.4% /
    pyrite 17.0% / iron 16.5% / copper 16.4% against the file's 45.5/18.2/18.2/18.2
    — the weighted pick faithful at scale. (A surface-level scan biased the first
    read; the full-depth scan at y −20 settled it.)
  - **Tin:cassiterite = 2517:1352 ≈ 65:35** against the 0.33 rare roll's 67:33.
  - The **substrate rule holds**: deepslate variants only in deepslate (y −15..−22
    samples), stone variants only in stone (y 4..8), none crossing.
- **The macerator, live** (a carved test cell at 3000..3007, −20, 3000; the old
  rig's spawn-area chunks no longer hold it — see below): one
  `deepslate_copper_ore` in → **exactly 2** `crushed_copper_ore` out over 800
  ticks burning 1,594 mb; one `cassiterite_ore` in → **exactly 4** out. The
  count-threading glue (`macerator_result`'s tuple, both `finish_*` paths) works
  for the default and the exceptional count alike; `/gtceu take` collected both.
- **The forge hammer, live** (same cell): two `cassiterite_ore` → **4** crushed
  (the `ore(2,1)` row at output_count 2), one `tin_ore` → **1** crushed, at
  exactly 16 mB a tick over the doubled 20-tick operations.
- **Smeltings**: file-verified like the dependency tree's — the strict loader
  hard-fails any refusal, and a clean boot with all ingredient/result ids
  resolving is the proof (§28's precedent); the furnace UI has no headless path.
- **Runtime tests**: `cargo test` **72 passed, 0 failed** — the new worldgen suite
  pins the streams and the noise against an independent Python transcription of
  the same algorithm (splitmix64 draws, gradient-noise values, lattice zeros),
  transcribes both vein files field-for-field, and checks the lottery's share,
  the cell bounds, the gate stability, the weight walk and the Y guard; plus the
  macerator-table and hammer-ore rows' counts/durations/rates.
- **Gates**: `cargo sunrise-mod check` exit 0; `cargo sunrise-mod build` ✓;
  `cargo fmt --check` clean and `cargo clippy --all-targets -- -D warnings` at
  **0 warnings** — a newer toolchain's broadened lints (collapsible `if`/`if let`
  pairs that are now let-chains, no-op `.as_deref()`s on `Option<&str>`, one
  needless borrow, one `.then` closure) reached across the file; fixed
  mechanically, and the gated `jei` feature is declared for rustc's
  `unexpected_cfgs` in Cargo.toml (both its dependency declarations stay
  commented out until launcher #734, so cargo never knows the feature exists).
  Installed through the three-step loop — build, copy the smod into
  `game/sunrise-native-mods/`, then `sunrise-launcher play --trust-native-code
  --arg=--control --arg=--offscreen` — which rebuilds **only when that copy
  differs from the installed version dir**: source edits alone made a play run
  silently reuse the old install (version dir `native-814d486-ca98ae1e6683`,
  the tag-fix build) until the copy was refreshed; the lint-fixed HEAD then
  installed fresh as `native-814d486-c8d7bfd21dd6` and was smoke-tested there:
  clean boot, 304 deepslate copper ores within radius 48 of the rig, and one
  more macerator run — which also proved the halt rule, stopping at 400/800
  when its tank ran dry and resuming after `/gtceu fill` to exactly **2**
  crushed copper ore.

**World note, found the hard way**: the boiler rig around (9, 68, 0) is **gone** —
the spawn-area chunks read as ocean now (region files rewritten during a killed
mid-join session on 2026-12-14 01:10–01:13; cause unproven, the terrain differs
from every earlier section's screenshots). KobiSteve07's player data survived
(inventory and position restored on the launcher relaunch). The verification rig
for this increment is a fresh carved cell at (3000..3007, −20, 3000) in chunk-
fresh terrain 3,000 blocks out; future machine work should rebuild wherever it
stands rather than trust the old coordinates. Two smaller operational lessons
joined notes.md: `sunrise-ctl`'s `tp` surfaces you to terrain (use the raw
`/tp @s` command for exact coordinates), and `blocks`/`block` take space-separated
coordinates, not one string.

## 30. Vein-only worldgen in fresh chunks; the ore models' bare faces closed (2026-12-14)

Two defects closed together. The ore models' composite mask layers had been cut
asymmetrically (`-0.01..15.99`, `-0.02..15.98`), leaving the +X/+Y/+Z faces bare
substrate; both writers now span `[-0.01, 16.01]` / `[-0.02, 16.02]` about the
substrate cube and all seven block models were regenerated (programmatic check:
zero asymmetric spans left). In game, `gtceu:deepslate_iron_ore` placed at
(61446, 91, 61446) shows the composite on the east and south faces from a side
view and on the top face from above — the three formerly bare faces included
(`/tmp/opencode/model-side.png`, `/tmp/opencode/model-top.png`; night light and
snow mute the hues, the structure is the check).

The worldgen ask — ores only in GTM veins — took a mechanism hunt first. The
engine's copper/iron scatter lives in **two** places: the material-rule
sequences (`minecraft:overworld`, `…_caves`, `…_floating_islands` reference the
`ore_vein` rules) and, dominantly, the biomes' feature descriptions (56 of 67
biomes list `minecraft:ore_iron_*`, 55 `minecraft:ore_copper`). A world
datapack overriding the three rule files removes only the second-order half:
offline, via the in-tree `world_probe chunk_dump` harness with
`SUNRISE_DATAPACKS`, the granite/tuff filler halos vanished while copper and
iron counts stayed put — and live, fresh chunks still carried thousands of
vanilla ores after a full restart. What closes it is a second declared biome
modifier, `RemoveFeatures` over the five placed-feature ids with no `steps` key
(the engine reads that as every step), over `#minecraft:is_overworld`; it rides
the same declaration channel the veins' `AddFeatures` proved live.

Verification scan, chunk-fresh terrain at (61440, −20, 61440) — region files
`r.120.*` written by this session, so nothing pre-dates the change:

| block | count (radius 64) |
| --- | --- |
| `minecraft:copper_ore` / `iron_ore` / `deepslate_iron_ore` | **0 / 0 / 0** |
| `minecraft:deepslate_copper_ore` / `raw_copper_block` / `raw_iron_block` | **0 / 0 / 0** |
| `gtceu:deepslate_copper_ore` | 3702 |
| `gtceu:tin_ore` / `cassiterite_ore` | 611 / 436 |
| controls: `coal_ore` / `gold_ore` / `diamond_ore` | 3370 / 273 / 30 (untouched, by design) |

The earlier "the override failed" readings at (10000), (20000) and (40000) were
stale chunks generated before the datapack existed — their region files predate
it or were rewritten by this session's visits; already-generated terrain keeps
whatever it placed, exactly as the veins themselves only reach new chunks. The
same applies to the other two saves: the `gtceu-vein-only-ores` datapack folder
must be copied into each world's `datapacks/` for its new chunks too.

Gates at this increment: `cargo fmt --check` clean, `cargo clippy --all-targets
-- -D warnings` 0 warnings, `cargo test` **72 passed**, `cargo sunrise-mod
check` and `build` clean; the built smod (sha `c3b5b5f3…`) installed through
`game/sunrise-native-mods/` produced a fresh version dir
(`native-814d486-6c6371e1f8a5`) and a clean boot (the lone log error is the
narrator's missing `libflite`, present in every boot).
