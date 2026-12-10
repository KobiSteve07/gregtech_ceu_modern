#!/usr/bin/env python3
"""Port GregTech CEu Modern 7.0.2's bronze alloying process into the slice.

The chain, every piece transcribed from the 7.0.2 jar or the source it was
built from, never invented:

- the copper and tin ingots and the copper, tin and bronze dusts, baked per
  layer from the jar's material masks with GT's own material colours (copper
  0xe77c56/0xe4673e BRIGHT, tin 0xfafeff/0x4e676c DULL — the icon set an
  INGOT-property material without an explicit one falls back to, bronze
  0xffc370/0x806752 metallic), by the same `bake_mask` the tool script uses;
- the mortar grinding recipes (`MaterialRecipeHandler.processIngot`'s
  `mortar_grind_<material>` for the MORTAR_GRINDABLE materials: an ingot over
  a mortar, the `m` symbol of `VanillaRecipeHelper`, is one dust) — copper and
  tin here, the two the alloy needs;
- the LV mixer: `GTMachines.MIXER` is a `registerSimpleMachines` machine, and
  those run on `ELECTRIC_TIERS`, which starts at LV — there is no ULV mixer,
  the bronze recipe's `VA[ULV]` 8 EU run on an LV machine. Its crafting recipe
  is `MetaTileEntityLoader`'s `"GRG", "GEG", "CMC"` with the tier's components
  resolved (hull, motor — the default, there is no ULV motor — tin rotor, LV
  circuit, glass); its model is the jar's `block/machine/lv_mixer` rewritten
  the way the slice's other machines are: the LV casing cube with the mixer's
  front and top overlays, idle and active;
- the bronze recipe itself (`MixerRecipes`' `bronze`: three copper dust and
  one tin dust for four bronze dust, 400 ticks) lives in the runtime's recipe
  table (`src/runtime.rs`'s `mixer_output`), as the macerator's ore recipe
  does;
- and the bronze dust's way to an ingot: `MaterialRecipeHandler`'s
  `smelt_dust_bronze_to_ingot`, a vanilla furnace recipe at 200 ticks and 0.0
  XP (`VanillaRecipeHelper.addSmeltingRecipe`'s defaults).

The machine's block entity, slots, energy buffer and tick are in
`src/lib.rs`; this script writes the content around them.

Run it from the port: `python3 tools/assemble_alloy.py [--jar PATH]`.
"""
import argparse
import io
import json
import sys
import zipfile
from pathlib import Path

from PIL import Image

sys.path.insert(0, str(Path(__file__).resolve().parent))
from assemble_tools import NS, bake_mask, display_name, find_jar  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]

# The alloy's materials, with GT's colours: ElementMaterials copper
# (0xe77c56 / 0xe4673e, BRIGHT), tin (0xfafeff / 0x4e676c, no explicit icon
# set — an INGOT-property material falls back to DULL), and the bronze dust
# from FirstDegreeMaterials bronze (0xffc370 / 0x806752, METALLIC).
ALLOY_MATERIALS = {
    "copper": {"color": 0xe77C56, "secondary": 0xe4673e, "iconset": "bright"},
    "tin": {"color": 0xfaFEFF, "secondary": 0x4e676c, "iconset": "dull"},
    "bronze": {"color": 0xffC370, "secondary": 0x806752, "iconset": "metallic"},
}

# The items the chain adds: (item id, material, mask form).
ITEMS = [
    ("copper_ingot", "copper", "ingot"),
    ("tin_ingot", "tin", "ingot"),
    ("copper_dust", "copper", "dust"),
    ("tin_dust", "tin", "dust"),
    ("bronze_dust", "bronze", "dust"),
]

# The grinding recipes: MORTAR_GRINDABLE materials this slice carries, the
# ingot they grind from and the dust they make. (Iron and bronze are also
# grindable upstream; the alloy needs only copper and tin.)
GRINDING = [
    ("copper", "copper_ingot", "copper_dust"),
    ("tin", "tin_ingot", "tin_dust"),
]

MIXER = "lv_mixer"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--jar", help="the GregTech CEu Modern 7.0.2 jar")
    args = parser.parse_args()
    jar_path = find_jar(args.jar)

    written: list[str] = []
    carried: list[str] = []
    lang: dict[str, str] = {}

    with zipfile.ZipFile(jar_path) as jar:
        names = set(jar.namelist())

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

        # ---- the material items: ingots and dusts ----
        for item_id, material, form in ITEMS:
            info = ALLOY_MATERIALS[material]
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

        # ---- the grinding recipes: an ingot over a mortar is one dust ----
        for material, ingot, dust in GRINDING:
            put(f"data/{NS}/recipe/grind_{material}.json", json.dumps({
                "type": "minecraft:crafting_shaped",
                "category": "misc",
                "key": {
                    "X": f"{NS}:{ingot}",
                    # `m` is VanillaRecipeHelper's craftingToolMortar symbol,
                    # the tag this port defines over its own mortars
                    "m": f"#{NS}:crafting_tools/mortar",
                },
                "pattern": ["X", "m"],
                "result": {"id": f"{NS}:{dust}"},
            }, indent=2) + "\n")

        # ---- the bronze dust's way to an ingot: the vanilla furnace ----
        put(f"data/{NS}/recipe/smelt_bronze_dust_to_ingot.json", json.dumps({
            "type": "minecraft:smelting",
            "cookingtime": 200,
            "experience": 0.0,
            "ingredient": f"{NS}:bronze_dust",
            "result": {"id": f"{NS}:bronze_ingot"},
        }, indent=2) + "\n")

        # ---- the mixer machine ----
        # The block declaration: the macerator's, machine for machine.
        put(f"data/{NS}/sunrise/block/{MIXER}.json", json.dumps({
            "default_state": {"facing": "north", "recipe_logic_status": "idle"},
            "item": True,
            "properties": {
                "explosion_resistance": 6.0,
                "hardness": 3.0,
                "requires_tool": True,
                "sounds": "minecraft:iron_block",
            },
            "state_properties": {
                "facing": {"type": "enum",
                           "values": ["north", "east", "south", "west"]},
                "recipe_logic_status": {"type": "enum",
                                        "values": ["idle", "working"]},
            },
            "template": "minecraft:stone",
        }, indent=2) + "\n")

        # The loot table: the machine drops itself, the macerator's shape.
        put(f"data/{NS}/loot_table/blocks/{MIXER}.json", json.dumps({
            "pools": [{
                "bonus_rolls": 0.0,
                "condition": {"type": "minecraft:survives_explosion"},
                "entries": [{"name": f"{NS}:{MIXER}", "type": "minecraft:item"}],
                "rolls": 1.0,
            }],
            "random_sequence": f"{NS}:blocks/{MIXER}",
            "type": "minecraft:block",
        }, indent=2) + "\n")

        # The blockstate: the macerator's, over the mixer's models.
        blockstate = json.loads((ROOT /
                                 f"assets/{NS}/blockstates/lv_macerator.json").read_text())
        for variant in blockstate["variants"].values():
            variant["model"] = variant["model"].replace("lv_macerator", MIXER)
        put(f"assets/{NS}/blockstates/{MIXER}.json",
            json.dumps(blockstate, indent=2) + "\n")

        # The models: the macerator's cube rewritten over the mixer's
        # overlays — the jar's own `gtceu:machine` loader model has no 26.3
        # equivalent, as SOURCE.md documents for the other machines.
        # The jar keeps a machine family's overlays under the machine's own
        # directory, without the tier: `machines/mixer`, as the macerator's
        # live under `machines/macerator`.
        for active in (False, True):
            suffix = "_active" if active else ""
            model = json.loads((ROOT /
                                f"assets/{NS}/models/block/machine/lv_macerator{suffix}.json").read_text())
            textures = model["textures"]
            textures["north"] = f"{NS}:block/machines/mixer/overlay_front{suffix}"
            textures["up"] = f"{NS}:block/machines/mixer/overlay_top{suffix}"
            put(f"assets/{NS}/models/block/machine/{MIXER}{suffix}.json",
                json.dumps(model, indent=2) + "\n")
            # and the overlay textures themselves, with their animation data
            for face in ("front", "top"):
                tex = f"assets/{NS}/textures/block/machines/mixer/overlay_{face}{suffix}.png"
                if tex not in names:
                    raise SystemExit(f"the jar has no {tex}")
                put(tex, jar.read(tex))
                mcmeta = tex + ".mcmeta"
                if mcmeta in names:
                    put(mcmeta, jar.read(mcmeta))

        # The item: the machine's own model, as the other machines are.
        put(f"assets/{NS}/models/item/{MIXER}.json", json.dumps({
            "parent": f"{NS}:block/machine/{MIXER}",
        }, indent=2) + "\n")
        put(f"assets/{NS}/items/{MIXER}.json", json.dumps({
            "model": {"model": f"{NS}:item/{MIXER}", "type": "minecraft:model"},
        }, indent=2) + "\n")

        # The crafting recipe, MetaTileEntityLoader's mixer entry:
        # "GRG", "GEG", "CMC" with the LV tier's components — the hull, the
        # motor (the component's default; there is no ULV motor), the tin
        # rotor, the LV circuit (the slice's `basic_electronic_circuit`, an
        # LV_CIRCUITS member) and vanilla glass.
        put(f"data/{NS}/recipe/{MIXER}.json", json.dumps({
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": {
                "G": "minecraft:glass",
                "R": f"{NS}:tin_rotor",
                "E": f"{NS}:lv_electric_motor",
                "C": f"{NS}:basic_electronic_circuit",
                "M": f"{NS}:lv_machine_hull",
            },
            "pattern": ["GRG", "GEG", "CMC"],
            "result": {"id": f"{NS}:{MIXER}"},
        }, indent=2) + "\n")

        lang[f"block.{NS}.{MIXER}"] = "Basic Mixer"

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
