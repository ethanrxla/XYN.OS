"""Render the 3D frames of the Xyn.OS boot sequence: the founder's drawing stands up as metal and turns in the light.

    blender --background --python design/blender/boot_sequence.py -- --out build/design/boot --width 960 --samples 32

The scene is the relief of hand_relief.py with its lights and its metals: the drawing, every traced shape given
a height and nothing redrawn. In this script nothing in the relief moves. Three things change from frame to
frame: where the camera is, where the lights are and how strong, and how far each part has turned from its flat
colour into lit metal.

Frames, written into --out as PNG files:
  rise_000 ... rise_047   The first is the drawing itself: seen from straight above, every part in its flat
                          colour, placed in the frame where design/boot/sequence.json says. Then the parts turn
                          to metal, the lights come up and the camera comes down to the view of the still.
  loop_000 ... loop_095   The camera drifts to one side and to the other and the lights sweep across the ridges,
                          and everything is back where it started: a loop a boot can repeat for as long as it
                          needs. It starts where the rise ends.
  lines                   rise_000 again with the hand, the cuff and the coins' faces left out: only the lines,
                          which is what the print phase writes first.
  rise_048, loop_096      The frame after the last of each. Both must come out as loop_000 again, pixel for
                          pixel. design/tools/check_boot.py renders them to prove the two joints (--frames joints).

--frames chooses among them: any of `lines`, `rise`, `loop`, `joints`, or single frames and runs such as
`rise:12` and `loop:0-23`, separated by commas.

frames.json in --out lists the frames that belong together, with the seconds each took, the size, the samples,
the device and a fingerprint of everything a frame is made from: the spec, the traced drawing, the tokens, this
script and the two it imports, and the version of Blender. A run into a folder whose frames.json says the same
adds to that list. A run that differs in any of them starts the list again, so that design/tools/build_boot.py
does not show a frame the earlier run left behind. --skip-existing leaves alone the frames that are listed, and
stops if the earlier run differs: its frames would not match the new ones.

design/tools/build_boot.py adds the phases that are drawn flat (the print before the rise, the logo after it)
and the row of steps, and makes the preview clip. Needs only Blender's own Python.
"""
import argparse
import hashlib
import json
import math
import sys
import time
from pathlib import Path

import bpy
from mathutils import Vector

sys.path.insert(0, str(Path(__file__).resolve().parent))
import hand_relief as relief  # noqa: E402
import xyn_common as xyn  # noqa: E402

SPEC = xyn.REPO / "design" / "boot" / "sequence.json"
SENSOR = 36.0   # the width of the camera's sensor in millimetres, Blender's default

# The camera at the two ends of the rise. From straight above it stands far off behind a very long lens, so that
# the parts of the relief nearest to it are not drawn larger than the plate: the frame is the flat drawing. At
# rest it is the camera of the still (hand_relief.py), looking a little lower so the hand sits higher in the
# frame and the row of steps has the bottom of it to itself. `span` is how wide the frame is, in scene units,
# where the camera looks; the distance follows from the span and the lens.
TOP = dict(round_=0.0, up=90.0, lens=2000.0, fstop=64.0)
REST = dict(round_=-6.0, up=38.0, lens=70.0, fstop=0.45, span=10.8, towards=(0.0, -0.55, 0.1))
# How the rise is timed, as shares of it. The lights come up first, on a drawing that is still flat. Then the
# camera starts down, and the flat colour goes out of each part slowly while the camera is still high: seen from
# high up a metal face mirrors the dark above it, and would go black if its flat colour had already gone.
LIGHTS_BY = 0.4             # the lights are full this far through
METAL = (0.1, 0.85)         # the parts turn from flat colour to metal between these two
MOVE_FROM = 0.15            # the camera does not start down until this far through
FLAT_SAMPLES = 64           # until the camera moves, a frame gets at least this many samples at every pixel

# The loop. Every motion leaves its place of rest gently and comes back to it gently, so the loop joins the
# rise before it, itself, and the rise played backwards after it without a jolt.
DRIFT_ROUND = 4.0    # the camera goes this many degrees round to one side, then to the other
DRIFT_UP = 1.6       # and sinks this many degrees, lowest halfway through
DRIFT_IN = 0.025     # and comes this much closer, nearest halfway through
SWEEP = {"Rake": 30.0, "Card": -25.0}   # degrees these lights go round, to one side and then the other
PULSE = {"Warm": 0.35}                  # how much stronger this light gets, twice in a loop


def fingerprint():
    """A short code that changes when anything a frame is made from changes: the spec, the traced drawing, the
    tokens, this script and the two it imports, or the Blender that renders."""
    digest = hashlib.sha256(bpy.app.version_string.encode())
    for path in (SPEC, relief.SOURCE, xyn.TOKENS, __file__, relief.__file__, xyn.__file__):
        digest.update(Path(path).read_bytes())
    return digest.hexdigest()[:16]


def smoother(x):
    """0 to 1 as x goes 0 to 1, starting and ending at rest."""
    x = min(max(x, 0.0), 1.0)
    return x * x * x * (x * (x * 6 - 15) + 10)


def sway(v):
    """Out and back once in a loop: 0 at its start and end, 1 in the middle."""
    return (1 - math.cos(2 * math.pi * v)) / 2


def swing(v):
    """To one side, back through the middle and to the other side once in a loop, between -1 and 1."""
    return math.sin(2 * math.pi * v) * (1 - math.cos(2 * math.pi * v)) / 1.299038105676658


def between(a, b, t):
    return a + (b - a) * t


def between_ratio(a, b, t):
    """Between two sizes in equal ratios rather than equal steps, as a zoom is felt."""
    return a if t <= 0 else b if t >= 1 else math.exp(between(math.log(a), math.log(b), t))


def top_view(spec, size):
    """Where the camera looks, and how wide it sees, when the frame is the drawing placed as the spec says."""
    tall = size[1] * relief.UNIT / spec["drawing"]["height"]           # the height of the frame, in scene units
    middle = spec["drawing"]["top"] + spec["drawing"]["height"] / 2   # the drawing's middle, as a share of the way down
    return (0.0, (middle - 0.5) * tall, 0.0), tall * 16 / 9


def state(phase, number, spec, data):
    """Everything that is set for one frame: the camera, how strong the lights are, how far the parts are metal."""
    count = spec["phases"][phase]
    looked_at, span = top_view(spec, data["size"])
    coin = relief.coin_tops(data)[1]
    if phase == "rise":
        u = number / count
        move = smoother((u - MOVE_FROM) / (1 - MOVE_FROM))
        up = between(TOP["up"], REST["up"], move)
        # Seen from lower down the drawing is less tall in the frame, so the frame is narrowed by as much as the
        # drawing has shortened. It then fills the same share of the frame all the way down, and never leaves it.
        fill = between(span / math.sin(math.radians(TOP["up"])), REST["span"] / math.sin(math.radians(REST["up"])), move)
        return dict(
            light=smoother(u / LIGHTS_BY),
            metal=smoother((u - METAL[0]) / (METAL[1] - METAL[0])),
            round_=between(TOP["round_"], REST["round_"], move),
            up=up,
            lens=between_ratio(TOP["lens"], REST["lens"], move),
            span=span if move <= 0 else REST["span"] if move >= 1 else fill * math.sin(math.radians(up)),
            fstop=between_ratio(TOP["fstop"], REST["fstop"], move),
            towards=tuple(between(a, b, move) for a, b in zip(looked_at, REST["towards"])),
            sharp=tuple(between(a, b, move) for a, b in zip(looked_at, coin)),
            sweep={}, power={}, held=move == 0,
            # The renderer's grain changes with the seed. While the camera has not moved the seed stays the same,
            # so the edges of the drawing hold still; the rise's last seed is the loop's first.
            seed=0 if move == 0 else count - number)
    v = (number % count) / count
    return dict(
        light=1.0,
        metal=1.0,
        round_=REST["round_"] + DRIFT_ROUND * swing(v),
        up=REST["up"] - DRIFT_UP * sway(v),
        lens=REST["lens"],
        span=REST["span"] * (1 - DRIFT_IN * sway(v)),
        fstop=REST["fstop"],
        towards=REST["towards"],
        sharp=coin,
        sweep={name: degrees * swing(v) for name, degrees in SWEEP.items()},
        power={name: 1 + more * sway(2 * v) for name, more in PULSE.items()},
        held=False, seed=number % count)


def staged(part, token):
    """The part's metal and its flat colour in one material, mixed by a value a frame sets: 0 flat, 1 metal."""
    mat = relief.lit_material(part, token, **relief.FINISH[part])
    nodes, links = mat.node_tree.nodes, mat.node_tree.links
    flat = nodes.new("ShaderNodeEmission")
    flat.inputs["Color"].default_value = xyn.colour(token)
    amount = nodes.new("ShaderNodeValue")
    mix = nodes.new("ShaderNodeMixShader")
    links.new(amount.outputs[0], mix.inputs["Fac"])
    links.new(flat.outputs[0], mix.inputs[1])
    links.new(nodes["Principled BSDF"].outputs[0], mix.inputs[2])
    links.new(mix.outputs[0], nodes["Material Output"].inputs["Surface"])
    return mat, amount.outputs[0]


def stage(scene, data):
    """Build the relief, its lights and a camera. Returns what a frame sets."""
    made = {part: staged(part, token) for part, token in relief.TOKENS.items()}
    for line in relief.build("still", data, scene, {part: mat for part, (mat, _) in made.items()}):
        print("[xyn]", line)
    lens = bpy.data.cameras.new("Camera")
    lens.dof.use_dof = True
    lens.sensor_width = SENSOR
    lens.clip_start, lens.clip_end = 0.1, 5000.0
    cam = bpy.data.objects.new("Camera", lens)
    scene.collection.objects.link(cam)
    scene.camera = cam
    return dict(camera=cam, metal=[amount for _, amount in made.values()], lights=relief.lights(scene, data),
                warm_at=relief.coin_tops(data)[1], samples=scene.cycles.samples)


def apply(scene, rig, s):
    cam = rig["camera"]
    cam.data.lens = s["lens"]
    cam.location = relief.from_side(s["round_"], s["up"], s["span"] * s["lens"] / SENSOR, s["towards"])
    # Set as two turns rather than by aiming, because aiming has no answer for "which way is up" from straight above.
    cam.rotation_euler = (math.radians(90 - s["up"]), 0.0, math.radians(s["round_"]))
    cam.data.dof.aperture_fstop = s["fstop"]
    cam.data.dof.focus_distance = (Vector(cam.location) - Vector(s["sharp"])).length
    for amount in rig["metal"]:
        amount.default_value = s["metal"]
    scene.world.node_tree.nodes["Background"].inputs["Strength"].default_value = relief.WORLD * s["light"]
    for name, round_, up, dist, watts, width, token in relief.LIGHTS:
        light = rig["lights"][name]
        light.location = relief.from_side(round_ + s["sweep"].get(name, 0.0), up, dist)
        xyn.aim(light, rig["warm_at"] if name == "Warm" else (0, 0, 0))
        light.data.energy = watts * s["light"] * s["power"].get(name, 1.0)
    scene.cycles.seed = s["seed"]
    # Until the camera moves the frame is the flat drawing, or all but: there is next to nothing to shade and no
    # noise to clean up. Such a frame is given every sample at every pixel, so its edges come out smooth, and it
    # is kept from the noise filter, which would soften its fine lines.
    scene.cycles.samples = max(rig["samples"], FLAT_SAMPLES) if s["held"] else rig["samples"]
    scene.cycles.use_adaptive_sampling = not s["held"]
    scene.cycles.use_denoising = not s["held"]


def wanted(text, spec):
    """--frames as a list of (phase, number)."""
    counts, out = spec["phases"], []
    for item in (part.strip() for part in text.split(",")):
        if item == "lines":
            out.append(("lines", 0))
        elif item == "joints":
            out += [("rise", counts["rise"]), ("loop", counts["loop"])]
        elif item in ("rise", "loop"):
            out += [(item, n) for n in range(counts[item])]
        else:
            phase, _, run = item.partition(":")
            first, _, last = run.partition("-")
            if phase not in ("rise", "loop") or not first.isdigit() or (last and not last.isdigit()):
                sys.exit(f"--frames: cannot read {item!r}; use lines, rise, loop, joints, rise:12 or loop:0-23")
            out += [(phase, n) for n in range(int(first), int(last or first) + 1)]
    return out


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--frames", default="lines,rise,loop,joints", help="which frames to render")
    parser.add_argument("--width", type=int, default=960, help="frame width; the frame is 16:9")
    parser.add_argument("--skip-existing", action="store_true", help="leave frames an earlier run already wrote")
    args = xyn.script_args(parser)
    spec, data = json.loads(SPEC.read_text()), json.loads(relief.SOURCE.read_text())
    if args.width % 16:
        sys.exit("--width has to be a multiple of 16, so that the frame is exactly 16:9")
    height = args.width * 9 // 16
    todo = wanted(args.frames, spec)

    scene = xyn.reset_scene(args.width, height, args.samples, transparent=False, force_cpu=args.cpu)
    scene.render.use_persistent_data = True   # the relief does not change, so it is prepared once
    note = args.out / "frames.json"
    settings = dict(width=args.width, height=height, samples=args.samples, device="CPU" if args.cpu else scene.cycles.device,
                    inputs=fingerprint())
    # The frames an earlier run wrote into this folder belong with the new ones only if nothing they are made
    # from has changed since. If something has, the list starts again and the old pictures are no longer on it.
    before = json.loads(note.read_text()) if note.exists() else {}
    same = bool(before) and all(before.get(key) == value for key, value in settings.items())
    if args.skip_existing and before and not same:
        sys.exit(f"{note} is from a run with another size, other samples, another device or other inputs (the spec, the drawing, "
                 "the tokens, the scripts or Blender have changed since); render into an empty folder or drop --skip-existing")
    done = {name: took for name, took in before["frames"].items() if (args.out / name).exists()} if same else {}
    skip = set(done) if args.skip_existing else set()

    rig = stage(scene, data)
    fills = [obj for obj in scene.objects if obj.name.split("-")[0] in ("cuff", "hand", "coin")]
    for phase, number in todo:
        name = "lines.png" if phase == "lines" else f"{phase}_{number:03d}.png"
        if name in skip:
            continue
        began = time.time()
        apply(scene, rig, state("rise" if phase == "lines" else phase, number, spec, data))
        for obj in fills:
            obj.hide_render = phase == "lines"
        xyn.render_to(scene, args.out / name)
        done[name] = round(time.time() - began, 1)
        note.write_text(json.dumps(dict(settings, frames=dict(sorted(done.items()))), indent=1) + "\n")
        print(f"[xyn] wrote {name} in {done[name]} s")
    print(f"[xyn] {len(done)} frames are in {args.out}")


if __name__ == "__main__":
    main()
