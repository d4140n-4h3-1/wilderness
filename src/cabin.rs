//! plant_life's woodland cabin (aea4f9c, `environments/woodland-cabin`): a hewn-log cabin on a
//! fieldstone footing, a shingled roof, a fireplace and chimney, its door standing open - and,
//! since 36ce4a9, swinging on its hinge in the wind, as plant_life's driver swings it.
//!
//! plant_life builds it in Blender with procedural materials, which glTF cannot carry:
//! `tools/bake_cabin.py` runs its `generate` (seed 42, as its renders) and bakes those materials
//! into one atlas - colour, the bump as a normal map, roughness - for `data/props/woodland-cabin.glb`.
//!
//! It stands in the lowland, on ground levelled for it, its door turned toward the start, a short
//! walk away, in a clearing nothing grows in; it can be walked into.
//!
//! Inside, plant_life's hanging lantern (`assets/props/hanging-lantern`) hangs lit from a tie beam,
//! swinging on its chain as its `Lantern Swing` clip has it: a four-second loop of its suspension
//! pivot, which the chain, the cage, the flame and its light all hang from. The engine's importer
//! reads neither the file's `KHR_lights_punctual` light nor its alpha-blended glass (it would come
//! in opaque, hiding the flame): the light is added on the light's node, and the glass left out,
//! as for the player's lantern. Its own meshes cast no shadow: the light is inside the cage.
//!
//! The door is baked shut as its own mesh, "Cabin door", on its hinge: here it is turned as
//! plant_life's hinge driver turns it - its "Open Degrees" (58) and, on top, up to its "Wind
//! Degrees" (18) of three slow waves of gusts, fading out as it nears the latch - the gusts' reach
//! there set by the game's wind at the door, as strong as plant_life's at the wind the plants'
//! bake was made for. It is in the player's way as a board on a kinematic body turned with it,
//! and the player pushes it: walking into it turns it out of their way, from either side, which
//! sets how far it stands open (plant_life's "Open Degrees", 0 to 105); pushed shut, the gusts
//! no longer move it, as the driver has it. Or the player takes hold of it - the left button held
//! down, looking at it within reach - and moving the mouse forward pushes it away from them,
//! backward pulls it to them, from either side; their hand steadies it against the gusts.

use crate::{random::Random, terrain::Terrain};
use fyrox::{
    core::algebra::{Point3, UnitQuaternion, Vector2, Vector3, Vector4},
    graph::SceneGraph,
    resource::model::{ModelResource, ModelResourceExtension},
    scene::{
        Scene,
        base::BaseBuilder,
        collider::{Collider, ColliderBuilder, ColliderShape, GeometrySource},
        graph::{Graph, physics::RayCastOptions},
        mesh::Mesh,
        node::Node,
        rigidbody::{RigidBodyBuilder, RigidBodyType},
    },
};
use fyrox::core::{color::Color, log::Log, pool::Handle};
use fyrox::scene::{
    animation::AnimationPlayer,
    light::{BaseLightBuilder, point::PointLightBuilder},
};

/// The model, baked from plant_life's.
pub const PATH: &str = "data/props/woodland-cabin.glb";
/// plant_life's hanging lantern, its suspension eye at its origin.
pub const LANTERN: &str = "data/props/hanging-lantern.glb";
/// Where the lantern hangs, in the cabin's own space: from the underside of the tie beam at
/// x = 1.27 (2.70 m up; its mounting plate 2.7 cm over the eye), across the middle of the room
/// between the back windows.
const LANTERN_EYE: Vector3<f32> = Vector3::new(1.27, 2.70 - 0.027, 0.0);
/// Its flame's light: the file's colour (linear 1, .503, .232), how bright, and how far it
/// reaches, in meters - the room and out through the door and windows.
const LANTERN_LIGHT: Color = Color::opaque(255, 188, 133);
const LANTERN_INTENSITY: f32 = 2.5;

/// The door's mesh, its origin on the hinge, the leaf along its +x shut.
const DOOR: &str = "Cabin door";
/// plant_life's door controls: how far it stands open, how far the gusts swing it at most, and
/// the limits it is held to, in degrees.
const DOOR_OPEN: f32 = 58.0;
const DOOR_WIND: f32 = 18.0;
const DOOR_MOST_WIND: f32 = 30.0;
const DOOR_MOST_OPEN: f32 = 105.0;
/// The wind push (`Wind::at`) plant_life's gusts are made for: the plants' bake's.
const DOOR_WIND_PUSH: f32 = 0.5;
/// plant_life's timeline: frames a second.
const FPS: f32 = 24.0;
/// How far off the player can take hold of the door, from their eyes, in meters; and how far
/// from the hinge they can walk, holding it, before it slips from their hand.
const DOOR_REACH: f32 = 2.0;
const DOOR_HELD_REACH: f32 = 2.6;
/// How far it turns in the player's hand, in degrees a count of the mouse.
const DOOR_DEGREES_A_COUNT: f32 = 0.25;
/// How wide the leaf is, from the hinge.
const LEAF_WIDTH: f32 = 0.966;
/// The leaf's middle from the hinge, and its half size: six boards 0.966 m across, 1.93 tall,
/// 6.5 cm thick.
const LEAF_MIDDLE: Vector3<f32> = Vector3::new(0.483, 0.968, 0.0);
const LEAF_HALF: Vector3<f32> = Vector3::new(0.483, 0.965, 0.0325);
const LANTERN_REACH: f32 = 9.0;

/// Its footprint in its own space - x along its length, z across, the door on +z - in meters:
/// the footing and the roof's eaves over it (±3.46 by ±2.82), and the steps out of the door (to
/// 3.2 on +z).
const FOOTPRINT: (Vector2<f32>, Vector2<f32>) = (Vector2::new(-3.5, -2.9), Vector2::new(3.5, 3.3));
/// The ground levelled round it, past its footprint: flat this far, then eased into the land
/// over [`FEATHER`].
const PAD: f32 = 1.0;
const FEATHER: f32 = 6.0;
/// How far from its footprint trees keep, and the rest of what grows.
pub const TREES_OFF: f32 = 2.5;
const PLANTS_OFF: f32 = 0.4;
/// How far from the start it stands, least and most, in meters; how far from the water; and how
/// much the land under its pad may rise and fall, at most.
const FROM_START: (f32, f32) = (24.0, 60.0);
const FROM_WATER: f32 = 14.0;
const MOST_RISE: f32 = 0.8;
/// How far its footing is sunk into the levelled ground.
const SUNK: f32 = 0.04;
/// Its roof, in its own space, as plant_life's builder makes it: the eaves and rakes reach 3.46 m
/// along it and 2.82 m across from its middle; the ridge stands at the eaves' 2.95 m plus the
/// pitch times its half-depth 2.32 m, the pitch drawn first from the seed (0.595 for 42); and the
/// shingles' tops lie about 0.15 m over the roof's line.
const ROOF_HALF: Vector2<f32> = Vector2::new(3.46, 2.82);
const ROOF_PITCH: f32 = 0.595;
const RIDGE: f32 = 2.95 + ROOF_PITCH * 2.32;
const SHINGLES: f32 = 0.15;

/// Where the cabin stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cabin {
    /// Its middle, along x and z.
    pub at: Vector2<f32>,
    /// Its turn about the vertical, in radians.
    pub yaw: f32,
    /// The levelled ground's height.
    pub level: f32,
}

impl Cabin {
    /// Finds it a place on `ground` (the land's height at x, z), dry by `terrain`'s water: the
    /// same seed, the same place. None if there is none.
    pub fn site(seed: u64, terrain: &Terrain, ground: impl Fn(f32, f32) -> f32) -> Option<Self> {
        let mut random = Random(seed ^ 0xcab1_0042);
        for _ in 0..400 {
            let angle = random.between(0.0, std::f32::consts::TAU);
            let distance = random.between(FROM_START.0, FROM_START.1);
            let at = Vector2::new(angle.cos(), angle.sin()) * distance;
            // In the lowland, off the river's side.
            if at.y > crate::terrain::river_south(at.x) - FROM_WATER - 4.0 {
                continue;
            }
            // Its door toward the start: its +z turned to face back along the way there.
            let toward = -at.normalize();
            let cabin = Self { at, yaw: toward.x.atan2(toward.y), level: 0.0 };
            if terrain.water_within(at.x, at.y, FROM_WATER + 4.0) {
                continue;
            }
            let heights: Vec<f32> = cabin.pad_points().map(|p| ground(p.x, p.y)).collect();
            let (low, high) = heights.iter().fold((f32::MAX, f32::MIN), |(l, h), &y| (l.min(y), h.max(y)));
            if high - low > MOST_RISE {
                continue;
            }
            // Filled up to its highest corner, never dug in: no hollow for water to stand in.
            return Some(Self { level: high, ..cabin });
        }
        None
    }

    /// Where `x`, `z` lies in its own space.
    fn local(&self, x: f32, z: f32) -> Vector2<f32> {
        let local = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw).inverse()
            * Vector3::new(x - self.at.x, 0.0, z - self.at.y);
        local.xz()
    }

    /// How far `x`, `z` is from its footprint, in meters: 0 on it.
    pub fn from_footprint(&self, x: f32, z: f32) -> f32 {
        let p = self.local(x, z);
        let (low, high) = FOOTPRINT;
        let out = Vector2::new((low.x - p.x).max(p.x - high.x).max(0.0), (low.y - p.y).max(p.y - high.y).max(0.0));
        out.norm()
    }

    /// The ground at `x`, `z`, `land` there: levelled on its pad, eased back into the land round it.
    pub fn level_ground(&self, x: f32, z: f32, land: f32) -> f32 {
        let d = self.from_footprint(x, z);
        if d >= PAD + FEATHER {
            return land;
        }
        let t = crate::random::smoothstep(PAD, PAD + FEATHER, d);
        self.level + (land - self.level) * t
    }

    /// The top of its roof over `x`, `z`, if the roof is over it: nothing falls under it.
    pub fn roof_over(&self, x: f32, z: f32) -> Option<f32> {
        let p = self.local(x, z);
        (p.x.abs() <= ROOF_HALF.x && p.y.abs() <= ROOF_HALF.y)
            .then(|| self.level - SUNK + RIDGE + SHINGLES - ROOF_PITCH * p.y.abs())
    }

    /// How far the roof reaches from the cabin's middle, along it and across it, in meters.
    pub fn roof_half(&self) -> Vector2<f32> {
        ROOF_HALF
    }

    /// The top of the roof - its shingles' - `along` meters along the cabin from its middle and
    /// `across` meters across from its ridge (either way), in the world; and the roof's normal
    /// there, facing up.
    pub fn roof_top(&self, along: f32, across: f32) -> (Vector3<f32>, Vector3<f32>) {
        let turn = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw);
        let local = Vector3::new(along, RIDGE + SHINGLES - ROOF_PITCH * across.abs(), across);
        let position = Vector3::new(self.at.x, self.level - SUNK, self.at.y) + turn * local;
        let normal = turn * Vector3::new(0.0, 1.0, ROOF_PITCH * across.signum()).normalize();
        (position, normal)
    }

    /// The roof's place, for the rain and snow's shader: its middle along x and z, its turn, and
    /// the height its ridge line is measured from; and its half-size, pitch and ridge.
    pub fn shelter(&self) -> (Vector4<f32>, Vector4<f32>) {
        (
            Vector4::new(self.at.x, self.at.y, self.yaw, self.level - SUNK + SHINGLES),
            Vector4::new(ROOF_HALF.x, ROOF_HALF.y, ROOF_PITCH, RIDGE),
        )
    }

    /// Whether nothing grows at `x`, `z` but trees, which keep further off.
    pub fn clears(&self, x: f32, z: f32, margin: f32) -> bool {
        self.from_footprint(x, z) < PLANTS_OFF + margin
    }

    /// Points over its pad, to see how the land under it lies.
    fn pad_points(&self) -> impl Iterator<Item = Vector2<f32>> + '_ {
        let (low, high) = FOOTPRINT;
        let rotation = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw);
        (0..5).flat_map(move |i| {
            (0..5).map(move |j| {
                let local = Vector2::new(
                    low.x - PAD + (high.x - low.x + 2.0 * PAD) * i as f32 / 4.0,
                    low.y - PAD + (high.y - low.y + 2.0 * PAD) * j as f32 / 4.0,
                );
                (rotation * Vector3::new(local.x, 0.0, local.y)).xz() + self.at
            })
        })
    }

    /// Puts the cabin into the scene, and its walls, floor and roof in the way of the player: a
    /// static body with the mesh itself as its collider.
    pub fn build(&self, scene: &mut Scene, model: &ModelResource) -> Handle<Node> {
        let root = model.instantiate(scene);
        let graph = &mut scene.graph;
        graph[root]
            .local_transform_mut()
            .set_position(Vector3::new(self.at.x, self.level - SUNK, self.at.y))
            .set_rotation(UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw));
        graph.update_hierarchical_data();
        // The walls, without the door: it swings (see `Door`).
        let meshes: Vec<Handle<Node>> = graph
            .traverse_handle_iter(root)
            .filter(|&h| graph[h].cast::<Mesh>().is_some() && graph[h].name() != DOOR)
            .collect();
        let collider = ColliderBuilder::new(BaseBuilder::new())
            .with_shape(ColliderShape::trimesh(meshes.into_iter().map(GeometrySource).collect()))
            .build(graph);
        RigidBodyBuilder::new(BaseBuilder::new().with_name("Cabin walls").with_child(collider))
            .with_body_type(RigidBodyType::Static)
            .build(graph);
        root
    }

    /// The door of the cabin `root` (as [`Cabin::build`] put it in), to swing; None if the model
    /// has none.
    pub fn hang_door(&self, graph: &mut Graph, root: Handle<Node>) -> Option<Door> {
        let hinge = graph.traverse_handle_iter(root).find(|&h| graph[h].name() == DOOR)?;
        let collider = ColliderBuilder::new(BaseBuilder::new())
            .with_shape(ColliderShape::cuboid(LEAF_HALF.x, LEAF_HALF.y, LEAF_HALF.z))
            .build(graph);
        let body = RigidBodyBuilder::new(BaseBuilder::new().with_name("Cabin door board").with_child(collider))
            .with_body_type(RigidBodyType::KinematicPositionBased)
            .build(graph)
            .to_base();
        let mut door = Door {
            hinge,
            body,
            collider,
            turn: UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw),
            hinge_at: graph[hinge].global_position(),
            seconds: 0.0,
            open: DOOR_OPEN,
            degrees: DOOR_OPEN,
            held: None,
        };
        door.update(graph, DOOR_WIND_PUSH, None, 0.0);
        Some(door)
    }

    /// Hangs `lantern` (plant_life's hanging lantern) lit from the tie beam, swinging.
    pub fn hang_lantern(&self, scene: &mut Scene, lantern: &ModelResource) -> Handle<Node> {
        let root = lantern.instantiate(scene);
        let graph = &mut scene.graph;
        let turn = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw);
        let eye = Vector3::new(self.at.x, self.level - SUNK, self.at.y) + turn * LANTERN_EYE;
        graph[root].local_transform_mut().set_position(eye).set_rotation(turn);
        let nodes: Vec<Handle<Node>> = graph.traverse_handle_iter(root).collect();
        let named = |graph: &Graph, name: &str| nodes.iter().copied().find(|&h| graph[h].name() == name);
        // Its swing, on a loop.
        let mut swinging = false;
        for &handle in &nodes {
            if let Some(player) = graph[handle].cast_mut::<AnimationPlayer>() {
                for animation in player.animations_mut().get_value_mut_silent().iter_mut() {
                    animation.set_enabled(true).set_loop(true);
                    swinging = true;
                }
            }
        }
        if !swinging {
            Log::warn(format!("{LANTERN} has no swing; the lantern hangs still"));
        }
        if let Some(glass) = named(graph, "Six glass panes") {
            graph.remove_node(glass);
        }
        for &handle in &nodes {
            if let Ok(node) = graph.try_get_node_mut(handle) {
                node.set_cast_shadows(false);
            }
        }
        match named(graph, "Lantern point light") {
            Some(at) => {
                let light = PointLightBuilder::new(
                    BaseLightBuilder::new(BaseBuilder::new().with_name("Cabin lantern light"))
                        .with_color(LANTERN_LIGHT)
                        .with_intensity(LANTERN_INTENSITY),
                )
                .with_radius(LANTERN_REACH)
                .build(graph);
                graph.link_nodes(light.to_base::<Node>(), at);
            }
            None => Log::warn(format!("{LANTERN} has no Lantern point light node; it is unlit")),
        }
        root
    }
}

/// How far plant_life's door stands open, in degrees, `seconds` into its swing: its hinge driver,
/// `open` degrees and up to `wind` more or less of three gust waves (whole cycles over its 240
/// frames), fading out within 15 degrees of shut so a shut door stays shut.
pub fn door_degrees(open: f32, wind: f32, seconds: f32) -> f32 {
    let frame = seconds * FPS;
    let gusts = 0.55 * (frame * 0.05235987756).sin()
        + 0.30 * (frame * 0.07853981634 + 0.9).sin()
        + 0.15 * (frame * 0.18325957146 - 0.6).sin();
    (open + wind * (open / 15.0).clamp(0.0, 1.0) * gusts).clamp(0.0, DOOR_MOST_OPEN)
}

/// The cabin's door, swinging on its hinge.
#[derive(Debug, PartialEq)]
pub struct Door {
    /// Its mesh, its origin on the hinge.
    hinge: Handle<Node>,
    /// The board in the player's way, and its collider.
    body: Handle<Node>,
    collider: Handle<Collider>,
    /// The cabin's turn, and where the hinge is, in the world.
    turn: UnitQuaternion<f32>,
    hinge_at: Vector3<f32>,
    seconds: f32,
    /// How far it stands open, in degrees, before the gusts: plant_life's "Open Degrees", which
    /// the player sets by pushing it.
    open: f32,
    /// How far it stands open now, the gusts with it.
    degrees: f32,
    /// Whether the player holds it: which way a push from them turns it (1 opens it, -1 shuts it).
    held: Option<f32>,
}

impl Door {
    /// Where the hinge is, in the world.
    pub fn at(&self) -> Vector3<f32> {
        self.hinge_at
    }

    /// Whether the player's eyes at `eye`, looking along `look` (a unit vector), meet it within
    /// reach: where they can take hold of it.
    pub fn within_reach(&self, eye: Vector3<f32>, look: Vector3<f32>) -> bool {
        self.reached_at(eye, look).is_some()
    }

    /// Whether the player's eyes at `eye`, looking along `look`, meet it within reach with nothing
    /// in between - a wall, past the doorway - but the player themselves (`player`).
    pub fn in_sight(&self, graph: &Graph, eye: Vector3<f32>, look: Vector3<f32>, player: Handle<Collider>) -> bool {
        let Some(distance) = self.reached_at(eye, look) else {
            return false;
        };
        let mut hits = Vec::new();
        graph.physics.cast_ray(
            RayCastOptions {
                ray_origin: Point3::from(eye),
                ray_direction: look,
                max_len: distance,
                groups: Default::default(),
                sort_results: false,
            },
            &mut hits,
        );
        hits.iter().all(|hit| hit.collider == player || hit.collider == self.collider)
    }

    /// How far along `look` from `eye` the player's eyes meet it, within reach; None if they do
    /// not.
    fn reached_at(&self, eye: Vector3<f32>, look: Vector3<f32>) -> Option<f32> {
        let leaf = self.turn * UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.degrees.to_radians());
        // In the leaf's own space, from the middle of the board.
        let from = leaf.inverse() * (eye - self.hinge_at) - LEAF_MIDDLE;
        let along = leaf.inverse() * look;
        let half = LEAF_HALF + Vector3::repeat(0.03);
        let (mut near, mut far) = (0.0f32, DOOR_REACH);
        for axis in 0..3 {
            if along[axis].abs() < 1e-6 {
                if from[axis].abs() > half[axis] {
                    return None;
                }
                continue;
            }
            let a = (-half[axis] - from[axis]) / along[axis];
            let b = (half[axis] - from[axis]) / along[axis];
            near = near.max(a.min(b));
            far = far.min(a.max(b));
        }
        (near <= far).then_some(near)
    }

    /// Takes hold of it, if the player's eyes at `eye`, looking along `look` (a unit vector),
    /// meet it within reach. Whether they did.
    pub fn grab(&mut self, eye: Vector3<f32>, look: Vector3<f32>) -> bool {
        if !self.within_reach(eye, look) {
            return false;
        }
        // Pushing turns the leaf away from the side of it they stand on.
        let local = self.turn.inverse() * (eye - self.hinge_at);
        let at = (-local.z).atan2(local.x).to_degrees();
        self.held = Some(if self.degrees >= at { 1.0 } else { -1.0 });
        true
    }

    /// Lets go of it.
    pub fn release(&mut self) {
        self.held = None;
    }

    /// Whether the player holds it.
    pub fn held(&self) -> bool {
        self.held.is_some()
    }

    /// Turns it in the player's hand by a mouse movement of `forward` counts away from them
    /// (backward, less than none).
    pub fn drag(&mut self, forward: f32) {
        if let Some(side) = self.held {
            self.open = (self.open + side * forward * DOOR_DEGREES_A_COUNT).clamp(0.0, DOOR_MOST_OPEN);
        }
    }

    /// Swings it on by `dt` seconds, in the wind pushing at it by `push` (`Wind::at`'s length),
    /// pushed by the player standing at `player` (their feet, and how far round them they reach).
    pub fn update(&mut self, graph: &mut Graph, push: f32, player: Option<(Vector3<f32>, f32)>, dt: f32) {
        self.seconds += dt;
        // Held, it slips from their hand if they walk off; while they hold it, it does not
        // swing in the gusts.
        if let (Some(_), Some((feet, _))) = (self.held, player) {
            if (feet - self.hinge_at).xz().norm() > DOOR_HELD_REACH {
                self.held = None;
            }
        }
        let wind = if self.held.is_some() { 0.0 } else { (DOOR_WIND * push / DOOR_WIND_PUSH).min(DOOR_MOST_WIND) };
        let mut degrees = door_degrees(self.open, wind, self.seconds);
        if let Some((feet, reach)) = player {
            let local = self.turn.inverse() * (feet - self.hinge_at);
            if let Some(clear) = pushed_to(degrees, local, reach) {
                // Opened or shut by as much as it takes to clear them; the gusts on top as before.
                self.open = (self.open + clear - degrees).clamp(0.0, DOOR_MOST_OPEN);
                degrees = door_degrees(self.open, wind, self.seconds);
            }
        }
        self.degrees = degrees;
        // plant_life's turn about its z, up, is about the model's y: the leaf swings from
        // its +x toward -z, into the room.
        let swing = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), degrees.to_radians());
        graph[self.hinge].local_transform_mut().set_rotation(swing);
        let leaf = self.turn * swing;
        graph[self.body]
            .local_transform_mut()
            .set_position(self.hinge_at + leaf * LEAF_MIDDLE)
            .set_rotation(leaf);
    }
}

/// Where a leaf standing `degrees` open must turn to, to clear a player whose feet are at
/// `local` from the hinge (in the cabin's own space) and who reaches `reach` round them; None
/// if it is clear of them. It turns away from the side they are on.
fn pushed_to(degrees: f32, local: Vector3<f32>, reach: f32) -> Option<f32> {
    // Below the door, or over it, they do not touch it.
    if local.y > LEAF_MIDDLE.y + LEAF_HALF.y || local.y < -2.0 * LEAF_HALF.y {
        return None;
    }
    let along = Vector2::new(local.x, -local.z);
    let distance = along.norm();
    if distance > LEAF_WIDTH + reach || distance < 1e-3 {
        return None;
    }
    // The angle they stand at from the hinge, as the leaf's, and how much of the swing round the
    // hinge they fill.
    let at = along.y.atan2(along.x).to_degrees();
    let half = ((reach + LEAF_HALF.z) / distance).min(1.0).asin().to_degrees();
    let off = degrees - at;
    if off.abs() >= half {
        return None;
    }
    Some(if off >= 0.0 { at + half } else { at - half })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_door_swings_as_plant_lifes_driver() {
        // Frame 1 of plant_life's timeline, and its limits.
        let first = DOOR_OPEN + DOOR_WIND * (0.30 * 0.9f32.sin() + 0.15 * (-0.6f32).sin());
        assert!((door_degrees(DOOR_OPEN, DOOR_WIND, 0.0) - first).abs() < 1e-4);
        assert_eq!(door_degrees(0.0, DOOR_WIND, 3.7), 0.0, "a shut door stays shut");
        assert_eq!(door_degrees(DOOR_MOST_OPEN, DOOR_MOST_WIND, 10.0 / FPS), DOOR_MOST_OPEN);
        // Three whole waves over its 240 frames: the same again after ten seconds.
        assert!((door_degrees(DOOR_OPEN, DOOR_WIND, 1.3) - door_degrees(DOOR_OPEN, DOOR_WIND, 11.3)).abs() < 1e-3);
        let swings = (0..240).map(|f| door_degrees(DOOR_OPEN, DOOR_WIND, f as f32 / FPS));
        let (low, high) = swings.fold((f32::MAX, f32::MIN), |(l, h), d| (l.min(d), h.max(d)));
        assert!(low > 40.0 && high < 76.0 && high - low > 20.0, "{low}..{high}");
    }

    #[test]
    fn the_player_pushes_it_open_and_shut() {
        // The leaf at 58 degrees runs out from the hinge toward (cos 58, -sin 58).
        let toward = |degrees: f32, out: f32| {
            let a = degrees.to_radians();
            Vector3::new(a.cos() * out, 0.0, -a.sin() * out)
        };
        // Clear of it: nothing.
        assert_eq!(pushed_to(58.0, toward(20.0, 0.6), 0.3), None);
        assert_eq!(pushed_to(58.0, toward(58.0, 0.6) + Vector3::new(0.0, 3.0, 0.0), 0.3), None);
        // Walking in from outside, just short of its middle: it opens past them, into the room.
        let opened = pushed_to(58.0, toward(54.0, 0.6), 0.3).expect("pushed");
        assert!(opened > 58.0 && opened < 105.0, "{opened}");
        // From inside the room: it shuts ahead of them.
        let shut = pushed_to(58.0, toward(62.0, 0.6), 0.3).expect("pushed");
        assert!(shut < 58.0, "{shut}");
    }

    #[test]
    fn the_player_takes_hold_of_it_and_pushes_and_pulls_it() {
        let mut door = Door {
            hinge: Handle::NONE,
            body: Handle::NONE,
            collider: Handle::NONE,
            turn: UnitQuaternion::identity(),
            hinge_at: Vector3::zeros(),
            seconds: 0.0,
            open: 30.0,
            degrees: 30.0,
            held: None,
        };
        let middle = |degrees: f32| {
            let a = degrees.to_radians();
            Vector3::new(a.cos() * 0.5, 1.5, -a.sin() * 0.5)
        };
        // Outside (+z), looking at the leaf's middle from 1.5 m: pushing opens it, into the room.
        let eye = Vector3::new(0.2, 1.6, 1.5);
        assert!(!door.grab(eye, -(eye - middle(30.0) + Vector3::new(1.5, 0.0, 0.0)).normalize()), "looking past it");
        assert!(door.grab(eye, (middle(30.0) - eye).normalize()));
        door.drag(40.0);
        assert!((door.open - 40.0).abs() < 1e-4);
        door.drag(-200.0);
        assert_eq!(door.open, 0.0, "pulled shut");
        door.release();
        door.drag(40.0);
        assert_eq!(door.open, 0.0, "let go, it does not move");
        // Inside the room, beyond it: pushing shuts it. Out of reach: no hold.
        let inside = Vector3::new(0.3, 1.6, -1.4);
        door.degrees = 60.0;
        assert!(door.grab(inside, (middle(60.0) - inside).normalize()));
        door.open = 60.0;
        door.drag(40.0);
        assert!((door.open - 50.0).abs() < 1e-4);
        let far = Vector3::new(0.2, 1.6, 4.0);
        assert!(!door.grab(far, (middle(60.0) - far).normalize()));
    }

    #[test]
    fn it_stands_level_and_no_snow_lies_under_its_roof() {
        let terrain = Terrain::new(crate::game::SEED);
        let cabin = terrain.cabin.expect("the default world has its cabin");
        let turn = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), cabin.yaw);
        let (low, high) = FOOTPRINT;
        for (u, v) in [(low.x, low.y), (low.x, high.y), (high.x, low.y), (high.x, high.y), (0.0, 0.0)] {
            let p = cabin.at + (turn * Vector3::new(u, 0.0, v)).xz();
            assert!((terrain.height(p.x, p.y) - cabin.level).abs() < 1e-3, "the ground under it is not level at {p:?}");
        }
        // Over the middle of the room the roof is near its ridge; nothing grows there, and no
        // snow lies there however long it falls.
        let top = cabin.roof_over(cabin.at.x, cabin.at.y).expect("under the roof");
        assert!(top > cabin.level + 4.0, "the roof's top {top} over {}", cabin.level);
        assert!(terrain.bare(cabin.at.x, cabin.at.y, 0.0));
        let corner = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), cabin.yaw) * Vector3::new(3.3, 0.0, -2.7);
        for at in [cabin.at, cabin.at + corner.xz()] {
            let (readiness, _, thickness) = crate::snow::floor_at(&terrain, at.x, at.y, Vector3::y());
            assert!(readiness < 1.0 - 0.98 && thickness == 0.0, "snow under the roof at {at:?}");
        }
        // Past the eaves it falls and lies again.
        let out = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), cabin.yaw) * Vector3::new(0.0, 0.0, -4.0);
        assert!(cabin.roof_over(cabin.at.x + out.x, cabin.at.y + out.z).is_none());
    }
}
