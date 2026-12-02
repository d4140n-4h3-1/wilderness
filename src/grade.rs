//! How the camera sees: its exposure, adapting to the light as an eye or a film camera does -
//! opening up under the trees, as plant_life's renders in the open; and its tone mapping,
//! plant_life's: Blender's AgX view transform, so bright colours run to white as on film and
//! shade keeps its colour.

use fyrox::scene::camera::{Exposure, ToneMapping};

/// How far the exposure opens: the frame's average luminance it is set by, clamped to these. A
/// fixed exposure of 1 - Blender's, as plant_life renders - is an average of 1/9.6 (about
/// 0.104): the most it closes to, in the open, the lighting being plant_life's; under the trees
/// it opens up to about 1.7 times that.
pub const EXPOSURE: Exposure = Exposure::Auto { min_luminance: 0.06, max_luminance: 0.104 };

/// plant_life's view transform.
pub const TONE_MAPPING: ToneMapping = ToneMapping::AgX;
/// How quickly it adapts, a share of the way a second (the engine's default 0.5 is quick to
/// pump as the view swings between trees and sky).
pub const ADAPTATION: f32 = 0.35;
