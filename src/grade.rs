//! How the camera sees: its exposure, adapting to the light as an eye or a film camera does -
//! opening up under the trees, closing down in the open sun. (No colour grade: the engine's
//! wgpu backend loses the blue of its 3D look-up table, and any grade turned the sky green.)

use fyrox::scene::camera::Exposure;

/// How far the exposure opens and closes: the frame's average luminance it is set by, clamped
/// to these. A fixed exposure of 1 is an average of 1/9.6 (about 0.104): under the trees it opens
/// up to about 1.7 times that, in the open it closes down to two thirds.
pub const EXPOSURE: Exposure = Exposure::Auto { min_luminance: 0.06, max_luminance: 0.16 };
/// How quickly it adapts, a share of the way a second (the engine's default 0.5 is quick to
/// pump as the view swings between trees and sky).
pub const ADAPTATION: f32 = 0.35;
