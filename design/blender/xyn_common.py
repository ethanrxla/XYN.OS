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


def material(name: str, rgba, metallic=0.0, roughness=0.5, emission=0.0):
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    bsdf = mat.node_tree.nodes["Principled BSDF"]
    bsdf.inputs["Base Color"].default_value = rgba
    bsdf.inputs["Metallic"].default_value = metallic
    bsdf.inputs["Roughness"].default_value = roughness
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


def render_to(scene, path: Path):
    scene.render.filepath = str(path)
    bpy.ops.render.render(write_still=True)
    return path
