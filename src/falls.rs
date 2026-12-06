//! Fern Falls: the upper river's water coming over the cliff's lip and falling the hundred feet
//! into the river, as plant_life's Fern Falls prototype draws it (e1cae33) - its curtain, a
//! continuous sheet of water thickening as it falls in a ballistic arc, clear at the lip and
//! aerated more the further down; the whitewater scattered downstream of where it lands; the
//! spray rising off it; drops of spray thrown off the lip, bouncing off rock, ground and water; the
//! boulders standing in the river at its foot (9ce99e5) -
//! drawn by `falls.shader`.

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
    graph::SceneGraph,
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
        transform::TransformBuilder,
        Scene,
    },
};
use std::f32::consts::{PI, TAU};

const SHADER: &str = include_str!("falls.shader");
const MIST_SHADER: &str = include_str!("mist.shader");
/// The mist's box: its middle from where the curtain lands, and how far it reaches either way
/// (along the cliff, up, out from it), in meters - the prototype's (0.33, 1.14, 0.53 out; 4.5,
/// 1.52, 2.65), twice as long and wide and three times as tall for a falls 3.5 times as high; and
/// how dense it is at most, a meter: the prototype's 3.4, thinned to a tenth through a box so
/// much deeper (at a third, it saturated into a hard-edged white cloud seen from across the river).
const MIST_MIDDLE: Vector3<f32> = Vector3::new(0.66, 3.42, -1.06);
const MIST_REACH: Vector3<f32> = Vector3::new(9.0, 4.56, 5.3);
pub const MIST_DENSITY: f32 = 0.34;

/// The mist's box, least corner and most, round where the curtain lands.
pub fn mist_bounds() -> (Vector3<f32>, Vector3<f32>) {
    let landing = Vector3::new(terrain::FALL_X, terrain::RIVER_WATER + 0.026, terrain::cliff_z(terrain::FALL_X) - terrain::landing_out());
    (landing + MIST_MIDDLE - MIST_REACH, landing + MIST_MIDDLE + MIST_REACH)
}

/// How many patches of whitewater lie downstream of where it lands, as the prototype's; and how
/// much further they spread than its, for a fall eight times as high.
const FOAM_PATCHES: usize = 91;
const FOAM_SPREAD: f32 = 1.5;
/// How far plant_life's prototype's curtain falls, from its lip to its river, in meters: its
/// shapes are drawn for that, and here are scaled by how much further this one falls.
const PROTOTYPE_DROP: f32 = 8.6;
/// How many times the prototype's its edges are ragged, at most, however much further it falls.
const RAGGED_MOST: f32 = 2.0;
/// How far the water's edges at the lip may reach into the rock of its banks (plant_life
/// 10e5c31's `LIP_BANK_OVERLAP_M`), and upstream of it into the banks of the upper river.
const LIP_BANK_OVERLAP: f32 = 0.55;
const UPPER_BANK_OVERLAP: f32 = 0.36;
/// How much wider the curtain spreads by its foot, for each prototype's drop it falls: a sheet
/// this tall loosens and fans out as it breaks up in the air.
const SPREAD: f32 = 0.07;
/// How much wider than at its lip a curtain falling `drop` meters is at its foot, as a share.
pub fn spread(drop: f32) -> f32 {
    SPREAD * (drop / PROTOTYPE_DROP - 1.0).max(0.0)
}

/// How opaque a puff of spray is, at most.
const SPRAY_OPACITY: f32 = 0.06;
/// How many drops of spray come off the lip, as the prototype's.
const SPRAY_DROPS: usize = 156;

/// A boulder standing in the river at the falls' foot (plant_life 9ce99e5's impact boulders): its
/// place across the ground, its size, and how far its model's place is sunk under the ground
/// there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ImpactRock {
    pub at: Vector2<f32>,
    pub scale: f32,
    pub sunk: f32,
}

/// The boulders framing the aerated water where the falls land, as the prototype's: where it puts
/// them across from the cliff line, here as far from where our falls land as its are from where
/// its own land (3.65 m out); each sunk so only its crest, 18 cm of it, breaks the water - larger,
/// should the river be deeper than it is tall. (The prototype stretches each up to the surface;
/// ours keep their shape.)
pub fn impact_rocks(terrain: &Terrain) -> Vec<ImpactRock> {
    let rock = crate::floor::ROCKS[0];
    let height = rock.kind.height;
    [(-4.2, 2.82, 2.15), (1.12, 2.90, 1.95), (3.05, 3.14, 1.1)]
        .into_iter()
        .map(|(x, distance, size): (f32, f32, f32)| {
            let at = Vector2::new(x, terrain::cliff_z(x) - terrain::landing_out() + 3.65 - distance);
            let ground = terrain.height(at.x, at.y);
            let crest = terrain::RIVER_WATER + 0.18;
            let scale = size.max((crest - ground) / height);
            let place = crest - (1.0 - rock.sink) * height * scale;
            ImpactRock { at, scale, sunk: (ground - place).max(0.0) }
        })
        .collect()
}

/// What the falling water meets on its way down, as it is drawn: the cliff's face, the ground,
/// and the boulders at its foot - each as its model's own mesh, not a shape standing in for it.
/// The curtain rests on them where it reaches them, and the spray bounces off them.
pub(crate) struct Solids<'a> {
    terrain: &'a Terrain,
    boulders: Vec<Boulder>,
}

/// A boulder at the falls' foot: its model's triangles where it stands, and how far they reach
/// across the ground.
struct Boulder {
    triangles: Vec<[Vector3<f32>; 3]>,
    low: Vector2<f32>,
    high: Vector2<f32>,
}

impl Boulder {
    /// Its top over (`x`, `z`), if it is there: the highest of its triangles straight above or
    /// below, and the way that triangle faces (up out of it).
    fn top(&self, x: f32, z: f32) -> Option<(f32, Vector3<f32>)> {
        if x < self.low.x || x > self.high.x || z < self.low.y || z > self.high.y {
            return None;
        }
        let mut best: Option<(f32, Vector3<f32>)> = None;
        for [a, b, c] in &self.triangles {
            // Where (x, z) is in the triangle seen from above, if it is.
            let d = (b.x - a.x) * (c.z - a.z) - (c.x - a.x) * (b.z - a.z);
            if d.abs() < 1e-12 {
                continue;
            }
            let v = ((x - a.x) * (c.z - a.z) - (c.x - a.x) * (z - a.z)) / d;
            let w = ((b.x - a.x) * (z - a.z) - (x - a.x) * (b.z - a.z)) / d;
            if v < -1e-5 || w < -1e-5 || v + w > 1.0 + 1e-5 {
                continue;
            }
            let y = a.y + v * (b.y - a.y) + w * (c.y - a.y);
            if best.is_none_or(|(top, _)| y > top) {
                let normal = (b - a).cross(&(c - a)).try_normalize(1e-12).unwrap_or(Vector3::y());
                best = Some((y, if normal.y < 0.0 { -normal } else { normal }));
            }
        }
        best
    }
}

/// The triangles of the first mesh in the binary glTF at `path`, in its own space: none if it
/// cannot be read. (The boulder's file is one node, untransformed, one mesh.)
fn glb_triangles(path: &str) -> Vec<[Vector3<f32>; 3]> {
    let read = || -> Option<Vec<[Vector3<f32>; 3]>> {
        let bytes = std::fs::read(path).ok()?;
        let length = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
        let json: serde_json::Value = serde_json::from_slice(bytes.get(20..20 + length)?).ok()?;
        // The binary chunk after the JSON's, past its own length and type.
        let binary = bytes.get(20 + length + 8..)?;
        let accessor = |index: &serde_json::Value| -> Option<(&[u8], usize, u64)> {
            let accessor = &json["accessors"][index.as_u64()? as usize];
            let view = &json["bufferViews"][accessor["bufferView"].as_u64()? as usize];
            let start = (view["byteOffset"].as_u64().unwrap_or(0) + accessor["byteOffset"].as_u64().unwrap_or(0)) as usize;
            Some((binary.get(start..)?, accessor["count"].as_u64()? as usize, accessor["componentType"].as_u64()?))
        };
        let mut triangles = Vec::new();
        for primitive in json["meshes"][0]["primitives"].as_array()? {
            let (positions, count, _) = accessor(&primitive["attributes"]["POSITION"])?;
            let float = |k: usize| f32::from_le_bytes(positions[4 * k..4 * k + 4].try_into().unwrap());
            let vertex = |k: usize| Vector3::new(float(3 * k), float(3 * k + 1), float(3 * k + 2));
            let (indices, count_indices, kind) = accessor(&primitive["indices"])?;
            let index = |k: usize| match kind {
                5121 => indices[k] as usize,
                5123 => u16::from_le_bytes([indices[2 * k], indices[2 * k + 1]]) as usize,
                _ => u32::from_le_bytes(indices[4 * k..4 * k + 4].try_into().unwrap()) as usize,
            };
            for t in 0..count_indices / 3 {
                let corners = [index(3 * t), index(3 * t + 1), index(3 * t + 2)];
                if corners.iter().all(|&k| k < count) {
                    triangles.push(corners.map(vertex));
                }
            }
        }
        Some(triangles)
    };
    read().unwrap_or_else(|| {
        Log::warn(format!("Could not read the mesh of {path}: the falls pass through it"));
        Vec::new()
    })
}

impl<'a> Solids<'a> {
    /// `terrain`'s, with its impact boulders' model read from its file.
    pub fn new(terrain: &'a Terrain) -> Self {
        let rock = crate::floor::ROCKS[0];
        let mesh = glb_triangles(rock.kind.path);
        let boulders = impact_rocks(terrain)
            .iter()
            .map(|r| {
                // Where its model stands, as the floor puts it: unturned, sunk into the ground.
                let origin = Vector3::new(r.at.x, terrain.height(r.at.x, r.at.y) - r.sunk - rock.sink * rock.kind.height * r.scale, r.at.y);
                let triangles: Vec<[Vector3<f32>; 3]> = mesh.iter().map(|t| t.map(|p| origin + p * r.scale)).collect();
                let (mut low, mut high) = (Vector2::repeat(f32::MAX), Vector2::repeat(f32::MIN));
                for p in triangles.iter().flatten() {
                    low = low.inf(&p.xz());
                    high = high.sup(&p.xz());
                }
                Boulder { triangles, low, high }
            })
            .collect();
        Self { terrain, boulders }
    }

    /// What `p` is in, if anything solid, and the way out of it: the cliff's face, a boulder, or
    /// the ground.
    fn inside(&self, p: Vector3<f32>) -> Option<Vector3<f32>> {
        if let Some(face) = crate::cliff::face_z(self.terrain, p.x, p.y) {
            if p.z > face && p.z < face + 3.0 {
                return Some(Vector3::new(0.0, 0.0, -1.0));
            }
        }
        for boulder in &self.boulders {
            if let Some((top, normal)) = boulder.top(p.x, p.z) {
                if p.y < top {
                    return Some(normal);
                }
            }
        }
        let terrain = self.terrain;
        if p.y < terrain.height(p.x, p.z) {
            let e = 0.1;
            let normal = Vector3::new(
                terrain.height(p.x - e, p.z) - terrain.height(p.x + e, p.z),
                2.0 * e,
                terrain.height(p.x, p.z - e) - terrain.height(p.x, p.z + e),
            );
            return Some(normal.normalize());
        }
        None
    }

    /// `p` resting on what it reaches, `skin` clear of it: out in front of the cliff's face,
    /// over a boulder's top, over the ground - the falling water running over what it meets, not
    /// through it.
    /// (`cliff_skin` clear of the cliff's face: less than nothing, that far into it.)
    fn rest(&self, mut p: Vector3<f32>, skin: f32, cliff_skin: f32) -> Vector3<f32> {
        if let Some(face) = crate::cliff::face_z(self.terrain, p.x, p.y) {
            if p.z > face - cliff_skin && p.z < face + 3.0 {
                p.z = face - cliff_skin;
            }
        }
        for boulder in &self.boulders {
            if let Some((top, _)) = boulder.top(p.x, p.z) {
                p.y = p.y.max(top + skin);
            }
        }
        p.y = p.y.max(self.terrain.height(p.x, p.z) + skin);
        p
    }

    /// Whether the cliff stands between `from` (out in front of it) and `to`: if so, where the
    /// way from one to the other enters its rock, carried `overlap` on into it - as plant_life
    /// 10e5c31 ray-casts its underside against the cliff's mesh, unless that leaves it short of
    /// `to` by no more than the overlap.
    fn cliff_along(&self, from: Vector3<f32>, to: Vector3<f32>, overlap: f32) -> Option<Vector3<f32>> {
        let in_rock = |p: Vector3<f32>| crate::cliff::face_z(self.terrain, p.x, p.y).is_some_and(|face| p.z > face && p.z < face + 3.0);
        let path = to - from;
        let length = path.norm();
        if length < 1e-6 || in_rock(from) {
            return None;
        }
        const STEPS: usize = 48;
        let entered = (1..=STEPS).map(|k| k as f32 / STEPS as f32).find(|&s| in_rock(from + path * s))?;
        let (mut outside, mut inside) = (entered - 1.0 / STEPS as f32, entered);
        for _ in 0..16 {
            let middle = 0.5 * (outside + inside);
            if in_rock(from + path * middle) {
                inside = middle;
            } else {
                outside = middle;
            }
        }
        let distance = inside * length;
        (distance + overlap < length).then(|| from + path * ((distance + overlap) / length))
    }
}

/// The waterfall's three parts, and how long it has been falling.
#[derive(Default, Debug, PartialEq)]
pub struct Falls {
    parts: Vec<(Handle<Node>, MaterialResource)>,
    bubbles: Handle<Node>,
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
        let mut bubbles = Handle::NONE;
        // With the river's own water dropping over the lip, only its spray; else the foam and
        // mist where the curtain lands too. (The water itself, either way, is drawn as the upper
        // river's: see `water.rs`.)
        let mut drawn = vec![("Waterfall spray drops", 3.0, spray_paths(terrain, top, landing.z, seed))];
        if !terrain::RIVER_DROP {
            drawn.push(("Waterfall foam", 1.0, foam(landing, seed)));
        }
        drawn.push(("Waterfall fine spray", 4.0, fine_spray(seed, top, landing)));
        let (bubble_mesh, bubble_origin) = impact_bubbles(terrain, seed, landing);
        drawn.push(("Waterfall entrained air", 5.0, bubble_mesh));
        for (name, mode, data) in drawn {
            let mut material = Material::from_shader(shader.clone());
            material.set_property("mode", mode);
            material.set_property("shape", Vector4::new(terrain::FALL_WIDTH, top - bottom, SPRAY_OPACITY, 0.0));
            material.set_property("lip", Vector4::new(terrain::FALL_X, top, terrain::cliff_z(terrain::FALL_X), terrain::launch_speed()));
            material.set_property("sheet", Vector4::new(spread(top - bottom), bottom, 0.0, 0.0));
            let is_bubbles = mode == 5.0;
            let mut base = BaseBuilder::new().with_name(name).with_cast_shadows(false);
            if is_bubbles {
                material.set_property("bubbleOrigin", bubble_origin);
                // The underwater overlay replaces the opaque snapshot. Sort bubbles just
                // after it, while the shader still projects and depth-tests them in world space.
                base = base.with_frustum_culling(false).with_visibility(false).with_local_transform(
                    TransformBuilder::new().with_local_position(Vector3::new(0.0, 0.0, 0.25)).build()
                );
            }
            let material = MaterialResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, material);
            let node = MeshBuilder::new(base)
                .with_surfaces(vec![SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(material.clone()).build()])
                .with_render_path(RenderPath::Forward)
                .build(graph)
                .to_base();
            if is_bubbles {
                bubbles = node;
            }
            parts.push((node, material));
        }
        let _ = bottom;
        // The mist over where it lands: a box the mist's shader marches through.
        match Shader::from_string(MIST_SHADER) {
            Ok(mist) => {
                let (low, high) = mist_bounds();
                let mut material = Material::from_shader(ShaderResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, mist));
                material.set_property("boxMin", low);
                material.set_property("boxMax", high);
                material.set_property("density", MIST_DENSITY);
                let material = MaterialResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, material);
                let node = MeshBuilder::new(BaseBuilder::new().with_name("Waterfall mist").with_cast_shadows(false))
                    .with_surfaces(vec![SurfaceBuilder::new(SurfaceResource::new_embedded(mist_box(low, high))).with_material(material.clone()).build()])
                    .with_render_path(RenderPath::Forward)
                    .build(graph)
                    .to_base();
                parts.push((node, material));
            }
            Err(error) => Log::err(format!("The waterfall's mist shader would not build: {error:?}; there is no mist")),
        }
        Log::info(format!(
            "Fern Falls: {:.1} m from its lip into the river in {:.2} s, {:.1} m out from the cliff, leaving the lip at {:.1} m/s",
            top - bottom,
            terrain::fall_time(),
            terrain::landing_out(),
            terrain::launch_speed()
        ));
        Self { parts, bubbles, time: 0.0 }
    }

    pub fn attach_bubble_overlay(&self, graph: &mut fyrox::scene::graph::Graph, camera: Handle<Node>) {
        if self.bubbles.is_some() {
            graph.link_nodes(self.bubbles, camera);
        }
    }

    pub fn set_bubbles_visible(&self, graph: &mut fyrox::scene::graph::Graph, eye: Vector3<f32>, submerged: bool) {
        if self.bubbles.is_some() {
            let x = terrain::FALL_X;
            let z = terrain::cliff_z(x) - terrain::landing_out();
            let near = (eye.x - x).powi(2) + (eye.z - z).powi(2) < 20.0 * 20.0;
            graph[self.bubbles].set_visibility(submerged && near);
        }
    }

    /// Seconds gone by, which the mist drifts by.
    pub fn time(&self) -> f32 {
        self.time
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

/// The spray off the falls, as plant_life's `water_motion.py` bakes it (11b6d76): drops leaving
/// the lip with the sheet - most as fast, a sixth of them at half the speed, shed from its back -
/// falling under gravity, swept against the cliff, the ground and Fern River's water; at each
/// touch deflected, losing most of their speed along it and more across it, splashed a little
/// aside; gone at the second, or after three seconds. Worked out here once, each a quad looping
/// along its path in `falls.shader`: its place where it leaves the lip; its texture coordinates its
/// corner, with how long its path lasts, how far through it it starts and its radius; its normal
/// its speed leaving the lip; its tangent its speed after its first touch, and when that is.
fn spray_paths(terrain: &Terrain, top: f32, landing: f32, seed: u64) -> SurfaceData {
    let mut random = Random(seed ^ 3841);
    let fall_time = (2.0 * (top - (terrain::RIVER_WATER + 0.026)) / terrain::GRAVITY).sqrt();
    let columns = 96;
    let sources: Vec<(Vector3<f32>, f32)> = (3..columns - 2)
        .map(|column| {
            let u = column as f32 / columns as f32;
            let x = terrain::FALL_X + (u - 0.5) * terrain::FALL_WIDTH;
            let lip = Vector3::new(x, top, terrain::cliff_z(x));
            (lip, (lip.z - landing + terrain::curtain_bow(u)) / fall_time)
        })
        .collect();
    let gravity = Vector3::new(0.0, -terrain::GRAVITY, 0.0);
    let solids = Solids::new(terrain);
    // Half a frame of the prototype's 24 a second.
    let dt = 0.5 / 24.0;
    // What the drop at `p` is in, if anything - water or not - and the way out of it.
    let inside = |p: Vector3<f32>| -> Option<(bool, Vector3<f32>)> {
        if let Some(out) = solids.inside(p) {
            return Some((false, out));
        }
        if p.y < terrain::RIVER_WATER && terrain.water_depth(p.x, p.z) > 0.0 {
            return Some((true, Vector3::y()));
        }
        None
    };
    let at = |p: Vector3<f32>, v: Vector3<f32>, t: f32| p + v * t + gravity * (0.5 * t * t);
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut touches = [0usize; 2];
    for _ in 0..SPRAY_DROPS {
        let (lip, launch) = sources[(random.unit() * sources.len() as f32) as usize % sources.len()];
        let start = lip + Vector3::new(random.between(-0.07, 0.07), random.between(0.02, 0.12), -0.027);
        let speed = launch * if random.unit() < 0.16 { random.between(0.40, 0.60) } else { random.between(0.87, 1.10) };
        let launch_velocity = Vector3::new(random.between(-0.44, 0.49), random.between(-0.25, 0.12), -speed);
        let (mut position, mut velocity) = (start, launch_velocity);
        let mut elapsed = 0.0;
        let mut first: Option<(f32, Vector3<f32>)> = None;
        for _ in 0..144 {
            if inside(at(position, velocity, dt)).is_none() {
                position = at(position, velocity, dt);
                velocity += gravity * dt;
                elapsed += dt;
                continue;
            }
            // Where along the step it touches.
            let (mut clear, mut hit) = (0.0f32, 1.0f32);
            for _ in 0..12 {
                let middle = (clear + hit) * 0.5;
                if inside(at(position, velocity, dt * middle)).is_some() { hit = middle } else { clear = middle }
            }
            let (liquid, mut normal) = inside(at(position, velocity, dt * hit)).expect("touching");
            touches[liquid as usize] += 1;
            let incoming = velocity + gravity * (dt * clear);
            if normal.dot(&incoming) > 0.0 {
                normal = -normal;
            }
            position = at(position, velocity, dt * clear) + normal * 0.012;
            elapsed += dt * clear;
            if first.is_some() {
                break;
            }
            let normal_speed = -incoming.dot(&normal);
            let tangent = incoming + normal * normal_speed;
            let restitution = if liquid { 0.30 } else { 0.20 };
            let mut splash = Vector3::new(random.between(-0.8, 0.8), 0.0, random.between(-0.65, 0.65));
            splash -= normal * splash.dot(&normal);
            velocity = tangent * 0.45 + normal * (normal_speed * restitution).min(3.4) + splash;
            first = Some((elapsed, velocity));
        }
        let life = elapsed.max(dt);
        let (touch, after) = first.unwrap_or((life, Vector3::zeros()));
        let radius = random.between(0.011, 0.029);
        let phase = random.between(0.0, life);
        let packed = 1.0 + 10.0 * (radius * 1000.0).round() + phase;
        let index = vertices.len() as u32;
        for corner in [(-1.0f32, -1.0f32), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vertices.push(StaticVertex {
                position: start,
                tex_coord: Vector2::new(corner.0 * (1.0 + life), corner.1 * packed),
                normal: launch_velocity,
                tangent: Vector4::new(after.x, after.y, after.z, touch),
            });
        }
        triangles.push(TriangleDefinition([index, index + 1, index + 2]));
        triangles.push(TriangleDefinition([index, index + 2, index + 3]));
    }
    Log::info(format!("Fern Falls' spray: {SPRAY_DROPS} drops, touching rock or ground {} times and the water {}", touches[0], touches[1]));
    surface(vertices, triangles)
}

/// A point of the falls' curtain (see [`curtain`]), for `water.rs` to draw as the upper river's
/// water.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CurtainPoint {
    pub position: Vector3<f32>,
    /// How far across it, in meters from its western edge, and along it from where it begins on
    /// the upper river's level water.
    pub across: f32,
    pub along: f32,
    /// How fast its water runs, in meters a second.
    pub speed: f32,
    /// How aerated it is, 0 to 1: none on the level water, whitewater within half the fall
    /// (plant_life 76a79b1's `_WATER_AERATION`).
    pub air: f32,
    /// Whether it is falling, past the lip.
    pub falling: bool,
    /// How much its ripples smooth out, 0 to 1: most over the crest, from the last of the level
    /// water to 40% of the fall, so the clear water there mirrors the sky at a grazing look
    /// (plant_life 80a17a9's `_WATER_CREST`).
    pub crest: f32,
}

pub(crate) const CURTAIN_COLUMNS: usize = 96;
const APPROACH_ROWS: usize = 12;
const FALL_ROWS: usize = 160;
const SUBMERGED_FOOT: f32 = 0.22;

/// The curtain, as the prototype's: a broad sheet from the upper river's level water, at `top`,
/// over the lip, falling out to the river at `bottom`, where it lands at `landing` along z -
/// narrowing a little as it swells, its edges ragged lower down, ridges in its face. Ballistic:
/// leaving the lip at as much speed as carries it out to where it lands, and falling at 9.81 m/s².
/// A closed body of water, as plant_life 3a2013a makes it: its underside following the upper
/// river's bed through the level approach (buried a little in it), meeting the lip's rock at the
/// lip, and over the drop the channel's full depth there carried out over the edge and thinning as
/// the water speeds up; closed along its sides and foot, open where it joins the upper river (an
/// end cap there refracts like a seam). Its points, and its triangles.
pub(crate) fn curtain(terrain: &Terrain, top: f32, bottom: f32, landing: f32, join: [Vector3<f32>; 2]) -> (Vec<CurtainPoint>, Vec<[u32; 3]>) {
    // Rows falling from the lip, and rows before it on the upper river's level water, from where
    // the sheet begins (plant_life 11b6d76: the join sits on level water, and the sheet rolls
    // over the lip without a seam).
    let (columns, falling, approach) = (CURTAIN_COLUMNS, FALL_ROWS, APPROACH_ROWS);
    // Bake one submerged row beyond the impact. The water still reaches the original landing
    // at the original time, while the curtain closes under the river instead of floating above it.
    let rows = falling + approach + 1;
    let fall_time = (2.0 * (top - bottom) / terrain::GRAVITY).sqrt();
    let end_time = (2.0 * (top - terrain::RIVER_WATER + SUBMERGED_FOOT) / terrain::GRAVITY).sqrt();
    let time_at = |row: f32| {
        let fraction = row / falling as f32;
        fall_time * fraction.clamp(0.0, 1.0) + (row - falling as f32).max(0.0) * (end_time - fall_time)
    };
    // How many of the prototype's drops this one falls: its edges fray as far, for its height.
    let scale = (top - bottom) / PROTOTYPE_DROP;
    // The water's edges at the lip: across the wet shoreline and buried in the rock of both banks,
    // a little past where the rock's crown rises out of the water (plant_life 10e5c31's
    // `lip_bank_edge`) - the visible water edge in contact with the rock at the lip.
    let lip_bank_edge = |shore: f32, direction: f32| {
        for step in 1..=25 {
            let offset = LIP_BANK_OVERLAP * step as f32 / 25.0;
            if terrain.lip_rock(shore + direction * offset).0 >= top + 0.08 {
                return shore + direction * (offset + 0.10).max(0.36);
            }
        }
        shore + direction * LIP_BANK_OVERLAP
    };
    let lip_edges = {
        let (left, right) = terrain.upper_shores(0.0);
        (lip_bank_edge(left, -1.0), lip_bank_edge(right, 1.0))
    };
    let shores: Vec<(f32, f32)> = (0..=approach)
        .map(|k| {
            let distance = terrain::JOIN_DISTANCE * (approach - k) as f32 / approach as f32;
            let (left, right) = terrain.upper_shores(distance);
            if k == 0 {
                // Where it joins the upper river: that river's own edges.
                return (left, right);
            }
            // Cover the shallow strip between the sampled shoreline and the rendered bank,
            // burying the last few centimeters into it; blending to the lip's edges over the
            // last 0.7 m (plant_life 10e5c31's `upper_mesh_section`).
            let bury = |shore: f32, direction: f32| {
                for step in 1..=8 {
                    let x = shore + direction * UPPER_BANK_OVERLAP * step as f32 / 8.0;
                    if terrain.upper_bed(x, terrain::cliff_z(x) + distance) > top + 0.045 {
                        return x;
                    }
                }
                shore + direction * UPPER_BANK_OVERLAP
            };
            let blend = (distance / 0.70).clamp(0.0, 1.0);
            let blend = blend * blend * (3.0 - 2.0 * blend);
            let (left, right) = (bury(left, -1.0), bury(right, 1.0));
            (lip_edges.0 + (left - lip_edges.0) * blend, lip_edges.1 + (right - lip_edges.1) * blend)
        })
        .collect();
    // Where each column leaves the lip, across it between those edges; and how far that is from
    // where it would fall on its own - an overlap held through the crest, tapering away downstream
    // (plant_life 10e5c31's `falling_bank_offset`).
    let lip_x = |u: f32| lip_edges.0 + (lip_edges.1 - lip_edges.0) * u;
    let bank_offset = |u: f32, t: f32| {
        let fade = ((0.55 - t) / 0.44).clamp(0.0, 1.0);
        (lip_x(u) - (terrain::FALL_X + (u - 0.5) * terrain::FALL_WIDTH)) * fade * fade * (3.0 - 2.0 * fade)
    };
    let lip_z = |u: f32| terrain::cliff_z(lip_x(u));
    let launch_speed = |u: f32| (lip_z(u) - landing + terrain::curtain_bow(u)) / fall_time;
    let join_at = |u: f32| join[0].lerp(&join[1], u);
    let shore_at = |x: f32, distance: f32| Vector3::new(x, top, terrain::cliff_z(x) + distance);
    // `r` rows down from the lip (negative: before it).
    // Fade from the ribbon's exact end edge (including bank burial) to the curved lip.
    let place = |u: f32, r: f32| {
        if r < 0.0 {
            let back = -r / approach as f32;
            let k = ((1.0 - back) * approach as f32).clamp(0.0, approach as f32);
            let (k0, f) = ((k.floor() as usize).min(approach - 1), k - k.floor().min((approach - 1) as f32));
            let left = shores[k0].0 + (shores[k0 + 1].0 - shores[k0].0) * f;
            let right = shores[k0].1 + (shores[k0 + 1].1 - shores[k0].1) * f;
            let natural = shore_at(left + (right - left) * u, terrain::JOIN_DISTANCE * back);
            let (start_left, start_right) = shores[0];
            let nominal_join = shore_at(start_left + (start_right - start_left) * u, terrain::JOIN_DISTANCE);
            if back >= 1.0 {
                return join_at(u);
            }
            return natural + (join_at(u) - nominal_join) * back;
        }
        let elapsed = time_at(r);
        let t = (elapsed / fall_time).min(1.0);
        let swell = (PI * t).sin();
        let edge = (2.0 * u - 1.0).abs().powi(5);
        // (Spreading as it falls further than the prototype's, by the square of how far down.)
        let spread = 1.0 + spread(top - bottom) * t * t;
        let mut across = (u - 0.5) * terrain::FALL_WIDTH * (1.0 - 0.045 * swell + 0.035 * t) * spread;
        // (Ragged by at most twice the prototype's: by the full 3.5 its drop is to this one's, its
        // outermost columns swung across one another.)
        across += scale.min(RAGGED_MOST) * edge * t * (0.075 * (33.0 * t + 8.0 * u).sin() + 0.045 * (75.0 * t - 18.0 * u).sin());
        let x = terrain::FALL_X + across + bank_offset(u, t);
        let ridge = 0.049 * (43.0 * u + 7.0 * t + 2.0 * (6.0 * t + 9.0 * u).sin()).sin()
            + 0.025 * (107.0 * u - 15.0 * t + 3.0 * (19.0 * u + t * 4.0).sin()).sin()
            + 0.105 * (16.0 * u + 8.0 * t).sin();
        // Freeze each streamline's launch at the lip. Lateral surface detail cannot change
        // its departure point or horizontal speed. Fade the small ridges at both contacts.
        let ridge_weight = 4.0 * t * t * (1.0 - t);
        let z = lip_z(u) - launch_speed(u) * elapsed + ridge * ridge_weight;
        let height = top - 0.5 * terrain::GRAVITY * elapsed * elapsed;
        Vector3::new(x, height, z)
    };
    let stride = columns + 1;
    let layer = (rows + 1) * stride;
    // The lip's rock under each column, and how deep the water is over it: the full depth the
    // drop carries over the edge (plant_life 3a2013a's `lip_bed` and `lip_depths`).
    let rocks: Vec<(f32, f32)> = (0..=columns).map(|i| terrain.lip_rock(place(i as f32 / columns as f32, 0.0).x)).collect();
    let lip_depths: Vec<f32> = rocks.iter().map(|(height, _)| (top - height).max(0.0)).collect();
    let mut points = Vec::with_capacity(2 * layer);
    let west = place(0.0, -(approach as f32)).x;
    let solids = Solids::new(terrain);
    for back in [false, true] {
        let mut along = vec![0.0f32; stride];
        for j in 0..=rows {
            let r = j as f32 - approach as f32;
            let elapsed = time_at(r);
            let t = (elapsed / fall_time).min(1.0);
            // How far back along the level water: 1 where it begins.
            let approaching = (-r / approach as f32).clamp(0.0, 1.0);
            for i in 0..=columns {
                let u = i as f32 / columns as f32;
                let front = place(u, r);
                if j > 0 {
                    along[i] += (front - place(u, r - 1.0)).norm();
                }
                let mut at = front;
                if back {
                    let (rock_height, rock_z) = rocks[i];
                    at = if r < 0.0 {
                        // Under it on the level water: on the bed, buried a little in it, the
                        // more the further from the lip (plant_life's `approach_back`).
                        let distance = (front.z - terrain::cliff_z(front.x)).max(0.0);
                        let burial = terrain::UPPER_BED_OVERLAP * (distance / 0.70).clamp(0.0, 1.0);
                        let bed = terrain.upper_bed(front.x, front.z);
                        Vector3::new(front.x, (front.y - 0.018).min(bed - burial), front.z)
                    } else if r == 0.0 {
                        // At the lip, on its rock.
                        Vector3::new(front.x, (front.y - 0.018).min(rock_height), rock_z)
                    } else {
                        // Falling: the depth over the lip, thinning as it speeds up, set in toward
                        // the cliff, never into its rock (plant_life's `drop_back`).
                        // Straight in from the face, square to its column and with nothing along
                        // x, as plant_life's `add_water_body` sets it (a normal taken across the
                        // face too picked up its ragged edges, and its columns crossed - rows of
                        // underside showing through it).
                        let along = place(u, r + 0.01) - place(u, (r - 0.01).max(0.0));
                        let inward = Vector3::new(0.0, along.z, -along.y).try_normalize(1e-9).unwrap_or(Vector3::z());
                        // (Toward the cliff.)
                        let inward = if inward.z - inward.y < 0.0 { -inward } else { inward };
                        let thickness = falling_thickness(&lip_depths, i, t, launch_speed(u), terrain::GRAVITY * elapsed);
                        let back = front + inward * thickness;
                        // Stopped against the cliff along its section, a little into it, so
                        // neither leaves a slit where they meet (plant_life 10e5c31).
                        let mut back = solids.cliff_along(front, back, 0.012).unwrap_or(back);
                        // The underside's shoulders rounded, the front lip kept (plant_life
                        // 798025a). (After the cliff stops it, where plant_life tucks it first: the
                        // cliff's rough face stopped some edge columns short of their tuck and not
                        // their neighbours, and they crossed.)
                        let across = 2.0 * u - 1.0;
                        back.x -= across.powi(9) * 0.12 * ((thickness - 0.018) / 0.60).clamp(0.0, 1.0);
                        back
                    };
                }
                // Falling, resting on what it reaches - a boulder at its foot, the ground, the
                // cliff - rather than passing into it: its face a film's thickness over it, its
                // underside closer - and against the cliff, as set above, no more than its
                // overlap into it (where its edge leaves the lip already in the bank's rock).
                if r > 0.0 {
                    at = if back { solids.rest(at, 0.012, -0.012) } else { solids.rest(at, 0.035, 0.035) };
                }
                // Clear on the level water and over the crest, aerating within half its fall.
                let fraction = (t / 0.47).clamp(0.0, 1.0);
                let air = fraction * fraction * (3.0 - 2.0 * fraction);
                let speed = if r < 0.0 {
                    terrain::upper_current(at.x, at.z)
                } else {
                    launch_speed(u).hypot(terrain::GRAVITY * elapsed)
                };
                let crest = ((1.0 - approaching) * 1.7).clamp(0.0, 1.0) * (1.0 - (t / 0.40).clamp(0.0, 1.0));
                let crest = crest * crest * (3.0 - 2.0 * crest);
                points.push(CurtainPoint { position: at, across: front.x - west, along: along[i], speed, air, falling: r >= 0.0, crest });
            }
        }
    }
    let (stride, layer) = (stride as u32, layer as u32);
    let mut triangles = Vec::with_capacity(4 * columns * rows + 4 * (rows + columns));
    for j in 0..rows as u32 {
        for i in 0..columns as u32 {
            let k = j * stride + i;
            triangles.push([k, k + stride, k + 1]);
            triangles.push([k + 1, k + stride, k + stride + 1]);
            let k = k + layer;
            triangles.push([k, k + 1, k + stride]);
            triangles.push([k + 1, k + stride + 1, k + stride]);
        }
    }
    // Its sides and its foot closed, front to back; not where it joins the upper river (an end
    // cap there refracts like a seam).
    let mut wall = |a: u32, b: u32| {
        triangles.push([a, b, a + layer]);
        triangles.push([b, b + layer, a + layer]);
    };
    // (Each wall runs along its edge the other way from the face and the underside beside it, as
    // a closed body's triangles must: the side walls ran the same way, wound inside out - the near
    // one left undrawn, a gap down the curtain's edge, the far one drawn through it, a line.)
    for j in 0..rows as u32 {
        wall((j + 1) * stride, j * stride);
        wall(j * stride + columns as u32, (j + 1) * stride + columns as u32);
    }
    for i in 0..columns as u32 {
        let k = rows as u32 * stride + i;
        wall(k + 1, k);
    }
    (points, triangles)
}

/// How thick column `column` of the falling water is, `t` of the way through its fall, leaving the
/// lip at `launch` m/s and falling at `falling` m/s by then, with `depths` over the lip across it
/// (plant_life 10e5c31's `falling_thickness`). At the lip, the depth over its rock; once
/// airborne the flanks widen, taking their depth from further in (so each side spans the falling
/// body rather than tapering to a thin edge); and the flow kept as it speeds up, the strip
/// thinning as its speed grows.
pub fn falling_thickness(depths: &[f32], column: usize, t: f32, launch: f32, falling: f32) -> f32 {
    let toward_center = (t / 0.14).clamp(0.0, 1.0);
    let toward_center = toward_center * toward_center * (3.0 - 2.0 * toward_center);
    let columns = depths.len() - 1;
    let middle = columns as f32 / 2.0;
    let across = (column as f32 - middle) / middle;
    let sample = column as f32 - across.powi(7) * middle * 0.46 * toward_center;
    let first = (sample as usize).min(columns - 1);
    let weight = sample - first as f32;
    let depth = depths[first] * (1.0 - weight) + depths[first + 1] * weight;
    let speed = launch.hypot(falling);
    (depth * launch / speed.max(1e-6)).max(0.018)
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
        let across = random.between(-1.85, 1.85);
        let x = landing.x + (across + 6.3 * downstream) * FOAM_SPREAD;
        // Along the curtain's bowed landing line (plant_life 11b6d76).
        let bow = terrain::curtain_bow(0.5 + across / terrain::FALL_WIDTH);
        let z = landing.z - bow + (random.between(-1.0, 1.0) * (0.48 + 0.90 * downstream) - 0.19 * (downstream * PI).sin()) * FOAM_SPREAD;
        let length = random.between(0.065, 0.56) * (1.0 + 0.35 * downstream) * FOAM_SPREAD;
        let width = random.between(0.019, 0.16) * (1.0 - 0.55 * downstream) * FOAM_SPREAD;
        let phase = random.between(0.0, TAU);
        let y = landing.y + 0.002 * (patch % 7) as f32;
        let middle = vertices.len() as u32;
        // (Its normal: how far downstream it lies, and its phase, for its coverage.)
        let own = Vector3::new(downstream, phase, 0.0);
        vertices.push(vertex(Vector3::new(x, y, z), Vector2::new(0.0, 0.0), own));
        // Round it, the first point again at the end, so the way round runs 0 to 1 without
        // wrapping back across a triangle.
        for k in 0..=AROUND {
            let angle = TAU * k as f32 / AROUND as f32;
            let rim = 1.0 + 0.24 * (3.0 * angle + phase).sin() + 0.16 * (7.0 * angle - phase).sin();
            let at = Vector3::new(x + length * rim * angle.cos(), y, z + width * rim * angle.sin() + 0.16 * rim * angle.cos() * phase.sin());
            vertices.push(vertex(at, Vector2::new(k as f32 / AROUND as f32, 1.0), own));
        }
        for k in 0..AROUND as u32 {
            triangles.push(TriangleDefinition([middle, middle + 1 + k, middle + 2 + k]));
        }
    }
    surface(vertices, triangles)
}

/// The spray rising off the foot of the fall at `landing`: quads, each round its own middle (see
/// `falls.shader`).
/// How many fine droplets the falling sheet throws off at a time.
const FINE_SPRAY: usize = 4000;

/// The fine spray: a quad for each droplet, its corners the signs of its texture coordinates, its
/// normal three numbers of its own (see `falls.shader`, mode 4). Its places, which the shader does
/// not use, spread over the falls from its lip (`top`) to past where it lands (`landing`), so that
/// the mesh's bounds hold the spray and it is not left out when its first corner is out of view.
fn fine_spray(seed: u64, top: f32, landing: Vector3<f32>) -> SurfaceData {
    let mut random = Random(seed ^ 0xf1e5_9a7);
    let mut vertices = Vec::with_capacity(FINE_SPRAY * 4);
    let mut triangles = Vec::with_capacity(FINE_SPRAY * 2);
    for _ in 0..FINE_SPRAY {
        let own = Vector3::new(random.unit(), random.unit(), random.unit());
        let place = Vector3::new(
            landing.x + random.between(-6.0, 6.0),
            random.between(landing.y, top + 1.0),
            random.between(landing.z - 8.0, terrain::cliff_z(terrain::FALL_X) + 0.5),
        );
        let first = vertices.len() as u32;
        for corner in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vertices.push(vertex(place, Vector2::new(corner.0, corner.1), own));
        }
        triangles.push(TriangleDefinition([first, first + 1, first + 2]));
        triangles.push(TriangleDefinition([first, first + 2, first + 3]));
    }
    surface(vertices, triangles)
}

/// The mist's box, from its least corner `low` to its most `high`: its six faces.
/// Seed an underwater plume across the impact. Each quad stores its maximum dive and seeds
/// for its phase, rise rate, and size. The shader animates it with the existing falls clock.
fn impact_bubbles(terrain: &Terrain, seed: u64, landing: Vector3<f32>) -> (SurfaceData, Vector3<f32>) {
    const BUBBLES: usize = 384;
    let mut random = Random(seed ^ 0xa1b8_b1e5);
    let mut vertices = Vec::with_capacity(BUBBLES * 4 + 2);
    let mut triangles = Vec::with_capacity(BUBBLES * 2);
    let width = terrain::FALL_WIDTH * (1.0 + spread(terrain::upper_reach(0.0).3 - terrain::RIVER_WATER));
    let center = Vector3::new(landing.x, terrain::RIVER_WATER, landing.z);
    let extent = Vector3::new(width * 0.5 + 1.1, 3.55, terrain::curtain_bow(0.5) + 2.2);
    for _ in 0..BUBBLES {
        let u = random.unit();
        let x = landing.x + (u - 0.5) * width;
        let z = landing.z - terrain::curtain_bow(u) + random.between(-0.34, 0.34);
        // Keep the plume clear of the bed along the downstream drift.
        let bed = [0.0, 0.9, 1.8].into_iter()
            .flat_map(|drift| [-0.9, 0.0, 0.9].map(|dx| terrain.height(x + dx, z - drift)))
            .fold(f32::NEG_INFINITY, f32::max);
        let depth = (terrain::RIVER_WATER - bed - 0.18).clamp(0.0, 3.4);
        if depth < 0.25 {
            continue;
        }
        let parameters = Vector3::new(depth * random.between(0.35, 1.0), random.unit(), random.unit());
        let origin = Vector3::new(x, terrain::RIVER_WATER, z);
        let first = vertices.len() as u32;
        for corner in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
            vertices.push(vertex(origin - center, Vector2::new(corner.0, corner.1), parameters));
        }
        triangles.push(TriangleDefinition([first, first + 1, first + 2]));
        triangles.push(TriangleDefinition([first, first + 2, first + 3]));
    }
    // A symmetric local bound keeps the mesh's sort center at the camera child.
    for corner in [-extent, extent] {
        vertices.push(vertex(corner, Vector2::zeros(), Vector3::zeros()));
    }
    (surface(vertices, triangles), center)
}

fn mist_box(low: Vector3<f32>, high: Vector3<f32>) -> SurfaceData {
    let corner = |k: usize| Vector3::new(if k & 1 == 0 { low.x } else { high.x }, if k & 2 == 0 { low.y } else { high.y }, if k & 4 == 0 { low.z } else { high.z });
    let vertices = (0..8).map(|k| vertex(corner(k), Vector2::zeros(), Vector3::y())).collect();
    let faces = [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]];
    let triangles = faces.iter().flat_map(|[a, b, c, d]| [TriangleDefinition([*a, *b, *c]), TriangleDefinition([*a, *c, *d])]).collect();
    surface(vertices, triangles)
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_curtains_columns_never_cross() {
        // Each row of its face and its underside runs west to east in order: where neighbouring
        // columns cross, its
        // triangles turn inside out, and the closed body's inside is not drawn - rows of holes.
        let terrain = Terrain::new(crate::game::SEED);
        let upper = terrain.channels.iter().find(|c| c.falls).expect("an upper river");
        let top = upper.water(upper.points.len() - 1);
        let landing = terrain::cliff_z(terrain::FALL_X) - terrain::landing_out();
        let join = [Vector3::new(terrain::FALL_X - 1.9, top, terrain::cliff_z(terrain::FALL_X) + 0.9), Vector3::new(terrain::FALL_X + 1.9, top, terrain::cliff_z(terrain::FALL_X) + 0.9)];
        let (points, _) = curtain(&terrain, top, terrain::RIVER_WATER + 0.026, landing, join);
        let stride = CURTAIN_COLUMNS + 1;
        let rows = points.len() / 2 / stride;
        let mut crossed = Vec::new();
        for layer in [0, rows * stride] {
            for j in APPROACH_ROWS..rows {
                for i in 0..CURTAIN_COLUMNS {
                    let (a, b) = (points[layer + j * stride + i].position, points[layer + j * stride + i + 1].position);
                    if b.x <= a.x {
                        crossed.push((layer > 0, j - APPROACH_ROWS, i));
                    }
                }
            }
        }
        assert!(crossed.is_empty(), "{} crossings, e.g. (underside, row, column) {:?}", crossed.len(), &crossed[..crossed.len().min(12)]);
    }

    #[test]
    fn the_curtain_is_wound_one_way_round() {
        // Every side shared by two of its triangles runs one way in one and the other way in the
        // other: the whole body wound alike, its outside one side of every triangle.
        let terrain = Terrain::new(crate::game::SEED);
        let landing = terrain::cliff_z(terrain::FALL_X) - terrain::landing_out();
        let (left, right) = terrain.upper_shores(terrain::JOIN_DISTANCE);
        let join = [left, right].map(|x| Vector3::new(x, 30.2, terrain::cliff_z(x) + terrain::JOIN_DISTANCE));
        let (_, triangles) = curtain(&terrain, 30.2, 0.04, landing, join);
        let mut directed: std::collections::HashMap<(u32, u32), u32> = std::collections::HashMap::new();
        for t in &triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *directed.entry((a, b)).or_default() += 1;
            }
        }
        let same_way: Vec<_> = directed.iter().filter(|(_, n)| **n > 1).map(|(e, _)| *e).collect();
        let unmatched = directed.keys().filter(|(a, b)| !directed.contains_key(&(*b, *a))).count();
        assert!(same_way.is_empty(), "{} sides run the same way twice, e.g. {:?}", same_way.len(), &same_way[..same_way.len().min(6)]);
        // Unmatched: only the open end where it joins the upper river - its face's and its
        // underside's edges there, and the two walls' ends between them.
        assert_eq!(unmatched, 2 * CURTAIN_COLUMNS + 2, "{unmatched} sides unmatched");
    }

    #[test]
    fn the_curtain_rests_on_what_it_meets() {
        let terrain = Terrain::new(crate::game::SEED);
        let upper = terrain.channels.iter().find(|c| c.falls).expect("an upper river");
        let top = upper.water(upper.points.len() - 1);
        let landing = terrain::cliff_z(terrain::FALL_X) - terrain::landing_out();
        let (left, right) = terrain.upper_shores(terrain::JOIN_DISTANCE);
        let join = [left, right].map(|x| Vector3::new(x, top, terrain::cliff_z(x) + terrain::JOIN_DISTANCE));
        let (points, _) = curtain(&terrain, top, terrain::RIVER_WATER + 0.026, landing, join);
        let solids = Solids::new(&terrain);
        assert!(solids.boulders.iter().all(|b| b.triangles.len() > 100), "the boulders' mesh is read");
        // (Its underside may reach 1.2 cm into the cliff where it meets it, leaving no slit.)
        let into_cliff = |p: Vector3<f32>| crate::cliff::face_z(&terrain, p.x, p.y).map_or(0.0, |face| p.z - face);
        let inside: Vec<_> = points
            .iter()
            .filter(|p| p.falling && solids.inside(p.position).is_some())
            .filter(|p| solids.inside(p.position - Vector3::z() * 0.0125).is_some() || into_cliff(p.position) <= 0.0)
            .map(|p| p.position)
            .collect();
        assert!(inside.is_empty(), "{} of the falling curtain inside rock or ground, e.g. {:?}", inside.len(), &inside[..inside.len().min(4)]);
        // And it meets the western boulder: some of it lies on its top.
        let on = points.iter().filter(|p| p.falling && solids.boulders.iter().any(|b| b.top(p.position.x, p.position.z).is_some_and(|(t, _)| (p.position.y - t) < 0.05 && p.position.y > t))).count();
        assert!(on > 0, "none of it on a boulder");
    }

    #[test]
    fn falling_water_widens_its_flanks_and_thins_as_it_speeds_up() {
        // A trough 2 m deep in the middle, nothing over the rock at its banks.
        let depths: Vec<f32> = (0..=96).map(|i| 2.0 * (1.0 - ((i as f32 - 48.0) / 48.0).powi(2))).collect();
        // At the lip, the depth over its rock; then thinning as it speeds up, keeping its flow.
        assert!((falling_thickness(&depths, 48, 0.0, 1.7, 0.0) - 2.0).abs() < 1e-6);
        assert!((falling_thickness(&depths, 48, 0.5, 1.7, 1.7) - 2.0 / 2f32.sqrt()).abs() < 1e-5);
        // At the bank, a film at the lip; once airborne, as deep as water further in.
        assert!((falling_thickness(&depths, 0, 0.0, 1.7, 0.0) - 0.018).abs() < 1e-6);
        assert!(falling_thickness(&depths, 0, 0.3, 1.7, 0.0) > 0.8);
    }

    #[test]
    fn the_curtain_falls_from_the_lip_to_the_river_out_from_the_cliff() {
        let landing = terrain::cliff_z(terrain::FALL_X) - terrain::landing_out();
        let terrain = Terrain::new(crate::game::SEED);
        let (left, right) = terrain.upper_shores(terrain::JOIN_DISTANCE);
        let join = [left, right].map(|x| Vector3::new(x, 30.2, terrain::cliff_z(x) + terrain::JOIN_DISTANCE));
        let (points, triangles) = curtain(&terrain, 30.2, 0.04, landing, join);
        let vertices = points.iter().map(|p| p.position).collect::<Vec<_>>();
        // Closed but where it joins the upper river: every side of its triangles shared by two,
        // but for the front and back of its first row.
        let mut sides: std::collections::HashMap<(u32, u32), u32> = Default::default();
        for t in &triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *sides.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        let open = sides.values().filter(|&&k| k != 2).count();
        assert_eq!(open, 2 * 96 + 2, "{open} open sides");
        // Clear where it joins, its back straight under its front there, on the upper river's bed
        // (plant_life 3a2013a: the full channel depth feeds the drop).
        let half = points.len() / 2;
        let (front, back) = (points[48].position, points[half + 48].position);
        let bed = terrain.upper_bed(front.x, front.z);
        assert!(points[48].air == 0.0 && (front.xz() - back.xz()).norm() < 1e-4, "{front:?} over {back:?}");
        assert!(back.y < front.y - 0.5 && (back.y - bed).abs() <= terrain::UPPER_BED_OVERLAP + 1e-3, "{back:?} on the bed at {bed}");
        let top = vertices.iter().map(|p| p.y).fold(f32::MIN, f32::max);
        let low = vertices.iter().map(|p| p.y).fold(f32::MAX, f32::min);
        assert!((top - 30.2).abs() < 0.05 && low <= terrain::RIVER_WATER - SUBMERGED_FOOT + 1e-4, "{top} to {low}");
        let stride = CURTAIN_COLUMNS + 1;
        let mid = CURTAIN_COLUMNS / 2;
        let at = |row: usize| points[(APPROACH_ROWS + row) * stride + mid];
        assert!((at(FALL_ROWS).position.y - 0.04).abs() < 1e-4);
        assert!((at(FALL_ROWS).position.z - (landing - terrain::curtain_bow(0.5))).abs() < 1e-4);
        assert!(at(FALL_ROWS + 1).position.y < terrain::RIVER_WATER);
        let quarter_drop = at(0).position.y - at(FALL_ROWS / 4).position.y;
        let half_drop = at(0).position.y - at(FALL_ROWS / 2).position.y;
        assert!((half_drop - 4.0 * quarter_drop).abs() < 1e-4);
        assert!(at(FALL_ROWS).speed > at(FALL_ROWS / 2).speed);
        // Landing in the river, out past its near bank.
        let lowest = vertices.iter().fold(vertices[0], |a, &b| if b.y < a.y { b } else { a });
        assert!(lowest.z < terrain::river_north(lowest.x) - 1.0, "lands at {lowest:?}");
        // Every point of it out in front of the cliff's face (whose relief stands under a meter out
        // there), the lower the further - but for where it begins, on the upper river's level
        // water, before the lip.
        for (index, p) in vertices.iter().enumerate() {
            let out = terrain::cliff_z(p.x) - p.z;
            assert!(out > -terrain::JOIN_DISTANCE - 0.35, "{p:?} behind the lip");
            // Behind the lip, its underside on the upper river's bed, buried no more than plant_life
            // buries it (3a2013a) - or just under its surface, where that tucks into the bank.
            if index >= half && out < -0.5 {
                let bed = terrain.upper_bed(p.x, p.z);
                let surface = vertices[index - half].y;
                assert!(p.y > bed - terrain::UPPER_BED_OVERLAP - 0.01 || (p.y - (surface - 0.018)).abs() < 1e-4, "{p:?} under the bed at {bed}");
            }
            if p.y < 28.0 {
                assert!(out > 0.55, "{p:?} only {out} m out from the cliff");
            }
        }
    }
}
