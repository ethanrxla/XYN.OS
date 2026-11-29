"""Shared helpers for the XynOS Blender asset scripts.

Run the scripts with Blender, on the machine that has the GPU (not inside the VM):

    blender --background --python design/blender/knob_filmstrip.py -- --out build/design

Everything after the bare "--" belongs to the script. Colours come from
design/tokens/xyn.tokens.json so renders always match the UI tokens.
"""
import argparse
import json
import math
import sys
from pathlib import Path

import bpy

REPO = Path(__file__).resolve().parents[2]
TOKENS = REPO / "design" / "tokens" / "xyn.tokens.json"


def script_args(parser: argparse.ArgumentParser):
    """Parse only the arguments after "--" (Blender keeps its own before it)."""
    argv = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    parser.add_argument("--out", type=Path, default=REPO / "build" / "design", help="output directory")
    parser.add_argument("--samples", type=int, default=128, help="Cycles samples per pixel")
    parser.add_argument("--cpu", action="store_true", help="force CPU rendering")
    args = parser.parse_args(argv)
    args.out.mkdir(parents=True, exist_ok=True)
    return args


def token(path: str) -> str:
    node = json.loads(TOKENS.read_text())
    for key in path.split("."):
        node = node[key]
    return node["$value"]


def colour(path: str, alpha: float = 1.0):
    """Token hex colour as the linear RGBA tuple Blender shaders expect."""
    h = token(path).lstrip("#")

    def linear(v):
        v /= 255
        return v / 12.92 if v <= 0.04045 else ((v + 0.055) / 1.055) ** 2.4

    return tuple(linear(int(h[i : i + 2], 16)) for i in (0, 2, 4)) + (alpha,)


def reset_scene(width: int, height: int, samples: int, transparent: bool, force_cpu: bool = False):
    """Empty scene, Cycles, sRGB "Standard" view so colours are not tone-mapped away from the tokens."""
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.render.resolution_x = width
    scene.render.resolution_y = height
    scene.render.resolution_percentage = 100
    scene.render.film_transparent = transparent
    scene.render.image_settings.file_format = "PNG"
    scene.render.image_settings.color_mode = "RGBA" if transparent else "RGB"
    scene.view_settings.view_transform = "Standard"
    scene.cycles.samples = samples
    scene.cycles.use_denoising = True
    scene.world = bpy.data.worlds.new("World")
    device = "CPU" if force_cpu else enable_gpu(scene)
    print(f"[xyn] rendering {width}x{height}, {samples} samples, device {device}")
    return scene


def enable_gpu(scene) -> str:
    """Use OptiX (RTX cards), then CUDA, otherwise fall back to CPU."""
    try:
        prefs = bpy.context.preferences.addons["cycles"].preferences
    except KeyError:
        scene.cycles.device = "CPU"
        return "CPU"
    for kind in ("OPTIX", "CUDA"):
        try:
            prefs.compute_device_type = kind
        except TypeError:
            continue
        prefs.refresh_devices()
        gpus = [d for d in prefs.devices if d.type == kind]
        if gpus:
            for d in prefs.devices:
                d.use = d.type == kind
            scene.cycles.device = "GPU"
            return f"{kind} ({gpus[0].name})"
    scene.cycles.device = "CPU"
    return "CPU"


def world_light(scene, strength: float, rgba=(1, 1, 1, 1)):
    scene.world.use_nodes = True
    background = scene.world.node_tree.nodes["Background"]
    background.inputs["Color"].default_value = rgba
    background.inputs["Strength"].default_value = strength


def material(name: str, rgba, metallic=0.0, roughness=0.5, emission=0.0, specular=0.5):
    """specular below 0.5 keeps a dark surface close to its token colour instead of greying it with reflections."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = rgba
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
    bsdf.inputs["Specular IOR Level"].default_value = specular
    if emission:
        bsdf.inputs["Emission Color"].default_value = rgba
        bsdf.inputs["Emission Strength"].default_value = emission
    return mat


def smooth(obj, bevel: float = 0.0, segments: int = 4):
    for poly in obj.data.polygons:
        poly.use_smooth = True
    if bevel:
        mod = obj.modifiers.new("Bevel", "BEVEL")
        mod.width = bevel
        mod.segments = segments
        mod.limit_method = "ANGLE"
        mod.angle_limit = math.radians(40)
    return obj


def area_light(name, location, energy, size, rgba=(1, 1, 1, 1)):
    data = bpy.data.lights.new(name, "AREA")
    data.energy = energy
    data.size = size
    data.color = rgba[:3]
    obj = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = location
    aim(obj, (0, 0, 0))
    return obj


def sun_light(name, direction, strength, softness_degrees=25.0):
    """Parallel light, so every cell of a sprite sheet is lit the same. `direction` is where the light travels."""
    from mathutils import Vector

    data = bpy.data.lights.new(name, "SUN")
    data.energy = strength
    data.angle = math.radians(softness_degrees)
    obj = bpy.data.objects.new(name, data)
    bpy.context.scene.collection.objects.link(obj)
    obj.rotation_euler = Vector(direction).to_track_quat("-Z", "Y").to_euler()
    return obj


def aim(obj, target):
    from mathutils import Vector

    direction = Vector(target) - Vector(obj.location)
    obj.rotation_euler = direction.to_track_quat("-Z", "Y").to_euler()


def top_camera(scene, ortho_scale: float):
    """Orthographic camera looking straight down, +Y is up on screen."""
    data = bpy.data.cameras.new("Camera")
    data.type = "ORTHO"
    data.ortho_scale = ortho_scale
    cam = bpy.data.objects.new("Camera", data)
    scene.collection.objects.link(cam)
    cam.location = (0, 0, 10)
    scene.camera = cam
    return cam


def shadow_catcher(size: float = 20.0):
    bpy.ops.mesh.primitive_plane_add(size=size, location=(0, 0, 0))
    plane = bpy.context.object
    plane.is_shadow_catcher = True
    return plane


def px(path: str) -> float:
    """Token dimension such as "14px" as a number of logical pixels."""
    return float(token(path).rstrip("px"))


def rounded_box(name, width, height, depth, radius, rim=0.0, location=(0, 0, 0), corner_segments=8):
    """Slab with rounded corners seen from above and a rounded top edge. Its base sits at location."""
    import bmesh

    radius = max(min(radius, width / 2 - 1e-3, height / 2 - 1e-3), 1e-3)
    hw, hh = width / 2 - radius, height / 2 - radius
    outline = []
    for cx, cy, start in ((hw, hh, 0), (-hw, hh, 90), (-hw, -hh, 180), (hw, -hh, 270)):
        for i in range(corner_segments + 1):
            a = math.radians(start + 90 * i / corner_segments)
            outline.append((cx + radius * math.cos(a), cy + radius * math.sin(a)))
    bm = bmesh.new()
    base = bm.faces.new([bm.verts.new((x, y, 0)) for x, y in outline])
    lifted = bmesh.ops.extrude_face_region(bm, geom=[base])["geom"]
    bmesh.ops.translate(bm, vec=(0, 0, depth), verts=[g for g in lifted if isinstance(g, bmesh.types.BMVert)])
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(obj)
    obj.location = location
    return smooth(obj, bevel=rim, segments=5)


def sprite_sheet(args, cell_w, cell_h, count, scale, ambient=0.3, sun=2.2):
    """Top-down scene for `count` cells in a row. One Blender unit is one logical pixel.

    Light comes from the top of the screen, so highlights sit on upper edges and shadows fall below,
    the same on every sprite. Returns (scene, centre) where centre(i) is the x of cell i.
    """
    sheet_w = cell_w * count
    scene = reset_scene(round(sheet_w * scale), round(cell_h * scale), args.samples, transparent=True, force_cpu=args.cpu)
    world_light(scene, ambient)
    top_camera(scene, ortho_scale=max(sheet_w, cell_h)).location = (0, 0, 200)
    shadow_catcher(size=max(sheet_w, cell_h) * 20)
    sun_light("Key", (0.0, -0.55, -1.0), sun)
    return scene, lambda i: (i + 0.5) * cell_w - sheet_w / 2


def write_meta(path: Path, **meta):
    path.write_text(json.dumps(meta, indent=2) + "\n")


def render_to(scene, path: Path, alpha_floor: float = 0.0):
    """Render to `path`. alpha_floor removes the faint haze the shadow catcher leaves over an otherwise
    empty sprite: alpha at or below the floor becomes 0 and the rest is stretched back to the full range."""
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    if alpha_floor > 0:
        import numpy as np

        image = bpy.data.images.load(str(path))
        pixels = np.empty(len(image.pixels), dtype=np.float32)
        image.pixels.foreach_get(pixels)
        alpha = pixels[3::4]
        pixels[3::4] = np.clip((alpha - alpha_floor) / (1 - alpha_floor), 0, 1)
        image.pixels.foreach_set(pixels)
        image.save()
        bpy.data.images.remove(image)
    return path
