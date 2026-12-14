"""The ore-worldgen increment's content writer: GTM 7.0.2's copper and tin
ores, their blocks, their crushing line's first step, and the two veins that
carry them.

Everything here is transcribed from the 7.0.2 source and jar, never invented:

- **The ore blocks.** `GTMaterialBlocks.registerOreBlock` names each one
  `<prefix><material>_ore` (`TagPrefix.ORES`, `api/tag/TagPrefix.java:91-200`):
  the stone variants take no prefix, the deepslate ones `deepslate_`. The
  templates are GTM's own — stone: `strength(3.0F, 3.0F)`, pickaxe-mineable,
  `requiresCorrectToolForDrops`, drops itself (`TagPrefix.java:91-96`);
  deepslate: `strength(4.5F, 3.0F)` with the deepslate sound
  (`TagPrefix.java:133-139`). Neither stone nor deepslate is a `doubleDrops`
  type, so both process identically (the multiplier in `OreRecipeHandler`
  stays 1). Which variant a vein places follows the substrate it replaces
  (`VeinedVeinGenerator.placeOre` resolves the ore prefix from the surrounding
  block), so the copper vein — deepslate layer — needs the four deepslate
  variants and the cassiterite vein — stone layer — the two stone ones.
- **The crushed ores.** `TagPrefix.crushed`'s `crushed_<mat>_ore` item
  (`TagPrefix.java:244-253`). The jar ships only the dull icon set's crushed
  mask triple (`models/item/material_sets/dull/crushed.json`), so every
  material's bake resolves through it — the same place GT's own resolution
  lands for an icon set without the form — tinted per `bake_mask`'s rule
  (layer 0 the main colour, layer 1 the secondary, layer 2 the main again):
  copper 0xe77c56/0xe4673e and tin 0xfafeff/0x4e676c (`ElementMaterials`),
  chalcopyrite 0x96c185/0xe3af1a, pyrite 0xfffee6/0xb69f4e and cassiterite
  0x89847e/0x3b3b35 (`FirstDegreeMaterials`).
- **The smeltings.** `OreRecipeHandler.processOre`'s direct-smelt branch:
  `smelt_<prefix><mat>_ore_to_ingot`, a vanilla furnace recipe at the
  vanilla 200 ticks with `xp = round(((1 + mult*0.5)*0.5 - 0.05)*10)/10` =
  0.7 for the single-drop types, the ingot count `oreMultiplier × typeMult`
  (cassiterite's `ore(2, 1)` makes its ore two tin ingots), and
  `processMetalSmelting(crushed)`'s `smelt_crushed_<mat>_ore_to_ingot` at a
  hardcoded 0.5 experience and one ingot. Chalcopyrite smelts to copper,
  pyrite to iron and cassiterite to tin through their `directSmeltResult`s
  (`MaterialFlagAddition`); copper, tin and iron smelt to themselves. The
  blast-furnace twins are not carried — the slice has no blast furnace.
- **The veins.** `data/gtceu/gtceu/ore_vein/copper.json` and
  `cassiterite.json` verbatim (the code-side `GTOreVeins` definitions match
  the jar files exactly): weights 80 each against their layers' full
  overworld pools — deepslate 340, stone 860 (`getEntries` picks one vein per
  grid cell per layer by weight) — cluster size uniform [40, 52], density
  1.0, height ranges -40..10 (deepslate) and 10..80 (stone), the veined
  generator's threshold constants, the weighted ore mixes, and the rare-block
  rolls (cassiterite 0.33). The generator itself ports to
  `src/worldgen.rs`; this writer only lays down the datapack side: the two
  configured features naming the mod's feature types and their placed
  features.

Run it from the port: `python3 tools/assemble_ores.py [--jar PATH]`.
"""

from __future__ import annotations

import argparse
import io
import json
import zipfile
from pathlib import Path

from assemble_tools import NS, bake_mask, display_name, find_jar  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]

# The five ore materials of the two ported veins, with GT's own colours:
# ElementMaterials copper/tin, FirstDegreeMaterials chalcopyrite/pyrite/
# cassiterite. The icon sets differ upstream (BRIGHT, default, ROUGH) but
# only the dull set ships a crushed mask, so every bake resolves through it.
ORES = {
    "copper": {"color": 0xE77C56, "secondary": 0xE4673E},
    "tin": {"color": 0xFAFEFF, "secondary": 0x4E676C},
    "chalcopyrite": {"color": 0x96C185, "secondary": 0xE3AF1A},
    "pyrite": {"color": 0xFFFEE6, "secondary": 0xB69F4E},
    "cassiterite": {"color": 0x89847E, "secondary": 0x3B3B35},
}

# The six ore blocks: id -> (material, substrate). The copper vein is a
# deepslate-layer vein (its JSON says so), the cassiterite vein a stone-layer
# one, and a vein only ever replaces its own layer's substrate — so these are
# exactly the variants the two veins place. (`gtceu:iron_ore`, the stone
# variant, shipped with the base increment.)
ORE_BLOCKS = {
    "deepslate_copper_ore": ("copper", "deepslate"),
    "deepslate_chalcopyrite_ore": ("chalcopyrite", "deepslate"),
    "deepslate_pyrite_ore": ("pyrite", "deepslate"),
    "deepslate_iron_ore": ("iron", "deepslate"),
    "tin_ore": ("tin", "stone"),
    "cassiterite_ore": ("cassiterite", "stone"),
}

# The crushed forms of the five materials: `crushed_<mat>_ore`, the macerator
# and forge hammer's output and the furnace's direct-smelt input.
CRUSHED = ["copper", "chalcopyrite", "pyrite", "tin", "cassiterite"]

# The direct-smelt furnace routes, OreRecipeHandler verbatim: (file suffix,
# input item, output ingot, ingot count, experience). Ore blocks carry 0.7 —
# `round(((1 + 1*0.5)*0.5 - 0.05)*10)/10` — crushed forms the hardcoded 0.5;
# cassiterite's ore is `ore(2, 1)`, two tin ingots.
SMELT_ORES = [
    ("deepslate_copper_ore", "deepslate_copper_ore", "copper_ingot", 1, 0.7),
    ("deepslate_chalcopyrite_ore", "deepslate_chalcopyrite_ore", "copper_ingot", 1, 0.7),
    ("deepslate_pyrite_ore", "deepslate_pyrite_ore", "iron_ingot", 1, 0.7),
    ("deepslate_iron_ore", "deepslate_iron_ore", "iron_ingot", 1, 0.7),
    ("tin_ore", "tin_ore", "tin_ingot", 1, 0.7),
    ("cassiterite_ore", "cassiterite_ore", "tin_ingot", 2, 0.7),
]
SMELT_CRUSHED = [
    ("crushed_copper_ore", "copper_ingot", 0.5),
    ("crushed_chalcopyrite_ore", "copper_ingot", 0.5),
    ("crushed_pyrite_ore", "iron_ingot", 0.5),
    ("crushed_tin_ore", "tin_ingot", 0.5),
    ("crushed_cassiterite_ore", "tin_ingot", 0.5),
]

# The two ported veins' datapack side: a configured feature naming the mod's
# native feature type (src/worldgen.rs registers both) and its placed feature.
# The placement is deliberately thin — the feature derives its grid cell,
# centre and height itself from the world seed, so it stays consistent across
# the chunks one vein spans; count 1 and the biome check ride along as the
# zinc example carries them.
VEINS = [
    ("ore_vein_copper", "gtceu:ore_vein_copper"),
    ("ore_vein_cassiterite", "gtceu:ore_vein_cassiterite"),
]

# The convention tag subtree the iron increment started: `c:ores` references
# one subtag per material. GTM's recipes match the intersection tags; the
# slice's machines key on ids, so these carry the convention. The engine's own
# copper and iron ores ride where it registers them (its worldgen raises both,
# and `c:ores/iron` has always held the pair); it registers **no tin ore**, and
# the loader treats a plain member as required — an unresolvable one fails the
# whole subtag and cascades into `c:ores` — so the tin subtag carries only the
# GT block, and the vanilla pair stays out until the engine grows one.
TAG_SUBTREES = {
    "iron": [f"{NS}:iron_ore", "minecraft:iron_ore", f"{NS}:deepslate_iron_ore"],
    "copper": [f"{NS}:deepslate_copper_ore", "minecraft:copper_ore",
               "minecraft:deepslate_copper_ore"],
    "tin": [f"{NS}:tin_ore"],
    "chalcopyrite": [f"{NS}:deepslate_chalcopyrite_ore"],
    "pyrite": [f"{NS}:deepslate_pyrite_ore"],
    "cassiterite": [f"{NS}:cassiterite_ore"],
}


def ore_model(block_id: str, substrate: str) -> dict:
    """GT's composite ore model flattened to its substrate cube and layers —
    the base increment's iron_ore model, per substrate. Each mask layer
    protrudes past the substrate on **every** side (0.01 and 0.02, the machine
    overlays' own protruding-cube rule), so all six faces draw the composite;
    an asymmetric span would leave the far three faces plain substrate."""
    faces = ("down", "up", "north", "south", "west", "east")
    base = "minecraft:block/deepslate" if substrate == "deepslate" \
        else "minecraft:block/stone"
    cube = {
        "from": [0, 0, 0],
        "to": [16, 16, 16],
        "faces": {face: {"texture": "#base", "cullface": face} for face in faces},
    }
    layers = []
    for index, texture in enumerate(("ore", "ore_layer2"), start=1):
        depth = -0.01 * index
        layers.append({
            "from": [depth, depth, depth],
            "to": [16 - depth, 16 - depth, 16 - depth],
            "faces": {face: {"texture": f"#{texture}", "cullface": face}
                      for face in faces},
        })
    return {
        "parent": "minecraft:block/block",
        "render_type": "minecraft:cutout",
        "textures": {
            "particle": base,
            "base": base,
            "ore": f"{NS}:block/material_sets/dull/ore",
            "ore_layer2": f"{NS}:block/material_sets/dull/ore_layer2",
        },
        "elements": [cube, *layers],
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--jar", help="the GregTech CEu Modern 7.0.2 jar")
    args = parser.parse_args()
    jar_path = find_jar(args.jar)

    written: list[str] = []
    carried: list[str] = []
    lang: dict[str, str] = {}

    with zipfile.ZipFile(jar_path) as jar:
        def put(relative: str, data: str | bytes) -> None:
            target = ROOT / relative
            target.parent.mkdir(parents=True, exist_ok=True)
            if isinstance(data, bytes):
                if target.is_file() and target.read_bytes() == data:
                    carried.append(relative)
                    return
                target.write_bytes(data)
            else:
                if target.is_file() and target.read_text() == data:
                    carried.append(relative)
                    return
                target.write_text(data)
            written.append(relative)

        # ---- the six ore blocks: models, states, declarations, drops ----
        for block_id, (_material, substrate) in ORE_BLOCKS.items():
            deep = substrate == "deepslate"
            put(f"assets/{NS}/models/block/{block_id}.json",
                json.dumps(ore_model(block_id, substrate), indent=2) + "\n")
            put(f"assets/{NS}/models/item/{block_id}.json",
                json.dumps({"parent": f"{NS}:block/{block_id}"}, indent=2) + "\n")
            put(f"assets/{NS}/items/{block_id}.json", json.dumps({
                "model": {"type": "minecraft:model",
                          "model": f"{NS}:item/{block_id}"},
            }, indent=2) + "\n")
            put(f"assets/{NS}/blockstates/{block_id}.json", json.dumps({
                "variants": {"": {"model": f"{NS}:block/{block_id}"}},
            }, indent=2) + "\n")
            put(f"data/{NS}/sunrise/block/{block_id}.json", json.dumps({
                "template": "minecraft:deepslate" if deep else "minecraft:stone",
                "properties": {
                    "explosion_resistance": 3.0,
                    "hardness": 4.5 if deep else 3.0,
                    "requires_tool": True,
                    "sounds": "minecraft:deepslate" if deep else "minecraft:stone",
                },
                "item": True,
            }, indent=2) + "\n")
            put(f"data/{NS}/loot_table/blocks/{block_id}.json", json.dumps({
                "type": "minecraft:block",
                "pools": [{
                    "bonus_rolls": 0.0,
                    "rolls": 1.0,
                    "entries": [{"type": "minecraft:item", "name": f"{NS}:{block_id}"}],
                    "condition": {"type": "minecraft:survives_explosion"},
                }],
                "random_sequence": f"{NS}:blocks/{block_id}",
            }, indent=2) + "\n")
            lang[f"block.{NS}.{block_id}"] = display_name(block_id)

        # ---- the five crushed ores: baked tints, models, declarations ----
        for material in CRUSHED:
            item_id = f"crushed_{material}_ore"
            info = ORES[material]
            img = bake_mask(jar, "dull", "crushed", info["color"], info["secondary"])
            buf = io.BytesIO()
            img.save(buf, format="PNG")
            put(f"assets/{NS}/textures/item/{item_id}.png", buf.getvalue())
            put(f"assets/{NS}/models/item/{item_id}.json", json.dumps({
                "parent": "minecraft:item/generated",
                "textures": {"layer0": f"{NS}:item/{item_id}"},
            }, indent=2) + "\n")
            put(f"assets/{NS}/items/{item_id}.json", json.dumps({
                "model": {"model": f"{NS}:item/{item_id}",
                          "type": "minecraft:model"},
            }, indent=2) + "\n")
            put(f"data/{NS}/sunrise/item/{item_id}.json", json.dumps({
                "template": "minecraft:gunpowder",
            }, indent=2) + "\n")
            lang[f"item.{NS}.{item_id}"] = display_name(item_id)

        # ---- the smeltings: every form straight to its ingot ----
        for suffix, input_item, ingot, count, xp in SMELT_ORES:
            result = {"id": f"{NS}:{ingot}"}
            if count != 1:
                result["count"] = count
            put(f"data/{NS}/recipe/smelt_{suffix}_to_ingot.json", json.dumps({
                "type": "minecraft:smelting",
                "cookingtime": 200,
                "experience": xp,
                "ingredient": f"{NS}:{input_item}",
                "result": result,
            }, indent=2) + "\n")
        for input_item, ingot, xp in SMELT_CRUSHED:
            put(f"data/{NS}/recipe/smelt_{input_item}_to_ingot.json", json.dumps({
                "type": "minecraft:smelting",
                "cookingtime": 200,
                "experience": xp,
                "ingredient": f"{NS}:{input_item}",
                "result": {"id": f"{NS}:{ingot}"},
            }, indent=2) + "\n")

        # ---- the convention tag subtree, and the parent that collects it ----
        for material, values in TAG_SUBTREES.items():
            put(f"data/c/tags/block/ores/{material}.json", json.dumps({
                "values": values,
            }, indent=2) + "\n")
        put("data/c/tags/block/ores.json", json.dumps({
            "values": [f"#c:ores/{material}"
                       for material in sorted(TAG_SUBTREES)],
        }, indent=2) + "\n")

        # ---- the veins' datapack side ----
        for placed_id, feature_type in VEINS:
            put(f"data/{NS}/worldgen/feature/{placed_id}.json", json.dumps({
                "type": feature_type,
            }, indent=2) + "\n")
            put(f"data/{NS}/worldgen/placed_feature/{placed_id}.json", json.dumps({
                "feature": f"{NS}:{placed_id}",
                "placement": [
                    {"type": "minecraft:count", "count": 1},
                    {"type": "minecraft:biome"},
                ],
            }, indent=2) + "\n")

    # ---- lang ----
    lang_path = ROOT / f"assets/{NS}/lang/en_us.json"
    existing = json.loads(lang_path.read_text()) if lang_path.is_file() else {}
    merged = {**existing, **lang}
    put(f"assets/{NS}/lang/en_us.json",
        json.dumps(merged, indent=2, ensure_ascii=False) + "\n")

    print(json.dumps({
        "written": len(written),
        "carried_unchanged": len(carried),
        "lang_entries": len(lang),
    }, indent=2))


if __name__ == "__main__":
    main()
