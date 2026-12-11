#!/usr/bin/env python3
"""Write the steam-tier increment's content files for the Sunrise port.

Everything here is transcribed from GregTech CEu Modern 7.0.2 — the jar
(`gtceu-7.0.2.jar`) for ids, lang names and textures, the sparse source
clone of tag `v7.0.2-1.21.1` for the machine registration and the crafting
recipe — never invented. Re-runnable: existing lang entries are kept and
new keys merged in, every other file is rewritten verbatim.

The increment is the LP steam macerator, GTM's first workable steam machine:

- id `gtceu:lp_steam_macerator` (`GTMachines.STEAM_MACERATOR`, registered
  through `registerSteamMachines` with `SimpleSteamMachine::new`), lang
  name "Low Pressure Steam Macerator" from the jar.
- Crafting recipe: GTM's `steam_macerator_bronze` (`MetaTileEntityLoader`):
  `DXD / XMX / PXP` with `M` = the bronze hull, `X` = bronze small fluid
  pipes, `P` = pistons (`CustomTags.PISTONS`, a GT "added vanilla" tag the
  port emulates as `#gtceu:pistons`), `D` = diamonds.
- The machine runs `MACERATOR_RECIPES` like its electric cousin, so no new
  recipe table is needed; the steam side lives in the runtime.
- Two new component items the recipe needs: `bronze_pipe_small_fluid`
  (texture from the jar's `block/pipe/pipe_small_in.png`, tinted with GT
  bronze `0xffc370` by `src * c >> 8`, the same bake as the normal pipe)
  and `bronze_hull` (GT has no hull item texture — the hull blocks render
  through a tiered overlay — so the item model is a cube of the jar's real
  bronze casing texture, `machine_casing_bronze_plated_bricks.png`, an
  emulation recorded in SOURCE.md).
- The block model reuses the electric macerator's cube and its front and top
  overlays, but on GT's bricked-bronze hull — the `casings/steam/bricked_bronze`
  parent of the jar's own LP steam machine models — not the LV casing.
"""

from __future__ import annotations

import io
import json
import os
import zipfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAR = "/tmp/opencode/gtm-7.0.2.jar"

MACHINE = "lp_steam_macerator"
BRONZE = (0xFF, 0xC3, 0x70)  # GT bronze 0xffc370 read as RGB — the light bronze


def write(rel: str, text: str) -> None:
    path = os.path.join(REPO, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)
    print("wrote", rel)


def write_json(rel: str, obj: object) -> None:
    write(rel, json.dumps(obj, indent=2) + "\n")


def tint_pipe(jar: zipfile.ZipFile, src: str) -> bytes:
    """The jar's grey pipe sprite with GT bronze multiplied in, `src * c >> 8`."""
    from PIL import Image

    img = Image.open(io.BytesIO(jar.read(src))).convert("RGBA")
    px = img.load()
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = px[x, y]
            px[x, y] = (r * BRONZE[0] >> 8, g * BRONZE[1] >> 8, b * BRONZE[2] >> 8, a)
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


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

    # -- blockstate: facing x recipe_logic_status, the jar's rotations -----
    rot = {"north": None, "east": 90, "south": 180, "west": 270}
    variants = {}
    for face, y in rot.items():
        for status in ("idle", "working"):
            model = f"gtceu:block/machine/{MACHINE}" + ("_active" if status == "working" else "")
            entry: dict[str, object] = {"model": model}
            if y is not None:
                entry["y"] = y
            variants[f"facing={face},recipe_logic_status={status}"] = entry
    write_json(f"assets/gtceu/blockstates/{MACHINE}.json", {"variants": variants})

    # -- block models: the electric macerator's cube (steam hull not carried)
    macerator_model = json.load(
        open(os.path.join(REPO, "assets/gtceu/models/block/machine/lv_macerator.json"))
    )
    for suffix in ("", "_active"):
        model = json.loads(json.dumps(macerator_model))
        # GT's own hull for the LP steam macerator: bricked bronze, the
        # `casings/steam/bricked_bronze` parent of the jar's model — not the
        # electric macerator's LV casing. The front and top overlays stay.
        tex = model["textures"]
        for key, part in (
            ("bottom", "bottom"),
            ("side", "side"),
            ("top", "top"),
            ("particle", "side"),
        ):
            tex[key] = f"gtceu:block/casings/steam/bricked_bronze/{part}"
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

    # -- the crafting recipe: GTM's steam_macerator_bronze ------------------
    write_json(
        f"data/gtceu/recipe/{MACHINE}.json",
        {
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": {
                "D": "minecraft:diamond",
                "X": "gtceu:bronze_pipe_small_fluid",
                "P": "#gtceu:pistons",
                "M": "gtceu:bronze_hull",
            },
            "pattern": ["DXD", "XMX", "PXP"],
            "result": {"id": f"gtceu:{MACHINE}"},
        },
    )

    # -- the piston tag GT's recipe ingredient resolves through -------------
    write_json(
        "data/gtceu/tags/item/pistons.json",
        {
            "replace": False,
            "values": ["minecraft:piston", "minecraft:sticky_piston"],
        },
    )

    # -- bronze small fluid pipe --------------------------------------------
    # No data-side item declaration: the pipe increment (3f026d1) dropped
    # those and generates the item from the block instead.
    write_json(
        "assets/gtceu/items/bronze_pipe_small_fluid.json",
        {
            "model": {
                "model": "gtceu:item/bronze_pipe_small_fluid",
                "type": "minecraft:model",
            }
        },
    )
    write_json(
        "assets/gtceu/models/item/bronze_pipe_small_fluid.json",
        {
            "parent": "minecraft:item/generated",
            "textures": {"layer0": "gtceu:item/bronze_pipe_small_fluid"},
        },
    )
    pipe_png = tint_pipe(jar, "assets/gtceu/textures/block/pipe/pipe_small_in.png")
    path = os.path.join(REPO, "assets/gtceu/textures/item/bronze_pipe_small_fluid.png")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as fh:
        fh.write(pipe_png)
    print("wrote assets/gtceu/textures/item/bronze_pipe_small_fluid.png")

    # -- bronze hull: cube of the jar's real bronze casing texture ----------
    write_json(
        "data/gtceu/sunrise/item/bronze_hull.json",
        {"template": "minecraft:iron_ingot"},
    )
    write_json(
        "assets/gtceu/items/bronze_hull.json",
        {"model": {"model": "gtceu:item/bronze_hull", "type": "minecraft:model"}},
    )
    write_json(
        "assets/gtceu/models/item/bronze_hull.json",
        {
            "parent": "minecraft:block/cube_all",
            "textures": {"all": "gtceu:block/casings/solid/machine_casing_bronze_plated_bricks"},
        },
    )
    hull_png = jar.read(
        "assets/gtceu/textures/block/casings/solid/machine_casing_bronze_plated_bricks.png"
    )
    path = os.path.join(
        REPO, "assets/gtceu/textures/block/casings/solid/machine_casing_bronze_plated_bricks.png"
    )
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "wb") as fh:
        fh.write(hull_png)
    print("wrote assets/gtceu/textures/block/casings/solid/machine_casing_bronze_plated_bricks.png")

    # -- lang: merge into the existing file, never overwrite ----------------
    lang_path = os.path.join(REPO, "assets/gtceu/lang/en_us.json")
    with open(lang_path, encoding="utf-8") as fh:
        lang = json.load(fh)
    new = {
        f"block.gtceu.{MACHINE}": "Low Pressure Steam Macerator",  # the jar's own name
        "item.gtceu.bronze_pipe_small_fluid": "Small Bronze Fluid Pipe",  # tagprefix.pipe_small_fluid
        "item.gtceu.bronze_hull": "Bronze Machine Hull",  # port naming, GT carries no lang for it
    }
    lang.update(new)
    write("assets/gtceu/lang/en_us.json", json.dumps(lang, indent=2) + "\n")


if __name__ == "__main__":
    main()