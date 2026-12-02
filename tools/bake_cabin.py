"""Bake plant_life's woodland cabin into a game GLB.

plant_life's `environments/woodland-cabin/tools/build_cabin.py` builds the cabin with
procedural Blender materials, which glTF cannot carry. This runs its own `generate(seed)`
(the cabin alone, not the preview stage), lays every piece out in one shared UV atlas, bakes
the materials as they are (colour, tangent-space normal with their bump, roughness) into it
with Cycles, joins the pieces into one mesh with that one baked material, and exports it.

The materials read each piece's own object coordinates (the grain runs along each board):
those are kept on the vertices as an attribute before the pieces are joined, and the materials
read that instead.

The door (36ce4a9) hangs from a hinge its driver swings - opening and gusts of wind. It is baked
shut, then split off into its own mesh, "Cabin door", its origin on the hinge, for the game to
swing as the driver does.

    blender -b --python tools/bake_cabin.py -- --seed 42 --size 4096 \
        --output data/props/woodland-cabin.glb
"""
import argparse
import importlib.util
import sys
from pathlib import Path

import bpy
import numpy as np

PLANT_LIFE = Path.home() / "Documents/blender/wildlife/plant_life"
BUILDER = PLANT_LIFE / "environments/woodland-cabin/tools/build_cabin.py"


def load_builder():
    spec = importlib.util.spec_from_file_location("build_cabin", BUILDER)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def image(name, size, data):
    img = bpy.data.images.new(name, size, size, alpha=False, float_buffer=False)
    img.colorspace_settings.name = "sRGB" if data == "color" else "Non-Color"
    return img


def bake(kind, target, materials, margin):
    for mat in materials:
        nodes = mat.node_tree.nodes
        node = nodes.get("Cabin bake") or nodes.new("ShaderNodeTexImage")
        node.name = "Cabin bake"
        node.image = target
        nodes.active = node
    scene = bpy.context.scene
    settings = scene.render.bake
    settings.margin = margin
    settings.use_clear = True
    if kind == "DIFFUSE":
        settings.use_pass_direct = False
        settings.use_pass_indirect = False
        settings.use_pass_color = True
    if kind == "NORMAL":
        settings.normal_space = "TANGENT"
    bpy.ops.object.bake(type=kind)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--seed", type=int, default=42)
    parser.add_argument("--size", type=int, default=4096)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args(sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else [])

    builder = load_builder()
    bpy.ops.wm.read_factory_settings(use_empty=True)
    builder.generate(args.seed)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    scene.cycles.device = "CPU"
    scene.cycles.samples = 1

    # The door shut, its driver off: the game swings it.
    hinge = bpy.data.objects["Door Hinge"]
    hinge.driver_remove("rotation_euler", 2)
    hinge.rotation_euler = (0.0, 0.0, 0.0)
    bpy.context.view_layer.update()
    hinge_at = hinge.matrix_world.translation.copy()
    door = {o for o in hinge.children_recursive if o.type == "MESH"}

    pieces = [o for o in scene.objects if o.type == "MESH"]
    materials = {s.material for o in pieces for s in o.material_slots if s.material}
    # Apply the bevels and weighted normals, so the bake and the export see the same mesh; and
    # keep each piece's own coordinates (the materials' "Object" coordinates, along which the
    # grain runs) as an attribute, so the pieces can be joined into one mesh and still bake as
    # they were authored. World coordinates stay what they were through the join.
    depsgraph = bpy.context.evaluated_depsgraph_get()
    for obj in pieces:
        evaluated = obj.evaluated_get(depsgraph)
        mesh = bpy.data.meshes.new_from_object(evaluated, preserve_all_data_layers=True,
                                               depsgraph=depsgraph)
        obj.modifiers.clear()
        obj.data = mesh
        own = mesh.attributes.new("piece_coordinates", "FLOAT_VECTOR", "POINT")
        own.data.foreach_set("vector", [c for v in mesh.vertices for c in v.co])
        on_door = mesh.attributes.new("door_piece", "FLOAT", "POINT")
        on_door.data.foreach_set("value", [1.0 if obj in door else 0.0] * len(mesh.vertices))
    for mat in materials:
        tree = mat.node_tree
        for link in list(tree.links):
            if link.from_node.type == "TEX_COORD" and link.from_socket.name == "Object":
                attribute = tree.nodes.new("ShaderNodeAttribute")
                attribute.attribute_name = "piece_coordinates"
                # Linking another output to the input takes the old link's place.
                tree.links.new(attribute.outputs["Vector"], link.to_socket)
    area = sum(p.area for o in pieces for p in o.data.polygons)
    print(f"cabin: {len(pieces)} pieces, {area:.0f} m² of surface", flush=True)

    bpy.ops.object.select_all(action="DESELECT")
    for obj in pieces:
        obj.select_set(True)
    bpy.context.view_layer.objects.active = pieces[0]
    bpy.ops.object.join()
    cabin = bpy.context.view_layer.objects.active
    cabin.name = "Woodland cabin"
    cabin.data.name = "Woodland cabin"
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    print(f"cabin: joined, {len(cabin.data.polygons)} faces", flush=True)

    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    # One atlas: islands at their true scale against one another.
    bpy.ops.uv.smart_project(angle_limit=1.15, island_margin=0.002,
                             correct_aspect=True, scale_to_bounds=False)
    bpy.ops.uv.pack_islands(margin=0.002, rotate=True)
    bpy.ops.object.mode_set(mode="OBJECT")
    print("cabin: unwrapped", flush=True)

    margin = max(2, args.size // 1024)
    color = image("cabin_basecolor", args.size, "color")
    normal = image("cabin_normal", args.size, "data")
    rough = image("cabin_roughness", args.size, "data")
    for kind, target in (("DIFFUSE", color), ("NORMAL", normal), ("ROUGHNESS", rough)):
        bake(kind, target, materials, margin)
        print(f"cabin: baked {kind.lower()}", flush=True)

    # glTF reads roughness from green and metalness from blue.
    pixels = np.empty(args.size * args.size * 4, dtype=np.float32)
    rough.pixels.foreach_get(pixels)
    pixels = pixels.reshape(-1, 4)
    orm = np.stack([np.ones(len(pixels)), pixels[:, 0], np.zeros(len(pixels)),
                    np.ones(len(pixels))], axis=1).astype(np.float32)
    mr = image("cabin_metallic_roughness", args.size, "data")
    mr.pixels.foreach_set(orm.ravel())
    for img in (color, normal, mr):
        img.file_format = "PNG"
        img.pack()

    baked = bpy.data.materials.new("Woodland cabin")
    baked.use_nodes = True
    nodes = baked.node_tree.nodes
    link = baked.node_tree.links.new
    shader = nodes.get("Principled BSDF")
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = color
    link(tex.outputs["Color"], shader.inputs["Base Color"])
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = mr
    split = nodes.new("ShaderNodeSeparateColor")
    link(tex.outputs["Color"], split.inputs["Color"])
    link(split.outputs["Green"], shader.inputs["Roughness"])
    link(split.outputs["Blue"], shader.inputs["Metallic"])
    tex = nodes.new("ShaderNodeTexImage")
    tex.image = normal
    normal_map = nodes.new("ShaderNodeNormalMap")
    link(tex.outputs["Color"], normal_map.inputs["Color"])
    link(normal_map.outputs["Normal"], shader.inputs["Normal"])

    cabin.data.materials.clear()
    cabin.data.materials.append(baked)
    cabin.data.attributes.remove(cabin.data.attributes["piece_coordinates"])

    # The door split off, its origin on the hinge.
    flags = cabin.data.attributes["door_piece"].data
    # Edit mode takes the selection from the vertices: the unwrap left them all selected.
    for vertex in cabin.data.vertices:
        vertex.select = flags[vertex.index].value > 0.5
    for edge in cabin.data.edges:
        edge.select = all(cabin.data.vertices[v].select for v in edge.vertices)
    for polygon in cabin.data.polygons:
        polygon.select = flags[polygon.vertices[0]].value > 0.5
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.separate(type="SELECTED")
    bpy.ops.object.mode_set(mode="OBJECT")
    door_mesh = next(o for o in bpy.context.selected_objects if o is not cabin)
    door_mesh.name = "Cabin door"
    door_mesh.data.name = "Cabin door"
    bpy.context.scene.cursor.location = hinge_at
    bpy.ops.object.select_all(action="DESELECT")
    door_mesh.select_set(True)
    bpy.context.view_layer.objects.active = door_mesh
    bpy.ops.object.origin_set(type="ORIGIN_CURSOR")
    for obj in (cabin, door_mesh):
        obj.data.attributes.remove(obj.data.attributes["door_piece"])
        obj.select_set(True)
    print(f"cabin: door split off, {len(door_mesh.data.polygons)} faces, hinge at "
          f"{tuple(round(c, 3) for c in hinge_at)}", flush=True)
    # Blender is z-up; glTF y-up (the exporter converts). The origin stays at the cabin's
    # middle, on the ground under its foundation.
    args.output.parent.mkdir(parents=True, exist_ok=True)
    bpy.ops.export_scene.gltf(filepath=str(args.output), export_format="GLB",
                              use_selection=True, export_tangents=True,
                              export_image_format="AUTO")
    print(f"cabin: {len(cabin.data.polygons)} faces and the door written to {args.output}")


if __name__ == "__main__":
    main()
