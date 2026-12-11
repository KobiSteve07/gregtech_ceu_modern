#!/usr/bin/env python3
"""The fluid-pipe increment: the two bronze fluid pipes as placeable blocks.

GTM registers a pipe block per material and size
(`GTMaterialBlocks.registerFluidPipeBlock`: `"%s_%s_fluid_pipe"`, iron-block
properties, metal-pipe sounds). This port does not carry the material system,
and its machine recipes already consume `gtceu:bronze_pipe_small_fluid` and
`gtceu:bronze_pipe_normal_fluid` as ingredient ids (GTM's `pipeSmallFluid` /
`pipeNormalFluid` tag-prefix items) — so the port makes those two ids the
pipe blocks themselves, one id per pipe, and records the merge as a deviation.

What the increment writes, per pipe (small and normal):

- the block declaration (no block properties: a pipe has no facing and no
  status; iron-block hardness 5 and resistance 6, as GTM's iron-block start),
- a one-variant blockstate and a three-box cross model — GTM's pipe model is
  a dynamic shape with per-connection arms; the port's pipe connects to every
  adjacent handler and pipe, so the always-armed cross is the shape it always
  shows. The small pipe's arms are GT's 0.375 thickness (blocks 5..11), the
  normal's 0.5 (4..12); the texture is the jar's grey `block/pipe/pipe_side.png`
  with GT bronze multiplied in, `src * c >> 8`, the same bake as the item's.
- the loot table (the pipe drops itself — GTM's `noLootTable` returns the
  material through the material system, which this port does not carry),
- the crafting recipes, GTM's own vanilla fallbacks from `PipeRecipeHandler`
  (the extruder routes need the shape extruders this port does not carry):
  `small_bronze_pipe` is `"wXh"` — wrench, plate, hammer — and
  `medium_bronze_pipe` is `"XXX" / "w h"`; the tool symbols are GTM's
  `GTToolType` wrench and hammer tags, so this adds the wrench tag beside the
  port's hammer tag.

The item definitions, item models and item textures already exist (the steam
increment baked them); the data-side item declarations go away here, because
`"item": true` on the block generates the item.
"""

from __future__ import annotations

import io
import json
import os
import zipfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAR = "/tmp/opencode/gtm-7.0.2.jar"

# The port's bronze for pipes, as assemble_steam.py bakes them: GT bronze
# 0xffc370's channels, `src * c >> 8`.
BRONZE = (0xC3, 0x70, 0x70)

PIPES = {
    # id suffix: (GTM size name, arm half-thickness in sixteenths)
    "bronze_pipe_small_fluid": ("small", 5),
    "bronze_pipe_normal_fluid": ("normal", 4),
}


def write(rel: str, text: str) -> None:
    path = os.path.join(REPO, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8") as fh:
        fh.write(text)
    print("wrote", rel)


def write_json(rel: str, obj: object) -> None:
    write(rel, json.dumps(obj, indent=2) + "\n")


def remove(rel: str) -> None:
    path = os.path.join(REPO, rel)
    if os.path.exists(path):
        os.remove(path)
        print("removed", rel)


def tint_side(jar: zipfile.ZipFile) -> bytes:
    """The jar's grey pipe-side texture with GT bronze multiplied in."""
    from PIL import Image

    img = Image.open(io.BytesIO(jar.read("assets/gtceu/textures/block/pipe/pipe_side.png")))
    img = img.convert("RGBA")
    px = img.load()
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = px[x, y]
            px[x, y] = (r * BRONZE[0] >> 8, g * BRONZE[1] >> 8, b * BRONZE[2] >> 8, a)
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


def cross_model(c: int) -> dict:
    """The three-box cross: one full-length arm per axis, `c`..`16-c` thick."""
    lo, hi = c, 16 - c
    arms = [
        ((0, lo, lo), (16, hi, hi)),
        ((lo, 0, lo), (hi, 16, hi)),
        ((lo, lo, 0), (hi, hi, 16)),
    ]
    faces = {}
    for name, cull in (
        ("down", "down"),
        ("up", "up"),
        ("north", "north"),
        ("south", "south"),
        ("west", "west"),
        ("east", "east"),
    ):
        faces[name] = {"cullface": cull, "texture": "#pipe"}
    return {
        "elements": [{"faces": dict(faces), "from": list(a), "to": list(b)} for a, b in arms],
        "textures": {"pipe": "gtceu:block/pipe/bronze_pipe_side"},
    }


def main() -> None:
    jar = zipfile.ZipFile(JAR)

    # -- the shared pipe-side texture, bronze-baked like the item's ---------
    side = os.path.join(REPO, "assets/gtceu/textures/block/pipe/bronze_pipe_side.png")
    os.makedirs(os.path.dirname(side), exist_ok=True)
    with open(side, "wb") as fh:
        fh.write(tint_side(jar))
    print("wrote assets/gtceu/textures/block/pipe/bronze_pipe_side.png")

    for name, (_size, c) in PIPES.items():
        # -- the block: no properties, the item generated from it -----------
        write_json(
            f"data/gtceu/sunrise/block/{name}.json",
            {
                "default_state": {},
                "item": True,
                "properties": {
                    "explosion_resistance": 6.0,
                    "hardness": 5.0,
                    "requires_tool": True,
                    "sounds": "minecraft:iron_block",
                },
                "template": "minecraft:stone",
            },
        )
        # The data-side item declaration goes: the block's `"item": true`
        # generates the item, as it does for the machines.
        remove(f"data/gtceu/sunrise/item/{name}.json")

        # -- the blockstate: one variant, the cross --------------------------
        write_json(
            f"assets/gtceu/blockstates/{name}.json",
            {"variants": {"": {"model": f"gtceu:block/pipe/{name}"}}},
        )
        write_json(f"assets/gtceu/models/block/pipe/{name}.json", cross_model(c))

        # -- the loot: the pipe drops itself ---------------------------------
        write_json(
            f"data/gtceu/loot_table/blocks/{name}.json",
            {
                "pools": [
                    {
                        "bonus_rolls": 0.0,
                        "condition": {"type": "minecraft:survives_explosion"},
                        "entries": [{"name": f"gtceu:{name}", "type": "minecraft:item"}],
                        "rolls": 1.0,
                    }
                ],
                "random_sequence": f"gtceu:blocks/{name}",
                "type": "minecraft:block",
            },
        )

    # -- the recipes: GTM's vanilla fallbacks, tool symbols as tags ---------
    write_json(
        "data/gtceu/recipe/small_bronze_pipe.json",
        {
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": {
                "w": "#gtceu:crafting_tools/wrench",
                "X": "gtceu:bronze_plate",
                "h": "#gtceu:crafting_tools/hammer",
            },
            "pattern": ["wXh"],
            "result": {"id": "gtceu:bronze_pipe_small_fluid"},
        },
    )
    write_json(
        "data/gtceu/recipe/medium_bronze_pipe.json",
        {
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": {
                "w": "#gtceu:crafting_tools/wrench",
                "X": "gtceu:bronze_plate",
                "h": "#gtceu:crafting_tools/hammer",
            },
            "pattern": ["XXX", "w h"],
            "result": {"id": "gtceu:bronze_pipe_normal_fluid"},
        },
    )

    # -- the wrench tag, beside the port's hammer tag ------------------------
    write_json(
        "data/gtceu/tags/item/crafting_tools/wrench.json",
        {"replace": False, "values": ["gtceu:bronze_wrench", "gtceu:iron_wrench"]},
    )

    # -- the lang: the blocks wear the items' names --------------------------
    lang_path = os.path.join(REPO, "assets/gtceu/lang/en_us.json")
    with open(lang_path, encoding="utf-8") as fh:
        lang = json.load(fh)
    lang.update(
        {
            "block.gtceu.bronze_pipe_small_fluid": "Small Bronze Fluid Pipe",
            "block.gtceu.bronze_pipe_normal_fluid": "Normal Bronze Fluid Pipe",
        }
    )
    write("assets/gtceu/lang/en_us.json", json.dumps(lang, indent=2) + "\n")


if __name__ == "__main__":
    main()