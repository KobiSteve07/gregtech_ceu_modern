# gtceu — notes

**Class:** `content` · **Tier:** `deep` (machines with a fluid tank, an energy buffer and a
progress counter) · **Role:** core · **Port:** **external** (GregTech CEu Modern is not in
ATM10).
**Approach from `horizon/docs/modpacks.md`:** `deep` — each machine is a block entity with
its own tanks, buffer and operation. This slice is one **fuel → steam → EU → ore**
chain with the mod's own numbers; the rest of the mod is the gap list below.
**Pin (SDK format, 2026-11-18):** Horizon nightly `0b14f8acfd97fa2c750e42795249dcc981178ca4`
(API `0.2`, launcher ≥ 0.2.70) + horizon-mixins
`e59da9094f0c2fdda6c627fe9eff22dec6a906f0`. The previous slice was built at
`1d63e0a5a37a7a708eb0b32b49bf0dfeb28ed8a9` + mixins `5a64af938ec86b00d53d16a408aabc0038fb3e57`
(`.hnmod`); the migration is recorded below and supersedes it.

## Running it on Sunrise (operational, 2026-12)

The active port target is **Sunrise** (SDK build `814d486`, launcher slot
`dev-2026-12-02-814d486`), not the Horizon setup the rest of this file records (that
stays as a fallback). Operational notes for the Sunrise side, learned the hard way:

- **Always launch through the launcher.** `sunrise-launcher play --world "Gtceu Test"
  --creative --trust-native-code` rebuilds the unreviewed smod and extracts its `.so`
  into a fresh version dir. Running the client binary directly loads the **stale**
  `libgtceu.so` from the old version dir and silently ignores the installed smod (new
  items resolve as "Unknown item"). The launcher asks about the unreviewed native mod
  each run; `--trust-native-code` covers it and works detached.
- **Headed mode when the session is unlocked.** Check first: `loginctl show-session
  "$XDG_SESSION_ID" -p LockedHint` (or look for a locker process); with `LockedHint=no`
  the relaunch can drop `--offscreen` and run a real window. A headed window starts
  paused on lost focus — `resume` plus `window-focus true` clears it — and the
  `pause_menu` debug flag can stay True while the world ticks at 20 t/s, so read the
  tick counter, not the flag, to tell a paused game from a stale one. Fall back to
  `--offscreen` whenever the session may be locked.
- **Use `--offscreen` (or `--headless`) whenever the login session may be locked.** A
  locked session hides the window, winit stops delivering frame callbacks, the frame
  loop stalls after frame 1, and the client never pumps network events — the join hangs
  at "Joining world..." while the server's 30 s `READ_TIMEOUT` kills the memory
  connection. `--offscreen` makes the window's `idle()` synthesize `RedrawRequested`, so
  the loop keeps running and the join completes. This was the whole "freeze":
  environmental, not mod code, world save or engine binary.
- **`sunrise-ctl` quirks.** `/give` and `/gtceu take` report success and resolve the
  display name but **silently drop the stack** for some mod-content items (no item event,
  nothing enters the inventory, no drop entity) — use `/item replace entity @s <slot>
  with <id> <n>` as the surgical tool instead. The `place` and `open` subcommands and the
  furnace GUI do not work headless (`place` reports a block that never lands; `open`
  answers "invalid digit found in string"); place blocks with `/setblock <pos> <id>` and
  drive machines with the `/gtceu status|take|fill` commands. `screenshot` needs a
  filename argument. `interact` needs the target's face visible from the crosshair and
  within reach (it answers a visibility error otherwise), so a machine behind another
  block or a pipe underfoot cannot be clicked from where the player stands; `tp`
  silently no-ops, so reposition with `goto`. Machine menus are container-type screens
  that append the machine's slots after the player's inventory (the boiler's fuel slot
  is 100000, the macerator's input/output 100000/100001), and `click-slot` moves the
  cursor stack — pick the stack up from its hotbar slot first. Mod `say`-style feedback
  lands on the action bar, not chat; read it with `messages`.
- **Recipe browsing: the built-in JEI.** Sunrise ships a JEI 26.3 port as a
  built-in extra (`extras/mods/jei` → `libjei.so` in the version dir,
  `builtin = true, default_enabled = false`); it is on by adding a `mod.jei:true`
  line to `~/.local/share/sunrise/game/sunrise-mods.txt` beside `options.txt`,
  resolved at startup. The overlay draws beside any screen with slots or a menu —
  the inventory, containers, the machine screens — with page arrows and an
  Ingredient Filter box (`@gtceu` filters to this mod's items); it indexes recipes
  through the same `recipes_of_type` table, so the 64 files of `data/gtceu/recipe/`
  are browsable; the machines' processing tables were runtime constants until the
  JEI plugin landed (below). ctl's synthetic screen clicks and character taps do
  not reach screen input (widget focus works, slot and page clicks and typing do
  not) — browsing recipe pages needs a real mouse in the headed window. See
  VALIDATION §26.
- **Machine categories as a JEI plugin — written, gated behind a cargo feature
  by an upstream launcher bug.** `src/machine_jei.rs` registers one category per
  machine whose table the slice carries (LV macerator, LV mixer, steam macerator,
  steam alloy smelter, extractor, compressor, forge hammer), every entry read from
  the same runtime table the machine ticks against, so a listed recipe is always a
  runnable one. The wiring is the sanctioned add-on shape: a path dependency on the
  SDK's `builtin/jei` crate (the builder links `libjei.so` dynamically, `$ORIGIN`
  rpath), a manifest declaration, and a `#[subscribe]` listener for
  `RegisterJeiPluginsEvent`. **The installed launcher cannot install any build
  whose identity links a built-in**: its verification requires every linked
  dependency's identity to come from the same build, and built-ins are never
  compiled inside a mod build (`workspace.rs:611`, still on upstream main) — filed
  as sunrise-org/sunrise-launcher#734 with the full diagnosis. The launcher passes
  `--extern jei` from the *manifest* declaration alone — cargo features do not
  sway it — so a declared link is uninstallable even when the code is gated off.
  Both declarations (Cargo.toml's path dep, the manifest's `[dependencies] jei`)
  therefore sit **commented out**, and the plugin module sits behind the matching
  `jei` cargo feature: default builds compile nothing JEI-wise, link no built-in,
  and install and run through the launcher today (verified in production — the
  installed `.so` lists no `libjei` in its `NEEDED`). When #734 ships: uncomment
  both declarations and build with `--features jei`. The categories themselves are
  inert until then (the extra's event never reaches a build that cannot link it).
  See VALIDATION §27–28.
- **The recipe dependency tree — every carried item now has an obtaining route as
  far as GTM 7.0.2 allows** (`tools/assemble_parts.py`, VALIDATION §28). Plates
  (`MaterialRecipeHandler`: hammer-shaped recipe + the steam forge hammer's table
  entry, 3 ingots → 2 plates at the material's mass), rods (file + ingot), bolts
  (saw + rod → 2, the two new items), screws (file + 2 bolts — which is what makes
  the wire cutters craftable at last), the copper/tin dust smeltings, and both
  hulls (`MetaTileEntityLoader`'s shaped casings — nothing had written them, and
  every steam machine reads `bronze_hull`). With that, all 32 tools, the pipes and
  the whole steam-machine line are survival-craftable once metals are seeded; the
  first copper/tin still needs ore worldgen. Still creative-only, each behind a
  machine the slice does not carry: motor/piston/machine hull (assembler), circuit
  (circuit assembler chain), rotor (its shaped recipe wants a ring — extruder-only),
  cable (wants a tin plate the registry does not declare). The engine's strict
  recipe loader earned its keep: a missing `crafting_tools/saw` tag crashed the
  client at boot, which is exactly the signal you want. In-game verified: clean
  load of all 64 recipe files, both bolt items given and shown in the inventory;
  the craft-and-run demo itself needs the user's real mouse (slot clicks still do
  not reach UI input).
- **Verified on Sunrise:** the hand-tool progression (32 tools + the mortar) and the
  bronze alloying chain — grind (ingot + mortar tag → dust), mix (3 copper dust + 1 tin
  dust → 4 bronze dust over 400 ticks at 8 EU/t, off turbine-transferred EU), and smelt
  (dust → ingot). See [`VALIDATION.md`](VALIDATION.md) sections 8-9.
- **The ore-vein increment — copper and tin reach survival** (`tools/assemble_ores.py`
  + `src/worldgen.rs`, VALIDATION §29). GTM's datapack-driven veined generator ported
  as two native feature types for its two overworld veins whose every ore the slice
  carries — copper (deepslate layer, y −40..10, the chalcopyrite/iron/pyrite/copper
  mix) and cassiterite (stone layer, y 10..80, tin with a 0.33 rare cassiterite roll)
  — each cell's lottery gated at the vein's true share of GTM's full per-layer pools
  (80/340 deepslate, 80/860 stone, summed over all 48 upstream vein files), with the
  ore family's content (6 blocks, 5 crushed items, 11 smeltings, the `c:ores` subtree)
  and the crushing table's rows (macerator ×2 / cassiterite ×4 at EUt 2 over 400t;
  hammer ×1 / ×2 at 10t/EUt 16, doubled for low pressure). Verified in fresh chunks:
  the copper mix lands within a point or two of the file's weights over ~6,100 blocks,
  tin:cassiterite ≈ 65:35 against the rare roll's 67:33, the substrate rules hold;
  live machine runs gave exactly 2 and exactly 4 crushed per ore, hammer included.
  Three forced deviations (self-contained noise for vanilla's per-world `Noises`,
  per-position hash streams, the frequency slice) are argued in the module header and
  SOURCE.md. The old boiler rig's spawn-area chunks no longer hold the rig — §29's
  world note; machine tests now build a carved cell wherever they stand.
- **Tag members are required.** The engine's tag loader treats a plain (non-`#`)
  member as a required addition: one unresolvable id fails the whole tag and cascades
  into every tag referencing it (`c:ores/tin` listing the engine's nonexistent
  `minecraft:tin_ore` took down `c:ores` itself with a boot warning). List only ids
  the engine or a loaded mod actually registers.
- **Install freshness — the loop has three steps.** `cargo sunrise-mod build`, then
  copy the smod into `game/sunrise-native-mods/`, then `sunrise-launcher play
  --trust-native-code --arg=--control --arg=--offscreen`: play rebuilds the project's
  source into a fresh version dir **only when that copy differs from what the last
  version dir installed** — editing the source alone changes nothing, and play
  silently reuses the installed dir, which serves its own extracted `.so` and content
  (the stale-content trap, in its third shape after the ctl-launch and
  native-mods-copy variants). The control socket comes up from the same launch with
  `--arg=--control`, so one command both installs and scripts. `sunrise-ctl launch`
  skips the install step entirely (stale content) and resolves the game home from
  `$SUNRISE_HOME` — unset, saves land beside the working directory.
- **ctl quirks, round two.** `tp` surfaces you to terrain (for an exact coordinate use
  the raw `tp @s X Y Z` command); `block`/`blocks` take space-separated coordinates,
  not one string; `interact X Y Z [FACE]` right-clicks a position directly. And
  `/gtceu fill` reaches the steam machines' tanks, which makes a machine test as
  simple as setblock + fill + insert + take — no boiler rig required.

## The GitHub pre-release — published on the fork (2026-12-11)

`origin` is `AdLf0208/gregtech_ceu_modern` (public); `gh` is authenticated as
**KobiSteve07**, whose permission there is **READ** — no push, no release. The user
approved a public fork instead, so the pre-release went out under it:

- Fork **`KobiSteve07/gregtech_ceu_modern`** created (`gh repo fork … --clone=false`),
  added as the remote `fork`; the `sunrise` branch and the tag `gtceu-0.3.0-pre.1`
  (on `141554b`, the pipe increment plus its docs — the version step is a proposal: the
  port adds six increments over `gtceu-0.2.1`: tools, alloys, the steam tier, the five
  simple steam machines, the machine UIs, the bronze fluid pipes) pushed to it.
- **Published**: <https://github.com/KobiSteve07/gregtech_ceu_modern/releases/tag/gtceu-0.3.0-pre.1>
  — prerelease, title `gtceu 0.3.0-pre.1 (Sunrise port)`, one asset `gtceu.smod`
  (354,845 bytes, sha256 `058235e9…da08c`, built from the tag's tree `141554b`; the
  archive bundles this `notes.md`, so a fresh build's hash always differs from the one
  recorded here — recompute `sha256sum` after any rebuild).
- If upstream ever wants the work, `AdLf0208` can pull the fork or be added as a
  collaborator; nothing here blocks on that.

## Licence

- **LGPL-3.0** (the jar's `META-INF/neoforge.mods.toml` says
  `license = "LGPL-3.0 license"`; GitHub reports `LGPL-3.0`). **Rank 1 (copyleft)** —
  publishable under the *same* licence with the complete corresponding source, which is
  this repository.
- The four obligations, all met and stated in [`LICENSE-NOTICE.md`](LICENSE-NOTICE.md):
  1. ship **both texts** — [`LICENSE`](LICENSE) (LGPL-3.0, 165 lines) and
     [`LICENSE-GPL-3.0`](LICENSE-GPL-3.0) (GPL-3.0, 674 lines) — and both travel **inside
     the archive** at its root, beside `LICENSE-NOTICE.md` (entry list in
     `ports/_shared/evidence/gtceu/sdk-package.txt`);
  2. a [`LICENSE-NOTICE.md`](LICENSE-NOTICE.md) naming the jar's authors (**KilaBash,
     screret, Mikerooni, serenibyss, Tech22, YoungOnion, Ghostipedia**) and its credits,
     the upstream URL and tag, the exact jar and its SHA-256, and that this port is a
     **derivative under the same licence with its complete source published** (it also
     travels inside the archive);
  3. state the modifications — this is a **rewrite on Horizon**, not a copy: the
     behaviour is re-implemented from the mod's own source read as documentation, the
     block models are rewritten for 26.3, the textures/lang/rotations are the jar's own;
  4. add **no further restriction** (LGPL-3.0 §3/§7): no relicensing, no extra terms.
  The SDK package carries the complete source of the port in the archive itself
  (`src/runtime.rs`, `src/lib.rs`, `Cargo.toml`, `horizon-mod.toml`, `assets/` and
  `data/`); `tools/` and `notes.md` stay in the repository.
- The jar stays at `ports/_shared/licence-cache/gtceu-1.21.1-7.0.2.jar` as the licence
  and provenance evidence; the upstream clone was deleted after `FINDINGS.md` was written.

## Slice boundary (what is in, and what is deliberately out)

**Why this slice.** A port is judged by a behaviour a player can perform, and GregTech's
smallest complete loop is its opening one: a fuel makes steam, steam makes EU, EU makes a
machine work. Boiler → turbine → macerator is exactly one of each kind of machine GT has
(steam producer, steam consumer, EU consumer), it needs no cable or pipe (the three blocks
touch), and every number is small enough to state and check: 12 mB of steam at 100 °C,
320 EU from 640 mB, 800 EU for an ore. It also proves the three shapes a later slice
reuses — a tank, an energy buffer, a progress counter — and both directions of the
energy/fluid hand-off.

**In** — one complete power chain, each number the mod's own:

| Block | What it does here |
|---|---|
| `gtceu:lp_steam_solid_boiler` | one fuel item with a smelting burn time burns for **burnTime × 12** ticks; while burning it heats **+1 °C every 24 ticks** to **500**; from **100 °C** it makes `120 × temp / 500 / 2` mB every **10 ticks** (6 mB/t at the top), draining **1 mB of water** a step; it cools **−1 °C every 45 ticks** when idle; a full steam tank vents 4 buckets; a **dry** boiler that gets water back **explodes** (radius 2, block removed). Tanks: water 16,000 mB in, steam 16,000 mB out. Steam is pushed into adjacent fluid handlers on every side but the front and the down one. |
| `gtceu:lv_steam_turbine` | **640 mB of steam → 4 mB of distilled water, 10 ticks, 32 EU/t** (320 EU an operation); a 16,000 mB tank and a 2,048 EU buffer; a full buffer holds the operation; it pushes **one amp (32 EU)** into an adjacent machine. |
| `gtceu:lv_macerator` | one iron ore → **two crushed iron ore**, **2 EU/t for 400 ticks** (800 EU), a 2,048 EU buffer, one input and one output slot. |
| `gtceu:lv_mixer` | the bronze increment's machine, GTM's `mixer/dust_bronze` recipe verbatim: **3 copper dust + 1 tin dust → 4 bronze dust** at **7 EU/t for 400 ticks** (`VA[ULV] = 7`), two input slots and one output, fed by turbine-transferred EU. |
| `gtceu:lp_steam_macerator` | the steam increment's machine: the macerator's recipe table at **2 mB of steam a tick for 800 ticks** (the low-pressure `recipeModifier` doubles the 400-tick duration; 1,600 mB an operation), a **16-bucket (16,000 mB) input-only steam tank**, one input and one output slot. The boiler pushes steam into it like the turbine. |
| `gtceu:lp_steam_alloy_smelter` | the steam alloy smelter increment: GTM's alloy-smelter bronze recipe — **3 copper + 1 tin (dust or ingot, any arrangement) → 4 bronze ingots** at 16 EU/t for 200 ticks, doubled to **400 ticks at 16 mB a tick (6,400 mB an operation)** — the same 16-bucket input-only steam tank, two input slots and one output like the mixer's. The boiler pushes steam into it too. |
| `gtceu:lp_steam_extractor` | one of the five simple steam machines: GTM's flower-to-dye table (25 entries — the 22 flowers and plants plus bone meal, lapis lazuli and ink sac), each **1 input → 1–3 dye at the type's 400-tick, 2-EU default, doubled to 800 ticks at 2 mB a tick (1,600 mB an operation)**. One input and one output slot, the 16-bucket input-only tank. |
| `gtceu:lp_steam_compressor` | GTM's vanilla compressing table (11 entries — sand→sandstone, snowball→snow block, ice→packed ice and the rest), **1–9 inputs → 1 output at the doubled 600 ticks (the snowball one 400) at 2 mB a tick**. Same slots and tank. |
| `gtceu:lp_steam_forge_hammer` | GTM's two vanilla entries — **1 dripstone block → 4 pointed dripstone (600 ticks)** and **1 hay block → 9 wheat (400 ticks)**, both at 2 mB a tick. Same slots and tank. |
| `gtceu:lp_steam_furnace` | the fifth machine's table is **empty here**: GTM registers nothing to `FURNACE_RECIPES` — the type maps vanilla `RecipeType.SMELTING`, whose map the port does not carry. It takes inputs and runs nothing; right-click refuses everything. |
| `gtceu:lp_steam_rock_crusher` | likewise **empty**: its 15 GTM `MiscRecipeLoader` entries are `notConsumable` + fluid-data stone recipes that do not fit an item-in, item-out model. Refuses everything. |
| `gtceu:iron_ore` | the ore the slice started with; the recipe tables also accept vanilla `minecraft:iron_ore` (both are in `c:ores/iron` upstream). |
| `gtceu:crushed_iron_ore` | the output item. |
| The vein increment's ores | six ore blocks — `deepslate_{copper,chalcopyrite,pyrite,iron}_ore` (hardness 4.5/resistance 3, deepslate sounds) and the stone `tin_ore`, `cassiterite_ore` (3/3) — each pickaxe-mineable, correct-tool-for-drops, dropping itself; plus `crushed_<mat>_ore` for the five materials. Placed by the two ported veins (`src/worldgen.rs`: GTM's `VeinedVeinGenerator` as native feature types on an `underground_ores` biome modifier — copper in the deepslate layer y −40..10, cassiterite in the stone layer y 10..80, one vein per 3×3-chunk cell at the vein's true share of GTM's full pool). The macerator crushes an ore to **2** crushed ores (cassiterite's `ore(2,1)` to **4**) at EUt 2/400t, the forge hammer to **1** (cassiterite **2**) at 10t/EUt 16 doubled, and every form smelts straight to its ingot at the vanilla 200 ticks (cassiterite's ore two tin). The engine's own copper and iron ores ride the crushing tables. |
| `gtceu:bronze_pipe_small_fluid` / `gtceu:bronze_pipe_normal_fluid` | the fluid-pipe increment: the two bronze fluid pipes as flowing blocks. Bronze's base **20 mB/t × the size multiplier** (SMALL ×2 → 40, NORMAL ×6 → 120), a tank of `throughput × 20` (**800 / 2400 mB**), an export pass every **5 ticks** giving out at most **half** the tank, split by each candidate's room with GTM's min-1 rule and the received face skipped (`FluidPipeBlockEntity.distributeFluid`). Candidates are the adjacent pipes and the steam-input machines; the boiler's own tank is never a target. Crafted from `bronze_plate` with a wrench and a hammer (GTM's `PipeRecipeHandler` vanilla fallbacks). |

The machines carry their jar blockstates' rotations, their jar textures (idle and
active overlays), GT's own names, loot tables and the `c:ores/iron` tag. The machine
connections are **direct adjacency** (a machine against a machine): the boiler pushes
steam into the turbine, the steam macerator, the alloy smelter and the five simple steam
machines, the turbine pushes EU into the macerator and the mixer — which is how GT
behaves with no conduit. The **fluid-pipe increment** adds the conduit GT uses: a boiler
fills an adjacent pipe, and a pipe passes the fluid on to the next pipe or a steam-input
machine, so steam reaches machines that do not touch the boiler. The pipes carry the
engine's connection system (`connects_to: "#gtceu:fluid_pipes"` on the chorus template):
they join to each other and draw one arm per joined side, while flow to machines stays
the adjacency scan's business.
This jar still has no **cable** blockstate in the slice's reach, so EU stays direct-adjacency.

**Out (gaps, stated as gaps)**

- **Everything else GT has**: 1,555 of the 1,556 blockstates, the other 2,700 items, the
  multiblocks (large boilers, the large turbine, EBF, distillation tower…), **cables** and
  the **other pipes** (the tiers and materials beyond the two bronze fluid pipes, the
  shutters and covers, the hazards, the multi-pipes — the bronze fluid pipes themselves
  are in, above, connection states included), covers, tools, circuits, the material system
  (dusts, ingots, plates, fluids), the **other 46 ore veins** with their surface-rock
  indicators and the crushed ore's GTM continuation (impure/purified/refined forms, the
  washer–centrifuge–sifter–chemical routes, the EBF smeltings and the 14% byproduct
  dusts — the slice's two veins, their ores, the crushing line's first step and the
  direct smeltings are in, above), the recycler/rotor-decomposition
  recipes (`MaceratorLogic`), the rest of the steam machines (the LP/HP miners… — the
  furnace's and the rock crusher's empty recipe tables above included), the LV/MV/HV tiers
  above the slice, the battery buffers, transformers.
- **The turbine's screen**: the ten slot-bearing machines each open a screen (three menu
  types by slot count — see [`CONTENT.md`](CONTENT.md)); the turbine holds no items, so
  it declares no menu and an empty-hand click keeps the `/gtceu status` line on the
  action bar. GTM's own turbine screen shows only tanks, which the action bar carries.
- **The GUI textures**: the screens draw over the engine's default panel — GT's own
  `gui/...` widget sprites are not carried, so the gauges and the progress bar are plain
  fills (a gap, stated in [`CONTENT.md`](CONTENT.md) and in `machine_ui.rs`).
- **The boiler's ash output**: `SteamSolidBoilerMachine.afterWorking` drops ash/dark ash
  30–50 % of the time; there is no ash item in the slice, so the fuel slot is the only one.
- **Redstone, muffling, wrenches, the config UI, explosion damage from weather**, the
  boiler's `recipe_logic_status` for the *turbine's* steam-liquid variant, the boiler's
  `hasNoWater` state for anything but the explosion, and the machine sounds.
- **Emissive overlays** and **material tint**: 26.3 content has no `forge_data` block
  light and no block tint source, so the models draw the plain overlay (see
  [`CONTENT.md`](CONTENT.md)).
- **The active/idle model switch works** (`recipe_logic_status`), and the e2e reads it
  back from `ctl block` — but nothing draws it in a headless run, so the *look* is
  unverified (the state is not).

## Deviations (deliberate, not defects)

1. **The input is consumed when the operation finishes, not when it starts.** GT's
   `RecipeLogic.setupRecipe` consumes the input at the start, so breaking a machine
   mid-recipe loses it. The port keeps the ore in the slot until the two crushed ore are
   made: a player sees the same result and cannot lose the input. Recorded here, not as a
   defect.
2. **The steam/water transfer is the pin's own fluid-handler move** (`native_move_fluids`,
   `native_move_energy`) instead of GT's `NotifiableFluidTank.exportToNearby`/energy
   network. GT pushes to adjacent handlers too; the difference is that only blocks with a
   Horizon fluid/energy table are seen, i.e. this port's machines and any other port that
   declares one — a GT pipe or cable is a gap, not a silent no-op.
3. **A boiler with no water at all** never explodes here (upstream only explodes when
   water *returns*; that path is implemented and proven in the e2e). The weather/terrain
   explosion (`checkWeatherOrTerrainExplosion`) is not carried.
4. **The turbine's output tank** (distilled water) is a real 16,000 mB tank that nothing
   drains in this slice; upstream's would go into a pipe.
5. **`/gtceu fill <x> <y> <z> <mb>`** is a **harness surface**: GT's solid boiler takes
   no bucket (only a fluid handler against it), so the e2e fills the water tank the way a
   pipe would. It is not a gameplay mechanic and is documented as a command.
6. **`/gtceu take` gives the output with `PlayerRef::give_stack`** (the `/give` path):
   what does not fit is dropped at the player's feet instead of staying in the output
   slot, as the retired `native_give_items` fallback did. The player still receives the
   output; the difference is where an over-full inventory puts the excess.
7. **The pipe's item and block are one id.** GTM registers a pipe *block* per material
   and size (`bronze_small_fluid_pipe`) beside the `pipeSmallFluid`-tag-prefix *item*;
   the port does not carry the material system, and its machine recipes already consumed
   `gtceu:bronze_pipe_small_fluid` / `gtceu:bronze_pipe_normal_fluid` as ingredient ids,
   so those two ids are the pipe blocks themselves — one id per pipe, the data-side item
   declaration dropped and the item generated from the block's `"item": true`.
8. **The pipe joins pipes and the fluid-handler blocks.** GTM's pipe model is a dynamic
   shape whose arms appear per connection; the port's pipes draw one arm per joined side
   (multipart blockstate: core cube plus arms, small 5..11, normal 4..12 thick) and join
   the other pipe plus the nine fluid-handler blocks — the boiler, the turbine and the
   eight steam machines — after GTM's `canAttachTo` rule (a side attaches to a neighbour
   with a fluid handler on that face). The declaration is the engine's `connects_to` tag
   (`#gtceu:pipe_connections`), but the engine's in-world direction properties did not
   follow it (flags reset on block replacement, updated only in the trigger direction),
   so the port computes the connections in mod code on every pipe tick and writes the
   disagreeing direction properties; shutters, covers, hazards and multi-pipes remain
   gaps (above). One hand-placement gap stays: the port's machine click handler claims
   every click on a machine, so a pipe in hand is not placed against a machine the way
   GTM's insert-then-pass would do it — pipes reach machines by ground placement and
   join by the per-tick pass.
9. **The pipe has no per-pipe export phase.** GTM offsets each pipe's five-tick cycle by
   a random `RNG.nextInt(20)` so a long line does not synchronise; the port's `pipe_ticks`
   starts at 0, so every pipe passes on the same ticks. The cadence (every 5) and the
   half-capacity ceiling are GT's; only the random phase is not.
10. **The pipe has no bucket interaction; the pump is its water source.** GTM's pipes
    take water only from the primitive water pump's output hatch (a multiblock this slice
    does not carry) and have no bucket use of their own. The port first gave the pipe the
    boiler's hand interaction (a water bucket fills its tank 1000 mB at a time) so the
    water leg was reachable, but removed it when `gtceu:lp_steam_pump` landed (see 11) —
    the pump is the pipe's water source. A bucket right-clicked on a pipe now does what
    the engine does on its own: `BucketItem` carries no `useOn`, so the block click passes
    and the bucket empties by its `Item.use` ray, placing water in the *world* (the pipe's
    tank is untouched). That item use is a separate packet from the block click, so the
    pipe's click handler neither causes nor can gate it. The wiki's shutters
    (shift-right-click one-way pipe sides) are likewise not carried; a pipe side is
    neither input- nor output-only here.
 11. **The steam pump is the port's own machine.** GTM 7.0.2 carries no steam pump — its
     pumps are the electric `PumpMachine` and the primitive pump multiblock — so
     `gtceu:lp_steam_pump` is grounded in the electric pump's behaviour (16-bucket cache,
     one pump per 80-tick cycle, drain-the-source-and-set-air, front-face auto-output)
     with GT's 32 EU per LV pump operation read as 32 mB of steam at the family's
     1 mB/EU. Two simplifications are stated: the radius scan over fluid sources becomes
     the block directly below (the port carries no fluid-vein search), and the crafting
     recipe is the port's reconstruction (the jar ships no machine recipe JSON) in
     GTM's pipe-heavy fluid-machine shape. The engine's vanilla fluid flow refills the
     drained block, so the pump keeps drawing as GT's does.
12. **The veins' noise, streams and frequency are stand-ins with GTM's shape.** The
     engine gives a native feature no density-function registry and no noise evaluator,
     so `src/worldgen.rs` carries a self-contained gradient noise at GTM's coordinate
     scales and salts' roles (per-world like GTM's, but its exact values cannot match
     any Minecraft run — the seed streams differ — while the band structure the
     thresholds act on does not); each candidate position draws from its own
     hash-seeded stream instead of GTM's sequential per-cube order (GTM re-seeds per
     position anyway — "fully deterministic regardless of chunk order" — so the
     distributions match, the chunk-order coupling does not survive footprint-scanned
     placement); and each 3×3-chunk cell places the vein at its true share of GTM's
     full per-layer pool (80/340, 80/860 over all 48 upstream vein files), leaving
     barren the cells where GTM would have placed an ore this slice does not carry.
     The algorithm, every constant and the draw orders are transcribed; the argument
     is in the module header, SOURCE.md and VALIDATION §29.

## Judgments on reported observations (2026-12-11)

- **The two pipe tiers disagreed in colour** (reported): the steam increment baked the
  small pipe's item sprite with the port bronze while the normal pipe's item had been
  baked ad hoc with a different tint. `tools/assemble_pipes.py` now bakes **both** item
  sprites from the jar's grey in-sprites on the one constant, so the small item, the
  normal item and the block side share a palette (verified pixel-for-pixel). The shade
  itself was then corrected on report: the first cut misread `0xffc370`'s alpha-leading
  word and tinted the pipes rose-dark; both scripts now carry GT's light bronze read as
  RGB, `(0xFF, 0xC3, 0x70)`, and all three sprites were re-baked on it (confirmed in
  game). The machines keep their jar textures untinted, so nothing else moved.
- **A pipe face went missing against a neighbour block** (reported): the engine's
  `cullface` was the only mechanism that could hide a pipe face because of a neighbour,
  so it is gone from every core and arm face. A full neighbour hides the face anyway and
  the pipe's own faces are inset or meet another pipe, so drawing them always costs only
  hidden overdraw; nothing else about the geometry changed.
- **Grass under a pipe "turns to dirt over time"** (reported; not reproducible here, and
  no such rule exists to carry it): the engine's random tick dispatches crops, bamboo,
  beetroot, cactus, chorus flowers, cocoa, budding amethyst, farmland and portals
  (`tick.rs` `random_tick_block`); the `Grass` class appears in the engine only for bone
  meal, and the chorus template's own tick (`chorus_flower_random_tick`) grows chorus
  upward while its survival rules remove unsupported chorus — neither touches the block
  under anything. A world scan agrees: the one grass block with a pipe on it
  (`15,67,15`) was still grass after two game sessions, and the pipe-on-dirt controls
  stayed dirt. The port's own lever is already set: `occludes: false` lets light and
  occlusion pass the pipe as they pass leaves. If a patch turns to dirt again, the
  coordinates would locate it — until then this reads as an engine gap to report upstream
  (vanilla would let grass spread under a non-opaque cover), not a port defect, and the
  pipe's template is not implicated.

## Judgments on reported observations (2026-12-12)

- **Shift-clicking a machine opened its UI instead of placing a block on its face**
  (reported): the machine arm of `right_click_block` claimed every click before
  reading anything else, so vanilla's sneak rule — skip the block's use, place the
  held block against the clicked face — never ran. The handler now checks the
  clicker's sneak flag (`is_secondary_use_active`) first and lets a sneak click
  pass through untouched, for machines and pipes alike; the engine places the block
  and the screen stays shut. Verified in game on the compressor at 14,68,0: a
  sneak-clicked cobblestone lands on its up face (and again after breaking it),
  while the same click un-sneaked is claimed with nothing placed, and an empty-hand
  un-sneaked click still opens the screen. The pass-through is total — a sneak-click
  wrench no longer turns the machine, as vanilla's "sneak means do not use the
  block" reads; noted in SOURCE.md as a judgment call.
- **A fluid pipe would not place against another fluid pipe's face** (reported): the
  pipe arm of `right_click_block` claimed every click on a pipe before reading the held
  item, so a pipe in hand never reached the engine's placement path and no pipe appeared
  on the clicked face. The arm now claims only an empty-hand click (the status line) and
  returns `Flow::Continue` for a held item, so the engine places the pipe and writes the
  connection arms. Verified in game on the west and up faces: the new pipe lands on the
  face, both pipes' arms update, and the pump-fed line still reads 800/800.
- **Removing the bucket into the pipe** (reported): `fill_pipe_water` is gone — the pump
  is the pipe's water source now, and GTM's pipes carry no bucket interaction. One
  judgment call: a bucket right-clicked on a pipe still puts water in the *world*, but
  that is the engine's own `BucketItem` behaviour (no `useOn`, so the block click passes
  and the bucket empties by its `Item.use` ray), delivered on a separate packet from the
  block click — the pipe's click handler neither causes it nor can gate it, and the pipe's
  tank is untouched. It is left as the engine's, since suppressing it would mean gating
  every bucket's item use, which is not the pipe's to gate.

## Judgments on reported observations (2026-12-13)

- **A forge hammer in hand halted machines** (reported): the halt matched
  `ends_with("_hammer")`, and the forge hammer *machine's* own block item ends in
  `_hammer` without being a tool. The halt now excludes machine blocks
  (`!is_machine(&held_id)`), as the mining hammer's exclusion always did; the
  hand-tool hammers still halt. Verified by message parity on the compressor:
  hammer → "working", forge-hammer item → message unchanged, hammer → "idle"
  (a toggling forge item would have flipped the last message).
- **The status line showed where a screen should open** (reported): un-sneaked,
  holding a block, the machine said "no recipe"/status instead of opening its
  screen — the boiler was the exception that behaved. The matrix is now: sneak +
  item places; sneak + empty hand inspects (status, the only click that shows it);
  un-sneaked + empty hand opens the screen; un-sneaked + item is the plain use —
  tools, insertion, and otherwise the screen. The "no recipe in this slice" lines
  are gone with it.
- **Which pump side takes a pipe** (asked): the front — the face the pump's
  `facing` names — and water is drawn from the block below; a wrench aims the
  front at the pipe. Documented in CONTENT.md.
- **The pump's progress bar ran without steam** (reported): the cycle counter
  advanced every tick while the screen's bar and the status line read
  `ticks % 80` from it, so a pump with an empty steam tank still showed its bar
  travelling. The counter now advances only on ticks where the pump can pump —
  water below, steam at its threshold, room in the cache — and resumes from where
  it stood otherwise. Verified frozen at zero steam (a placed pump over water,
  two reads six seconds apart, identical lines) and frozen mid-cycle on the rig
  pump whose full cache had nowhere to drain.
- **Test-harness trap found while verifying the above**: `ctl interact` without
  `--sneak` produces *two* block uses per call — the press carries the held stack,
  then a release arrives empty-handed — so a non-sneaked tool click appears to both
  halt and open the screen: the release's empty hand lands in the open-the-screen
  arm. A real right-click is a single use; the doubling is the harness's. Tool
  branches were therefore verified by message parity across clicks (halt, no-toggle,
  reverse), not by a single screenshot's worth of effects.

## Upstream defects fixed

None found. The one inconsistency worth noting is not a defect: `OreRecipeHandler` calls
`chancedOutput(byproductStack, 1400, 0)` for every ore, but no material in 7.0.2 sets
`setOreByProducts`, so `getOreByProduct` answers `GTMaterials.NULL` and the chanced output
is empty — the port therefore has **no** 14 % byproduct, which is what the artefact
actually does. `gtceu:iron_ore` → 2 crushed is the whole recipe (two files cited in
`FINDINGS.md`).

## The hooks the retired bundle used (historical)

The table and helper list below describe the **retired `.hnmod`** at `1d63e0a`; they are
kept to read the old evidence. The flat SDK package's helper→hook mapping is the next
section's table.

| Hook | Version | What it did here |
|---|---|---|
| `block_entity` | 1 | a block entity for the six machines |
| `block_entity_ticks` | 1 | all six tick on the server |
| `block_entity_container` | 1 | the boiler's fuel slot, the macerator's input and output, the mixer's and the steam alloy smelter's two inputs and output, the steam macerator's input and output |
| `block_entity_fluids` | 1 | the boiler's water + steam tanks, the turbine's steam + distilled water, the steam macerator's and the steam alloy smelter's 16,000 mB steam tanks (API 54) |
| `block_entity_energy` | 1 | the turbine's emitter and the macerator's and mixer's receivers (API 142, `V[LV] × 64`) |
| `block_entity_tick` | 1/17 | one server tick of a machine |
| `level_tick_post` | 1 | the boiler→turbine/steam-macerator/steam-alloy-smelter steam pushes and the turbine→macerator/mixer energy pushes, where both blocks are in the world |
| `place_block` | 1/14 | a placed machine faces the player, as `setPlacedBy` sets it, and its `recipe_logic_status` starts `idle` |
| `right_click_block` | 1/21 | insert fuel, ore or dust, or read the machine |
| `register_commands` / `perform_command` | 1/8 | `/gtceu status\|take\|fill` |
| `content_root` (raw target) | — | the embedded `.hmod` is written out and appended to the dev list (AE2 pattern) |

Helpers used: `native_move_fluids` (API 54), `native_move_energy` and the energy buffer
(API 142), `native_fluid_insert` (API 54), `native_explode` (API 66), `native_set_block`
(API 24) and `native_set_block_property` (API 18) for `recipe_logic_status` and `facing`,
`native_block`, `native_block_property`, `native_give_items`, `native_take_items`,
`native_feedback`/`native_action_bar`, `res.providers().burn_time` (the smelting fuel
table).

## Upstream files read

Repository `GregTechCEu/GregTech-Modern`, tag `v7.0.2-1.21.1`
(commit `f6200e018582c3e26e8db06c289d9e01c8250ac8`): `api/machine/steam/SteamBoilerMachine`,
`api/machine/steam/SteamWorkableMachine`,
`common/machine/steam/SteamSolidBoilerMachine`,
`api/machine/trait/customlogic/SteamBoilerLogic`,
`common/machine/trait/customlogic/SmallBoilerLogic`,
`common/machine/trait/customlogic/MaceratorLogic`, `api/machine/SimpleGeneratorMachine`,
`api/machine/SimpleTieredMachine`, `api/machine/WorkableTieredMachine`,
`api/machine/TieredEnergyMachine`, `api/machine/trait/RecipeLogic`,
`data/machine/GTMachines`, `data/machine/GTMachineUtils`, `data/recipe/GTRecipeTypes`,
`data/recipe/misc/FuelRecipes`, `data/recipe/generated/OreRecipeHandler`,
`api/tag/TagPrefix`, `api/material/material/properties/OreProperty`,
`data/material/GTMaterials`, `data/material/ElementMaterials`, `api/GTValues`,
`config/ConfigHolder`, `api/machine/feature/IExplosionMachine`. The numbers with their
`file:line` are in [`FINDINGS.md`](FINDINGS.md); the clone was deleted afterwards.

## Migration to the SDK format (2026-11-18)

The retired `.hnmod` container (`horizon-mixin.toml`, `mixins/gtceu/*.rs`,
`horizon-native.json`, the plan/injection schema and the embedded content half) is
replaced by **one flat `.hmod`** — `horizon-mod.toml` (`api = "0.2"`) + `Cargo.toml` +
`src/lib.rs` (one `impl mod_api::Hooks`) + `src/runtime.rs` + `assets/` + `data/` — built
by the launcher against the SDK nightly `0b14f8a`, mixins `e59da90`, game 26.3.
`runtime.rs` is the old file **byte-identical** (SHA-256
`f277f8f5e6f623873169166ddfd75267cfd5e1534be90fbad24d49aa2354722b`); its 29 tests were
green **before** any glue was written, and are still green.

### File map

| Retired | Flat SDK package |
|---|---|
| `mixins/gtceu/runtime.rs` | `src/runtime.rs` (byte-identical) |
| `mixins/gtceu/support.rs` | `src/lib.rs` (the game glue; no separate support module) |
| `mixins/gtceu/<hook>.rs` + `horizon-mixin.toml` `[[injection]]` | methods of the one `impl Hooks` / `impl BlockPart` / `impl BlockEntityPart` |
| `horizon-native.json` (`game`/`horizon`/`mixins`, schema 1) | `horizon-mod.toml` `[native]` (`api = "0.2"`, exact 40-hex commits) |
| `mixins/gtceu/data/gtceu-content.hmod` + `embedded_content.rs` (`content_root`) | `assets/gtceu/` and `data/` at the package root; **no embedding, no `content_root`** |
| `tools/package.py` / `tools/package.sh` | `cargo horizon-mod build` (the package lands in `target/horizon-mod/`) |
| `compatibility.json`, `rust-toolchain.toml` | dropped: `[native]` is the pin, the launcher selects the toolchain (`1.99.1`) |
| `gtceu.hnmod` (62,890 B) | `gtceu.hmod` (84,804 B, 67 entries, sha256 `6c0b06f3…9778`) |

### Helper → hook / host table

Every retired helper mapped to what the SDK calls now. `kept` means the behaviour is
carried; `gap` means the pin's SDK surface cannot express it as the old bundle did.

| Old helper | Old hook | New place | Verdict |
|---|---|---|---|
| `on_block_entity` | `block_entity` v1 | `register`: `r.block_entity_type(<name>).blocks(&[<block>]).build()` + `r.block_entity_part(&kind, MachinePart)`; the declared type starts with the empty compound (the old helper's `Compound::new()`) | kept |
| `on_block_entity_ticks` | `block_entity_ticks` v1 | `BlockEntityPart::block_entity_ticks` sets `event.ticks = true` | kept |
| `on_block_entity_container` | `block_entity_container` v1 | `r.block_container(&block_key, ModContainer {…})` — boiler 1 fuel slot, macerator input 0 / output 1 | kept |
| `on_block_entity_fluids` | `block_entity_fluids` v1 | `r.block_fluids(&block_key, ModFluidTanks {…})` — same two tanks, same `fluids` NBT list, `IO.IN`/`IO.OUT` as `inputs`/`outputs` | kept |
| `on_block_entity_energy` | `block_entity_energy` v1/142 | `r.block_energy(&block_key, ModEnergyBuffer {…})` — capacity 2,048, one 32 EU amp, same `energy` NBT key | kept |
| `on_tick` | `block_entity_tick` v1/17 | `BlockEntityPart::block_entity_tick(host, event)`; reads `event.entity.nbt`/`.items`, calls `runtime`, writes back | kept |
| `on_level_tick_post` | `level_tick_post` v1 | `Hooks::level_tick_post(host, event)`; the queue keys on `level.dimension_id()` and moves steam/EU by `merge_data` | kept, transfer rewritten (see gap 2) |
| `on_place_block` | `place_block` v1/14 | `BlockPart::state_for_placement` from `context.yaw`, `Direction::fromYRot(yaw).getOpposite()` | kept (the vanilla moment, not a post-place patch) |
| `on_right_click_block` | `right_click_block` v1/21 | `Hooks::right_click_block`; `event.click.stack` replaces `game.held()`; `ItemPlace::{BlockEntity, PlayerHand}` in one transaction replaces `native_give/take_items`; `*event.cancellation_result = SuccessServer` + `Flow::Cancel` replaces `canceled = true` | kept |
| `on_register_commands` | `register_commands` v1/8 | `Hooks::register_commands` pushes three typed `Command`s (`<pos:block_pos>`, `<amount:integer>`, `[tag:word]`) | kept (typed parser) |
| `on_perform_command` | `perform_command` v1/8 | `Hooks::run_mod_command` reads `CommandInvocation.literals`/`argument(name)`; `host.commands().feedback` replaces `native_feedback` | kept (typed parser) |
| `embedded_content` | `content_root` (raw target) | none: the package root **is** the content root | dropped by the format |
| `switch_status` | `native_set_block_property` | `host.set_block_property(pos, "recipe_logic_status", …)` | kept |
| `explode` | `native_set_block` + `native_explode` | `level.set_block(air)` + `level.explode(host, None, …, 2.0, ExplosionInteraction::Block, ExplosionSettings::default())` | kept |
| `fuel_burn_time` | `res.providers().burn_time` | `host.item_burn_time(item)` (`cooking_fuel` component) | kept |
| `consume_fuel` remainder | `items().get(...).remainder` | `host.item_crafting_remainder(stack)` | kept |
| `max_stack` | `items().get(...).max_stack` | `host.max_stack_size(item)` | kept |
| `insert`, `take_output` | `native_take_items` / `native_give_items` | `ItemPlace::PlayerHand::extract` / `PlayerRef::give_stack` (one transaction each) | kept |
| `mark_modified` | `world.modified.insert` | the tick's `DerefMut` write moves the entity revision and the engine applies the payload | replaced by design |
| `acting_uuid` / `game.held` | `native_acting_player` / `held` | `event.click.player` (global hook) and `CommandSource::Player` (command) | kept |

Host calls used: `Hooks::register`, `Hooks::register_commands`,
`Hooks::run_mod_command`, `Hooks::right_click_block`, `Hooks::level_tick_post`;
`BlockPart::state_for_placement`; `BlockEntityPart::block_entity_ticks` /
`block_entity_tick`; `host.block_entity`, `BlockEntityRef::{data, merge_data,
item_slot}`, `host.block_state_id`, `host.set_block_property`, `level.{block,
block_property, set_block, explode, capability}`, `host.item_burn_time`,
`host.item_crafting_remainder`, `host.max_stack_size`, `host.item_key`,
`host.commands().feedback`, `PlayerRef::{action_bar, give_stack, is_creative}`,
`ItemPlace::{insert, extract}`, `host.transaction`.

### Manifest mapping

| `horizon-mixin.toml` | `horizon-mod.toml` |
|---|---|
| `[mod] id = "gtceu"`, `version`, `priority = 100` | `id`, `version = "0.2.0"` (`priority` has no SDK equivalent) |
| `[compatibility] horizon_revision` | `[native] horizon` (exact 40-hex) and `mixins` |
| `[[module]] runtime` | `src/runtime.rs` (`pub mod runtime`) |
| `[[module]] gtceu_state` (support) | `src/lib.rs` |
| `[[injection]]` × 12 | the `Hooks`/Part methods above |
| — | `api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, `[native] game = "26.3"` |

### Build and check

```
cargo horizon-mod build                  # target/horizon-mod/gtceu.hmod (copy beside the sources)
cargo horizon-mod check gtceu.hmod       # format + manifest + sha256, exit 0
cargo horizon-mod fits gtceu.hmod        # "0b14f8a  made for"
cargo test                               # 29 runtime tests, exit 0
cargo clippy --all-targets -- -D warnings# exit 0, 0 warnings
```

### Resubmission changelog

> Supersedes #927, closed because Horizon retired `.hnmod` (#17992). Changes: flat SDK
> package with `api = "0.2"` and `[native]` pinned to `0b14f8a`; hooks rewritten as
> `impl mod_api::Hooks` methods against typed hosts/events (12 hooks mapped, 0 recorded as
> gaps); `runtime.rs` and its tests unchanged.

The four non-hook gaps the migration records are the missing `0b14f8a` in-game run, the
name-only steam/distilled-water transfer, custom-dimension clicks, and the `in_place`
level derivation (below).

### Traps

- **The packer refuses every retired page in the port tree**: a surviving `mixins/` made
  `cargo horizon-mod build` answer `error: unexpected package path:
  mixins/gtceu/runtime.rs`. Move `mixins/`, `content/` and the `.hnmod` out before the
  first build; the flat package has no place for them.
- **`ModFluidTanks` is `#[non_exhaustive]`**: `Default::default()` + field writes, not a
  struct literal (the other two capability records accept literals).
- **A Part is registered per block entity type**, and `block_entity_tick` is dispatched
  by the **type** id (here the same as the block id, because the type is named after the
  block). `state_for_placement` is dispatched by the block state.
- **`build-slot.sh run` starts in the campaign root** and tries to forward to the remote
  box; for this port path use `BUILD_LOCAL=1` and pass `--manifest-path external/gtceu/Cargo.toml`
  (or `cd external/gtceu` inside the leased command).
- **The build output is not the deliverable path**: `cargo horizon-mod build` writes
  `target/horizon-mod/<id>.hmod`; copy it to the port root.
- **`cargo test`/`check` need `.horizon/sdk/`**: any `cargo horizon-mod` command fetches
  it (749 surface items at `0b14f8a`); it is git-ignored and never packed.
- The manifest's `license`/`homepage` are packed as written; after editing it, rebuild
  and confirm with `unzip -p gtceu.hmod horizon-mod.toml` (a package built before the edit
  does not carry it).
- The two old `native_move_*` helpers have **no SDK method with that name**: the SDK moves
  resources through capability handlers (`FLUIDS`/`ENERGY`, `move_resources`/`move_energy`).
  This port moves its two tanks and its buffer directly (next gap).

### Gaps from the migration

1. **No in-game re-measurement at this pin.** There is no game binary or shared binary
   built at `0b14f8a` and no `horizon-launcher` on this machine, so the old
   `tools/e2e.sh` (which drives a `1d63e0a` `.hnmod`) cannot run. The evidence is the
   byte-identical runtime's 29 tests (the dry-spell explosion and the turbine's EU
   stall are among them), `cargo check/clippy`, `cargo horizon-mod check` and `fits`.
   Re-run the chain in game once a `0b14f8a` build exists; the assertions to repeat are
   the old VALIDATION phases.
2. **Steam and distilled water are name-only fluids.** The content registers blocks and
   items, not fluids, so `gtceu:steam` has no `FluidKey` to hand `move_resources`. The
   boiler→turbine move therefore rewrites the two `fluids` lists directly (the same
   arithmetic as the pure `move_steam`/`move_energy`, which the runtime tests cover),
   instead of going through the engine's `FLUIDS` handler. Water (a vanilla fluid) and
   the tanks themselves are still visible to other mods through the declared
   `block_fluids`. A registered-fluid declaration is the faithful fix.
3. **EU transfer is the same direct write** for the same reason; `ENERGY` is declared and
   other mods can read/drain the buffer, but the port's own push does not call
   `move_energy`.
4. **Custom dimensions are not mapped** by the click path: `LevelDimension::Custom` has
   no stable name to hand `host.level`; right clicks on machines in a runtime level fall
   through. The command path does not have this limit (the invocation carries a
   `DimensionKey`).
5. **The tick derives its level with `LevelRef::in_place`** among `host.levels()`; if a
   tick ever fired while no level is in place, the level-dependent writes (status,
   explosion, push) are skipped while the machine's own state still ticks. Documented,
   not observed.
6. The old `.hnmod` and its `mixins/`/`content/` trees are no longer part of the port
   (they were moved outside the package tree so the flat packer accepts it; the content
   itself is carried in `assets/` and `data/`, and the retired bundle's evidence stays in
   `ports/_shared/evidence/gtceu/e2e*.log` and `VALIDATION.md`).

## Vein-only worldgen: what actually places the scatter (2026-12-14)

The ask was "ores only spawn in GTM veins". This engine places copper and iron
through **two** mechanisms, and a material-rule override only answers to one:

1. **Biome feature descriptions** — the dominant half. 56 of the 67 prepared
   biomes list `minecraft:ore_iron_upper/middle/small` among their features (55
   list `minecraft:ore_copper`, one lists `ore_copper_large`); those placed
   features (the `minecraft:ore_*` disk types in `features.json`) place the stone
   *and* deepslate ores. No rule override touches them.
2. **Material rules** — `rules.json`'s `minecraft:overworld`, `minecraft:
   overworld_caves` and `minecraft:overworld_floating_islands` sequences each
   reference `minecraft:overworld/{copper,iron}_ore_vein` (`minecraft:ore_vein`
   type, with granite/tuff filler halos). Overriding those three files removes
   this half only — visible offline as the halos vanishing while the ore counts
   stayed put.

The world datapack (`saves/<world>/datapacks/gtceu-vein-only-ores/`) carries the
three rule overrides; what actually kills the scatter is the second biome
modifier in `src/worldgen.rs`: `RemoveFeatures` over the five placed-feature ids
with **no `steps`** — the serializer leaves the key out and the engine reads a
missing key as every step (`mod_content_biomes.rs`'s `(0..STEPS.len())`). Both
modifiers ride the same declaration channel as the veins' `AddFeatures`, which
the veins themselves proved live.

Lessons from the hunt, for whoever reaches for a datapack next:

- The packer's namespace fence refuses a mod's `data/minecraft/worldgen/**`
  outright ("declared shared resource paths" don't cover it), so vanilla-side
  worldgen edits can only live in a world datapack.
- `/reload` rebuilds tables but **not** the streaming terrain: only new chunks —
  after a full restart — ever show generator changes. Chunks generated before a
  change keep their old contents forever; several "the override failed" readings
  were stale chunks from earlier sessions (region-file mtimes tell them apart).
- `find-block`'s radius is a sphere around the player: stand at y −20 or the
  deepslate zones fall outside it entirely.
- The offline proof harness is in-tree: `cargo build -p sunrise-world --example
  world_probe`, then `world_probe chunk_dump <resources> <seed> overworld
  <x0,z0,x1,z1>` (chunk coordinates) with `SUNRISE_DATAPACKS=<world datapacks
  folder>`. Its dump lines carry numeric state ids — map them through
  `facts.json`'s `states[i][0]`, not the names.
- A running engine's version dir is rebuilt when the installed smod differs;
  source edits alone silently reuse the stale install. The ctl path changes with
  the version dir (`native-814d486-<hash>`).

## Verification

Skills: superpowers/using-superpowers,brainstorming,writing-plans,test-driven-development,systematic-debugging,verification-before-completion; BeautifulRust/rust-best-practices,rust-port

- `cargo fmt --check` clean; `cargo clippy --all-targets -- -D warnings` exit 0, **0
  warnings**; `cargo test` **29 passed, 0 failed** (the pure runtime, byte-identical to
  the retired bundle). Logs: `ports/_shared/evidence/gtceu/sdk-{runtime-test,clippy}.log`.
- `cargo horizon-mod build` → `target/horizon-mod/gtceu.hmod`, then copied to
  [`gtceu.hmod`](gtceu.hmod): **84,804 B, 67 entries, SHA-256
  `6c0b06f360d564069a6dbe2696425d06bce604ef4fe7803949487a84fffe9778`**, reproducible
  (two builds, same bytes); `LICENSE`, `LICENSE-GPL-3.0` and `LICENSE-NOTICE.md` are
  inside the archive.
- `cargo horizon-mod check gtceu.hmod` → `gtceu 0.2.0 (native-mod, format
  native-1/0b14f8a…/e59da90…, for 26.3)`, 84,501 bytes, the SHA-256 above, **exit 0**;
  `cargo horizon-mod fits gtceu.hmod` → `0b14f8a  made for`, **exit 0**. Log:
  `ports/_shared/evidence/gtceu/sdk-package-check.log`; entry list and hash in
  `sdk-package.txt`.
- In-game chain: **not re-run at this pin** — no game or shared binary built at
  `0b14f8a` exists here and `horizon-launcher` is not installed; the earlier e2e evidence
  (`e2e.log`, `e2e-selftest.log`, `e2e-embedded.log`) belongs to the retired `.hnmod` at
  `1d63e0a` and is kept as the behaviour contract the migration must preserve.
- The obsolete `.hnmod`/content build commands (`tools/package.py`, `tools/horizon.py`,
  `tools/e2e.sh`, `tools/assemble_content.py`) are retained unedited in `tools/` for the
  record; they describe the retired format and are not the SDK build.
