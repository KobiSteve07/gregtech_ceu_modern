#!/usr/bin/env python3
"""Write the five simple steam machines' content files for the Sunrise port.

Everything here is transcribed from GregTech CEu Modern 7.0.2 — the jar
(`gtceu-7.0.2.jar`) for ids, lang names and textures, the sparse source
clone of tag `v7.0.2-1.21.1` for the machine registration and the crafting
recipes — never invented. Re-runnable: existing lang entries are kept and
new keys merged in, every other file is rewritten verbatim.

The increment is the five machines `registerSimpleSteamMachines` builds from
the one `SimpleSteamMachine` class (GTMachines.java, via
GTMachineUtils.registerSimpleSteamMachines — `rotationState(ALL)`, the
`recipeModifier`, the back vent, the `block/machines/<name>` hull model, the
16-bucket `IO.IN` steam tank):

- `gtceu:lp_steam_extractor` (EXTRACTOR_RECIPES), lang "Low Pressure Steam
  Extractor" from the jar.
- `gtceu:lp_steam_compressor` (COMPRESSOR_RECIPES), "Low Pressure Steam
  Compressor".
- `gtceu:lp_steam_forge_hammer` (FORGE_HAMMER_RECIPES), "Low Pressure Steam
  Forge Hammer".
- `gtceu:lp_steam_furnace` (FURNACE_RECIPES), "Low Pressure Steam Furnace".
- `gtceu:lp_steam_rock_crusher` (ROCK_BREAKER_RECIPES), "Low Pressure Steam
  Rock Crusher".

Crafting recipes: GTM's `steam_<name>_bronze` entries (`MetaTileEntityLoader`),
all on items this slice carries — the bronze hull or the bricked bronze hull,
the bronze small fluid pipes, the `#gtceu:pistons` tag, and vanilla glass,
anvils, furnaces and diamonds:

- extractor `XXX / PMG / XXX`, forge hammer `XPX / XMX / XAX`, compressor
  `XXX / PMP / XXX` and rock crusher `PXP / XMX / DXD` on the bronze hull;
  furnace `XXX / XMX / XFX` on the bricked bronze hull.

The machine recipes themselves live in `src/runtime.rs`'s `simple_steam_recipe`
(GTM's own `VanillaStandardRecipes` entries — the extractor's flower-to-dye
table, the compressor's vanilla compressing recipes, the forge hammer's two
vanilla entries; the furnace's and the rock crusher's tables are empty, as
GTM registers nothing to `FURNACE_RECIPES` and the rock crusher's 15
`MiscRecipeLoader` entries are `notConsumable` + fluid-data stone recipes that
do not fit an item-in, item-out model).

Block models: GT's bricked-bronze hull — the `casings/steam/bricked_bronze`
parent of the jar's own LP steam machine models — with the jar's overlays on
GT's protruding overlay cube (`-0.01..16.01`, the jar's
`machine/template/sided` shape), so every face draws in front of the hull.
The jar carries a top overlay for the extractor and the compressor
(`block/machines/<name>/overlay_top{,_active}.png`) and a side overlay for
those two as well; the forge hammer, the furnace and the rock crusher have
neither, so their models drop the up-overlay element and keep the hull's top
face.
"""

from __future__ import annotations

import json
import os
import zipfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAR = "/tmp/opencode/gtm-7.0.2.jar"

# (block suffix, GTM machine name, top overlay in the jar?, side overlay?)
MACHINES = [
    ("extractor", "extractor", True, True),
    ("compressor", "compressor", True, True),
    ("forge_hammer", "forge_hammer", False, False),
    ("furnace", "furnace", False, False),
    ("rock_crusher", "rock_crusher", False, False),
]

# GTM's `steam_<name>_bronze` crafting recipes (MetaTileEntityLoader).
CRAFTING = {
    "extractor": {
        "pattern": ["XXX", "PMG", "XXX"],
        "key": {
            "X": "gtceu:bronze_pipe_small_fluid",
            "P": "#gtceu:pistons",
            "M": "gtceu:bronze_hull",
            "G": "minecraft:glass",
        },
    },
    "forge_hammer": {
        "pattern": ["XPX", "XMX", "XAX"],
        "key": {
            "X": "gtceu:bronze_pipe_small_fluid",
            "P": "#gtceu:pistons",
            "M": "gtceu:bronze_hull",
            "A": "minecraft:anvil",
        },
    },
    "compressor": {
        "pattern": ["XXX", "PMP", "XXX"],
        "key": {
            "X": "gtceu:bronze_pipe_small_fluid",
            "P": "#gtceu:pistons",
            "M": "gtceu:bronze_hull",
        },
    },
    "furnace": {
        "pattern": ["XXX", "XMX", "XFX"],
        "key": {
            "X": "gtceu:bronze_pipe_small_fluid",
            "M": "gtceu:bricked_bronze_hull",
            "F": "minecraft:furnace",
        },
    },
    "rock_crusher": {
        "pattern": ["PXP", "XMX", "DXD"],
        "key": {
            "P": "#gtceu:pistons",
            "X": "gtceu:bronze_pipe_small_fluid",
            "M": "gtceu:bronze_hull",
            "D": "minecraft:diamond",
        },
    },
}


def write(rel: str, data: str | bytes) -> None:
    path = os.path.join(REPO, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    mode = "wb" if isinstance(data, bytes) else "w"
    with open(path, mode, **({} if isinstance(data, bytes) else {"encoding": "utf-8"})) as fh:
        fh.write(data)
    print("wrote", rel)


def write_json(rel: str, obj: object) -> None:
    write(rel, json.dumps(obj, indent=2) + "\n")


def carry(jar: zipfile.ZipFile, src: str, dst: str) -> None:
    write(dst, jar.read(src))


def main() -> None:
    jar = zipfile.ZipFile(JAR)
    mixer_model = json.load(
        open(os.path.join(REPO, "assets/gtceu/models/block/machine/lv_mixer.json"))
    )

    for suffix, gtm_name, has_top, has_side in MACHINES:
        machine = f"lp_steam_{suffix}"

        # -- block declaration, as the port's other machines carry it --------
        write_json(
            f"data/gtceu/sunrise/block/{machine}.json",
            {
                "default_state": {"facing": "north", "recipe_logic_status": "idle"},
                "item": True,
                "properties": {
                    "explosion_resistance": 6.0,
                    "hardness": 3.0,
                    "requires_tool": True,
                    "sounds": "minecraft:iron_block",
                },
                "state_properties": {
                    "facing": {
                        "type": "enum",
                        "values": ["north", "east", "south", "west"],
                    },
                    "recipe_logic_status": {
                        "type": "enum",
                        "values": ["idle", "working"],
                    },
                },
                "template": "minecraft:stone",
            },
        )

        # -- blockstate: facing x recipe_logic_status, the jar's rotations ---
        rot = {"north": None, "east": 90, "south": 180, "west": 270}
        variants = {}
        for face, y in rot.items():
            for status in ("idle", "working"):
                model = f"gtceu:block/machine/{machine}" + (
                    "_active" if status == "working" else ""
                )
                entry: dict[str, object] = {"model": model}
                if y is not None:
                    entry["y"] = y
                variants[f"facing={face},recipe_logic_status={status}"] = entry
        write_json(f"assets/gtceu/blockstates/{machine}.json", {"variants": variants})

        # -- block models: GT's bricked-bronze hull with the machine's
        # overlays on GT's own protruding cube. The extractor's and the
        # compressor's jars also carry a top and a side overlay; the other
        # three drop the up-overlay element and keep the hull's top face.
        for active in (False, True):
            model = json.loads(json.dumps(mixer_model))
            suffix_active = "_active" if active else ""
            tex = model["textures"]
            for key, part in (
                ("bottom", "bottom"),
                ("side", "side"),
                ("top", "top"),
                ("particle", "side"),
            ):
                tex[key] = f"gtceu:block/casings/steam/bricked_bronze/{part}"
            tex["north"] = f"gtceu:block/machines/{gtm_name}/overlay_front{suffix_active}"
            if has_side:
                # GT draws the side overlays on the same protruding cube as
                # the front, in the jar's `machine/template/sided` template.
                for face in ("east", "west"):
                    model["elements"][1]["faces"][face] = {
                        "uv": [0, 0, 16, 16],
                        "texture": f"#{face}",
                        "cullface": face,
                    }
                    tex[face] = (
                        f"gtceu:block/machines/{gtm_name}/overlay_side{suffix_active}"
                    )
            if has_top:
                tex["up"] = f"gtceu:block/machines/{gtm_name}/overlay_top{suffix_active}"
            else:
                model["elements"] = model["elements"][:2]
                tex["up"] = "gtceu:block/casings/steam/bricked_bronze/top"
            name = machine + suffix_active
            write_json(f"assets/gtceu/models/block/machine/{name}.json", model)
            # -- the machine's overlays, from the jar -------------------------
            parts = ["overlay_front"]
            if has_top:
                parts.append("overlay_top")
            if has_side:
                parts.append("overlay_side")
            for part in parts:
                png = f"assets/gtceu/textures/block/machines/{gtm_name}/{part}{suffix_active}.png"
                carry(jar, png, png)
                # The jar animates the compressor's working side overlay; the
                # port carries an animation where the jar carries one.
                mcmeta = png + ".mcmeta"
                if mcmeta in jar.namelist():
                    carry(jar, mcmeta, mcmeta)

        # -- item model and declaration, as the port's other machines carry --
        write_json(
            f"assets/gtceu/models/item/{machine}.json",
            {"parent": f"gtceu:block/machine/{machine}"},
        )
        write_json(
            f"assets/gtceu/items/{machine}.json",
            {"model": {"model": f"gtceu:item/{machine}", "type": "minecraft:model"}},
        )

        # -- loot table, as the port's other machine blocks carry ------------
        write_json(
            f"data/gtceu/loot_table/blocks/{machine}.json",
            {
                "pools": [
                    {
                        "bonus_rolls": 0.0,
                        "condition": {"type": "minecraft:survives_explosion"},
                        "entries": [
                            {
                                "name": f"gtceu:{machine}",
                                "type": "minecraft:item",
                            }
                        ],
                        "rolls": 1.0,
                    }
                ],
                "random_sequence": f"gtceu:blocks/{machine}",
                "type": "minecraft:block",
            },
        )

        # -- the crafting recipe: GTM's steam_<name>_bronze ------------------
        recipe = CRAFTING[suffix]
        write_json(
            f"data/gtceu/recipe/{machine}.json",
            {
                "type": "minecraft:crafting_shaped",
                "category": "redstone",
                "key": recipe["key"],
                "pattern": recipe["pattern"],
                "result": {"id": f"gtceu:{machine}"},
            },
        )

    # -- lang: merge into the existing file, never overwrite -----------------
    lang_path = os.path.join(REPO, "assets/gtceu/lang/en_us.json")
    with open(lang_path, encoding="utf-8") as fh:
        lang = json.load(fh)
    for suffix, _gtm_name, _has_top, _has_side in MACHINES:
        lang[f"block.gtceu.lp_steam_{suffix}"] = (
            f"Low Pressure Steam {suffix.replace('_', ' ').title()}"
        )
    write("assets/gtceu/lang/en_us.json", json.dumps(lang, indent=2) + "\n")


if __name__ == "__main__":
    main()