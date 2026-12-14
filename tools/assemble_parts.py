"""The recipe dependency tree's parts and smeltings, written from the jar.

This increment wires the slice's creative-only component items into a survival
tree as far as GregTech CEu Modern 7.0.2 allows. Every entry is transcribed
from the source, never invented:

- **plates** — `MaterialRecipeHandler.processIngot`'s GENERATE_PLATE branch
  registers three routes: the bender (`bend_<mat>_to_plate`), the forge hammer
  (`hammer_<mat>_to_plate`: 3 ingots into 2 plates at EUt 16, duration the
  material's mass) and a vanilla shaped recipe (`plate_<mat>`: `"h"`, `"I"`,
  `"I"` — a hard hammer over two ingots). The slice carries no bender, so the
  two routes here are this shaped recipe and the forge hammer's table entry
  (src/runtime.rs, doubled for low pressure).
- **rods** — the same method's GENERATE_ROD branch: the vanilla shaped
  `stick_<mat>` (`"f "`, `" X"` — a file beside an ingot). The extruder's
  `extrude_<mat>_to_rod` needs a machine the slice does not carry.
- **bolts** — `PartsRecipeHandler`'s GENERATE_BOLT_SCREW branch: the cutter's
  `cut_<mat>_rod_to_bolt` (out of slice) and the vanilla shaped
  `bolt_saw_<mat>` (`"s "`, `" X"` — a saw beside a rod, two bolts out). The
  bolt items are new to the slice; the screws' own recipe chains through them.
- **screws** — `PartsRecipeHandler`: the lathe's `lathe_<mat>_bolt_to_screw`
  (out of slice) and the vanilla shaped `screw_<mat>` (`"fX"`, `"X "` — a file
  over two bolts).
- **smeltings** — `MaterialRecipeHandler`'s INGOT-property branch:
  `smelt_<mat>_to_ingot`, a dust tag into its ingot at the vanilla 200 ticks,
  for the non-magnetic metals without a blast temperature. Copper and tin
  qualify; iron's blast temperature sends it to the EBF instead, and the
  slice's iron arrives by the vanilla furnace's own ore smelting. Bronze
  already shipped its smelting file with the alloy increment.
- **hulls** — `MetaTileEntityLoader`'s steam-machine section: `bronze_hull`
  (`"PPP"`, `"PhP"`, `"PPP"` in bronze plates) and `bronze_bricks_hull` (the
  bottom row vanilla bricks) become the slice's two hull items. Every steam
  machine's recipe reads `bronze_hull`; nothing wrote their recipes until now,
  which is what kept the whole steam era out of survival.

Still creative-only, each with its GTM gate named in notes.md: the LV electric
motor and piston and the LV machine hull (assembler-only recipes, and the
piston wants steel), the basic electronic circuit (the circuit assembler's
board/resistor chain), the tin rotor (`processRotor`'s shaped recipe wants a
ring, and rings are extruder-only) and the tin cable (its shaped recipe wants
a tin plate, which the slice's item registry does not declare). The copper and
tin dusts boot from ingots this increment can now smelt — but the first
ingot needs an ore, and ore worldgen is the missing increment; until it lands
those two metals stay seeded in creative, as CONTENT.md has always said.

The bolt textures are baked from the jar's metallic mask pair with GT's own
colours (`ElementMaterials` iron 0xeeeeee/0x979797, `FirstDegreeMaterials`
bronze 0xffc370/0x806752 — both metallic icon set), under `bake_mask`'s
per-layer rule.

Run it from the port: `python3 tools/assemble_parts.py [--jar PATH]`.
"""

from __future__ import annotations

import argparse
import io
import json
import zipfile
from pathlib import Path

from assemble_tools import NS, bake_mask, display_name, find_jar  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]

# The two metals this increment gives a full part chain, with GT's colours:
# ElementMaterials iron (0xeeeeee / 0x979797) and FirstDegreeMaterials bronze
# (0xffc370 / 0x806752), both metallic icon set — the same pair the tool and
# alloy writers bake from.
PART_MATERIALS = {
    "iron": {"color": 0xEEEEEE, "secondary": 0x979797, "iconset": "metallic"},
    "bronze": {"color": 0xFFC370, "secondary": 0x806752, "iconset": "metallic"},
}

# The items the chain adds: (item id, material, mask form). Only the bolts are
# new declarations; the plate, rod and screw items already exist.
ITEMS = [
    ("iron_bolt", "iron", "bolt"),
    ("bronze_bolt", "bronze", "bolt"),
]

# The dust smeltings: MaterialRecipeHandler's `smelt_<mat>_to_ingot` for the
# non-magnetic, non-blast metals whose dusts the slice carries. (Bronze's
# shipped with the alloy increment.) Cooking time is the vanilla default the
# helper's overload uses — the same 200 ticks and 0 experience the bronze
# file carries.
SMELTINGS = [
    ("copper", "copper_dust", "copper_ingot"),
    ("tin", "tin_dust", "tin_ingot"),
]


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

        # ---- the bolt items: baked masks, models, declarations, names ----
        for item_id, material, form in ITEMS:
            info = PART_MATERIALS[material]
            img = bake_mask(jar, info["iconset"], form, info["color"],
                            info["secondary"])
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
                "template": "minecraft:iron_ingot",
            }, indent=2) + "\n")
            lang[f"item.{NS}.{item_id}"] = display_name(item_id)

        # ---- the plates: a hard hammer over two ingots ----
        for material in PART_MATERIALS:
            put(f"data/{NS}/recipe/plate_{material}.json", json.dumps({
                "type": "minecraft:crafting_shaped",
                "category": "misc",
                "key": {
                    "h": f"#{NS}:crafting_tools/hammer",
                    "I": f"{NS}:{material}_ingot",
                },
                "pattern": ["h", "I", "I"],
                "result": {"id": f"{NS}:{material}_plate"},
            }, indent=2) + "\n")

        # ---- the rods: a file beside an ingot ----
        for material in PART_MATERIALS:
            put(f"data/{NS}/recipe/rod_{material}.json", json.dumps({
                "type": "minecraft:crafting_shaped",
                "category": "misc",
                "key": {
                    "f": f"#{NS}:crafting_tools/file",
                    "X": f"{NS}:{material}_ingot",
                },
                "pattern": ["f ", " X"],
                "result": {"id": f"{NS}:{material}_rod"},
            }, indent=2) + "\n")

        # ---- the bolts: a saw beside a rod, two out ----
        for material in PART_MATERIALS:
            put(f"data/{NS}/recipe/bolt_{material}.json", json.dumps({
                "type": "minecraft:crafting_shaped",
                "category": "misc",
                "key": {
                    "s": f"#{NS}:crafting_tools/saw",
                    "X": f"{NS}:{material}_rod",
                },
                "pattern": ["s ", " X"],
                "result": {"id": f"{NS}:{material}_bolt", "count": 2},
            }, indent=2) + "\n")

        # ---- the screws: a file over two bolts ----
        for material in PART_MATERIALS:
            put(f"data/{NS}/recipe/screw_{material}.json", json.dumps({
                "type": "minecraft:crafting_shaped",
                "category": "misc",
                "key": {
                    "f": f"#{NS}:crafting_tools/file",
                    "X": f"{NS}:{material}_bolt",
                },
                "pattern": ["fX", "X "],
                "result": {"id": f"{NS}:{material}_screw"},
            }, indent=2) + "\n")

        # ---- the smeltings: a dust into its ingot ----
        for material, dust, ingot in SMELTINGS:
            put(f"data/{NS}/recipe/smelt_{material}_dust_to_ingot.json",
                json.dumps({
                    "type": "minecraft:smelting",
                    "cookingtime": 200,
                    "experience": 0.0,
                    "ingredient": f"{NS}:{dust}",
                    "result": {"id": f"{NS}:{ingot}"},
                }, indent=2) + "\n")

        # ---- the hulls: MetaTileEntityLoader's steam-machine casings ----
        # (the slice carries both hull items and every steam machine's recipe
        # reads `bronze_hull`, but nothing wrote their recipes until now:
        # "PPP"/"PhP"/"PPP" in bronze plates, the bricked one's bottom row
        # vanilla bricks — the hammer is the tool slot, not an ingredient.)
        put(f"data/{NS}/recipe/bronze_hull.json", json.dumps({
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": {
                "h": f"#{NS}:crafting_tools/hammer",
                "P": f"{NS}:bronze_plate",
            },
            "pattern": ["PPP", "PhP", "PPP"],
            "result": {"id": f"{NS}:bronze_hull"},
        }, indent=2) + "\n")
        put(f"data/{NS}/recipe/bricked_bronze_hull.json", json.dumps({
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": {
                "B": "minecraft:bricks",
                "h": f"#{NS}:crafting_tools/hammer",
                "P": f"{NS}:bronze_plate",
            },
            "pattern": ["PPP", "PhP", "BBB"],
            "result": {"id": f"{NS}:bricked_bronze_hull"},
        }, indent=2) + "\n")

        # ---- the saw tool-class tag the bolts' `s` slot reads ----
        # (VanillaRecipeHelper's craftingToolSaw; the tool writer's own tags
        # cover file, hammer, screwdriver and mortar, the pipes' add a wrench —
        # the saw tag's first consumer is this increment's bolt recipe.)
        put(f"data/{NS}/tags/item/crafting_tools/saw.json", json.dumps({
            "replace": False,
            "values": [f"{NS}:{material}_saw" for material in sorted(PART_MATERIALS)],
        }, indent=2) + "\n")

    # ---- lang ----
    lang_path = ROOT / f"assets/{NS}/lang/en_us.json"
    existing = json.loads(lang_path.read_text()) if lang_path.is_file() else {}
    merged = {**existing, **lang}
    put(f"assets/{NS}/lang/en_us.json",
        json.dumps(merged, indent=2, ensure_ascii=False) + "\n")

    print(json.dumps({"written": len(written), "carried_unchanged": len(carried),
                      "lang_entries": len(lang)}, indent=2))
    for relative in sorted(written):
        print("  wrote", relative)


if __name__ == "__main__":
    main()
