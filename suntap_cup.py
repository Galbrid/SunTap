"""Parametric ceramic set built in viewport stages."""
from math import cos, sin, pi
import bpy
from mathutils import Vector

def build(scene):
    cup = bpy.data.collections.new("SunTap Coffee Cup")
    scene.collection.children.link(cup)


    def material(name, color, roughness, metal=0):
        m = bpy.data.materials.new(name)
        m.diffuse_color = (*color, 1)
        m.use_nodes = True
        inputs = m.node_tree.nodes.get("Principled BSDF").inputs
        inputs["Base Color"].default_value = m.diffuse_color
        inputs["Roughness"].default_value = roughness
        inputs["Metallic"].default_value = metal
        return m


    teal = material("Lagoon glaze", (.015, .165, .17), .21)
    ivory = material("Porcelain", (.96, .86, .68), .25)
    gold = material("Honey gold", (.91, .52, .15), .23, .8)
    coffee = material("Espresso", (.045, .011, .004), .14)


    def turn(name, profile, bands):
        # Closed axial section, ordered from underside to interior.
        verts, faces, indices = [], [], []
        n = 128
        for j, (r, z) in enumerate(profile):
            ring = []
            for i in range(n if r else 1):
                a = 2*pi*i/n
                ring.append(len(verts))
                verts.append((r*cos(a), r*sin(a), z))
            if j:
                for i in range(n):
                    k = (i+1) % n
                    face = (prev[i % len(prev)], prev[k % len(prev)], ring[k % len(ring)], ring[i % len(ring)])
                    faces.append(tuple(dict.fromkeys(face)))
                    indices.append(bands.get(j, 0))
            prev = ring
        mesh = bpy.data.meshes.new(name)
        mesh.from_pydata(verts, [], faces)
        mesh.update()
        for m in (teal, ivory, gold, coffee):
            mesh.materials.append(m)
        for poly, idx in zip(mesh.polygons, indices):
            poly.use_smooth = True
            poly.material_index = idx
        obj = bpy.data.objects.new(name, mesh)
        cup.objects.link(obj)
        sub = obj.modifiers.new("Soft ceramic edges", "SUBSURF")
        sub.levels = sub.render_levels = 2
        return obj


    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            view = area.spaces.active
            view.region_3d.view_distance = 5
            view.region_3d.view_location = (0, 0, .75)
            view.shading.color_type = "MATERIAL"
    yield "Shaping porcelain"
    body = turn("Cup", [(0,.22),(.54,.22),(.55,.16),(.64,.16),(.65,.23),
        (.83,.29),(.94,.52),(.99,1.46),(1,1.69),(1,1.72),(1,1.78),
        (.99,1.81),(.94,1.81),(.92,1.78),(.91,1.45),(.86,.57),(.74,.36),
        (.52,.34),(0,.34)], {9:2,11:2,12:2,**{i:1 for i in range(13,19)}})
    yield "Adding saucer"
    turn("Saucer", [(0,.055),(.83,.055),(.86,0),(.95,0),(.97,.055),
        (1.52,.10),(1.83,.23),(1.86,.29),(1.82,.31),(1.78,.30),
        (1.74,.285),(1.47,.19),(.84,.19),(.76,.16),(0,.16)], {8:2,10:2}).parent = body
    yield "Pouring coffee"
    turn("Coffee", [(0,1.54),(.928,1.54),(.928,1.64),(.91,1.61),
        (.86,1.61),(0,1.61)], dict.fromkeys(range(1,6),3)).parent = body
    yield "Forming handle"
    curve = bpy.data.curves.new("Loop", "CURVE")
    curve.dimensions = "3D"
    curve.bevel_depth = .105
    curve.bevel_resolution = 6
    curve.resolution_u = 24
    curve.use_fill_caps = True
    path = curve.splines.new("BEZIER")
    path.bezier_points.add(4)
    for p, (x,z,r) in zip(path.bezier_points, [(.958,1.44,1.25),(1.37,1.5,1),
            (1.58,1.23,1),(1.38,.83,1),(.9,.56,1.25)]):
        p.co = (x,0,z)
        p.radius = r
        p.handle_left_type = p.handle_right_type = "AUTO"
    curve.materials.append(teal)
    handle = bpy.data.objects.new("Handle", curve)
    cup.objects.link(handle)
    handle.parent = body


    yield "Setting studio lights"
    def aim(obj):
        obj.rotation_euler = (Vector((0,0,.74))-obj.location).to_track_quat("-Z","Y").to_euler()


    bpy.ops.mesh.primitive_plane_add(size=100, location=(0,0,-.005))
    floor = bpy.context.object
    floor.data.materials.append(material("Sand", (.53,.45,.38), .8))
    for pos, power, size in [((-4,-4,6),650,4),((3,3,5),550,3),((4,-3,3),160,2)]:
        bpy.ops.object.light_add(type="AREA", location=pos)
        light = bpy.context.object
        light.data.energy = power
        light.data.size = size
        aim(light)
    bpy.ops.object.camera_add(location=(3,-8,5.2))
    scene.camera = bpy.context.object
    aim(scene.camera)
    scene.camera.data.type = "ORTHO"
    scene.camera.data.ortho_scale = 4.65
    scene.render.engine = "CYCLES"
    scene.cycles.samples = 16
    scene.render.resolution_x, scene.render.resolution_y = 800, 660
    scene.render.resolution_percentage = 100
    for area in bpy.context.screen.areas:
        if area.type == "VIEW_3D":
            space = area.spaces.active
            space.region_3d.view_perspective = "CAMERA"
            space.shading.color_type = "MATERIAL"
            space.overlay.show_overlays = False
    bpy.ops.object.select_all(action="DESELECT")
    body.select_set(True)
    bpy.context.view_layer.objects.active = body
    yield "Framing the cup"
