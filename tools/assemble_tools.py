#!/usr/bin/env python3
"""Port GregTech CEu Modern 7.0.2's hand-tool progression into the slice.

Everything here is transcribed from the jar (or the 7.0.2 source it was built
from), never invented:

- the 16 per-material hand-tool types of `GTToolType` (the `Builder.of` default
  list minus the commented-out mallet/mortar/plunger, and minus the crowbar,
  whose only recipe is the dyeable one this slice cannot feed yet), each in
  bronze and iron — GT's two bottom tool materials (192 / 256 durability);
- the tool item models: the jar's own `models/item/tools/<type>.json`
  (`item/handheld` over the tool's handle/head/overlay layers), inlined per
  item because a 26.3 content mod has no cross-namespace model parent of its
  own to delegate to. GT tints its tool layers at render time
  (`IGTTool.tintColor`: layer 0 untinted — the handle is pre-coloured wood in
  the jar; layer 1 the material's main colour; layer 2 the secondary colour,
  falling back to the main). A 26.3 item model cannot name a runtime tint
  source, so the tintable layers are baked per material (`tint_png`, the same
  colour multiplication `bake_mask` uses) and each material's model names its
  own baked copies;
- the crafting recipes of `ToolRecipeHandler.processTool`, character for
  character. The lowercase tool symbols (`f`, `h`, `d`) are GT's tool-class
  tags (`gtceu:crafting_tools/<name>`, `VanillaRecipeHelper` defines them from
  `ToolHelper.getToolFromSymbol`); this port defines those tags over its own
  tools, so the progression is real: file and hammer come first, then
  everything else is crafted with a file and a hammer in the grid (wire
  cutters also want a screwdriver);
- the durability numbers of `GTMaterialItems.generateTool`:
  `(material durability * material multiplier) + (base * definition multiplier)
  - 1`, with the definition's `baseDurability = 0`, so
  `material durability * definition multiplier - 1`; the mining hammer, spade
  and scythe carry the 3x definition multiplier;
- the seven ingredient items the recipes need and the slice did not carry yet
  (bronze ingot/rod/screw, iron ingot/plate/rod/screw), baked from the jar's
  metallic mask triples with GT's own material colours (bronze 0xffc370,
  iron 0xeeeeee) the same way `bronze_plate.png` was: alpha-over
  base/secondary/overlay, then multiplied by the colour.

Run it from the port: `python3 tools/assemble_tools.py [--jar PATH]`.
"""
import argparse
import io
import json
import zipfile
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
NS = "gtceu"

DEFAULT_JARS = [
    ROOT.parents[1] / "ports" / "_shared" / "licence-cache" / "gtceu-1.21.1-7.0.2.jar",
    Path("/tmp/opencode/gtm-7.0.2.jar"),
]

# GT's material colours and tool stats: FirstDegreeMaterials bronze
# (0xffc370, 192 durability), ElementMaterials iron (0xeeeeee, 256). Both use
# the metallic icon set; both are harvest level 2 and carry the same 16 tool
# types (ToolProperty.Builder.of's default list).
MATERIALS = {
    "bronze": {"color": 0xffC370, "durability": 192, "iconset": "metallic"},
    "iron": {"color": 0xEEEEEE, "durability": 256, "iconset": "metallic"},
}

# The ingredient forms the recipes need, beyond the plate the slice carried:
# ingot, rod, screw. (The iron plate is new too; the bronze plate exists.)
INGREDIENT_FORMS = ["ingot", "rod", "screw"]

# tool type -> (vanilla template, durability multiplier from the definition,
# recipe pattern + key). Patterns and keys are `ToolRecipeHandler.processTool`
# verbatim; `f`/`h`/`d` are the tool symbols VanillaRecipeHelper resolves to
# `#gtceu:crafting_tools/<file|hammer|screwdriver>`. `P` plate, `I` ingot,
# `S` stick or rod (per recipe), `T` screw, `W` stick.
TOOLS = {
    "file": {
        "template": "minecraft:iron_nugget", "stack": 1, "mult": 1,
        "pattern": [" P ", " P ", " S "],
        "keys": {"P": "plate", "S": "stick"},
    },
    "hammer": {
        "template": "minecraft:iron_pickaxe", "stack": None, "mult": 1,
        "pattern": ["II ", "IIS", "II "],
        "keys": {"I": "ingot", "S": "stick"},
    },
    "sword": {
        "template": "minecraft:iron_sword", "stack": None, "mult": 1,
        "pattern": [" P ", "fPh", " S "],
        "keys": {"P": "plate", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "pickaxe": {
        "template": "minecraft:iron_pickaxe", "stack": None, "mult": 1,
        "pattern": ["PII", "fSh", " S "],
        "keys": {"P": "plate", "I": "ingot", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "shovel": {
        "template": "minecraft:iron_shovel", "stack": None, "mult": 1,
        "pattern": ["fPh", " S ", " S "],
        "keys": {"P": "plate", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "axe": {
        "template": "minecraft:iron_axe", "stack": None, "mult": 1,
        "pattern": ["PIh", "PS ", "fS "],
        "keys": {"P": "plate", "I": "ingot", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "hoe": {
        "template": "minecraft:iron_hoe", "stack": None, "mult": 1,
        "pattern": ["PIh", "fS ", " S "],
        "keys": {"P": "plate", "I": "ingot", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "scythe": {
        "template": "minecraft:iron_hoe", "stack": None, "mult": 3,
        "pattern": ["PPI", "fSh", " S "],
        "keys": {"P": "plate", "I": "ingot", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "mining_hammer": {
        "template": "minecraft:iron_pickaxe", "stack": None, "mult": 3,
        "pattern": ["PPf", "PPS", "PPh"],
        "keys": {"P": "plate", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "spade": {
        "template": "minecraft:iron_shovel", "stack": None, "mult": 3,
        "pattern": ["fPh", "PSP", " S "],
        "keys": {"P": "plate", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "saw": {
        "template": "minecraft:iron_axe", "stack": None, "mult": 1,
        "pattern": ["PPS", "fhS"],
        "keys": {"P": "plate", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "wrench": {
        "template": "minecraft:iron_nugget", "stack": 1, "mult": 1,
        "pattern": ["PhP", " P ", " P "],
        "keys": {"P": "plate", "h": "tag:hammer"},
    },
    "knife": {
        "template": "minecraft:iron_sword", "stack": None, "mult": 1,
        "pattern": ["fPh", " S "],
        "keys": {"P": "plate", "S": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "butchery_knife": {
        "template": "minecraft:iron_sword", "stack": None, "mult": 1,
        "pattern": ["PPf", "PP ", "Sh "],
        "keys": {"P": "plate", "S": "rod", "f": "tag:file", "h": "tag:hammer"},
    },
    "screwdriver": {
        "template": "minecraft:iron_nugget", "stack": 1, "mult": 1,
        "pattern": [" fS", " Sh", "W  "],
        "keys": {"S": "rod", "W": "stick", "f": "tag:file", "h": "tag:hammer"},
    },
    "wire_cutter": {
        "template": "minecraft:iron_nugget", "stack": 1, "mult": 1,
        "pattern": ["PfP", "hPd", "STS"],
        "keys": {"P": "plate", "T": "screw", "S": "rod", "f": "tag:file", "h": "tag:hammer", "d": "tag:screwdriver"},
    },
}

# GT's display names: registrate title-cases the item id ("Bronze Pickaxe").
def display_name(item_id: str) -> str:
    return " ".join(part.capitalize() for part in item_id.split("_"))


def find_jar(cli: str | None) -> Path:
    candidates = [Path(cli)] if cli else DEFAULT_JARS
    for path in candidates:
        if path.is_file():
            return path
    raise SystemExit(f"missing the jar; looked in: {', '.join(str(c) for c in candidates)}")


def bake_mask(jar: zipfile.ZipFile, iconset: str, form: str, color: int) -> Image.Image:
    """GT's material icon: alpha-over base, secondary, overlay, tinted with the
    material colour — the rule `bronze_plate.png` was baked with (verified
    pixel-for-pixel against it)."""
    base_path = f"assets/{NS}/textures/item/material_sets/{iconset}/{form}.png"
    layers = [jar.read(base_path)]
    for suffix in ("_secondary", "_overlay"):
        path = f"assets/{NS}/textures/item/material_sets/{iconset}/{form}{suffix}.png"
        try:
            layers.append(jar.read(path))
        except KeyError:
            pass
    out = Image.open(io.BytesIO(layers[0])).convert("RGBA")
    for layer in layers[1:]:
        layer_img = Image.open(io.BytesIO(layer)).convert("RGBA")
        out = Image.alpha_composite(out, layer_img)
    # multiply the tint into every pixel, alpha untouched
    px = out.load()
    r, g, b = (color >> 16) & 255, (color >> 8) & 255, color & 255
    for y in range(out.height):
        for x in range(out.width):
            pr, pg, pb, pa = px[x, y]
            px[x, y] = (pr * r // 255, pg * g // 255, pb * b // 255, pa)
    return out


def tint_png(data: bytes, color: int) -> bytes:
    """GT's runtime tool tint (`IGTTool.tintColor`), baked: multiply the
    material colour into a mask's RGB, alpha untouched — the same multiplication
    bake_mask ends with. GT tints its tool layers at render time (layer 0, the
    handle, is pre-coloured in the jar and stays verbatim; layer 1, the head,
    takes the material's main colour; layer 2, the overlay, would take the
    material's secondary colour if it had one — bronze and iron do not, so both
    take the main colour). A 26.3 item model cannot name a runtime tint source,
    so each material gets its own baked copies of the tintable layers."""
    img = Image.open(io.BytesIO(data)).convert("RGBA")
    px = img.load()
    r, g, b = (color >> 16) & 255, (color >> 8) & 255, color & 255
    for y in range(img.height):
        for x in range(img.width):
            pr, pg, pb, pa = px[x, y]
            px[x, y] = (pr * r // 255, pg * g // 255, pb * b // 255, pa)
    buf = io.BytesIO()
    img.save(buf, format="PNG")
    return buf.getvalue()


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

        def jar_json(relative: str):
            with jar.open(relative) as fh:
                return json.load(fh)

        # ---- the ingredient items (bronze plate already exists) ----
        for material, info in MATERIALS.items():
            forms = list(INGREDIENT_FORMS)
            if material == "iron":
                forms.append("plate")  # the bronze plate is already carried
            for form in forms:
                item_id = f"{material}_{form}"
                tex = f"assets/{NS}/textures/item/{item_id}.png"
                if (ROOT / tex).is_file() and material == "bronze" and form == "plate":
                    continue  # shipped, verified; do not touch
                img = bake_mask(jar, info["iconset"], form, info["color"])
                buf = io.BytesIO()
                img.save(buf, format="PNG")
                put(tex, buf.getvalue())
                put(f"assets/{NS}/models/item/{item_id}.json", json.dumps({
                    "parent": "minecraft:item/generated",
                    "textures": {"layer0": f"{NS}:item/{item_id}"},
                }, indent=2) + "\n")
                put(f"assets/{NS}/items/{item_id}.json", json.dumps({
                    "model": {"model": f"{NS}:item/{item_id}", "type": "minecraft:model"},
                }, indent=2) + "\n")
                put(f"data/{NS}/sunrise/item/{item_id}.json", json.dumps({
                    "template": "minecraft:iron_ingot",
                }, indent=2) + "\n")
                lang[f"item.{NS}.{item_id}"] = display_name(item_id)

        # ---- the tools ----
        # baked[(jar texture ref, material)] -> tinted PNG bytes, shared across
        # tool types that reference the same mask
        baked: dict[tuple[str, str], bytes] = {}
        for tool_type, spec in TOOLS.items():
            model_rel = f"assets/{NS}/models/item/tools/{tool_type}.json"
            if model_rel not in names:
                raise SystemExit(f"the jar has no {model_rel}")
            tool_model = jar_json(model_rel)
            # the jar's models name parents bare (`item/handheld`); this slice's
            # own models carry the explicit `minecraft:` namespace everywhere
            parent = tool_model.get("parent", "")
            if parent and ":" not in parent:
                tool_model["parent"] = f"minecraft:{parent}"
            # the layer textures travel byte for byte
            for tex_ref in tool_model.get("textures", {}).values():
                ns_name, _, path = tex_ref.partition(":")
                tex_rel = f"assets/{ns_name}/textures/{path}.png"
                if tex_rel not in names:
                    raise SystemExit(f"the jar has no {tex_rel}")
                put(tex_rel, jar.read(tex_rel))

            for material, info in MATERIALS.items():
                item_id = f"{material}_{tool_type}"
                durability = info["durability"] * spec["mult"] - 1
                # the jar's tool model, inlined per material: item/handheld over
                # GT's layers, with the tintable layers (1+: head and overlay)
                # baked with this material's colour; layer 0 (the pre-coloured
                # handle, or the void on a nugget-template tool) stays verbatim
                tinted_textures = {}
                for layer, tex_ref in tool_model.get("textures", {}).items():
                    if not layer.startswith("layer"):
                        tinted_textures[layer] = tex_ref
                        continue
                    try:
                        layer_index = int(layer[len("layer"):])
                    except ValueError:
                        tinted_textures[layer] = tex_ref
                        continue
                    if layer_index == 0:
                        tinted_textures[layer] = tex_ref
                        continue
                    ns_name, _, path = tex_ref.partition(":")
                    base = path.rsplit("/", 1)[-1]
                    out_name = f"{base}_{material}"
                    cache_key = (tex_ref, material)
                    if cache_key not in baked:
                        src_rel = f"assets/{ns_name}/textures/{path}.png"
                        if src_rel not in names:
                            raise SystemExit(f"the jar has no {src_rel}")
                        baked[cache_key] = tint_png(jar.read(src_rel), info["color"])
                    put(f"assets/{NS}/textures/item/tools/{out_name}.png",
                        baked[cache_key])
                    tinted_textures[layer] = f"{NS}:item/tools/{out_name}"
                material_model = dict(tool_model, textures=tinted_textures)
                put(f"assets/{NS}/models/item/{item_id}.json",
                    json.dumps(material_model, indent=2) + "\n")
                put(f"assets/{NS}/items/{item_id}.json", json.dumps({
                    "model": {"model": f"{NS}:item/{item_id}", "type": "minecraft:model"},
                }, indent=2) + "\n")
                decl = {"template": spec["template"],
                        # both components: an item is damageable only with a
                        # max and a current damage, and the nugget-template
                        # tools (wrench, file, screwdriver, wire cutter) carry
                        # neither on their template
                        "components": {"minecraft:max_damage": durability,
                                       "minecraft:damage": 0}}
                if spec["stack"] is not None:
                    decl["max_stack_size"] = spec["stack"]
                put(f"data/{NS}/sunrise/item/{item_id}.json",
                    json.dumps(decl, indent=2) + "\n")
                lang[f"item.{NS}.{item_id}"] = display_name(item_id)

                # the recipe, ToolRecipeHandler verbatim
                key = {}
                for char, meaning in spec["keys"].items():
                    if meaning == "stick":
                        key[char] = "minecraft:stick"
                    elif meaning.startswith("tag:"):
                        # 26.3 names tag ingredients as bare `#`-prefixed
                        # strings, as the vanilla recipes do
                        key[char] = f"#{NS}:crafting_tools/{meaning[4:]}"
                    else:  # plate / ingot / rod / screw: this material's item
                        form = {"plate": "plate", "ingot": "ingot",
                                "rod": "rod", "screw": "screw"}[meaning]
                        key[char] = f"{NS}:{material}_{form}"
                put(f"data/{NS}/recipe/{tool_type}_{material}.json", json.dumps({
                    "type": "minecraft:crafting_shaped",
                    "category": "equipment",
                    "key": key,
                    "pattern": spec["pattern"],
                    "result": {"id": f"{NS}:{item_id}"},
                }, indent=2) + "\n")

        # ---- the tool-class tags the recipes' symbol slots read ----
        for tag_name in ("file", "hammer", "screwdriver"):
            members = [f"{NS}:{material}_{tag_name}" for material in MATERIALS]
            put(f"data/{NS}/tags/item/crafting_tools/{tag_name}.json", json.dumps({
                "replace": False,
                "values": members,
            }, indent=2) + "\n")

    # ---- lang ----
    lang_path = ROOT / f"assets/{NS}/lang/en_us.json"
    existing = json.loads(lang_path.read_text()) if lang_path.is_file() else {}
    merged = {**existing, **lang}
    put(f"assets/{NS}/lang/en_us.json", json.dumps(merged, indent=2, ensure_ascii=False) + "\n")

    print(json.dumps({"written": len(written), "carried_unchanged": len(carried),
                      "lang_entries": len(lang)}, indent=2))
    for relative in sorted(written):
        print("  wrote", relative)


if __name__ == "__main__":
    main()
