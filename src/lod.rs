//! Plants' levels of detail, for when Yoctite is not drawing the scene.
//!
//! Yoctite draws every mesh as clusters at the detail each needs from the camera, so a tree far
//! off costs little. Where it cannot run (the graphics card, a failure, WILDERNESS_YOCTITE=0) the
//! renderer draws every mesh whole however far off - some two thousand trees of thousands of
//! triangles each, and the floor's plants. Then the plants are swapped for plant_life's distance
//! meshes (5153b27's `plant_lods.py`: `<plant>-lod1.glb`, `<plant>-lod2.glb`, about 55% and 22% of
//! the triangles, the foliage kept as whole cards, the same ground pivot and textures), by how
//! big each looks: its height over its distance. The distance meshes are static: only the full
//! one sways, and only near by.
//!
//! `tools/plant_lods.py` runs plant_life's `export_lods` on the models in `data`.

/// How many levels there are: the full model and plant_life's two.
pub const LEVELS: usize = 3;

/// Below these sizes on screen - a plant's height over its distance - it is drawn at the next
/// level down: a 20 m tree whole within 170 m, its first distance mesh within 400 m; a half-meter
/// fern whole within 4 m, its first within 10.
const SIZES: [f32; LEVELS - 1] = [0.12, 0.05];

/// How much smaller than its level's size a plant must look before it goes down a level, and
/// bigger before it comes back up: walking to and fro over the line does not swap it over and over.
const HYSTERESIS: f32 = 1.15;

/// The file of `path`'s model at `level`: `path` itself at 0.
pub fn path_at(path: &str, level: usize) -> String {
    match (level, path.strip_suffix(".glb")) {
        (0, _) | (_, None) => path.to_string(),
        (level, Some(stem)) => format!("{stem}-lod{level}.glb"),
    }
}

/// The level a plant `height` meters tall at `distance` meters is drawn at, now at `current`.
pub fn level(current: usize, height: f32, distance: f32) -> usize {
    let size = height / distance.max(0.01);
    let fits = |level: usize| {
        // Whether a plant this size may be drawn at `level` or coarser.
        level == 0 || {
            let edge = SIZES[level - 1];
            // Going coarser it must look smaller than the edge by the margin; staying, not bigger.
            if level > current { size < edge / HYSTERESIS } else { size < edge * HYSTERESIS }
        }
    };
    (0..LEVELS).rev().find(|&level| fits(level)).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_files_are_plant_lifes() {
        assert_eq!(path_at("data/trees/pine.glb", 0), "data/trees/pine.glb");
        assert_eq!(path_at("data/trees/pine.glb", 2), "data/trees/pine-lod2.glb");
    }

    #[test]
    fn a_plant_goes_down_as_it_gets_smaller_and_not_back_at_the_line() {
        assert_eq!(level(0, 20.0, 50.0), 0);
        assert_eq!(level(0, 20.0, 250.0), 1);
        assert_eq!(level(0, 20.0, 1000.0), 2);
        // Just past the edge: stays where it was, either side.
        let at_edge = 20.0 / SIZES[0];
        assert_eq!(level(0, 20.0, at_edge * 1.05), 0);
        assert_eq!(level(1, 20.0, at_edge * 0.95), 1);
        assert_eq!(level(1, 20.0, at_edge * 0.8), 0);
    }
}
