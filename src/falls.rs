//! Fern Falls: the waterfall stream's water coming over the cliff's lip and falling the hundred
//! feet into the river, as plant_life's Fern Falls prototype (9049875) draws it - its curtain, the
//! foam where it lands, the spray rising off it - drawn by `falls.shader`.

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

/// How far out from the cliff the curtain lands, in meters: as the prototype's.
const THROW: f32 = 3.3;
/// The foam where it lands, its half widths along the cliff and out from it: the prototype's
/// impact washes, half again as wide for a fall eight times as high.
const FOAM: (f32, f32) = (4.8, 2.1);
/// How many puffs of spray rise off it.
const SPRAY: usize = 140;
/// How opaque a puff of spray is, at most.
const SPRAY_OPACITY: f32 = 0.06;

/// The waterfall's three parts, and how long it has been falling.
#[derive(Default, Debug, PartialEq)]
pub struct Falls {
    parts: Vec<(Handle<Node>, MaterialResource)>,
    time: f32,
}

impl Falls {
    /// Puts the waterfall into `scene`, over the cliff from the end of `terrain`'s waterfall
    /// stream; none if it has none.
    pub fn build(scene: &mut Scene, terrain: &Terrain) -> Self {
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
        let bottom = terrain::RIVER_WATER + 0.028;
        let landing = Vector3::new(terrain::FALL_X, terrain::RIVER_WATER + 0.03, terrain::cliff_z(terrain::FALL_X) - THROW);
        let graph = &mut scene.graph;
        let mut parts = Vec::new();
        for (name, mode, data) in [
            ("Waterfall curtain", 0.0, curtain(top, bottom)),
            ("Waterfall foam", 1.0, foam(landing)),
            ("Waterfall spray", 2.0, spray(landing)),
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
        Log::info(format!("Fern Falls: {:.1} m from its lip into the river, {:.1} m out from the cliff", top - bottom, THROW));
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

fn surface(vertices: Vec<StaticVertex>, triangles: Vec<TriangleDefinition>) -> SurfaceData {
    SurfaceData::new(VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"), TriangleBuffer::new(triangles))
}

/// The curtain, as the prototype's: from the lip, at the stream's water `top`, falling out from
/// the cliff to the river at `bottom`, narrowing a little in its middle and wavering; its texture
/// coordinates across it and meters down it.
fn curtain(top: f32, bottom: f32) -> SurfaceData {
    let (columns, rows) = (40usize, 120usize);
    let mut vertices = Vec::with_capacity((columns + 1) * (rows + 1));
    for j in 0..=rows {
        let v = j as f32 / rows as f32;
        for i in 0..=columns {
            let u = i as f32 / columns as f32;
            let x = terrain::FALL_X + (u - 0.5) * terrain::FALL_WIDTH * (1.0 - 0.10 * (PI * v).sin());
            let lip = terrain::cliff_z(x) + terrain::CLIFF_BEHIND;
            let waver = 0.06 * ((u * 71.0 + v * 13.0).sin() + 0.54 * (u * 95.0 - v * 25.0).cos()) * (PI * v).sin();
            let z = lip * (1.0 - v) + terrain::cliff_z(terrain::FALL_X) * v - THROW * v.powf(0.60) + waver;
            let height = bottom + (top - bottom) * (1.0 - v * v);
            vertices.push(vertex(Vector3::new(x, height, z), Vector2::new(u, top - height), Vector3::new(0.0, 0.0, -1.0)));
        }
    }
    let stride = (columns + 1) as u32;
    let mut triangles = Vec::with_capacity(columns * rows * 2);
    for j in 0..rows as u32 {
        for i in 0..columns as u32 {
            let k = j * stride + i;
            triangles.push(TriangleDefinition([k, k + stride, k + 1]));
            triangles.push(TriangleDefinition([k + 1, k + stride, k + stride + 1]));
        }
    }
    surface(vertices, triangles)
}

/// The foam where the curtain lands, round `landing`: an ellipse, its texture coordinates round
/// it and out from its middle.
fn foam(landing: Vector3<f32>) -> SurfaceData {
    let (around, out) = (64usize, 10usize);
    let mut vertices = Vec::with_capacity((around + 1) * (out + 1));
    for j in 0..=out {
        let r = j as f32 / out as f32;
        for i in 0..=around {
            let a = i as f32 / around as f32 * TAU;
            let at = landing + Vector3::new(FOAM.0 * r * a.cos(), 0.0, FOAM.1 * r * a.sin());
            vertices.push(vertex(at, Vector2::new(i as f32 / around as f32, r), Vector3::y()));
        }
    }
    let stride = (around + 1) as u32;
    let mut triangles = Vec::with_capacity(around * out * 2);
    for j in 0..out as u32 {
        for i in 0..around as u32 {
            let k = j * stride + i;
            triangles.push(TriangleDefinition([k, k + 1, k + stride]));
            triangles.push(TriangleDefinition([k + 1, k + stride + 1, k + stride]));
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
        let middle = landing
            + Vector3::new(random.between(-4.0, 4.0), random.between(0.3, 2.5), random.between(-2.2, 1.8));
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
        let data = curtain(30.2, 0.04);
        use fyrox::scene::mesh::buffer::{VertexAttributeUsage, VertexReadTrait};
        let vertices = data.vertex_buffer.iter().map(|v| v.read_3_f32(VertexAttributeUsage::Position).unwrap()).collect::<Vec<_>>();
        let top = vertices.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let low = vertices.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((top - 30.2).abs() < 1e-3 && (low - 0.04).abs() < 1e-3);
        // Every point of it out in front of the cliff's face (whose relief stands half a meter out
        // at most), the lower the further.
        for p in &vertices {
            let out = terrain::cliff_z(p.x) - p.z;
            assert!(out > -terrain::CLIFF_BEHIND - 0.01, "{p:?} behind the lip");
            if p.y < 28.0 {
                assert!(out > 0.55, "{p:?} only {out} m out from the cliff");
            }
        }
    }
}
