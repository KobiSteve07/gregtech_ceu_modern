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
| `gtceu:crushed_iron_ore` | item | `minecraft:gunpowder` stack shape, the dull material set's three layers |

Tags: `minecraft:tags/block/mineable/pickaxe` (the four blocks), `c:tags/block/ores` (the
family) and `c:tags/block/ores/iron` (`gtceu:iron_ore` and `minecraft:iron_ore` — what GT's
own `c:ores/iron` holds).

## Files

| Tree | Files |
|---|---|
| `assets/gtceu/blockstates/` | 4 (`iron_ore`, the three machines with 8 variants each) |
| `assets/gtceu/models/block/` | 7 (4 machine models: idle + active for the boiler, turbine and macerator; 1 ore model) |
| `assets/gtceu/models/item/` | 5 |
| `assets/gtceu/items/` | 5 (26.3 item definitions) |
| `assets/gtceu/textures/` | 23 carried from the jar (see [`SOURCE.md`](SOURCE.md)) |
| `assets/gtceu/lang/` | 1 (`en_us.json`) |
| `data/gtceu/sunrise/block/` | 4 |
| `data/gtceu/sunrise/item/` | 9 (1 ore + 8 crafting components) |
| `data/gtceu/loot_table/blocks/` | 4 (26.3 `"condition"` shape) |
| `data/gtceu/recipe/` | 3 (the faithful machine recipes below) |
| `data/minecraft/tags/block/mineable/` | 1 |
| `data/c/tags/block/` | 2 |
| `assets/gtceu/items/`, `assets/gtceu/models/item/` | 9 each (one per item) |
| `sunrise-mod.toml` | the manifest (`api = "0.2"`, `side = "both"`, `capabilities = ["registries"]`, `[native]` pin) |

`tools/assemble_content.py` wrote all of it (it targeted the retired `content/` folder;
the files now live at the package root) and copies the 23 carried files;
`python3 tools/assemble_content.py --check` fails if the tree is not what the jar gives.

## Crafting recipes

The three machines carry their faithful GregTech CEu Modern 7.0.2 crafting recipes
(`data/gtceu/recipe/`, vanilla `crafting_shaped`), transcribed from
`MetaTileEntityLoader`/`ComponentRecipes`/`GTCraftingComponents` of
`GregTechCEu/GregTech-Modern` at tag `v7.0.2-1.21.1`:

| Recipe | Pattern | Ingredients |
|---|---|---|
| `lp_steam_solid_boiler` (`steam_boiler_coal_bronze`) | `PPP / P·P / BFB` | 5× `bronze_plate`, 2× `minecraft:bricks`, 1× `minecraft:furnace` |
| `lv_steam_turbine` (`steam_turbine_lv`) | `PCP / RMR / EWE` | 2× `bronze_pipe_normal_fluid`, 1× `basic_electronic_circuit`, 2× `tin_rotor`, 1× `lv_machine_hull`, 2× `lv_electric_motor`, 1× `tin_cable_gt_single` |
| `lv_macerator` (macerator, LV tier) | `PEG / WWM / CCW` | 1× `lv_electric_piston`, 1× `lv_electric_motor`, 1× `minecraft:diamond`, 3× `tin_cable_gt_single`, 1× `lv_machine_hull`, 2× `basic_electronic_circuit` |

Fidelity notes:

- The macerator's `G` is GT's `GRINDER` crafting component, which at the LV tier **is a
  diamond** (`GTCraftingComponents`: `GRINDER = of("grinder", gem, Diamond)` for ULV–MV).
- GT writes the circuit ingredient as the `gtceu:circuits/lv` **tag** (basic electronic
  circuit, basic integrated circuit, microchip processor). The port names the canonical
  member `gtceu:basic_electronic_circuit` directly; the other two are not carried.
- The eight component items (`bronze_plate` … `basic_electronic_circuit`) are declared
  with their real GregTech ids and inert vanilla templates, but they have **no survival
  obtainability yet**: their own recipes chain into the material system (plates from
  ingots, ingots from ore smelting) and the ore worldgen, neither of which this slice
  carries. They are creative-mode ingredients until that lands.
- Item models carry real GregTech textures from the 7.0.2 jar: the plate/rotor masks
  pre-tinted with GT's own bronze/tin colours, the motor/piston/circuit textures
  verbatim, the hull as an LV-casing cube. The runtime material-tint system itself is
  not carried — the tint is baked in; see [`SOURCE.md`](SOURCE.md).
- No recipe-unlock advancements ship, so the recipes are visible in the recipe book
  without playing through unlocks.

## What is not there

No GUI textures (the slice has no screen), no emissive overlays (26.3 has no
`forge_data` block light), no material tint (a content block cannot name a tint source),
and none of the mod's other 1,555 blockstates or 2,700 items. The reasons and the model
rewrites are in [`SOURCE.md`](SOURCE.md); the gap list is in
[`notes.md`](notes.md).
