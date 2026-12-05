//! plant_life's wild bee nest (42dfd9e, `assets/props/wild-bee-nest`): four wax combs of a
//! honeybee colony hanging in the open from an oak branch, workers on the comb. Its origin is
//! where its branch piece meets the limb it hangs from, the branch along its x, the combs hanging
//! some 0.32 m below.
//!
//! One hangs in the forest: under a limb of the nearest oak or beech some way from the start, low
//! enough to be seen from the ground - where the limb's underside has room below it for the combs,
//! no branch or leaf of the tree there - its branch piece along the limb, on the limb's underside.
//! It does not sway with the tree: the limb, near the crown's base, hardly moves.

use crate::forest::{SPECIES, Tree};
use fyrox::{
    core::{
        algebra::{UnitQuaternion, Vector3},
        pool::Handle,
    },
    resource::model::{ModelResource, ModelResourceExtension},
    scene::{
        Scene,
        mesh::{
            Mesh,
            buffer::{VertexAttributeUsage, VertexReadTrait},
        },
        node::Node,
    },
};

/// The nest's model.
pub const PATH: &str = "data/props/wild-bee-nest.glb";
/// The trees it may hang from: broad-leaved, with long, level limbs.
const HOSTS: [&str; 2] = ["English oak", "European beech"];
/// How far from the start the tree stands, least and most, in meters: not on top of it, and
/// within a short walk.
const FROM_START: (f32, f32) = (12.0, 70.0);
/// How high the limb is, least and most, in meters (at the tree's size): above head height,
/// within sight.
const HIGH: (f32, f32) = (3.2, 6.5);
/// How far out from the trunk, least and most, in meters: on a limb, clear of the trunk.
const OUT: (f32, f32) = (1.3, 3.8);
/// The room the combs need below the limb: how wide round, and from how far down to how far, in
/// meters - from below the limb's own girth, a limb's sides and a twig's bend staying within it.
const ROOM: (f32, f32, f32) = (0.4, 0.25, 1.0);
/// How far below the limb's underside the nest's origin goes, in meters: its branch piece, some
/// 0.28 m thick about it, sits into the limb.
const INTO_LIMB: f32 = 0.06;

/// Where it hangs: its origin, and its turn about the vertical.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hanging {
    pub at: Vector3<f32>,
    pub yaw: f32,
}

/// Every vertex of `model`'s meshes, in its own space, and whether it is of the bark: a tree's
/// first surface, as plant_life exports them (bark, then leaves).
fn vertices(model: &ModelResource) -> Vec<(Vector3<f32>, bool)> {
    let model = model.data_ref();
    let graph = &model.get_scene().graph;
    let mut all = Vec::new();
    for mesh in graph.linear_iter().filter_map(|node| node.cast::<Mesh>()) {
        for (index, surface) in mesh.surfaces().iter().enumerate() {
            let bark = index == 0;
            let data = surface.data();
            let data = data.data_ref();
            all.extend(
                data.vertex_buffer
                    .iter()
                    .filter_map(|v| v.read_3_f32(VertexAttributeUsage::Position).ok())
                    .map(|p| (p, bark)),
            );
        }
    }
    all
}

/// The lowest place on `points` (a tree's, in its own space, and whether each is bark) at
/// `scale` for the nest to hang from, if any: a bark vertex on a limb's underside with room below.
pub fn limb(points: &[(Vector3<f32>, bool)], scale: f32) -> Option<Vector3<f32>> {
    let mut candidates: Vec<Vector3<f32>> = points
        .iter()
        .filter(|(p, bark)| {
            let out = (p.x * p.x + p.z * p.z).sqrt() * scale;
            *bark && (HIGH.0..HIGH.1).contains(&(p.y * scale)) && (OUT.0..OUT.1).contains(&out)
        })
        .map(|(p, _)| *p)
        .collect();
    candidates.sort_by(|a, b| a.y.total_cmp(&b.y));
    candidates.into_iter().find(|c| {
        points.iter().all(|(p, _)| {
            let across = ((p.x - c.x).powi(2) + (p.z - c.z).powi(2)).sqrt() * scale;
            let below = (c.y - p.y) * scale;
            across > ROOM.0 || !(ROOM.1..ROOM.2).contains(&below)
        })
    })
}

/// Where in the forest it hangs, if any tree has room: `trees` as laid out, and `models` the
/// species' full models, in the order of [`SPECIES`].
pub fn place(trees: &[Tree], models: &[ModelResource]) -> Option<Hanging> {
    let mut hosts: Vec<&Tree> = trees
        .iter()
        .filter(|t| HOSTS.contains(&SPECIES[t.species].name) && models.get(t.species).is_some_and(|m| m.is_ok()))
        .filter(|t| (FROM_START.0..FROM_START.1).contains(&t.position.xz().norm()))
        .collect();
    hosts.sort_by(|a, b| a.position.xz().norm().total_cmp(&b.position.xz().norm()));
    let mut points: Vec<Option<Vec<(Vector3<f32>, bool)>>> = vec![None; SPECIES.len()];
    for tree in hosts {
        let points = points[tree.species].get_or_insert_with(|| vertices(&models[tree.species]));
        let Some(limb) = limb(points, tree.scale) else {
            continue;
        };
        let turn = UnitQuaternion::from_axis_angle(&Vector3::y_axis(), tree.yaw);
        let at = tree.position + turn * (limb * tree.scale) - Vector3::new(0.0, INTO_LIMB, 0.0);
        // Its branch piece along the limb: out from the trunk.
        let outward = turn * Vector3::new(limb.x, 0.0, limb.z);
        return Some(Hanging { at, yaw: (-outward.z).atan2(outward.x) });
    }
    None
}

impl Hanging {
    /// Puts the nest, `model`, into `scene` where it hangs.
    pub fn hang(&self, scene: &mut Scene, model: &ModelResource) -> Handle<Node> {
        let root = model.instantiate(scene);
        scene.graph[root]
            .local_transform_mut()
            .set_position(self.at)
            .set_rotation(UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw));
        root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hangs_under_a_limb_with_room_below() {
        // A trunk up the middle, and a level limb out along +x at 4 m, its underside at 3.9.
        let mut points: Vec<(Vector3<f32>, bool)> = (0..80).map(|i| (Vector3::new(0.0, i as f32 * 0.1, 0.0), true)).collect();
        for i in 0..30 {
            let x = i as f32 * 0.1;
            points.push((Vector3::new(x, 4.0, 0.0), true));
            points.push((Vector3::new(x, 3.9, 0.0), true));
        }
        // And leaves hanging below the limb's far end.
        points.push((Vector3::new(2.8, 3.4, 0.0), false));
        let limb = limb(&points, 1.0).expect("room under the limb");
        assert_eq!(limb.y, 3.9);
        assert!((1.3..2.3).contains(&limb.x), "{limb:?}");
    }
}
