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

impl ImpactRock {
    /// The top of it.
    pub fn top(&self, terrain: &Terrain) -> f32 {
        let rock = crate::floor::ROCKS[0];
        terrain.height(self.at.x, self.at.y) - self.sunk + (1.0 - rock.sink) * rock.kind.height * self.scale
    }

    /// Whether `p` is inside it: within its footprint (the boulder's, unturned) and under its top.
    fn holds(&self, terrain: &Terrain, p: Vector3<f32>) -> bool {
        let d = Vector2::new((p.x - self.at.x) / (0.45 * self.scale), (p.z - self.at.y) / (0.36 * self.scale));
        d.norm_squared() < 1.0 && p.y < self.top(terrain)
    }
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
    let rocks = impact_rocks(terrain);
    // Half a frame of the prototype's 24 a second.
    let dt = 0.5 / 24.0;
    // What the drop at `p` is in, if anything - water or not - and the way out of it.
    let inside = |p: Vector3<f32>| -> Option<(bool, Vector3<f32>)> {
        if let Some(face) = crate::cliff::face_z(terrain, p.x, p.y) {
            if p.z > face && p.z < face + 3.0 {
                return Some((false, Vector3::new(0.0, 0.0, -1.0)));
            }
        }
        // The boulders at its foot (as the prototype bakes its spray against them).
        if let Some(rock) = rocks.iter().find(|r| r.holds(terrain, p)) {
            let out = Vector3::new(p.x - rock.at.x, 0.0, p.z - rock.at.y).try_normalize(1e-6).unwrap_or(Vector3::y());
            return Some((false, (out + Vector3::y() * 0.8).normalize()));
        }
        let ground = terrain.height(p.x, p.z);
        if p.y < ground {
            let e = 0.1;
            let normal = Vector3::new(
                terrain.height(p.x - e, p.z) - terrain.height(p.x + e, p.z),
                2.0 * e,
                terrain.height(p.x, p.z - e) - terrain.height(p.x, p.z + e),
            )
            .normalize();
            return Some((false, normal));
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
    let shores: Vec<(f32, f32)> = (0..=approach)
        .map(|k| {
            let distance = terrain::JOIN_DISTANCE * (approach - k) as f32 / approach as f32;
            let (left, right) = terrain.upper_shores(distance);
            // Cover the shallow strip between the sampled shoreline and the rendered bank.
            // Bury the last few centimeters into the bank, fading the overlap to zero at the lip.
            let overlap = 0.36 * (distance / 0.45).clamp(0.0, 1.0);
            let bury = |shore: f32, direction: f32| {
                for step in 1..=8 {
                    let x = shore + direction * overlap * step as f32 / 8.0;
                    if terrain.upper_bed(x, terrain::cliff_z(x) + distance) > top + 0.045 {
                        return x;
                    }
                }
                shore + direction * overlap
            };
            if k == 0 || k == approach {
                (left, right)
            } else {
                (bury(left, -1.0), bury(right, 1.0))
            }
        })
        .collect();
    let lip_z = |u: f32| terrain::cliff_z(terrain::FALL_X + (u - 0.5) * terrain::FALL_WIDTH);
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
        let x = terrain::FALL_X + across;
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
    let mut points = Vec::with_capacity(2 * layer);
    let west = place(0.0, -(approach as f32)).x;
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
                        let depth = top - rock_height;
                        let thickness = falling_thickness(depth, t);
                        let mut back = front + inward * thickness;
                        back.z = back.z.min(rock_z);
                        // The underside tucked in under the falling edges, so each flank shows a
                        // rounded shoulder from the side (plant_life fd335b4) - by the strand's
                        // thickness: there the prototype's bed has pinched out to nothing, where
                        // this upper river is still a meter deep at its banks, and as much tuck
                        // as that took the underside's last columns across one another.
                        let across = 2.0 * u - 1.0;
                        let strand = falling_thickness(0.0, t);
                        back.x -= across.powi(9) * 0.40 * (strand - 0.018) * (t / 0.13).clamp(0.0, 1.0);
                        back
                    };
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

/// How thick the falling water is, `t` of the way through its fall, with `depth` over the lip
/// where it left (plant_life fd335b4's `falling_thickness`): the depth stretched thinner as it
/// speeds up - but where the bed pinches out at the banks, once airborne, surface tension gathers
/// the edges into thicker strands down both flanks.
pub fn falling_thickness(depth: f32, t: f32) -> f32 {
    let stretched = depth.max(0.0) / (1.0 + 16.0 * t * t).sqrt();
    let growth = (t / 0.13).clamp(0.0, 1.0);
    let growth = growth * growth * (3.0 - 2.0 * growth);
    let edge = 0.018 + growth * (0.125 + 0.055 * (PI * t).sin());
    stretched.max(edge)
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
    fn falling_water_keeps_strands_down_its_flanks() {
        // Over the middle, the depth over the lip, thinning as it falls.
        assert!((falling_thickness(2.0, 0.0) - 2.0).abs() < 1e-6);
        assert!(falling_thickness(2.0, 0.5) < falling_thickness(2.0, 0.2));
        // At the banks, nothing over the lip: a film at first, then a strand 12.5 to 18 cm thick.
        assert!((falling_thickness(0.0, 0.0) - 0.018).abs() < 1e-6);
        assert!((falling_thickness(0.0, 0.5) - 0.198).abs() < 1e-3);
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
