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

- the block declaration — a `PipeBlock` on the `minecraft:chorus_plant` template,
  joining `#gtceu:pipe_connections` (iron-block hardness 5 and resistance 6, as
  GTM's iron-block start), with `occludes: false` so a pipe never hides its
  neighbours' faces and a `thickness` for its outline and collision;
- a multipart blockstate and a core-plus-arms model set — GTM's pipe model is a
  dynamic shape with per-connection arms; the chorus template gives the pipe its
  six side properties, the engine joins each to a neighbouring pipe or to a block
  in the join tag, and the blockstate applies one arm model per joined side over
  an always-present core.
  The small pipe's arms are GT's 0.375 thickness (blocks 5..11), the normal's
  0.5 (4..12); the texture is the jar's grey `block/pipe/pipe_side.png` with GT
  bronze multiplied in, `src * c >> 8`, the same bake as the item's.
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

# The pipes' bronze, as assemble_steam.py bakes them: GT bronze 0xffc370
# read as RGB (the light bronze), `src * c >> 8`. The first cut misread the
# alpha-leading word and tinted the pipes rose-dark; the player asked for
# the lighter bronze, which is what both scripts carry now.
BRONZE = (0xFF, 0xC3, 0x70)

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


def tint_src(jar: zipfile.ZipFile, src: str) -> bytes:
    """A jar grey pipe sprite with GT bronze multiplied in, `src * c >> 8`."""
    from PIL import Image

    img = Image.open(io.BytesIO(jar.read(src)))
    img = img.convert("RGBA")
    px = img.load()
    for y in range(img.height):
        for x in range(img.width):
            r, g, b, a = px[x, y]
            px[x, y] = (r * BRONZE[0] >> 8, g * BRONZE[1] >> 8, b * BRONZE[2] >> 8, a)
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


def tint_side(jar: zipfile.ZipFile) -> bytes:
    """The block-side sprite, [`tint_src`] on the jar's `pipe_side.png`."""
    return tint_src(jar, "assets/gtceu/textures/block/pipe/pipe_side.png")


ALL_FACES = ("down", "up", "north", "south", "west", "east")

# The four side faces of each arm tube; the two caps (the face the arm joins and
# the one buried in the core) are left off so a joined pair meets without a
# duplicated face and the core closes the inner end.
ARM_SIDES = {
    "north": ("west", "east", "up", "down"),
    "south": ("west", "east", "up", "down"),
    "west": ("north", "south", "up", "down"),
    "east": ("north", "south", "up", "down"),
    "down": ("north", "south", "west", "east"),
    "up": ("north", "south", "west", "east"),
}


def _box(faces: dict, frm: tuple, to: tuple) -> dict:
    return {
        "elements": [{"faces": faces, "from": list(frm), "to": list(to)}],
        "textures": {"pipe": "gtceu:block/pipe/bronze_pipe_side"},
    }


def core_model(c: int) -> dict:
    """The pipe's centre cube, `c`..`16-c`, present in every state.

    No `cullface` on any face: a pipe face must never disappear because a
    neighbour block sits against it (the engine's cullface hid faces the
    player reported missing); a full neighbour hides the face anyway, and
    the pipe's own faces are inset or meet another pipe, so drawing them
    always costs nothing but hidden overdraw.
    """
    lo, hi = c, 16 - c
    faces = {name: {"texture": "#pipe"} for name in ALL_FACES}
    return _box(faces, (lo, lo, lo), (hi, hi, hi))


def arm_box(c: int, direction: str) -> tuple:
    """The arm's box: from the core's edge on `direction` out to that face."""
    lo, hi = c, 16 - c
    return {
        "north": ((lo, lo, 0), (hi, hi, lo)),
        "south": ((lo, lo, hi), (hi, hi, 16)),
        "west": ((0, lo, lo), (lo, hi, hi)),
        "east": ((hi, lo, lo), (16, hi, hi)),
        "down": ((lo, 0, lo), (hi, lo, hi)),
        "up": ((lo, hi, lo), (hi, 16, hi)),
    }[direction]


def arm_model(c: int, direction: str) -> dict:
    """One arm tube, drawn only where the blockstate joins that side.

    Four-sided like the core: no `cullface` (see [`core_model`]).
    """
    frm, to = arm_box(c, direction)
    faces = {name: {"texture": "#pipe"} for name in ARM_SIDES[direction]}
    return _box(faces, frm, to)


def pipe_blockstate(name: str) -> dict:
    """The multipart blockstate: the core always, one arm per joined side.

    The chorus-plant template gives the pipe its six side properties, which the
    engine keeps joined to each neighbouring pipe; each arm applies on its side.
    Vanilla multipart schema: a condition under "when", the model under "apply"
    (sunrise-assets blockstate.rs requires "apply.model" on every entry).
    """
    parts = [{"apply": {"model": f"gtceu:block/pipe/{name}_core"}}]
    parts += [
        {
            "when": {direction: True},
            "apply": {"model": f"gtceu:block/pipe/{name}_{direction}"},
        }
        for direction in ALL_FACES
    ]
    return {"multipart": parts}


def main() -> None:
    jar = zipfile.ZipFile(JAR)

    # -- the shared pipe-side texture, bronze-baked like the item's ---------
    side = os.path.join(REPO, "assets/gtceu/textures/block/pipe/bronze_pipe_side.png")
    os.makedirs(os.path.dirname(side), exist_ok=True)
    with open(side, "wb") as fh:
        fh.write(tint_side(jar))
    print("wrote assets/gtceu/textures/block/pipe/bronze_pipe_side.png")

    # -- the item sprites: both tiers on one bake ---------------------------
    # The steam increment baked the small pipe's item from `pipe_small_in.png`
    # with the port bronze; the normal pipe's item had been baked ad hoc with
    # a different tint, so the two tiers' items disagreed in colour. Both come
    # from here now, on the same constant as the block side and the machines.
    for tier, src in (
        ("small", "assets/gtceu/textures/block/pipe/pipe_small_in.png"),
        ("normal", "assets/gtceu/textures/block/pipe/pipe_normal_in.png"),
    ):
        item = os.path.join(REPO, f"assets/gtceu/textures/item/bronze_pipe_{tier}_fluid.png")
        os.makedirs(os.path.dirname(item), exist_ok=True)
        with open(item, "wb") as fh:
            fh.write(tint_src(jar, src))
        print(f"wrote assets/gtceu/textures/item/bronze_pipe_{tier}_fluid.png")

    for name, (_size, c) in PIPES.items():
        # -- the block: a PipeBlock on the chorus template, joining the pipes --
        write_json(
            f"data/gtceu/sunrise/block/{name}.json",
            {
                "default_state": {},
                "item": True,
                "template": "minecraft:chorus_plant",
                "connects_to": "#gtceu:pipe_connections",
                "thickness": 16 - 2 * c,
                "properties": {
                    "explosion_resistance": 6.0,
                    "hardness": 5.0,
                    "requires_tool": True,
                    "sounds": "minecraft:iron_block",
                    "occludes": False,
                },
            },
        )
        # The data-side item declaration goes: the block's `"item": true`
        # generates the item, as it does for the machines.
        remove(f"data/gtceu/sunrise/item/{name}.json")

        # -- the blockstate: multipart, the core plus one arm per joined side --
        write_json(
            f"assets/gtceu/blockstates/{name}.json",
            pipe_blockstate(name),
        )
        write_json(f"assets/gtceu/models/block/pipe/{name}_core.json", core_model(c))
        for direction in ALL_FACES:
            write_json(
                f"assets/gtceu/models/block/pipe/{name}_{direction}.json",
                arm_model(c, direction),
            )
        # The retired always-armed cross is replaced by the core + arms.
        remove(f"assets/gtceu/models/block/pipe/{name}.json")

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

    # -- the block tag the pipes join -----------------------------------------
    # GTM's `FluidPipeBlockEntity.canAttachTo` attaches a pipe side to any
    # neighbour with a fluid handler on that face (pipe-to-pipe joining is the
    # net's own); the engine's `connects_to` tag is the port's stand-in, so the
    # tag holds the pipes plus every fluid-handler block: the boiler, the
    # turbine, the eight steam machines and the pump (its water tank is the
    # handler GTM's pump carries on its output face).
    write_json(
        "data/gtceu/tags/block/pipe_connections.json",
        {
            "replace": False,
            "values": [
                "gtceu:bronze_pipe_small_fluid",
                "gtceu:bronze_pipe_normal_fluid",
                "gtceu:lp_steam_solid_boiler",
                "gtceu:lv_steam_turbine",
                "gtceu:lp_steam_macerator",
                "gtceu:lp_steam_alloy_smelter",
                "gtceu:lp_steam_extractor",
                "gtceu:lp_steam_compressor",
                "gtceu:lp_steam_forge_hammer",
                "gtceu:lp_steam_furnace",
                "gtceu:lp_steam_rock_crusher",
                "gtceu:lp_steam_pump",
            ],
        },
    )
    # The first cut's tag, superseded by the one above.
    remove("data/gtceu/tags/block/fluid_pipes.json")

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