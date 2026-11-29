"""Render the step-sequencer buttons as one sprite sheet with soft 3D shading.

    blender --background --python design/blender/step_sprites.py -- --scale 3 --out design/assets/skin

Six cells, left to right: offA, onA, softA, offB, onB, softB (A and B are the alternating
groups of four). Size and colours come from the tokens. Each cell has PAD logical pixels of
transparent margin for the shadow. Writes steps@<scale>x.png and steps@<scale>x.json into --out.
"""
import argparse
import json
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import xyn_common as xyn  # noqa: E402

PAD = 3
STATES = ["offA", "onA", "softA", "offB", "onB", "softB"]


def px(path):
    return float(xyn.token(path).rstrip("px"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scale", type=int, default=3, help="pixel density multiplier")
    args = xyn.script_args(parser)
    if args.scale < 1:
        parser.error("--scale must be at least 1")

    w, h = px("size.step.width"), px("size.step.height")
    cell_w, cell_h = w + 2 * PAD, h + 2 * PAD
    sheet_w = cell_w * len(STATES)

    scene = xyn.reset_scene(int(sheet_w * args.scale), int(cell_h * args.scale), args.samples, transparent=True, force_cpu=args.cpu)
    xyn.world_light(scene, 0.25)
    # One Blender unit is one logical pixel. Lower the sensor fit to the sheet width.
    cam = xyn.top_camera(scene, ortho_scale=sheet_w)
    cam.location = (0, 0, 100)
    xyn.shadow_catcher(size=1000)
    # Centred over the sheet and wide, so every cell gets the same light; raised towards +Y for a top highlight.
    xyn.area_light("Key", (0, cell_h * 1.5, 70), energy=75_000, size=sheet_w * 1.5)

    for i, state in enumerate(STATES):
        lit = not state.startswith("off")
        x = (i + 0.5) * cell_w - sheet_w / 2
        bpy.ops.mesh.primitive_cube_add(size=1, location=(x, 0, 1.4))
        step = xyn.smooth(bpy.context.object)
        step.scale = (w, h, 2.8)
        bpy.ops.object.transform_apply(scale=True)
        bevel = step.modifiers.new("Bevel", "BEVEL")
        bevel.width, bevel.segments = px("radius.step") * 0.9, 6
        step.data.materials.append(
            xyn.material(state, xyn.colour(f"color.step.{state}"), metallic=0.0 if lit else 0.35,
                         roughness=0.5 if lit else 0.42, emission=0.3 if lit else 0.0)
        )

    out = xyn.render_to(scene, args.out / f"steps@{args.scale}x.png")
    meta = {"image": out.name, "scale": args.scale, "cellWidth": cell_w, "cellHeight": cell_h, "padding": PAD,
            "stepWidth": w, "stepHeight": h, "states": STATES}
    (args.out / f"steps@{args.scale}x.json").write_text(json.dumps(meta, indent=2) + "\n")
    print(f"[xyn] wrote {out}")


if __name__ == "__main__":
    main()
