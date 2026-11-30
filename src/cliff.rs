//! The plateau's cliff: its face from the ledge along its foot up to the plateau's top, as
//! plant_life's Fern Falls prototype draws it (its "Stratified cliff" surfaces, 9049875) - layered
//! strata standing out and falling back, joints across them, small ledges - raised to a hundred
//! feet. The ground's own step up to the plateau lies just behind it ([`terrain::CLIFF_BEHIND`]),
//! out of sight; the face is solid underfoot and to the touch.

use crate::terrain::{self, Terrain};
use fyrox::{
    core::{
        algebra::{Vector2, Vector3, Vector4},
        color::Color,
        math::TriangleDefinition,
        pool::Handle,
    },
    material::{Material, MaterialResource},
    scene::{
        base::BaseBuilder,
        collider::{ColliderBuilder, ColliderShape, GeometrySource},
        graph::Graph,
        mesh::{
            buffer::{TriangleBuffer, VertexBuffer},
            surface::{SurfaceBuilder, SurfaceData, SurfaceResource},
            vertex::StaticVertex,
            MeshBuilder,
        },
        node::Node,
        rigidbody::{RigidBodyBuilder, RigidBodyType},
    },
};

/// The prototype's layered siltstone, its darkest: the face's colour until the rock's texture
/// has loaded.
const SILTSTONE: Color = Color::opaque(74, 76, 68);
/// Points along the face and up it, a meter: its strata come round every 1.3 m.
const PER_METER: f32 = 4.0;
/// How long a piece of the face is, in meters: each its own mesh, culled out of view.
const PIECE: f32 = 54.0;

/// How far out of the cliff line the face stands at `x`, height `z`: the prototype's strata,
/// joints and ledges, easing off at the top and the foot. Positive into the cliff.
fn relief(x: f32, z: f32, foot: f32, top: f32) -> f32 {
    let strata = (4.8 * z + 0.63 * (x * 0.8).sin() + 0.41 * (x * 2.1 + z).cos()).sin();
    let joints = 0.13 * (x * 2.9 + 0.5 * z).sin() + 0.09 * (x * 4.1 - 2.9 * z).sin();
    let ledge = 0.18 * strata + joints + 0.13 * (x * 0.91 + z * 1.8).sin();
    ledge * ((top - z) * 2.4).clamp(0.0, 1.0) * ((z - foot) * 2.4).clamp(0.0, 1.0)
}

/// The face's place at `x`, height `z` (from its foot `foot` to its top `top`), in the world.
fn face(x: f32, z: f32, foot: f32, top: f32) -> Vector3<f32> {
    Vector3::new(x, z, terrain::cliff_z(x) + relief(x, z, foot, top))
}

/// How tall the face has to be, at the least, to be drawn: lower - at the ford, where the bank
/// runs up onto the plateau - it is sunk out of sight under the ground.
const LEAST_FACE: f32 = 0.5;

/// Puts the cliff's face into `graph`, in pieces drawn with `material`, solid. Returns the
/// pieces.
pub fn build(graph: &mut Graph, terrain: &Terrain, material: &MaterialResource) -> Vec<Handle<Node>> {
    let half = terrain::half_size();
    let pieces = (2.0 * half / PIECE).ceil() as usize;
    let mut meshes = Vec::new();
    for p in 0..pieces {
        let (left, right) = (-half + p as f32 * PIECE, (-half + (p + 1) as f32 * PIECE).min(half));
        let columns = ((right - left) * PER_METER).round() as usize;
        // As tall as the cliff is anywhere along this piece: rows evenly up from the ledge to its
        // top, each column's top its own.
        let spans: Vec<(f32, f32)> = (0..=columns)
            .map(|i| {
                let x = left + (right - left) * i as f32 / columns as f32;
                let (foot, top) = (terrain.cliff_foot(x), terrain.cliff_top(x));
                if top - foot < LEAST_FACE {
                    // Sunk under the ground.
                    (foot - 1.3, foot - 1.0)
                } else {
                    (foot, top)
                }
            })
            .collect();
        let tallest = spans.iter().fold(0.0f32, |a, &(foot, top)| a.max(top - foot));
        if tallest < LEAST_FACE {
            continue;
        }
        let rows = ((tallest + 0.3) * PER_METER).ceil().max(2.0) as usize;
        let mut vertices = Vec::with_capacity((columns + 1) * (rows + 1));
        for j in 0..=rows {
            for (i, &(foot, top)) in spans.iter().enumerate() {
                let x = left + (right - left) * i as f32 / columns as f32;
                // From just under its foot - into the ground - to its top.
                let z = foot - 0.3 + (top - foot + 0.3) * j as f32 / rows as f32;
                let at = face(x, z, foot, top);
                // Its normal from its neighbours along and up: out of the cliff, southward.
                let e = 0.05;
                let along = face(x + e, z, foot, top) - face(x - e, z, foot, top);
                let up = face(x, z + e, foot, top) - face(x, z - e, foot, top);
                let normal = along.cross(&up).try_normalize(1e-6).unwrap_or(Vector3::new(0.0, 0.0, -1.0));
                let normal = if normal.z > 0.0 { -normal } else { normal };
                let tangent = along.try_normalize(1e-6).unwrap_or(Vector3::x());
                vertices.push(StaticVertex {
                    position: at,
                    tex_coord: Vector2::new(x, z),
                    normal,
                    tangent: Vector4::new(tangent.x, tangent.y, tangent.z, 1.0),
                });
            }
        }
        let stride = columns + 1;
        let mut triangles = Vec::with_capacity(columns * rows * 2);
        for j in 0..rows {
            for i in 0..columns {
                let k = (j * stride + i) as u32;
                let s = stride as u32;
                // Facing south, out of the cliff.
                triangles.push(TriangleDefinition([k, k + s, k + 1]));
                triangles.push(TriangleDefinition([k + 1, k + s, k + s + 1]));
            }
        }
        let data = SurfaceData::new(VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"), TriangleBuffer::new(triangles));
        let mesh = MeshBuilder::new(BaseBuilder::new().with_name("Cliff"))
            .with_surfaces(vec![SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(material.clone()).build()])
            .build(graph)
            .to_base();
        meshes.push(mesh);
    }
    let mut body = BaseBuilder::new().with_name("Cliff body");
    for &mesh in &meshes {
        body = body.with_child(ColliderBuilder::new(BaseBuilder::new()).with_shape(ColliderShape::trimesh(vec![GeometrySource(mesh)])).build(graph));
    }
    RigidBodyBuilder::new(body).with_body_type(RigidBodyType::Static).build(graph);
    meshes
}

/// The face's colour, plain, until the rock's texture has loaded.
pub fn bare_material() -> MaterialResource {
    let mut material = Material::standard();
    material.set_property("diffuseColor", SILTSTONE);
    MaterialResource::new_embedded(material)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_face_stands_on_the_cliff_line_its_strata_easing_off_at_top_and_foot() {
        for x in [-100.0f32, -30.0, 0.0, 70.0] {
            let top = 30.0;
            let foot = terrain::CAVE_FLOOR;
            assert!(relief(x, top, foot, top).abs() < 1e-5 && relief(x, foot, foot, top).abs() < 1e-5);
            for k in 0..40 {
                let z = foot + k as f32 * 0.7;
                // Never out past the ground's step behind it.
                assert!(relief(x, z, foot, top).abs() < 0.55 && 0.55 < terrain::CLIFF_BEHIND, "{} at {x}, {z}", relief(x, z, foot, top));
            }
        }
    }
}
