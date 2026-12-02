"""Export plant_life's static LODs beside the game's plant GLBs.

plant_life 5153b27 adds `export_lods` (assets/tools/plant_lods.py) and a `--lods` flag on some
builders. This runs that same `export_lods` on the GLBs the game already ships, so every tree
and floor plant gets `<name>-lod1.glb`, `<name>-lod2.glb` and `<name>.lods.json` from the meshes
it actually draws. The wind's morph targets are dropped from the copy first (the LODs are
static, and Blender cannot apply the simplifier to a mesh with shape keys).

    blender -b --python tools/plant_lods.py -- data/trees/*.glb data/plants/*.glb
"""
import sys
from pathlib import Path

import bpy

PLANT_LIFE = Path.home() / "Documents/blender/wildlife/plant_life"
sys.path.insert(0, str(PLANT_LIFE / "assets/tools"))
from plant_lods import export_lods  # noqa: E402


def lods_for(path):
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.ops.import_scene.gltf(filepath=str(path))
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    if len(meshes) != 1:
        raise ValueError(f"{path}: expected one mesh, found {len(meshes)}")
    obj = meshes[0]
    if obj.data.shape_keys:
        obj.shape_key_clear()
    obj.animation_data_clear()
    # The plant at its ground pivot, as in the file: keep the importer's parent transform.
    bpy.ops.object.select_all(action="DESELECT")
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.parent_clear(type="CLEAR_KEEP_TRANSFORM")
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    # Woodland grass cards: plant_life keeps three, two, then one whole plane. The importer
    # split each plane in two triangles; join them back so a face is a plane again.
    cards = Path(path).stem.startswith("woodland-grass-")
    if cards:
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.mesh.tris_convert_to_quads()
        bpy.ops.object.mode_set(mode="OBJECT")
    export_lods(obj, Path(path).resolve(), grass_cards=cards)


def main():
    paths = sys.argv[sys.argv.index("--") + 1:] if "--" in sys.argv else []
    for path in paths:
        if Path(path).stem.endswith(("-lod1", "-lod2")):
            continue
        lods_for(path)


if __name__ == "__main__":
    main()
