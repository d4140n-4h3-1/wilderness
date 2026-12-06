//! The water in the river and the streams: a ribbon along each channel at its water's height,
//! drawn with the Birch Glade's flowing-water shader (from plant_life's
//! `environments/birch-glade/hydroxus`): clear over the shallows and darker where deep (it reads
//! the depth of the bed below), the sky and the sun mirrored in its ripples, foam where it runs
//! against banks and stones.
//!
//! The ribbon follows each bank's own waterline, reaching on under the banks as the Birch Glade's
//! does, so that the ground makes the water's edge where the shader fades the shallows out. Its
//! first texture coordinates are in meters, as the shader wants them: along, how far downstream;
//! across, from its right edge.
//!
//! The water runs as gravity drives it: each stretch at the speed its fall gives it (see
//! [`Channel::speed`]), carried in its vertices' normals with how steeply it falls, which the
//! shader carries its ripples along at and roughens them and whitens them by.
//!
//! Where a stream meets the river, the two are joined as plant_life's water join tool
//! (`assets/terrain/hydroxus-terrain/hydroxus_water_join.py`) joins them - see [`join`], a port of
//! its `join_water_channels` - and both are told of the junction it finds, where the shader blends
//! their ripples into one. The water is hazed as the renderer's fog would, since it is drawn after
//! the fog.
//!
//! The water mirrors what stands near it on screen, and ripples in rings round what stands in it -
//! rocks, and the player wading - as plant_life's `set_reflection_strength` and
//! `update_obstacles` have it (each surface told of at most eight contacts, those nearest the eye),
//! the rings drawn out downstream as far as the water runs fast there, round where it is still.
//!
//! The ponds and springs are each a level surface over their basin, as the tool's Pond or Spring
//! lays it (see [`basin`]), their ripples slower and lower and their foam less, as plant_life's
//! sample sets them; each spring's stream is joined to it as the stream is to the river.

use crate::terrain::{BASIN_WATER, Basin, Channel, Current, Terrain, side_of};
use fyrox::core::math::TriangleDefinition;
use fyrox::{
    asset::untyped::ResourceKind,
    core::{
        algebra::{Vector2, Vector3, Vector4},
        color::Color,
        log::Log,
        pool::Handle,
        uuid::Uuid,
    },
    material::{
        Material, MaterialResource,
        shader::{Shader, ShaderResource},
    },
    scene::{
        Scene,
        base::BaseBuilder,
        mesh::{
            MeshBuilder, RenderPath,
            buffer::{TriangleBuffer, VertexBuffer},
            surface::{SurfaceBuilder, SurfaceData, SurfaceResource},
            vertex::StaticVertex,
        },
        node::Node,
    },
};
use std::collections::HashMap;

const SHADER: &str = include_str!("water.shader");
/// How far plant_life's wind-ripple map repeats, in meters (b2c5f12's `TILE_METERS`).
const RIPPLE_TILE: f32 = 14.0;
/// How strongly plant_life's normal map bends the light (its "Strength").
const RIPPLE_STRENGTH: f32 = 1.25;

/// The wind's ripples on Fern River, as plant_life b2c5f12's `ripple_normals` makes them, but as
/// waves the shader sums rather than a map sampled (a map so fine needs its mipmaps, and a sum
/// can let each wave go as it gets too fine to see): long crests across the river, four waves
/// at each of four frequencies a tile, and a weaker set four times as fine crossing them, each
/// swelling and fading along a slow beat. Each wave: its wavevector over the world's x and z in
/// radians a meter, its height (bent as strongly as plant_life's map bends it), and its phase;
/// and the beats' phases, four to a vector.
///
/// (plant_life's tile lies along Blender's x, which is downstream - the world's east, -x - and
/// its y across the river, the world's north, +z.)
pub fn wind_ripples(random: &mut crate::random::Random) -> (Vec<Vector4<f32>>, Vec<Vector4<f32>>) {
    let radians = std::f32::consts::TAU / RIPPLE_TILE;
    let (mut waves, mut turns) = (Vec::with_capacity(32), Vec::with_capacity(32));
    for (frequencies, amplitude) in [([3, 7, 11, 15], 0.045f32), ([18, 24, 32, 44], 0.010)] {
        for frequency in frequencies {
            for _ in 0..4 {
                // numpy's `integers(low, high)`: from `low` up to, not including, `high`.
                let (low, high) = (-(2.max(frequency / 3)), 3.max(frequency / 3 + 1));
                let across = low + (random.unit() * (high - low) as f32) as i32;
                let across = across.min(high - 1);
                let phase = random.between(0.0, std::f32::consts::TAU);
                turns.push(random.between(0.0, std::f32::consts::TAU));
                let height = RIPPLE_STRENGTH * amplitude / (4.0 + frequency as f32 * 0.15);
                waves.push(Vector4::new(-(frequency as f32) * radians, across as f32 * radians, height, phase));
            }
        }
    }
    let turns = turns.chunks(4).map(|t| Vector4::new(t[0], t[1], t[2], t[3])).collect();
    (waves, turns)
}

/// How far apart the wind is sampled over the water, in meters, and how many samples a side:
/// the gusts are some 26 m across (see `wind.rs`), their eddies a third of that.
const WIND_GRID_STEP: f32 = 8.0;
const WIND_GRID: usize = 13;
/// How far the eye goes before the ripples turn about a new middle: they turn with the wind
/// about one point, and the further from it, the faster a turn sweeps them across the water.
const RIPPLE_PIVOT_REACH: f32 = 16.0;
/// How long the longer waves take to build or die down to what the wind is doing, in seconds;
/// the fine ripples answer each gust at once.
const LONG_WAVES_SETTLE: f32 = 6.0;
/// How fast Fern River carries its ripples downstream, about, along x and z (plant_life b2c5f12
/// drifts its map at much this).
const RIPPLE_CURRENT: Vector2<f32> = Vector2::new(-0.54, 0.0);

/// How the wind's ripples lie on a water (the shader's `windRippleMode`): in place of its own
/// waves (Fern River, as plant_life's; still water, whose own waves were the only wind it had),
/// or over them (the upper river, whose own are its current's).
const RIPPLES_INSTEAD: f32 = 1.0;
const RIPPLES_OVER: f32 = 2.0;

/// How much the wind roughens the water, against the wind plant_life's ripples were made for
/// (a push of a half, 4 m/s): none to speak of under about 1 m/s (glassy, Beaufort 0), rising
/// with the wind from there (ripples, then wavelets), at most twice as much; a little always,
/// from the current.
fn ripple_response(push: f32) -> f32 {
    let speed = push * crate::hud::METERS_PER_SECOND;
    let rising = ((speed - 0.8) / 1.6).clamp(0.0, 1.0);
    (rising * rising * (3.0 - 2.0 * rising) * speed / 4.0).clamp(0.0, 2.0).max(0.12)
}

/// Fern River's wind ripples (see [`wind_ripples`]) answering the wind: turned so their crests
/// lie across it, each running downwind at its own speed - the speed of a wave so long on water
/// so deep, gravity's and surface tension's (longer waves faster) - and carried downstream; the
/// fine ones as high as the wind where they are now, gust by gust, the long ones building and
/// dying down more slowly, with the wind over the water about the eye. One set to a kind of
/// water, each carried by its own current: Fern River's, the upper river's, the still water's.
#[derive(Debug, Default, PartialEq)]
struct WindRipples {
    /// The waters it lies on, how (see [`RIPPLES_INSTEAD`]), how fast they carry it along x and
    /// z, and how deep they are, about (the longer waves feel the bed).
    materials: Vec<MaterialResource>,
    mode: f32,
    current: Vector2<f32>,
    depth: f32,
    /// Each wave's wavevector as plant_life makes it (its crests across -x, which the wind is
    /// turned to), height, phase about the pivot, and its beat's phase.
    waves: Vec<(Vector2<f32>, f32, f32, f32)>,
    /// Where they turn about, along x and z.
    pivot: Vector2<f32>,
    /// How high the long waves stand, against plant_life's.
    long: f32,
}

impl WindRipples {
    fn new(random: &mut crate::random::Random, materials: Vec<MaterialResource>, mode: f32, current: Vector2<f32>, depth: f32) -> Self {
        let (waves, turns) = wind_ripples(random);
        let turns: Vec<f32> = turns.iter().flat_map(|t| [t.x, t.y, t.z, t.w]).collect();
        let waves = waves.iter().zip(turns).map(|(w, turn)| (Vector2::new(w.x, w.y), w.z, w.w, turn)).collect();
        let mut ripples = Self { materials, mode, current, depth, waves, pivot: Vector2::zeros(), long: ripple_response(0.5) };
        ripples.blow(-Vector2::x(), &WindGrid::still(), Vector3::zeros(), 0.0);
        ripples
    }

    /// The beat's wavevector, as plant_life's (`sin(2x - y)` over its tile).
    fn beat() -> Vector2<f32> {
        Vector2::new(-2.0, -1.0) * (std::f32::consts::TAU / RIPPLE_TILE)
    }

    /// How fast a wave `k` radians a meter long turns over, in radians a second.
    fn frequency(k: f32, depth: f32) -> f32 {
        ((crate::terrain::GRAVITY * k + 7.3e-5 * k * k * k) * (k * depth).tanh()).sqrt()
    }

    /// Moves them on by `dt` seconds in the wind blowing `way` (along x and z) and as strong as
    /// `grid` has it, the eye at `eye`; sets them in their waters.
    fn blow(&mut self, way: Vector2<f32>, grid: &WindGrid, eye: Vector3<f32>, dt: f32) {
        // Turned from blowing along -x to the wind's way.
        let turn = |v: Vector2<f32>| Vector2::new(-v.x * way.x + v.y * way.y, -v.x * way.y - v.y * way.x);
        // A new middle to turn about, if the eye has gone far from it: the same waves, their
        // phases taken about it.
        let eye2 = eye.xz();
        let rebase = if (eye2 - self.pivot).norm() > RIPPLE_PIVOT_REACH { eye2 - self.pivot } else { Vector2::zeros() };
        self.pivot += rebase;
        let beat = turn(Self::beat());
        let mut waves = Vec::with_capacity(self.waves.len());
        let mut turns = Vec::with_capacity(self.waves.len());
        for (k0, height, phase, beat_phase) in &mut self.waves {
            let k = turn(*k0);
            let length = k.norm();
            let omega = Self::frequency(length, self.depth);
            // (Its beat runs with the wave's group, at its group speed.)
            let group = (Self::frequency(length * 1.01, self.depth) - Self::frequency(length * 0.99, self.depth)) / (0.02 * length);
            *phase = (*phase + k.dot(&rebase) - (omega + k.dot(&self.current)) * dt).rem_euclid(std::f32::consts::TAU);
            *beat_phase = (*beat_phase + beat.dot(&rebase) - beat.dot(&(k / length * group + self.current)) * dt).rem_euclid(std::f32::consts::TAU);
            waves.push(Vector4::new(k.x, k.y, *height, *phase));
            turns.push(*beat_phase);
        }
        self.long += (grid.mean - self.long) * (1.0 - (-dt / LONG_WAVES_SETTLE).exp());
        let turns = pack(&turns);
        let samples = pack(&grid.samples);
        for material in &self.materials {
            let mut material = material.data_ref();
            material.set_property("windRippleMode", self.mode);
            material.set_property("windRipples", waves.clone());
            material.set_property("windRippleTurns", turns.clone());
            material.set_property("windPivot", Vector4::new(self.pivot.x, self.pivot.y, beat.x, beat.y));
            material.set_property("windGrid", samples.clone());
            material.set_property("windGridFrame", Vector4::new(grid.origin.x, grid.origin.y, WIND_GRID_STEP, self.long));
        }
    }
}

/// Values four to a vector, as the shader takes arrays.
fn pack(values: &[f32]) -> Vec<Vector4<f32>> {
    values.chunks(4).map(|c| Vector4::new(c[0], *c.get(1).unwrap_or(&0.0), *c.get(2).unwrap_or(&0.0), *c.get(3).unwrap_or(&0.0))).collect()
}

/// The wind over the water about the eye, on a grid fixed to the world (so that it does not swim
/// as the eye moves), as much as it roughens the water: its corner, its samples row by row
/// (along x), and their mean.
#[derive(Debug)]
struct WindGrid {
    origin: Vector2<f32>,
    samples: Vec<f32>,
    mean: f32,
}

impl WindGrid {
    fn new(wind: Option<&crate::wind::Wind>, eye: Vector3<f32>) -> Self {
        let origin = (eye.xz() / WIND_GRID_STEP).map(f32::floor) * WIND_GRID_STEP - Vector2::repeat(WIND_GRID_STEP * (WIND_GRID / 2) as f32);
        let samples: Vec<f32> = (0..WIND_GRID * WIND_GRID)
            .map(|n| {
                let at = origin + Vector2::new((n % WIND_GRID) as f32, (n / WIND_GRID) as f32) * WIND_GRID_STEP;
                ripple_response(wind.map_or(0.0, |w| w.at(at.x, at.y).norm()))
            })
            .collect();
        let mean = samples.iter().sum::<f32>() / samples.len() as f32;
        Self { origin, samples, mean }
    }

    /// Still air everywhere.
    fn still() -> Self {
        Self::new(None, Vector3::zeros())
    }
}
/// How many times a second the ripples' own slow roll turns over, under the flow that carries
/// them: as the Birch Glade's river and stream.
const RIVER_ROLL: f32 = 0.23;
const STREAM_ROLL: f32 = 0.38;
/// How many times a second the shared pattern at a junction rolls over: as plant_life's sample.
const CONFLUENCE_ROLL: f32 = 0.28;
/// How far round a junction the two waters' ripples blend into one, in meters: as plant_life's
/// sample.
const CONFLUENCE_RADIUS: f32 = 2.2;
/// And round where a stream leaves its spring: as the Birch Glade's.
const SPRING_CONFLUENCE_RADIUS: f32 = 3.0;
/// The ponds' and springs' ripples: how fast they roll, how high, and how much foam, as
/// plant_life's sample sets them (`FlowingWater::attach` and `set_surface_activity`). Still
/// water does not run: no speed to carry the ripples along.
const POND_ROLL: f32 = 0.035;
const POND_ACTIVITY: (f32, f32) = (0.30, 0.0);
const SPRING_ROLL: f32 = 0.10;
const SPRING_ACTIVITY: (f32, f32) = (0.52, FOAM);
/// How strongly each kind of water mirrors the scenery near it: as plant_life's sample.
/// (All of them fully: clearer water mirrors more. plant_life's sample has 0.55, 0.35, 0.60 and
/// 0.78.)
const RIVER_REFLECTION: f32 = 1.0;
const STREAM_REFLECTION: f32 = 1.0;
const SPRING_REFLECTION: f32 = 1.0;
const POND_REFLECTION: f32 = 1.0;
/// How much foam the water has: none, so that it is clear, not milky (plant_life's is 0.72, and
/// its springs' 0.16).
const FOAM: f32 = 0.0;
/// How many contacts a surface's shader takes, and how many times a second their rings go out.
const MOST_CONTACTS: usize = 8;
/// Which way along the water's flow coordinates its current runs, for the rings round what stands
/// in it: downstream. (How far they are drawn out is the shader's, by how fast the water runs
/// there: not at all on a pond or a spring, whose water does not run.)
const CONTACT_CURRENT: f32 = 1.0;
const CONTACT_RINGS: f32 = 1.15;
/// How many sides a basin's surface has round: as the tool's.
const BASIN_SEGMENTS: usize = 72;
/// The join tool's `blend_distance`: over how far from the river's edge a stream's water eases
/// to the river's height, in meters.
const JOIN_BLEND: f32 = 0.65;
/// The join tool's EPSILON: an area, or a line's side, too small to count.
const EPSILON: f32 = 1.0e-6;
/// How near the river's edge a vertex lies to be on the seam, in meters. (The tool's 2e-5 is
/// Blender's double-precision; these are single-precision coordinates a hundred meters out.)
const ON_SEAM: f32 = 1.0e-3;
/// How long the flow's clock runs before starting over, in seconds: a whole number of the
/// shader's flow cycles (1.6 s), so starting over does not show.
/// How long each of rain's impact rings takes to spread and fade, in seconds: plant_life's clock,
/// `(frame - 1) / 19`, at Blender's 24 frames a second (a43fea9).
const RAIN_PERIOD: f32 = 19.0 / 24.0;
const FLOW_CLOCK: f32 = 1.6 * 500.0;

/// How many of the scene's lights the water glints with: those nearest the eye.
const MOST_LAMPS: usize = 8;

/// A light the water glints with: where it is, in the shader's terms - its place and reach; its
/// colour times its brightness, and where its beam is whole (the cosine of the angle from its
/// middle); and which way it shines and where its beam is gone (for a light all round, any way
/// and -1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub place: Vector4<f32>,
    pub color: Vector4<f32>,
    pub aim: Vector4<f32>,
}

/// Every point and spot light shown in `graph`, the [`MOST_LAMPS`] nearest `eye` (by how far
/// their light has to go to reach it), for the water to glint with: the flashlight and the
/// lantern, and whatever else gives light. (The sun and the moon are the sky's: see [`Lights`].)
///
/// The lights are found among the graph's nodes once every [`LAMP_SCAN_FRAMES`] calls, kept in
/// `found` meanwhile: walking every node of a forest every frame to find two lamps cost a
/// twenty-fifth of the main thread.
pub fn lamps_near(graph: &fyrox::scene::graph::Graph, eye: Vector3<f32>, found: &mut LampNodes) -> Vec<Lamp> {
    use fyrox::{graph::SceneGraph, scene::light::{point::PointLight, spot::SpotLight}};
    let linear = |c: Color| {
        let c = c.srgb_to_linear_f32();
        Vector3::new(c.x, c.y, c.z)
    };
    if found.since == 0 || found.handles.iter().any(|&h| graph.try_get_node(h).is_err()) {
        found.handles = graph
            .pair_iter()
            .filter(|(_, node)| node.cast::<SpotLight>().is_some() || node.cast::<PointLight>().is_some())
            .map(|(handle, _)| handle)
            .collect();
        found.since = LAMP_SCAN_FRAMES;
    }
    found.since -= 1;
    let mut lamps: Vec<(f32, Lamp)> = found
        .handles
        .iter()
        .filter_map(|&handle| graph.try_get_node(handle).ok())
        .filter(|node| node.global_visibility())
        .filter_map(|node| {
            let (light, reach, aim) = if let Some(spot) = node.cast::<SpotLight>() {
                let light = spot.base_light_ref();
                // A spot light shines down its own -y; its angles are whole ones.
                let down = -light.up_vector().try_normalize(1e-6)?;
                let whole = (spot.hotspot_cone_angle() * 0.5).cos();
                let gone = ((spot.hotspot_cone_angle() + spot.falloff_angle_delta()) * 0.5).cos();
                (light, spot.distance(), (down, gone, whole))
            } else if let Some(point) = node.cast::<PointLight>() {
                (point.base_light_ref(), point.radius(), (Vector3::y(), -1.0, -1.0))
            } else {
                return None;
            };
            let color = linear(light.color()) * light.intensity();
            if color.max() <= 0.0 || reach <= 0.0 {
                return None;
            }
            let position = light.global_position();
            let (direction, gone, whole) = aim;
            Some((
                (position - eye).norm() - reach,
                Lamp {
                    place: Vector4::new(position.x, position.y, position.z, reach),
                    color: Vector4::new(color.x, color.y, color.z, whole),
                    aim: Vector4::new(direction.x, direction.y, direction.z, gone),
                },
            ))
        })
        .collect();
    lamps.sort_by(|a, b| a.0.total_cmp(&b.0));
    lamps.into_iter().take(MOST_LAMPS).map(|(_, lamp)| lamp).collect()
}

/// How many calls of [`lamps_near`] apart the graph is searched for lights again.
const LAMP_SCAN_FRAMES: u32 = 120;

/// The lights [`lamps_near`] found last time it searched the graph, and how many calls until it
/// searches again.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct LampNodes {
    handles: Vec<Handle<fyrox::scene::node::Node>>,
    since: u32,
}

/// What lights the water now: the sun (unit vector toward it, even at night, as the shader dims
/// its reflection and foam by how far down it is); the sky's colours overhead and at the horizon
/// (sRGB), when days go by; the moon (toward it); how much it is night, 0 by day to 1, for the
/// moon and the stars; how far round the stars have turned, in radians; and the lamps.
#[derive(Debug, Clone, PartialEq)]
pub struct Lights {
    pub toward_sun: Vector3<f32>,
    pub sky: Option<(Color, Color)>,
    pub toward_moon: Vector3<f32>,
    pub night: f32,
    pub star_turn: f32,
    pub lamps: Vec<Lamp>,
    /// Whether it is raining, from 0 to 1: rain's impact rings on the water.
    pub rain: f32,
}

/// One water surface in the scene.
#[derive(Debug, PartialEq)]
struct Ribbon {
    material: MaterialResource,
    /// How fast its ripples roll.
    roll: f32,
    /// Its triangles, and the least and most x and z of each, to find what stands in it.
    triangles: Vec<([Vector3<f32>; 3], [f32; 4])>,
    bounds: [f32; 4],
    /// What stands in it and stays: each one's middle, and its contact for the shader (its middle
    /// across, and its half widths).
    standing: Vec<(Vector3<f32>, Vector4<f32>)>,
}

impl Ribbon {
    fn new(surface: &Surface, material: MaterialResource, roll: f32) -> Self {
        {
            let mut material = material.data_ref();
            material.set_property("obstacleCurrent", CONTACT_CURRENT);
            // The ripples along the banks' shallows, as plant_life's; how strong by how fast the
            // water runs is the shader's, so none on still water.
            material.set_property("bankRippleStrength", 1.0f32);
        }
        let triangles: Vec<([Vector3<f32>; 3], [f32; 4])> = surface
            .triangles
            .iter()
            .map(|t| {
                let corners = t.map(|i| surface.vertices[i as usize].position);
                (corners, bounds(corners.iter().map(|p| Vector2::new(p.x, p.z))))
            })
            .collect();
        let bounds = bounds(triangles.iter().flat_map(|(c, _)| c.iter().map(|p| Vector2::new(p.x, p.z))));
        Self { material, roll, triangles, bounds, standing: Vec::new() }
    }

    /// The contact of what lies within `low` to `high` (least corner and most), if it stands in
    /// this water: plant_life's `update_obstacles`, which looks down five lines through it (its
    /// middle, and most of the way to each side) for the surface.
    fn contact(&self, low: Vector3<f32>, high: Vector3<f32>) -> Option<(Vector3<f32>, Vector4<f32>)> {
        let half = (high - low) * 0.5;
        let center = low + half;
        if !center.iter().chain(half.iter()).all(|v| v.is_finite()) || half.x <= 0.0 || half.z <= 0.0 || half.y <= 0.012 {
            return None;
        }
        let [west, south, east, north] = self.bounds;
        if high.x < west || low.x > east || high.z < south || low.z > north {
            return None;
        }
        let wet = [(0.0, 0.0), (-0.72, 0.0), (0.72, 0.0), (0.0, -0.72), (0.0, 0.72)].into_iter().any(|(x, z)| {
            let at = Vector2::new(center.x + x * half.x, center.z + z * half.z);
            self.triangles.iter().any(|(corners, [w, s, e, n])| {
                if at.x < *w || at.x > *e || at.y < *s || at.y > *n {
                    return false;
                }
                let [a, b, c] = corners.map(|p| Vector2::new(p.x, p.z));
                let area = signed_area(a, b, c);
                if area.abs() <= EPSILON {
                    return false;
                }
                let (u, v) = (signed_area(b, c, at) / area, signed_area(c, a, at) / area);
                let w = 1.0 - u - v;
                if u < 0.0 || v < 0.0 || w < 0.0 {
                    return false;
                }
                let y = corners[0].y * u + corners[1].y * v + corners[2].y * w;
                y > low.y + 0.012 && y < high.y - 0.012
            })
        });
        wet.then(|| (center, Vector4::new(center.x, center.z, half.x.max(0.035), half.z.max(0.035))))
    }
}

/// The water: each surface.
#[derive(Debug, Default, PartialEq)]
pub struct Water {
    ribbons: Vec<Ribbon>,
    elapsed: f32,
    rings: f32,
    /// Where rain's impact rings are in their cycle, from 0 to 1.
    rain_clock: f32,
    /// Each channel's water surface, as laid and joined, triangle by triangle: its corners,
    /// and their flow coordinates (meters downstream, and across) - for the bed's gravel.
    pub surfaces: Vec<Vec<([Vector3<f32>; 3], [Vector2<f32>; 3])>>,
    /// The wind's ripples, a set to each kind of water: Fern River, the upper river, still water.
    ripples: Vec<WindRipples>,
}

impl Water {
    /// Lays the water along every channel of `terrain`.
    pub fn build(scene: &mut Scene, terrain: &Terrain) -> Self {
        let shader = match Shader::from_string(SHADER) {
            Ok(shader) => ShaderResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, shader),
            Err(error) => {
                Log::err(format!("The water's shader would not build: {error:?}; there is no water"));
                return Self::default();
            }
        };
        let river = ribbon(&terrain.channels[0], terrain);
        let mut ribbons = Vec::new();
        let mut surfaces = Vec::new();
        let mut junctions = Vec::new();
        let (mut upper_materials, mut still_materials) = (Vec::new(), Vec::new());
        let river_material = water_material(&shader, RIVER_REFLECTION);
        let pools: Vec<(&Basin, Surface)> = terrain.basins.iter().map(|b| (b, basin(b))).collect();
        let mut pool_joins: Vec<Option<Vector4<f32>>> = vec![None; pools.len()];
        for (c, channel) in terrain.channels.iter().enumerate().skip(1) {
            // As the Birch Glade joins Fern Stream: to its spring first, then to the river.
            let mut stream = ribbon(channel, terrain);
            let mut confluences = Vec::new();
            if let Some(p) = pools.iter().position(|(b, _)| b.outlet.is_some_and(|(_, fed)| fed == c)) {
                match join(&stream, &pools[p].1) {
                    Some((joined, center)) => {
                        stream = joined;
                        let junction = Vector4::new(center.x, center.y, center.z, SPRING_CONFLUENCE_RADIUS);
                        pool_joins[p] = Some(junction);
                        confluences.push(junction);
                    }
                    None => Log::warn(format!("{} does not run out of {}", channel.name, pools[p].0.name)),
                }
            }
            // The waterfall's stream runs over the cliff's lip, not into the river.
            let stream = if channel.falls {
                stream
            } else {
                let Some((stream, center)) = join(&stream, &river) else {
                    Log::warn(format!("{} does not reach the river's water; it is left out", channel.name));
                    continue;
                };
                let junction = Vector4::new(center.x, center.y, center.z, CONFLUENCE_RADIUS);
                confluences.insert(0, junction);
                junctions.push(junction);
                stream
            };
            let material = water_material(&shader, STREAM_REFLECTION);
            material.data_ref().set_property("confluences", confluences);
            if channel.current != Current::Fall {
                material.data_ref().set_property("extinction", FRESHWATER);
            }
            // (Its bed's gravel only under its level water, not under its drop.)
            surfaces.push(stream.corners());
            if channel.current == Current::Upper {
                // Its ripples fading in its shallows by the shore (plant_life 76a79b1); and its
                // water, and its falls', coloured as plant_life's (`upper_water_tint`).
                material.data_ref().set_property("shoreRipple", 1.0f32);
                material.data_ref().set_property("depthTint", 1.0f32);
                upper_materials.push(material.clone());
                if let Some(&join) = channel.distances.last().filter(|_| channel.falls) {
                    material.data_ref().set_property("upperJoinDistance", join);
                }
            }
            let mut stream = stream;
            let mut drawn = None;
            if channel.falls && crate::terrain::RIVER_DROP {
                stream = drop_over_lip(stream, channel);
                drawn = Some(water_body(&stream, channel, terrain));
            } else if channel.falls {
                drawn = Some(stitch_curtain(&stream, channel, terrain));
            }
            drawn.as_ref().unwrap_or(&stream).build(scene, channel.name, &material);
            // (Things stand in its surface, not in its body's underside.)
            ribbons.push(Ribbon::new(&stream, material, STREAM_ROLL));
        }
        for ((pool, surface), joined) in pools.iter().zip(&pool_joins) {
            let (roll, (waves, foam), mirror) = if pool.is_spring() {
                (SPRING_ROLL, SPRING_ACTIVITY, SPRING_REFLECTION)
            } else {
                (POND_ROLL, POND_ACTIVITY, POND_REFLECTION)
            };
            let material = water_material(&shader, mirror);
            {
                let mut material = material.data_ref();
                material.set_property("waveStrength", waves);
                material.set_property("foamStrength", foam);
                material.set_property("confluences", joined.iter().copied().collect::<Vec<_>>());
            }
            surface.build(scene, pool.name, &material);
            still_materials.push(material.clone());
            ribbons.push(Ribbon::new(surface, material, roll));
            surfaces.push(surface.corners());
        }
        Log::info(format!(
            "Water: {} streams join the river, at {}; {} run out of their springs, at {}; ponds at {}",
            junctions.len(),
            junctions.iter().map(|j| format!("({:.0}, {:.0})", j.x, j.z)).collect::<Vec<_>>().join(", "),
            pool_joins.iter().flatten().count(),
            pools.iter().filter(|(b, _)| b.is_spring()).map(|(b, _)| format!("({:.0}, {:.0})", b.center.x, b.center.y)).collect::<Vec<_>>().join(", "),
            pools.iter().filter(|(b, _)| !b.is_spring()).map(|(b, _)| format!("({:.0}, {:.0})", b.center.x, b.center.y)).collect::<Vec<_>>().join(", "),
        ));
        // The still water in the hollows of the plateau and the riverbank, as a pond's.
        if let Some(spilled) = spill_pools(&terrain.pools) {
            let material = water_material(&shader, POND_REFLECTION);
            {
                let mut material = material.data_ref();
                material.set_property("waveStrength", POND_ACTIVITY.0);
                material.set_property("foamStrength", POND_ACTIVITY.1);
                material.set_property("extinction", FRESHWATER);
            }
            Log::info(format!("Water: spill-level pools, {:.0} m² of them", spilled.area()));
            spilled.build(scene, "Spill-level pools", &material);
            still_materials.push(material.clone());
            ribbons.push(Ribbon::new(&spilled, material, POND_ROLL));
        }
        // The river is told of every junction (the shader takes eight).
        river_material.data_ref().set_property("confluences", junctions.iter().take(8).copied().collect::<Vec<_>>());
        river_material.data_ref().set_property("extinction", FRESHWATER);
        // Fern River's water coloured as plant_life's (its "Water depth tint").
        river_material.data_ref().set_property("depthTint", 2.0f32);
        // And its surface broken by the wind's ripples (plant_life b2c5f12), as the wind blows;
        // and the upper river's, carried toward the lip, and the still water's - each its own
        // set, so they do not ripple alike.
        let mut ripples = vec![WindRipples::new(&mut crate::random::Random(0x5eed_f00d_0b2c_5f12), vec![river_material.clone()], RIPPLES_INSTEAD, RIPPLE_CURRENT, 2.0)];
        if !upper_materials.is_empty() {
            // (Running south to the lip, at its speed in the middle of its wide reach.)
            let (center, _, depth, _) = crate::terrain::upper_reach(10.0);
            let speed = crate::terrain::upper_current(center, crate::terrain::cliff_z(center) + 10.0);
            ripples.push(WindRipples::new(&mut crate::random::Random(0x0b2c_5f12_0000_0001), upper_materials, RIPPLES_OVER, Vector2::new(0.0, -speed), depth));
        }
        if !still_materials.is_empty() {
            ripples.push(WindRipples::new(&mut crate::random::Random(0x0b2c_5f12_0000_0002), still_materials, RIPPLES_INSTEAD, Vector2::zeros(), 1.0));
        }
        if terrain.channels.iter().any(|channel| channel.falls) {
            use crate::terrain::{FALL_WIDTH, FALL_X, RIVER_WATER, cliff_z, curtain_bow, landing_out};
            let landing = cliff_z(FALL_X) - landing_out() - curtain_bow(0.5);
            let drop = crate::terrain::upper_reach(0.0).3 - RIVER_WATER;
            let half_width = 0.5 * FALL_WIDTH * (1.0 + crate::falls::spread(drop));
            river_material.data_ref().set_property("fallsImpact", Vector4::new(FALL_X, landing, half_width, 5.8));
        }
        river.build(scene, terrain.channels[0].name, &river_material);
        ribbons.push(Ribbon::new(&river, river_material, RIVER_ROLL));
        surfaces.insert(0, river.corners());
        // The falls' frame, for its curtain to know how far down it and across it each place is.
        if let Some(upper) = terrain.channels.iter().find(|c| c.falls) {
            let top = upper.water(upper.points.len() - 1);
            let drop = top - (crate::terrain::RIVER_WATER + 0.026);
            let frame = Vector4::new(crate::terrain::FALL_X, top, drop, crate::terrain::FALL_WIDTH);
            let spread = crate::falls::spread(drop);
            let (low, high) = crate::falls::mist_bounds();
            // The depth over the lip's rock at the falls' middle (plant_life 3a2013a's
            // `drop_center_thickness_at_lip_m`).
            let lip_depth = (top - terrain.lip_rock(crate::terrain::FALL_X).0).max(0.018);
            Log::info(format!("Fern Falls: {lip_depth:.2} m deep over the lip"));
            for ribbon in &ribbons {
                let mut material = ribbon.material.data_ref();
                material.set_property("fallsFrame", frame);
                material.set_property("lipDepth", lip_depth);
                // How much faster it falls than it left the lip, by the end of its fall: its
                // thickness kept in proportion (plant_life 10e5c31).
                material.set_property("fallsLaunch", crate::terrain::GRAVITY * crate::terrain::fall_time() / crate::terrain::launch_speed());
                material.set_property("fallsSpread", spread);
                material.set_property("mistMin", low);
                material.set_property("mistMax", high);
                material.set_property("mistDensity", crate::falls::MIST_DENSITY);
            }
        }
        Self { ribbons, elapsed: 0.0, rings: 0.0, rain_clock: 0.0, surfaces, ripples }
    }

    /// Notes which of the things lying within `bounds` (each one's least corner and most) stand
    /// in the water and stay there - rocks - for it to ripple round. Returns how many.
    pub fn set_standing(&mut self, bounds: &[(Vector3<f32>, Vector3<f32>)]) -> usize {
        let mut count = 0;
        for ribbon in &mut self.ribbons {
            ribbon.standing = bounds.iter().filter_map(|&(low, high)| ribbon.contact(low, high)).collect();
            count += ribbon.standing.len();
        }
        count
    }

    /// Moves the water on by `dt` seconds, lit as `lights` say, hazed as `scene`'s fog is now;
    /// seen from `eye`, and the one moving thing that may stand in it lying within `wading` (least
    /// corner and most), rippling round it as round the rocks.
    /// The falls' mist as it is now - `time` it has drifted for, lit by `light` (the sky's, as
    /// the falls are) - for the water in it or behind it to be seen through it: the water is drawn
    /// after the mist, and gives no depth for the mist to stop at.
    pub fn set_mist(&self, time: f32, light: fyrox::core::color::Color) {
        let lit = light.srgb_to_linear_f32();
        for ribbon in &self.ribbons {
            let mut material = ribbon.material.data_ref();
            material.set_property("mistTime", time);
            material.set_property("mistLight", Vector3::new(lit.x, lit.y, lit.z));
        }
    }

    /// Fern River's ripples moved on by `dt` seconds in the `wind` (none: still air), the eye at
    /// `eye`.
    pub fn blow(&mut self, wind: Option<&crate::wind::Wind>, eye: Vector3<f32>, dt: f32) {
        if self.ripples.is_empty() {
            return;
        }
        let way = wind.map_or(-Vector2::x(), |w| w.direction());
        let grid = WindGrid::new(wind, eye);
        for ripples in &mut self.ripples {
            ripples.blow(way, &grid, eye, dt);
        }
    }

    pub fn update(&mut self, scene: &Scene, lights: &Lights, eye: Vector3<f32>, wading: (Vector3<f32>, Vector3<f32>), dt: f32) {
        self.elapsed = (self.elapsed + dt) % FLOW_CLOCK;
        self.rings = (self.rings + dt * CONTACT_RINGS).rem_euclid(1.0);
        self.rain_clock = (self.rain_clock + dt / RAIN_PERIOD).rem_euclid(1.0);
        let linear = |c: Color| {
            let c = c.srgb_to_linear_f32();
            Vector3::new(c.x, c.y, c.z)
        };
        let fog = scene.rendering_options.fog.as_ref();
        let shared = (self.elapsed * CONFLUENCE_ROLL).rem_euclid(1.0);
        for ribbon in &self.ribbons {
            // The contacts nearest the eye.
            let mut contacts: Vec<(f32, Vector4<f32>)> = ribbon
                .standing
                .iter()
                .chain(ribbon.contact(wading.0, wading.1).as_ref())
                .map(|(center, contact)| ((center - eye).norm_squared(), *contact))
                .collect();
            contacts.sort_by(|a, b| a.0.total_cmp(&b.0));
            contacts.truncate(MOST_CONTACTS);
            let mut material = ribbon.material.data_ref();
            material.set_property("obstaclePhase", self.rings);
            material.set_property("obstacleCount", contacts.len() as i32);
            material.set_property("obstacles", contacts.into_iter().map(|(_, c)| c).collect::<Vec<_>>());
            material.set_property("flowPhase", (self.elapsed * ribbon.roll).rem_euclid(1.0));
            material.set_property("flowTime", self.elapsed);
            material.set_property("rainRipples", lights.rain);
            material.set_property("rainClock", self.rain_clock);
            material.set_property("confluencePhase", shared);
            material.set_property("sunDirection", lights.toward_sun);
            material.set_property("moonDirection", lights.toward_moon);
            material.set_property("night", lights.night);
            material.set_property("starTurn", lights.star_turn);
            material.set_property("lampCount", lights.lamps.len() as i32);
            material.set_property("lampPlaces", lights.lamps.iter().map(|l| l.place).collect::<Vec<_>>());
            material.set_property("lampColors", lights.lamps.iter().map(|l| l.color).collect::<Vec<_>>());
            material.set_property("lampAims", lights.lamps.iter().map(|l| l.aim).collect::<Vec<_>>());
            if let Some((zenith, horizon)) = lights.sky {
                material.set_property("skyZenith", linear(zenith));
                material.set_property("skyHorizon", linear(horizon));
            }
            if let Some(fog) = fog {
                material.set_property("hazeColor", linear(fog.color));
                material.set_property("hazeDensity", fog.density);
                material.set_property("hazeStart", fog.start);
                material.set_property("hazeBase", fog.base_height);
                material.set_property("hazeFalloff", fog.height_falloff);
            }
        }
    }
}

/// A material for water, refracting, and mirroring the scenery near it by `mirror`: as
/// plant_life's `set_refraction_strength(1.0)` and `set_reflection_strength`, which have the
/// renderer copy the lit opaque scene before the forward pass for the water to bend the view of
/// its bed through, and to trace its reflections in.
/// How much light each meter of Fern Falls' water takes out, red, green and blue: plant_life's
/// "Freshwater absorption and scatter" (eeb58c9) - its absorption, (1 - its colour (0.26, 0.72,
/// 0.77)) times its density 0.30, and its sediment's scattering, its colour (0.51, 0.67, 0.59)
/// times its density 0.11, out of the view straight through.
///
/// Wilderness: times [`TURBIDITY`], so that the deeper the water, the less of its bed shows: at
/// plant_life's own density a 4 m deep river still showed half its bed.
const FRESHWATER: Vector3<f32> = Vector3::new(
    (0.74 * 0.30 + 0.51 * 0.11) * TURBIDITY,
    (0.28 * 0.30 + 0.67 * 0.11) * TURBIDITY,
    (0.23 * 0.30 + 0.59 * 0.11) * TURBIDITY,
);
/// How much more the game's water takes out of the view of its bed than plant_life's freshwater:
/// a bed half a meter down plain, one 2 m down dim and green, one 4 m down all but gone.
const TURBIDITY: f32 = 2.5;

fn water_material(shader: &ShaderResource, mirror: f32) -> MaterialResource {
    let mut material = Material::from_shader(shader.clone());
    material.set_property("sceneColorWeight", 1.0f32);
    material.set_property("reflectionWeight", mirror);
    material.set_property("foamStrength", FOAM);
    MaterialResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, material)
}

/// A point of a water surface: where it is (y up), its flow coordinates (meters downstream and
/// across), and how fast the water runs there and how steeply it falls.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Vert {
    position: Vector3<f32>,
    uv: Vector2<f32>,
    flow: Vector2<f32>,
    /// How much its ripples smooth out, 0 to 1: the curtain's clear crest, over the lip (plant_life
    /// 80a17a9's `_WATER_CREST`); none elsewhere.
    crest: f32,
}

impl Vert {
    /// Where it is across the ground: the tool's XY.
    fn xz(&self) -> Vector2<f32> {
        Vector2::new(self.position.x, self.position.z)
    }

    fn lerp(&self, other: &Vert, t: f32) -> Vert {
        Vert {
            position: self.position.lerp(&other.position, t),
            uv: self.uv.lerp(&other.uv, t),
            flow: self.flow.lerp(&other.flow, t),
            crest: self.crest + (other.crest - self.crest) * t,
        }
    }
}

/// A water surface: its vertices and triangles; and its boundary, the edges of only one triangle
/// each (its banks, and its ends).
#[derive(Debug, Clone, PartialEq)]
struct Surface {
    vertices: Vec<Vert>,
    triangles: Vec<[u32; 3]>,
}

impl Surface {
    fn boundary(&self) -> Vec<(Vert, Vert)> {
        let mut edges: HashMap<(u32, u32), usize> = HashMap::new();
        for t in &self.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *edges.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        edges
            .into_iter()
            .filter(|(_, count)| *count == 1)
            .map(|((a, b), _)| (self.vertices[a as usize], self.vertices[b as usize]))
            .collect()
    }

    /// Its triangles' corners and their flow coordinates.
    fn corners(&self) -> Vec<([Vector3<f32>; 3], [Vector2<f32>; 3])> {
        self.triangles
            .iter()
            .map(|t| (t.map(|i| self.vertices[i as usize].position), t.map(|i| self.vertices[i as usize].uv)))
            .collect()
    }

    fn build(&self, scene: &mut Scene, name: &str, material: &MaterialResource) -> Handle<Node> {
        let vertices: Vec<StaticVertex> = self
            .vertices
            .iter()
            .map(|v| StaticVertex {
                position: v.position,
                tex_coord: v.uv,
                // Not a normal: how fast the water runs here, how steeply it falls and how
                // smooth its crest is (see `Vert`), for the
                // shader to carry the ripples along by (the water's surface is flat but for its
                // ripples, which the shader tilts itself).
                normal: Vector3::new(v.flow.x, v.flow.y, v.crest),
                tangent: Vector4::new(1.0, 0.0, 0.0, 1.0),
            })
            .collect();
        let triangles = self.triangles.iter().map(|&t| TriangleDefinition(t)).collect();
        let data = SurfaceData::new(
            VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"),
            TriangleBuffer::new(triangles),
        );
        MeshBuilder::new(BaseBuilder::new().with_name(name).with_cast_shadows(false))
            .with_surfaces(vec![
                SurfaceBuilder::new(SurfaceResource::new_embedded(data))
                    .with_material(material.clone())
                    .build(),
            ])
            .with_render_path(RenderPath::Forward)
            .build(&mut scene.graph)
            .to_base()
    }
}

/// How many strips a channel's ribbon has across it: one for a stream; a meter or so wide each
/// for the rivers, whose current changes across them.
fn ribbon_columns(channel: &Channel) -> u32 {
    match channel.current {
        Current::Fall => 1,
        _ => (2.0 * channel.half_width).ceil().max(4.0) as u32,
    }
}

/// How many rows the upper river's drop over the lip has, as plant_life's.
const DROP_ROWS: usize = 80;

/// The upper river's water carried on over the lip and down to Fern River, as plant_life's
/// continuous river drop (bf25079): its last row across, at the lip, continued in rows falling as
/// anything does - out at the speed that carries it to where it lands, bowed (76a79b1: its middle
/// carried further out than its sides), down ever faster - each running as fast as it falls, its
/// texture coordinates on down along it.
fn drop_over_lip(mut surface: Surface, channel: &Channel) -> Surface {
    let stride = ribbon_columns(channel) as usize + 1;
    let lip_row: Vec<Vert> = surface.vertices[surface.vertices.len() - stride..].to_vec();
    let fall_time = crate::terrain::fall_time();
    let landing = crate::terrain::cliff_z(crate::terrain::FALL_X) - crate::terrain::landing_out();
    let first = surface.vertices.len() - stride;
    let mut previous_row = first as u32;
    let mut along = vec![0.0f32; stride];
    for k in 1..=DROP_ROWS {
        let fraction = k as f32 / DROP_ROWS as f32;
        let elapsed = fall_time * fraction;
        let row = surface.vertices.len() as u32;
        for (i, lip) in lip_row.iter().enumerate() {
            // (Its columns from the west, as the prototype's.)
            let landing = landing - crate::terrain::curtain_bow(i as f32 / (stride - 1) as f32);
            let outward = (lip.position.z - landing) / fall_time;
            let at = Vector3::new(
                lip.position.x,
                lip.position.y - 0.5 * crate::terrain::GRAVITY * elapsed * elapsed,
                lip.position.z - (lip.position.z - landing) * fraction,
            );
            let before = if k == 1 { lip.position } else { surface.vertices[(row as usize) - stride + i].position };
            along[i] += (at - before).norm();
            let speed = outward.hypot(crate::terrain::GRAVITY * elapsed);
            // (Its fall -1: no level water, shaded as it faces - see `water.shader`.)
            surface.vertices.push(Vert { position: at, uv: Vector2::new(lip.uv.x + along[i], lip.uv.y), flow: Vector2::new(speed, -1.0), crest: 0.0 });
        }
        for i in 0..stride as u32 - 1 {
            let (a, b) = (previous_row + i, previous_row + i + 1);
            let (c, d) = (row + i, row + i + 1);
            surface.triangles.push([a, b, c]);
            surface.triangles.push([b, d, c]);
        }
        previous_row = row;
    }
    surface
}

/// The upper river's water and its drop, `surface` (as [`drop_over_lip`] carries it on), closed
/// into a body of water on its back and sides, as plant_life's `add_water_body` (76a79b1): each
/// point of it set back into the water - by as deep as the water is over the lip's rock, thinned
/// as gravity stretches it down the drop, never back past the rock; at the lip, down to the rock;
/// along the river, down into its bed - and the edges of the two joined by walls.
fn water_body(surface: &Surface, channel: &Channel, terrain: &Terrain) -> Surface {
    let stride = ribbon_columns(channel) as usize + 1;
    let count = surface.vertices.len();
    let rows = count / stride;
    let lip_row = channel.points.len() - 1;
    let lip_level = surface.vertices[lip_row * stride].position.y;
    let rocks: Vec<(f32, f32)> = (0..stride).map(|i| terrain.lip_rock(surface.vertices[lip_row * stride + i].position.x)).collect();
    let mut vertices = surface.vertices.clone();
    for (index, front) in surface.vertices.iter().enumerate() {
        let (row, column) = (index / stride, index % stride);
        let point = front.position;
        let (rock_height, rock_z) = rocks[column];
        let back = if row > lip_row {
            // Upstream along it, from the row below to the row above; into it, square to that,
            // across (toward the cliff down the drop, down on level water).
            let before = surface.vertices[(index + stride).min((rows - 1) * stride + column)].position;
            let after = surface.vertices[index.saturating_sub(stride).max(column)].position;
            let upstream = after - before;
            let inward = Vector3::new(0.0, -upstream.z, upstream.y).try_normalize(1e-9).unwrap_or(Vector3::z());
            let t = (row - lip_row) as f32 / (rows - 1 - lip_row) as f32;
            let lip_thickness = (lip_level - rock_height).max(0.018);
            // Gravity stretches the body as it leaves the bed.
            let thickness = lip_thickness / (1.0 + 16.0 * t * t).sqrt();
            let mut back = point + inward * thickness;
            back.z = back.z.min(rock_z);
            back
        } else if row == lip_row {
            Vector3::new(point.x, (point.y - 0.018).min(rock_height), rock_z)
        } else {
            let distance = channel.points[row].y - crate::terrain::cliff_z(channel.points[row].x);
            let burial = crate::terrain::UPPER_BED_OVERLAP * (distance / 0.70).clamp(0.0, 1.0);
            let bed = terrain.upper_bed(point.x, point.z);
            Vector3::new(point.x, (point.y - 0.018).min(bed - burial), point.z)
        };
        vertices.push(Vert { position: back, ..*front });
    }
    // Its edges: the sides each triangle has that no other shares.
    let mut edges: HashMap<(u32, u32), bool> = HashMap::new();
    for t in &surface.triangles {
        for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
            if edges.remove(&(b, a)).is_none() {
                edges.insert((a, b), true);
            }
        }
    }
    let n = count as u32;
    let mut triangles = surface.triangles.clone();
    triangles.extend(surface.triangles.iter().map(|&[a, b, c]| [c + n, b + n, a + n]));
    for &(a, b) in edges.keys() {
        triangles.push([b, a, a + n]);
        triangles.push([b, a + n, b + n]);
    }
    Surface { vertices, triangles }
}

/// The falls' curtain (see [`crate::falls::curtain`]) as water, going on from the upper river's
/// `surface` where it ends on its level water: its texture coordinates carried on along it and
/// across from its western edge; its flow its speed, and, once over the lip, how aerated it is
/// (its fall -1 less that: shaded as it faces, its foam drifting down it - see `water.shader`).
fn curtain(surface: &Surface, channel: &Channel, terrain: &Terrain) -> Surface {
    let stride = ribbon_columns(channel) as usize + 1;
    let end = &surface.vertices[surface.vertices.len() - stride..];
    let first = end[0];
    let last = end[stride - 1];
    let top = channel.water(channel.points.len() - 1);
    let bottom = crate::terrain::RIVER_WATER + 0.026;
    let landing = crate::terrain::cliff_z(crate::terrain::FALL_X) - crate::terrain::landing_out();
    let (points, triangles) = crate::falls::curtain(terrain, top, bottom, landing, [first.position, last.position]);
    let west = first.position.x;
    let vertices = points
        .iter()
        .map(|p| {
            // Match the ribbon's flow and coordinates on the shared edge on both faces.
            let across = p.across / (last.position.x - west);
            let at_join = first.lerp(&last, across);
            let sample = across.clamp(0.0, 1.0) * (stride - 1) as f32;
            let index = (sample.floor() as usize).min(stride - 2);
            let join_flow = end[index].flow.lerp(&end[index + 1].flow, sample - index as f32);
            let flow = Vector2::new(p.speed.max(0.05), if p.falling { -1.0 - p.air } else { 0.0 });
            let blend = (p.along / 0.35).clamp(0.0, 1.0);
            Vert {
                position: p.position,
                uv: Vector2::new(at_join.uv.x + p.along, at_join.uv.y),
                flow: join_flow.lerp(&flow, blend),
                // The offset marks the closed body's outward faces for the shader.
                crest: p.crest + 2.0,
            }
        })
        .collect();
    Surface { vertices, triangles }
}

/// Attach the curtain to the river's actual vertex indices. The curtain's first strip fans
/// from its finer second row into the river's coarser last row, leaving no T-junctions.
fn stitch_curtain(river: &Surface, channel: &Channel, terrain: &Terrain) -> Surface {
    let fall = curtain(river, channel, terrain);
    let fine = crate::falls::CURTAIN_COLUMNS;
    let coarse = ribbon_columns(channel) as usize;
    let mut result = river.clone();
    let end = result.vertices.len() - coarse - 1;
    let append_at = result.vertices.len();
    // The curtain has inward winding. The level water is still two-sided.
    for face in &mut result.triangles {
        face.swap(1, 2);
    }
    result.vertices.extend_from_slice(&fall.vertices[fine + 1..]);
    let remap = |i: u32| {
        let i = i as usize;
        if i <= fine {
            (end + (i * coarse + fine / 2) / fine) as u32
        } else {
            (append_at + i - fine - 1) as u32
        }
    };
    result.triangles.extend(fall.triangles.into_iter().filter_map(|face| {
        let [a, b, c] = face.map(remap);
        (a != b && b != c && c != a).then_some([a, b, c])
    }));
    result
}

/// The ribbon along the whole of `channel`, at its water's height: a row of points across it at
/// each of its points, from its right edge to its left, each edge at its bank's waterline and on
/// under the bank. A stream runs as fast across its width: a pair of points. Fern River and the
/// upper river run fastest in their middles, as plant_life's prototype's `_FLOW_SPEED` fields: a
/// point every meter or so across, each with its own speed.
fn ribbon(channel: &Channel, terrain: &Terrain) -> Surface {
    let points = &channel.points;
    let under = channel.under_banks();
    let columns = ribbon_columns(channel);
    let stride = columns + 1;
    let mut vertices = Vec::with_capacity(points.len() * stride as usize);
    for (i, &p) in points.iter().enumerate() {
        let left = side_of(points, i);
        let [right_line, left_line] = channel.waterlines[i];
        let (right, left_reach) = if channel.current == Current::Upper {
            // Into its banks only as far as they rise out of its water (plant_life 76a79b1).
            let distance = p.y - crate::terrain::cliff_z(p.x);
            let level = channel.water(i);
            (right_line + buried_edge(terrain, p - left * right_line, -left, distance, level), left_line + buried_edge(terrain, p + left * left_line, left, distance, level))
        } else {
            (right_line + under, left_line + under)
        };
        let y = channel.water(i);
        for k in 0..stride {
            let share = k as f32 / columns as f32;
            let across = (right + left_reach) * share;
            let at = p + left * (across - right);
            // Less in the shallows, as plant_life's rivers (11b6d76); never quite still: the
            // shader carries its ripples by it.
            let mut speed = channel.speed_at(i, at.x, at.y);
            if channel.current != Current::Fall {
                speed *= crate::terrain::current_by_depth(y - terrain.height(at.x, at.y));
            }
            let speed = speed.max(0.05);
            let flow = Vector2::new(speed, channel.slopes[i]);
            vertices.push(Vert { position: Vector3::new(at.x, y, at.y), uv: Vector2::new(channel.distances[i], across), flow, crest: 0.0 });
        }
    }
    let triangles = (0..points.len() as u32 - 1)
        .flat_map(|i| {
            (0..columns).flat_map(move |k| {
                let (a, b) = (i * stride + k, i * stride + k + 1);
                let (c, d) = (a + stride, b + stride);
                [[a, b, c], [b, d, c]]
            })
        })
        .collect();
    Surface { vertices, triangles }
}

/// How far past the upper river's waterline at `shore`, out along `out`, its water reaches into
/// the bank `distance` meters inland of the lip, at `level`: plant_life's `buried_edge` (76a79b1),
/// out to where the bank stands highest over the water within [`UPPER_BANK_OVERLAP`] (less near
/// the lip), stopping once it stands 4.5 cm over it.
///
/// [`UPPER_BANK_OVERLAP`]: crate::terrain::UPPER_BANK_OVERLAP
fn buried_edge(terrain: &Terrain, shore: Vector2<f32>, out: Vector2<f32>, distance: f32, level: f32) -> f32 {
    let most = crate::terrain::UPPER_BANK_OVERLAP * (distance / 0.70).clamp(0.0, 1.0);
    let (mut best, mut highest) = (0.0, level);
    for step in 1..25 {
        let reach = most * step as f32 / 24.0;
        let at = shore + out * reach;
        let height = terrain.upper_bed(at.x, at.y);
        if height > highest {
            (best, highest) = (reach, height);
            if height >= level + 0.045 {
                break;
            }
        }
    }
    best
}

/// The pools' water, as the tool's `add_terrain_pools` lays it: each of the ground's triangles
/// with a pool's water over a corner cut at that level, the part under it kept, 2 mm over the
/// water's level; its flow coordinates its place in meters. Still. None if there are none.
fn spill_pools(pools: &crate::terrain::Pools) -> Option<Surface> {
    let n = pools.across;
    let half = crate::terrain::half_size();
    let spacing = 2.0 * half / (n.max(2) - 1) as f32;
    let place = |k: usize| Vector2::new(-half + (k % n) as f32 * spacing, -half + (k / n) as f32 * spacing);
    let mut vertices = Vec::new();
    let mut triangles = Vec::new();
    let mut indices: HashMap<(i64, i64, i64), u32> = HashMap::new();
    for j in 0..n.saturating_sub(1) {
        for i in 0..n - 1 {
            let (a, b, c, d) = (j * n + i, j * n + i + 1, (j + 1) * n + i, (j + 1) * n + i + 1);
            for triangle in [[a, c, b], [b, c, d]] {
                let mut candidates: Vec<f32> = triangle.iter().map(|&k| pools.levels[k]).filter(|l| !l.is_nan()).collect();
                candidates.sort_by(f32::total_cmp);
                candidates.dedup();
                for level in candidates {
                    let mut polygon = Vec::new();
                    for e in 0..3 {
                        let (p, q) = (triangle[e], triangle[(e + 1) % 3]);
                        let (above_p, above_q) = (pools.heights[p] >= level, pools.heights[q] >= level);
                        if !above_p {
                            polygon.push(place(p));
                        }
                        if above_p != above_q {
                            let factor = (level - pools.heights[p]) / (pools.heights[q] - pools.heights[p]);
                            polygon.push(place(p).lerp(&place(q), factor));
                        }
                    }
                    let mut face: Vec<u32> = Vec::new();
                    for point in polygon {
                        let key = ((point.x * 1e4).round() as i64, (point.y * 1e4).round() as i64, (level * 1e4).round() as i64);
                        let index = *indices.entry(key).or_insert_with(|| {
                            vertices.push(Vert {
                                position: Vector3::new(point.x, level + 0.002, point.y),
                                uv: point,
                                flow: Vector2::zeros(),
                                crest: 0.0,
                            });
                            vertices.len() as u32 - 1
                        });
                        if !face.contains(&index) {
                            face.push(index);
                        }
                    }
                    // (Convex: a triangle cut by a level. A fan.)
                    for k in 1..face.len().saturating_sub(1) {
                        triangles.push([face[0], face[k], face[k + 1]]);
                    }
                }
            }
        }
    }
    (!triangles.is_empty()).then_some(Surface { vertices, triangles })
}

impl Surface {
    /// How much water it covers, in square meters.
    fn area(&self) -> f32 {
        self.triangles
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|i| self.vertices[i as usize].xz());
                0.5 * ((b - a).perp(&(c - a))).abs()
            })
            .sum()
    }
}

/// A basin's water, as the tool's `create_basin` lays it: level, a fan from its middle out to
/// [`BASIN_WATER`] of its shoreline, under its banks; its flow coordinates in meters across it
/// from its corner. Still, so its ripples are not carried along.
fn basin(basin: &Basin) -> Surface {
    let vertex = |at: Vector2<f32>| Vert {
        position: Vector3::new(at.x, basin.level, at.y),
        uv: at - basin.center + basin.radii,
        flow: Vector2::zeros(),
        crest: 0.0,
    };
    let mut vertices = vec![vertex(basin.center)];
    for i in 0..BASIN_SEGMENTS {
        vertices.push(vertex(basin.at(std::f32::consts::TAU * i as f32 / BASIN_SEGMENTS as f32, BASIN_WATER)));
    }
    let n = BASIN_SEGMENTS as u32;
    let triangles = (0..n).map(|i| [0, i + 1, (i + 1) % n + 1]).collect();
    Surface { vertices, triangles }
}

/// The tool's `signed_area`: which side of the line from `a` to `b` `point` is, across the ground
/// (positive to the left).
fn signed_area(a: Vector2<f32>, b: Vector2<f32>, point: Vector2<f32>) -> f32 {
    (b.x - a.x) * (point.y - a.y) - (b.y - a.y) * (point.x - a.x)
}

/// The tool's `split_polygon`: `polygon` split by the line from `a` to `b`, into its parts on the
/// left and on the right.
fn split_polygon(polygon: &[Vert], a: Vector2<f32>, b: Vector2<f32>) -> (Vec<Vert>, Vec<Vert>) {
    let (mut positive, mut negative) = (Vec::new(), Vec::new());
    for (i, start) in polygon.iter().enumerate() {
        let end = &polygon[(i + 1) % polygon.len()];
        let (d0, d1) = (signed_area(a, b, start.xz()), signed_area(a, b, end.xz()));
        if d0 >= -EPSILON {
            positive.push(*start);
        }
        if d0 <= EPSILON {
            negative.push(*start);
        }
        if (d0 > EPSILON && d1 < -EPSILON) || (d1 > EPSILON && d0 < -EPSILON) {
            let crossing = start.lerp(end, d0 / (d0 - d1));
            positive.push(crossing);
            negative.push(crossing);
        }
    }
    (positive, negative)
}

/// The tool's `subtract_triangle`: the convex pieces of `polygon` outside `triangle`.
fn subtract_triangle(polygon: Vec<Vert>, triangle: [Vector2<f32>; 3]) -> Vec<Vec<Vert>> {
    let triangle = if signed_area(triangle[0], triangle[1], triangle[2]) < 0.0 {
        [triangle[2], triangle[1], triangle[0]]
    } else {
        triangle
    };
    let mut pieces = Vec::new();
    let mut polygon = polygon;
    for k in 0..3 {
        let (a, b) = (triangle[k], triangle[(k + 1) % 3]);
        let (inside, outside) = split_polygon(&polygon, a, b);
        if outside.len() >= 3 {
            pieces.push(outside);
        }
        polygon = inside;
        if polygon.len() < 3 {
            break;
        }
    }
    pieces
}

/// The least and most x and z of some points.
fn bounds(points: impl IntoIterator<Item = Vector2<f32>>) -> [f32; 4] {
    points.into_iter().fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |b, p| {
        [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)]
    })
}

/// How small a piece of a tributary cut against its receiver is left out, in square meters.
const SLIVER: f32 = 1.0e-5;

/// plant_life's `join_water_channels`, ported: removes the part of the `tributary` surface the
/// `receiving` one covers, and eases the tributary's height into the receiver's within
/// [`JOIN_BLEND`] of the receiver's edges, keeping its flow coordinates. The easing is done to the
/// tributary's own vertices before it is cut, so an edge split by the cut keeps the same height
/// either side; only the points along the receiver's edge are then set to its height. Returns the trimmed
/// tributary and the middle of the seam where they meet (the junction); [`None`] if the receiver
/// covers the whole tributary, or the tributary does not reach the receiver's edge.
fn join(tributary: &Surface, receiving: &Surface) -> Option<(Surface, Vector3<f32>)> {
    let receiver_triangles: Vec<([f32; 4], [Vector2<f32>; 3])> = receiving
        .triangles
        .iter()
        .filter_map(|t| {
            let points = t.map(|i| receiving.vertices[i as usize].xz());
            (signed_area(points[0], points[1], points[2]).abs() > EPSILON).then(|| (bounds(points), points))
        })
        .collect();
    let banks = receiving.boundary();

    let mut seam = Vec::new();
    let mut conform = |vertex: Vert, seam_only: bool| {
        let point = vertex.xz();
        let mut nearest: Option<Vector3<f32>> = None;
        let mut distance = JOIN_BLEND;
        for (a, b) in &banks {
            let along = b.xz() - a.xz();
            if along.norm_squared() <= EPSILON {
                continue;
            }
            let t = ((point - a.xz()).dot(&along) / along.norm_squared()).clamp(0.0, 1.0);
            let candidate = a.position.lerp(&b.position, t);
            let separation = (point - Vector2::new(candidate.x, candidate.z)).norm();
            if separation < distance {
                nearest = Some(candidate);
                distance = separation;
            }
        }
        let mut result = vertex;
        let Some(nearest) = nearest else {
            return result;
        };
        if seam_only {
            if distance <= ON_SEAM {
                result.position.y = nearest.y;
                seam.push(result.position);
            }
        } else {
            let weight = 1.0 - distance / JOIN_BLEND;
            result.position.y += (nearest.y - result.position.y) * weight * weight * (3.0 - 2.0 * weight);
        }
        result
    };
    let conformed: Vec<Vert> = tributary.vertices.iter().map(|&v| conform(v, false)).collect();

    let mut vertices = Vec::new();
    let mut faces = Vec::new();
    let mut indices: HashMap<[i64; 4], u32> = HashMap::new();
    for triangle in &tributary.triangles {
        let polygon: Vec<Vert> = triangle.iter().map(|&i| conformed[i as usize]).collect();
        let [left, bottom, right, top] = bounds(polygon.iter().map(Vert::xz));
        let mut pieces = vec![polygon];
        for ([west, south, east, north], receiver) in &receiver_triangles {
            if left > *east || right < *west || bottom > *north || top < *south {
                continue;
            }
            pieces = pieces.into_iter().flat_map(|piece| subtract_triangle(piece, *receiver)).collect();
            if pieces.is_empty() {
                break;
            }
        }
        for piece in pieces {
            let first = piece[0];
            for pair in piece[1..].windows(2) {
                let (a, b) = (pair[0], pair[1]);
                // (Nor slivers the cut leaves where two of the receiver's triangles meet, from
                // the rounding of points far from the world's middle: a few square millimeters.)
                if signed_area(first.xz(), a.xz(), b.xz()).abs() <= SLIVER {
                    continue;
                }
                let mut face = [0u32; 3];
                for (corner, vertex) in [first, a, b].into_iter().enumerate() {
                    let key = [vertex.position.x, vertex.position.z, vertex.uv.x, vertex.uv.y].map(|v| (v * 1.0e6).round() as i64);
                    face[corner] = *indices.entry(key).or_insert_with(|| {
                        vertices.push(conform(vertex, true));
                        vertices.len() as u32 - 1
                    });
                }
                if face[0] != face[1] && face[1] != face[2] && face[0] != face[2] {
                    faces.push(face);
                }
            }
        }
    }
    if faces.is_empty() || seam.len() < 2 {
        return None;
    }
    let center = seam.iter().sum::<Vector3<f32>>() / seam.len() as f32;
    Some((Surface { vertices, triangles: faces }, center))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wind_ripples_answer_the_wind() {
        // Still air: glassy but for the current's little; plant_life's wind: plant_life's
        // ripples; a strong gust: higher, but not past twice.
        assert!((ripple_response(0.0) - 0.12).abs() < 1e-6);
        assert!((ripple_response(0.5) - 1.0).abs() < 1e-6);
        assert!(ripple_response(1.0) > 1.5 && ripple_response(5.0) <= 2.0);
        // Longer waves run faster, as on deep water; the finest (under 1.7 cm, past the slowest) faster again (surface
        // tension).
        let speed = |k: f32| WindRipples::frequency(k, 2.0) / k;
        assert!(speed(1.3) > speed(5.0) && speed(5.0) > speed(15.0) && speed(2000.0) > speed(363.0));

        let material = MaterialResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, Material::default());
        let mut ripples = WindRipples::new(&mut crate::random::Random(7), vec![material], RIPPLES_INSTEAD, RIPPLE_CURRENT, 2.0);
        let wind = crate::wind::Wind::new(3);
        let height_at = |r: &WindRipples, p: Vector2<f32>, way: Vector2<f32>| {
            r.waves.iter().map(|(k0, h, phase, _)| {
                let k = Vector2::new(-k0.x * way.x + k0.y * way.y, -k0.x * way.y - k0.y * way.x);
                h * (k.dot(&(p - r.pivot)) + phase).sin()
            }).sum::<f32>()
        };
        let eye = Vector3::new(5.0, 0.0, 5.0);
        ripples.blow(wind.direction(), &WindGrid::new(Some(&wind), eye), eye, 0.0);
        let way = wind.direction();
        // Each wave runs along the wind, give or take its crossing angle.
        for (k0, ..) in &ripples.waves {
            let k = Vector2::new(-k0.x * way.x + k0.y * way.y, -k0.x * way.y - k0.y * way.x);
            assert!(k.normalize().dot(&way) > 0.5, "{k:?} against the wind {way:?}");
        }
        // The eye going far off turns them about a new middle, and the water does not move.
        let p = Vector2::new(12.0, -3.0);
        let before = height_at(&ripples, p, way);
        let eye = Vector3::new(60.0, 0.0, 40.0);
        ripples.blow(wind.direction(), &WindGrid::new(Some(&wind), eye), eye, 0.0);
        assert!((ripples.pivot - Vector2::new(60.0, 40.0)).norm() < 1e-4);
        assert!((height_at(&ripples, p, way) - before).abs() < 1e-3, "{before} became {}", height_at(&ripples, p, way));
    }

    #[test]
    fn the_wind_ripples_repeat_over_plant_lifes_tile_with_crests_across_the_river() {
        let (waves, turns) = wind_ripples(&mut crate::random::Random(7));
        assert_eq!((waves.len(), turns.len()), (32, 8));
        let radians = std::f32::consts::TAU / RIPPLE_TILE;
        let mut square = 0.0;
        for wave in &waves {
            // Whole waves over the tile both ways, so the drift can wrap at it.
            for k in [wave.x, wave.y] {
                assert!((k / radians - (k / radians).round()).abs() < 1e-4, "{wave:?}");
            }
            // Running down the river (along x) more than across it: crests across it.
            assert!(wave.x < 0.0 && wave.y.abs() <= -wave.x, "{wave:?}");
            square += 0.5 * 0.5576 * (wave.z * wave.xy().norm()).powi(2);
        }
        // Gentle wind ripples: slopes of a few degrees.
        let slope = f32::sqrt(square).atan().to_degrees();
        assert!((2.0..12.0).contains(&slope), "{slope}° of slope");
    }

    /// Whether `point` is under the `surface`.
    fn covered(surface: &Surface, point: Vector2<f32>) -> bool {
        surface.triangles.iter().any(|t| {
            let [a, b, c] = t.map(|i| surface.vertices[i as usize].xz());
            let (d0, d1, d2) = (signed_area(a, b, point), signed_area(b, c, point), signed_area(c, a, point));
            let tol = 1.0e-4;
            (d0 > tol && d1 > tol && d2 > tol) || (d0 < -tol && d1 < -tol && d2 < -tol)
        })
    }

    #[test]
    fn fern_falls_starts_on_the_upper_rivers_last_row() {
        for seed in [1, crate::game::SEED] {
            let terrain = Terrain::new(seed);
            let channel = terrain.channels.iter().find(|channel| channel.falls).unwrap();
            let river = ribbon(channel, &terrain);
            let columns = ribbon_columns(channel) as usize;
            let end = &river.vertices[river.vertices.len() - columns - 1..];
            let fall = curtain(&river, channel, &terrain);
            let stitched = stitch_curtain(&river, channel, &terrain);
            let end_index = (river.vertices.len() - columns - 1) as u32;
            for a in end_index..end_index + columns as u32 {
                let b = a + 1;
                let occurrences = |from, to| stitched.triangles.iter().filter(|t| {
                    [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])].contains(&(from, to))
                }).count();
                assert_eq!(occurrences(a, b), 1);
                assert_eq!(occurrences(b, a), 1);
            }
            let subdivisions = crate::falls::CURTAIN_COLUMNS;
            for (i, at) in fall.vertices[..=subdivisions].iter().enumerate() {
                let sample = (i * columns) as f32 / subdivisions as f32;
                let k = (sample.floor() as usize).min(columns - 1);
                let want = end[k].lerp(&end[k + 1], sample - k as f32);
                assert!((at.position - want.position).norm() < 1.0e-4);
                assert!((at.uv - want.uv).norm() < 1.0e-4);
                assert!((at.flow - want.flow).norm() < 1.0e-4);
            }
        }
    }

    #[test]
    fn a_joined_stream_meets_the_river_without_overlapping_it_or_a_gap() {
        for seed in 1..6 {
            let terrain = Terrain::new(seed);
            let river = ribbon(&terrain.channels[0], &terrain);
            let banks = river.boundary();
            for channel in terrain.channels[1..].iter().filter(|c| !c.falls) {
                let (stream, center) = join(&ribbon(channel, &terrain), &river).expect("reaches the river");
                // No part of it over the river: each triangle's middle is clear of it.
                for t in &stream.triangles {
                    let middle = t.iter().map(|&i| stream.vertices[i as usize].xz()).sum::<Vector2<f32>>() / 3.0;
                    assert!(!covered(&river, middle), "seed {seed}: {} over the river at {middle:?}", channel.name);
                }
                // Its seam lies along the river's edge, at the river's height: the two meet.
                let on_seam: Vec<&Vert> = stream
                    .vertices
                    .iter()
                    .filter(|v| {
                        banks.iter().any(|(a, b)| {
                            let along = b.xz() - a.xz();
                            let t = ((v.xz() - a.xz()).dot(&along) / along.norm_squared().max(1e-9)).clamp(0.0, 1.0);
                            (v.xz() - a.xz().lerp(&b.xz(), t)).norm() <= ON_SEAM
                        })
                    })
                    .collect();
                assert!(on_seam.len() >= 2, "seed {seed}: {} has no seam", channel.name);
                let seam_width = on_seam.iter().map(|v| (v.xz() - Vector2::new(center.x, center.z)).norm()).fold(0.0, f32::max) * 2.0;
                assert!(seam_width > channel.half_width * 0.5, "seed {seed}: {} meets the river along only {seam_width} m", channel.name);
                for v in &on_seam {
                    let (_, water) = terrain.along(0, v.position.x, v.position.z).expect("by the river");
                    assert!((v.position.y - water).abs() < 0.02, "seed {seed}: {} at {} where the river is {water}", channel.name, v.position.y);
                }
            }
        }
    }

    #[test]
    fn steeper_water_runs_faster() {
        let terrain = Terrain::new(1);
        for channel in terrain.channels.iter().filter(|c| c.current == Current::Fall) {
            for i in 0..channel.points.len() {
                for j in 0..channel.points.len() {
                    if channel.slopes[i] > channel.slopes[j] + 1e-4 {
                        assert!(channel.speed(i) >= channel.speed(j));
                    }
                }
            }
        }
        // Fern River runs as the prototype's: a little under a meter a second in its middle,
        // slack at its banks, quicker where the falls land.
        let river = &terrain.channels[0];
        let middle = river.speed(river.points.len() / 4);
        assert!((0.85..1.0).contains(&middle), "the river runs at {middle} m/s");
        let x = 40.0;
        assert!(crate::terrain::river_current(x, crate::terrain::river_north(x) + 0.5) < 0.05);
        let landing = crate::terrain::cliff_z(crate::terrain::FALL_X) - crate::terrain::landing_out();
        let across = crate::terrain::river_north(crate::terrain::FALL_X) - landing;
        let elsewhere = crate::terrain::river_current(x, crate::terrain::river_north(x) - across);
        assert!(crate::terrain::river_current(crate::terrain::FALL_X + 2.0, landing) > 1.4 * elsewhere);
        // The upper river: the falls' discharge, fastest through its narrows at the lip.
        let upper = terrain.channels.iter().find(|c| c.falls).expect("an upper river");
        let (lip, wide) = (upper.speed(upper.points.len() - 1), upper.speed(upper.points.len() - 40));
        assert!(lip > 3.0 && wide < 0.6 && wide > 0.2, "{lip} at the lip, {wide} upstream");
    }

    #[test]
    fn ripples_round_what_stands_in_the_water_only() {
        let terrain = Terrain::new(1);
        let river = ribbon(&terrain.channels[0], &terrain);
        let shader = ShaderResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, Shader::from_string(SHADER).expect("the shader parses"));
        let water = Ribbon::new(&river, water_material(&shader, RIVER_REFLECTION), RIVER_ROLL);
        let i = 150;
        let (p, y) = (terrain.channels[0].points[i], terrain.channels[0].water(i));
        let rock = |at: Vector2<f32>, bottom: f32, top: f32| {
            (Vector3::new(at.x - 0.3, bottom, at.y - 0.3), Vector3::new(at.x + 0.3, top, at.y + 0.3))
        };
        // Through the surface, in the middle of the river: its contact there.
        let (low, high) = rock(p, y - 0.4, y + 0.3);
        let (_, contact) = water.contact(low, high).expect("a rock standing in the river");
        assert!((contact.x - p.x).abs() < 1e-4 && (contact.z - 0.3).abs() < 1e-4);
        // Under the surface, or above it, or on dry land: none.
        assert!(water.contact(rock(p, y - 0.6, y - 0.1).0, rock(p, y - 0.6, y - 0.1).1).is_none());
        assert!(water.contact(rock(p, y + 0.1, y + 0.6).0, rock(p, y + 0.1, y + 0.6).1).is_none());
        let dry = p + side_of(&terrain.channels[0].points, i) * 10.0;
        assert!(water.contact(rock(dry, y - 0.4, y + 0.3).0, rock(dry, y - 0.4, y + 0.3).1).is_none());
    }

    #[test]
    fn the_drop_is_a_closed_body_as_deep_as_the_water_over_the_lip() {
        let terrain = Terrain::new(crate::game::SEED);
        let channel = terrain.channels.iter().find(|c| c.falls).expect("an upper river");
        let front = drop_over_lip(ribbon(channel, &terrain), channel);
        let body = water_body(&front, channel, &terrain);
        let n = front.vertices.len();
        // Closed: every side of every triangle shared with one other, wound the other way.
        let mut sides: HashMap<(u32, u32), i32> = HashMap::new();
        for t in &body.triangles {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                *sides.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
        assert!(sides.values().all(|&k| k == 2), "{} open sides", sides.values().filter(|&&k| k != 2).count());
        let stride = ribbon_columns(channel) as usize + 1;
        let lip_row = channel.points.len() - 1;
        let middle = lip_row * stride + stride / 2;
        // Over a meter and a half deep in the middle of the lip, down to its rock.
        let deep = body.vertices[middle].position.y - body.vertices[middle + n].position.y;
        assert!(deep > 1.5, "only {deep} m deep at the lip");
        // Thinner at the foot of the drop than at its top, and never back inside the rock.
        let rows = n / stride;
        let thick = |row: usize| (body.vertices[row * stride + stride / 2].position - body.vertices[row * stride + stride / 2 + n].position).norm();
        assert!(thick(rows - 1) < thick(lip_row + 1) * 0.5, "{} at the foot, {} at the top", thick(rows - 1), thick(lip_row + 1));
        for row in lip_row..rows {
            for column in 0..stride {
                let back = body.vertices[row * stride + column + n].position;
                assert!(back.z <= terrain.lip_rock(back.x).1 + 0.05, "{back:?} inside the rock");
            }
        }
    }
}
