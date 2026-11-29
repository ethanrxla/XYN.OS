"""Render a 3D fader cap as a single transparent sprite.

    blender --background --python design/blender/fader_cap.py -- --scale 3

The cap is drawn at the token size (size.fader.capWidth x capHeight) times --scale,
with padding for its shadow. Writes fader_cap@<scale>x.png into --out.
"""
import argparse
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import xyn_common as xyn  # noqa: E402

PAD = 6  # logical pixels of transparent margin on each side for the shadow


def px(path):
    return float(xyn.token(path).rstrip("px"))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scale", type=int, default=3, help="pixel density multiplier")
    args = xyn.script_args(parser)

    cap_w, cap_h = px("size.fader.capWidth"), px("size.fader.capHeight")
    width, height = int((cap_w + 2 * PAD) * args.scale), int((cap_h + 2 * PAD) * args.scale)

    scene = xyn.reset_scene(width, height, args.samples, transparent=True, force_cpu=args.cpu)
    xyn.world_light(scene, 0.4)
    # One Blender unit is one logical pixel; the camera frames the cap plus padding.
    xyn.top_camera(scene, ortho_scale=cap_w + 2 * PAD).location = (0, 0, 100)
    xyn.shadow_catcher(size=400)
    xyn.area_light("Key", (-30, 40, 80), energy=450_000, size=60)

    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, 3))
    cap = xyn.smooth(bpy.context.object)
    cap.scale = (cap_w, cap_h, 6)
    bpy.ops.object.transform_apply(scale=True)
    bevel = cap.modifiers.new("Bevel", "BEVEL")
    bevel.width, bevel.segments = 2.0, 6
    cap.data.materials.append(xyn.material("Cap", xyn.colour("color.bg.hover"), metallic=0.7, roughness=0.35))

    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 0, 6))
    line = bpy.context.object
    line.scale = (cap_w - 6, 2, 0.6)
    line.data.materials.append(xyn.material("Line", xyn.colour("color.text.primary"), emission=1.5))

    out = xyn.render_to(scene, args.out / f"fader_cap@{args.scale}x.png")
    print(f"[xyn] wrote {out}")


if __name__ == "__main__":
    main()
