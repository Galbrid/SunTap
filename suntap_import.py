"""Build SunTap geometry directly in a dedicated factory-startup scene."""
import importlib.util
import math
from pathlib import Path
import sys
import traceback

import bpy
from mathutils import Vector


def parts(source):
    # Only consume the small OBJ subset written by suntap_design.obj.
    vertices, objects = [], []
    for line in source.read_text().splitlines():
        tag, *values = line.split()
        if tag == "o":
            offset = len(vertices)
            objects.append((values[0], [], []))
        elif tag == "usemtl":
            color = bytes.fromhex(values[0][1:])
            objects[-1][1].extend((v/255 for v in color))
        elif tag == "v":
            vertices.append(tuple(map(float, values)))
        elif tag == "f":
            objects[-1][2].append(tuple(int(v)-1-offset for v in values))
    lo = Vector(tuple(map(min, zip(*vertices))))
    hi = Vector(tuple(map(max, zip(*vertices))))
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            space = area.spaces.active
            space.shading.color_type = "MATERIAL"
            space.region_3d.view_location = (lo+hi)/2
            space.region_3d.view_distance = (hi-lo).length*1.35
            space.clip_end = max(space.clip_end, (hi-lo).length*5)
    yield "Laying out the scene"
    offset = 0
    batch = math.ceil(len(objects)/16)
    for i, (name, rgb, faces) in enumerate(objects, 1):
        count = max(map(max, faces))+1
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(vertices[offset:offset+count], [], faces)
        mesh.update()
        offset += count
        obj = bpy.data.objects.new(name, mesh)
        scene.collection.objects.link(obj)
        mat = bpy.data.materials.new(name)
        mat.diffuse_color = (*rgb, 1)
        mesh.materials.append(mat)
        if i % batch == 0 or i == len(objects):
            yield "Built %d of %d parts" % (i, len(objects))
    if not objects or offset != len(vertices):
        raise ValueError("Incomplete model")


def stages():
    for obj in list(scene.objects):
        bpy.data.objects.remove(obj, do_unlink=True)
    if source:
        yield from parts(Path(source[0]))
    else:
        spec = importlib.util.spec_from_file_location("cup", Path(__file__).with_name("suntap_cup.py"))
        cup = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(cup)
        yield from cup.build(scene)
    if target.exists() or bpy.data.filepath:
        raise RuntimeError("Destination changed")
    if "FINISHED" not in bpy.ops.wm.save_as_mainfile(filepath=str(target)):
        raise RuntimeError("Save failed")


def tick():
    try:
        if (folder/"cancel").exists():
            return None
        if bpy.context.scene != scene or bpy.data.filepath or bpy.context.mode != "OBJECT":
            raise RuntimeError("Scene changed")
        label = next(steps)
        (folder/"progress").write_text(label)
        return .23 if source else .55
    except StopIteration:
        (folder/"done").touch()
    except Exception:
        (folder/"failed").write_text(traceback.format_exc())
    return None


if "--factory-startup" not in sys.argv or bpy.data.filepath:
    raise RuntimeError("Requires a new scene")
output, *source = sys.argv[sys.argv.index("--")+1:]
target = Path(output)
folder = target.parent
scene = bpy.context.scene
steps = stages()
if bpy.app.background:
    for label in steps:
        print("Design:", label)
else:
    bpy.context.preferences.view.show_splash = False
    bpy.app.timers.register(tick, first_interval=.65)
