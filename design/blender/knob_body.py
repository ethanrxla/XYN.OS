"""Render a knob body with no pointer, as a single transparent sprite.

    blender --background --python design/blender/knob_body.py -- --scale 3 --out design/assets/skin

The body is the same from every angle, so one still image is enough: the interface draws the
pointer and the value arc on top as vectors and they stay sharp at every size. (For a fully
rendered knob with its own pointer, see knob_filmstrip.py.) The sprite is size.knob.large square;
the body fills BODY of it, which leaves room for the value arc around it.
Writes knob_body@<scale>x.png and knob_body@<scale>x.json into --out.
"""
import argparse
import sys
from pathlib import Path

import bpy

sys.path.insert(0, str(Path(__file__).resolve().parent))
import xyn_common as xyn  # noqa: E402

BODY = 0.72  # body diameter as a fraction of the sprite


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--scale", type=int, default=3, help="pixel density multiplier")
    args = xyn.script_args(parser)
    if args.scale < 1:
        parser.error("--scale must be at least 1")

    size = xyn.px("size.knob.large")
    r = size * BODY / 2
    scene, _ = xyn.sprite_sheet(args, size, size, 1, args.scale)

    skirt = xyn.material("skirt", xyn.colour("color.bg.panel"), metallic=0.6, roughness=0.36)
    top = xyn.material("top", xyn.colour("color.bg.base"), metallic=0.3, roughness=0.5)
    bpy.ops.mesh.primitive_cone_add(vertices=128, radius1=r, radius2=r * 0.86, depth=5.0, location=(0, 0, 2.5))
    xyn.smooth(bpy.context.object, bevel=0.9, segments=5).data.materials.append(skirt)
    bpy.ops.mesh.primitive_cylinder_add(vertices=128, radius=r * 0.7, depth=0.8, location=(0, 0, 5.3))
    xyn.smooth(bpy.context.object, bevel=0.35).data.materials.append(top)

    out = xyn.render_to(scene, args.out / f"knob_body@{args.scale}x.png", alpha_floor=0.05)
    xyn.write_meta(args.out / f"knob_body@{args.scale}x.json", image=out.name, scale=args.scale, size=size,
                   bodyDiameter=round(size * BODY, 2))
    print(f"[xyn] wrote {out}")


if __name__ == "__main__":
    main()
