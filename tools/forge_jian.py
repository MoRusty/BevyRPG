"""Builds the sword. Run from the project folder:

    blender -b --factory-startup -P tools/forge_jian.py

In the hand's space the fist closes around Z, the blade points along +Z and its
edges lie along Y, so the file is written without turning any axes.
"""
from math import cos, pi, sin

import bpy

bpy.ops.wm.read_factory_settings(use_empty=True)
PALM = 0.09


def material(name, colour, metallic, roughness, glow=None):
    made = bpy.data.materials.new(name)
    made.use_nodes = True
    shader = made.node_tree.nodes["Principled BSDF"]
    shader.inputs["Base Color"].default_value = (*colour, 1)
    shader.inputs["Metallic"].default_value = metallic
    shader.inputs["Roughness"].default_value = roughness
    return made


STEEL = material("Steel", (0.78, 0.82, 0.88), 0.9, 0.22)
GOLD = material("Gold", (0.80, 0.52, 0.18), 0.9, 0.34)
WRAP = material("Wrap", (0.035, 0.02, 0.025), 0.0, 0.8)
SILK = material("Silk", (0.55, 0.02, 0.03), 0.0, 0.7)


def loft(name, rings, look, smooth=False, middle=PALM, along=True):
    """Joins rings of (x, y, z) points into a closed skin, with V running from
    the first ring to the last."""
    size = len(rings[0])
    points = [(x, y + middle, z) for ring in rings for x, y, z in ring]
    faces = [
        (r * size + i, r * size + (i + 1) % size, (r + 1) * size + (i + 1) % size, (r + 1) * size + i)
        for r in range(len(rings) - 1)
        for i in range(size)
    ]
    faces += [tuple(reversed(range(size))), tuple(range(len(points) - size, len(points)))]
    mesh = bpy.data.meshes.new(name)
    mesh.from_pydata(points, [], faces)
    uv = mesh.uv_layers.new(name="UVMap")
    for loop in mesh.loops:
        ring, place = divmod(loop.vertex_index, size)
        uv.data[loop.index].uv = (place / size, ring / (len(rings) - 1))
    mesh.materials.append(look)
    mesh.validate()
    for face in mesh.polygons:
        face.use_smooth = smooth
    made = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(made)
    return made


def blade(z, wide, thick):
    """A flattened hexagon with a ridge: two sharp edges along Y."""
    return [(0, wide, z), (thick * 0.8, wide * 0.45, z), (thick, 0, z), (thick * 0.8, -wide * 0.45, z),
            (0, -wide, z), (-thick * 0.8, -wide * 0.45, z), (-thick, 0, z), (-thick * 0.8, wide * 0.45, z)]


def oval(z, x, y, sides=12):
    return [(x * cos(a), y * sin(a), z) for a in (2 * pi * i / sides for i in range(sides))]


def blades(start, end, wide, thick):
    long = end - start
    shape = [(0, 1), (0.25, 0.94), (0.6, 0.84), (0.86, 0.76), (0.93, 0.62), (0.975, 0.34), (1, 0.03)]
    return [blade(start + long * at, wide * w, thick * (0.35 + 0.65 * w)) for at, w in shape]


loft("Blade", blades(0.125, 0.97, 0.023, 0.0055), STEEL)
# Wings that sweep towards the point.
loft("Guard", [oval(0.098, 0.015, 0.024), oval(0.108, 0.019, 0.040), oval(0.118, 0.018, 0.058),
               oval(0.130, 0.013, 0.066), oval(0.136, 0.010, 0.050), oval(0.142, 0.008, 0.026)], GOLD, True)
grip = []
for i in range(17):
    swell = 1.0 + 0.12 * sin(pi * i / 16) + (0.07 if i % 2 else 0.0)
    grip.append(oval(-0.115 + 0.213 * i / 16, 0.0135 * swell, 0.0165 * swell))
loft("Grip", grip, WRAP)
loft("Pommel", [oval(-0.150, 0.006, 0.008), oval(-0.143, 0.017, 0.023), oval(-0.130, 0.020, 0.027),
                oval(-0.118, 0.016, 0.020), oval(-0.110, 0.013, 0.016)], GOLD, True)
loft("Tassel", [oval(-0.30, 0.014, 0.014, 8), oval(-0.215, 0.011, 0.011, 8), oval(-0.198, 0.006, 0.006, 8),
                oval(-0.188, 0.008, 0.008, 8), oval(-0.150, 0.002, 0.002, 8)], SILK)
bpy.ops.export_scene.gltf(filepath="assets/weapons/jian.glb", export_yup=False, export_apply=True)

# The same sword made of qi: one metre long, all of a piece, middle at zero.
bpy.ops.wm.read_factory_settings(use_empty=True)
PLAIN = material("Qi", (1, 1, 1), 0, 1)
parts = [loft("Qi blade", blades(-0.27, 0.5, 0.036, 0.011), PLAIN, True, 0),
         loft("Guard", [oval(-0.30, 0.012, 0.03), oval(-0.285, 0.02, 0.085), oval(-0.27, 0.012, 0.07),
                        oval(-0.255, 0.008, 0.03)], PLAIN, True, 0),
         loft("Grip", [oval(-0.5, 0.010, 0.014), oval(-0.48, 0.020, 0.028), oval(-0.455, 0.014, 0.017),
                       oval(-0.30, 0.013, 0.016)], PLAIN, True, 0)]
# V runs along the whole sword, pommel to point.
for part in parts:
    uv = part.data.uv_layers[0]
    for loop in part.data.loops:
        u, _ = uv.data[loop.index].uv
        uv.data[loop.index].uv = (u, part.data.vertices[loop.vertex_index].co.z + 0.5)
bpy.ops.object.select_all(action="DESELECT")
for part in parts:
    part.select_set(True)
bpy.context.view_layer.objects.active = parts[0]
bpy.ops.object.join()
bpy.ops.export_scene.gltf(filepath="assets/weapons/qi_sword.glb", export_yup=False)
