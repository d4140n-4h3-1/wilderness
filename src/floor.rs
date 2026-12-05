//! The forest floor: shrubs, ferns, grasses, wildflowers and granite rocks, among the trees.
//!
//! Fallen sticks lie under the trees, as plant_life's notes place them: mostly bare, some with
//! dry leaves still on, more of those under the broad-leaved trees than the conifers ([`STICKS`]).
//!
//! Each kind grows where it would: heather, grasses, poppies and broom in the glades; bilberry,
//! hard fern, wood sorrel and wood melick in the shade of the thickets; bracken and bluebells in
//! both. Plants of a kind gather in patches, as they spread, and the floor is thicker in the open
//! than under a dark canopy. Rocks lie scattered, and crowd together in a few stony places.
//!
//! The floor is laid out whole, from the seed, in square chunks; but a plant is put into the
//! scene only while the player is near enough to see it, and taken out again once left behind,
//! so that walking across the forest never piles up more plants than can be seen. How near
//! depends on its height: a hawthorn shows from far off, a tuft of fescue only from a few steps.
//! The models are detailed, thousands of triangles to a tuft, so this keeps the floor's share of
//! the frame small. Plants too low to cast a shadow worth tracing cast none.
//!
//! Over the soil between, a carpet of low growth - plant_life's woodland grass cards mostly, and
//! among them grasses, sorrel, heather and ferns, [`COVER`] -
//! grows thicker still, but only near the player: each tuft shows within
//! 4.5, 7 or 10 m of them ([`COVER_BANDS`]), more of them the nearer, so the carpet is whole
//! underfoot and thins out to the floor's own plants a few steps off, rather than ending at a line.
//! It casts no shadow: a carpet's shadows hardly show, and tracing them cost the most of it. The
//! grass cards sway in the wind, their clumps bent whole; the heavier tufts among them stand still
//! (see [`COVER_SWAYS`]), bending thousands of triangles of each every frame too dear.

use crate::{
    forest::{self, Thicket, Tree},
    terrain::Terrain,
    models::{Prepared, mesh_of},
    random::{Noise, Random, smoothstep},
    wind::{self, Profile, Sway, Wind},
};
use fyrox::{
    core::{
        algebra::{UnitQuaternion, Vector2, Vector3},
        pool::Handle,
    },
    fxhash::FxHashMap,
    graph::SceneGraph,
    resource::model::{ModelResource, ModelResourceExtension},
    scene::{
        Scene,
        base::BaseBuilder,
        collider::{ColliderBuilder, ColliderShape},
        graph::Graph,
        node::Node,
        pivot::PivotBuilder,
        rigidbody::{RigidBodyBuilder, RigidBodyType},
        transform::TransformBuilder,
    },
};

/// A kind of plant or rock on the forest floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Kind {
    pub name: &'static str,
    /// Its model.
    pub path: &'static str,
    /// How it sways, if it does.
    pub wind: Option<Profile>,
    /// How tall it is, in meters, at the model's size: how far off it is seen from.
    pub height: f32,
    /// How common it is in the open and in deep shade, against the others.
    pub open: f32,
    pub shade: f32,
    /// How wide its patches are, roughly, in meters.
    pub patch: f32,
    /// The range of its size, as a scale of the model.
    pub scale: (f32, f32),
    /// How far it spreads from where it stands, in meters, at the model's size.
    pub radius: f32,
}

const fn plant(
    name: &'static str,
    path: &'static str,
    wind: Profile,
    height: f32,
    (open, shade): (f32, f32),
    patch: f32,
    scale: (f32, f32),
    radius: f32,
) -> Kind {
    Kind {
        name,
        path,
        wind: Some(wind),
        height,
        open,
        shade,
        patch,
        scale,
        radius,
    }
}

/// Every plant of the forest floor.
pub const PLANTS: [Kind; 24] = [
    plant("Bilberry", "data/plants/bilberry.glb", wind::SHRUB, 0.67, (1.0, 5.0), 10.0, (0.7, 1.3), 0.38),
    plant("Common heather", "data/plants/common-heather.glb", wind::SHRUB, 0.6, (3.0, 0.3), 12.0, (0.7, 1.3), 0.5),
    plant("Common broom", "data/plants/common-broom.glb", wind::SHRUB, 1.9, (0.8, 0.05), 18.0, (0.7, 1.2), 1.1),
    plant("Common hawthorn", "data/plants/common-hawthorn.glb", wind::SHRUB, 2.8, (0.5, 0.15), 25.0, (0.7, 1.2), 1.4),
    plant("Dog rose", "data/plants/dog-rose.glb", wind::SHRUB, 1.95, (0.5, 0.1), 20.0, (0.7, 1.15), 1.3),
    plant("Burnet rose", "data/plants/burnet-rose.glb", wind::SHRUB, 0.87, (0.7, 0.05), 15.0, (0.7, 1.2), 0.85),
    plant("Bracken", "data/plants/bracken.glb", wind::FERN, 0.92, (4.0, 1.2), 14.0, (0.8, 1.4), 0.6),
    plant("Hard fern", "data/plants/hard-fern.glb", wind::FERN, 0.45, (0.4, 3.0), 8.0, (0.8, 1.3), 0.45),
    plant("Sheep fescue", "data/plants/sheep-fescue.glb", wind::GRASS, 0.35, (6.0, 0.8), 9.0, (0.8, 1.3), 0.27),
    plant("Tufted hairgrass", "data/plants/tufted-hairgrass.glb", wind::GRASS, 0.96, (3.0, 1.2), 11.0, (0.8, 1.25), 0.3),
    plant("Wood melick", "data/plants/wood-melick.glb", wind::GRASS, 0.52, (1.0, 4.0), 9.0, (0.8, 1.3), 0.3),
    plant("Meadow foxtail", "data/plants/meadow-foxtail.glb", wind::GRASS, 0.82, (4.0, 0.2), 10.0, (0.8, 1.2), 0.3),
    plant("Foxglove", "data/plants/foxglove.glb", wind::WILDFLOWER, 1.49, (1.2, 0.4), 12.0, (0.8, 1.2), 0.33),
    plant("Wood sorrel", "data/plants/wood-sorrel.glb", wind::WILDFLOWER, 0.19, (0.2, 3.0), 6.0, (0.9, 1.4), 0.2),
    plant("Oxeye daisy", "data/plants/oxeye-daisy.glb", wind::WILDFLOWER, 0.55, (2.0, 0.1), 9.0, (0.9, 1.2), 0.22),
    plant("English bluebell", "data/plants/english-bluebell.glb", wind::WILDFLOWER, 0.41, (0.6, 2.0), 8.0, (0.9, 1.3), 0.3),
    plant("Common poppy", "data/plants/common-poppy.glb", wind::WILDFLOWER, 0.68, (1.0, 0.0), 10.0, (0.9, 1.2), 0.3),
    // plant_life d663464: wild garlic carpets the shade of broad-leaved woods in spring.
    plant("Wild garlic", "data/plants/wild-garlic.glb", wind::WILDFLOWER, 0.41, (0.1, 2.2), 12.0, (0.85, 1.25), 0.25),
    // plant_life's woodland grass cards: clumps of three crossed cards, six triangles each, for
    // covering bare soil. They grow in the ground cover alone (see [`COVER`]), so none here.
    plant("Woodland grass carpet", "data/plants/woodland-grass-carpet.glb", wind::GRASS, 0.20, (0.0, 0.0), 6.0, (0.8, 1.25), 0.32),
    plant("Woodland grass fescue", "data/plants/woodland-grass-fescue.glb", wind::GRASS, 0.29, (0.0, 0.0), 5.0, (0.8, 1.2), 0.26),
    plant("Woodland grass bank", "data/plants/woodland-grass-bank.glb", wind::GRASS, 0.38, (0.0, 0.0), 7.0, (0.8, 1.2), 0.36),
    // plant_life's stream-bank grasses: they grow along the channels' banks alone (see
    // [`BANK_GRASSES`]), so none here.
    plant("Floating sweet-grass", "data/plants/floating-sweet-grass.glb", wind::GRASS, 0.46, (0.0, 0.0), 6.0, (0.72, 1.02), 0.5),
    plant("Creeping bent", "data/plants/creeping-bent.glb", wind::GRASS, 0.23, (0.0, 0.0), 6.0, (0.65, 1.25), 0.42),
    // plant_life d663464's stream-bank herb, among them.
    plant("Water mint", "data/plants/water-mint.glb", wind::WILDFLOWER, 0.50, (0.0, 0.0), 6.0, (0.75, 1.15), 0.3),
];

/// A kind of rock, and the box the player bumps into, if any: its half extents at the model's
/// size, and how much of its height is sunk into the ground.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rock {
    pub kind: Kind,
    pub solid: Option<Vector3<f32>>,
    pub sink: f32,
}

const fn rock(name: &'static str, path: &'static str, height: f32, scale: (f32, f32), radius: f32) -> Kind {
    Kind {
        name,
        path,
        wind: None,
        height,
        open: 1.0,
        shade: 1.0,
        patch: 1.0,
        scale,
        radius,
    }
}

/// Every kind of rock.
pub const ROCKS: [Rock; 3] = [
    Rock {
        kind: rock("Granite boulder", "data/rocks/granite-boulder.glb", 0.95, (0.8, 2.6), 0.45),
        solid: Some(Vector3::new(0.4, 0.475, 0.32)),
        sink: 0.15,
    },
    Rock {
        kind: rock("Granite slab", "data/rocks/granite-slab.glb", 0.32, (0.8, 2.2), 0.66),
        solid: Some(Vector3::new(0.6, 0.16, 0.34)),
        sink: 0.1,
    },
    Rock {
        kind: rock("Granite cobble", "data/rocks/granite-cobble.glb", 0.18, (0.6, 1.8), 0.16),
        solid: None,
        sink: 0.2,
    },
];

/// A fallen stick: still, lying flat, for the player to step over. Its height stands for how far
/// off it is seen - a share of its length, as it lies - and casts no shadow.
const fn stick(name: &'static str, path: &'static str, length: f32) -> Kind {
    Kind {
        name,
        path,
        wind: None,
        height: 0.4 * length,
        open: 0.0,
        shade: 0.0,
        patch: 1.0,
        scale: (0.85, 1.15),
        radius: 0.5 * length,
    }
}

/// plant_life's fallen sticks (CC0): bare and with dry leaves, twigs and forks.
pub const STICKS: [Kind; 4] = [
    stick("Bare twig", "data/props/fallen-bare-twig.glb", 0.52),
    stick("Bare fork", "data/props/fallen-bare-fork.glb", 0.92),
    stick("Leafy twig", "data/props/fallen-leafy-twig.glb", 0.63),
    stick("Leafy fork", "data/props/fallen-leafy-fork.glb", 1.20),
];
/// How many sticks lie under a tree, at most; and the share of them with leaves still on, under a
/// broad-leaved tree and under a conifer.
const STICKS_PER_TREE: u32 = 3;
const LEAFY_UNDER: (f32, f32) = (0.3, 0.08);

/// Every kind on the floor, plants, then rocks, then sticks: what [`Placement::kind`] counts
/// through.
pub fn kinds() -> impl Iterator<Item = &'static Kind> {
    PLANTS.iter().chain(ROCKS.iter().map(|rock| &rock.kind)).chain(STICKS.iter())
}

/// How wide a chunk is, in meters: small, so that the nearest band, of the smallest plants,
/// reaches little further than it should; and a whole share of the traced shadows' batches of
/// still meshes, so that a chunk coming or going puts only one of them together again.
const CHUNK: f32 = 8.0;
/// How far off a plant is seen, in meters for each meter of its height, and no nearer or
/// further than this.
const REACH_PER_HEIGHT: f32 = 36.0;
const REACH: (f32, f32) = (10.0, 75.0);
/// The distances plants are put into the scene within, in meters, each plant at the first not
/// short of its reach: the plants of a chunk come and go together, a band at a time. The first
/// [`COVER_BANDS`] are the ground cover's alone.
const BANDS: [f32; 8] = [4.5, 7.0, 10.0, 12.0, 20.0, 32.0, 48.0, 75.0];
/// The nearest of the [`BANDS`] the floor's own plants show in: the ground cover's are nearer.
const NEAREST_PLANTS: f32 = 12.0;
/// How many of the [`BANDS`] the ground cover grows in, nearest first, and the share of it in
/// each: the most underfoot, fewer further off.
const COVER_BANDS: usize = 3;
const COVER_SHARES: [f32; COVER_BANDS] = [0.5, 0.3, 0.2];
/// How many of the cover's bands, nearest first, its kinds that do not sway everywhere (see
/// [`Cover::sways`]) sway in; past them they stand still. None:
/// a tuft swaying is bent anew every frame, for Yoctite to draw and for Candelite's rays and the
/// shadows' to trace - swaying in the nearest band alone took the frame from about 11 ms of the
/// GPU's to 14, all of it to 17 (30 FPS). Standing still, the carpet costs under a millisecond,
/// and the floor's own plants in it - bracken, bilberry, bluebells - still sway.
const COVER_SWAYS: usize = 0;
/// A kind of the ground cover: how common it is in the open, in deep shade and on the damp ground
/// by the water, against the others; its size, as a share of its kind's; and whether it sways in
/// the wind wherever it shows.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cover {
    name: &'static str,
    open: f32,
    shade: f32,
    damp: f32,
    scale: f32,
    sways: bool,
}

/// The ground cover's kinds: low, as thick as a carpet, and light. Mostly plant_life's woodland
/// grass cards - six triangles a clump, the carpet the most of them, fine fescue through it, and
/// the taller bank grass by the water, as their notes place them - and among them, fewer, the
/// lightest of the floor's own plants, a few thousand triangles a tuft at most, drawn whole so
/// near. Bilberry (7,600) and bluebells (5,000) stay the floor's own: in the carpet they took the
/// frame past 60 FPS's. Each keeps clear of trunks, rocks and the water as the rest of the floor.
const COVER: [Cover; 9] = [
    Cover { name: "Woodland grass carpet", open: 6.0, shade: 3.0, damp: 0.0, scale: 1.0, sways: true },
    Cover { name: "Woodland grass fescue", open: 3.0, shade: 1.2, damp: 0.0, scale: 1.0, sways: true },
    Cover { name: "Woodland grass bank", open: 0.3, shade: 0.2, damp: 8.0, scale: 1.0, sways: true },
    Cover { name: "Sheep fescue", open: 0.8, shade: 0.1, damp: 0.0, scale: 0.8, sways: false },
    Cover { name: "Tufted hairgrass", open: 0.4, shade: 0.2, damp: 0.5, scale: 0.8, sways: false },
    Cover { name: "Wood melick", open: 0.1, shade: 0.8, damp: 0.0, scale: 0.8, sways: false },
    Cover { name: "Wood sorrel", open: 0.05, shade: 0.8, damp: 0.0, scale: 0.8, sways: false },
    Cover { name: "Common heather", open: 0.6, shade: 0.05, damp: 0.0, scale: 0.8, sways: false },
    Cover { name: "Hard fern", open: 0.05, shade: 0.6, damp: 0.4, scale: 0.8, sways: false },
];
/// How near the water, in meters, the ground counts as damp, for the bank grass.
const DAMP: f32 = 2.5;
/// The grasses along the channels' banks, as plant_life's notes and the Birch Glade place them:
/// each kind, how far past the waterline it grows, least and most, in meters (negative: in the
/// water), the range of its size, and about how far apart along the bank. Floating sweet-grass
/// where the water is only a few centimeters deep ([`SHALLOW`]), its blades trailing on it;
/// creeping bent in broken mats on the mud just above the waterline; and tufted hairgrass's
/// taller tussocks scattered along the damp upper edge. And plant_life d663464's water mint, a
/// stream-bank herb, in clumps at the water's very edge.
const BANK_GRASSES: [(&str, (f32, f32), (f32, f32), f32); 4] = [
    ("Floating sweet-grass", (-0.30, -0.025), (0.72, 1.02), 0.55),
    ("Creeping bent", (0.12, 0.46), (0.65, 1.25), 0.35),
    ("Tufted hairgrass", (0.43, 1.05), (0.52, 0.94), 0.94),
    ("Water mint", (0.0, 0.40), (0.75, 1.15), 1.3),
];
/// How deep the water floating sweet-grass grows in, least and most, in meters: the deeper runs
/// and the crossings stay open.
const SHALLOW: (f32, f32) = (0.005, 0.12);
/// How many tufts of ground cover grow on a square meter at most: of the floor's own plants, and of
/// the grass cards (see [`Cover::sways`]), which grow apart, as thick as each can be. Of the floor's
/// own plants, twice 2 took Yoctite's drawing from 2.5 ms to 5.4, the frame past 60 FPS's; the
/// cards, six triangles a clump, grow as plant_life's notes have them, a third of a meter or so
/// apart.
const MOST_COVER: f32 = 2.0;
const MOST_CARDS: f32 = 8.0;
/// How far from the water's edge plants keep, in meters; and the share of rocks that may lie in
/// the water.
const PLANTS_OFF_WATER: f32 = 0.1;
const ROCKS_IN_WATER: f32 = 0.25;
/// About how many meters of river there are to each boulder standing in it.
const RIVER_BOULDER_EVERY: f32 = 30.0;
/// How much further than its band a plant is taken out again, in meters: walking back and forth
/// over the line does not put it in and take it out over and over.
const LINGER: f32 = 6.0;
/// Between these distances from the player, in meters, a floor plant's sway fades out; past them
/// it stands still. Too small to see that far off, the sway of thousands of plants was posed
/// every update - and every one of them bent again for the renderer and the shadows.
const SWAY: (f32, f32) = (25.0, 40.0);
/// How many plants and rocks are put into the scene in a frame, at most, walking about.
const SPAWNS_PER_FRAME: usize = 400;
/// Lower than this, in meters, a plant casts no shadow: with traced shadows, and with shadow
/// maps, which draw every caster again for each of the sun's maps.
const SHADOW_HEIGHT: (f32, f32) = (0.5, 1.2);
/// How many plants grow on a square meter at most, in a lush glade.
const MOST_PLANTS: f32 = 2.4;
/// How many rocks lie on a square meter at most, in the stoniest place.
const MOST_ROCKS: f32 = 0.07;

/// A plant or rock on the floor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Which of [`kinds`] it is.
    pub kind: usize,
    pub position: Vector3<f32>,
    pub yaw: f32,
    pub scale: f32,
    /// How much of the wind reaches it.
    pub shelter: f32,
    /// For ground cover, which of the first [`COVER_BANDS`] it shows in; [`None`] for the rest,
    /// which show by their height.
    pub cover: Option<usize>,
}

impl Placement {
    pub fn kind(&self) -> &'static Kind {
        kinds().nth(self.kind).unwrap()
    }

    /// How tall it stands, in meters.
    fn height(&self) -> f32 {
        self.kind().height * self.scale
    }

    /// Which of the [`BANDS`] it comes and goes in: the ground cover's own, or the first past
    /// those not short of its reach.
    fn band(&self) -> usize {
        if let Some(band) = self.cover {
            return band;
        }
        let reach = (REACH_PER_HEIGHT * self.height()).clamp(REACH.0, REACH.1);
        let reach = (reach * 0.85).max(NEAREST_PLANTS);
        BANDS.iter().position(|band| *band >= reach).unwrap_or(BANDS.len() - 1)
    }

    fn rock(&self) -> Option<&'static Rock> {
        self.kind.checked_sub(PLANTS.len()).and_then(|i| ROCKS.get(i))
    }
}

/// How tall the tallest of `placements` stands: what a band of a chunk's plants is drawn at the
/// detail of.
fn chunk_height(placements: &[Placement]) -> f32 {
    placements.iter().map(Placement::height).fold(0.0, f32::max)
}

/// One chunk of the floor: its plants and rocks, by band, and those in the scene.
#[derive(Debug, Default, PartialEq)]
struct Chunk {
    middle: Vector2<f32>,
    placements: Vec<Placement>,
    bands: [Vec<Placement>; BANDS.len()],
    spawned: [Option<Spawned>; BANDS.len()],
}

/// A band of a chunk's plants in the scene.
#[derive(Debug, PartialEq)]
struct Spawned {
    root: Handle<Node>,
    /// The level of detail its plants are drawn at (see `lod.rs`), and the tallest's height.
    level: usize,
    height: f32,
    sways: Vec<Sway>,
    /// Each plant or rock: its copy, how tall it stands, where (x and z), and its sway's index,
    /// if it sways; and whether the snow covers it whole, hidden.
    plants: Vec<(Handle<Node>, f32, Vector2<f32>, Option<usize>)>,
    buried: Vec<bool>,
    /// Whether each of the sways is of a plant buried.
    still: Vec<bool>,
    /// The snow's hours it was last looked at under.
    snow_seen: Option<f32>,
}

/// The whole forest floor.
#[derive(Debug, PartialEq)]
pub struct Floor {
    chunks: Vec<Chunk>,
    /// Every kind's model, in the order of [`kinds`], all loaded, and its surfaces seen from
    /// both sides.
    models: Vec<ModelResource>,
    double_sided: Vec<Vec<bool>>,
    /// Each kind's distance models, from plant_life's first down, with their surfaces seen from
    /// both sides: none for a kind without (see `lod.rs`).
    lods: Vec<Vec<(ModelResource, Vec<bool>)>>,
    /// Swaying the plants, with their own randomness.
    wind: bool,
    random: Random,
}

impl Floor {
    /// Lays out the floor among `trees`, on `terrain`'s ground and out of its water. The same
    /// seed lays out the same floor.
    pub fn lay_out(
        seed: u64,
        terrain: &Terrain,
        trees: &[Tree],
        models: Vec<ModelResource>,
        double_sided: Vec<Vec<bool>>,
        wind: bool,
    ) -> Self {
        Self {
            chunks: lay_out(seed, terrain, trees, !crate::grass_grows()),
            lods: vec![Vec::new(); models.len()],
            models,
            double_sided,
            wind,
            random: Random::for_place(seed, 0xf1, 0x00),
        }
    }

    /// Gives the kinds their distance models (see [`Self::lods`]), in the order of [`kinds`].
    pub fn set_lods(&mut self, lods: Vec<Vec<(ModelResource, Vec<bool>)>>) {
        self.lods = lods;
        self.lods.resize(self.models.len(), Vec::new());
    }

    /// Leaves out the kinds whose models did not load.
    pub fn retain_loaded(&mut self) {
        let models = self.models.clone();
        self.retain(|p| models[p.kind].is_ok());
    }

    /// Keeps only the plants and rocks `keep` says to.
    pub fn retain(&mut self, keep: impl Fn(&Placement) -> bool) {
        for chunk in &mut self.chunks {
            chunk.placements.retain(&keep);
            for band in &mut chunk.bands {
                band.retain(&keep);
            }
        }
    }

    /// How many plants and rocks there are, everywhere.
    pub fn len(&self) -> usize {
        self.chunks.iter().map(|c| c.placements.len()).sum()
    }

    /// A static body with a collider for every rock big enough to bump into.
    pub fn build_rocks(&self, graph: &mut Graph) -> Handle<Node> {
        let mut body = BaseBuilder::new().with_name("Rocks");
        for placement in self.chunks.iter().flat_map(|c| &c.placements) {
            let Some((rock, solid)) = placement.rock().and_then(|r| Some((r, r.solid?))) else {
                continue;
            };
            let half = solid * placement.scale;
            let height = 2.0 * half.y;
            let collider = ColliderBuilder::new(
                BaseBuilder::new().with_local_transform(
                    TransformBuilder::new()
                        .with_local_position(placement.position + Vector3::new(0.0, half.y - rock.sink * height, 0.0))
                        .with_local_rotation(UnitQuaternion::from_axis_angle(&Vector3::y_axis(), placement.yaw))
                        .build(),
                ),
            )
            .with_shape(ColliderShape::cuboid(half.x, half.y, half.z))
            .build(graph);
            body = body.with_child(collider);
        }
        RigidBodyBuilder::new(body)
            .with_body_type(RigidBodyType::Static)
            .build(graph)
            .to_base()
    }

    /// The rocks' bounds, least corner and most: their solid shapes' (as `build_rocks` makes
    /// them, turned with them), or for a cobble, which has none, its spread and height. For the
    /// water to ripple round those that stand in it.
    pub fn rock_bounds(&self) -> Vec<(Vector3<f32>, Vector3<f32>)> {
        self.chunks
            .iter()
            .flat_map(|c| &c.placements)
            .filter_map(|placement| {
                let rock = placement.rock()?;
                let (sin, cos) = (placement.yaw.sin().abs(), placement.yaw.cos().abs());
                let (half, bottom) = match rock.solid {
                    Some(solid) => {
                        let half = solid * placement.scale;
                        (Vector3::new(cos * half.x + sin * half.z, half.y, sin * half.x + cos * half.z), -rock.sink * 2.0 * half.y)
                    }
                    None => {
                        let (radius, height) = (rock.kind.radius * placement.scale, rock.kind.height * placement.scale);
                        (Vector3::new(radius, 0.5 * height, radius), -rock.sink * height)
                    }
                };
                let low = placement.position + Vector3::new(-half.x, bottom, -half.z);
                Some((low, low + Vector3::new(2.0 * half.x, 2.0 * half.y, 2.0 * half.z)))
            })
            .collect()
    }

    /// Puts the plants near enough `player` into the scene and takes far ones out (at most a
    /// few hundred a frame, unless `all`), and sways those in it. Unless `detailed` (Yoctite
    /// drawing them), a band of a chunk's plants is drawn at the level of detail its tallest
    /// needs from the player, put in again as that changes. Returns the roots of those put in.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        scene: &mut Scene,
        prepared: &mut Prepared,
        player: Vector3<f32>,
        wind: &Wind,
        dt: f32,
        all: bool,
        detailed: bool,
    ) -> Vec<Handle<Node>> {
        let distance = |chunk: &Chunk| {
            let d = (chunk.middle - player.xz()).abs() - Vector2::repeat(CHUNK / 2.0);
            d.sup(&Vector2::zeros()).norm()
        };
        // Nearest first, by how far inside its band each is.
        let mut wanted: Vec<(f32, usize, usize)> = Vec::new();
        for (index, chunk) in self.chunks.iter().enumerate() {
            let d = distance(chunk);
            for (band, reach) in BANDS.iter().enumerate() {
                if d < *reach && chunk.spawned[band].is_none() && !chunk.bands[band].is_empty() {
                    wanted.push((d / reach, index, band));
                }
            }
        }
        wanted.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut planted = Vec::new();
        let mut budget = if all { usize::MAX } else { SPAWNS_PER_FRAME };
        for (_, index, band) in wanted {
            let count = self.chunks[index].bands[band].len();
            if count > budget {
                break;
            }
            budget -= count;
            let level = if detailed { 0 } else { crate::lod::level(0, chunk_height(&self.chunks[index].bands[band]), distance(&self.chunks[index])) };
            let spawned = self.spawn(scene, prepared, index, band, level);
            planted.push(spawned.root);
            self.chunks[index].spawned[band] = Some(spawned);
        }
        // Those whose level of detail has changed, put in again at the new one, the nearest
        // first, while the budget lasts.
        let mut relevel: Vec<(f32, usize, usize, usize)> = Vec::new();
        for (index, chunk) in self.chunks.iter().enumerate() {
            let d = distance(chunk);
            for (band, group) in chunk.spawned.iter().enumerate() {
                let Some(group) = group else {
                    continue;
                };
                let level = if detailed { 0 } else { crate::lod::level(group.level, group.height, d) };
                // A band of rocks alone, say, has nothing else to draw.
                let has_lods = || chunk.bands[band].iter().any(|p| !self.lods[p.kind].is_empty());
                if level != group.level && has_lods() {
                    relevel.push((d, index, band, level));
                }
            }
        }
        relevel.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, index, band, level) in relevel {
            let count = self.chunks[index].bands[band].len();
            if count > budget {
                break;
            }
            budget -= count;
            let spawned = self.spawn(scene, prepared, index, band, level);
            planted.push(spawned.root);
            if let Some(old) = self.chunks[index].spawned[band].replace(spawned) {
                scene.graph.remove_node(old.root);
            }
        }

        let graph = &mut scene.graph;
        for chunk in &mut self.chunks {
            let d = distance(chunk);
            for (band, spawned) in chunk.spawned.iter_mut().enumerate() {
                let Some(group) = spawned else {
                    continue;
                };
                if d > BANDS[band] + LINGER {
                    graph.remove_node(group.root);
                    *spawned = None;
                    continue;
                }
                for (sway, &still) in group.sways.iter_mut().zip(&group.still) {
                    if still {
                        continue;
                    }
                    let distance = (sway.at() - player.xz()).norm();
                    let shown = 1.0 - crate::random::smoothstep(SWAY.0, SWAY.1, distance);
                    sway.update(wind, dt, graph, shown, wind::detail_at(distance), wind::every_at(distance));
                }
            }
        }
        planted
    }

    /// How many plants and rocks are in the scene.
    pub fn spawned(&self) -> usize {
        self.chunks
            .iter()
            .flat_map(|c| c.spawned.iter().zip(&c.bands))
            .filter(|(spawned, _)| spawned.is_some())
            .map(|(_, band)| band.len())
            .sum()
    }

    fn spawn(&mut self, scene: &mut Scene, prepared: &mut Prepared, index: usize, band: usize, level: usize) -> Spawned {
        let chunk = &self.chunks[index];
        let mut roots = Vec::new();
        let mut sways = Vec::new();
        let mut plants = Vec::new();
        for placement in &chunk.bands[band] {
            let kind = placement.kind();
            // At its level of detail, if its kind has distance models; the nearest it has, if not
            // that many.
            let lods = &self.lods[placement.kind];
            let (model, double_sided) = match level.min(lods.len()) {
                0 => (&self.models[placement.kind], &self.double_sided[placement.kind]),
                level => {
                    let (model, double_sided) = &lods[level - 1];
                    (model, double_sided)
                }
            };
            let root = model.instantiate(scene);
            let graph = &mut scene.graph;
            let sink = placement.rock().map_or(0.0, |rock| rock.sink * placement.height());
            graph[root]
                .local_transform_mut()
                .set_position(placement.position - Vector3::new(0.0, sink, 0.0))
                .set_rotation(UnitQuaternion::from_axis_angle(&Vector3::y_axis(), placement.yaw))
                .set_scale(Vector3::repeat(placement.scale));
            prepared.prepare(graph, root, double_sided, self.wind);
            let shadow_height = if crate::traced_shadows() { SHADOW_HEIGHT.0 } else { SHADOW_HEIGHT.1 };
            if placement.height() < shadow_height || placement.cover.is_some() {
                let nodes: Vec<Handle<Node>> = graph.traverse_handle_iter(root).collect();
                for node in nodes {
                    graph[node].set_cast_shadows(false);
                }
            }
            // Of the ground cover, the grass cards sway - six triangles a clump, bent cheaply -
            // and the other tufts only in its first COVER_SWAYS bands.
            let swaying = placement.cover.is_none_or(|band| band < COVER_SWAYS)
                || COVER.iter().any(|cover| cover.sways && cover.name == kind.name);
            let swayed = sways.len();
            if let (true, Some(profile), true) = (self.wind, kind.wind, swaying) {
                sways.extend(mesh_of(graph, root).and_then(|mesh| {
                    Sway::new(
                        graph,
                        mesh,
                        placement.position,
                        placement.yaw,
                        profile,
                        placement.shelter,
                        &mut self.random,
                    )
                }));
            }
            plants.push((root, placement.height(), placement.position.xz(), (sways.len() > swayed).then_some(swayed)));
            roots.push(root);
        }
        let graph = &mut scene.graph;
        let root = PivotBuilder::new(roots.into_iter().fold(BaseBuilder::new().with_name("Floor"), BaseBuilder::with_child))
            .build(graph)
            .to_base();
        let buried = vec![false; plants.len()];
        let still = vec![false; sways.len()];
        let height = chunk_height(&self.chunks[index].bands[band]);
        Spawned { root, level, height, sways, plants, buried, still, snow_seen: None }
    }

    /// Hides the plants and rocks in the scene that the snow covers whole - `depth` how high its
    /// surface is over the ground at a place (x, z), `hours` how much has fallen - and shows them
    /// again as it melts: those it covers are neither drawn nor swayed. Looks again only at
    /// those put in since, or all of them when the snow has changed.
    pub fn bury(&mut self, graph: &mut Graph, hours: f32, depth: impl Fn(f32, f32) -> f32) {
        for chunk in &mut self.chunks {
            for group in chunk.spawned.iter_mut().flatten() {
                if group.snow_seen == Some(hours) {
                    continue;
                }
                group.snow_seen = Some(hours);
                for (k, &(root, height, at, sway)) in group.plants.iter().enumerate() {
                    let buried = hours > 0.0 && depth(at.x, at.y) >= height;
                    if buried != group.buried[k] {
                        group.buried[k] = buried;
                        graph[root].set_visibility(!buried);
                        if let Some(sway) = sway {
                            group.still[sway] = buried;
                        }
                    }
                }
            }
        }
    }


}

/// How far the floor reaches from the middle along x and z: to the walls round the ground.
fn extent() -> f32 {
    forest::HALF_EXTENT + crate::game::BORDER - 1.0
}

/// Things that stand in the way of a new plant or rock: tree trunks and rocks, by where they
/// stand and how far round them is taken.
struct Obstacles {
    cells: FxHashMap<(i32, i32), Vec<(Vector2<f32>, f32)>>,
}

impl Obstacles {
    /// How wide a cell is, in meters: wider than anything is round.
    const CELL: f32 = 4.0;

    fn cell(p: Vector2<f32>) -> (i32, i32) {
        ((p.x / Self::CELL).floor() as i32, (p.y / Self::CELL).floor() as i32)
    }

    fn add(&mut self, at: Vector2<f32>, radius: f32) {
        self.cells.entry(Self::cell(at)).or_default().push((at, radius.min(Self::CELL)));
    }

    /// Whether something `radius` round at `at` would stand in another's way.
    fn blocked(&self, at: Vector2<f32>, radius: f32) -> bool {
        let (cx, cz) = Self::cell(at);
        (cx - 1..=cx + 1).any(|x| {
            (cz - 1..=cz + 1).any(|z| {
                self.cells.get(&(x, z)).is_some_and(|things| {
                    things.iter().any(|(p, r)| (p - at).norm_squared() < (r + radius) * (r + radius))
                })
            })
        })
    }
}

/// Lays out every chunk's plants and rocks among `trees`, on `terrain`: the plants out of the
/// water, the rocks mostly.
/// The floor laid out, in its chunks; with the ground cover's grass cards, if `cards` - left out
/// where the engine's grass draws them (see [`crate::grass`]).
fn lay_out(seed: u64, terrain: &Terrain, trees: &[Tree], cards: bool) -> Vec<Chunk> {
    let extent = extent();
    let across = (2.0 * extent / CHUNK).ceil() as usize;
    let thicket = Thicket::new(seed);
    let clumps = Noise(seed ^ 0x51c3_77aa);
    let stony = Noise(seed ^ 0x0b01_d3e5);
    let patches: Vec<Noise> = (0..PLANTS.len())
        .map(|k| Noise(seed ^ (k as u64 + 1).wrapping_mul(0x2545_f491_4f6c_dd1d)))
        .collect();

    let mut obstacles = Obstacles { cells: FxHashMap::default() };
    for tree in trees {
        let species = &forest::SPECIES[tree.species];
        obstacles.add(tree.position.xz(), species.trunk * tree.scale + 0.1);
    }

    let mut chunks: Vec<Chunk> = (0..across * across)
        .map(|i| Chunk {
            middle: Vector2::new(
                -extent + ((i % across) as f32 + 0.5) * CHUNK,
                -extent + ((i / across) as f32 + 0.5) * CHUNK,
            ),
            ..Default::default()
        })
        .collect();
    let inside = |p: Vector2<f32>| p.x.abs() < extent && p.y.abs() < extent;
    let spot = |random: &mut Random, middle: Vector2<f32>| {
        middle + Vector2::new(random.between(-0.5, 0.5), random.between(-0.5, 0.5)) * CHUNK
    };

    // The rocks first, everywhere, so that the plants can keep out of them.
    for (index, chunk) in chunks.iter_mut().enumerate() {
        let mut random = Random::for_place(seed, index as i64, 1);
        for _ in 0..(MOST_ROCKS * CHUNK * CHUNK).round() as usize {
            let at = spot(&mut random, chunk.middle);
            let stones = smoothstep(0.55, 0.8, stony.at(at.x / 35.0, at.y / 35.0));
            if !inside(at) || at.norm() < 4.0 || random.unit() * MOST_ROCKS > 0.003 + 0.067 * stones {
                continue;
            }
            // Boulders and slabs mostly where it is stony; cobbles anywhere.
            let Some(rock) = random.pick(&[0.12 + 0.3 * stones, 0.15 + 0.2 * stones, 0.5]) else {
                continue;
            };
            let kind = &ROCKS[rock].kind;
            let scale = random.between(kind.scale.0, kind.scale.1);
            let radius = kind.radius * scale * 0.8;
            // A rock in the water now and then, as stones lie in a stream bed.
            if obstacles.blocked(at, radius) || (terrain.bare(at.x, at.y, 0.0) && random.unit() > ROCKS_IN_WATER) {
                continue;
            }
            obstacles.add(at, radius);
            chunk.placements.push(Placement {
                kind: PLANTS.len() + rock,
                position: Vector3::new(at.x, terrain.height(at.x, at.y), at.y),
                yaw: random.between(0.0, std::f32::consts::TAU),
                scale,
                shelter: 1.0,
                cover: None,
            });
        }
    }

    shores(seed, terrain, &thicket, &mut obstacles, &mut chunks, extent, across);
    sticks(seed, terrain, trees, &obstacles, &mut chunks, extent, across);

    for (index, chunk) in chunks.iter_mut().enumerate() {
        let mut random = Random::for_place(seed, index as i64, 2);
        for _ in 0..(MOST_PLANTS * CHUNK * CHUNK).round() as usize {
            let at = spot(&mut random, chunk.middle);
            if !inside(at) || at.norm() < 1.0 || terrain.bare(at.x, at.y, PLANTS_OFF_WATER) {
                continue;
            }
            let thickness = thicket.at(at.x, at.y);
            // Thicker in the open than in the shade, and in clumps.
            let density = (0.35 + 1.1 * (1.0 - thickness)) * (0.35 + 1.3 * clumps.at(at.x / 7.0, at.y / 7.0));
            if random.unit() * MOST_PLANTS > density {
                continue;
            }
            let weights: Vec<f32> = PLANTS
                .iter()
                .zip(&patches)
                .map(|(kind, patches)| {
                    let habitat = kind.open + (kind.shade - kind.open) * thickness;
                    let patch = smoothstep(0.45, 0.75, patches.at(at.x / kind.patch, at.y / kind.patch));
                    habitat * (0.08 + 2.0 * patch)
                })
                .collect();
            let Some(plant) = random.pick(&weights) else {
                continue;
            };
            let kind = &PLANTS[plant];
            let scale = random.between(kind.scale.0, kind.scale.1);
            if obstacles.blocked(at, 0.3 * kind.radius * scale) {
                continue;
            }
            chunk.placements.push(Placement {
                kind: plant,
                position: Vector3::new(at.x, terrain.height(at.x, at.y), at.y),
                yaw: random.between(0.0, std::f32::consts::TAU),
                scale,
                shelter: 1.0 - 0.6 * thickness,
                cover: None,
            });
        }
    }
    // WILDERNESS_COVER=0 leaves the ground cover out.
    if std::env::var("WILDERNESS_COVER").as_deref() != Ok("0") {
        ground_cover(seed, terrain, &thicket, &clumps, &patches, &obstacles, &mut chunks, false);
        if cards {
            ground_cover(seed, terrain, &thicket, &clumps, &patches, &obstacles, &mut chunks, true);
        }
    }
    for chunk in &mut chunks {
        for placement in &chunk.placements {
            chunk.bands[placement.band()].push(*placement);
        }
    }
    chunks
}

/// The ground cover over the soil (see the module's description): as thick as [`MOST_COVER`] in
/// the open, thinner in the shade, in clumps, each kind in its patches - those of the floor's own
/// plants, so the carpet is of the plants growing over it.
fn ground_cover(
    seed: u64,
    terrain: &Terrain,
    thicket: &Thicket,
    clumps: &Noise,
    patches: &[Noise],
    obstacles: &Obstacles,
    chunks: &mut [Chunk],
    cards: bool,
) {
    let extent = extent();
    // The kinds of this layer - the grass cards, or the rest - and how thick it grows at most.
    let covers: Vec<Cover> = COVER.iter().copied().filter(|cover| cover.sways == cards).collect();
    let most = if cards { MOST_CARDS } else { MOST_COVER };
    let kinds: Vec<usize> = covers
        .iter()
        .map(|cover| PLANTS.iter().position(|kind| kind.name == cover.name).expect("a floor plant"))
        .collect();
    for (index, chunk) in chunks.iter_mut().enumerate() {
        let mut random = Random::for_place(seed, index as i64, if cards { 4 } else { 3 });
        for _ in 0..(most * CHUNK * CHUNK).round() as usize {
            let at = chunk.middle + Vector2::new(random.between(-0.5, 0.5), random.between(-0.5, 0.5)) * CHUNK;
            if at.x.abs() >= extent || at.y.abs() >= extent || at.norm() < 1.0 || terrain.bare(at.x, at.y, PLANTS_OFF_WATER) {
                continue;
            }
            let thickness = thicket.at(at.x, at.y);
            // The share of the most there is room for that grows here: thinner in the shade, and
            // in clumps.
            let share = ((0.35 + 0.65 * (1.0 - thickness)) * (0.4 + 0.8 * clumps.at(at.x / 5.0, at.y / 5.0))).min(1.0);
            if random.unit() > share {
                continue;
            }
            let damp = terrain.wet(at.x, at.y, DAMP);
            let weights: Vec<f32> = kinds
                .iter()
                .zip(&covers)
                .map(|(&k, cover)| {
                    let kind = &PLANTS[k];
                    let habitat = cover.open + (cover.shade - cover.open) * thickness + if damp { cover.damp } else { 0.0 };
                    habitat * (0.3 + smoothstep(0.4, 0.75, patches[k].at(at.x / kind.patch, at.y / kind.patch)))
                })
                .collect();
            let Some(pick) = random.pick(&weights) else {
                continue;
            };
            let kind = &PLANTS[kinds[pick]];
            let scale = covers[pick].scale * random.between(kind.scale.0, kind.scale.1);
            if obstacles.blocked(at, 0.3 * kind.radius * scale) {
                continue;
            }
            let Some(band) = random.pick(&COVER_SHARES) else {
                continue;
            };
            chunk.placements.push(Placement {
                kind: kinds[pick],
                position: Vector3::new(at.x, terrain.height(at.x, at.y), at.y),
                yaw: random.between(0.0, std::f32::consts::TAU),
                scale,
                shelter: 1.0 - 0.6 * thickness,
                cover: Some(band),
            });
        }
    }
}

/// The fallen sticks: up to [`STICKS_PER_TREE`] under each tree, within its crown and clear of its
/// trunk, rocks and the water; mostly bare, with leaves on as often as [`LEAFY_UNDER`] says for its
/// kind of tree; twigs and forks alike.
fn sticks(seed: u64, terrain: &Terrain, trees: &[Tree], obstacles: &Obstacles, chunks: &mut [Chunk], extent: f32, across: usize) {
    let first = PLANTS.len() + ROCKS.len();
    for (index, tree) in trees.iter().enumerate() {
        let mut random = Random::for_place(seed, index as i64, 0x571c);
        let species = &forest::SPECIES[tree.species];
        let leafy = if species.wind == wind::DECIDUOUS { LEAFY_UNDER.0 } else { LEAFY_UNDER.1 };
        let (trunk, crown) = (species.trunk * tree.scale, species.crown * tree.scale);
        let count = (random.unit() * (STICKS_PER_TREE + 1) as f32) as u32;
        for _ in 0..count {
            let angle = random.between(0.0, std::f32::consts::TAU);
            let reach = random.between(trunk + 0.4, (0.9 * crown).max(trunk + 0.6));
            let at = tree.position.xz() + Vector2::new(angle.cos(), angle.sin()) * reach;
            if at.x.abs() >= extent || at.y.abs() >= extent || terrain.bare(at.x, at.y, PLANTS_OFF_WATER) {
                continue;
            }
            let leaves = random.unit() < leafy;
            let fork = random.unit() < 0.5;
            let kind = first + 2 * leaves as usize + fork as usize;
            let scale = random.between(STICKS[kind - first].scale.0, STICKS[kind - first].scale.1);
            if obstacles.blocked(at, 0.15 * scale) {
                continue;
            }
            let column = (((at.x + extent) / CHUNK) as usize).min(across - 1);
            let row = (((at.y + extent) / CHUNK) as usize).min(across - 1);
            chunks[row * across + column].placements.push(Placement {
                kind,
                position: Vector3::new(at.x, terrain.height(at.x, at.y), at.y),
                yaw: random.between(0.0, std::f32::consts::TAU),
                scale,
                shelter: 1.0,
                cover: None,
            });
        }
    }
}

/// The shores, as the Birch Glade scatters them along its seeded waterlines: gravel in uneven bars
/// along each bank, some of it in the water, with gaps between; hard fern and wood melick in
/// clumps a little up the bank where the gravel is thickest; and now and then a boulder standing
/// in the river.
fn shores(seed: u64, terrain: &Terrain, thicket: &Thicket, obstacles: &mut Obstacles, chunks: &mut [Chunk], extent: f32, across: usize) {
    let index_of = |kind: &str| kinds().position(|k| k.name == kind).expect("a floor kind");
    let (cobble, boulder) = (index_of("Granite cobble"), index_of("Granite boulder"));
    let (fern, melick) = (index_of("Hard fern"), index_of("Wood melick"));
    // (`sunk`: how far under the ground its place is, more than its kind sinks.)
    let place_sunk = |chunks: &mut [Chunk], kind: usize, at: Vector2<f32>, yaw: f32, scale: f32, sunk: f32| {
        if at.x.abs() >= extent || at.y.abs() >= extent {
            return;
        }
        let column = (((at.x + extent) / CHUNK) as usize).min(across - 1);
        let row = (((at.y + extent) / CHUNK) as usize).min(across - 1);
        chunks[row * across + column].placements.push(Placement {
            kind,
            position: Vector3::new(at.x, terrain.height(at.x, at.y) - sunk, at.y),
            yaw,
            scale,
            shelter: 1.0 - 0.6 * thicket.at(at.x, at.y),
            cover: None,
        });
    };
    let place = |chunks: &mut [Chunk], kind: usize, at: Vector2<f32>, yaw: f32, scale: f32| place_sunk(chunks, kind, at, yaw, scale, 0.0);
    // How much further to sink a rock of `kind` at `scale` for `share` of it to be under the
    // ground: Fern River's loose shore rocks sit half in its gravel (plant_life 80a17a9).
    let embed = |kind: usize, scale: f32, share: f32| {
        let rock = &ROCKS[kind - PLANTS.len()];
        (share - rock.sink).max(0.0) * rock.kind.height * scale
    };
    for (c, channel) in terrain.channels.iter().enumerate() {
        let total = *channel.distances.last().expect("a channel has points");
        for side in 0..2 {
            let mut random = Random::for_place(seed, c as i64, 0x5407 + side as i64);
            let phase = random.between(0.0, std::f32::consts::TAU);
            for (i, &middle) in channel.points.iter().enumerate() {
                let along = channel.distances[i];
                // Not within the river where a stream has run into it, nor at a channel's ends.
                if along < 0.5 || along > total - 0.65 || (c > 0 && terrain.near(0, middle.x, middle.y).is_some_and(|n| n.from_waterline() < 0.5)) {
                    continue;
                }
                let patch = 0.50 + 0.30 * (0.72 * along + phase).sin() + 0.20 * (1.83 * along - phase).sin();
                if random.unit() > 0.12 + 0.70 * patch {
                    continue;
                }
                let outward = channel.outward(i, side);
                let edge = middle + outward * channel.waterlines[i][side];
                for _ in 0..1 + (random.unit() * 3.0) as usize {
                    let at = edge
                        + outward * random.between(-0.31, 0.58)
                        + Vector2::new(random.between(-0.2, 0.2), random.between(-0.2, 0.2));
                    let size = random.between(0.25, 0.79).powi(2);
                    let yaw = random.between(0.0, std::f32::consts::TAU);
                    obstacles.add(at, ROCKS[2].kind.radius * size * 0.8);
                    // (The prototype's waterworn cobbles along Fern River, half sunk.)
                    let sunk = if c == 0 { embed(cobble, size, 0.51) } else { 0.0 };
                    place_sunk(chunks, cobble, at, yaw, size, sunk);
                }
                if patch > 0.56 && random.unit() < 0.48 {
                    let at = edge + outward * random.between(0.54, 1.25);
                    let kind = if random.unit() < 0.4 { fern } else { melick };
                    let scale = random.between(0.42, 0.86);
                    let yaw = random.between(0.0, std::f32::consts::TAU);
                    if !terrain.bare(at.x, at.y, PLANTS_OFF_WATER) && !obstacles.blocked(at, 0.3 * PLANTS[kind].radius * scale) {
                        place(chunks, kind, at, yaw, scale);
                    }
                }
            }
        }
    }
    // The bank grasses, along both banks of every channel, in patches: a stretch of bank now and
    // then left bare; none where a stream has run into the river, nor at a channel's ends.
    // (Not along the upper river, deep to its steep sides: nothing shallow to float on.)
    for (c, channel) in terrain.channels.iter().enumerate().filter(|(_, c)| !c.falls) {
        let total = *channel.distances.last().expect("a channel has points");
        for side in 0..2 {
            let mut random = Random::for_place(seed, c as i64, 0x2936 + side as i64);
            let phase = random.between(0.0, std::f32::consts::TAU);
            for &(name, offsets, scales, spacing) in &BANK_GRASSES {
                let kind = index_of(name);
                let mut along = 0.8;
                while along < total - 0.85 {
                    let here = along;
                    along += spacing * random.between(0.69, 1.43);
                    let i = channel.distances.partition_point(|&d| d <= here).saturating_sub(1).min(channel.points.len() - 2);
                    let t = ((here - channel.distances[i]) / (channel.distances[i + 1] - channel.distances[i]).max(1e-6)).clamp(0.0, 1.0);
                    let middle = channel.points[i].lerp(&channel.points[i + 1], t);
                    if (1.4 * here + phase).sin() < -0.48
                        || (c > 0 && terrain.near(0, middle.x, middle.y).is_some_and(|n| n.from_waterline() < 0.5))
                    {
                        continue;
                    }
                    let outward = channel.outward(i, side);
                    let waterline = channel.waterlines[i][side] + (channel.waterlines[i + 1][side] - channel.waterlines[i][side]) * t;
                    let at = middle
                        + outward * (waterline + random.between(offsets.0, offsets.1))
                        + Vector2::new(outward.y, -outward.x) * random.between(-0.13, 0.13);
                    let scale = random.between(scales.0, scales.1);
                    let yaw = random.between(0.0, std::f32::consts::TAU);
                    if obstacles.blocked(at, 0.3 * PLANTS[kind].radius * scale) {
                        continue;
                    }
                    let fits = if offsets.1 < 0.0 {
                        let water = channel.water(i) + (channel.water(i + 1) - channel.water(i)) * t;
                        let depth = water - terrain.height(at.x, at.y);
                        (SHALLOW.0..SHALLOW.1).contains(&depth)
                    } else {
                        !terrain.bare(at.x, at.y, 0.0)
                    };
                    if fits {
                        place(chunks, kind, at, yaw, scale);
                    }
                }
            }
        }
    }
    // The ponds' and springs' wet margins, as the Birch Glade dresses them: round every other
    // point of the water's edge, a little in or out, a cobble now and then, else hard fern, wood
    // melick or heather (not in the water); and at each spring, three boulders behind it, away
    // from its outlet, standing in its water.
    let heather = index_of("Common heather");
    for (b, basin) in terrain.basins.iter().enumerate() {
        let mut random = Random::for_place(seed, b as i64, 0xba51);
        for i in (1..=72).step_by(2) {
            let angle = std::f32::consts::TAU * (i - 1) as f32 / 72.0;
            let edge = basin.at(angle, crate::terrain::BASIN_WATER);
            let at = basin.center + (edge - basin.center) * random.between(0.86, 1.14);
            let yaw = random.between(0.0, std::f32::consts::TAU);
            if random.unit() < 0.30 {
                let size = random.between(0.26, 0.69);
                obstacles.add(at, ROCKS[2].kind.radius * size * 0.8);
                place(chunks, cobble, at, yaw, size);
            } else {
                let kind = [fern, melick, melick, heather][(random.unit() * 4.0) as usize % 4];
                let scale = random.between(0.64, 1.08);
                if !terrain.bare(at.x, at.y, 0.0) && !obstacles.blocked(at, 0.3 * PLANTS[kind].radius * scale) {
                    place(chunks, kind, at, yaw, scale);
                }
            }
        }
        if let Some((outlet, _)) = basin.outlet {
            // The Birch Glade's, its outlet toward +x, turned to this one's.
            let (sin, cos) = (outlet.sin(), outlet.cos());
            for (dx, dz, scale) in [(-1.07, -0.35, 0.82), (-0.98, 0.42, 0.67), (-0.64, 0.63, 0.52)] {
                let at = basin.center + Vector2::new(dx * cos - dz * sin, dx * sin + dz * cos);
                obstacles.add(at, ROCKS[0].kind.radius * scale);
                place(chunks, boulder, at, random.between(0.0, std::f32::consts::TAU), scale);
            }
        }
    }
    // Slabs fallen from the cliff, lying in heaps at its foot just past the ledge, as plant_life's
    // Fern Falls' talus (e1cae33): its heaps along its 78 m, repeated along ours.
    let slab = index_of("Granite slab");
    let mut talus = Random(seed ^ 1307);
    let tiles = (extent / crate::terrain::PROTOTYPE_WIDTH).ceil() as i32 + 1;
    for tile in -tiles..=tiles {
        for center in [-28.0, -19.0, -11.0, 7.2, 12.4, 18.7, 27.6, 35.0] {
            let center = center + tile as f32 * crate::terrain::PROTOTYPE_WIDTH;
            for _ in 0..4 + (talus.unit() * 6.0) as usize {
                let x = center + talus.between(-1.8, 1.8);
                let at = Vector2::new(x, crate::terrain::cliff_z(x) - talus.between(2.95, 4.25));
                let size = talus.between(0.55, 1.65);
                let yaw = talus.between(0.0, std::f32::consts::TAU);
                if terrain.on_crossing(at.x, at.y) || terrain.cliff_top(x) - terrain.cliff_foot(x) < 3.0 {
                    continue;
                }
                obstacles.add(at, ROCKS[1].kind.radius * size);
                place(chunks, slab, at, yaw, size);
            }
        }
    }
    // Grass in broken patches along Fern River's far shore, on the gravel out of the water, as
    // plant_life 9ce99e5's: its eight patches along its 78 m, repeated along ours.
    let bank_grass = index_of("Woodland grass bank");
    let mut edges = Random(seed ^ 0x4642);
    for tile in -tiles..=tiles {
        for center in [-29.0, -17.0, -9.0, 3.5, 9.8, 15.1, 23.2, 29.7] {
            let center = center + tile as f32 * crate::terrain::PROTOTYPE_WIDTH;
            for _ in 0..15 {
                let x = center + edges.between(-2.3, 2.3);
                let at = Vector2::new(x, crate::terrain::river_south(x) - edges.between(0.65, 2.6));
                let size = edges.between(0.56, 1.26);
                if terrain.height(at.x, at.y) < crate::terrain::RIVER_WATER + 0.11 || terrain.wet(at.x, at.y, 0.0) || terrain.on_crossing(at.x, at.y) || obstacles.blocked(at, 0.3 * PLANTS[bank_grass].radius * size) {
                    continue;
                }
                place_sunk(chunks, bank_grass, at, edges.between(0.0, std::f32::consts::TAU), size, 0.033);
            }
        }
    }
    // Below the falls: grass on the far shore across from them, slabs half sunk in its gravel,
    // and the boulders standing in the river at the falls' foot (9ce99e5, 80a17a9).
    for (x, distance, size) in [(10.3, 2.35, 1.01), (10.0, 2.19, 1.24), (11.9, 2.08, 1.06), (12.3, 1.96, 1.22), (11.88, 2.41, 0.91)] {
        let at = Vector2::new(x, crate::terrain::river_south(x) - distance);
        if terrain.wet(at.x, at.y, 0.0) {
            continue;
        }
        place_sunk(chunks, bank_grass, at, edges.between(0.0, std::f32::consts::TAU), size, 0.025);
    }
    for (x, distance, size) in [(8.0, 1.28, 1.26), (10.1, 1.11, 1.15), (11.1, 0.73, 0.89)] {
        let at = Vector2::new(x, crate::terrain::river_south(x) - distance);
        obstacles.add(at, ROCKS[1].kind.radius * size);
        place_sunk(chunks, slab, at, edges.between(0.0, std::f32::consts::TAU), size, embed(slab, size, 0.33));
    }
    for rock in crate::falls::impact_rocks(terrain) {
        obstacles.add(rock.at, ROCKS[0].kind.radius * rock.scale);
        place_sunk(chunks, boulder, rock.at, 0.0, rock.scale, rock.sunk);
    }
    // Boulders in the river, about one every RIVER_BOULDER_EVERY meters, in its water.
    let river = &terrain.channels[0];
    let mut random = Random::for_place(seed, 0, 0xb01d);
    for (i, &middle) in river.points.iter().enumerate() {
        if random.unit() * RIVER_BOULDER_EVERY > 1.0 {
            continue;
        }
        let side = (random.unit() < 0.5) as usize;
        let outward = river.outward(i, side);
        let at = middle + outward * river.waterlines[i][side] * random.between(0.2, 0.7);
        if terrain.on_crossing(at.x, at.y) {
            continue;
        }
        let scale = random.between(0.65, 0.98);
        let yaw = random.between(0.0, std::f32::consts::TAU);
        obstacles.add(at, ROCKS[0].kind.radius * scale);
        place(chunks, boulder, at, yaw, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn same_seed_same_floor() {
        let terrain = Terrain::new(2);
        let trees = forest::lay_out(2, &terrain);
        let a: Vec<Placement> = lay_out(2, &terrain, &trees, true).into_iter().flat_map(|c| c.placements).collect();
        let b: Vec<Placement> = lay_out(2, &terrain, &trees, true).into_iter().flat_map(|c| c.placements).collect();
        assert_eq!(a, b);
    }

    #[test]
    fn floor_keeps_off_trunks_and_grows_every_kind() {
        let terrain = Terrain::new(1);
        let trees = forest::lay_out(1, &terrain);
        let placements: Vec<Placement> = lay_out(1, &terrain, &trees, true).into_iter().flat_map(|c| c.placements).collect();
        let extent = extent();
        for p in &placements {
            assert!(p.position.x.abs() < extent && p.position.z.abs() < extent);
            for tree in &trees {
                let trunk = forest::SPECIES[tree.species].trunk * tree.scale;
                assert!((tree.position.xz() - p.position.xz()).norm() >= trunk, "{} in a trunk", p.kind().name);
            }
        }
        for (index, kind) in kinds().enumerate() {
            let count = placements.iter().filter(|p| p.kind == index).count();
            assert!(count > 20, "only {count} {}", kind.name);
            let band = placements.iter().find(|p| p.kind == index).unwrap().band();
            assert!(band < BANDS.len());
        }
        let area = (2.0 * extent) * (2.0 * extent);
        let density = placements.iter().filter(|p| p.cover.is_none()).count() as f32 / area;
        assert!((0.3..1.5).contains(&density), "{density} a square meter");
    }

    #[test]
    fn sticks_lie_under_the_trees_mostly_bare_and_leafier_under_broad_leaves() {
        let terrain = Terrain::new(1);
        let trees = forest::lay_out(1, &terrain);
        let placements: Vec<Placement> = lay_out(1, &terrain, &trees, true).into_iter().flat_map(|c| c.placements).collect();
        let first = PLANTS.len() + ROCKS.len();
        let sticks: Vec<&Placement> = placements.iter().filter(|p| p.kind >= first).collect();
        assert!(sticks.len() > trees.len() / 2, "{} sticks under {} trees", sticks.len(), trees.len());
        let (mut leafy, mut leafy_broad, mut broad) = (0, 0, 0);
        for stick in &sticks {
            assert!(stick.rock().is_none() && stick.kind().wind.is_none());
            let under = trees
                .iter()
                .find(|t| {
                    let species = &forest::SPECIES[t.species];
                    (t.position.xz() - stick.position.xz()).norm() <= (0.9 * species.crown * t.scale).max(species.trunk * t.scale + 0.6) + 1.0e-3
                })
                .unwrap_or_else(|| panic!("{} under no tree", stick.kind().name));
            let leaves = stick.kind >= first + 2;
            leafy += leaves as usize;
            if forest::SPECIES[under.species].wind == wind::DECIDUOUS {
                broad += 1;
                leafy_broad += leaves as usize;
            }
        }
        assert!(leafy * 3 < sticks.len(), "mostly bare: {leafy} of {} leafy", sticks.len());
        let (share_broad, share) = (leafy_broad as f32 / broad.max(1) as f32, leafy as f32 / sticks.len() as f32);
        assert!(share_broad > share, "leafier under broad leaves: {share_broad} against {share}");
    }

    #[test]
    fn ground_cover_is_low_thick_and_only_near() {
        let terrain = Terrain::new(1);
        let trees = forest::lay_out(1, &terrain);
        let chunks = lay_out(1, &terrain, &trees, true);
        let cover: Vec<&Placement> = chunks.iter().flat_map(|c| &c.placements).filter(|p| p.cover.is_some()).collect();
        let extent = extent();
        let density = cover.len() as f32 / ((2.0 * extent) * (2.0 * extent));
        assert!((0.4..MOST_COVER + MOST_CARDS).contains(&density), "{density} tufts a square meter");
        for p in &cover {
            assert!(COVER.iter().any(|c| c.name == p.kind().name), "{} is no ground cover", p.kind().name);
            assert!(p.band() < COVER_BANDS && p.height() < 1.0, "{} {} m tall, band {}", p.kind().name, p.height(), p.band());
            for tree in &trees {
                let trunk = forest::SPECIES[tree.species].trunk * tree.scale;
                assert!((tree.position.xz() - p.position.xz()).norm() >= trunk, "{} in a trunk", p.kind().name);
            }
        }
        // More of it underfoot than further off.
        let in_band = |b: usize| cover.iter().filter(|p| p.band() == b).count();
        assert!(in_band(0) > in_band(1) && in_band(1) > in_band(2));
        // The rest of the floor shows from as far as it did: none in the cover's bands.
        let rest = chunks.iter().flat_map(|c| &c.placements).filter(|p| p.cover.is_none());
        assert!(rest.clone().all(|p| p.band() >= COVER_BANDS && BANDS[p.band()] >= NEAREST_PLANTS));
    }

    #[test]
    #[ignore = "prints how many of each kind grow"]
    fn counts() {
        let terrain = Terrain::new(1);
        let trees = forest::lay_out(1, &terrain);
        let placements: Vec<Placement> = lay_out(1, &terrain, &trees, true).into_iter().flat_map(|c| c.placements).collect();
        for (index, kind) in kinds().enumerate() {
            println!("{}: {}", kind.name, placements.iter().filter(|p| p.kind == index).count());
        }
        println!("all: {}", placements.len());
    }

    #[test]
    fn gravel_lines_the_shores_and_boulders_stand_in_the_river() {
        let terrain = Terrain::new(1);
        let trees = forest::lay_out(1, &terrain);
        let placements: Vec<Placement> = lay_out(1, &terrain, &trees, true).into_iter().flat_map(|c| c.placements).collect();
        let named = |p: &Placement, name: &str| p.kind().name == name;
        let at_shore = |p: &Placement| {
            terrain.channels.iter().enumerate().any(|(c, _)| {
                terrain.near(c, p.position.x, p.position.z).is_some_and(|n| n.from_waterline().abs() < 1.0)
            })
        };
        let shore_gravel = placements.iter().filter(|p| named(p, "Granite cobble") && at_shore(p)).count();
        let river_length = *terrain.channels[0].distances.last().unwrap();
        assert!(shore_gravel as f32 > river_length, "only {shore_gravel} cobbles along {river_length} m of river");
        let in_river = placements
            .iter()
            .filter(|p| named(p, "Granite boulder") && terrain.near(0, p.position.x, p.position.z).is_some_and(|n| n.from_waterline() < 0.0))
            .count();
        assert!(in_river >= 4, "{in_river} boulders in the river");
        // No plant in the water, but floating sweet-grass, in its shallows.
        for p in placements.iter().filter(|p| p.kind < PLANTS.len() && !named(p, "Floating sweet-grass")) {
            assert!(!terrain.wet(p.position.x, p.position.z, 0.0), "{} in the water at {:?}", p.kind().name, p.position);
        }
    }

    #[test]
    fn bank_grasses_line_the_streams() {
        let terrain = Terrain::new(1);
        let trees = forest::lay_out(1, &terrain);
        let placements: Vec<Placement> = lay_out(1, &terrain, &trees, true).into_iter().flat_map(|c| c.placements).collect();
        let length: f32 = terrain.channels.iter().map(|c| *c.distances.last().unwrap()).sum();
        for &(name, offsets, _, spacing) in &BANK_GRASSES {
            // How far past the nearest channel's waterline each grows; tufted hairgrass grows
            // in the open too, out of any channel's reach, and is left out.
            let grown: Vec<f32> = placements
                .iter()
                .filter(|p| p.kind().name == name)
                .map(|p| {
                    (0..terrain.channels.len())
                        .filter_map(|c| terrain.near(c, p.position.x, p.position.z))
                        .map(|n| n.from_waterline())
                        .fold(f32::INFINITY, f32::min)
                })
                .filter(|from| *from < 3.0)
                .collect();
            // Both banks, about one every `spacing`, less the bare stretches and what is in the way.
            assert!(grown.len() as f32 > 0.3 * length / spacing, "only {} {name} along {length} m", grown.len());
            // (Tufted hairgrass grows near the banks from the open's scatter too, as near as any
            // plant may: only that it is out of the water.)
            let exclusive = name != "Tufted hairgrass";
            let least = if exclusive { offsets.0 - 0.3 } else { 0.0 };
            for from in grown {
                assert!(from > least && (!exclusive || from < offsets.1 + 0.3), "{name} {from} m from the waterline");
            }
        }
    }
}
