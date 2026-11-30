//! The plateau's cliff: its face from the ledge along its foot up to the plateau's top, as
//! plant_life's Fern Falls prototype draws it (its "Stratified cliff" surfaces and
//! `cliff_textures.py`, 32ff63e) - bedding planes dipping and wandering along it, strata standing
//! out and falling back along them, fine joints; weathered stone with seams of exposed soil,
//! cracks and bedding lines, as colour, normal and roughness maps projected across it - raised to
//! a hundred feet. The ground's own step up to the plateau lies just behind it ([`terrain::CLIFF_BEHIND`]),
//! out of sight; the face is solid underfoot and to the touch.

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

/// How far out of the cliff line the face stands at `x`, height `z`: the prototype's strata,
/// joints and ledges, easing off at the top and the foot. Positive into the cliff.
fn relief(x: f32, z: f32, foot: f32, top: f32) -> f32 {
    let bedding = z - bed_height(x, 0.0);
    let strata = (5.7 * bedding).cos() + 0.35 * (10.9 * bedding + 0.28 * (x * 0.68).sin()).cos();
    let joints = 0.045 * (x * 2.9 + 0.5 * z).sin() + 0.026 * (x * 4.1 - 2.9 * z).sin();
    let ledge = 0.10 * strata + joints + 0.09 * (x * 0.91 + z * 1.8).sin();
    ledge * ((top - z) * 2.4).clamp(0.0, 1.0) * ((z - foot) * 2.4).clamp(0.0, 1.0)
}

/// The prototype's bedding planes (its `bed_height`): the plane at `elevation`, dipping and
/// wandering along the cliff, at `x`. Shared by the face's relief and its texture.
fn bed_height(x: f32, elevation: f32) -> f32 {
    elevation + 0.31 * (x * 0.14).sin() + 0.12 * (x * 0.59).sin() + 0.07 * (x * 1.93).sin()
}

/// The face's place at `x`, height `z` (from its foot `foot` to its top `top`), in the world.
fn face(x: f32, z: f32, foot: f32, top: f32) -> Vector3<f32> {
    Vector3::new(x, z, terrain::cliff_z(x) + relief(x, z, foot, top))
}

/// How tall the face has to be, at the least, to be drawn: lower - at the ford, where the bank
/// runs up onto the plateau - it is sunk out of sight under the ground.
const LEAST_FACE: f32 = 0.5;

/// Puts the cliff's face into `graph`, in pieces drawn with `material`, solid. Returns the
/// pieces.
pub fn build(graph: &mut Graph, terrain: &Terrain, material: &MaterialResource) -> Vec<Handle<Node>> {
    let half = terrain::half_size();
    let pieces = (2.0 * half / PIECE).ceil() as usize;
    let mut meshes = Vec::new();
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
        let mut vertices = Vec::with_capacity((columns + 1) * (rows + 1));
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
    }
    let mut body = BaseBuilder::new().with_name("Cliff body");
    for &mesh in &meshes {
        body = body.with_child(ColliderBuilder::new(BaseBuilder::new()).with_shape(ColliderShape::trimesh(vec![GeometrySource(mesh)])).build(graph));
    }
    RigidBodyBuilder::new(body).with_body_type(RigidBodyType::Static).build(graph);
    meshes
}

/// The face's material: the prototype's weathered stone and soil, made here (see
/// [`texture_maps`]); plain, should its textures not be made.
pub fn material() -> MaterialResource {
    let mut material = Material::standard();
    let started = std::time::Instant::now();
    match texture_maps() {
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
/// planes where the stone is worn back; dark cracks along the joints; faint bedding lines.
pub fn texture_maps() -> Result<(Vec<u8>, Vec<u8>, Vec<u8>), String> {
    let half = terrain::half_size();
    let (width_m, height_m) = (2.0 * half, TEXTURE_HEIGHT);
    let (width, height) = ((width_m * TEXELS_PER_METER) as usize, (height_m * TEXELS_PER_METER) as usize);
    // Each noise its own lattice, scaled as the prototype's, in meters.
    let scaled = |seed: u64, sx: f32, sz: f32| (Lattice::new(seed, (width_m * sx) as usize + 3, (height_m * sz) as usize + 3), sx, sz);
    let mottling = scaled(291, 0.58, 1.65);
    let grit = scaled(292, 12.0, 13.0);
    let flecks = scaled(293, 31.0, 39.0);
    let erosion = scaled(294, 0.36, 0.94);
    let joints = scaled(295, 1.9, 0.52);
    let sample = |(lattice, sx, sz): &(Lattice, f32, f32), gx: f32, gz: f32| lattice.at(gx * sx, gz * sz);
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
            let (mottling, grit, flecks, erosion, joints) = (&mottling, &grit, &flecks, &erosion, &joints);
            scope.spawn(move || {
                for (k, texel) in relief.iter_mut().enumerate() {
                    let (row, col) = (chunk * rows_per + k / width, k % width);
                    let x = (col as f32 + 0.5) / TEXELS_PER_METER - half;
                    let z = TEXTURE_BOTTOM + height_m - (row as f32 + 0.5) / TEXELS_PER_METER;
                    let (gx, gz) = (x + half, z - TEXTURE_BOTTOM);
                    let m = sample(mottling, gx, gz);
                    let g = sample(grit, gx, gz);
                    let f = sample(flecks, gx, gz);
                    let eroded = z + 0.24 * (m - 0.5);
                    let exposed = ((sample(erosion, gx, gz) - 0.19) / 0.38).clamp(0.0, 1.0);
                    let mut soil = 0.0f32;
                    for repeat in 0..((height_m / SEAM_REPEAT).ceil() as usize + 1) {
                        for &(elevation, thickness) in &SEAMS {
                            let seam = (eroded - bed_height(x, elevation + repeat as f32 * SEAM_REPEAT)).abs();
                            let band = ((thickness * (0.20 + 1.12 * m) - seam) / 0.11).clamp(0.0, 1.0) * exposed;
                            soil = soil.max(band);
                        }
                    }
                    let stone = blend([0.25, 0.26, 0.25], [0.53, 0.52, 0.47], 0.48 * m + 0.34 * g + 0.18 * f);
                    let dirt = blend([0.21, 0.13, 0.086], [0.53, 0.37, 0.245], 0.46 * m + 0.34 * g + 0.20 * f);
                    let j = sample(joints, gx + 0.6 * (z * 0.41).sin() / 1.9, gz);
                    let cracks = (1.0 - (j - 0.57).abs() * 28.0).clamp(0.0, 1.0) * (1.0 - soil);
                    let bedding = 0.5 + 0.5 * ((z - bed_height(x, 0.0)) * 24.0).sin();
                    let shade = (1.0 - 0.34 * cracks) * (0.89 + 0.11 * bedding);
                    let c = blend(stone, dirt, soil);
                    for (o, v) in colour[k * 3..k * 3 + 3].iter_mut().zip(c) {
                        *o = to_srgb(v * shade);
                    }
                    *texel = 0.022 * m + 0.010 * g + 0.003 * f - 0.034 * soil - 0.015 * cracks + 0.006 * bedding * (1.0 - soil);
                    rough[k] = ((0.71 + 0.19 * soil + 0.07 * g).clamp(0.0, 1.0) * 255.0).round() as u8;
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
        let (colour, normals, roughness) = texture_maps().expect("made");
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
    fn the_face_stands_on_the_cliff_line_its_strata_easing_off_at_top_and_foot() {
        for x in [-100.0f32, -30.0, 0.0, 70.0] {
            let top = 30.0;
            let foot = terrain::CAVE_FLOOR;
            assert!(relief(x, top, foot, top).abs() < 1e-5 && relief(x, foot, foot, top).abs() < 1e-5);
            for k in 0..40 {
                let z = foot + k as f32 * 0.7;
                // Never out past the ground's step behind it.
                assert!(relief(x, z, foot, top).abs() < 0.55 && 0.55 < terrain::CLIFF_BEHIND, "{} at {x}, {z}", relief(x, z, foot, top));
            }
        }
    }
}
