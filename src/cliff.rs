//! The plateau's cliff: its face from the ledge along its foot up to the plateau's top, as
//! plant_life's Fern Falls prototype draws it (its "Stratified cliff" surfaces and
//! `cliff_textures.py`, 32ff63e) - bedding planes dipping and wandering along it, broken and
//! stepped by dipping faults (9ce99e5), strata standing out and falling back along them, fine
//! joints; weathered stone with seams of exposed soil feathering into it through mineral dust and
//! chips of stone (80a17a9), lichen, cracks, fractures and bedding lines, as colour, normal and roughness maps projected across it - raised to
//! a hundred feet. The ground's own step up to the plateau lies just behind it ([`terrain::CLIFF_BEHIND`]),
//! out of sight; the face is solid underfoot and to the touch.

use crate::terrain::{self, Terrain};
use std::f32::consts::{PI, TAU};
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
    material::{Material, MaterialResource},
    resource::texture::{Texture, TextureImportOptions, TextureResource},
    scene::{
        base::BaseBuilder,
        collider::{ColliderBuilder, ColliderShape, GeometrySource},
        graph::Graph,
        mesh::{
            buffer::{TriangleBuffer, VertexBuffer},
            surface::{SurfaceBuilder, SurfaceData, SurfaceResource},
            vertex::StaticVertex,
            MeshBuilder,
        },
        node::Node,
        rigidbody::{RigidBodyBuilder, RigidBodyType},
    },
};

/// The prototype's rock, plain: the face's colour should its texture not be made.
const SILTSTONE: Color = Color::opaque(100, 89, 77);
/// The texture across the face: how many texels to a meter, and how far below the water it
/// starts and how tall it is - the cliff's height and a little.
const TEXELS_PER_METER: f32 = 20.0;
const TEXTURE_BOTTOM: f32 = -1.5;
const TEXTURE_HEIGHT: f32 = 33.5;
/// The prototype's soil seams in its 9 m cliff, each its height and thickness, repeated every
/// [`SEAM_REPEAT`] meters up ours.
const SEAMS: [(f32, f32); 9] = [(0.30, 0.115), (1.20, 0.25), (2.10, 0.115), (3.30, 0.28), (4.78, 0.17), (5.52, 0.30), (6.68, 0.11), (7.48, 0.22), (8.57, 0.28)];
const SEAM_REPEAT: f32 = 9.0;
/// Points along the face and up it, a meter: its strata come round every 1.3 m.
const PER_METER: f32 = 4.0;
/// How long a piece of the face is, in meters: each its own mesh, culled out of view.
const PIECE: f32 = 54.0;

/// The prototype's larger fractures (9ce99e5): each where it crosses the bed 4 m up, how far it
/// leans along x for each meter up, and how far it throws the beds beyond it (east) down or up.
/// Along its 78 m, repeated along ours ([`terrain::PROTOTYPE_WIDTH`]); the last, at the seam
/// between repeats, is ours: it takes up what the prototype's throw in all (33 cm), so the beds
/// meet where one repeat runs into the next.
const FAULTS: [(f32, f32, f32); 10] = [
    (-23.3, -0.18, 0.34),
    (-14.1, 0.17, -0.43),
    (-8.35, -0.15, 0.36),
    (-4.85, 0.19, -0.26),
    (4.6, -0.24, 0.47),
    (8.45, 0.22, -0.38),
    (13.25, -0.19, 0.39),
    (19.8, 0.14, -0.51),
    (28.5, -0.23, 0.35),
    (38.6, 0.16, -0.33),
];

/// Each fault near `x` (felt from the repeats either side, so none is cut off at a seam): its
/// place across from `x` once leant, `elevation` up, `wander` added to its lean; and its throw.
fn faults_near(x: f32, elevation: f32, wander: f32) -> impl Iterator<Item = (f32, f32)> {
    let width = terrain::PROTOTYPE_WIDTH;
    let tile = ((x + width * 0.5) / width).floor() * width;
    [-width, 0.0, width].into_iter().flat_map(move |shift| {
        FAULTS.iter().map(move |&(center, slope, throw)| (x - tile - shift - center - slope * (elevation - 4.0) - wander, throw))
    })
}

/// The prototype's `cliff_relief` (e1cae33, faulted 9ce99e5): hard beds standing out as ledges
/// over the softer seams under them, which are cut back; steep fractures setting the face back in
/// blocks; and along the larger faults, a recess with a shoulder beside it, as deep as the fault
/// throws. Positive into the cliff. (Its beds repeated every [`SEAM_REPEAT`] meters up ours, each
/// repeat's ledges running on and off along it at a phase of its own.)
fn cliff_relief(x: f32, z: f32, phase: f32) -> f32 {
    let mut ledges = 0.0;
    for repeat in 0..4 {
        for (index, &(elevation, thickness)) in SEAMS.iter().enumerate() {
            let elevation = elevation + repeat as f32 * SEAM_REPEAT;
            let seam = (z - bed_height(x, elevation)) / thickness;
            if seam.abs() > 3.3 {
                continue;
            }
            let recess = (1.0 - seam.abs() * 0.73).clamp(0.0, 1.0);
            let ledge = (1.0 - (seam - 1.85).abs() * 0.70).clamp(0.0, 1.0);
            let index = (index + SEAMS.len() * repeat) as f32;
            let continuity = (0.42 + 0.49 * (x * 0.55 + 3.81 * index + 0.58 * (x * 0.93).cos() + phase).sin()).clamp(0.0, 1.0)
                * (0.60 + 0.40 * (1.18 * x + index * 0.67).cos().powi(2));
            ledges += continuity * (0.22 * recess - 0.49 * ledge);
        }
    }
    let fault = x + 0.42 * z + 0.28 * (z * 1.1 + x * 0.32).sin();
    let block = (((fault * 1.7 + 0.75 * (x * 0.68).cos() + phase).sin() + 0.1) * 2.7).clamp(0.0, 1.0);
    let fractured: f32 = faults_near(x, z, 0.071 * (z * 1.8).sin())
        .map(|(distance, throw)| {
            let recess = (1.0 - distance.abs() / 0.45).clamp(0.0, 1.0);
            let shoulder = (1.0 - (distance - 0.57).abs() / 0.81).clamp(0.0, 1.0);
            throw.abs() * (0.74 * recess - 0.54 * shoulder)
        })
        .sum();
    ledges + 0.29 * (block - 0.5) + 0.12 * (x * 0.66 + z * 0.59).sin() + fractured
}

/// How far out of the cliff line the face stands at `x`, height `z`, from its foot `foot` to its
/// top `top`, as the prototype's stratified cliff: its ledges and fractures, easing off at the
/// top and the foot; the bluffs standing out or cut back up its middle; its top on the rim the
/// bluffs move; and kept within a little of its line for a head's height over the ledge, so the
/// way along the ledge stays clear. Positive into the cliff.
fn relief(x: f32, z: f32, foot: f32, top: f32, phase: f32) -> f32 {
    let v = ((z - foot) / (top - foot).max(1e-3)).clamp(0.0, 1.0);
    let ledge = cliff_relief(x, z, phase) * ((top - z) * 2.0).clamp(0.0, 1.0) * ((z - foot) * 2.0).clamp(0.0, 1.0);
    // (Never further in than the ground's step behind it allows.)
    let ledge = ledge.min(terrain::LEDGES_IN);
    let face = (terrain::bluff_offset(x, v) - terrain::bluff_offset(x, 1.0) * v) * (v * 3.3).clamp(0.0, 1.0);
    let face = face.max(-0.28 - 1.6 * ((z - foot - 1.75) / 1.35).clamp(0.0, 1.0));
    // Carved back under the falls' throat, the water's outlet carried into the rock (plant_life
    // 76a79b1).
    let recess = if terrain::in_throat(x) {
        let lip = terrain::upper_reach(0.0).3;
        terrain::THROAT_RECESS * ((lip - top) / terrain::THROAT_DEPTH).clamp(0.0, 1.0) * (std::f32::consts::PI * v).sin().powi(2)
    } else {
        0.0
    };
    terrain::rim(x) * v + face + ledge + recess
}

/// The prototype's bedding planes (its `bed_height`, 9ce99e5): the plane at `elevation`, dipping
/// and wandering along the cliff, at `x`, and stepped up or down across each fault by its throw.
/// Shared by the face's relief and its texture.
fn bed_height(x: f32, elevation: f32) -> f32 {
    let mut dip = 0.24 * (x * 0.14).sin() + 0.095 * (x * 0.59).sin();
    for (distance, throw) in faults_near(x, elevation, 0.0) {
        // (Past 3 m either side, the step is whole, or not yet begun, to within 1e-10.)
        dip += throw * if distance > 3.0 { 1.0 } else if distance < -3.0 { 0.0 } else { 0.5 * (1.0 + (distance / 0.24).tanh()) };
    }
    elevation + dip
}

/// The face's place at `x`, height `z` (from its foot `foot` to its top `top`), in the world.
fn face(x: f32, z: f32, foot: f32, top: f32, phase: f32) -> Vector3<f32> {
    Vector3::new(x, z, terrain::cliff_z(x) + relief(x, z, foot, top, phase))
}

/// Where the face stands along z at `x`, `height` up, if the cliff is there at that height: for
/// what is thrown against it (the falls' spray).
pub fn face_z(terrain: &Terrain, x: f32, height: f32) -> Option<f32> {
    let (foot, top) = (terrain.cliff_foot(x), terrain.cliff_top(x));
    (top - foot >= LEAST_FACE && (foot..=top).contains(&height)).then(|| face(x, height, foot, top, terrain.fracture_phase).z)
}

/// How tall the face has to be, at the least, to be drawn: lower - at the ford, where the bank
/// runs up onto the plateau - it is sunk out of sight under the ground.
const LEAST_FACE: f32 = 0.5;

/// Puts the cliff's face into `graph`, in pieces drawn with `material`, solid, its top drawn with
/// the ground's `ground`. Returns the pieces of its face, and of its top (for the loam to cover,
/// as the ground's squares).
pub fn build(graph: &mut Graph, terrain: &Terrain, material: &MaterialResource, ground: &MaterialResource) -> (Vec<Handle<Node>>, Vec<Handle<Node>>) {
    let half = terrain::half_size();
    let phase = terrain.fracture_phase;
    let face = |x: f32, z: f32, foot: f32, top: f32| face(x, z, foot, top, phase);
    let pieces = (2.0 * half / PIECE).ceil() as usize;
    let mut meshes = Vec::new();
    let mut tops = Vec::new();
    for p in 0..pieces {
        let (left, right) = (-half + p as f32 * PIECE, (-half + (p + 1) as f32 * PIECE).min(half));
        let columns = ((right - left) * PER_METER).round() as usize;
        // As tall as the cliff is anywhere along this piece: rows evenly up from the ledge to its
        // top, each column's top its own.
        let spans: Vec<(f32, f32)> = (0..=columns)
            .map(|i| {
                let x = left + (right - left) * i as f32 / columns as f32;
                let (foot, top) = (terrain.cliff_foot(x), terrain.cliff_top(x));
                if top - foot < LEAST_FACE {
                    // Sunk under the ground.
                    (foot - 1.3, foot - 1.0)
                } else {
                    (foot, top)
                }
            })
            .collect();
        let tallest = spans.iter().fold(0.0f32, |a, &(foot, top)| a.max(top - foot));
        if tallest < LEAST_FACE {
            continue;
        }
        let rows = ((tallest + 0.3) * PER_METER).ceil().max(2.0) as usize;
        let mut vertices = Vec::with_capacity((columns + 1) * (rows + 2));
        for j in 0..=rows {
            for (i, &(foot, top)) in spans.iter().enumerate() {
                let x = left + (right - left) * i as f32 / columns as f32;
                // From just under its foot - into the ground - to its top.
                let z = foot - 0.3 + (top - foot + 0.3) * j as f32 / rows as f32;
                let at = face(x, z, foot, top);
                // Its normal from its neighbours along and up: out of the cliff, southward.
                let e = 0.05;
                let along = face(x + e, z, foot, top) - face(x - e, z, foot, top);
                let up = face(x, z + e, foot, top) - face(x, z - e, foot, top);
                let normal = along.cross(&up).try_normalize(1e-6).unwrap_or(Vector3::new(0.0, 0.0, -1.0));
                let normal = if normal.z > 0.0 { -normal } else { normal };
                let tangent = along.try_normalize(1e-6).unwrap_or(Vector3::x());
                // The prototype's projection: across the cliff, and up it, tipped a little by how
                // far in the face is, so its small ledges are covered.
                let half = terrain::half_size();
                let into = at.z - terrain::cliff_z(x);
                let uv = Vector2::new((x + half) / (2.0 * half), 1.0 - (z + 0.32 * into - TEXTURE_BOTTOM) / TEXTURE_HEIGHT);
                vertices.push(StaticVertex {
                    position: at,
                    tex_coord: uv,
                    normal,
                    tangent: Vector4::new(tangent.x, tangent.y, tangent.z, 1.0),
                });
            }
        }
        // And its top, capped back to where the plateau's ground steps up behind it, so that
        // nothing shows between them from above: ground, drawn as the plateau's is (its loam,
        // a meter to its tile), running on out to the face's edge.
        // It runs on back to the first row of the ground's grid wholly up on the plateau, to meet
        // the ground's own points there: the ground's triangles between that row and the row
        // before, down on the ledge, slant down under it, facing the cliff - unseen from the
        // plateau, they left a gap.
        // Welded to it, as plant_life 2136a99 welds the cliff to the plateau: the face's top row
        // and the top's first share their places and one normal between the face's and the
        // ground's, so the light runs on over the edge rather than breaking along it.
        for i in 0..=columns {
            let top = &mut vertices[rows * (columns + 1) + i];
            top.normal = (top.normal + Vector3::y()).try_normalize(1e-6).unwrap_or(Vector3::y());
        }
        let mut cap = Vec::with_capacity(3 * (columns + 1));
        for row in 0..3 {
            for (i, &(_, top)) in spans.iter().enumerate() {
                let x = left + (right - left) * i as f32 / columns as f32;
                let behind = terrain::cliff_z(x) + terrain::step(x) + 0.05;
                let at = match row {
                    0 => vertices[rows * (columns + 1) + i].position,
                    1 => Vector3::new(x, top, behind),
                    _ => {
                        let z = -half + ((behind + half) / terrain::SPACING).ceil() * terrain::SPACING;
                        Vector3::new(x, terrain.height(x, z) + 0.005, z)
                    }
                };
                let normal = if row == 0 { vertices[rows * (columns + 1) + i].normal } else { Vector3::y() };
                cap.push(StaticVertex { position: at, tex_coord: Vector2::new(at.x, at.z), normal, tangent: Vector4::new(1.0, 0.0, 0.0, 1.0) });
            }
        }
        let stride = columns + 1;
        let mut triangles = Vec::with_capacity(columns * rows * 2);
        for j in 0..rows {
            for i in 0..columns {
                let k = (j * stride + i) as u32;
                let s = stride as u32;
                // Facing south, out of the cliff.
                triangles.push(TriangleDefinition([k, k + s, k + 1]));
                triangles.push(TriangleDefinition([k + 1, k + s, k + s + 1]));
            }
        }
        let data = SurfaceData::new(VertexBuffer::new(vertices.len(), vertices).expect("a valid vertex layout"), TriangleBuffer::new(triangles));
        let mesh = MeshBuilder::new(BaseBuilder::new().with_name("Cliff"))
            .with_surfaces(vec![SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(material.clone()).build()])
            .build(graph)
            .to_base();
        meshes.push(mesh);
        let s = stride as u32;
        let triangles = (0..2 * s)
            .filter(|k| k % s != s - 1)
            .flat_map(|i| [TriangleDefinition([i, i + s, i + 1]), TriangleDefinition([i + 1, i + s, i + s + 1])])
            .collect();
        let data = SurfaceData::new(VertexBuffer::new(cap.len(), cap).expect("a valid vertex layout"), TriangleBuffer::new(triangles));
        let mesh = MeshBuilder::new(BaseBuilder::new().with_name("Cliff top"))
            .with_surfaces(vec![SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(ground.clone()).build()])
            .build(graph)
            .to_base();
        tops.push(mesh);
    }
    let mut body = BaseBuilder::new().with_name("Cliff body");
    for &mesh in meshes.iter().chain(&tops) {
        body = body.with_child(ColliderBuilder::new(BaseBuilder::new()).with_shape(ColliderShape::trimesh(vec![GeometrySource(mesh)])).build(graph));
    }
    RigidBodyBuilder::new(body).with_body_type(RigidBodyType::Static).build(graph);
    (meshes, tops)
}

/// Where the prototype's vines hang from, along its 78 m of cliff (`cliff_vines.py`, e1cae33): in
/// groups off the exposed fissures either side of the falls' wet slot. Tiled along ours.
const VINE_ANCHORS: [f32; 12] = [-21.7, -15.2, -10.5, -7.1, -5.1, 5.0, 7.0, 10.0, 13.6, 18.0, 24.5, 29.0];
/// How high the prototype's cliff is where its vines hang: they start from 0.16 to 3.06 m under
/// its top, as here.
const PROTOTYPE_TOP: f32 = 8.86;

/// Puts the vines clinging to the cliff's upper face into `graph`, from `seed`, as the
/// prototype's: in groups of six to ten strands, each a thin stem wandering down the face just
/// off it, tapering, leaves out from it every other step, now and then a second, younger one.
/// Not where the cliff is low (the ramp's western end), nor by the falls. Returns their meshes.
pub fn vines(graph: &mut Graph, terrain: &Terrain, seed: u64) -> Vec<Handle<Node>> {
    use crate::river_plants::{Parts, plain};
    let mut random = crate::random::Random(seed ^ 0x17a3);
    let half = terrain::half_size();
    let phase = terrain.fracture_phase;
    let tiles = (half / terrain::PROTOTYPE_WIDTH).ceil() as i32 + 1;
    let pieces = (2.0 * half / PIECE).ceil() as usize;
    let mut placed: Vec<Parts> = (0..pieces).map(|_| Parts::default()).collect();
    let mut strands = 0;
    for tile in -tiles..=tiles {
        for anchor in VINE_ANCHORS {
            let anchor = anchor + tile as f32 * terrain::PROTOTYPE_WIDTH;
            if anchor.abs() > half - 2.0 || (anchor - terrain::FALL_X).abs() < 4.5 {
                continue;
            }
            let (foot, top) = (terrain.cliff_foot(anchor), terrain.cliff_top(anchor));
            if top - foot < 6.0 {
                continue;
            }
            let parts = &mut placed[(((anchor + half) / PIECE) as usize).min(pieces - 1)];
            for strand in 0..6 + (random.unit() * 5.0) as usize {
                let x0 = anchor + random.between(-0.57, 0.57);
                let wander = random.between(0.0, TAU);
                let length = random.between(1.05, 3.5);
                let start = top - (PROTOTYPE_TOP - random.between(5.8, 8.7));
                let mut previous: Option<u32> = None;
                strands += 1;
                // A leaf off the stem at `center` (the prototype's coordinates: y toward the
                // cliff), its raised midrib catching the light off the river.
                let leaf = |parts: &mut Parts, center: Vector3<f32>, length: f32, direction: f32, random: &mut crate::random::Random| {
                    let forward = Vector3::new(0.70 * direction, -0.26, -0.57).normalize() * length;
                    let wide = Vector3::new(forward.z, -0.12 * length, -forward.x) * 0.62;
                    let base = parts.points.len() as u32;
                    parts.points.extend([
                        center,
                        center + forward * 0.40 + wide,
                        center + forward,
                        center + forward * 0.40 - wide,
                        center + forward * 0.43 + Vector3::new(0.0, -0.025, 0.0),
                    ]);
                    for edge in 0..4 {
                        let slot = [1, 1, 2][(random.unit() * 3.0) as usize % 3];
                        parts.faces.push(([base + edge, base + (edge + 1) % 4, base + 4], slot));
                    }
                };
                for index in 0..36 {
                    let distance = length * index as f32 / 35.0;
                    let z = start - distance;
                    if z < foot + 2.35 {
                        break;
                    }
                    let x = x0 + 0.14 * (wander + distance * 1.9).sin() + 0.065 * (wander * 3.0 + distance * 5.0).sin();
                    let (foot, top) = (terrain.cliff_foot(x), terrain.cliff_top(x));
                    if z > top {
                        if previous.is_some() {
                            break;
                        }
                        continue;
                    }
                    // On the face, just off it (toward the river: the prototype's -y).
                    let hit = face(x, z, foot, top, phase);
                    let off = 0.11 + 0.07 * (distance * 1.8 + wander).sin().powi(2);
                    let center = Vector3::new(hit.x, hit.z - off, hit.y);
                    let base = parts.points.len() as u32;
                    let radius = 0.026 - 0.017 * index as f32 / 35.0;
                    for side in 0..4 {
                        let angle = side as f32 * PI / 2.0;
                        parts.points.push(center + Vector3::new(angle.cos() * radius, angle.sin() * radius, 0.0));
                    }
                    if let Some(previous) = previous {
                        for side in 0..4u32 {
                            let end = (side + 1) % 4;
                            parts.quad([previous + side, previous + end, base + end, base + side], 0);
                        }
                    }
                    previous = Some(base);
                    if index % 2 == 1 {
                        let direction = if (index / 2 + strand) % 2 == 0 { 1.0 } else { -1.0 };
                        let scale = 1.0 - 0.35 * index as f32 / 35.0;
                        let size = random.between(0.16, 0.31) * scale;
                        leaf(parts, center, size, direction, &mut random);
                        if random.unit() < 0.62 {
                            let size = random.between(0.13, 0.23) * scale;
                            leaf(parts, center + Vector3::new(0.0, -0.045, 0.012), size, -direction, &mut random);
                        }
                    }
                }
            }
        }
    }
    let materials = [plain([0.055, 0.031, 0.014]), plain([0.065, 0.165, 0.029]), plain([0.14, 0.25, 0.045])];
    let mut meshes = Vec::new();
    for parts in placed {
        let surfaces: Vec<_> = parts
            .surfaces(3, crate::river_plants::to_world)
            .into_iter()
            .zip(&materials)
            .filter_map(|(data, material)| {
                data.map(|data| SurfaceBuilder::new(SurfaceResource::new_embedded(data)).with_material(material.clone()).build())
            })
            .collect();
        if surfaces.is_empty() {
            continue;
        }
        meshes.push(MeshBuilder::new(BaseBuilder::new().with_name("Cliff vines").with_cast_shadows(false)).with_surfaces(surfaces).build(graph).to_base());
    }
    Log::info(format!("Cliff vines: {strands} strands on the upper face"));
    meshes
}

/// The face's material: the prototype's weathered stone and soil, made here (see
/// [`texture_maps`]); plain, should its textures not be made.
pub fn material(seed: u64, terrain: &Terrain) -> MaterialResource {
    let mut material = Material::standard();
    let started = std::time::Instant::now();
    match texture_maps(seed, terrain) {
        Ok(maps) => {
            Log::info(format!("The cliff's textures made in {:.2} s", started.elapsed().as_secs_f32()));
            for (name, png) in [("diffuseTexture", maps.0), ("normalTexture", maps.1), ("roughnessTexture", maps.2)] {
                match Texture::load_from_memory(&png, TextureImportOptions::default()) {
                    Ok(texture) => material.bind(name, TextureResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, texture)),
                    Err(error) => Log::warn(format!("The cliff's {name} would not load: {error:?}")),
                }
            }
        }
        Err(error) => {
            Log::warn(format!("The cliff's textures could not be made ({error}); it is plain"));
            material.set_property("diffuseColor", SILTSTONE);
        }
    }
    MaterialResource::new_ok(Uuid::new_v4(), ResourceKind::Embedded, material)
}

/// Smooth value noise over a seeded lattice, in lattice cells: the prototype's `noise`.
struct Lattice {
    width: usize,
    values: Vec<f32>,
}

impl Lattice {
    fn new(seed: u64, width: usize, height: usize) -> Self {
        let mut random = crate::random::Random(seed);
        Self { width, values: (0..width * height).map(|_| random.unit()).collect() }
    }

    fn at(&self, gx: f32, gz: f32) -> f32 {
        let (gx, gz) = (gx.max(0.0), gz.max(0.0));
        let (i, j) = (gx as usize, gz as usize);
        let rows = self.values.len() / self.width;
        let (i, j) = (i.min(self.width - 2), j.min(rows - 2));
        let (u, v) = ((gx - i as f32).min(1.0), (gz - j as f32).min(1.0));
        let (u, v) = (u * u * (3.0 - 2.0 * u), v * v * (3.0 - 2.0 * v));
        let get = |a: usize, b: usize| self.values[b * self.width + a];
        let low = get(i, j) * (1.0 - u) + get(i + 1, j) * u;
        let high = get(i, j + 1) * (1.0 - u) + get(i + 1, j + 1) * u;
        low * (1.0 - v) + high * v
    }
}

/// The prototype's cross-section of weathered stone and exposed soil (`cliff_textures.py`), over
/// the whole cliff's width and height: as PNG files, its colour (sRGB), its normals and its
/// roughness. Mottling, grit and flecks in cool stone; seams of brown soil along the bedding
/// planes where the stone is worn back; dark cracks along the joints; faint bedding lines; moss
/// low on the face and in the seams, and the rock darker and smoother where it stays damp - low
/// down by the river, and in the falls' spray (plant_life e1cae33). Its noise drawn from `seed`.
pub fn texture_maps(seed: u64, terrain: &Terrain) -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), String> {
    let half = terrain::half_size();
    let (width_m, height_m) = (2.0 * half, TEXTURE_HEIGHT);
    let (width, height) = ((width_m * TEXELS_PER_METER) as usize, (height_m * TEXELS_PER_METER) as usize);
    // The cliff's top along it, for the soil under the plateau's ground.
    let tops: Vec<f32> = (0..width).map(|col| terrain.cliff_top((col as f32 + 0.5) / TEXELS_PER_METER - half)).collect();
    let tops = &tops;
    // Each noise its own lattice, scaled as the prototype's, in meters.
    let scaled = |seed: u64, sx: f32, sz: f32| (Lattice::new(seed, (width_m * sx) as usize + 3, (height_m * sz) as usize + 3), sx, sz);
    let mottling = scaled(seed ^ 291, 0.58, 1.65);
    let grit = scaled(seed ^ 292, 12.0, 13.0);
    let flecks = scaled(seed ^ 293, 31.0, 39.0);
    let erosion = scaled(seed ^ 294, 0.36, 0.94);
    let joints = scaled(seed ^ 295, 1.9, 0.52);
    let moss_field = scaled(seed ^ 296, 0.68, 1.8);
    let shoulder_grit = scaled(seed ^ 297, 3.6, 5.3);
    let mineral = scaled(seed ^ 298, 1.3, 0.38);
    // (Sampled sheared, as the prototype's: x*.31 + .19*z - wider by the shear.)
    let rock_field = (Lattice::new(seed ^ 299, ((width_m + 0.19 / 0.31 * height_m) * 0.31) as usize + 3, (height_m * 0.73) as usize + 3), 0.31, 0.73);
    let sample = |(lattice, sx, sz): &(Lattice, f32, f32), gx: f32, gz: f32| lattice.at(gx * sx, gz * sz);
    // Each column's bedding planes, worked out once: the bed at 0, then each seam in each repeat.
    let repeats = (height_m / SEAM_REPEAT).ceil() as usize + 1;
    let per_column = 1 + repeats * SEAMS.len();
    let beds: Vec<f32> = (0..width)
        .flat_map(|col| {
            let x = (col as f32 + 0.5) / TEXELS_PER_METER - half;
            std::iter::once(bed_height(x, 0.0)).chain(
                (0..repeats).flat_map(move |repeat| SEAMS.iter().map(move |&(elevation, _)| bed_height(x, elevation + repeat as f32 * SEAM_REPEAT))),
            )
        })
        .collect();
    let beds = &beds;
    // Each texel's relief (for its normal), colour and roughness, row 0 the top.
    let mut relief = vec![0.0f32; width * height];
    let mut colour = vec![0u8; width * height * 3];
    let mut rough = vec![0u8; width * height];
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let rows_per = height.div_ceil(threads);
    let blend = |a: [f32; 3], b: [f32; 3], t: f32| [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
    let to_srgb = |c: f32| {
        let c = c.clamp(0.0, 1.0);
        let c = if c <= 0.0031308 { c * 12.92 } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 };
        (c * 255.0).round() as u8
    };
    std::thread::scope(|scope| {
        let chunks = relief.chunks_mut(rows_per * width).zip(colour.chunks_mut(rows_per * width * 3)).zip(rough.chunks_mut(rows_per * width));
        for (chunk, ((relief, colour), rough)) in chunks.enumerate() {
            let (mottling, grit, flecks, erosion, joints, moss_field) = (&mottling, &grit, &flecks, &erosion, &joints, &moss_field);
            let (shoulder_grit, mineral, rock_field) = (&shoulder_grit, &mineral, &rock_field);
            scope.spawn(move || {
                for (k, texel) in relief.iter_mut().enumerate() {
                    let (row, col) = (chunk * rows_per + k / width, k % width);
                    let x = (col as f32 + 0.5) / TEXELS_PER_METER - half;
                    let z = TEXTURE_BOTTOM + height_m - (row as f32 + 0.5) / TEXELS_PER_METER;
                    let (gx, gz) = (x + half, z - TEXTURE_BOTTOM);
                    let m = sample(mottling, gx, gz);
                    let g = sample(grit, gx, gz);
                    let f = sample(flecks, gx, gz);
                    let sg = sample(shoulder_grit, gx, gz);
                    let eroded = z + 0.24 * (m - 0.5) + 0.076 * (sg - 0.5);
                    let worn = sample(erosion, gx, gz);
                    let exposed = ((worn - 0.25) / 0.44).clamp(0.0, 1.0);
                    // Soil in the seams, feathering into the stone (80a17a9).
                    let mut soil = 0.0f32;
                    let column = &beds[col * per_column..(col + 1) * per_column];
                    for repeat in 0..repeats {
                        for (index, &(_, thickness)) in SEAMS.iter().enumerate() {
                            let seam = (eroded - column[1 + repeat * SEAMS.len() + index]).abs();
                            let radius = thickness * (0.28 + 1.02 * m);
                            let band = ((radius + 0.15 - seam) / 0.30).clamp(0.0, 1.0);
                            soil = soil.max(band * band * (3.0 - 2.0 * band) * exposed);
                        }
                    }
                    // Weathered fines at the foot of the wall (the ledge, 1.55 m up), thinning
                    // away unevenly.
                    let talus = 1.58 + 0.42 * (2.0 * worn - 1.0) + 0.22 * (2.0 * m - 1.0);
                    let apron = (-((z - talus) / (0.48 + 0.40 * worn)).powi(2)).exp();
                    soil = soil.max(apron * (0.24 + 0.47 * worn));
                    let margin = 4.0 * soil * (1.0 - soil);
                    let chips = margin * ((sg - 0.58) / 0.35).clamp(0.0, 1.0) * (0.56 + 0.44 * g);
                    soil *= 1.0 - 0.51 * chips;
                    let field = sample(rock_field, gx + 0.19 / 0.31 * gz, gz);
                    let stone = blend([0.23, 0.24, 0.22], [0.55, 0.53, 0.48], 0.48 * field + 0.22 * m + 0.22 * g + 0.08 * f);
                    let dirt = blend([0.24, 0.163, 0.112], [0.44, 0.35, 0.249], 0.46 * m + 0.34 * g + 0.20 * f);
                    let j = sample(joints, gx + 0.6 * (z * 0.41).sin() / 1.9, gz);
                    let cracks = (1.0 - (j - 0.57).abs() * 28.0).clamp(0.0, 1.0) * (1.0 - soil);
                    // The faults, dark, as the face's relief steps along them (9ce99e5).
                    let fracture = faults_near(x, z, 0.071 * (z * 1.8).sin())
                        .map(|(distance, _)| (1.0 - distance.abs() / 0.14).clamp(0.0, 1.0))
                        .fold(0.0f32, f32::max)
                        * (0.4 + 0.6 * worn);
                    let bedding = 0.5 + 0.5 * ((z - column[0]) * 24.0).sin();
                    // Mineral fines tinting the stone beside the seams and the apron.
                    let dust = blend(dirt, stone, 0.33 + 0.26 * sg);
                    let weathered = blend(stone, dust, 0.56 * margin);
                    // Under the plateau's ground, at the cliff's top: its loam, then subsoil with
                    // stones in it, then the rock weathered and dusted with it, each giving way to
                    // the next unevenly, so the ground above and the beds below blend (the
                    // plateau's loam is the forest loam, sRGB 76, 57, 39 on average).
                    // (The horizons wander a meter up and down along the top, and reach further
                    // down along the joints.)
                    let uneven = 1.1 * (worn - 0.5) + 0.5 * (m - 0.5) + 0.12 * (sg - 0.5);
                    let tongue = (1.0 - (j - 0.57).abs() * 4.5).clamp(0.0, 1.0);
                    let depth = tops[col] - z - uneven - 0.5 * tongue * tongue;
                    let smooth = |a: f32, b: f32, t: f32| {
                        let t = ((t - a) / (b - a)).clamp(0.0, 1.0);
                        t * t * (3.0 - 2.0 * t)
                    };
                    let topsoil = 1.0 - smooth(0.15, 0.85, depth);
                    // (Patchy as it thins out down the face.)
                    let subsoil = ((1.0 - smooth(0.4, 2.8, depth)) * (0.75 + 0.6 * m) * 1.15 - 0.08).clamp(0.0, 1.0);
                    let regolith = 1.0 - smooth(1.0, 4.0, depth);
                    // Stones of the rock below broken up in the subsoil, fewer in the loam.
                    let stones = subsoil * ((sg - 0.5) / 0.25).clamp(0.0, 1.0) * (0.5 + 0.5 * g) * (1.0 - 0.6 * topsoil);
                    let loam = [0.072, 0.041, 0.020].map(|v| v * (0.78 + 0.44 * m) * (0.9 + 0.2 * g));
                    let under = blend(dirt, loam, 0.45);
                    let earth = topsoil.max(subsoil * (1.0 - stones));
                    let weathered = blend(weathered, dust, 0.6 * regolith);
                    let shade = (1.0 - (0.27 * cracks + 0.24 * fracture) * (1.0 - earth)) * (0.95 + 0.05 * bedding);
                    let c = blend(weathered, dirt, soil).map(|v| v * shade);
                    let c = blend(c, under, subsoil * (1.0 - stones));
                    // Lichen on the bare stone; moss where it is damp low down and in the seams.
                    let lichen = ((sample(mineral, gx + 0.26 * (z * 1.1).sin() / 1.3, gz) - 0.65) * 2.4).clamp(0.0, 1.0) * (0.43 + 0.57 * g) * (1.0 - soil) * (1.0 - earth);
                    let c = blend(c, [0.61, 0.58, 0.43], 0.41 * lichen);
                    let damp_base = (-((z - 0.34) / 1.62).powi(2)).exp();
                    let moss = ((sample(moss_field, gx, gz) - 0.56) * 2.8).clamp(0.0, 1.0) * (0.55 * damp_base + 0.35 * soil) * (1.0 - topsoil);
                    let c = blend(c, [0.21, 0.32, 0.13], moss);
                    let c = blend(c, loam, topsoil * (1.0 - 0.5 * stones));
                    // Wet by the river, and in the falls' spray, more where the stone is worn.
                    let spray = (-((x - terrain::FALL_X + 0.21 * (z * 1.4).sin()) / (2.8 + 0.8 * worn)).powi(2)).exp();
                    let wet = damp_base.max(spray * (0.40 + 0.55 * worn));
                    let darker = 1.0 - 0.34 * wet * (0.55 + 0.45 * m);
                    for (o, v) in colour[k * 3..k * 3 + 3].iter_mut().zip(c) {
                        *o = to_srgb(v * darker);
                    }
                    *texel = 0.022 * m + 0.010 * g + 0.003 * f - 0.034 * soil.max(earth) - 0.015 * cracks * (1.0 - earth) + 0.012 * stones
                        + 0.006 * bedding * (1.0 - soil) - 0.029 * fracture + 0.006 * lichen + 0.019 * chips;
                    rough[k] = ((0.71 + 0.19 * soil.max(earth) + 0.07 * g - 0.26 * wet + 0.08 * moss + 0.038 * margin).clamp(0.0, 1.0) * 255.0).round() as u8;
                }
            });
        }
    });
    // Normals from the relief's slopes, across and up, as the prototype's.
    let step = 1.0 / TEXELS_PER_METER;
    let mut normals = vec![0u8; width * height * 3];
    for row in 0..height {
        for col in 0..width {
            let at = |r: usize, c: usize| relief[r.min(height - 1) * width + c.min(width - 1)];
            let dx = (at(row, col + 1) - at(row, col.saturating_sub(1))) / (2.0 * step);
            // Rows run down the cliff: up is toward the row before.
            let dz = (at(row.saturating_sub(1), col) - at(row + 1, col)) / (2.0 * step);
            let n = Vector3::new(-dx, -dz, 1.0).normalize();
            let k = (row * width + col) * 3;
            normals[k] = ((n.x * 0.5 + 0.5) * 255.0).round() as u8;
            normals[k + 1] = ((n.y * 0.5 + 0.5) * 255.0).round() as u8;
            normals[k + 2] = ((n.z * 0.5 + 0.5) * 255.0).round() as u8;
        }
    }
    let png = |bytes: &[u8], kind: image::ExtendedColorType| -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        image::ImageEncoder::write_image(image::codecs::png::PngEncoder::new(&mut out), bytes, width as u32, height as u32, kind)
            .map_err(|e| e.to_string())?;
        Ok(out)
    };
    Ok((png(&colour, image::ExtendedColorType::Rgb8)?, png(&normals, image::ExtendedColorType::Rgb8)?, png(&rough, image::ExtendedColorType::L8)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cliff_texture_covers_the_cliff_in_stone_and_soil() {
        let (colour, normals, roughness) = texture_maps(crate::game::SEED, &Terrain::new(crate::game::SEED)).expect("made");
        let image = image::load_from_memory(&colour).expect("a png").to_rgb8();
        let half = terrain::half_size();
        assert_eq!(image.width() as f32, 2.0 * half * TEXELS_PER_METER);
        assert_eq!(image.height() as f32, TEXTURE_HEIGHT * TEXELS_PER_METER);
        // Stone, grey, and seams of soil, browner: red over blue by some margin in places.
        let (mut soil, mut stone) = (0, 0);
        for p in image.pixels().step_by(97) {
            if p[0] as i32 > p[2] as i32 + 25 { soil += 1 } else { stone += 1 }
        }
        assert!(soil > 0 && stone > soil, "{soil} soil, {stone} stone");
        assert!(image::load_from_memory(&normals).is_ok() && image::load_from_memory(&roughness).is_ok());
    }

    #[test]
    fn the_beds_step_at_the_faults_and_meet_where_the_prototype_repeats() {
        // What the faults throw in all comes to nothing over a repeat.
        assert!(FAULTS.iter().map(|f| f.2).sum::<f32>().abs() < 1e-4);
        for elevation in [0.3, 4.0, 13.2, 29.0] {
            let mut x = -200.0;
            while x < 200.0 {
                let step = (bed_height(x + 0.01, elevation) - bed_height(x, elevation)).abs();
                assert!(step < 0.015, "the bed at {elevation} m jumps {step} at {x}");
                x += 0.01;
            }
        }
        // And it steps across a fault: 4.6 m along, 4 m up, the prototype's 47 cm.
        let across = bed_height(5.6, 4.0) - bed_height(3.6, 4.0);
        let smooth = 0.24 * ((5.6f32 * 0.14).sin() - (3.6f32 * 0.14).sin()) + 0.095 * ((5.6f32 * 0.59).sin() - (3.6f32 * 0.59).sin());
        assert!((across - smooth - 0.47).abs() < 0.03, "{across}");
    }

    #[test]
    fn the_face_stands_on_the_cliff_line_its_strata_easing_off_at_top_and_foot() {
        for phase in [0.0, 2.1, 4.4] {
            for k in 0..160 {
                let x = -158.0 + k as f32 * 2.0;
                let top = 30.0;
                let foot = terrain::CAVE_FLOOR;
                // From the cliff's line at its foot to the rim at its top.
                assert!((relief(x, top, foot, top, phase) - terrain::rim(x)).abs() < 1e-4);
                assert!(relief(x, foot, foot, top, phase).abs() < 1e-5);
                for k in 0..60 {
                    let z = foot + k as f32 * 0.5;
                    let r = relief(x, z, foot, top, phase);
                    // Never back past the ground's step behind it.
                    assert!(r < terrain::step(x) - terrain::CLIFF_BEHIND + 1e-4, "{r} at {x}, {z}");
                    // Within a little of its line for a head's height over the ledge.
                    if z < foot + 1.75 {
                        assert!(r > -0.3 - terrain::rim(x).abs() * 0.1 - 0.6, "{r} at {x}, {z}");
                    }
                }
            }
        }
    }
}
