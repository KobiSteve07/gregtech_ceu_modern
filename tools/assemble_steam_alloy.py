#!/usr/bin/env python3
"""Write the steam alloy smelter increment's content files for the Sunrise port.

Everything here is transcribed from GregTech CEu Modern 7.0.2 — the jar
(`gtceu-7.0.2.jar`) for ids, lang names and textures, the sparse source
clone of tag `v7.0.2-1.21.1` for the machine registration and the crafting
recipe — never invented. Re-runnable: existing lang entries are kept and
new keys merged in, every other file is rewritten verbatim.

The increment is the LP steam alloy smelter, GTM's second workable steam
machine:

- id `gtceu:lp_steam_alloy_smelter` (`GTMachines.STEAM_ALLOY_SMELTER`,
  registered through `registerSimpleSteamMachines("alloy_smelter",
  ALLOY_SMELTER_RECIPES)`, which builds `"steam_alloy_smelter"` with the
  LP/HP prefix the macerator also carries), lang name "Low Pressure Steam
  Alloy Smelter" from the jar.
- Crafting recipe: GTM's `steam_alloy_smelter_bronze`
  (`MetaTileEntityLoader`): `XXX / FMF / XXX` with `M` =
  `GTBlocks.BRONZE_BRICKS_HULL` — the `bronze_brick_casing` steam casing of
  the `bricked_bronze` material, a different block from the macerator's
  `BRONZE_HULL` — `X` = six bronze small fluid pipes, `F` = two vanilla
  furnaces (`Blocks.FURNACE`). The port names the new hull item
  `bronze_bricks_hull`, after GT's own `steam_casing_bricked_bronze` lang
  "Bricked Bronze Hull".
- The machine runs `ALLOY_SMELTER_RECIPES`: GTM's
  `MachineRecipeLoader.alloySmelterList` bronze entry, 3 copper + 1 tin →
  4 bronze **ingots** at 4 × 50 = 200 ticks, 16 EU/t. All four input-form
  variants (ingot+dust, dust+ingot, ingot+ingot, dust+dust) are registered
  with `ChemicalHelper.get(ingot, ...)` outputs, so the port's recipe table
  accepts copper dust or ingot × 3 and tin dust or ingot × 1 in any
  arrangement. The steam side: the 16-bucket tank, 1 mB/EU at low pressure
  and the ×2 `recipeModifier` live in the runtime (400 ticks, 16 mB a tick,
  6,400 mB an operation).
- Slot layout: two inputs and one output, following the port's mixer for
  the same 3+1 shape — GTM's exact alloy-smelter slot arrangement is not
  carried, as its venting cycle and tier cap are not (SOURCE.md).
- The block model is the LV casing cube with the jar's alloy smelter front
  overlay (`block/machines/alloy_smelter/overlay_front{,_active}.png`; the
  jar carries no top overlay for this machine), the same hull emulation as
  the port's other machines: GT renders steam machines on the steam hull.
- Fidelity fix: the macerator increment's `bronze_hull` item used the solid
  casing texture `machine_casing_bronze_plated_bricks.png`, but GTM's
  `bronze_machine_casing` (the macerator recipe's `BRONZE_HULL`) renders
  through `createSteamCasingModel("bronze")` — the jar's
  `block/casings/steam/bronze/` textures. This script repoints the item
  model at `casings/steam/bronze/side.png` and carries that texture, and
  carries `casings/steam/bricked_bronze/side.png` for the new hull.
"""

from __future__ import annotations

import json
import os
import zipfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAR = "/tmp/opencode/gtm-7.0.2.jar"

MACHINE = "lp_steam_alloy_smelter"
HULL = "bricked_bronze_hull"


def write(rel: str, data: str | bytes) -> None:
    path = os.path.join(REPO, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    mode = "wb" if isinstance(data, bytes) else "w"
    with open(path, mode, **({"encoding": "utf-8"} if not isinstance(data, bytes) else {})) as fh:
        fh.write(data)
    print("wrote", rel)


def write_json(rel: str, obj: object) -> None:
    write(rel, json.dumps(obj, indent=2) + "\n")


def carry(jar: zipfile.ZipFile, src: str, dst: str) -> None:
    write(dst, jar.read(src))


def main() -> None:
    jar = zipfile.ZipFile(JAR)

    # -- block declaration, as the port's other machines carry it -----------
    write_json(
        f"data/gtceu/sunrise/block/{MACHINE}.json",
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

    # -- blockstate: facing x recipe_logic_status, the jar's rotations ----
    rot = {"north": None, "east": 90, "south": 180, "west": 270}
    variants = {}
    for face, y in rot.items():
        for status in ("idle", "working"):
            model = f"gtceu:block/machine/{MACHINE}" + (
                "_active" if status == "working" else ""
            )
            entry: dict[str, object] = {"model": model}
            if y is not None:
                entry["y"] = y
            variants[f"facing={face},recipe_logic_status={status}"] = entry
    write_json(f"assets/gtceu/blockstates/{MACHINE}.json", {"variants": variants})

    # -- block models: the LV casing cube with the alloy smelter's front
    # overlay. The jar carries no top overlay for this machine, so the mixer
    # model's up-overlay element goes and the up face keeps the LV casing.
    mixer_model = json.load(
        open(os.path.join(REPO, "assets/gtceu/models/block/machine/lv_mixer.json"))
    )
    for suffix in ("", "_active"):
        model = json.loads(json.dumps(mixer_model))
        # Drop the up-overlay element (the third), keep the casing cube and
        # the north overlay.
        model["elements"] = model["elements"][:2]
        tex = model["textures"]
        # GT's own hull for the LP steam alloy smelter: bricked bronze, the
        # parent of the jar's `lp_steam_alloy_smelter` model — not the LV
        # casing. The jar carries no top overlay, so the up face is the
        # hull's own top.
        for key, part in (
            ("bottom", "bottom"),
            ("side", "side"),
            ("top", "top"),
            ("up", "top"),
            ("particle", "side"),
        ):
            tex[key] = f"gtceu:block/casings/steam/bricked_bronze/{part}"
        tex["north"] = (
            f"gtceu:block/machines/alloy_smelter/overlay_front{suffix}"
        )
        write_json(f"assets/gtceu/models/block/machine/{MACHINE}{suffix}.json", model)
    write_json(
        f"assets/gtceu/models/item/{MACHINE}.json",
        {"parent": f"gtceu:block/machine/{MACHINE}"},
    )
    write_json(
        f"assets/gtceu/items/{MACHINE}.json",
        {"model": {"model": f"gtceu:item/{MACHINE}", "type": "minecraft:model"}},
    )

    # -- loot table, as the port's other machine blocks carry ---------------
    write_json(
        f"data/gtceu/loot_table/blocks/{MACHINE}.json",
        {
            "pools": [
                {
                    "bonus_rolls": 0.0,
                    "condition": {"type": "minecraft:survives_explosion"},
                    "entries": [
                        {
                            "name": f"gtceu:{MACHINE}",
                            "type": "minecraft:item",
                        }
                    ],
                    "rolls": 1.0,
                }
            ],
            "random_sequence": f"gtceu:blocks/{MACHINE}",
            "type": "minecraft:block",
        },
    )

    # -- the crafting recipe: GTM's steam_alloy_smelter_bronze -------------
    write_json(
        f"data/gtceu/recipe/{MACHINE}.json",
        {
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": {
                "X": "gtceu:bronze_pipe_small_fluid",
                "F": "minecraft:furnace",
                "M": f"gtceu:{HULL}",
            },
            "pattern": ["XXX", "FMF", "XXX"],
            "result": {"id": f"gtceu:{MACHINE}"},
        },
    )

    # -- the bricked bronze hull: GTM's bronze_brick_casing steam casing ----
    write_json(
        f"data/gtceu/sunrise/item/{HULL}.json",
        {"template": "minecraft:iron_ingot"},
    )
    write_json(
        f"assets/gtceu/items/{HULL}.json",
        {"model": {"model": f"gtceu:item/{HULL}", "type": "minecraft:model"}},
    )
    write_json(
        f"assets/gtceu/models/item/{HULL}.json",
        {
            "parent": "minecraft:block/cube_all",
            "textures": {"all": "gtceu:block/casings/steam/bricked_bronze/side"},
        },
    )
    carry(
        jar,
        "assets/gtceu/textures/block/casings/steam/bricked_bronze/side.png",
        "assets/gtceu/textures/block/casings/steam/bricked_bronze/side.png",
    )

    # -- the machine's front overlays, carried from the jar ----------------
    carry(
        jar,
        "assets/gtceu/textures/block/machines/alloy_smelter/overlay_front.png",
        "assets/gtceu/textures/block/machines/alloy_smelter/overlay_front.png",
    )
    carry(
        jar,
        "assets/gtceu/textures/block/machines/alloy_smelter/overlay_front_active.png",
        "assets/gtceu/textures/block/machines/alloy_smelter/overlay_front_active.png",
    )

    # -- fidelity fix: the bronze hull's real steam-casing texture ---------
    # GTM's bronze_machine_casing (the macerator recipe's BRONZE_HULL)
    # renders through createSteamCasingModel("bronze"), i.e. the jar's
    # casings/steam/bronze textures; the macerator increment approximated it
    # with the solid plated-bricks casing. Repoint the item model.
    carry(
        jar,
        "assets/gtceu/textures/block/casings/steam/bronze/side.png",
        "assets/gtceu/textures/block/casings/steam/bronze/side.png",
    )
    write_json(
        "assets/gtceu/models/item/bronze_hull.json",
        {
            "parent": "minecraft:block/cube_all",
            "textures": {"all": "gtceu:block/casings/steam/bronze/side"},
        },
    )

    # -- lang: merge into the existing file, never overwrite ----------------
    lang_path = os.path.join(REPO, "assets/gtceu/lang/en_us.json")
    with open(lang_path, encoding="utf-8") as fh:
        lang = json.load(fh)
    lang.update(
        {
            # the jar's own name
            f"block.gtceu.{MACHINE}": "Low Pressure Steam Alloy Smelter",
            # the jar's steam_casing_bricked_bronze lang, matching the port's
            # "<material> Hull" naming for bronze_hull
            f"item.gtceu.{HULL}": "Bricked Bronze Hull",
        }
    )
    write("assets/gtceu/lang/en_us.json", json.dumps(lang, indent=2) + "\n")


if __name__ == "__main__":
    main()