//! Fern Falls: the upper river's water coming over the cliff's lip and falling the hundred feet
//! into the river, as plant_life's Fern Falls prototype draws it (e1cae33) - its curtain, a
//! continuous sheet of water thickening as it falls in a ballistic arc, clear at the lip and
//! aerated more the further down; the whitewater scattered downstream of where it lands; the
//! spray rising off it; the droplets thrown up where it lands - drawn by `falls.shader`.

use crate::random::Random;
use crate::terrain::{self, Terrain};
use fyrox::{
    asset::untyped::ResourceKind,
    core::{
        algebra::{Vector2, Vector3, Vector4},
        color::Color,
        log::Log,
        math::TriangleDefinition,
        pool::Handle,
        uuid::Uuid,
    },
    material::{
        shader::{Shader, ShaderResource},
        Material, MaterialResource,
    },
    scene::{
        base::BaseBuilder,
        mesh::{
            buffer::{TriangleBuffer, VertexBuffer},
            surface::{SurfaceBuilder, SurfaceData, SurfaceResource},
            vertex::StaticVertex,
            MeshBuilder, RenderPath,
        },
        node::Node,
        Scene,
    },
};
use std::f32::consts::{PI, TAU};

const SHADER: &str = include_str!("falls.shader");

/// How many patches of whitewater lie downstream of where it lands, as the prototype's; and how
/// much further they spread than its, for a fall eight times as high.
const FOAM_PATCHES: usize = 91;
const FOAM_SPREAD: f32 = 1.5;
/// How thick the sheet of falling water is, at most, and the share of that it has at its lip
/// (the prototype's solidified sheet).
const SHEET: f32 = 0.32;
const SHEET_AT_LIP: f32 = 0.25;
/// How many puffs of spray rise off it.
const SPRAY: usize = 140;
/// How opaque a puff of spray is, at most.
const SPRAY_OPACITY: f32 = 0.06;
/// How many droplets are thrown up where it lands, as the prototype's impact droplets.
const DROPLETS: usize = 150;

/// The waterfall's three parts, and how long it has been falling.
#[derive(Default, Debug, PartialEq)]
pub struct Falls {
    parts: Vec<(Handle<Node>, MaterialResource)>,
    time: f32,
}

impl Falls {
    /// Puts the waterfall into `scene`, over the cliff from the end of `terrain`'s waterfall
    /// stream; none if it has none.
    pub fn build(scene: &mut Scene, terrain: &Terrain, seed: u64) -> Self {
        let Some(stream) = terrain.channels.iter().find(|c| c.falls) else {
            return Self::default();
        };
        let shader = match Shader::from_string(SHADER) {
            Ok(shader) => ShaderResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, shader),
            Err(error) => {
                Log::err(format!("The waterfall's shader would not build: {error:?}; there is no waterfall"));
                return Self::default();
            }
        };
        let top = stream.water(stream.points.len() - 1);
        let bottom = terrain::RIVER_WATER + 0.026;
        let landing = Vector3::new(terrain::FALL_X, terrain::RIVER_WATER + 0.026, terrain::cliff_z(terrain::FALL_X) - terrain::landing_out());
        let graph = &mut scene.graph;
        let mut parts = Vec::new();
        for (name, mode, data) in [
            ("Waterfall curtain", 0.0, curtain(top, bottom, landing.z)),
            ("Waterfall foam", 1.0, foam(landing, seed)),
            ("Waterfall spray", 2.0, spray(landing)),
            ("Waterfall droplets", 3.0, droplets(landing, seed)),
        ] {
            let mut material = Material::from_shader(shader.clone());
            material.set_property("mode", mode);
            material.set_property("shape", Vector4::new(terrain::FALL_WIDTH, top - bottom, SPRAY_OPACITY, 0.0));
            let material = MaterialResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, material);
            let node = MeshBuilder::new(BaseBuilder::new().with_name(name).with_cast_shadows(false))
                .with_surfaces(vec![SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(material.clone()).build()])
                .with_render_path(RenderPath::Forward)
                .build(graph)
                .to_base();
            parts.push((node, material));
        }
        Log::info(format!(
            "Fern Falls: {:.1} m from its lip into the river in {:.2} s, {:.1} m out from the cliff, leaving the lip at {:.1} m/s",
            top - bottom,
            terrain::fall_time(),
            terrain::landing_out(),
            terrain::launch_speed()
        ));
        Self { parts, time: 0.0 }
    }

    /// Moves the water on by `dt` seconds, lit by `light` (the sky's).
    pub fn update(&mut self, light: Color, dt: f32) {
        self.time += dt;
        let lit = light.srgb_to_linear_f32();
        for (_, material) in &self.parts {
            let mut material = material.data_ref();
            material.set_property("time", self.time);
            material.set_property("light", Vector3::new(lit.x, lit.y, lit.z));
        }
    }
}

fn vertex(position: Vector3<f32>, uv: Vector2<f32>, normal: Vector3<f32>) -> StaticVertex {
    StaticVertex { position, tex_coord: uv, normal, tangent: Vector4::new(1.0, 0.0, 0.0, 1.0) }
}

/// The droplets thrown up where the curtain lands at `landing`, as the prototype's
/// `impact_droplets`: each leaves the water across the fall's width at a speed of its own, up and
/// out, and falls back as anything does, again and again, each at its own point in its flight.
/// Each a quad round its place in flight (worked out in `falls.shader`): its texture coordinates
/// its corners; its normal its speed (x, up, z); its tangent how far through its loop it starts,
/// its radius and how much taller than wide it is.
fn droplets(landing: Vector3<f32>, seed: u64) -> SurfaceData {
    let mut random = Random(seed ^ 3841);
    let mut vertices = Vec::with_capacity(DROPLETS * 4);
    let mut triangles = Vec::with_capacity(DROPLETS * 2);
    for _ in 0..DROPLETS {
        let x = terrain::FALL_X + random.between(-1.87, 1.87);
        // (The prototype's y, northward, is our z.)
        let z = landing.z + random.between(-0.35, 0.24);
        let speed = Vector3::new(random.between(-0.9, 2.0), random.between(0.9, 3.75), random.between(-1.8, 0.52));
        let interval = 2.0 * speed.y / terrain::GRAVITY;
        let offset = random.between(0.0, interval);
        let radius = random.between(0.008, 0.028);
        let tall = random.between(0.95, 1.6);
        let start = Vector3::new(x, terrain::RIVER_WATER + 0.025, z);
        let first = vertices.len() as u32;
        for corner in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vertices.push(StaticVertex {
                position: start,
                tex_coord: Vector2::new(corner.0, corner.1),
                normal: speed,
                tangent: Vector4::new(offset, radius, tall, 0.0),
            });
        }
        triangles.push(TriangleDefinition([first, first + 1, first + 2]));
        triangles.push(TriangleDefinition([first, first + 2, first + 3]));
    }
    surface(vertices, triangles)
}

fn surface(vertices: Vec<StaticVertex>, triangles: Vec<TriangleDefinition>) -> SurfaceData {
    SurfaceData::new(VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"), TriangleBuffer::new(triangles))
}

/// The curtain, as the prototype's: a broad sheet from the lip, at the upper river's water `top`,
/// falling out to the river at `bottom`, where it lands at `landing` along z - narrowing a little
/// as it swells, its edges ragged lower down, ridges in its face. Ballistic: leaving the lip at as
/// much speed as carries it out to where it lands, and falling at 9.81 m/s². Its texture
/// coordinates across it and meters down it; its normal holds how aerated it is (0 to 1) and how
/// thick (a share of [`SHEET`]). Two faces, the back one set behind the front by its thickness.
fn curtain(top: f32, bottom: f32, landing: f32) -> SurfaceData {
    let (columns, rows) = (96usize, 160usize);
    let place = |u: f32, t: f32| {
        let swell = (PI * t).sin();
        let edge = (2.0 * u - 1.0).abs().powi(5);
        let mut across = (u - 0.5) * terrain::FALL_WIDTH * (1.0 - 0.045 * swell + 0.035 * t);
        across += edge * t * (0.075 * (33.0 * t + 8.0 * u).sin() + 0.045 * (75.0 * t - 18.0 * u).sin());
        let x = terrain::FALL_X + across;
        let ridge = 0.049 * (43.0 * u + 7.0 * t + 2.0 * (6.0 * t + 9.0 * u).sin()).sin()
            + 0.025 * (107.0 * u - 15.0 * t + 3.0 * (19.0 * u + t * 4.0).sin()).sin()
            + 0.105 * (16.0 * u + 8.0 * t).sin();
        let lip = terrain::cliff_z(x);
        let fall_time = (2.0 * (top - bottom) / terrain::GRAVITY).sqrt();
        let elapsed = fall_time * t;
        let outward = (lip - landing) / fall_time;
        let z = lip - outward * elapsed + ridge * t;
        let height = top - 0.5 * terrain::GRAVITY * elapsed * elapsed;
        Vector3::new(x, height, z)
    };
    let mut vertices = Vec::with_capacity(2 * (columns + 1) * (rows + 1));
    for back in [false, true] {
        for j in 0..=rows {
            let t = j as f32 / rows as f32;
            for i in 0..=columns {
                let u = i as f32 / columns as f32;
                let surge = 0.16 * (22.0 * u + 7.0 * t).sin() + 0.12 * (54.0 * u - 3.0 * t + (11.0 * t).sin()).cos() + 0.07 * (107.0 * u + 16.0 * t).sin();
                let air = (0.23 + 0.59 * t + surge * (0.35 + 0.65 * t) + 0.16 * t.powi(5)).clamp(0.0, 1.0);
                let weight = (0.15 + 0.85 * t + 0.18 * (16.0 * u + 7.0 * t).sin() * t).clamp(0.0, 1.0);
                let thick = SHEET * (SHEET_AT_LIP + (1.0 - SHEET_AT_LIP) * weight);
                let mut at = place(u, t);
                if back {
                    // Set behind the front, toward the cliff, across the fall.
                    let e = 1.0e-3;
                    let along = place((u + e).min(1.0), t) - place((u - e).max(0.0), t);
                    let down = place(u, (t + e).min(1.0)) - place(u, (t - e).max(0.0));
                    let mut inward = along.cross(&down).try_normalize(1e-9).unwrap_or(Vector3::z());
                    if inward.z < 0.0 {
                        inward = -inward;
                    }
                    at += inward * thick;
                }
                vertices.push(vertex(at, Vector2::new(u, top - at.y), Vector3::new(air, thick / SHEET, 0.0)));
            }
        }
    }
    let stride = (columns + 1) as u32;
    let layer = (rows as u32 + 1) * stride;
    let mut triangles = Vec::with_capacity(4 * columns * rows);
    for base in [0, layer] {
        for j in 0..rows as u32 {
            for i in 0..columns as u32 {
                let k = base + j * stride + i;
                triangles.push(TriangleDefinition([k, k + stride, k + 1]));
                triangles.push(TriangleDefinition([k + 1, k + stride, k + stride + 1]));
            }
        }
    }
    surface(vertices, triangles)
}

/// The whitewater scattered downstream (east) of where the curtain lands at `landing`, as the
/// prototype's: patches, most near the landing, fewer and longer and thinner further down, each a
/// ragged ellipse; their texture coordinates round each and out from its middle.
fn foam(landing: Vector3<f32>, seed: u64) -> SurfaceData {
    let mut random = Random(seed ^ 427);
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    const AROUND: usize = 14;
    for patch in 0..FOAM_PATCHES {
        let downstream = random.unit().powi(2);
        let x = landing.x + (random.between(-1.85, 1.85) + 6.3 * downstream) * FOAM_SPREAD;
        let z = landing.z + (random.between(-1.0, 1.0) * (0.48 + 0.90 * downstream) - 0.19 * (downstream * PI).sin()) * FOAM_SPREAD;
        let length = random.between(0.065, 0.56) * (1.0 + 0.35 * downstream) * FOAM_SPREAD;
        let width = random.between(0.019, 0.16) * (1.0 - 0.55 * downstream) * FOAM_SPREAD;
        let phase = random.between(0.0, TAU);
        let y = landing.y + 0.002 * (patch % 7) as f32;
        let middle = vertices.len() as u32;
        vertices.push(vertex(Vector3::new(x, y, z), Vector2::new(0.0, 0.0), Vector3::y()));
        for k in 0..AROUND {
            let angle = TAU * k as f32 / AROUND as f32;
            let rim = 1.0 + 0.24 * (3.0 * angle + phase).sin() + 0.16 * (7.0 * angle - phase).sin();
            let at = Vector3::new(x + length * rim * angle.cos(), y, z + width * rim * angle.sin() + 0.16 * rim * angle.cos() * phase.sin());
            vertices.push(vertex(at, Vector2::new(k as f32 / AROUND as f32, 1.0), Vector3::y()));
        }
        for k in 0..AROUND as u32 {
            triangles.push(TriangleDefinition([middle, middle + 1 + k, middle + 1 + (k + 1) % AROUND as u32]));
        }
    }
    surface(vertices, triangles)
}

/// The spray rising off the foot of the fall at `landing`: quads, each round its own middle (see
/// `falls.shader`).
fn spray(landing: Vector3<f32>) -> SurfaceData {
    let mut random = Random(0xfa11_5_5b7a);
    let mut vertices = Vec::with_capacity(SPRAY * 4);
    let mut triangles = Vec::with_capacity(SPRAY * 2);
    for _ in 0..SPRAY {
        // Through the prototype's plume, half again as big: its middle a little downstream and
        // out of where the water lands.
        let middle = landing
            + Vector3::new(0.33, 1.14, -0.25)
            + Vector3::new(random.between(-4.5, 4.5), random.between(-1.0, 1.52), random.between(-2.65, 2.65)) * 1.5;
        let own = Vector3::new(random.between(0.7, 1.7), random.unit(), random.between(4.0, 8.0));
        let first = vertices.len() as u32;
        for corner in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vertices.push(vertex(middle, Vector2::new(corner.0, corner.1), own));
        }
        triangles.push(TriangleDefinition([first, first + 1, first + 2]));
        triangles.push(TriangleDefinition([first, first + 2, first + 3]));
    }
    surface(vertices, triangles)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curtain_falls_from_the_lip_to_the_river_out_from_the_cliff() {
        let landing = terrain::cliff_z(terrain::FALL_X) - terrain::landing_out();
        let data = curtain(30.2, 0.04, landing);
        use fyrox::scene::mesh::buffer::{VertexAttributeUsage, VertexReadTrait};
        let vertices = data.vertex_buffer.iter().map(|v| v.read_3_f32(VertexAttributeUsage::Position).unwrap()).collect::<Vec<_>>();
        let top = vertices.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let low = vertices.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        // (Its back face, set behind the front, a few centimeters lower at the foot.)
        assert!((top - 30.2).abs() < 0.05 && (low - 0.04).abs() < 0.08, "{top} to {low}");
        // Landing in the river, out past its near bank.
        let lowest = vertices.iter().fold(vertices[0], |a, &b| if b.y < a.y { b } else { a });
        assert!(lowest.z < terrain::river_north(lowest.x) - 1.0, "lands at {lowest:?}");
        // Every point of it out in front of the cliff's face (whose relief stands under a meter out
        // there), the lower the further.
        for p in &vertices {
            let out = terrain::cliff_z(p.x) - p.z;
            assert!(out > -0.5, "{p:?} behind the lip");
            if p.y < 28.0 {
                assert!(out > 0.55, "{p:?} only {out} m out from the cliff");
            }
        }
    }
}
