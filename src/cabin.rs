//! plant_life's woodland cabin (aea4f9c, `environments/woodland-cabin`): a hewn-log cabin on a
//! fieldstone footing, a shingled roof, a fireplace and chimney, its door standing open.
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

use crate::{random::Random, terrain::Terrain};
use fyrox::{
    core::algebra::{UnitQuaternion, Vector2, Vector3, Vector4},
    graph::SceneGraph,
    resource::model::{ModelResource, ModelResourceExtension},
    scene::{
        Scene,
        base::BaseBuilder,
        collider::{ColliderBuilder, ColliderShape, GeometrySource},
        graph::Graph,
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
        let meshes: Vec<Handle<Node>> =
            graph.traverse_handle_iter(root).filter(|&h| graph[h].cast::<Mesh>().is_some()).collect();
        let collider = ColliderBuilder::new(BaseBuilder::new())
            .with_shape(ColliderShape::trimesh(meshes.into_iter().map(GeometrySource).collect()))
            .build(graph);
        RigidBodyBuilder::new(BaseBuilder::new().with_name("Cabin walls").with_child(collider))
            .with_body_type(RigidBodyType::Static)
            .build(graph);
        root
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

#[cfg(test)]
mod tests {
    use super::*;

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
