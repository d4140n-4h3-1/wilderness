//! The lie of the land: Fern Falls, as plant_life's Fern Falls prototype (its
//! `environments/fern-falls`, 11b6d76) lays it out, its plateau raised to a hundred feet - and a
//! forest round it.
//!
//! North of the start a plateau rises from the west at the prototype's trail grade, a quarter, to
//! 30.5 m, and runs on level to the east; its south side is a cliff, a ledge path along its foot
//! a meter and a half over the water, and below that Fern River, about 15 m wide and 4.2 m deep,
//! runs east along the whole width of the world, a shallow gravel shore on its far side. Across
//! the plateau from its northern edge the upper river runs down to the cliff's lip, where it
//! falls into Fern River. Its hollows, and the riverbank's, hold still water ([`Pools`]). South of the
//! river the lowland rises gently through the woods where the player starts. The plateau, cliff,
//! ledge and riverbed are the prototype's own shapes ([`Terrain::land`]), and the river is laid
//! along them as the first channel, its cut already in the land. Then each stream is traced as
//! water finds its way, as plant_life's Hydroxus Rivers and Streams tool does: from a spring on a hillside,
//! step by step downhill by the steepest way, until it reaches the river (or, caught in a hollow,
//! straight on to it). Then every channel is carved: its bed kept falling all the way along, cut
//! below its banks across its width in the tool's profile, the ground easing back up to the
//! land's own height beyond. Last, the basins, as the tool's Pond or Spring makes them (see
//! [`Basin`]): a spring pool at the head of each stream, its outlet left open for the stream to
//! run out of, and still ponds here and there in the woods.
//!
//! The ground is drawn in [`CHUNK`]-meter squares of [`SPACING`]-meter triangles, each its own mesh
//! (so the parts out of view are culled, and Candelite's cards of each are fine enough), each with
//! a matching solid shape for walking on.

use crate::random::{Noise, Random, smoothstep};
use fyrox::core::math::TriangleDefinition;
use fyrox::{
    core::{
        algebra::{Vector2, Vector3, Vector4},
        pool::Handle,
    },
    material::MaterialResource,
    scene::{
        base::BaseBuilder,
        collider::{ColliderBuilder, ColliderShape, GeometrySource},
        graph::Graph,
        mesh::{
            MeshBuilder,
            buffer::{TriangleBuffer, VertexBuffer},
            surface::{SurfaceBuilder, SurfaceData, SurfaceResource},
            vertex::StaticVertex,
        },
        node::Node,
        rigidbody::{RigidBodyBuilder, RigidBodyType},
    },
};
use std::collections::HashMap;

/// How far the ground reaches from the middle along x and z, in meters: the forest and the border
/// past it.
pub fn half_size() -> f32 {
    crate::forest::HALF_EXTENT + crate::game::BORDER
}

/// Where the prototype's own origin lies, along z: its cliff line ([`bank`]) runs about 4.6 m
/// north of it.
const FERN_ORIGIN_Z: f32 = 26.0;
/// Fern River: its nominal width (it varies about this, [`river_width`]) and depth, where its
/// water stands, and the shore's rise past it.
pub const RIVER_WIDTH: f32 = 15.0;
const RIVER_DEPTH: f32 = 4.2;
pub const RIVER_WATER: f32 = 0.012;
const SHORE_TOP: f32 = 3.2;
const SHORE_GRADE: f32 = 0.24;
/// The plateau: its lowest height, at its western end; its top - a hundred feet - and the grade
/// it climbs at, the prototype's trail's; and where along x it reaches the top: 10.45 m west of
/// the waterfall (the prototype's 3.45 m, moved west so that the upper river, as wide as its
/// 11.5 m, runs between level banks - in the prototype its west bank lies on the ramp's top).
const PLATEAU_LOW: f32 = 1.7;
pub const PLATEAU_TOP: f32 = 30.48;
pub const PLATEAU_GRADE: f32 = 0.247;
const RAMP_END: f32 = -12.0;
/// How far behind the cliff's face, at the most it reaches back into the plateau ([`step`]), the
/// ground steps up to the plateau, in meters: out of sight behind the face (see `cliff.rs`), its
/// ledges and fractures (which reach at most [`LEDGES_IN`] in) kept in front of it.
pub const CLIFF_BEHIND: f32 = 0.75;
pub const LEDGES_IN: f32 = 0.6;
/// The ford at the plateau's low western end, where the river spreads over gravel shallow enough
/// to wade, the plateau there no higher than the ledge: its middle along x, how far either side
/// it reaches, and how deep its water is there.
pub const FORD_X: f32 = -140.0;
const FORD_REACH: f32 = 9.0;
const FORD_DEPTH: f32 = 0.42;
/// Where the waterfall comes over the cliff, along x; how wide its lip is.
pub const FALL_X: f32 = -1.55;
pub const FALL_WIDTH: f32 = 3.8;
/// The upper river, coming across the plateau from its northern edge to the waterfall's lip:
/// plant_life's "Fern Upper River" (e1cae33) - its channel's middle wandering as the prototype's,
/// its water a quarter meter under the plateau at the lip, rising 1.2 cm a meter upstream; as wide
/// as the falls at the lip, widening to 11.5 m from 4 to 18 m upstream. But (the user's wish) far
/// deeper upstream than its 3.4 m, its sides steep: no easy way out of it before the falls; as
/// shallow as the prototype's at the lip.
pub const UPPER_WIDTH: f32 = 11.5;
pub const UPPER_DEPTH: f32 = 6.0;
/// How deep it is at the lip, the falls' edge: the prototype's throat (the user: not so deep at
/// the edge), deepening to [`UPPER_DEPTH`] as it widens.
pub const THROAT_DEPTH: f32 = 1.8;
const UPPER_BELOW: f32 = 0.25;
const UPPER_GRADE: f32 = 0.012;
/// How far the upper river's banks ease from its waterline up to the plateau, in meters, and how
/// far above its water they stand at the least (a game's: its water never spilling over the
/// plateau's low places; the prototype's banks are only its 28 m).
const UPPER_BANK: f32 = 0.9;
/// How far out from the upper river's waterline its bank is shaped: its shoulder's reach.
const UPPER_SHOULDER: f32 = 1.65;
/// Whether the upper river's own water carries on over the lip and drops to Fern River, as
/// plant_life's "continuous river drop" (bf25079), closed into a body of water as deep as it is
/// at the lip (76a79b1) - tried, then left for plant_life's default at the user's choice: the
/// decorated curtain taking over from it, clear runs and foam (1daf273).
pub const RIVER_DROP: bool = false;
/// How much further out the middle of the falls' curtain carries than its sides, bowed, in
/// meters (plant_life 11b6d76); the river's drop bows as much (76a79b1).
pub const CURTAIN_BOW: f32 = 0.58;
/// How far upstream of the lip the curtain's sheet begins, on the upper river's level water; the
/// river's own drop begins at the lip.
pub const JOIN_DISTANCE: f32 = if RIVER_DROP { 0.0 } else { 0.9 };
/// How far the upper river's water reaches into its banks past its waterline, at the most, so the
/// ground itself sets the shore it shows; and how far its body's underside is buried in its bed
/// (plant_life 76a79b1). Both none at the lip, all of it 70 cm upstream.
pub const UPPER_BANK_OVERLAP: f32 = 0.30;
pub const UPPER_BED_OVERLAP: f32 = 0.05;
/// How far back the cliff's face is carved under the falls' throat, at the most, halfway up it,
/// where the rim dips the whole of the throat's depth below the lip's water (plant_life 76a79b1:
/// the water's outlet carried into the rock).
pub const THROAT_RECESS: f32 = 0.60;
/// Gravity, in meters a second a second: the falls follow it (plant_life d66343a).
pub const GRAVITY: f32 = 9.81;
/// How steeply the river's near bank falls from the ledge to the water: one in three.
const NEAR_BANK_GRADE: f32 = 1.0 / 3.0;
/// The ledge along the cliff's foot: its height.
pub const CAVE_FLOOR: f32 = 1.55;
/// How much the lowland rises for each meter south of the shore's top, and how high its hills
/// are, in meters either way, and how wide; the plateau's own further in from its edge.
const LOWLAND_RISE: f32 = 0.04;
const HILLS: f32 = 3.0;
/// How much of [`HILLS`] the lowland has: low enough that its streams find their way down to
/// the river rather than round and round its hollows.
const LOWLAND_HILLS: f32 = 0.67;
const HILL_SIZE: f32 = 38.0;
/// How many streams run down into the river.
const STREAMS: usize = 3;
/// The ground's triangles' size, and its squares', in meters.
pub const SPACING: f32 = 0.5;
/// (Large: Candelite gives each mesh cards of at most 256 texels a side, so the ground's cards
/// are a 0.42 m texel at this size, and the whole ground fits its atlas; nine squares still let
/// those out of view be culled, and Yoctite culls the rest cluster by cluster.)
pub const CHUNK: f32 = 108.0;
/// How far past its banks a channel's cut eases back into the land, as a share of its half width.
const BANK_EASE: f32 = 1.5;
/// The river's half width at its widest, in meters.
pub const RIVER_HALF_WIDTH: f32 = (RIVER_WIDTH + 1.56) * 0.5;
/// Over how many meters before it meets the river a stream's banks ease down to the river's water.
const JOIN_EASE: f32 = 10.0;
/// How far below the banks the water is, as a share of a channel's depth: as the tool lays it.
const WATER_DOWN: f32 = 0.55;
/// Manning's formula, v = R^(2/3) S^(1/2) / n, its R and n taken as a woodland channel's (a third
/// of a meter deep, n 0.035): v = MANNING x the square root of the slope, in meters a second. And
/// the slowest and fastest the water is let run.
const MANNING: f32 = 13.7;
pub const SLOWEST: f32 = 0.25;
const FASTEST: f32 = 3.0;
/// Over how far either side the slope a channel's water runs down is measured, in meters.
const SLOPE_OVER: f32 = 4.0;
/// The Birch Glade's shelves along the waterline (its `shape_banks`): how far into the water and
/// out of it the bank is reshaped, in meters; how steeply it falls into the water and rises out of
/// it; and how deep the water is beyond the shelf.
const SHELF_IN: f32 = 0.72;
const SHELF_OUT: f32 = 0.73;
const SHELF_FALL: f32 = 0.37;
const SHELF_RISE: f32 = 0.52;
const BEYOND_SHELF: f32 = 0.28;
/// How near the water's surface the bed's relief never comes, in meters: as plant_life's.
pub const BED_CLEAR: f32 = 0.035;
/// The Birch Glade's Alder Spring: its radii (the longer along its outlet) and depth, in meters,
/// and how far down its stream its level is taken from.
const SPRING_RADII: (f32, f32) = (1.45, 1.05);
const SPRING_DEPTH: f32 = 0.43;
const SPRING_LEVEL_FROM: f32 = 1.25;
/// How far a spring rises from any other stream's course, at the least, in meters.
const SPRINGS_APART: f32 = 12.0;
/// How deep a stream is cut.
const STREAM_DEPTH: f32 = 0.45;
/// How far from the start every stream keeps, in meters.
const START_DRY: f32 = 10.0;
/// How near a stream never runs back to its own course further up, in meters: past the reach
/// of its cut either side, so that the two stretches of it do not cut one bank into a cliff.
/// (Points of a course this far apart along it are further up or down it, not beside.)
const OWN_COURSE_APART: f32 = 6.0;
/// How many still ponds there are, and the Birch Glade's Heather Pond's radii and depth, which
/// each is that size or up to [`POND_GROWS`] times it across.
const PONDS: usize = 3;
const POND_RADII: (f32, f32) = (2.42, 1.72);
const POND_DEPTH: f32 = 0.84;
const POND_GROWS: f32 = 2.4;
/// How far out a basin's water's surface reaches, past its waterline, under its banks; and how far
/// out its carving reaches, eased into the ground over the last [`BASIN_FEATHER`]: as the tool's,
/// in shares of its radius.
pub const BASIN_WATER: f32 = 1.13;
const BASIN_REACH: f32 = 1.34;
const BASIN_FEATHER: f32 = 0.19;

/// A pond or a spring: a basin carved into the ground and filled level, as plant_life's Hydroxus
/// tool's `create_basin` makes them. Its shoreline wanders by its seed; a deep core grades out onto
/// a broad shallow shelf, and its rim rises a little out of the water before easing into the
/// ground. A spring's rim is left open at its outlet, where its stream runs out.
#[derive(Debug, Clone, PartialEq)]
pub struct Basin {
    pub name: &'static str,
    pub center: Vector2<f32>,
    /// Its radii along x and z, in meters (the tool's east-west and north-south).
    pub radii: Vector2<f32>,
    pub depth: f32,
    /// The height of its water.
    pub level: f32,
    /// Its shoreline's two phases, from its seed.
    phases: [f32; 2],
    /// A spring's outlet: the angle toward it (in the basin's own frame, its radii stretched to
    /// one, from +x toward +z), and the channel it feeds.
    pub outlet: Option<(f32, usize)>,
}

impl Basin {
    fn new(name: &'static str, center: Vector2<f32>, radii: Vector2<f32>, depth: f32, level: f32, seed: &mut Random) -> Self {
        let phases = [seed.between(0.0, std::f32::consts::TAU), seed.between(0.0, std::f32::consts::TAU)];
        Self { name, center, radii, depth, level, phases, outlet: None }
    }

    /// How far out its shore lies at `angle`, as a share of its radii: the tool's `shoreline`.
    pub fn shoreline(&self, angle: f32) -> f32 {
        1.0 + 0.11 * (3.0 * angle + self.phases[0]).sin() + 0.058 * (5.0 * angle + self.phases[1]).cos()
    }

    /// How far out `x`, `z` is, 1 at the waterline, and at which angle (in its own frame).
    pub fn polar(&self, x: f32, z: f32) -> (f32, f32) {
        let (dx, dz) = ((x - self.center.x) / self.radii.x, (z - self.center.y) / self.radii.y);
        let angle = dz.atan2(dx);
        (dx.hypot(dz) / self.shoreline(angle), angle)
    }

    /// The place `out` of the way out to its waterline at `angle`.
    pub fn at(&self, angle: f32, out: f32) -> Vector2<f32> {
        let r = out * self.shoreline(angle);
        self.center + Vector2::new(self.radii.x * r * angle.cos(), self.radii.y * r * angle.sin())
    }

    /// How far its carving reaches from its middle, at most, in meters.
    pub fn reach(&self) -> f32 {
        self.radii.x.max(self.radii.y) * BASIN_REACH * 1.17
    }

    /// About how far `x`, `z` is past its waterline, out of the water, in meters (negative: in it).
    pub fn from_waterline(&self, x: f32, z: f32) -> f32 {
        let (out, angle) = self.polar(x, z);
        (out - 1.0) * (self.at(angle, 1.0) - self.center).norm()
    }

    /// Whether it is a spring (its outlet open), not a pond.
    pub fn is_spring(&self) -> bool {
        self.outlet.is_some()
    }

    /// The ground at `x`, `z`, `ground` before it was carved: the tool's carving, but for its
    /// outlet, eased open over a few degrees and centimeters rather than at once.
    fn carve(&self, x: f32, z: f32, ground: f32) -> f32 {
        let (out, angle) = self.polar(x, z);
        if out >= BASIN_REACH {
            return ground;
        }
        let submerged = (1.0 - out).clamp(0.0, 1.0);
        let core = (submerged / 0.72).min(1.0);
        let shelf = (submerged / 0.23).min(1.0);
        let mut target = if out > 1.0 {
            self.level + ((out - 1.0) * self.depth * 1.7).min(0.24)
        } else {
            self.level - self.depth * (0.77 * core.powf(1.45) + 0.23 * shelf)
        };
        let feather = ((BASIN_REACH - out) / BASIN_FEATHER).min(1.0);
        if let Some((outlet, _)) = self.outlet {
            // The downhill channel kept at the outlet, rather than dammed.
            let open = smoothstep(0.82, 0.92, (angle - outlet).cos()) * smoothstep(0.65, 0.75, out);
            target += (target.min(ground) - target) * open;
        }
        ground + (target - ground) * feather
    }
}

/// A river or a stream: the line it runs along, downstream, and how wide and deep it is cut.
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub name: &'static str,
    /// Its middle, every meter or so, downstream, in x and z.
    pub points: Vec<Vector2<f32>>,
    /// The height of its banks at each point, never rising downstream.
    pub banks: Vec<f32>,
    /// How far its cut reaches either side of its middle, and how deep it is there, in meters.
    pub half_width: f32,
    pub depth: f32,
    /// How far downstream each point is, in meters.
    pub distances: Vec<f32>,
    /// Where its water meets each bank at each point, from the middle, in meters: the right bank
    /// (looking downstream: toward -side, see [`side_of`]) then the left. Each bank wanders on its
    /// own, as the Birch Glade's seeded shorelines do.
    pub waterlines: Vec<[f32; 2]>,
    /// How steeply its water falls at each point, over a few meters either side.
    pub slopes: Vec<f32>,
    /// Whether its cut is the land's own (Fern River's), not cut and shelved by `channelled`.
    pub shaped: bool,
    /// Whether it runs over the cliff's lip as the waterfall, rather than into the river.
    pub falls: bool,
    /// What drives its current.
    pub current: Current,
}

/// How fast a channel's water runs, and what makes it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Current {
    /// Gravity, down its fall, by Manning's formula (see [`Channel::speed`]): the same across it.
    Fall,
    /// Fern River's, as plant_life's prototype exports it (its `_FLOW_SPEED`): fastest in its
    /// middle, slack at its banks, quickened where the falls land ([`river_current`]).
    River,
    /// The upper river's: the falls' own discharge carried through its section, fastest in its
    /// middle ([`upper_current`]).
    Upper,
}

impl Channel {
    /// The height of the water at its `index`th point.
    pub fn water(&self, index: usize) -> f32 {
        self.banks[index] - self.depth * WATER_DOWN
    }

    /// Out of its water toward its right bank (`side` 0) or its left (1) at its `index`th point, a
    /// unit vector: square to it, but Fern River's straight north or south, as its waterlines
    /// are measured.
    pub fn outward(&self, index: usize, side: usize) -> Vector2<f32> {
        let sign = if side == 0 { -1.0 } else { 1.0 };
        if self.current == Current::River { Vector2::y() * sign } else { side_of(&self.points, index) * sign }
    }

    /// How far past its waterlines its water's ribbon reaches under the banks, in meters: as the
    /// Birch Glade lays it, so that the ground, not the ribbon's edge, makes the water's edge.
    pub fn under_banks(&self) -> f32 {
        self.half_width * 0.13 + 0.12
    }

    /// How fast its water runs at its `index`th point, in meters a second: as gravity drives a
    /// channel's water down its fall, by Manning's formula, the speed growing as the square root
    /// of the slope (a channel's roughness and depth taken as a woodland stream's).
    pub fn speed(&self, index: usize) -> f32 {
        let p = self.points[index];
        match self.current {
            Current::Fall => (MANNING * self.slopes[index].max(0.0).sqrt()).clamp(SLOWEST, FASTEST),
            Current::River => river_current(p.x, p.y),
            Current::Upper => upper_current(p.x, p.y),
        }
    }

    /// How fast its water runs at `x`, `z`, near its `index`th point, in meters a second.
    pub fn speed_at(&self, index: usize, x: f32, z: f32) -> f32 {
        match self.current {
            Current::Fall => self.speed(index),
            Current::River => river_current(x, z),
            Current::Upper => upper_current(x, z),
        }
    }
}

/// Across the line `points` at its `i`th point: a unit vector, to the left looking downstream.
pub fn side_of(points: &[Vector2<f32>], i: usize) -> Vector2<f32> {
    let tangent = points[(i + 1).min(points.len() - 1)] - points[i.saturating_sub(1)];
    Vector2::new(-tangent.y, tangent.x).try_normalize(1e-6).unwrap_or(Vector2::x())
}

/// Where a place lies against a channel: by its nearest segment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Near {
    /// That segment's first point, and how far along it toward the next.
    pub index: usize,
    pub t: f32,
    /// How far across from the middle line, and to which side: positive to the left, looking
    /// downstream.
    pub across: f32,
    /// How far from the middle line, the nearest way: across it, but round the outside of a
    /// bend (or past an end), to the point there.
    pub away: f32,
    /// How far downstream.
    pub along: f32,
    pub bank: f32,
    pub water: f32,
    /// Where the water meets the bank on that side, from the middle.
    pub waterline: f32,
}

impl Near {
    pub fn distance(&self) -> f32 {
        self.away
    }

    /// How far past the waterline, out of the water (negative: in it).
    pub fn from_waterline(&self) -> f32 {
        self.away - self.waterline
    }
}

/// How much further than its nearest a stretch of a channel can be and still have a say in its
/// banks' height and its water's, in meters (see `each_near`).
const NEARLY_AS_NEAR: f32 = 0.5;
/// How wide the cells are in which channels' segments are found, in meters.
const CELL: f32 = 8.0;
/// The most channels there can be: the river and the streams.
const MOST_CHANNELS: usize = 2 + STREAMS;

#[derive(Debug, Clone, PartialEq)]
pub struct Terrain {
    hills: Noise,
    /// The phase of the bed's bars and scours: as plant_life's, from the shores' seed.
    pub bed_phase: f32,
    /// The phase of the cliff's fractures: as plant_life's, from its seed (e1cae33).
    pub fracture_phase: f32,
    pub channels: Vec<Channel>,
    /// The springs, one at the head of each stream, then the ponds.
    pub basins: Vec<Basin>,
    cells: HashMap<(i32, i32), Vec<(u32, u32)>>,
    /// The still water left in the hollows of the plateau and the riverbank (see [`Pools`]).
    pub pools: Pools,
    /// plant_life's woodland cabin, on its levelled ground (see `cabin.rs`), if it found a place.
    pub cabin: Option<crate::cabin::Cabin>,
}

/// The still water filling the hollows of the plateau and of Fern River's banks, each to the
/// height at which it would spill out, as plant_life's Fern Falls bakes it (`terrain_pools.py`,
/// fd8d4e3): over the ground's own points, every one's lowest way out to a drain - the water of
/// the channels and basins, or the world's edge - found by a priority flood; where that lies more
/// than [`MIN_POOL_DEPTH`] over the ground somewhere in a hollow, the hollow holds water to it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Pools {
    /// The ground's points, row by row along x: how many to a row, and their heights.
    pub across: usize,
    pub heights: Vec<f32>,
    /// The height of the water standing over each, or NaN where none does.
    pub levels: Vec<f32>,
}

/// How deep a hollow's water must be somewhere for it to be kept, in meters: the tool's.
pub const MIN_POOL_DEPTH: f32 = 0.025;

impl Pools {
    /// The ground point nearest `x`, `z`'s place in the lists.
    fn index(&self, x: f32, z: f32) -> Option<usize> {
        if self.across == 0 {
            return None;
        }
        let half = half_size();
        let (i, j) = (((x + half) / SPACING).round(), ((z + half) / SPACING).round());
        let n = self.across as f32;
        (i >= 0.0 && j >= 0.0 && i < n && j < n).then(|| j as usize * self.across + i as usize)
    }

    /// The height of the pool's water at the ground point nearest `x`, `z`, if one stands there.
    pub fn level(&self, x: f32, z: f32) -> Option<f32> {
        self.index(x, z).map(|k| self.levels[k]).filter(|l| !l.is_nan())
    }

    /// Whether a pool's water stands within `margin` meters of `x`, `z`.
    pub fn near(&self, x: f32, z: f32, margin: f32) -> bool {
        let reach = (margin.max(0.0) / SPACING).ceil() as i32;
        (-reach..=reach).any(|di| (-reach..=reach).any(|dj| self.level(x + di as f32 * SPACING, z + dj as f32 * SPACING).is_some()))
    }
}

/// A height ordered for the flood's queue, least first.
#[derive(PartialEq)]
struct Lowest(f32, usize);

impl Eq for Lowest {}

impl PartialOrd for Lowest {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Lowest {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        other.0.total_cmp(&self.0).then(other.1.cmp(&self.1))
    }
}

impl Terrain {
    /// The land a seed shapes: the same seed, the same land.
    pub fn new(seed: u64) -> Self {
        let mut random = Random(seed ^ 0x7e44_a1d5_0c3b_9f21);
        let mut terrain = Self {
            hills: Noise(seed ^ 0x51ab_02c4_88e1_d7f3),
            bed_phase: 0.0,
            fracture_phase: Random(seed ^ 0xcca7).between(0.0, std::f32::consts::TAU),
            channels: Vec::new(),
            basins: Vec::new(),
            cells: HashMap::new(),
            pools: Pools::default(),
            cabin: None,
        };
        let mut shores = Random(seed ^ 0x5e0e_1a3d_2741_0000);
        terrain.bed_phase = shores.between(0.0, std::f32::consts::TAU);
        terrain.add_river();

        // The streams, each from a spring in the lowland, spread across it, running north into
        // the river.
        let half = half_size();
        for stream in 0..STREAMS {
            let third = 2.0 * half * 0.8 / STREAMS as f32;
            let (west, east) = (-half * 0.8 + third * stream as f32, -half * 0.8 + third * (stream as f32 + 1.0));
            // Not on another stream's course (two streams from one spring), nor where its water
            // would come back past its own course (out of a hollow, past the spring), nor run
            // through the start, nor come out below the river: drawn again if so.
            let mut points;
            let mut tries = 0;
            loop {
                let x = random.between(west, east);
                let spring = Vector2::new(x, random.between(-0.85 * half, river_south(x) - 40.0));
                tries += 1;
                let taken = terrain.channels[1..].iter().any(|c| c.points.iter().any(|p| (p - spring).norm() < SPRINGS_APART));
                points = terrain.trace_down(spring);
                let through_start = points.iter().any(|p| p.norm() < START_DRY);
                // Nor come down below the river's water before it reaches it.
                // (Short of the shore, which falls to the water over its gravel.)
                let shore = SHORE_TOP / SHORE_GRADE;
                let lowest = points.iter().filter(|p| p.y < river_south(p.x) - shore).map(|p| terrain.land(p.x, p.y)).fold(f32::MAX, f32::min);
                let below = lowest < RIVER_WATER + STREAM_DEPTH * WATER_DOWN;
                // Nor bend sharply in its first few meters, where it falls steeply from its
                // spring: equally near two stretches of it at different heights inside the bend,
                // the ground would step (further down, its fall is gentle and its turns rounded).
                let heading = |j: usize| {
                    let d = points[(j + 2).min(points.len() - 1)] - points[j];
                    d.y.atan2(d.x)
                };
                let folds = (2..points.len().min(12)).any(|j| (points[j] - spring).norm() < (points[j - 1] - spring).norm())
                    || (0..points.len().min(10).saturating_sub(2)).any(|j| {
                        let turn = (heading(j) - heading(0) + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                        turn.abs() > 0.8
                    });
                if (!taken && !comes_back(&points) && !through_start && !below && !folds) || tries >= 50 {
                    break;
                }
            }
            const NAMES: [&str; STREAMS] = ["Stream", "Second stream", "Third stream"];
            terrain.add_channel(NAMES[stream], points, 1.1, STREAM_DEPTH, &mut shores);
            terrain.lower_into_river(terrain.channels.len() - 1);
        }
        // The upper river, across the plateau to the waterfall's lip.
        terrain.add_upper_river();
        for channel in &mut terrain.channels {
            channel.slopes = slopes_of(channel);
        }

        // A spring at each stream's head, as the Birch Glade's Alder Spring feeds Fern Stream:
        // its longer radius along its outlet, its level just over its stream's water a little way
        // down.
        let mut basins = Random(seed ^ 0xba51_7500_0000_0061);
        for c in 1..terrain.channels.len() {
            let channel = &terrain.channels[c];
            if channel.falls {
                continue;
            }
            let head = channel.points[0];
            let k = channel.distances.iter().position(|&d| d >= SPRING_LEVEL_FROM).unwrap_or(channel.points.len() - 1);
            let toward = channel.points[k] - head;
            let radii = if toward.x.abs() >= toward.y.abs() {
                Vector2::new(SPRING_RADII.0, SPRING_RADII.1)
            } else {
                Vector2::new(SPRING_RADII.1, SPRING_RADII.0)
            };
            const NAMES: [&str; STREAMS] = ["Spring", "Second spring", "Third spring"];
            let name = NAMES[c - 1];
            let mut spring = Basin::new(name, head, radii, SPRING_DEPTH, channel.water(k) + 0.012, &mut basins);
            spring.outlet = Some(((toward.y / radii.y).atan2(toward.x / radii.x), c));
            terrain.basins.push(spring);
        }
        // And still ponds, in hollows of their own: out of the way of the water and the start,
        // on ground about level, the first not far from the start. Each at the tool's level, a
        // little under the ground at its middle.
        const POND_NAMES: [&str; PONDS] = ["Pond", "Second pond", "Third pond"];
        let forest = crate::forest::HALF_EXTENT - 12.0;
        let springs = terrain.basins.len();
        for attempt in 0..2000 {
            if terrain.basins.len() >= springs + PONDS {
                break;
            }
            let first = terrain.basins.len() == springs;
            let grows = basins.between(1.0, POND_GROWS);
            let radii = Vector2::new(POND_RADII.0, POND_RADII.1) * grows;
            let center = if first {
                // (Further out the longer none is found near: the shore and the hills close by
                // can leave nowhere level enough.)
                let (angle, away) = (basins.between(0.0, std::f32::consts::TAU), basins.between(18.0, (34.0 + attempt as f32 * 0.1).min(90.0)));
                Vector2::new(angle.cos(), angle.sin()) * away
            } else {
                Vector2::new(basins.between(-forest, forest), basins.between(-forest, forest))
            };
            let reach = radii.x.max(radii.y) * BASIN_REACH * 1.17;
            let off_cliff = (center.y - cliff_z(center.x)).abs() > 12.0 + reach;
            if center.norm() < 12.0 + reach || terrain.wet(center.x, center.y, reach + 6.0) || !off_cliff {
                continue;
            }
            let heights: Vec<f32> = (0..12)
                .map(|k| {
                    let angle = k as f32 * std::f32::consts::TAU / 12.0;
                    let at = center + Vector2::new(radii.x * angle.cos(), radii.y * angle.sin()) * BASIN_REACH;
                    terrain.channelled(at.x, at.y)
                })
                .collect();
            let (low, high) = heights.iter().fold((f32::MAX, f32::MIN), |(l, h), &y| (l.min(y), h.max(y)));
            if high - low > 0.45 {
                continue;
            }
            let level = terrain.channelled(center.x, center.y) - (POND_DEPTH * 0.24).min(0.22);
            let name = POND_NAMES[terrain.basins.len() - springs];
            terrain.basins.push(Basin::new(name, center, radii, POND_DEPTH, level, &mut basins));
        }
        // The cabin, its ground levelled before the hollows are filled.
        terrain.cabin = crate::cabin::Cabin::site(seed, &terrain, |x, z| terrain.height(x, z));
        terrain.pools = terrain.find_pools();
        terrain
    }

    /// Whether any water - a channel's, or a basin's - lies within `margin` meters of `x`, `z`,
    /// measured to the channels' middles, past their cuts.
    pub fn water_within(&self, x: f32, z: f32, margin: f32) -> bool {
        let at = Vector2::new(x, z);
        self.channels.iter().any(|c| c.points.iter().any(|p| (p - at).norm() < c.half_width + margin))
            || self.basins.iter().any(|b| (at - b.center).norm() < b.reach() + margin)
    }

    /// Fills the hollows of the plateau and the riverbank to their spill heights: the tool's
    /// `spill_heights` and `add_terrain_pools`, over the ground's own points and triangles.
    fn find_pools(&self) -> Pools {
        let half = half_size();
        let across = (2.0 * half / SPACING).round() as usize + 1;
        let point = |k: usize| Vector2::new(-half + (k % across) as f32 * SPACING, -half + (k / across) as f32 * SPACING);
        // Each point's height, and whether it is in water already - a drain.
        let mut heights = vec![0.0f32; across * across];
        let mut drains = vec![false; across * across];
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
        let rows_per = across.div_ceil(threads);
        std::thread::scope(|scope| {
            for (chunk, (heights, drains)) in heights.chunks_mut(rows_per * across).zip(drains.chunks_mut(rows_per * across)).enumerate() {
                scope.spawn(move || {
                    for (k, (height, drain)) in heights.iter_mut().zip(drains.iter_mut()).enumerate() {
                        let p = point(chunk * rows_per * across + k);
                        *height = self.height(p.x, p.y);
                        *drain = self.from_water(p.x, p.y, 1.0) < 0.0;
                    }
                });
            }
        });
        // The world's edge drains too, as the tool's terrain's boundary.
        for k in 0..across {
            for edge in [k, (across - 1) * across + k, k * across, k * across + across - 1] {
                drains[edge] = true;
            }
        }
        // Each point's lowest way out: the highest point it must pass over to reach a drain.
        let mut levels = vec![f32::INFINITY; across * across];
        let mut queue = std::collections::BinaryHeap::new();
        for (k, _) in drains.iter().enumerate().filter(|(_, d)| **d) {
            levels[k] = heights[k];
            queue.push(Lowest(heights[k], k));
        }
        while let Some(Lowest(level, k)) = queue.pop() {
            if level != levels[k] {
                continue;
            }
            let (i, j) = ((k % across) as i64, (k / across) as i64);
            // Its neighbours along the ground's triangles' edges: either way along x and z, and
            // across the diagonal each square is cut along (see `build_chunk`).
            for (di, dj) in [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)] {
                let (ni, nj) = (i + di, j + dj);
                if ni < 0 || nj < 0 || ni >= across as i64 || nj >= across as i64 {
                    continue;
                }
                let n = nj as usize * across + ni as usize;
                let spill = level.max(heights[n]);
                if spill < levels[n] {
                    levels[n] = spill;
                    queue.push(Lowest(spill, n));
                }
            }
        }
        // Kept where some point of a hollow lies deep enough under its level; only on the
        // plateau and the riverbank, as the tool's two terrain surfaces.
        let retained: std::collections::HashSet<u32> =
            levels.iter().zip(&heights).filter(|(l, h)| **l - **h >= MIN_POOL_DEPTH).map(|(l, _)| l.to_bits()).collect();
        let levels = levels
            .iter()
            .zip(&heights)
            .enumerate()
            .map(|(k, (&level, &height))| {
                let p = point(k);
                let plateau = p.y >= cliff_z(p.x) + step(p.x);
                let riverbank = p.y <= cliff_z(p.x) && p.y >= river_south(p.x) - 16.0;
                if level - height > 1e-4 && retained.contains(&level.to_bits()) && (plateau || riverbank) { level } else { f32::NAN }
            })
            .collect();
        Pools { across, heights, levels }
    }

    /// Calls `visit` with each basin whose carving reaches `x`, `z`.
    fn each_basin(&self, x: f32, z: f32, mut visit: impl FnMut(&Basin)) {
        for basin in &self.basins {
            let reach = basin.reach();
            if (x - basin.center.x).abs() < reach && (z - basin.center.y).abs() < reach {
                visit(basin);
            }
        }
    }

    /// Eases a stream's banks down over its last meters, so that its water comes to the river's
    /// height where they meet, as plant_life's water join tool eases a tributary into the river.
    fn lower_into_river(&mut self, stream: usize) {
        let end = *self.channels[stream].points.last().expect("a stream has points");
        let Some((_, river_water)) = self.along(0, end.x, end.y) else {
            return;
        };
        let channel = &mut self.channels[stream];
        let target = river_water + channel.depth * WATER_DOWN;
        let mut from_end = 0.0;
        for i in (0..channel.points.len()).rev() {
            if i + 1 < channel.points.len() {
                from_end += (channel.points[i + 1] - channel.points[i]).norm();
            }
            let ease = smoothstep(JOIN_EASE, 0.0, from_end);
            let bank = channel.banks[i];
            channel.banks[i] = bank + (target.min(bank) - bank) * ease;
        }
        // Still never rising downstream.
        for i in 1..channel.banks.len() {
            channel.banks[i] = channel.banks[i].min(channel.banks[i - 1]);
        }
    }

    /// Where `x`, `z` lies against the channel `channel`, if within its cut and the easing past it.
    pub fn near(&self, channel: usize, x: f32, z: f32) -> Option<Near> {
        let mut found = None;
        self.each_near(x, z, |c, near| {
            if c == channel {
                found = Some(near);
            }
        });
        found
    }

    /// How far `x`, `z` is from the middle of the channel `channel`, and the height of its water
    /// there, if it is within its cut and the easing past it.
    pub fn along(&self, channel: usize, x: f32, z: f32) -> Option<(f32, f32)> {
        self.near(channel, x, z).map(|n| (n.distance(), n.water))
    }

    /// The land's own height, before any stream is cut into it: the prototype's plateau, cliff,
    /// ledge and riverbed (its `terrain_point`, `shelf` and `riverbed`), measured from its cliff
    /// line along z; and past where it ends, the plateau's inland and the lowland, with hills.
    fn land(&self, x: f32, z: f32) -> f32 {
        let y = z - FERN_ORIGIN_Z;
        let edge = bank(x);
        let hills = |amount: f32| HILLS * amount * (self.hills.at(x / HILL_SIZE, z / HILL_SIZE) - 0.5) * 2.0;
        // The upper river's section here, and how far across it (1 at its waterline).
        let distance = y - edge;
        let (center, left, right, depth, level) = upper_bed_profile(distance.max(0.0));
        let width = right - left;
        let bank_width = if x < center { center - left } else { right - center };
        let across = (x - center).abs() / bank_width;
        let from_shore = (across - 1.0) * bank_width;
        let by_upper = distance >= 0.0 && from_shore < UPPER_SHOULDER;
        // (The step measured only near it: it is never further back than STEP_MOST. Not before
        // it even by the upper river: the ground's wall up to it would stand in front of the
        // face where its relief sets it back; the face's cap covers the gap, the river's bed.)
        if y >= edge + STEP_MOST || y >= edge + step(x) {
            // The plateau: its trail kept clear of the knolls, which ease off at the lip; rising
            // gently inland, as the upper river's water does, and its hills easing off by it.
            let trail = ((y - trail_center(x)).abs() - 1.0).mul_add(0.5, 0.0).clamp(0.0, 1.0);
            let knolls = 0.21 * (x * 0.43 + y * 0.27).sin() + 0.17 * (y * 0.8 - x * 0.11).cos();
            let lip = (-((y - edge) / 1.4).powi(2)).exp();
            let off_river = smoothstep(width * 0.5 + 2.0, width * 0.5 + 24.0, (x - center).abs());
            let dry = plateau(x)
                + UPPER_GRADE * distance.max(0.0)
                + knolls * trail * (1.0 - lip)
                + hills(smoothstep(28.0, 60.0, y - edge) * off_river);
            if distance < 0.0 {
                return dry;
            }
            if across <= 1.0 {
                // The upper river's bed, as the prototype's (11b6d76): a rounded trough.
                return level - depth * upper_depth_fraction(across);
            }
            let ground = if by_upper {
                // Its bank, from its waterline up to the plateau over its first 45 cm, with its
                // low berm; and a shoulder a little over its water where the plateau dips lower,
                // easing off from 0.6 to 1.65 m out (the prototype's).
                let blend = (from_shore / 0.45).clamp(0.0, 1.0);
                let berm = 0.24 * blend * (1.0 - blend);
                let shoulder = (level + 0.24 - dry).max(0.0) * ((UPPER_SHOULDER - from_shore) / 1.05).clamp(0.0, 1.0);
                level * (1.0 - blend) + (dry + shoulder) * blend + berm
            } else {
                dry
            };
            // Eroded pockets by the lip, out of the channel, holding water behind their rims
            // (plant_life fd8d4e3): each its middle along x and inland, and its radii.
            let mut pocketed = ground;
            for (pocket_x, pocket_distance, radius_x, radius_y) in [(2.75, 1.45, 0.82, 0.72), (-4.8, 1.65, 0.73, 0.72), (3.05, 3.42, 0.72, 0.83)] {
                let radius = ((x - pocket_x) / radius_x).powi(2) + ((distance - pocket_distance) / radius_y).powi(2);
                pocketed -= 0.29 * (1.0 - radius).clamp(0.0, 1.0).powi(2);
            }
            pocketed
        } else {
            // The ledge along the cliff's foot, and the near bank falling from its edge into the
            // river, one in three; the river; the far shore. No walls.
            let from_ledge = (edge - ledge_width(x)) - y;
            let near = ledge_height(x) - NEAR_BANK_GRADE * from_ledge.max(0.0);
            let across = z - river_north(x);
            let width = river_width(x);
            let river = if across < -width {
                // The far shore, rising out of the water over gravel, then the lowland.
                let out = -across - width;
                let relief = 0.27 * (x * 0.40).sin() + 0.16 * (x * 1.38).cos();
                let shore = (out * SHORE_GRADE).min(SHORE_TOP) + relief * (out / 3.0).clamp(0.0, 1.0);
                let beyond = (out - SHORE_TOP / SHORE_GRADE).max(0.0);
                shore + LOWLAND_RISE * beyond + hills(LOWLAND_HILLS * smoothstep(0.0, 25.0, beyond))
            } else {
                // The riverbed, deepest a little toward the cliff, and the plunge pool where the
                // waterfall lands; at the ford, a gravel bar.
                let t = (-across / width).clamp(0.0, 1.0);
                let landing = cliff_z(FALL_X) - landing_out();
                let deep = -RIVER_DEPTH * (std::f32::consts::PI * t).sin().max(0.0).powf(1.44)
                    - 0.65 * (-((x - FALL_X) / 3.4).powi(2) - ((z - landing) / 2.4).powi(2)).exp();
                let bar = RIVER_WATER - FORD_DEPTH * (std::f32::consts::PI * t).sin().max(0.0);
                deep + (bar - deep) * ford(x)
            };
            // Gravel bars along the far shore (plant_life 11b6d76), the prototype's three tiled
            // along the river every 78 m: each its middle along x, its length and height.
            let mut river = river;
            let shore_offset = across + width;
            let tiled = (x + PROTOTYPE_WIDTH * 0.5).rem_euclid(PROTOTYPE_WIDTH) - PROTOTYPE_WIDTH * 0.5;
            for (bar_x, length, height) in [(-20.0, 4.8, 0.68), (8.5, 5.2, 1.04), (24.0, 3.65, 0.72)] {
                for shift in [-PROTOTYPE_WIDTH, 0.0, PROTOTYPE_WIDTH] {
                    let along = tiled - bar_x - shift;
                    let cross = shore_offset - 0.61 - 0.12 * along;
                    river += height * (-(along / length).powi(2) - (cross / 1.25).powi(2)).exp();
                }
            }
            // The near bank down to the water; under it, the riverbed (they meet at the
            // waterline, where the bed's profile starts).
            if near >= RIVER_WATER { near } else { river }
        }
    }

    /// The cliff's foot at `x`: the ground just in front of its face, the ledge.
    pub fn cliff_foot(&self, x: f32) -> f32 {
        self.land(x, cliff_z(x) - 0.3)
    }

    /// The cliff's top at `x`: the plateau's height just behind its face.
    pub fn cliff_top(&self, x: f32) -> f32 {
        self.land(x, cliff_z(x) + step(x) + 0.05)
    }

    /// Where to stand at `x`, `z`: on the ground there - unless that is in the cliff's rock, from
    /// its face's line back to where the plateau's ground begins, where [`Terrain::height`] is
    /// still the ledge's at its foot: then just behind it, on the plateau.
    pub fn standing_place(&self, x: f32, z: f32) -> Vector3<f32> {
        let back = cliff_z(x) + step(x);
        let z = if z > cliff_z(x) && z < back + 0.3 { back + 0.3 } else { z };
        Vector3::new(x, self.height(x, z), z)
    }

    /// The rock of the lip at `x`: the cliff's rim, its height and where it stands along z - what
    /// the upper river's water goes over (the prototype's plateau rim, 76a79b1).
    pub fn lip_rock(&self, x: f32) -> (f32, f32) {
        (self.cliff_top(x), cliff_z(x) + rim(x))
    }

    /// The upper river's bed at `x`, `z`: the ground, or over the cliff's top where the ground
    /// only steps up to the plateau behind the face.
    pub fn upper_bed(&self, x: f32, z: f32) -> f32 {
        self.height(x, z.max(cliff_z(x) + step(x) + 0.05))
    }

    /// Lays Fern River along the cliff's foot as the first channel: its middle line from the
    /// world's western edge to its eastern, its water level, its waterlines at the ledge's face
    /// and where the far shore rises out of it. Its cut is the land's own.
    fn add_river(&mut self) {
        let half = half_size();
        let points: Vec<Vector2<f32>> = (0..=(2.0 * half) as usize)
            .map(|step| {
                let x = -half + step as f32;
                Vector2::new(x, river_north(x) - river_width(x) * 0.5)
            })
            .collect();
        let mut distances = Vec::with_capacity(points.len());
        let mut distance = 0.0;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                distance += (p - points[i - 1]).norm();
            }
            distances.push(distance);
        }
        // Looking downstream (east), the right bank is the far shore, the left the ledge: each
        // where the ground first rises out of the water, out from the middle.
        let out_of_water = |p: Vector2<f32>, side: f32| {
            let mut away = 0.0;
            while away < RIVER_WIDTH && self.land(p.x, p.y + side * away) < RIVER_WATER {
                away += 0.05;
            }
            away
        };
        let waterlines = points.iter().map(|&p| [out_of_water(p, -1.0), out_of_water(p, 1.0)]).collect();
        let banks = vec![RIVER_WATER + RIVER_DEPTH * WATER_DOWN; points.len()];
        let index = self.channels.len() as u32;
        let reach = RIVER_HALF_WIDTH * (1.0 + BANK_EASE);
        for i in 0..points.len() - 1 {
            let (a, b) = (points[i], points[i + 1]);
            let (x0, z0) = cell_of(a.x.min(b.x) - reach, a.y.min(b.y) - reach);
            let (x1, z1) = cell_of(a.x.max(b.x) + reach, a.y.max(b.y) + reach);
            for cx in x0..=x1 {
                for cz in z0..=z1 {
                    self.cells.entry((cx, cz)).or_default().push((index, i as u32));
                }
            }
        }
        let slopes = vec![0.0; points.len()];
        self.channels.push(Channel {
            name: "Fern River",
            points,
            banks,
            half_width: RIVER_HALF_WIDTH,
            depth: RIVER_DEPTH,
            distances,
            waterlines,
            slopes,
            shaped: true,
            falls: false,
            current: Current::River,
        });
    }

    /// Where the upper river's water meets its banks `distance` meters inland, along x, west then
    /// east: the prototype's `section_shores`, the first place either side of its middle the bed
    /// rises out of its water, a step of 23 cm at a time and then narrowed down; easing from its
    /// nominal width over its last 55 cm into the lip.
    pub fn upper_shores(&self, distance: f32) -> (f32, f32) {
        let (center, width, _, level) = upper_reach(distance);
        let z = cliff_z(center) + distance;
        let nominal = (center - width * 0.5, center + width * 0.5);
        if distance <= 0.0 {
            return nominal;
        }
        let shore = |direction: f32, nominal: f32| {
            let mut wet = center;
            let mut dry = None;
            for step in 1..65 {
                let x = center + direction * step as f32 * 0.23;
                if self.land(x, z) >= level {
                    dry = Some(x);
                    break;
                }
                wet = x;
            }
            let Some(mut dry) = dry else {
                return nominal;
            };
            for _ in 0..10 {
                let middle = (wet + dry) * 0.5;
                if self.land(middle, z) < level { wet = middle } else { dry = middle }
            }
            (wet + dry) * 0.5
        };
        let weight = (distance / 0.55).clamp(0.0, 1.0);
        let (left, right) = (shore(-1.0, nominal.0), shore(1.0, nominal.1));
        (nominal.0 + (left - nominal.0) * weight, nominal.1 + (right - nominal.1) * weight)
    }

    /// Lays the upper river across the plateau as a channel: from the world's northern edge down
    /// its wandering middle line to the cliff's lip, its water level across, rising upstream, its
    /// waterlines its sides. Its cut, like Fern River's, is the land's own.
    fn add_upper_river(&mut self) {
        let half = half_size();
        let length = (half - 1.0 - cliff_z(FALL_X)).floor();
        // A point a meter down to where the falls' sheet takes over, on its level water.
        let inland: Vec<f32> = (0..length as usize).map(|k| length - k as f32).chain([JOIN_DISTANCE]).collect();
        let points: Vec<Vector2<f32>> = inland
            .iter()
            .map(|&distance| {
                let (center, _, _, _) = upper_reach(distance);
                Vector2::new(center, cliff_z(center) + distance)
            })
            .collect();
        let mut distances = Vec::with_capacity(points.len());
        let mut distance = 0.0;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                distance += (p - points[i - 1]).norm();
            }
            distances.push(distance);
        }
        let banks = points.iter().map(|p| upper_reach(p.y - cliff_z(p.x)).3 + UPPER_DEPTH * WATER_DOWN).collect();
        // Its water out to where its bed first rises out of it either side (looking downstream,
        // south, its right bank is to the west).
        let waterlines = points
            .iter()
            .zip(&inland)
            .map(|(p, &distance)| {
                let (left, right) = self.upper_shores(distance);
                [p.x - left, right - p.x]
            })
            .collect();
        let index = self.channels.len() as u32;
        let reach = UPPER_WIDTH * 0.5 + 1.0 + UPPER_SHOULDER + 1.0;
        for i in 0..points.len() - 1 {
            let (a, b) = (points[i], points[i + 1]);
            let (x0, z0) = cell_of(a.x.min(b.x) - reach, a.y.min(b.y) - reach);
            let (x1, z1) = cell_of(a.x.max(b.x) + reach, a.y.max(b.y) + reach);
            for cx in x0..=x1 {
                for cz in z0..=z1 {
                    self.cells.entry((cx, cz)).or_default().push((index, i as u32));
                }
            }
        }
        let slopes = vec![0.0; points.len()];
        self.channels.push(Channel {
            name: "Fern Upper River",
            points,
            banks,
            half_width: UPPER_WIDTH * 0.5,
            depth: UPPER_DEPTH,
            distances,
            waterlines,
            slopes,
            shaped: true,
            falls: true,
            current: Current::Upper,
        });
    }

    /// Whether nothing grows at `x`, `z`: in the water or within `margin` meters of it, or on the
    /// cliff - its face, the ledge's worn path along its foot and the gravel bank below it.
    pub fn bare(&self, x: f32, z: f32, margin: f32) -> bool {
        let cliff = cliff_z(x);
        // (The near bank too, gravel from the water up to the ledge: nothing hides the cliff's
        // foot.)
        let on_cliff = z > river_north(x) - 0.5 && z < cliff + step(x) + 1.0;
        // The prototype's trail up the plateau's ramp, kept clear (its trees 1.9 m off it).
        let y = z - FERN_ORIGIN_Z;
        let on_trail = z > cliff && x < -3.0 && (y - trail_center(x)).abs() < 1.9;
        // And the way across the ford, from the far shore up onto the plateau.
        let by_cabin = self.cabin.is_some_and(|cabin| cabin.clears(x, z, margin));
        on_cliff || on_trail || by_cabin || self.on_crossing(x, z) || self.wet(x, z, margin)
    }

    /// Whether `x`, `z` lies on the way across the ford, kept clear.
    pub fn on_crossing(&self, x: f32, z: f32) -> bool {
        (x - FORD_X).abs() < 3.0 && z > river_south(x) - 8.0 && z < cliff_z(x) + 6.0
    }

    /// The ground's height at `x`, `z`: the land, with the channels cut into it, then the basins,
    /// then the beds under all the water shaped.
    pub fn height(&self, x: f32, z: f32) -> f32 {
        let mut ground = self.channelled(x, z);
        self.each_basin(x, z, |basin| ground = basin.carve(x, z, ground));
        let ground = self.bed(x, z, ground);
        match &self.cabin {
            Some(cabin) => cabin.level_ground(x, z, ground),
            None => ground,
        }
    }

    /// The ground at `x`, `z` with the channels cut into it and their banks shaped.
    fn channelled(&self, x: f32, z: f32) -> f32 {
        let land = self.land(x, z);
        let mut cut = land;
        self.each_near(x, z, |channel, near| {
            let channel = &self.channels[channel];
            if channel.shaped {
                return;
            }
            let (w, distance, bank) = (channel.half_width, near.distance(), near.bank);
            let here = if distance < w {
                let share = 1.0 - (distance / w).powi(2);
                bank - channel.depth * share * share
            } else {
                // Past the bank, easing back up to the land, where the bank is lower than it.
                bank + (land - bank).max(0.0) * smoothstep(w, w * (1.0 + BANK_EASE), distance)
            };
            cut = cut.min(here);
        });
        // Then the shelves along each waterline, as the Birch Glade shapes them: a shallow slope
        // into the water, gravel to wade on, and a steeper rise out of it; deeper beyond.
        //
        // Where two channels' shelves meet - a stream running into the river - each one's change
        // to the cut is taken apart: the deepest lowering of any; and the highest raising of any,
        // but only where the place is out of every other channel's water (so that the river's
        // bank does not dam a stream's mouth). Each change fades to nothing at the edge of its
        // channel's reach, so the ground has no step where a channel comes into reach or goes.
        let mut nears: [Option<(f32, Near)>; MOST_CHANNELS] = [None; MOST_CHANNELS];
        self.each_near(x, z, |channel, near| {
            let total = *self.channels[channel].distances.last().expect("a channel has points");
            nears[channel] = Some((total, near));
        });
        // (Fern River's shore is the prototype's own; a stream's shelves still meet it.)
        let shaped: [bool; MOST_CHANNELS] = std::array::from_fn(|c| self.channels.get(c).is_some_and(|ch| ch.shaped));
        let mut lowest = 0.0f32;
        let mut highest = 0.0f32;
        for (c, found) in nears.iter().enumerate() {
            let Some((total, near)) = *found else {
                continue;
            };
            if shaped[c] {
                continue;
            }
            let offset = near.from_waterline();
            if offset >= SHELF_OUT {
                continue;
            }
            let ends = (near.along / 0.7).min((total - near.along) / 0.7).clamp(0.0, 1.0);
            let mut target = cut;
            if offset > -SHELF_IN {
                let influence = ((offset + SHELF_IN) / 0.44).min((SHELF_OUT - offset) / 0.43).min(1.0) * ends;
                let profile = near.water + offset * if offset < 0.0 { SHELF_FALL } else { SHELF_RISE };
                target = cut + (profile - cut) * influence;
            }
            // Past the shelf, down to deeper water, from the shelf as it eases off.
            if offset < -BEYOND_SHELF {
                let deep = target.min(near.water - BEYOND_SHELF);
                target += (deep - target) * smoothstep(-BEYOND_SHELF, -SHELF_IN, offset) * ends;
            }
            let change = target - cut;
            if change < 0.0 {
                lowest = lowest.min(change);
            } else {
                let dry = nears
                    .iter()
                    .enumerate()
                    .filter(|(o, other)| *o != c && other.is_some())
                    .map(|(_, other)| smoothstep(-0.2, 0.2, other.expect("some").1.from_waterline()))
                    .product::<f32>();
                highest = highest.max(change * dry);
            }
        }
        cut + lowest + highest
    }

    /// The bed under the water, as plant_life's `dress_channel_beds` shapes it: wherever the
    /// ground lies at least [`BED_CLEAR`] under a channel's water, low gravel bars and troughs
    /// alternating along the current, the deeper runs scoured, raised or lowered more the deeper
    /// the water, never to within [`BED_CLEAR`] of its surface. `ground` is the ground there
    /// before. Where two channels' water lies over it - where a stream runs into the river, both
    /// at one height - each one's relief, along its own current, is blended by how much of it
    /// there is, so that the bed has no step where one gives way to the other. A basin's bed is
    /// shaped the same, along its own flow coordinates; where a stream's head lies in its spring,
    /// the spring's water, not the stream's, is over it, as the join trims the stream there.
    fn bed(&self, x: f32, z: f32, ground: f32) -> f32 {
        let (mut weight, mut relief, mut water) = (0.0f32, 0.0f32, 0.0f32);
        let mut most = 0.0f32;
        let mut covered = 0.0f32;
        let mut add = |along: f32, cross: f32, level: f32, envelope: f32| {
            let bar = (along * 1.18 + 1.65 * cross + self.bed_phase).sin();
            let scour = (along * 0.51 - 2.1 * cross + self.bed_phase).cos();
            let texture = (along * 5.1 + cross * 8.6).sin() * (cross * 6.7 - along * 2.2).cos();
            weight += envelope;
            relief += envelope * (0.079 * bar + 0.062 * scour + 0.018 * texture);
            water += envelope * level;
            most = most.max(envelope);
        };
        self.each_basin(x, z, |basin| {
            // Within its water's surface, faded over its last few centimeters.
            let (out, _) = basin.polar(x, z);
            let inside = smoothstep(0.0, 0.15, (BASIN_WATER - out) * basin.radii.x.min(basin.radii.y));
            covered = covered.max(inside);
            let envelope = ((basin.level - ground - BED_CLEAR) / 0.22).clamp(0.0, 1.0) * inside;
            if envelope > 0.0 {
                // Its flow coordinates, as the tool lays them: meters across it, from its corner.
                add(x - basin.center.x + basin.radii.x, z - basin.center.y + basin.radii.y, basin.level, envelope);
            }
        });
        self.each_near(x, z, |channel, near| {
            let channel = &self.channels[channel];
            // Within the water's ribbon (see `water.rs`), which reaches under the banks.
            // (Faded over its last few centimeters: out over another channel's water, where a
            // stream ends in the river, its edge is no bank.)
            let under = channel.under_banks();
            let inside = smoothstep(0.0, 0.15, near.waterline + under - near.distance());
            let depth = near.water - ground;
            let envelope = ((depth - BED_CLEAR) / 0.22).clamp(0.0, 1.0) * inside * (1.0 - covered);
            if envelope <= 0.0 {
                return;
            }
            // The ribbon's flow coordinates there: along, downstream; across, from its right edge.
            let i = near.index;
            let j = (i + 1).min(channel.points.len() - 1);
            let right = channel.waterlines[i][0] + (channel.waterlines[j][0] - channel.waterlines[i][0]) * near.t + under;
            add(near.along, near.across + right, near.water, envelope);
        });
        if weight <= 0.0 {
            return ground;
        }
        (water / weight - BED_CLEAR).min(ground + relief / weight * most)
    }

    /// The water `x`, `z` is in, if any: its surface's height, and its current there - which way
    /// and how fast it runs, in meters a second along x and z. A channel's runs down it as fast as
    /// its water does there (Fern River's and the upper river's by the prototype's `_FLOW_SPEED`
    /// field, as plant_life's notes say a swimming controller should), less in its shallows;
    /// ponds, springs and pools lie still. Where waters meet, the highest.
    pub fn water_at(&self, x: f32, z: f32) -> Option<(f32, Vector2<f32>)> {
        let ground = self.height(x, z);
        let mut found: Option<(f32, Vector2<f32>)> = None;
        let take = |level: f32, current: Vector2<f32>, found: &mut Option<(f32, Vector2<f32>)>| {
            if level > ground && found.is_none_or(|(highest, _)| level > highest) {
                *found = Some((level, current));
            }
        };
        self.each_near(x, z, |c, near| {
            if near.from_waterline() < 0.0 {
                let channel = &self.channels[c];
                let i = near.index.min(channel.points.len() - 2);
                let down = (channel.points[i + 1] - channel.points[i]).try_normalize(1e-6).unwrap_or_default();
                let speed = channel.speed_at(near.index, x, z) * current_by_depth(near.water - ground);
                take(near.water, down * speed, &mut found);
            }
        });
        for basin in &self.basins {
            if (Vector2::new(x, z) - basin.center).norm() < basin.reach() && basin.from_waterline(x, z) < 0.0 {
                take(basin.level, Vector2::zeros(), &mut found);
            }
        }
        if let Some(level) = self.pools.level(x, z) {
            take(level, Vector2::zeros(), &mut found);
        }
        found
    }

    /// How deep the water stands over the ground at `x`, `z`, in meters: 0 out of it.
    pub fn water_depth(&self, x: f32, z: f32) -> f32 {
        let ground = self.height(x, z);
        let mut depth = 0.0f32;
        self.each_near(x, z, |_, near| {
            if near.from_waterline() < 0.0 {
                depth = depth.max(near.water - ground);
            }
        });
        for basin in &self.basins {
            if (Vector2::new(x, z) - basin.center).norm() < basin.reach() && basin.from_waterline(x, z) < 0.0 {
                depth = depth.max(basin.level - ground);
            }
        }
        if let Some(level) = self.pools.level(x, z) {
            depth = depth.max(level - ground);
        }
        depth.max(0.0)
    }

    /// How far `x`, `z` is from the nearest waterline, in meters - negative in the water - and
    /// `most` where no water is near: the channels' and basins' own waterlines, measured, not
    /// sampled, so it changes smoothly from place to place.
    pub fn from_water(&self, x: f32, z: f32, most: f32) -> f32 {
        let mut nearest = most;
        self.each_near(x, z, |_, near| nearest = nearest.min(near.from_waterline()));
        for basin in &self.basins {
            if (Vector2::new(x, z) - basin.center).norm() < basin.reach() {
                nearest = nearest.min(basin.from_waterline(x, z));
            }
        }
        nearest
    }

    /// Whether `x`, `z` is under water, or nearer to it than `margin` meters.
    pub fn wet(&self, x: f32, z: f32, margin: f32) -> bool {
        let mut wet = false;
        self.each_near(x, z, |_, near| wet |= near.from_waterline() < margin);
        for basin in &self.basins {
            wet |= (Vector2::new(x, z) - basin.center).norm() < basin.reach() + margin && basin.from_waterline(x, z) < margin;
        }
        wet || self.pools.near(x, z, margin)
    }

    /// Calls `visit` with each channel whose cut (and the easing past it) reaches `x`, `z`, and
    /// where the place lies against it.
    fn each_near(&self, x: f32, z: f32, mut visit: impl FnMut(usize, Near)) {
        let Some(segments) = self.cells.get(&cell_of(x, z)) else {
            return;
        };
        // Each channel's nearest segment.
        let mut best: [Option<(f32, usize, f32)>; MOST_CHANNELS] = [None; MOST_CHANNELS];
        // (The nearest segment can change from one to the next at a bend, its `across` with it;
        // but the distance is to the nearest point of either, and so has no step there.)
        let at = Vector2::new(x, z);
        for &(channel, first) in segments {
            let c = &self.channels[channel as usize];
            let i = first as usize;
            let (a, b) = (c.points[i], c.points[i + 1]);
            let along = b - a;
            let t = ((at - a).dot(&along) / along.norm_squared().max(1e-8)).clamp(0.0, 1.0);
            let distance = (at - (a + along * t)).norm();
            let slot = &mut best[channel as usize];
            if slot.is_none_or(|(d, _, _)| distance < d) {
                *slot = Some((distance, i, t));
            }
        }
        // Each channel's banks and water, blended over every segment of it nearly as near as its
        // nearest: where two stretches of it are about as near - inside a bend - their heights
        // given way one to the other gradually, not at once. (A game's: the nearest alone
        // stepped where a stream falls steeply round a bend near its spring.)
        let mut blended: [(f32, f32, f32); MOST_CHANNELS] = [(0.0, 0.0, 0.0); MOST_CHANNELS];
        for &(channel, first) in segments {
            let Some((nearest, _, _)) = best[channel as usize] else {
                continue;
            };
            let c = &self.channels[channel as usize];
            let i = first as usize;
            let (a, b) = (c.points[i], c.points[i + 1]);
            let along = b - a;
            let t = ((at - a).dot(&along) / along.norm_squared().max(1e-8)).clamp(0.0, 1.0);
            let distance = (at - (a + along * t)).norm();
            let weight = 1.0 - (distance - nearest) / NEARLY_AS_NEAR;
            if weight > 0.0 {
                let slot = &mut blended[channel as usize];
                slot.0 += weight;
                slot.1 += weight * (c.banks[i] + (c.banks[i + 1] - c.banks[i]) * t);
                slot.2 += weight * (c.water(i) + (c.water(i + 1) - c.water(i)) * t);
            }
        }
        for (channel, found) in best.iter().enumerate().take(self.channels.len()) {
            let Some((away, i, t)) = *found else {
                continue;
            };
            let (weights, banks, waters) = blended[channel];
            let c = &self.channels[channel];
            // (Fern River runs east a point a meter: where a place lies against it is measured
            // straight across, north and south, so that it changes smoothly along it - by its
            // nearest segment, it jumped on the outside of its bends, and its bed's relief with it.)
            let (away, i, t) = if c.current == Current::River {
                let along = (x - c.points[0].x).clamp(0.0, (c.points.len() - 1) as f32 - 1e-3);
                let i = (along.floor() as usize).min(c.points.len() - 2);
                let t = along - i as f32;
                let middle = c.points[i] + (c.points[i + 1] - c.points[i]) * t;
                ((z - middle.y).abs(), i, t)
            } else {
                (away, i, t)
            };
            let j = i + 1;
            let (a, b) = (c.points[i], c.points[j]);
            let middle = a + (b - a) * t;
            let left = if c.current == Current::River {
                Vector2::y()
            } else {
                (b - a).try_normalize(1e-6).map_or(Vector2::x(), |d| Vector2::new(-d.y, d.x))
            };
            let across = (at - middle).dot(&left);
            let lerp = |p: f32, q: f32| p + (q - p) * t;
            // The waterline on the place's side; across the middle, easing from one bank's to the
            // other's, so the distance to it has no step there.
            let (right, left_line) = (lerp(c.waterlines[i][0], c.waterlines[j][0]), lerp(c.waterlines[i][1], c.waterlines[j][1]));
            let middle_band = (0.5 * right.min(left_line)).max(0.01);
            let waterline = right + (left_line - right) * smoothstep(-middle_band, middle_band, across);
            visit(
                channel,
                Near {
                    index: i,
                    t,
                    across,
                    away,
                    along: lerp(c.distances[i], c.distances[j]),
                    bank: banks / weights,
                    water: waters / weights,
                    waterline,
                },
            );
        }
    }

    /// The way water from `spring` runs: downhill by the steepest way, a meter at a time, until
    /// it reaches the river; caught in a hollow, straight on to the river. Its turns rounded, as
    /// the tool rounds a tributary's.
    fn trace_down(&self, spring: Vector2<f32>) -> Vec<Vector2<f32>> {
        // Into the river's water, which the stream's own is then cut back to (see `water.rs`).
        // (Past a gravel bar along the far shore, if one stands out of the water there.)
        let reached = |p: Vector2<f32>| p.y > river_south(p.x) + 1.0 && self.land(p.x, p.y) < RIVER_WATER - 0.05;
        let mut path = vec![spring];
        let mut at = spring;
        let half = half_size() - 1.0;
        // Caught in a hollow, how high its floor is: the water fills it and runs on over its lip
        // toward the river, until the land falls below that floor again.
        let mut filling: Option<f32> = None;
        for _ in 0..2000 {
            if reached(at) {
                break;
            }
            let here = self.land(at.x, at.y);
            if let Some(floor) = filling {
                if here < floor - 0.01 {
                    filling = None;
                } else {
                    at += Vector2::new(0.0, 1.0);
                    path.push(at);
                    continue;
                }
            }
            let mut lowest: Option<(f32, Vector2<f32>)> = None;
            for k in 0..16 {
                let angle = k as f32 * std::f32::consts::TAU / 16.0;
                let next = at + Vector2::new(angle.cos(), angle.sin());
                if next.x.abs() > half || next.y.abs() > half {
                    continue;
                }
                let drop = here - self.land(next.x, next.y);
                if drop > 1e-4 && lowest.is_none_or(|(d, _)| drop > d) {
                    lowest = Some((drop, next));
                }
            }
            at = match lowest {
                Some((_, next)) => next,
                // A hollow: filled, and over its lip toward the river.
                None => {
                    filling = Some(here);
                    at + Vector2::new(0.0, 1.0)
                }
            };
            path.push(at);
        }
        // Its turns rounded, as the tool's `smooth_channel_path` rounds a tributary's: each point
        // the average of up to four either side, the nearer weighing more, the ends kept. (Its
        // height is the banks', which never rise downstream.)
        (0..path.len())
            .map(|i| {
                let radius = 4.min(i).min(path.len() - 1 - i);
                let (mut sum, mut weights) = (Vector2::zeros(), 0.0);
                for offset in -(radius as i64)..=radius as i64 {
                    let weight = (radius as i64 + 1 - offset.abs()) as f32;
                    sum += path[(i as i64 + offset) as usize] * weight;
                    weights += weight;
                }
                sum / weights
            })
            .collect()
    }

    /// Adds a channel along `points`: its banks at the land's height, never rising downstream; and
    /// its segments to the grid, wherever its cut and the easing past it reach.
    fn add_channel(&mut self, name: &'static str, points: Vec<Vector2<f32>>, half_width: f32, depth: f32, shores: &mut Random) {
        let mut banks = Vec::with_capacity(points.len());
        let mut lowest = f32::MAX;
        // Never below where its water meets the river's: the riverbed is the land's own, and a
        // stream's last meters cross it.
        let floor = RIVER_WATER + depth * WATER_DOWN;
        for p in &points {
            lowest = lowest.min(self.land(p.x, p.y).max(floor));
            banks.push(lowest);
        }
        let mut distances = Vec::with_capacity(points.len());
        let mut distance = 0.0;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                distance += (p - points[i - 1]).norm();
            }
            distances.push(distance);
        }
        // Each bank wanders on its own at three scales, as the Birch Glade's seeded shorelines.
        let phases: [[f32; 3]; 2] = std::array::from_fn(|_| std::array::from_fn(|_| shores.between(0.0, std::f32::consts::TAU)));
        let waterlines = distances
            .iter()
            .map(|&d| {
                std::array::from_fn(|side| {
                    let [broad, middle, fine] = phases[side];
                    half_width
                        * (0.49 + 0.075 * (0.86 * d + broad).sin() + 0.038 * (1.74 * d + middle).sin() + 0.017 * (3.4 * d + fine).sin())
                })
            })
            .collect();
        let index = self.channels.len() as u32;
        let reach = half_width * (1.0 + BANK_EASE);
        for i in 0..points.len().saturating_sub(1) {
            let (a, b) = (points[i], points[i + 1]);
            let (x0, z0) = cell_of(a.x.min(b.x) - reach, a.y.min(b.y) - reach);
            let (x1, z1) = cell_of(a.x.max(b.x) + reach, a.y.max(b.y) + reach);
            for cx in x0..=x1 {
                for cz in z0..=z1 {
                    self.cells.entry((cx, cz)).or_default().push((index, i as u32));
                }
            }
        }
        let slopes = vec![0.0; points.len()];
        self.channels.push(Channel {
            name,
            points,
            banks,
            half_width,
            depth,
            distances,
            waterlines,
            slopes,
            shaped: false,
            falls: false,
            current: Current::Fall,
        });
    }

    /// Puts the ground into `graph`, in squares drawn with `material`, solid underfoot. Returns
    /// the squares.
    pub fn build_ground(&self, graph: &mut Graph, material: &MaterialResource) -> Vec<Handle<Node>> {
        let half = half_size();
        let chunks = (2.0 * half / CHUNK).ceil() as i32;
        let cells = (CHUNK / SPACING).round() as usize;
        let mut meshes = Vec::new();
        for cx in 0..chunks {
            for cz in 0..chunks {
                let origin = Vector2::new(-half + cx as f32 * CHUNK, -half + cz as f32 * CHUNK);
                meshes.push(self.build_chunk(graph, material, origin, cells));
            }
        }
        let mut body = BaseBuilder::new().with_name("Ground body");
        for &mesh in &meshes {
            body = body.with_child(
                ColliderBuilder::new(BaseBuilder::new())
                    .with_shape(ColliderShape::trimesh(vec![GeometrySource(mesh)]))
                    .build(graph),
            );
        }
        RigidBodyBuilder::new(body).with_body_type(RigidBodyType::Static).build(graph);
        meshes
    }

    fn build_chunk(&self, graph: &mut Graph, material: &MaterialResource, origin: Vector2<f32>, cells: usize) -> Handle<Node> {
        let across = cells + 1;
        let mut vertices = Vec::with_capacity(across * across);
        for j in 0..across {
            for i in 0..across {
                let x = origin.x + i as f32 * SPACING;
                let z = origin.y + j as f32 * SPACING;
                let y = self.height(x, z);
                // The normal across the neighbours either side - from the one side alone where
                // the other drops away (at the cliff's top, the ledge 29 m below tipped the
                // plateau's edge toward it and shaded a line along it).
                let e = SPACING;
                let slope = |behind: f32, ahead: f32| {
                    let (back, on) = (y - behind, ahead - y);
                    if (on - back).abs() > 1.0 { if on.abs() < back.abs() { 2.0 * on } else { 2.0 * back } } else { on + back }
                };
                let dx = slope(self.height(x - e, z), self.height(x + e, z));
                let dz = slope(self.height(x, z - e), self.height(x, z + e));
                let normal = Vector3::new(-dx, 2.0 * e, -dz).normalize();
                vertices.push(StaticVertex {
                    position: Vector3::new(x, y, z),
                    // A meter of the loam's tile to a meter of ground.
                    tex_coord: Vector2::new(x, z),
                    normal,
                    tangent: Vector4::new(1.0, 0.0, 0.0, 1.0),
                });
            }
        }
        let mut triangles = Vec::with_capacity(cells * cells * 2);
        for j in 0..cells {
            for i in 0..cells {
                let a = (j * across + i) as u32;
                let (b, c, d) = (a + 1, a + across as u32, a + across as u32 + 1);
                // Wound to face up.
                triangles.push(TriangleDefinition([a, c, b]));
                triangles.push(TriangleDefinition([b, c, d]));
            }
        }
        let mut data = SurfaceData::new(
            VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"),
            TriangleBuffer::new(triangles),
        );
        let _ = data.calculate_tangents();
        MeshBuilder::new(BaseBuilder::new().with_name("Ground").with_cast_shadows(false))
            .with_surfaces(vec![
                SurfaceBuilder::new(SurfaceResource::new_embedded(data))
                    .with_material(material.clone())
                    .build(),
            ])
            .build(graph)
            .to_base()
    }
}

/// How steeply `channel`'s water falls at each point: the drop of its water over [`SLOPE_OVER`]
/// meters either side, over that run.
fn slopes_of(channel: &Channel) -> Vec<f32> {
    let n = channel.points.len();
    (0..n)
        .map(|i| {
            let d = channel.distances[i];
            let upstream = (0..=i).rev().find(|&k| d - channel.distances[k] >= SLOPE_OVER).unwrap_or(0);
            let downstream = (i..n).find(|&k| channel.distances[k] - d >= SLOPE_OVER).unwrap_or(n - 1);
            let run = channel.distances[downstream] - channel.distances[upstream];
            if run <= 1e-3 { 0.0 } else { (channel.water(upstream) - channel.water(downstream)) / run }
        })
        .collect()
}

/// Whether the course `points` (about a meter apart) comes back within [`OWN_COURSE_APART`] of
/// itself further up.
fn comes_back(points: &[Vector2<f32>]) -> bool {
    let apart = (3.0 * OWN_COURSE_APART) as usize;
    (apart..points.len()).any(|j| points[..j - apart].iter().any(|p| (p - points[j]).norm() < OWN_COURSE_APART))
}

fn cell_of(x: f32, z: f32) -> (i32, i32) {
    ((x / CELL).floor() as i32, (z / CELL).floor() as i32)
}

/// The prototype's cliff line (its `bank`), north of its origin, at `x`.
fn bank(x: f32) -> f32 {
    4.6 + 0.50 * (x * 0.14).sin() + 0.26 * (x * 0.33).sin()
}

/// Where the cliff's foot runs, along z, at `x`.
pub fn cliff_z(x: f32) -> f32 {
    FERN_ORIGIN_Z + bank(x)
}

/// The ledge's height at `x`.
fn ledge_height(x: f32) -> f32 {
    CAVE_FLOOR + 0.12 * (x.abs() / 12.0).clamp(0.0, 1.0)
}

/// How far the near bank runs from the ledge's edge down to the water, at `x`.
fn near_bank_run(x: f32) -> f32 {
    (ledge_height(x) - RIVER_WATER) / NEAR_BANK_GRADE
}

/// Where Fern River's water meets its near bank, below the ledge, along z, at `x`.
pub fn river_north(x: f32) -> f32 {
    cliff_z(x) - ledge_width(x) - near_bank_run(x)
}

/// Where Fern River's water meets its far shore, along z, at `x`.
pub fn river_south(x: f32) -> f32 {
    river_north(x) - river_width(x)
}

/// How wide Fern River is at `x`: as plant_life's (d66343a), narrowing and widening about
/// [`RIVER_WIDTH`] by up to 1.56 m.
pub fn river_width(x: f32) -> f32 {
    RIVER_WIDTH + 1.10 * (x * 0.17).sin() + 0.46 * (x * 0.52).sin()
}

/// The upper river `distance` meters inland from the cliff's lip: its middle along x, its width,
/// its depth and its water's height - the prototype's `upper_reach`, its middle wandering off the
/// lip's line and widening from the falls' width to [`UPPER_WIDTH`] from 4 to 18 m inland; its
/// depth the user's (see [`UPPER_DEPTH`]).
pub fn upper_reach(distance: f32) -> (f32, f32, f32, f32) {
    let taper = ((distance - 4.0) / 14.0).clamp(0.0, 1.0);
    let blend = taper * taper * (3.0 - 2.0 * taper);
    let center = FALL_X + blend * (2.75 + 0.80 * (distance * 0.22).sin());
    // A rock sill keeps a wide, quiet pocket just upstream of the narrow lip, its water level
    // (plant_life fd8d4e3).
    let lip_pool = (std::f32::consts::PI * (distance / 5.4).clamp(0.0, 1.0)).sin().powi(2);
    let width = FALL_WIDTH + (UPPER_WIDTH - FALL_WIDTH) * blend + 2.5 * lip_pool;
    let depth = THROAT_DEPTH + (UPPER_DEPTH - THROAT_DEPTH) * blend + 0.28 * lip_pool;
    let level = plateau(FALL_X) - UPPER_BELOW + UPPER_GRADE * (distance - 4.5).max(0.0);
    (center, width, depth, level)
}

/// How fast the water leaves the middle of the falls' lip, in meters a second: as fast as carries
/// it, falling as anything does, from its lip out to where it lands, bowed further out in the
/// middle (the prototype's `launch_speed`).
pub fn launch_speed() -> f32 {
    (landing_out() + curtain_bow(0.5)) / fall_time()
}

/// How much further out the curtain carries `u` of the way across it (0 to 1): the bow.
pub fn curtain_bow(u: f32) -> f32 {
    CURTAIN_BOW * upper_depth_fraction(2.0 * u - 1.0)
}

/// How deep the upper river is `across` its half width from its middle, as a share of its
/// deepest: the prototype's rounded trough (11b6d76).
pub fn upper_depth_fraction(across: f32) -> f32 {
    1.0 - across * across
}

/// The upper river's bed `distance` meters inland: its middle, its banks' places along x (eroded,
/// wandering on their own), its depth and its water's height - the prototype's
/// `upper_bed_profile`.
pub fn upper_bed_profile(distance: f32) -> (f32, f32, f32, f32, f32) {
    let (center, width, depth, level) = upper_reach(distance);
    let erosion = (distance / 1.6).clamp(0.0, 1.0);
    let left = center - width * 0.5 + erosion * (0.28 * (distance * 1.25).sin() + 0.20 * (distance * 2.9).sin());
    let right = center + width * 0.5 + erosion * (0.38 * (distance * 0.89 + 0.7).sin() + 0.21 * (distance * 2.3).cos());
    (center, left, right, depth, level)
}

/// How long the water takes to fall from the lip to the river, in seconds.
pub fn fall_time() -> f32 {
    (2.0 * (upper_reach(0.0).3 - (RIVER_WATER + 0.026)) / GRAVITY).sqrt()
}

/// How fast the upper river runs at `x`, `z`, in meters a second: the falls' discharge through its
/// section, as the prototype's `_FLOW_SPEED` (11b6d76) - fastest in its middle; less in its
/// shallows (see [`current_by_depth`]).
pub fn upper_current(x: f32, z: f32) -> f32 {
    // (Depth and speed both the parabolic profile, whose squared mean is 8/15.)
    const DISCHARGE_FACTOR: f32 = 8.0 / 15.0;
    let discharge = launch_speed() * DISCHARGE_FACTOR * FALL_WIDTH * THROAT_DEPTH;
    let (center, left, right, depth, _) = upper_bed_profile((z - cliff_z(x)).max(0.0));
    let half = if x < center { center - left } else { right - center };
    let across = ((x - center).abs() / half).min(1.0);
    discharge / (DISCHARGE_FACTOR * (right - left) * depth) * upper_depth_fraction(across)
}

/// How much of a river's current there is where its water is `depth` meters deep: all of it
/// from 42 cm, less in the shallows (plant_life 11b6d76's `_WATER_DEPTH` falloff).
pub fn current_by_depth(depth: f32) -> f32 {
    (depth / 0.42).clamp(0.0, 1.0)
}

/// How fast Fern River runs at `x`, `z`, in meters a second: as the prototype's `_FLOW_SPEED` -
/// a little under a meter a second in its middle, slack at its banks, and faster where the falls
/// land in it (there 3.65 m out from its cliff; here, where they land, [`landing_out`]).
pub fn river_current(x: f32, z: f32) -> f32 {
    let width = river_width(x);
    let across = ((river_north(x) - z) / width).clamp(0.0, 1.0);
    let landing = (river_north(FALL_X) - (cliff_z(FALL_X) - landing_out())) / river_width(FALL_X);
    let impact = (-((x - FALL_X - 2.0) / 5.0).powi(2) - ((across - landing) / 0.16).powi(2)).exp();
    (0.92 + 0.70 * impact) * (std::f32::consts::PI * across).sin().max(0.0).powf(0.65)
}

/// The prototype's bluff formations along its cliff (e1cae33), tiled along ours every 78 m (its
/// width): each its middle along x, half width, middle up the face (a share of its height), and
/// how far it stands out (negative: toward the river) or is cut back into the plateau.
const BLUFF_FORMATIONS: [(f32, f32, f32, f32); 10] = [
    (-25.6, 4.5, 0.50, -0.85),
    (-17.1, 5.4, 0.59, -1.40),
    (-11.2, 2.2, 0.62, 0.79),
    (-7.1, 2.6, 0.65, -1.10),
    (5.9, 2.5, 0.69, -1.65),
    (9.8, 2.1, 0.58, 0.92),
    (14.0, 4.0, 0.69, -1.48),
    (20.2, 2.3, 0.64, 0.74),
    (24.2, 4.6, 0.58, -1.33),
    (32.4, 5.2, 0.65, -0.94),
];
/// How wide the prototype is along x, its formations repeating that far apart along our cliff.
pub const PROTOTYPE_WIDTH: f32 = 78.0;
/// The half width of the prototype's cave mouth, under the falls, which its bluffs keep clear of.
pub const CAVE_HALF_WIDTH: f32 = 3.75;

/// How far the bluffs move the cliff's face at `x`, `height` up it (a share of its height), in
/// meters: positive into the plateau. The prototype's `bluff_offset`, kept off the waterfall's
/// throat and the cave's rim.
pub fn bluff_offset(x: f32, height: f32) -> f32 {
    let tiled = (x + PROTOTYPE_WIDTH * 0.5).rem_euclid(PROTOTYPE_WIDTH) - PROTOTYPE_WIDTH * 0.5;
    let mut offset = 0.0;
    for (center, width, middle, relief) in BLUFF_FORMATIONS {
        // (Each formation also felt from the next tile, so none is cut off at a tile's edge.)
        for shift in [-PROTOTYPE_WIDTH, 0.0, PROTOTYPE_WIDTH] {
            let section = (tiled - center - shift) / width + 0.23 * (height - middle);
            let face = ((1.0 - section.abs()) / 0.55).clamp(0.0, 1.0);
            let level = ((1.0 - (height - middle).abs() / 0.60) / 0.48).clamp(0.0, 1.0);
            offset += relief * face * level;
        }
    }
    offset * ((x.abs() - CAVE_HALF_WIDTH) / 1.15).clamp(0.0, 1.0)
}

/// How far the cliff's rim - its top edge - is moved from its line at `x`, by the bluffs: as the
/// prototype moves its terrain's rim with them, but not beside the upper river, whose banks it
/// clears.
pub fn rim(x: f32) -> f32 {
    let (center, width, _, _) = upper_reach(0.0);
    let clearance = (((x - center).abs() - width * 0.5) / UPPER_BANK).clamp(0.0, 1.0);
    bluff_offset(x, 1.0) * clearance
}

/// How far behind the cliff's line the ground steps up to the plateau at `x`: behind the face
/// wherever it reaches furthest back into it (its bluffs, its rim, its ledges), by
/// [`CLIFF_BEHIND`].
const STEP_MOST: f32 = 3.0;

pub fn step(x: f32) -> f32 {
    let deepest = (0..=20).map(|k| bluff_offset(x, k as f32 / 20.0)).fold(rim(x), f32::max);
    let deepest = deepest + if in_throat(x) { THROAT_RECESS } else { 0.0 };
    deepest.max(0.0) + LEDGES_IN + CLIFF_BEHIND
}

/// Whether `x` is across the falls' throat, where the upper river goes over the lip.
pub fn in_throat(x: f32) -> bool {
    (x - FALL_X).abs() < FALL_WIDTH * 0.5
}

/// How far out from the cliff the waterfall lands, in meters: three meters into the river past
/// its near bank. (The prototype's lands 3.65 m out, its river right under the ledge; here the
/// near bank tapers into the water, and water leaving the lip at a few meters a second carries
/// that much further out in a fall eight times as long.)
pub fn landing_out() -> f32 {
    cliff_z(FALL_X) - river_north(FALL_X) + 3.0
}

/// How wide the ledge along the cliff's foot is, at `x`: the prototype's `shelf`.
fn ledge_width(x: f32) -> f32 {
    2.30 + 0.32 * (0.47 * x).sin() + 0.17 * (1.18 * x).sin()
}

/// How much of the ford there is at `x`: 1 at its middle, easing to nothing at its reach.
fn ford(x: f32) -> f32 {
    smoothstep(FORD_REACH, FORD_REACH * 0.4, (x - FORD_X).abs())
}

/// Where the prototype's trail runs across its plateau, from its origin, at `x`.
fn trail_center(x: f32) -> f32 {
    7.8 + 0.75 * (x * 0.18).sin()
}

/// The plateau's height at `x`: low in the west, climbing at [`PLATEAU_GRADE`] to
/// [`PLATEAU_TOP`] at [`RAMP_END`], level past it.
pub fn plateau(x: f32) -> f32 {
    let ramp = (PLATEAU_TOP - PLATEAU_LOW) / PLATEAU_GRADE;
    PLATEAU_LOW + PLATEAU_GRADE * (x - (RAMP_END - ramp)).clamp(0.0, ramp)
}

#[cfg(test)]
mod tests {
    #[test]
    fn nobody_is_stood_in_the_cliffs_rock() {
        let terrain = Terrain::new(crate::game::SEED);
        for x in [-60.0, -20.0, 10.0, 45.0] {
            let face = cliff_z(x);
            // Just behind the face's line: on the plateau, not at the ledge's height inside it.
            let place = terrain.standing_place(x, face + 0.5 * step(x));
            assert!(place.z >= face + step(x) && place.y > terrain.cliff_foot(x) + 10.0, "{place:?} at x {x}");
            // In front of the face, and well back on the plateau: just where asked.
            for z in [face - 4.0, face + step(x) + 6.0] {
                let place = terrain.standing_place(x, z);
                assert_eq!((place.z, place.y), (z, terrain.height(x, z)));
            }
        }
    }

    use super::*;

    #[test]
    fn water_has_a_surface_and_a_current_to_swim_in() {
        let terrain = Terrain::new(crate::game::SEED);
        // Dry where the player starts.
        assert!(terrain.water_at(0.0, 0.0).is_none());
        // Fern River: its surface, and its current running downstream (east, as it meanders) in
        // its middle.
        let middle = river_north(0.0) - river_width(0.0) * 0.5;
        let (level, current) = terrain.water_at(0.0, middle).expect("Fern River");
        assert!((level - RIVER_WATER).abs() < 0.01, "at {level}");
        assert!(current.x > 0.5 && current.y.abs() < 0.5 * current.x, "{current:?}");
        // The upper river running south toward the lip.
        let (center, _, _, upper) = upper_reach(10.0);
        let (level, current) = terrain.water_at(center, cliff_z(center) + 10.0).expect("the upper river");
        assert!((level - upper).abs() < 0.05, "at {level}, not {upper}");
        assert!(current.y < -0.1, "{current:?}");
    }

    #[test]
    fn fern_river_runs_east_below_the_cliff_north_of_the_start() {
        let terrain = Terrain::new(1);
        let river = &terrain.channels[0];
        assert_eq!(river.name, "Fern River");
        assert!(river.points[0].x <= -half_size() + 0.5 && river.points.last().unwrap().x >= half_size() - 0.5, "the width of the world");
        assert!(river.points.windows(2).all(|w| w[1].x > w[0].x), "east");
        for i in (0..river.points.len()).step_by(7) {
            let p = river.points[i];
            if ford(p.x) > 0.0 {
                continue;
            }
            assert!((river.water(i) - RIVER_WATER).abs() < 1e-4);
            // Deep in its middle, as the prototype's: within its bars and scours of 3.6 m.
            let depth = river.water(i) - terrain.height(p.x, p.y);
            assert!(depth > 2.9 && depth < 4.4, "{depth} m deep at {p:?}");
            assert!(terrain.wet(p.x, p.y, 0.0));
        }
        // The start dry, on the lowland south of it, the cliff about thirty meters north.
        assert!(!terrain.wet(0.0, 0.0, 1.0));
        assert!(terrain.height(0.0, 0.0) > RIVER_WATER + 2.0);
        assert!(cliff_z(0.0) > 25.0 && cliff_z(0.0) < 35.0);
    }

    #[test]
    fn the_plateau_is_a_hundred_feet_high_up_its_ramp_from_the_west() {
        let terrain = Terrain::new(1);
        let top = |x: f32| terrain.height(x, cliff_z(x) + 6.0);
        // On top, east of the waterfall's stream: a hundred feet over the river, give or take
        // the knolls.
        for x in [10.0, 30.0, 80.0] {
            assert!((top(x) - RIVER_WATER - 30.48).abs() < 0.5, "{} at {x}", top(x));
        }
        // Its ramp, the prototype's trail, climbing at a quarter along its trail.
        let rise = plateau(-40.0) - plateau(-80.0);
        assert!((rise / 40.0 - PLATEAU_GRADE).abs() < 1e-4);
        assert!(plateau(-150.0) < 2.0);
        // The ledge along the cliff's foot, over the water; the cliff's face straight up from it.
        // (Off the falls' lip.)
        let x = 10.0;
        let ledge = terrain.height(x, cliff_z(x) - 1.0);
        assert!((ledge - CAVE_FLOOR).abs() < 0.2, "ledge {ledge}");
        assert!(terrain.height(x, cliff_z(x) + step(x) + 0.05) - ledge > 25.0);
        assert!(terrain.bare(x, cliff_z(x) - 1.0, 0.0), "nothing grows on the ledge");
    }

    #[test]
    fn every_stream_reaches_the_river_downhill() {
        for seed in (1..6).chain([crate::game::SEED]) {
            let terrain = Terrain::new(seed);
            assert_eq!(terrain.channels.len(), 2 + STREAMS);
            for stream in terrain.channels[1..].iter().filter(|c| !c.falls) {
                let end = *stream.points.last().unwrap();
                assert!(terrain.near(0, end.x, end.y).is_some_and(|n| n.from_waterline() < 0.0), "seed {seed}: {} ends at {end:?}", stream.name);
                // Its water comes down to the river's where they meet.
                let (_, river_water) = terrain.along(0, end.x, end.y).expect("at the river");
                let stream_water = stream.water(stream.points.len() - 1);
                assert!((stream_water - river_water).abs() < 0.02, "seed {seed}: {} water {stream_water}, river {river_water}", stream.name);
                assert!(stream.points.len() > 20, "seed {seed}: {} is {} points", stream.name, stream.points.len());
                assert!(stream.banks.windows(2).all(|w| w[1] <= w[0]));
                assert!(!comes_back(&stream.points), "seed {seed}: {} comes back past itself", stream.name);
            }
        }
    }

    #[test]
    fn the_plateau_can_be_walked_to_from_the_start_over_the_ford() {
        for seed in [1, crate::game::SEED] {
            let terrain = Terrain::new(seed);
            // West along the south bank, north over the ford, then east up the trail to the top.
            let shore = |x: f32| river_south(x) - SHORE_TOP / SHORE_GRADE - 2.0;
            let mut route: Vec<Vector2<f32>> = Vec::new();
            let mut walk = |from: Vector2<f32>, to: Vector2<f32>| {
                let steps = ((to - from).norm() / 0.5).ceil() as usize;
                for k in 0..=steps {
                    route.push(from + (to - from) * (k as f32 / steps as f32));
                }
            };
            walk(Vector2::new(0.0, 0.0), Vector2::new(0.0, shore(0.0)));
            for k in 0..140 {
                let (a, b) = (-(k as f32), -(k as f32 + 1.0));
                walk(Vector2::new(a, shore(a)), Vector2::new(b, shore(b)));
            }
            walk(Vector2::new(FORD_X, shore(FORD_X)), Vector2::new(FORD_X, cliff_z(FORD_X) + 8.0));
            let trail = |x: f32| FERN_ORIGIN_Z + trail_center(x);
            // (To its top, short of the upper river.)
            for k in 0..135 {
                let (a, b) = (FORD_X + k as f32, FORD_X + k as f32 + 1.0);
                walk(Vector2::new(a, trail(a)), Vector2::new(b, trail(b)));
            }
            // (Wading the streams on the way, their banks as steep as ever.)
            let by_stream = |p: Vector2<f32>| (1..terrain.channels.len()).any(|c| terrain.near(c, p.x, p.y).is_some());
            for pair in route.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if by_stream(a) || by_stream(b) {
                    continue;
                }
                let rise = (terrain.height(b.x, b.y) - terrain.height(a.x, a.y)).abs() / (b - a).norm().max(1e-3);
                assert!(rise < 0.4, "seed {seed}: {rise} up from {a:?} to {b:?}");
                assert!(terrain.water_depth(b.x, b.y) < 0.6, "seed {seed}: {} m of water at {b:?}", terrain.water_depth(b.x, b.y));
            }
            let end = route.last().unwrap();
            assert!(terrain.height(end.x, end.y) > 29.5, "seed {seed}: the walk ends {} m up", terrain.height(end.x, end.y));
        }
    }

    #[test]
    fn the_start_is_dry_and_the_river_wet() {
        let terrain = Terrain::new(1);
        assert!(!terrain.wet(0.0, 0.0, 1.0));
        let p = terrain.channels[0].points[100];
        assert!(terrain.wet(p.x, p.y, 0.0));
        assert!(terrain.along(0, p.x, p.y).is_some_and(|(distance, _)| distance < 0.5));
        // Out of it at its far shore, and at the ledge.
        assert!(!terrain.wet(p.x, river_south(p.x) - 1.0, 0.0));
        assert!(!terrain.wet(p.x, cliff_z(p.x) - 1.0, 0.0));
    }

    #[test]
    fn the_ground_is_continuous() {
        // No step: neighbours a centimeter apart never more than two centimeters apart in
        // height (the steepest underwater drop-off, where a shelf falls to a scoured run, is a
        // little over one in one), and none nearer the water, where the bed is shaped.
        for seed in [1, crate::game::SEED] {
        let terrain = Terrain::new(seed);
        let mut random = Random(5);
        for k in 0..80_000 {
            let (x, z) = if k % 2 == 0 {
                (random.between(-150.0, 150.0), random.between(-150.0, 150.0))
            } else if k % 4 == 1 {
                // In and round the basins.
                let basin = &terrain.basins[(random.unit() * terrain.basins.len() as f32) as usize % terrain.basins.len()];
                let reach = basin.reach();
                (basin.center.x + random.between(-reach, reach), basin.center.y + random.between(-reach, reach))
            } else {
                // By the water, every channel's, junctions and all.
                let channel = &terrain.channels[(random.unit() * terrain.channels.len() as f32) as usize % terrain.channels.len()];
                let p = channel.points[(random.unit() * (channel.points.len() - 1) as f32) as usize];
                (p.x + random.between(-3.0, 3.0), p.y + random.between(-0.5, 0.5))
            };
            let (a, b) = (terrain.height(x, z), terrain.height(x + 0.01, z));
            // (A basin's rim, where it is cut into rising ground, eases into it over the tool's
            // 19 centimeters: a bank up to four in one, but no step.)
            let in_basin = terrain.basins.iter().any(|basin| basin.polar(x, z).0 < BASIN_REACH + 0.05);
            // (The cliff and the ledge's face are steps: walls, as the prototype's.)
            let y = z - cliff_z(x);
            if y.abs() < 0.05 || (y + ledge_width(x)).abs() < 0.05 || (y + ledge_width(x + 0.01)).abs() < 0.05 || (z - cliff_z(x + 0.01)).abs() < 0.05 {
                continue;
            }
            // (By a stream, on the inside of a sharp bend, its bed's bars - laid by how far along
            // it is - and its banks can change a few centimeters where the nearest stretch of it
            // turns from one to the next.)
            let under = terrain.water_depth(x, z) > 0.0 || (1..terrain.channels.len()).any(|c| terrain.near(c, x, z).is_some());
            // (The upper river's sides are steep, as wished: a wall under its water.)
            let upper = terrain.channels.iter().enumerate().any(|(c, ch)| ch.falls && terrain.near(c, x, z).is_some());
            let most = if upper { 0.2 } else if in_basin { 0.05 } else if under { 0.03 } else { 0.02 };
            assert!((a - b).abs() < most, "seed {seed}: a step at {x}, {z}: {a} to {b}");
        }
        }
    }

    #[test]
    fn a_spring_heads_every_stream_and_ponds_lie_in_the_woods() {
        for seed in (1..6).chain([crate::game::SEED]) {
            let terrain = Terrain::new(seed);
            let springs: Vec<&Basin> = terrain.basins.iter().filter(|b| b.is_spring()).collect();
            assert_eq!(springs.len(), STREAMS, "seed {seed}");
            for spring in &springs {
                let (_, stream) = spring.outlet.unwrap();
                let channel = &terrain.channels[stream];
                assert_eq!(channel.points[0], spring.center);
                // Its water just over its stream's, and its middle deep under it.
                assert!(spring.level > channel.water(channel.points.len() - 1));
                let bed = terrain.height(spring.center.x, spring.center.y);
                assert!(spring.level - bed > SPRING_DEPTH * 0.8, "seed {seed}: {} only {} deep", spring.name, spring.level - bed);
                // Its outlet open: the stream's bed, out through the rim, under the spring's water.
                let out = spring.at(spring.outlet.unwrap().0, 1.1);
                assert!(terrain.height(out.x, out.y) < spring.level, "seed {seed}: {} dammed", spring.name);
            }
            let ponds: Vec<&Basin> = terrain.basins.iter().filter(|b| !b.is_spring()).collect();
            assert_eq!(ponds.len(), PONDS, "seed {seed}");
            assert!(ponds[0].center.norm() < 95.0, "seed {seed}: the first pond is {} m out", ponds[0].center.norm());
            for pond in &ponds {
                let bed = terrain.height(pond.center.x, pond.center.y);
                assert!(pond.level - bed > POND_DEPTH * 0.8, "seed {seed}: {} only {} deep", pond.name, pond.level - bed);
                assert!(terrain.wet(pond.center.x, pond.center.y, 0.0));
                // Closed: its rim above its water all the way round.
                for k in 0..36 {
                    let rim = pond.at(k as f32 * std::f32::consts::TAU / 36.0, 1.13);
                    assert!(terrain.height(rim.x, rim.y) > pond.level, "seed {seed}: {} spills at {rim:?}", pond.name);
                }
            }
        }
    }

    #[test]
    fn no_step_in_or_round_a_basin() {
        // Every basin, and round it, densely: the rims, the outlets, a stream's head.
        for seed in (1..6).chain([crate::game::SEED]) {
            let terrain = Terrain::new(seed);
            for basin in &terrain.basins {
                let r = basin.reach() + 1.0;
                for i in 0..160 {
                    for j in 0..160 {
                        let x = basin.center.x - r + 2.0 * r * i as f32 / 160.0;
                        let z = basin.center.y - r + 2.0 * r * j as f32 / 160.0;
                        let a = terrain.height(x, z);
                        for (dx, dz) in [(0.01, 0.0), (0.0, 0.01)] {
                            let b = terrain.height(x + dx, z + dz);
                            assert!((a - b).abs() < 0.05, "seed {seed}: a step by {} at {x}, {z}: {a} to {b}", basin.name);
                        }
                    }
                }
            }
        }
    }
}
