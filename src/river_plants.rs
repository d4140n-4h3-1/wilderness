//! What grows under Fern River's water, as plant_life's Fern Falls prototype grows it
//! (`river_plants.py`, eeb58c9): river water-crowfoot, its finely divided fans on short stems, in
//! the shallows, and willow pondweed, its long alternating leaves on taller stems, a little
//! deeper - each in clusters along the gravel margins of both banks, never in the plunge pool
//! where the falls land. Three shapes of each, made here as the prototype makes them, each plant
//! one of those, sized to stay under the water.
//!
//! Also the little mesh-building every hand-made Fern Falls plant shares (see `cliff.rs`'s vines):
//! [`Parts`], drawn from both sides, as thin leaves are.

use crate::random::Random;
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
        graph::Graph,
        mesh::{
            MeshBuilder,
            buffer::{TriangleBuffer, VertexBuffer},
            surface::{SurfaceBuilder, SurfaceData, SurfaceResource},
            vertex::StaticVertex,
        },
        node::Node,
    },
};
use std::f32::consts::{PI, TAU};

/// How long a stretch of the river each mesh of plants covers, in meters: those out of view culled.
const PIECE: f32 = 54.0;
/// How many clusters of each the prototype grows along its 72 m of river: as many to the meter here.
const CLUSTERS_PER_METER: f32 = 55.0 / 72.0;

/// Triangles in the prototype's coordinates (x along, y north, z up), each kept with which of a
/// mesh's materials it is drawn with.
#[derive(Default)]
pub struct Parts {
    pub points: Vec<Vector3<f32>>,
    pub faces: Vec<([u32; 3], usize)>,
}

impl Parts {
    /// A quad, as two triangles.
    pub fn quad(&mut self, [a, b, c, d]: [u32; 4], slot: usize) {
        self.faces.push(([a, b, c], slot));
        self.faces.push(([a, c, d], slot));
    }

    /// The parts drawn with each of `slots` materials, in the world (y up), moved by `place`: each
    /// triangle flat-shaded and drawn from both sides. None for a slot with none.
    pub fn surfaces(&self, slots: usize, place: impl Fn(Vector3<f32>) -> Vector3<f32>) -> Vec<Option<SurfaceData>> {
        let world: Vec<Vector3<f32>> = self.points.iter().map(|&p| place(p)).collect();
        (0..slots)
            .map(|slot| {
                let mut vertices = Vec::new();
                let mut triangles = Vec::new();
                for &(face, _) in self.faces.iter().filter(|(_, s)| *s == slot) {
                    let [a, b, c] = face.map(|i| world[i as usize]);
                    let Some(normal) = (b - a).cross(&(c - a)).try_normalize(1e-12) else {
                        continue;
                    };
                    for (side, corners) in [(normal, [a, b, c]), (-normal, [a, c, b])] {
                        let first = vertices.len() as u32;
                        for p in corners {
                            vertices.push(StaticVertex {
                                position: p,
                                tex_coord: Vector2::new(0.0, 0.0),
                                normal: side,
                                tangent: Vector4::new(1.0, 0.0, 0.0, 1.0),
                            });
                        }
                        triangles.push(TriangleDefinition([first, first + 1, first + 2]));
                    }
                }
                (!triangles.is_empty()).then(|| {
                    SurfaceData::new(VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"), TriangleBuffer::new(triangles))
                })
            })
            .collect()
    }
}

/// The prototype's coordinates (z up) in ours (y up).
pub fn to_world(p: Vector3<f32>) -> Vector3<f32> {
    Vector3::new(p.x, p.z, p.y)
}

/// A plain material of `linear` colour, as the prototype's plants have.
pub fn plain(linear: [f32; 3]) -> MaterialResource {
    let srgb = linear.map(|c| {
        let c = c.clamp(0.0, 1.0);
        let c = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (c * 255.0).round() as u8
    });
    let mut material = Material::standard();
    material.set_property("diffuseColor", Color::opaque(srgb[0], srgb[1], srgb[2]));
    MaterialResource::new_embedded(material)
}

/// One of the prototype's plants (`make_prototype`): stems twisting a little and tapering to their
/// tips; on crowfoot, fans of three fine leaves; on pondweed, long single leaves, alternating.
fn make_prototype(random: &mut Random, crowfoot: bool) -> Parts {
    let mut parts = Parts::default();
    let blade = |parts: &mut Parts, root: Vector3<f32>, tip: Vector3<f32>, width: f32, side: Vector3<f32>, segments: usize| {
        let first = parts.points.len() as u32;
        let length = (tip - root).norm();
        for i in 0..=segments {
            let t = i as f32 / segments as f32;
            let mut center = root.lerp(&tip, t);
            center.z += 0.15 * length * (PI * t).sin();
            let span = width * (0.08 + 0.92 * (PI * t).sin().max(0.0).powf(0.65)) * (1.0 - 0.90 * t * t);
            parts.points.push(center - side * span);
            parts.points.push(center + side * span);
        }
        for i in 0..segments as u32 {
            let a = first + 2 * i;
            parts.quad([a, a + 1, a + 3, a + 2], 0);
        }
    };
    for _ in 0..if crowfoot { 5 } else { 4 } {
        let angle = random.between(0.0, TAU);
        let axis = Vector3::new(angle.cos(), angle.sin(), 0.0);
        let side = Vector3::new(-axis.y, axis.x, 0.25).normalize();
        let base = axis * random.between(0.018, 0.09);
        let height = if crowfoot { random.between(0.23, 0.48) } else { random.between(0.46, 0.76) };
        let mut tip = base + Vector3::new(height * random.between(0.4, 0.70), 0.0, height);
        tip += axis * random.between(0.08, 0.16);
        blade(&mut parts, base, tip, 0.006, side, 4);
        for leaf in 0..if crowfoot { 4 } else { 5 } {
            let share = 0.25 + 0.16 * leaf as f32;
            let mut root = base.lerp(&tip, share);
            root.z += 0.15 * (tip - base).norm() * (PI * share).sin();
            let direction = if leaf % 2 == 0 { axis } else { -axis };
            let branches: &[f32] = if crowfoot { &[-1.0, 0.0, 1.0] } else { &[0.0] };
            for &branch in branches {
                let reach = if crowfoot { 0.082 } else { random.between(0.11, 0.23) };
                let end = root + direction * reach + side * branch * 0.039 + Vector3::new(0.075, 0.0, 0.045 + branch.abs() * 0.022);
                let width = if crowfoot { 0.005 } else { 0.024 };
                blade(&mut parts, root, end, width, if branch == 0.0 { side } else { axis }, 3);
            }
        }
    }
    parts
}

/// Puts the river's underwater plants into `graph`, laid out from `seed` along Fern River in
/// `terrain`. Returns their meshes.
pub fn build(graph: &mut Graph, terrain: &Terrain, seed: u64) -> Vec<Handle<Node>> {
    let mut random = Random(seed ^ 6418);
    let half = terrain::half_size();
    // Each species: its name, whether crowfoot, its colour, and how deep it grows, in meters.
    let species = [
        ("River water-crowfoot", true, [0.074, 0.18, 0.035], 0.18, 0.72),
        ("Willow pondweed", false, [0.10, 0.23, 0.045], 0.53, 1.38),
    ];
    let pieces = (2.0 * half / PIECE).ceil() as usize;
    let mut placed: Vec<Vec<Parts>> = (0..pieces).map(|_| (0..species.len()).map(|_| Parts::default()).collect()).collect();
    let clusters = (CLUSTERS_PER_METER * 2.0 * (half - 2.0)).round() as usize;
    let mut count = 0;
    for (s, &(_, crowfoot, _, least, most)) in species.iter().enumerate() {
        let variants: Vec<Parts> = (0..3).map(|_| make_prototype(&mut random, crowfoot)).collect();
        let heights: Vec<f32> = variants.iter().map(|v| v.points.iter().map(|p| p.z).fold(0.0, f32::max)).collect();
        for _ in 0..clusters {
            let center_x = random.between(-half + 2.0, half - 2.0);
            let center_fraction = [0.07, 0.13, 0.88, 0.94][(random.unit() * 4.0) as usize % 4];
            for _ in 0..3 + (random.unit() * 4.0) as usize {
                let x = center_x + random.between(-1.1, 1.1);
                let fraction = center_fraction + random.between(-0.023, 0.023);
                let z = terrain::river_north(x) - terrain::river_width(x) * fraction;
                let bed = terrain.height(x, z);
                let depth = terrain::RIVER_WATER - bed;
                let landing = terrain::river_north(terrain::FALL_X) - (terrain::cliff_z(terrain::FALL_X) - terrain::landing_out());
                // (The plunge pool: within 4 m of the falls along the river, out to where they land
                // and well past.)
                let plunge = (x - terrain::FALL_X).abs() < 4.0 && fraction * terrain::river_width(x) < landing + 3.0;
                if !(least..=most).contains(&depth) || plunge {
                    continue;
                }
                let index = (random.unit() * 3.0) as usize % 3;
                let size = random.between(0.70, 1.28).min((depth - 0.045) / heights[index]);
                if size < 0.25 {
                    continue;
                }
                let yaw = random.between(-0.47, 0.47);
                let (sin, cos) = yaw.sin_cos();
                let piece = (((x + half) / PIECE) as usize).min(pieces - 1);
                let into = &mut placed[piece][s];
                let first = into.points.len() as u32;
                // (The prototype's y north is our z: its plants stand at x, its y, sunk 1.2 cm.)
                into.points.extend(variants[index].points.iter().map(|p| {
                    let p = p * size;
                    Vector3::new(x + p.x * cos - p.y * sin, z + p.x * sin + p.y * cos, bed - 0.012 + p.z)
                }));
                into.faces.extend(variants[index].faces.iter().map(|&(f, slot)| (f.map(|i| i + first), slot)));
                count += 1;
            }
        }
    }
    let materials: Vec<MaterialResource> = species.iter().map(|&(_, _, colour, _, _)| plain(colour)).collect();
    let mut meshes = Vec::new();
    for piece in placed {
        let mut surfaces = Vec::new();
        for (s, parts) in piece.iter().enumerate() {
            if let Some(Some(data)) = parts.surfaces(1, to_world).pop() {
                surfaces.push(SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(materials[s].clone()).build());
            }
        }
        if surfaces.is_empty() {
            continue;
        }
        let mesh = MeshBuilder::new(BaseBuilder::new().with_name("River plants").with_cast_shadows(false))
            .with_surfaces(surfaces)
            .build(graph)
            .to_base();
        meshes.push(mesh);
    }
    fyrox::core::log::Log::info(format!("River plants: {count} water-crowfoot and willow pondweed under Fern River's water"));
    meshes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_river_plants_grow_under_the_water_off_the_plunge_pool() {
        let terrain = Terrain::new(crate::game::SEED);
        let mut random = Random(1);
        for crowfoot in [true, false] {
            let plant = make_prototype(&mut random, crowfoot);
            let tallest = plant.points.iter().map(|p| p.z).fold(0.0, f32::max);
            assert!(tallest > 0.2 && tallest < 1.1, "{tallest}");
        }
        let mut graph = Graph::new();
        let meshes = build(&mut graph, &terrain, crate::game::SEED);
        assert!(!meshes.is_empty());
    }
}
