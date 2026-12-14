# gtceu — the content half

The mod ships **one flat SDK package** (`gtceu.hmod`, `api = "0.2"`): the code is
`src/`, and the content is `assets/gtceu/` and `data/` at the package root — no embedded
content archive and no `content_root` injection (the retired `.hnmod` used both).

## What the content declares

| Namespace:name | Kind | Template / shape |
|---|---|---|
| `gtceu:lp_steam_solid_boiler` | block + item | `minecraft:stone`, hardness 3, blast resistance 6, iron-block sounds; states `facing` (north/east/south/west) and `recipe_logic_status` (idle/working) |
| `gtceu:lv_steam_turbine` | block + item | the same, with the turbine's own model |
| `gtceu:lv_macerator` | block + item | the same, with the macerator's own model |
| `gtceu:iron_ore` | block + item | `minecraft:stone`, hardness 3, drops itself, in `minecraft:mineable/pickaxe`, `c:ores` and `c:ores/iron` |
| `gtceu:deepslate_{copper,chalcopyrite,pyrite,iron}_ore`, `gtceu:{tin,cassiterite}_ore` | block + item | the ore-vein increment's six: deepslate template hardness 4.5/resistance 3 with deepslate sounds, stone template 3/3, all pickaxe-mineable, correct-tool-for-drops, dropping themselves, in `c:ores` and their material's subtag |
| `gtceu:crushed_{copper,chalcopyrite,pyrite,tin,cassiterite}_ore` | item | `minecraft:gunpowder` stack shape, the dull material set's crushed mask baked per material (GTM's colours) |
| `gtceu:crushed_iron_ore` | item | `minecraft:gunpowder` stack shape, the dull material set's three layers |

Tags: `minecraft:tags/block/mineable/pickaxe` (the four blocks), `c:tags/block/ores` (the
family) and `c:tags/block/ores/iron` (`gtceu:iron_ore` and `minecraft:iron_ore` — what GT's
own `c:ores/iron` holds).

## Files

| Tree | Files |
|---|---|
| `assets/gtceu/blockstates/` | 21 (`iron_ore` + the ore-vein increment's six, the twelve machines, the two bronze fluid pipes) |
| `assets/gtceu/models/block/` | 45 (idle + active for the twelve machines in `machine/`, 7 ore models, the two pipes' core + six arm models each in `pipe/`) |
| `assets/gtceu/models/item/` | 84 (32 tools + 6 tool ingredients + 16 material/component forms + 3 hulls + the 11 machine models + the 2 ore forms + the dependency tree's 2 baked bolt forms + the vein increment's 6 ore block items and 5 crushed-ore items; the two pipe item forms are among the component forms, baked by the steam increment) |
| `assets/gtceu/items/` | 84 (26.3 item definitions, one per item) |
| `assets/gtceu/textures/` | 185 PNGs (23 carried from the jar + 9 component bakes + 103 tool textures + the dust/ingot/mortar bakes, the machine overlays, the alloy smelter increment's 4 carried jar textures, the five-machine increment's 18 — ten front overlays, the extractor's and compressor's four top overlays and the four side overlays the face increment added, with the jar's animation data for the ones the jar animates — the pipe increment's baked `block/pipe/bronze_pipe_side.png`, the dependency tree's 2 baked bolt masks, and the vein increment's 5 crushed-ore bakes; see [`SOURCE.md`](SOURCE.md)) |
| `assets/gtceu/lang/` | 1 (`en_us.json`, 92 entries) |
| `data/gtceu/sunrise/block/` | 21 |
| `data/gtceu/sunrise/item/` | 63 (7 ores + 11 crafting components + 32 tools + 7 tool ingredients + 2 bolts + 7 alloy items; the two pipe item declarations are gone — the blocks' `"item": true` generates them) |
| `data/gtceu/sunrise/menu/` | 3 (the machine menu types: `machine_{1,2,3}`, slots 1/2/3 with 3 data slots each) |
| `data/gtceu/loot_table/blocks/` | 21 (26.3 `"condition"` shape) |
| `data/gtceu/recipe/` | 75 (the 12 machine recipes below + 32 tool recipes + 6 alloy recipes + the 2 pipe recipes + the dependency tree's 12: plates, rods, bolts and screws in both metals, the copper/tin dust smeltings and the two hulls + the vein increment's 11: six `smelt_<ore>_to_ingot` and five `smelt_crushed_<mat>_ore_to_ingot`) |
| `data/gtceu/tags/item/crafting_tools/` | 6 (`file`, `hammer`, `screwdriver`, `mortar`, `wrench`, `saw`) |
| `data/gtceu/tags/item/pistons.json` | 1 (the `#gtceu:pistons` tag GT's steam-machine recipes use) |
| `data/gtceu/worldgen/` | 4 (the two configured features naming the mod's native vein feature types, and their placed features) |
| `data/minecraft/tags/block/mineable/` | 1 |
| `data/c/tags/block/` | 7 (`ores` collecting one subtag per material: iron, copper, tin, chalcopyrite, pyrite, cassiterite) |
| `sunrise-mod.toml` | the manifest (`api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, `[native]` pin) |

`tools/assemble_content.py` wrote the machine/ore content (it targeted the retired
`content/` folder; the files now live at the package root) and copies the 23 carried
files; `python3 tools/assemble_content.py --check` fails if the tree is not what the
jar gives. `tools/assemble_tools.py` wrote the tool progression,
`tools/assemble_alloy.py` the bronze alloying increment, `tools/assemble_steam.py`
the steam-tier increment, `tools/assemble_steam_alloy.py` the steam alloy smelter,
`tools/assemble_steam_machines.py` the five simple steam machines,
`tools/assemble_parts.py` the dependency tree, `tools/assemble_ores.py` the ore-vein
increment's content and `tools/assemble_pipes.py` the bronze fluid pipes (all re-runnable).

## Crafting recipes

The eleven machines carry their faithful GregTech CEu Modern 7.0.2 crafting recipes
(`data/gtceu/recipe/`, vanilla `crafting_shaped`), transcribed from
`MetaTileEntityLoader`/`ComponentRecipes`/`GTCraftingComponents` of
`GregTechCEu/GregTech-Modern` at tag `v7.0.2-1.21.1`:

| Recipe | Pattern | Ingredients |
|---|---|---|
| `lp_steam_solid_boiler` (`steam_boiler_coal_bronze`) | `PPP / P·P / BFB` | 5× `bronze_plate`, 2× `minecraft:bricks`, 1× `minecraft:furnace` |
| `lv_steam_turbine` (`steam_turbine_lv`) | `PCP / RMR / EWE` | 2× `bronze_pipe_normal_fluid`, 1× `basic_electronic_circuit`, 2× `tin_rotor`, 1× `lv_machine_hull`, 2× `lv_electric_motor`, 1× `tin_cable_gt_single` |
| `lv_macerator` (macerator, LV tier) | `PEG / WWM / CCW` | 1× `lv_electric_piston`, 1× `lv_electric_motor`, 1× `minecraft:diamond`, 3× `tin_cable_gt_single`, 1× `lv_machine_hull`, 2× `basic_electronic_circuit` |
| `lv_mixer` (mixer, LV tier) | `GRG / GEG / CMC` | 4× `minecraft:glass`, 1× `tin_rotor`, 1× `lv_electric_motor`, 2× `basic_electronic_circuit`, 1× `lv_machine_hull` |
| `lp_steam_macerator` (`steam_macerator_bronze`) | `DXD / XMX / PXP` | 2× `minecraft:diamond`, 4× `bronze_pipe_small_fluid`, 1× piston (tag), 1× `bronze_hull` |
| `lp_steam_alloy_smelter` (`steam_alloy_smelter_bronze`) | `XXX / FMF / XXX` | 6× `bronze_pipe_small_fluid`, 2× `minecraft:furnace`, 1× `bricked_bronze_hull` |
| `lp_steam_extractor` (`steam_extractor_bronze`) | `XXX / PMG / XXX` | 6× `bronze_pipe_small_fluid`, 1× piston (tag), 1× `bronze_hull`, 1× `minecraft:glass` |
| `lp_steam_compressor` (`steam_compressor_bronze`) | `XXX / PMP / XXX` | 6× `bronze_pipe_small_fluid`, 2× piston (tag), 1× `bronze_hull` |
| `lp_steam_forge_hammer` (`steam_forge_hammer_bronze`) | `XPX / XMX / XAX` | 6× `bronze_pipe_small_fluid`, 1× piston (tag), 1× `bronze_hull`, 1× `minecraft:anvil` |
| `lp_steam_furnace` (`steam_furnace_bronze`) | `XXX / XMX / XFX` | 8× `bronze_pipe_small_fluid`, 1× `bricked_bronze_hull`, 1× `minecraft:furnace` |
| `lp_steam_rock_crusher` (`steam_rock_crusher_bronze`) | `PXP / XMX / DXD` | 2× piston (tag), 4× `bronze_pipe_small_fluid`, 1× `bronze_hull`, 2× `minecraft:diamond` |

Fidelity notes:

- The macerator's `G` is GT's `GRINDER` crafting component, which at the LV tier **is a
  diamond** (`GTCraftingComponents`: `GRINDER = of("grinder", gem, Diamond)` for ULV–MV).
- GT writes the circuit ingredient as the `gtceu:circuits/lv` **tag** (basic electronic
  circuit, basic integrated circuit, microchip processor). The port names the canonical
  member `gtceu:basic_electronic_circuit` directly; the other two are not carried.
- The eight component items (`bronze_plate` … `basic_electronic_circuit`) are declared
  with their real GregTech ids and inert vanilla templates. The dependency-tree
  increment gave seven of the tree's nodes survival routes — plates (hammer-shaped
  recipe and the steam forge hammer's table), rods, bolts and screws (the crafted
  parts chains), the copper and tin ingots (dust smeltings) and both hulls (the
  shaped bronze-plate recipes) — so every tool, the steam machines and the pipes are
  craftable in survival once the metals are seeded. Still creative-only, each behind
  a machine or world this slice does not carry: the LV electric motor, piston and
  machine hull (assembler-only recipes, the piston's want steel), the basic electronic
  circuit (the circuit assembler's board/resistor chain), the tin rotor (its shaped
  recipe wants a ring, and rings are extruder-only) and the tin cable (its shaped
  recipe wants a tin plate, which the item registry does not declare). The first
  copper and tin itself needs an ore — worldgen is the missing increment; until it
  lands those two metals are seeded in creative. Notes: VALIDATION §28.
- Item models carry real GregTech textures from the 7.0.2 jar: the plate/rotor masks
  pre-tinted with GT's own bronze/tin colours, the motor/piston/circuit textures
  verbatim, the hull as an LV-casing cube. The runtime material-tint system itself is
  not carried — the tint is baked in; see [`SOURCE.md`](SOURCE.md).
- No recipe-unlock advancements ship, so the recipes are visible in the recipe book
  without playing through unlocks.

## The hand-tool progression

32 tools — the 16 `GTToolType` hand tools (file, hammer, sword, pickaxe, shovel, axe,
hoe, scythe, mining hammer, spade, saw, wrench, knife, butchery knife, screwdriver,
wire cutter) in **bronze and iron** — plus the 9 ingredient items their recipes need
(`bronze_/iron_{ingot,rod,screw}`, `iron_plate`, and the dependency tree's
`bronze_/iron_bolt`). Everything is transcribed from the
7.0.2 jar, never invented; the provenance (recipe source, durability formula, template
mapping, tint baking) is in [`SOURCE.md`](SOURCE.md).

- **Recipes** (`data/gtceu/recipe/<type>_<material>.json`, 32 of them):
  `ToolRecipeHandler.processTool` character for character, e.g. file
  `" P "/" P "/" S "`, hammer `"II "/"IIS"/"II "`, pickaxe `"PII"/"fSh"/" S "`,
  wrench `"PhP"/" P "/" P "`, wire cutter `"PfP"/"hPd"/"STS"`.
- **The progression is real**: the lowercase `f`/`h`/`d` recipe symbols are GT's
  tool-class tags, and this port defines `gtceu:crafting_tools/{file,hammer,screwdriver}`
  over its own tools (`data/gtceu/tags/item/crafting_tools/`). File and hammer come
  first; everything else is crafted with a file and a hammer in the grid (wire cutters
  also want a screwdriver). Tag ingredients matched and were consumed with vanilla
  crafting semantics — verified in game (ingot 10→8, plate/stick/file/hammer counts
  exact).
- **Durability**: `material durability × definition multiplier − 1` — bronze 192→191,
  iron 256→255; the 3× types (mining hammer, spade, scythe) → bronze 575, iron 767.
  Verified in game for all 16 bronze types.
- **Templates**: attack damage and behaviour come from vanilla templates (the gap:
  GT's own per-tool attack damage is not carried). The nugget-template tools
  (wrench, file, screwdriver, wire cutter) carry `max_stack_size: 1` and both damage
  components.
- **Tints are baked per material**: GT tints its tool layers at render time; a 26.3
  item model cannot name a runtime tint source, so each material's model names its own
  baked copies of the grayscale head/overlay masks (`hammer_bronze.png` vs
  `hammer_iron.png`; the pre-coloured wooden handle travels verbatim). Verified in
  game: the bronze hammer icon reads warm (R−B ≈ +33) beside the iron hammer's
  neutral (≈ +4), and no shot carries a missing-texture pixel.
- **Runtime behaviours** (in `src/lib.rs`): the **wrench** rotates the machine's
  `facing` on right-click (north→east→south→west; verified, persisted across restart).
  The **hammer** toggles a persistent `active` int flag in the machine's NBT — GT's
  `setActive` — which the boiler/turbine/macerator ticks read to idle themselves
  (`recipe_logic_status` drops to `idle`, burn counters freeze). Verified in game:
  halt froze the boiler's burn counter, resume restored ticking, halting a running
  turbine flipped `working`→`idle`, and the flag survived quit → rejoin.

## The bronze alloying increment

The first material-processing chain, by `tools/assemble_alloy.py`: bronze from copper and
tin. Adds seven items (`copper_/tin_{ingot,dust}`, `bronze_dust`, `bronze_/iron_mortar`)
and the `lv_mixer` machine. The mortar is GT's own tool (the 17th `GTToolType`), placed
under a `gtceu:crafting_tools/mortar` tag. The chain, verified end-to-end in game:

- **Grind** (`grind_copper`, `grind_tin`): a `"X"/"m"` shaped recipe in the 2×2 grid —
  one ingot over one mortar (the tag) gives one dust. The tag ingredient matched the
  bronze mortar in game.
- **Mix** (`lv_mixer`): 3 copper dust + 1 tin dust → 4 bronze dust over 400 ticks at
  7 EU/t (`VA[ULV]`), driven by turbine-transferred EU. The recipe matched and completed
  in game.
- **Hand-mix** (`craft_dust_bronze`): a shapeless `minecraft:crafting_shapeless` recipe —
  3 copper dust + 1 tin dust → 3 bronze dust, no machine; the survival bootstrap.
  Verified in game: the 2×2 grid yielded 3 bronze dust in the result slot.
- **Smelt** (`smelt_bronze_dust_to_ingot`): a vanilla `minecraft:smelting` recipe,
  dust → ingot, 200 ticks, 0 XP.

Fidelity notes: GTM registers its recipes in Java (the `v7.0.2-1.21.1` tree carries zero
recipe JSONs), so the exact grind/alloy numbers were re-extracted from a sparse clone of
the tag (`MixerRecipes`, `MaterialRecipeHandler`, `MachineRecipeLoader`,
`VanillaRecipeHelper`) and confirmed in game. The grind's mortar consumption is closed:
`VanillaRecipeHelper` defines tool symbols as ordinary ingredients, so vanilla
shaped-craft semantics consume the mortar, as observed. GTM's alloy smelter also alloys
bronze (200 ticks, 16 EU/t) but that machine is not carried; and 7.0.2 has no *steam*
alloy smelter (the wiki's Steam/Bronze page predates it).

## The machine UIs increment

The ten slot-bearing machines each open a screen on an empty-hand right click, over
the engine's default 176×166 panel. Three menu types, one per container slot count —
`data/gtceu/sunrise/menu/machine_{1,2,3}.json`, each `{"slots": N, "data_slots": 3}`:
`machine_1` for the boiler's one fuel slot, `machine_2` for the one-in/one-out
machines (the macerator, the steam macerator and the five simple steam machines),
`machine_3` for the two-in machines (the mixer and the steam alloy smelter). The
turbine holds no items and declares no menu; its empty-hand click keeps the
`/gtceu status` line on the action bar (GTM's own turbine screen shows only tanks,
which the line carries).

The layout is the port's own, GT-shaped: the boiler's three gauges sit at GT's
`SteamBoilerMachine.createUI` positions (steam x=70, water x=83, temperature x=96,
each 10×54 at y=26, filled down-to-up, the temperature reading grey-to-orange like
GT's heat bar); the workable machines put input left, output right, a progress bar
between and the tank gauge on the right. GTM's own GUI widget sprites
(`gui/...` textures) are not carried, so the gauges and the bar are plain fills — a
gap, stated in [`notes.md`](notes.md).

The live numbers ride the menu's three data slots, declared above: the machine's
tick writes `[progress, duration, tank-or-buffer]` — or the boiler's
`[water, steam, temperature]` — two ways. The entity's own data slots are the
open-time snapshot (the engine sizes a menu's client copy from them when the screen
opens), and every tick's values are also published to each viewer's open menu
(`MenuRef::set_data_slot`), the engine's live channel — writing the entity's slots
issues no notification, and a block-state change silently empties the client's copy,
so the live push is what keeps a running machine's bar and gauge moving. The bar
divides by the *running recipe's* duration where recipes vary — the five simple
steam machines run 400 to 800 ticks — as the status line reads it.

Verified in game on the final build: the forge hammer's bar completed one 400-tick
operation in exactly 20 s (the first cut divided by the 800-tick maximum and ran at
half speed — found and fixed here), the boiler's steam gauge read full against a
full tank, the alloy smelter's two input icons and full steam gauge matched
`/gtceu status`, and the turbine's click kept the action-bar line.

## The bronze fluid pipes increment

The two bronze fluid pipes as placeable, flowing blocks, by `tools/assemble_pipes.py`:
`gtceu:bronze_pipe_small_fluid` and `gtceu:bronze_pipe_normal_fluid`. GTM registers a
pipe block per material and size (`GTMaterialBlocks.registerFluidPipeBlock`,
`"%s_%s_fluid_pipe"`); this port does not carry the material system, and its machine
recipes already consume these two ids as ingredient names (GTM's `pipeSmallFluid` /
`pipeNormalFluid` tag-prefix items), so the port makes the two ids the pipe blocks
themselves — one id per pipe, item and block merged — and records the merge as a
deviation. The data-side item declarations go away; the blocks' `"item": true`
generates the items, whose models and textures the steam increment already baked.

The numbers are GTM's, from `FluidPipeBlockEntity`: bronze's base throughput of
20 mB/t times the size multiplier (SMALL ×2 → 40, NORMAL ×6 → 120), a tank of
`throughput × 20` (800 / 2400 mB), and an export pass every `FREQUENCY = 5` ticks.
A pass gives out at most **half** the tank's capacity, split by each candidate's
room in proportion, with GTM's min-1 rule (a zero share still tries one millibucket)
and the face the pipe last received from skipped, then reset — `distributeFluid` and
the wiki both confirm the shape. The port carries the algorithm as a pure function
(`pipe_distribution` in `src/runtime.rs`, seven tests over it) and the glue in
`src/lib.rs`: a `PipePart` queues each pipe's pass every tick, deferred through the
`Push` queue to `level_tick_post` so it runs after every machine's tick (the proven
`push_steam` pattern); candidates are the adjacent pipes (their own tanks, the same
fluid or none) and the machines whose input is steam, and the boiler's own steam tank
is never a distribution target, so a pipe never feeds one back. A pipe target records
`pipe_received` as the opposite face, so a line of pipes does not slosh its contents
back; a fresh pipe's missing key reads `-1` ("no face"), not `read_int`'s `0` (the
Down face), which would make a pipe whose only candidate is Down skip it forever.
`/gtceu status` reads a pipe as `fluid`, `amount`/capacity and `received`.

The recipes are GTM's own vanilla fallbacks from `PipeRecipeHandler` (the extruder
routes need the shape extruders this port does not carry): the small pipe is
`"wXh"` — wrench, `bronze_plate`, hammer — and the normal `"XXX" / "w h"`; the tool
symbols are GTM's `GTToolType` tags, so the increment adds the `#gtceu:crafting_tools/
wrench` tag beside the port's hammer tag. The model is a vanilla multipart blockstate:
an always-present core cube plus one arm model per joined side, drawn by the engine's
six connection properties; the small pipe's arms are GT's 0.375 thickness (blocks 5..11),
the normal's 0.5 (4..12); the texture is the jar's grey `block/pipe/pipe_side.png` with
GT's light bronze `0xffc370` read as RGB multiplied in (`src * c >> 8`) — and both
tiers' item sprites come from the same bake, so the pipes' colours cannot drift apart. No model face carries `cullface`:
a pipe face never disappears because a neighbour block stands against it. The connections
themselves are the engine's `connects_to: "#gtceu:fluid_pipes"` on the
`minecraft:chorus_plant` template with `thickness` and `properties.occludes: false`
(see the fix increment below). GT's shutters and covers, the hazards and the multi-pipes
are gaps, listed in [`notes.md`](notes.md).

Verified in game on the full chain — boiler → small pipe → small pipe → forge hammer:
the hammer's steam tank climbed 0 → 4012 → ~7400 mB while both pipes ran empty
(`fluid=none amount=0`), the boiler's water drained (7664 → 7639) with its own steam
tank staying 0 (pushed straight on), and feeding the hammer four hay bales processed
all four into 36 wheat off the pipe-delivered steam. A fresh pipe placed away from
the line read `received=-1` before any flow reached it (the missing-key default), and
the line kept flowing on the fixed build.

## The connection and water-input fix increment (2026-12-11)

Two player-reported faults, fixed in place:

- **The pipes' connections.** The first cut drew an always-armed cross and culled
  whatever stood around it, so a lone pipe looked attached to all six sides and made its
  neighbours' faces transparent. The pipes now carry the engine's own connection system:
  the `minecraft:chorus_plant` template with `connects_to: "#gtceu:fluid_pipes"` (the new
  block tag holding both pipe ids), a top-level `thickness` (small 6, normal 8 — the
  engine's collision and outline) and `properties.occludes: false`, so nothing around a
  pipe is culled. The visuals follow the connections: a vanilla multipart blockstate
  draws the core cube always plus one arm model per joined side (`data/gtceu/tags/block/
  fluid_pipes.json` drives which), each arm a four-sided tube with the joining cap
  omitted so a joined pair meets without a duplicated face. A pipe against a machine or
  the boiler shows no arm there — flow still reaches them (the distribution scan is
  adjacency-based), but the pipe only *joins* pipes, as GT's own connection states do.
- **The boiler's water input.** Upstream's boiler takes water through its `IO.IN` fluid
  handler; a player with a bucket had no way in, and right-clicking with fuel silently
  did nothing while right-clicking with water opened nothing either. Now a right-click
  with a water bucket fills the NBT tank (1000 mB per bucket, cap 16000) and swaps to an
  empty bucket (`ItemPlace::PlayerHand.exchange`, skipped in creative the way the
  handler's insert is), every other non-bucket right-click opens the boiler menu, and
  right-click no longer inserts fuel — fuel goes in the menu's fuel slot, which the tick
  already reads. Pouring water into a *dry, hot* boiler still explodes it, faithfully:
  `SteamBoilerMachine.updateCurrentTemperature` (`api/machine/steam/SteamBoilerMachine.
  java:192-231`) sets `hasNoWater` on each steam step that found the tank dry and calls
  `doExplosion(2.0f)` the moment water returns while it is still at or above 100 °C —
  verified in game by refilling the burned-dry boiler at 9,68,0 and losing it, both the
  boiler and the machines beside it, to the blast.

## The piping logic increment (2026-12-11)

Steam and water now travel the pipe network in both directions, mirroring GTM's
observable behaviour:

- **Water into the pipes, pipes into the boiler.** A water bucket right-clicked on a
  pipe fills its one tank (1000 mB, capped at the pipe's 800 small / 2400 normal) and
  comes back empty, the same swap the boiler's arm uses; a pipe holding another fluid,
  or already full, refuses the bucket. The pipe's export pass now also targets the
  boiler: its water tank is GT's one input (`IO.IN`, water-filtered), and only water
  flows in — a pipe holding steam finds no taker there, as GTM's does not. Verified in
  game: the bucket poured into the pipe at 10,68,0 (800/800 on the status line)
  emptied into the boiler at 9,68,0, whose water tank rose by the pour while steam
  production kept eating water.
- **Steam between machines.** The boiler's post-tick push already targeted adjacent
  pipes and the pipe's five-tick export pass already distributed to adjacent pipes and
  steam machines; what was missing was the source and the water leg. A burning boiler
  (coal in its menu's fuel slot) now heats past 100 °C, produces steam and pushes it
  into the pipe at 9,68,1; the line 8,68,1 / 7,68,1 / 6,68,1 carries it to the LP steam
  macerator at 6,68,0 (258 mB in its tank) and the steam turbine at 7,68,0 (321 mB),
  while the dead-end pipe at 9,68,3 holds 614 mB with `received=2` — the face it
  received from, which its own next pass skips, exactly as GT's `lastReceivedFrom`
  does.

GTM's own water source for pipes is the primitive water pump's output hatch (a
multiblock this slice does not carry), and the wiki's shutters (one-way pipe sides) are
not carried either; the bucket is the port's fluid-container idiom.

## The connection increment (2026-12-11)

A pipe now joins the boiler, the turbine and the eight steam machines, not only
another pipe — GTM's `canAttachTo` attaches a side to a neighbour with a fluid
handler on that face, and the port's handler blocks are exactly those nine:

- the join tag is `data/gtceu/tags/block/pipe_connections.json` (the pipes-only
  `fluid_pipes` is gone), holding the two pipes plus the nine handler blocks, and both
  pipe declarations carry `connects_to: "#gtceu:pipe_connections"`;
- the engine's in-world direction properties did not follow that tag, so the port
  computes the connections itself, the way GTM does, in mod code: every pipe tick
  masks its six neighbour lookups against the join list and writes the disagreeing
  direction properties, which the multipart arms condition on — an electric machine
  beside a pipe joins nothing, as GT's does not.

Verified in game: the pipes beside the boiler, the macerator and the turbine carry
`north=true` beside their pipe joins, the pipe beside the lv macerator carries none,
and the run draws its arms into the machines.

## The pump increment (2026-12-12)

`gtceu:lp_steam_pump` — a pump steam machine that pulls water from the world and
pushes it into a pipe to a boiler. GTM carries no steam pump (its pumps are the
electric `PumpMachine` and the primitive pump multiblock), so this is the port's
own machine grounded in GTM's electric pump: two 16-bucket tanks (steam input,
water output), one pump per eighty-tick cycle spending the block below for a
bucket — GTM drains the source and sets it to air — at 32 mB of steam (GT's 32 EU
at the family's 1 mB/EU), and gives the cache out the face the pump's `facing`
names every tick. The join tag `#gtceu:pipe_connections` gains the pump (its water
tank is GTM's pump handler), and the zero-slot `machine_0` menu gives it a screen
of its two tank gauges and its cycle.

Verified in game: over water with steam, the pump drew (`water=15201/16000`,
`steam=8848/16000`), the block below refilled from the surrounding water, the pipe
on the boiler filled (`fluid=water 800/800`) and the boiler's water tank went
0 → 16000 — the full world → pump → pipe → boiler leg — with the pipe's arms
joining the pump and the boiler.

## The pipe-click increment (2026-12-12)

A pipe now places against another pipe's face, and the bucket no longer fills a pipe:

- **Face placement.** The pipe's right-click arm used to claim every click on a pipe
  before reading the held item, so a pipe in hand was never placed. It now claims only
  an empty-hand click (the status line) and leaves a held item to the engine, which
  places the pipe on the clicked face and writes the connection arms. Verified in game:
  a pipe right-clicked onto the west face of the boiler pipe lands at 8,69,0 and onto
  its up face at 9,70,0, both pipes' arms updating to join.
- **The bucket's exit.** `fill_pipe_water` is removed — the pump is the pipe's water
  source now, and GTM's pipes carry no bucket interaction. A bucket right-clicked on a
  pipe leaves the pipe's tank empty; the water it puts in the *world* is the engine's
  own `BucketItem` behaviour (no `useOn`, emptied by its `Item.use` ray), on a separate
  packet from the block click, so it is the engine's to do and not the pipe's to gate.

## The click-gesture increment (2026-12-13)

The right-click matrix, machines and pipes alike (SOURCE.md carries the reasoning):
sneak + item places the held block against the face; sneak + empty hand shows the
status line, and only that click shows it; un-sneaked + empty hand opens the screen
(a machine without one stays silent); un-sneaked + an item is the plain use — wrench
turns, hand-tool hammer halts, accepted inputs insert, and everything else opens the
screen, the boiler's behaviour extended to every machine. The forge hammer machine's
own block item no longer halts anything: it ends in `_hammer` without being a tool,
and the halt now matches hand-tool hammers with machine blocks excluded.

The pump's water leg answers a reported question: the cache leaves through the face
the pump's `facing` names — put the pipe against the front, and rotate the pump with
a wrench until its front points at the pipe. Water is drawn from the block directly
below.

## The ore-vein increment (2026-12-14)

GTM's datapack-driven ore worldgen, ported far enough to make copper and tin
survival-obtainable — the gate every earlier increment's recipe tree stopped at.
`tools/assemble_ores.py` writes the content; `src/worldgen.rs` carries the generator.

- **The six ore blocks** — `TagPrefix.ORES`' naming (`<prefix><mat>_ore`, deepslate
  ones prefixed): `deepslate_{copper,chalcopyrite,pyrite,iron}_ore` (hardness 4.5,
  deepslate sounds) and the stone `tin_ore`, `cassiterite_ore` (hardness 3). Neither
  variant family is a `doubleDrops` type upstream, so all six process identically.
  The models are GT's composite ore flattened to substrate cube + two dull-mask
  layers, per substrate.
- **The five crushed ores** — `crushed_<mat>_ore` for copper, chalcopyrite, pyrite,
  tin and cassiterite: the jar's only crushed mask (the dull set's) baked per
  material under GT's own colours (`ElementMaterials` copper/tin,
  `FirstDegreeMaterials` chalcopyrite/pyrite/cassiterite).
- **The crushing line** — `OreRecipeHandler`'s numbers, table-driven in
  `src/runtime.rs`: the macerator's `macerate_<mat>_ore_to_crushed_ore` at EUt 2 /
  400 ticks with `oreMultiplier × 2` outputs (cassiterite's `ore(2, 1)` makes it
  four), the forge hammer's `hammer_<mat>_ore_to_crushed_ore` at 10 ticks / EUt 16
  doubled to 20/16 with `oreMultiplier` outputs, and the direct smeltings
  (`smelt_<ore>_to_ingot` at 200t/0.7 xp — cassiterite two tin ingots — and
  `smelt_crushed_<mat>_ore_to_ingot` at the hardcoded 0.5). The engine's own
  worldgen copper and iron ores map onto the same outputs the way
  `minecraft:iron_ore` always has; the engine registers no tin ore.
- **The two veins** — `copper` (deepslate layer, y −40..10, chalcopyrite 5 / iron 2
  / pyrite 2 / copper 2, no rare mix) and `cassiterite` (stone layer, y 10..80,
  tin 4, rare cassiterite at 0.33), transcribed field-for-field from the jar's
  `data/gtceu/gtceu/ore_vein/*.json`. `src/worldgen.rs` implements GTM's
  `VeinedVeinGenerator` as two native feature types — the 3-chunk grid, the
  `ceil(size/2)` cube, the toggle/ridged density gates, the edge roundoff, the
  richness clamp, the weighted ore pick and the substrate rule — with the cell's
  lottery gated at the vein's true share of GTM's full pool (80/340 deepslate,
  80/860 stone, summed over all 48 upstream vein files), so the ported veins keep
  GTM's density in a world missing the other 46. A biome modifier attaches both to
  `#minecraft:is_overworld`'s `underground_ores` step. The deviations (self-contained
  noise standing in for vanilla's per-world `Noises`, per-position hash streams in
  place of GTM's sequential per-cube draws) are documented in the module and
  VALIDATION §29.
- **The tags** — `c:ores` now collects six material subtags. One hard-won lesson:
  the loader treats a plain tag member as *required*, so the tin subtag carries only
  the GT block — the engine has no `minecraft:tin_ore`, and an unresolvable member
  failed the whole subtag and cascaded into `c:ores` itself.
- **Symmetric model protrusion** — the composite's two mask layers span
  `[-0.01, 16.01]` and `[-0.02, 16.02]` about the `[0, 16]` substrate cube, so the
  ore texture covers *every* face. The first cut was asymmetric (`-0.01..15.99`,
  `-0.02..15.98`) and left the +X/+Y/+Z faces bare substrate; both writers
  (`tools/assemble_ores.py`, `tools/assemble_content.py`) and all seven block
  models were regenerated, and the faces verified in game from a side and a top
  view (VALIDATION §30).
- **Vein-only worldgen** — GTM places its ores in veins, so the engine's vanilla-
  style copper and iron scatter comes out. It lives in two places, and both are
  cut: the material-rule sequences (the world's `gtceu-vein-only-ores` datapack
  overrides `overworld`, `overworld_caves` and `overworld_floating_islands`) and
  the biomes' feature descriptions (a second declared biome modifier removes the
  five `ore_copper*`/`ore_iron_*` placed features from every step of
  `#minecraft:is_overworld`). Fresh-chunk scans read zero for all five vanilla
  copper/iron forms while the GTM veins place freely; coal, gold and diamond
  scatter — outside this slice's veins — are untouched. Other saves need the same
  datapack folder copied in; already-generated chunks keep whatever they placed.

## What is not there

No GUI textures (the screens draw plain fills over the default panel), no emissive
overlays (26.3 has no `forge_data` block light), no material tint on blocks (a content
block cannot name a tint source), and none of the mod's other 1,555 blockstates or
2,700 items. Of the ore worldgen: the **other 46 veins** are not carried (their ores'
items and processing lines are not declared either), and with them the surface-rock
**indicators** (config-gated cosmetics), the crushed ore's GTM continuation (impure /
purified / refined forms, the washer–centrifuge–sifter–chemical routes and the EBF
smeltings — the slice ends at direct smelting, as ever), and the macerator's 14%
byproduct dusts. Of the
tools: the **power tools** (drills, wrenches, buzzsaws, chainsaws) are not carried —
they need the EU-charged-item and power-unit system this slice does not carry — and
the **crowbar** waits on its dye-only recipe. The reasons and the model rewrites are
in [`SOURCE.md`](SOURCE.md); the gap list is in [`notes.md`](notes.md).
