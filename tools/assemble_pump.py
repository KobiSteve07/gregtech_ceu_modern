#!/usr/bin/env python3
"""Write the LP steam pump's content files for the Sunrise port.

GTM 7.0.2 carries no steam pump: its pumps are the electric `PumpMachine`
(`common/machine/electric/PumpMachine.java` — a radius scan over fluid source
blocks, a 16-bucket-per-tier `IO.OUT` cache, auto-output to the front face, one
pump per 80-tick cycle at LV) and the primitive pump multiblock. This port
answers the request for a steam pump by grounding one in GTM's electric pump's
behaviour, in the `lp_steam` family the port already carries:

- `gtceu:lp_steam_pump`, lang "Low Pressure Steam Pump" in the family's
  naming.
- Two 16-bucket tanks: the steam input (the family's `IO.IN` steam tank) and
  the water output (GTM's pump cache, 16 buckets at tier one, `IO.OUT`).
- One pump per 80-tick cycle (`PUMP_SPEED_BASE` 80, cycle `max(20, 80)` at LV,
  one pump per cycle): each pump spends the block below the pump — GTM drains
  the source and sets it to air — for one bucket of water, at the family's
  1 mB/EU conversion of GTM's 32 EU per LV pump operation.
- Auto-output every tick to the face the pump's `facing` names, as GTM's
  `cache.exportToNearby(getOutputFacingFluids())` does.

The model is GT's bricked-bronze hull with the jar's one pump overlay,
`block/overlay/machine/overlay_adv_pump.png` (the jar carries no active or
emissive variant, so the working model draws the same face), on GT's
protruding overlay cube. The crafting recipe is the port's reconstruction —
the jar ships no machine recipe JSON — in GTM's pipe-heavy fluid-machine shape
on the port's bronze item set: three small fluid pipes, two glass and the
hull, two screws and a piston.

The zero-slot menu (`data/gtceu/sunrise/menu/machine_0.json`) gives the pump a
screen of its two tank gauges; the engine's own menu fixtures carry
`{"slots": 0, "data_slots": N}` declarations.

Re-runnable: existing lang entries are kept and new keys merged in, every
other file is rewritten verbatim.
"""

from __future__ import annotations

import json
import os
import zipfile

REPO = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
JAR = "/tmp/opencode/gtm-7.0.2.jar"

MACHINE = "lp_steam_pump"

# GTM's pump overlay, the one the jar carries for the pump machines.
OVERLAY_SRC = "assets/gtceu/textures/block/overlay/machine/overlay_adv_pump.png"
OVERLAY_DST = "assets/gtceu/textures/block/machines/pump/overlay_front.png"

# The port's reconstruction of a GTM-style pump recipe: the primitive pump's
# ingredient shape (pipes, a core, fittings) on the port's bronze item set.
RECIPE_KEY = {
    "X": "gtceu:bronze_pipe_small_fluid",
    "G": "minecraft:glass",
    "H": "gtceu:bronze_hull",
    "S": "gtceu:bronze_screw",
    "P": "#gtceu:pistons",
}
RECIPE_PATTERN = ["XXX", "GHG", "SPS"]


def write(rel: str, data: str | bytes) -> None:
    path = os.path.join(REPO, rel)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    mode = "wb" if isinstance(data, bytes) else "w"
    with open(path, mode, **({} if isinstance(data, bytes) else {"encoding": "utf-8"})) as fh:
        fh.write(data)
    print("wrote", rel)


def write_json(rel: str, obj: object) -> None:
    write(rel, json.dumps(obj, indent=2) + "\n")


def main() -> None:
    jar = zipfile.ZipFile(JAR)
    mixer_model = json.load(
        open(os.path.join(REPO, "assets/gtceu/models/block/machine/lv_mixer.json"))
    )

    # -- block declaration, as the port's other machines carry it --------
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

    # -- blockstate: facing x recipe_logic_status, the jar's rotations ---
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

    # -- block models: GT's bricked-bronze hull with the pump overlay on
    # GT's protruding cube. The jar carries no top or side overlay for the
    # pump, so the model keeps the hull's top face; no active overlay either,
    # so the working model draws the same front.
    for active in (False, True):
        model = json.loads(json.dumps(mixer_model))
        tex = model["textures"]
        for key, part in (
            ("bottom", "bottom"),
            ("side", "side"),
            ("top", "top"),
            ("particle", "side"),
        ):
            tex[key] = f"gtceu:block/casings/steam/bricked_bronze/{part}"
        tex["north"] = "gtceu:block/machines/pump/overlay_front"
        model["elements"] = model["elements"][:2]
        tex["up"] = "gtceu:block/casings/steam/bricked_bronze/top"
        name = MACHINE + ("_active" if active else "")
        write_json(f"assets/gtceu/models/block/machine/{name}.json", model)

    # -- the jar's pump overlay -------------------------------------------
    write(OVERLAY_DST, jar.read(OVERLAY_SRC))

    # -- item model and declaration, as the port's other machines carry --
    write_json(
        f"assets/gtceu/models/item/{MACHINE}.json",
        {"parent": f"gtceu:block/machine/{MACHINE}"},
    )
    write_json(
        f"assets/gtceu/items/{MACHINE}.json",
        {"model": {"model": f"gtceu:item/{MACHINE}", "type": "minecraft:model"}},
    )

    # -- loot table, as the port's other machine blocks carry ------------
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

    # -- the crafting recipe: the port's reconstruction -------------------
    write_json(
        f"data/gtceu/recipe/{MACHINE}.json",
        {
            "type": "minecraft:crafting_shaped",
            "category": "redstone",
            "key": RECIPE_KEY,
            "pattern": RECIPE_PATTERN,
            "result": {"id": f"gtceu:{MACHINE}"},
        },
    )

    # -- the zero-slot menu: the pump's screen is its two tank gauges. The
    # data slots are three, as the port's other menus carry, and the pump's
    # tick fills them `[water, steam, cycle]` — the screen reads the first two.
    write_json(
        "data/gtceu/sunrise/menu/machine_0.json",
        {"slots": 0, "data_slots": 3},
    )

    # -- lang: merge into the existing file, never overwrite -----------------
    lang_path = os.path.join(REPO, "assets/gtceu/lang/en_us.json")
    with open(lang_path, encoding="utf-8") as fh:
        lang = json.load(fh)
    lang[f"block.gtceu.{MACHINE}"] = "Low Pressure Steam Pump"
    write("assets/gtceu/lang/en_us.json", json.dumps(lang, indent=2) + "\n")


if __name__ == "__main__":
    main()
