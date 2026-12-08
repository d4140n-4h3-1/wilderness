//! The game: a forest in afternoon sun, with a breeze through it, and a player walking through
//! it.

use crate::{
    day::Day,
    litter::Litter,
    seasons::Seasons,
    weather::Weather,
    floor::{self, Floor},
    flashlight::Flashlight,
    lantern::Lantern,
    hud::WindGauge,
    forest::{self, SPECIES},
    models::{self, Prepared},
    player::Player,
    sky::Sky,
    terrain::Terrain,
    water::Water,
    wind::Wind,
};
use fyrox::{
    core::{
        algebra::{UnitQuaternion, Vector2, Vector3},
        color::Color,
        log::Log,
        pool::Handle,
        reflect::prelude::*,
        visitor::prelude::*,
    },
    engine::GraphicsContext,
    event::{ElementState, Event, KeyEvent, MouseButton, WindowEvent},
    gui::{
        HorizontalAlignment, Thickness, UserInterface, VerticalAlignment,
        brush::Brush,
        text::{Text, TextBuilder, TextMessage},
        widget::{WidgetBuilder, WidgetMessage},
    },
    keyboard::{KeyCode, PhysicalKey},
    material::{Material, MaterialResource},
    plugin::{Plugin, PluginContext, error::GameResult},
    resource::model::{Model, ModelResource, ModelResourceExtension},
    scene::{
        EnvironmentLightingSource, Fog, Scene,
        base::BaseBuilder,
        collider::{ColliderBuilder, ColliderShape},
        graph::Graph,
        node::Node,
        light::{
            BaseLightBuilder,
            directional::{CsmOptions, DirectionalLight, DirectionalLightBuilder, FrustumSplitOptions},
        },
        mesh::Mesh,
        rigidbody::{RigidBodyBuilder, RigidBodyType},
        skybox::SkyBoxKind,
        transform::TransformBuilder,
    },
    window::CursorGrabMode,
};
use fyrox::{graph::SceneGraph, material::MaterialResourceExtension};

/// Which forest grows, unless WILDERNESS_SEED says otherwise: the start in the open, under the sky
/// to see the rain and snow come down and the snow build up, Fern River and the falls across it to
/// the north; plant_life's woodland cabin a short walk off; a stream 16 m off and a pond 25 m,
/// with their bank grasses and water mint; nine broad-leaved trees within 30 m to turn with the
/// seasons, beech and aspen among them, a wild bee nest under an oak's or beech's limb, and eight
/// spruces, pines and firs within 20 m for the snow to lie on. It also sets the cliff's fractures
/// and texture, its vines, the river's plants and the falls' spray, as plant_life's Fern Falls
/// seed does. (Seeds 4376 and 4385 grow forests of their own, each with its cabin, round the same
/// falls with WILDERNESS_SEED.)
pub const SEED: u64 = 4430;
/// Light from the sky on the side of things the sun is not on: plant_life's Fern Falls sky's, as
/// the day's (see `day.rs`).
const AMBIENT: Color = Color::opaque(61, 72, 85);
/// The sun: warm, in the afternoon.
const SUN: Color = Color::opaque(255, 244, 222);
/// The sun's height over the horizon, and its bearing, in degrees.
const SUN_ELEVATION: f32 = 38.0;
const SUN_BEARING: f32 = 35.0;
/// Where each of the sun's three shadow maps ends, in meters from the eye, where shadows are not
/// traced (see `main.rs`). The engine's own (5, 25, 64 m) spread the last map so thin that its
/// edges step; further than 80 m costs more draws than the haze lets a shadow show.
const SHADOW_CASCADES: [f32; 3] = [8.0, 30.0, 80.0];
/// A light blue haze, which hides the edge of the forest: faint, from 45 m - plant_life's air is
/// clear (at 0.012 from 20 m, the haze greyed the cliff and whited out all past 30 m).
const HAZE: Fog = Fog {
    color: Color::opaque(178, 192, 204),
    density: 0.004,
    start: 45.0,
    base_height: 0.0,
    height_falloff: 0.02,
    sky_opacity: 0.0,
};
/// Bare earth, should the forest loam not load.
const GROUND: Color = Color::opaque(104, 88, 64);
/// The forest floor's soil: a tile a meter across, repeated.
const LOAM: &str = "data/ground/forest-loam.glb";
/// How far past the trees the ground goes, and where the invisible walls that keep the player in
/// stand, in meters.
pub const BORDER: f32 = 12.0;

/// How far under the ground the player's feet may be before they are taken to have fallen
/// through it, in meters: past a step's or a slope's slack.
const FALLEN_THROUGH: f32 = 2.0;

/// Hours between the light's directions baked (see `fyrox_gfx::BakedSun`): the sun moves 7.5
/// degrees in half an hour, and a pixel's shadow is blended from the two either side.
const SUN_PATH_STEP: f32 = 0.5;
/// Within the first distance from the player, in meters, trees sway fully; past the second, not
/// at all, between, less and less.
const TREES_SWAY: (f32, f32) = (60.0, 85.0);
/// How many trees are swapped for another level of detail in a frame, at most (see `lod.rs`).
const TREE_SWAPS_PER_FRAME: usize = 24;
/// What the help line says once the forest has grown.
/// What the player is shown when the crosshair is on the cabin's door within reach, and while
/// they hold it.
const DOOR_PROMPT: &str = "Hold click and move the mouse to open or shut the door";
const DOOR_HELD_PROMPT: &str = "Mouse forward to push the door  ·  back to pull it";
const HELP: &str = "WASD walk  ·  Shift run  ·  Space jump  ·  F flashlight  ·  L lantern  ·  R weather  ·  ~ console  ·  Click to look around  ·  Esc free the mouse";

#[derive(Default, Debug, PartialEq, Visit, Reflect)]
#[reflect(non_cloneable, type_uuid = "6f1c2b7e-4a5d-4e8b-9c3a-1d2e7f80a915")]
pub struct Wilderness {
    #[visit(skip)]
    #[reflect(hidden)]
    scene: Handle<Scene>,
    /// The field the engine's grass grows on: given its map once the forest is planted, and the
    /// wind every frame.
    #[visit(skip)]
    #[reflect(hidden)]
    grass: Option<fyrox_gfx::GrassField>,
    /// The light's path over the day, for its shadows baked (see `fyrox_gfx::BakedSun`), and the
    /// day it was last set for (-1 with the clock stopped).
    #[visit(skip)]
    #[reflect(hidden)]
    sun_path: Option<fyrox_gfx::SunPath>,
    #[visit(skip)]
    #[reflect(hidden)]
    sun_path_day: Option<i32>,
    /// The lights the water glints with, as last found in the graph.
    #[visit(skip)]
    #[reflect(hidden)]
    lamp_nodes: crate::water::LampNodes,
    /// The models of the [`SPECIES`], in that order, then of the floor's [`floor::kinds`], then
    /// the [`LOAM`], loading until the forest is planted.
    #[visit(skip)]
    #[reflect(hidden)]
    models: Vec<ModelResource>,
    /// The trees' and the floor's plants' distance models, from the first down (see `lod.rs`),
    /// by the same index as `models`: none for a model without.
    #[visit(skip)]
    #[reflect(hidden)]
    lods: Vec<Vec<ModelResource>>,
    /// Whether Yoctite is drawing the scene: while it is not, the trees and plants are swapped for
    /// their distance models far off.
    #[visit(skip)]
    #[reflect(hidden)]
    yoctite: Option<fyrox_gfx::Status>,
    /// plant_life's woodland cabin (see `cabin.rs`), loading until it is built.
    #[visit(skip)]
    #[reflect(hidden)]
    cabin: Option<ModelResource>,
    /// plant_life's hanging lantern, to hang in the cabin.
    #[visit(skip)]
    #[reflect(hidden)]
    cabin_lantern: Option<ModelResource>,
    /// plant_life's wild bee nest, to hang from a tree (see `bee_nest.rs`).
    bee_nest: Option<ModelResource>,
    planted: bool,
    /// The land, and its ground's squares, bare earth until the loam takes its place.
    #[visit(skip)]
    #[reflect(hidden)]
    terrain: Option<Terrain>,
    #[visit(skip)]
    #[reflect(hidden)]
    ground: Vec<Handle<Node>>,
    /// The plateau's cliff face, its rock's texture laid over it once loaded.
    #[visit(skip)]
    #[reflect(hidden)]
    cliff: Vec<Handle<Node>>,
    /// Fern Falls: its curtain, foam and spray.
    #[visit(skip)]
    #[reflect(hidden)]
    falls: crate::falls::Falls,
    /// The view from under the water.
    #[visit(skip)]
    #[reflect(hidden)]
    underwater: crate::underwater::Underwater,
    /// The water in the river and the streams.
    #[visit(skip)]
    #[reflect(hidden)]
    water: Water,
    #[visit(skip)]
    #[reflect(hidden)]
    floor: Option<Floor>,
    #[visit(skip)]
    #[reflect(hidden)]
    prepared: Prepared,
    #[visit(skip)]
    #[reflect(hidden)]
    wind: Option<Wind>,
    /// The cabin's door, swinging in it.
    #[visit(skip)]
    #[reflect(hidden)]
    cabin_door: Option<crate::cabin::Door>,
    #[visit(skip)]
    #[reflect(hidden)]
    gauge: WindGauge,
    /// The engine's console, opened with the tilde key: `tnc` toggles no clip.
    #[visit(skip)]
    #[reflect(hidden)]
    console: fyrox::console::Console,
    /// "No clip", in the top right corner while it is on.
    #[visit(skip)]
    #[reflect(hidden)]
    noclip_tag: Handle<Text>,
    /// Every tree, swaying, as it stands in the scene, and as laid out; their node; how tall each
    /// species' model is; their surfaces seen from both sides at each level of detail; and the
    /// randomness of the sways of trees put in again.
    #[visit(skip)]
    #[reflect(hidden)]
    trees: Vec<forest::Stand>,
    #[visit(skip)]
    #[reflect(hidden)]
    laid_out: Vec<forest::Tree>,
    #[visit(skip)]
    #[reflect(hidden)]
    forest: Handle<Node>,
    #[visit(skip)]
    #[reflect(hidden)]
    tree_heights: Vec<f32>,
    #[visit(skip)]
    #[reflect(hidden)]
    tree_sides: Vec<Vec<Vec<bool>>>,
    #[visit(skip)]
    #[reflect(hidden)]
    tree_random: crate::random::Random,
    #[visit(skip)]
    #[reflect(hidden)]
    player: Player,
    /// Whether the mouse is held by the window, turning the view.
    mouse_captured: bool,
    focused: bool,
    /// The line of text at the top of the screen.
    #[visit(skip)]
    #[reflect(hidden)]
    status: Handle<Text>,
    /// The crosshair, and under it what the player can do with what it is on.
    crosshair: Handle<Text>,
    prompt: Handle<Text>,
    #[visit(skip)]
    #[reflect(hidden)]
    prompting: &'static str,
    /// The time of day going by (see `day.rs`); none when WILDERNESS_DAY=0, the afternoon staying.
    #[visit(skip)]
    #[reflect(hidden)]
    day: Option<Day>,
    /// The plants' materials that change with the seasons (see `seasons.rs`), once planted.
    #[visit(skip)]
    #[reflect(hidden)]
    seasons: Option<Seasons>,
    /// Clear, rain or snow (see `weather.rs`).
    #[visit(skip)]
    #[reflect(hidden)]
    weather: Option<Weather>,
    /// The hours of snow the grass was last told of.
    #[visit(skip)]
    #[reflect(hidden)]
    grass_snow: Option<f32>,
    /// The game's hours gone by when the snow was last told (see `Day::hours_gone`).
    #[visit(skip)]
    #[reflect(hidden)]
    hours_seen: f64,
    /// The leaves fallen round the broad-leaved trees (see `litter.rs`), once planted.
    #[visit(skip)]
    #[reflect(hidden)]
    litter: Option<Litter>,
    #[visit(skip)]
    #[reflect(hidden)]
    sun: Handle<DirectionalLight>,
    /// What the player can light the way with: one at a time.
    #[visit(skip)]
    #[reflect(hidden)]
    flashlight: Flashlight,
    #[visit(skip)]
    #[reflect(hidden)]
    lantern: Option<Lantern>,
    /// The sky, while days go by.
    #[visit(skip)]
    #[reflect(hidden)]
    sky: Sky,
    /// The footsteps, the running water and the wind in the trees.
    #[visit(skip)]
    #[reflect(hidden)]
    sounds: crate::sound::Sounds,
    /// What the status line says, the clock included.
    #[visit(skip)]
    #[reflect(hidden)]
    shown_status: String,
}

impl Wilderness {
    /// The game, its grass growing on `grass` (see [`crate::grass`]).
    pub fn with_grass(mut self, grass: fyrox_gfx::GrassField) -> Self {
        self.grass = Some(grass);
        self
    }

    /// The game, told by `status` whether Yoctite is drawing the scene.
    pub fn with_yoctite_drawing(mut self, status: fyrox_gfx::Status) -> Self {
        self.yoctite = Some(status);
        self
    }

    /// The game, keeping `path` set to the light's path over the day, for its shadows baked.
    pub fn with_sun_path(mut self, path: fyrox_gfx::SunPath) -> Self {
        self.sun_path = Some(path);
        self
    }
}

impl Wilderness {
    fn build_scene(&mut self, ctx: &mut PluginContext) {
        let mut scene = Scene::new();
        scene.rendering_options.ambient_lighting_color = AMBIENT;
        scene.rendering_options.environment_lighting_source = EnvironmentLightingSource::AmbientColor;
        scene.rendering_options.fog = Some(HAZE);
        scene.set_skybox(Some(SkyBoxKind::built_in_skybox().clone()));

        // A directional light shines down its own -y; tipped over by the sun's angle from
        // straight up, then turned to its bearing.
        self.sun = DirectionalLightBuilder::new(
            BaseLightBuilder::new(
                BaseBuilder::new().with_name("Sun").with_local_transform(
                    TransformBuilder::new()
                        .with_local_rotation(
                            UnitQuaternion::from_axis_angle(&Vector3::y_axis(), SUN_BEARING.to_radians())
                                * UnitQuaternion::from_axis_angle(
                                    &Vector3::x_axis(),
                                    (90.0 - SUN_ELEVATION).to_radians(),
                                ),
                        )
                        .build(),
                ),
            )
            .with_color(SUN),
        )
        .with_csm_options({
            let mut options = CsmOptions::default();
            options.split_options = FrustumSplitOptions::Absolute {
                far_planes: SHADOW_CASCADES,
            };
            options
        })
        .build(&mut scene.graph);

        self.day = Day::from_env();
        if self.day.is_some() {
            // The built-in sky is a picture of day: the sky is drawn instead (see `sky.rs`).
            scene.set_skybox(None);
        }

        // The land, its ground bare earth until the loam has loaded, and its water.
        let started = std::time::Instant::now();
        let terrain = Terrain::new(seed());
        let mut bare = Material::standard();
        bare.set_property("diffuseColor", GROUND);
        let bare = MaterialResource::new_embedded(bare);
        self.ground = terrain.build_ground(&mut scene.graph, &bare);
        let rock = crate::cliff::material(seed(), &terrain);
        let (cliff, cliff_top) = crate::cliff::build(&mut scene.graph, &terrain, &rock, &bare);
        self.cliff = cliff;
        // (The cliff's top is ground, for the loam to cover.)
        self.ground.extend(cliff_top);
        // What clings to the cliff and grows under the river, as plant_life's Fern Falls.
        crate::cliff::vines(&mut scene.graph, &terrain, seed());
        crate::river_plants::build(&mut scene.graph, &terrain, seed());
        build_walls(&mut scene.graph);
        self.water = Water::build(&mut scene, &terrain);
        self.falls = crate::falls::Falls::build(&mut scene, &terrain, seed());
        let stones = crate::bed::lay_gravel(&mut scene, &self.water.surfaces, &terrain, seed());
        Log::info(format!("Gravel: {stones} stones embedded in the channels' beds"));
        Log::info(format!(
            "Shaped the land: Fern Falls' plateau ({:.1} m high) and its cliff {:.1} m north of the start, Fern River \
             below it, and {} streams, in {:.2} s",
            crate::terrain::PLATEAU_TOP,
            crate::terrain::cliff_z(0.0),
            terrain.channels.len() - 1,
            started.elapsed().as_secs_f32()
        ));
        // WILDERNESS_SPAWN=<x>,<z> starts the player there, in meters, rather than in the
        // clearing in the middle: a glade in the sun, say, to see shadows.
        let (x, z) = std::env::var("WILDERNESS_SPAWN")
            .ok()
            .and_then(|at| {
                let (x, z) = at.split_once(',')?;
                Some((x.trim().parse().ok()?, z.trim().parse().ok()?))
            })
            .unwrap_or((0.0, 0.0));
        // (Not in the cliff's rock: just behind it, on the plateau.)
        let spawn = terrain.standing_place(x, z);
        self.terrain = Some(terrain);
        self.player = Player::spawn(&mut scene.graph, spawn);
        self.underwater = crate::underwater::Underwater::build(&mut scene.graph, self.player.camera());
        self.falls.attach_bubble_overlay(&mut scene.graph, self.player.camera());
        self.flashlight = Flashlight::build(&mut scene.graph, self.player.camera());
        if self.day.is_some() {
            self.sky = Sky::build(&mut scene, self.player.camera());
        }
        self.weather = Some(Weather::build(&mut scene, self.player.camera(), crate::weather::Kind::from_env()));
        // Nothing falls inside the cabin.
        if let (Some(weather), Some(cabin)) = (&self.weather, self.terrain.as_ref().and_then(|t| t.cabin)) {
            weather.shelter_under(cabin.shelter());
        }
        // WILDERNESS_VIEW=<yaw>,<pitch> starts the view turned so, in degrees (pitch down), for
        // screenshots taken the same way each time.
        if let Some((yaw, pitch)) = std::env::var("WILDERNESS_VIEW").ok().and_then(|view| {
            let (yaw, pitch) = view.split_once(',')?;
            Some((yaw.trim().parse::<f32>().ok()?, pitch.trim().parse::<f32>().ok()?))
        }) {
            self.player.set_view(yaw.to_radians(), pitch.to_radians());
        }
        if let Some(terrain) = &self.terrain {
            self.sounds = crate::sound::Sounds::build(&mut scene, &ctx.resource_manager, terrain, self.player.camera(), seed());
        }
        self.scene = ctx.scenes.add(scene);

        self.models = model_paths()
            .map(|path| ctx.resource_manager.request::<Model>(path))
            .collect();
        self.cabin = Some(ctx.resource_manager.request::<Model>(crate::cabin::PATH));
        self.cabin_lantern = Some(ctx.resource_manager.request::<Model>(crate::cabin::LANTERN));
        self.bee_nest = Some(ctx.resource_manager.request::<Model>(crate::bee_nest::PATH));
        self.lods = lod_paths()
            .map(|paths| paths.iter().map(|path| ctx.resource_manager.request::<Model>(path.as_str())).collect())
            .collect();
        // The grass's cards, which the engine's grass waits for as they load.
        if let (Some(grass), true) = (&self.grass, crate::grass_grows()) {
            grass.set_cards(crate::grass::cards(&ctx.resource_manager));
        }
        self.lantern = Some(Lantern::load(&ctx.resource_manager));
    }

    fn build_status(&mut self, ctx: &mut PluginContext) {
        // The engine starts with no user interface; this one becomes the first, and the engine
        // keeps it the size of the window.
        ctx.user_interfaces.add(UserInterface::new(Vector2::new(1280.0, 720.0)));
        let ui = ctx.user_interfaces.first_mut();
        self.status = TextBuilder::new(
            WidgetBuilder::new()
                .with_margin(Thickness::uniform(12.0))
                .with_horizontal_alignment(HorizontalAlignment::Center)
                .with_vertical_alignment(VerticalAlignment::Top)
                .with_foreground(Brush::Solid(Color::WHITE).into()),
        )
        .with_font_size(18.0.into())
        .with_text("The forest is growing...")
        .build(&mut ui.build_ctx());
        self.crosshair = TextBuilder::new(
            WidgetBuilder::new()
                .with_horizontal_alignment(HorizontalAlignment::Center)
                .with_vertical_alignment(VerticalAlignment::Center)
                .with_foreground(Brush::Solid(Color::from_rgba(255, 255, 255, 170)).into()),
        )
        .with_font_size(20.0.into())
        .with_text("+")
        .build(&mut ui.build_ctx());
        self.prompt = TextBuilder::new(
            WidgetBuilder::new()
                .with_margin(Thickness { left: 0.0, top: 90.0, right: 0.0, bottom: 0.0 })
                .with_horizontal_alignment(HorizontalAlignment::Center)
                .with_vertical_alignment(VerticalAlignment::Center)
                .with_foreground(Brush::Solid(Color::WHITE).into()),
        )
        .with_font_size(18.0.into())
        .with_text("")
        .build(&mut ui.build_ctx());
        self.gauge = WindGauge::build(ui);
        self.console = fyrox::console::Console::new();
        self.console.register(
            fyrox::console::ConsoleCommand::new("togglenoclip", "fly through everything, gravity off; again to walk")
                .with_alias("tnc"),
        );
        self.noclip_tag = TextBuilder::new(
            WidgetBuilder::new()
                .with_margin(Thickness::uniform(12.0))
                .with_visibility(false)
                .with_horizontal_alignment(HorizontalAlignment::Right)
                .with_vertical_alignment(VerticalAlignment::Top)
                .with_foreground(Brush::Solid(Color::from_rgba(214, 160, 72, 230)).into()),
        )
        .with_font_size(18.0.into())
        .with_text("No clip")
        .build(&mut ui.build_ctx());
        self.console.build(ui);
    }

    /// Switches the flashlight on or off (`flashlight`), or takes out or puts away the lantern:
    /// the player holds one or the other, so taking out one puts the other away.
    fn light_the_way(&mut self, graph: &mut Graph, flashlight: bool) {
        let lantern_held = self.lantern.as_ref().is_some_and(Lantern::held);
        let (flashlight_on, lantern_on) = if flashlight {
            (!self.flashlight.on(graph), false)
        } else {
            (false, !lantern_held)
        };
        self.flashlight.set_on(graph, flashlight_on);
        if let Some(lantern) = &mut self.lantern {
            if lantern.held() != lantern_on {
                lantern.set_held(graph, lantern_on);
            }
        }
    }

    /// The light now, under the weather: none while the clock is stopped.
    fn lighting(&self) -> Option<crate::day::Lighting> {
        let mut lit = self.day.as_ref()?.lighting();
        self.weather_now().overcast().apply(&mut lit);
        Some(lit)
    }

    fn weather_now(&self) -> crate::weather::Kind {
        self.weather.as_ref().map_or_else(crate::weather::Kind::default, Weather::kind)
    }

    /// Moves the sun on, and lights the scene for the time of day, while days go by; and under the
    /// weather.
    fn pass_time(&mut self, ctx: &mut PluginContext) {
        let overcast = self.weather_now().overcast();
        if let Some(fog) = &mut ctx.scenes[self.scene].rendering_options.fog {
            overcast.haze(fog, &HAZE);
        }
        let Some(day) = &mut self.day else {
            // The afternoon staying: its light as it was built, under the weather.
            let scene = &mut ctx.scenes[self.scene];
            scene.rendering_options.ambient_lighting_color = crate::weather::tinted(AMBIENT, [overcast.ambient; 3]);
            let light = scene.graph[self.sun].base_light_mut();
            light.set_color(crate::weather::tinted(SUN, overcast.sun_tint));
            light.set_intensity(overcast.sun * crate::day::SUN_POWER);
            return;
        };
        day.advance(ctx.dt);
        let Some(lit) = self.lighting() else {
            return;
        };
        let scene = &mut ctx.scenes[self.scene];
        scene.rendering_options.ambient_lighting_color = lit.ambient;
        scene.rendering_options.clear_color = Some(lit.sky);
        self.sky.update(&lit, ctx.dt);
        if let Some(fog) = &mut scene.rendering_options.fog {
            fog.color = lit.haze;
        }
        let sun = &mut scene.graph[self.sun];
        sun.local_transform_mut().set_rotation(lit.rotation);
        let light = sun.base_light_mut();
        light.set_color(lit.color);
        light.set_intensity(lit.strength);
        if self.planted {
            let weather = self.weather.as_ref().map_or_else(String::new, |w| format!("  ·  {}", w.text()));
            let status = format!("{HELP}\n{}{weather}  ·  [ ] an hour  ·  , . a day  ·  - = a week  ·  P pause", self.day.as_ref().unwrap().clock());
            if status != self.shown_status {
                self.set_status(ctx, &status);
                self.shown_status = status;
            }
        }
    }

    fn set_status(&self, ctx: &mut PluginContext, text: &str) {
        ctx.user_interfaces
            .first_mut()
            .send(self.status, TextMessage::Text(text.to_owned()));
    }

    /// Plants the forest once every model has loaded or failed to. Whether it has been planted.
    fn plant_when_loaded(&mut self, ctx: &mut PluginContext) -> bool {
        if self.planted {
            return true;
        }
        if self.models.iter().chain(self.lods.iter().flatten()).chain(&self.cabin).chain(&self.cabin_lantern).chain(&self.bee_nest).any(|model| model.is_loading()) {
            return false;
        }
        let seed = seed();
        let Some(terrain) = &self.terrain else {
            return false;
        };
        for (path, model) in model_paths().zip(&self.models) {
            if !model.is_ok() {
                Log::err(format!("Could not load {path}; it is left out"));
            }
        }
        let started = std::time::Instant::now();
        let wind = wind_blows();
        let double_sided: Vec<Vec<bool>> = model_paths().map(models::double_sided).collect();
        let mut trees = forest::lay_out(seed, terrain);
        trees.retain(|tree| self.models[tree.species].is_ok());
        let scene = &mut ctx.scenes[self.scene];
        match (&terrain.cabin, &self.cabin) {
            (Some(cabin), Some(model)) if model.is_ok() => {
                let root = cabin.build(scene, model);
                self.cabin_door = cabin.hang_door(&mut scene.graph, root);
                if self.cabin_door.is_none() {
                    Log::warn(format!("{} has no door to swing", crate::cabin::PATH));
                }
                match &self.cabin_lantern {
                    Some(lantern) if lantern.is_ok() => {
                        cabin.hang_lantern(scene, lantern);
                    }
                    _ => Log::err(format!("Could not load {}; the cabin has no lantern", crate::cabin::LANTERN)),
                }
                Log::info(format!(
                    "The woodland cabin stands at ({:.0}, {:.0}), {:.0} m from the start",
                    cabin.at.x,
                    cabin.at.y,
                    cabin.at.norm()
                ));
            }
            (Some(_), _) => Log::err(format!("Could not load {}; the cabin's clearing stands empty", crate::cabin::PATH)),
            (None, _) => Log::warn("The land has no place for the woodland cabin"),
        }
        let (forest_node, stands) = forest::plant(
            scene,
            &self.models[..SPECIES.len()],
            &double_sided[..SPECIES.len()],
            &trees,
            &mut self.prepared,
            wind,
            seed,
        );
        self.trees = stands;
        self.forest = forest_node;
        self.laid_out = trees.clone();
        match (&self.bee_nest, crate::bee_nest::place(&trees, &self.models[..SPECIES.len()])) {
            (Some(model), Some(hanging)) if model.is_ok() => {
                hanging.hang(scene, model);
                Log::info(format!(
                    "A wild bee nest hangs at ({:.1}, {:.1}, {:.1}), {:.0} m from the start",
                    hanging.at.x,
                    hanging.at.y,
                    hanging.at.z,
                    hanging.at.xz().norm()
                ));
            }
            (Some(model), _) if !model.is_ok() => Log::err(format!("Could not load {}; no bees", crate::bee_nest::PATH)),
            _ => Log::warn("No oak or beech near the start has a limb for the bee nest"),
        }
        self.tree_heights = self.models[..SPECIES.len()].iter().map(model_height).collect();
        Log::info(format!("Trees' heights at full size: {:.1?} m", self.tree_heights));
        // At level 0 the full model's, then each distance model's that loaded, without a gap.
        self.tree_sides = lod_paths()
            .zip(&self.lods)
            .zip(&double_sided)
            .take(SPECIES.len())
            .map(|((paths, lods), full)| {
                std::iter::once(full.clone())
                    .chain(paths.iter().zip(lods).take_while(|(_, m)| m.is_ok()).map(|(p, _)| models::double_sided(p)))
                    .collect()
            })
            .collect();
        self.tree_random = crate::random::Random::for_place(seed, 0x7ee, 0x6);
        for (paths, lods) in lod_paths().zip(&self.lods) {
            for (path, lod) in paths.iter().zip(lods) {
                if !lod.is_ok() {
                    Log::warn(format!("Could not load {path}; the renderer draws that plant whole, far off too"));
                }
            }
        }

        // The floor, where its models loaded; one that did not is left bare.
        let floor_models = &self.models[SPECIES.len()..SPECIES.len() + floor::kinds().count()];
        let mut floor = Floor::lay_out(
            seed,
            terrain,
            &trees,
            floor_models.to_vec(),
            double_sided[SPECIES.len()..SPECIES.len() + floor::kinds().count()].to_vec(),
            wind,
        );
        floor.retain_loaded();
        floor.set_lods(
            lod_paths()
                .zip(&self.lods)
                .skip(SPECIES.len())
                .map(|(paths, lods)| {
                    // Only the levels that loaded, from the first down, without a gap.
                    paths.iter().zip(lods).take_while(|(_, m)| m.is_ok()).map(|(p, m)| (m.clone(), models::double_sided(p))).collect()
                })
                .collect(),
        );
        // WILDERNESS_FLOOR=0 leaves the forest floor bare, to tell what it costs.
        if std::env::var("WILDERNESS_FLOOR").as_deref() == Ok("0") {
            floor.retain(|_| false);
        }
        floor.build_rocks(&mut scene.graph);
        if let (Some(grass), true) = (&self.grass, crate::grass_grows()) {
            grass.set_map(crate::grass::map(seed, terrain, &trees));
        }
        let standing = self.water.set_standing(&floor.rock_bounds());
        Log::info(format!("Water: ripples round {standing} rocks standing in it"));
        let wind_now = Wind::new(seed);
        let detailed = self.yoctite_drawing();
        let player = self.player.feet(&scene.graph);
        floor.update(scene, &mut self.prepared, player, &wind_now, 0.0, true, detailed);
        if let Some(loam) = self.models.last().filter(|m| m.is_ok()) {
            if let (Some(loam), Some(weather)) = (lay_loam(scene, loam, &self.ground), &mut self.weather) {
                weather.set_loam(loam);
            }
        }
        Log::info(format!(
            "Planted {} trees and {} plants and rocks from seed {seed} in {:.1} s; wind {}",
            trees.len(),
            floor.len(),
            started.elapsed().as_secs_f32(),
            if wind { "on" } else { "off" },
        ));
        self.floor = Some(floor);
        self.wind = Some(wind_now);
        // The plants as they look on the day the forest starts: every material at once.
        let started = std::time::Instant::now();
        let all = every_model(&self.models, &self.lods, usize::MAX);
        let models: Vec<(&str, &ModelResource)> = all.iter().map(|(path, model)| (path.as_str(), model)).collect();
        let mut seasons = Seasons::new(&models);
        let drawn = seasons.update(&mut ctx.scenes[self.scene].graph, self.day_of_year(), true);
        Log::info(format!(
            "Seasons: {drawn} materials drawn for {}, {} flowers out of season taken out, in {:.2} s",
            crate::day::date_text(self.date()),
            seasons.despawned(),
            started.elapsed().as_secs_f32()
        ));
        self.seasons = Some(seasons);
        let mut litter = Litter::lay_out(seed, terrain, &trees);
        litter.update(&mut ctx.scenes[self.scene].graph, self.day_of_year());
        Log::info(format!("Litter: {} fallen leaves round the broad-leaved trees", litter.lying()));
        self.litter = Some(litter);
        self.planted = true;
        self.set_status(ctx, HELP);
        true
    }

    /// Whether Yoctite is drawing the scene, every mesh at the detail it needs: if not, the
    /// trees and plants are swapped for their distance models far off (see `lod.rs`).
    fn yoctite_drawing(&self) -> bool {
        self.yoctite.as_ref().is_none_or(fyrox_gfx::Status::is_on)
    }

    /// The date: the calendar's, or with the clock stopped, the date the forest starts on.
    fn date(&self) -> fyrox::core::calendar::CalendarDate {
        self.day.as_ref().map_or_else(crate::day::start_date, Day::date)
    }

    /// The day of the year, with the time of day as a fraction (midday, the clock stopped).
    fn day_of_year(&self) -> f32 {
        self.day.as_ref().map_or_else(|| self.date().day_of_year() as f32 + 0.5, Day::day_of_year)
    }

    /// Carries out a command typed into the console.
    fn run_command(&mut self, ctx: &mut PluginContext, invocation: &fyrox::console::Invocation) {
        let answer = match invocation.command.as_str() {
            "togglenoclip" => {
                let graph = &mut ctx.scenes[self.scene].graph;
                let on = !self.player.noclip();
                self.player.set_noclip(graph, on);
                if on {
                    "No clip on: WASD fly, Space up, Ctrl down, Shift faster".to_owned()
                } else {
                    "No clip off".to_owned()
                }
            }
            other => format!("'{other}' does nothing here"),
        };
        let ui = ctx.user_interfaces.first_mut();
        ui.send(self.noclip_tag, WidgetMessage::Visibility(self.player.noclip()));
        self.console.print(ui, answer);
    }

    fn set_mouse_captured(&mut self, ctx: &mut PluginContext, captured: bool) {
        let GraphicsContext::Initialized(graphics_context) = &*ctx.graphics_context else {
            return;
        };
        let window = &graphics_context.window;
        if captured {
            // Not every platform can lock the cursor in place; confining it will do.
            if window.set_cursor_grab(CursorGrabMode::Locked).is_err()
                && window.set_cursor_grab(CursorGrabMode::Confined).is_err()
            {
                return;
            }
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
        }
        window.set_cursor_visible(!captured);
        self.mouse_captured = captured;
    }
}

/// Every model the game loads: the trees, the floor's plants and rocks, and the loam.
fn model_paths() -> impl Iterator<Item = &'static str> {
    SPECIES
        .iter()
        .map(|s| s.path)
        .chain(floor::kinds().map(|k| k.path))
        .chain(std::iter::once(LOAM))
}

/// The distance models' files of each of [`model_paths`] but the loam's, from the first down:
/// those plant_life's `plant_lods.py` made (see `lod.rs`). None for a model without.
fn lod_paths() -> impl Iterator<Item = Vec<String>> {
    model_paths().take(SPECIES.len() + floor::kinds().count()).map(|path| {
        (1..crate::lod::LEVELS)
            .map(|level| crate::lod::path_at(path, level))
            .take_while(|lod| std::path::Path::new(lod).exists())
            .collect()
    })
}

/// The first `count` of `models` (as [`model_paths`]) with their files, then their distance
/// models (`lods`, as [`lod_paths`]) with theirs.
fn every_model(models: &[ModelResource], lods: &[Vec<ModelResource>], count: usize) -> Vec<(String, ModelResource)> {
    model_paths()
        .map(String::from)
        .zip(models.iter().cloned())
        .take(count)
        .chain(lod_paths().zip(lods).take(count).flat_map(|(paths, lods)| paths.into_iter().zip(lods.iter().cloned())))
        .collect()
}

/// How tall a model stands, in meters: from its lowest vertex to its highest. (Read from the
/// vertices: a mesh's bounds in a model's own scene are not worked out until it is in a scene.)
fn model_height(model: &ModelResource) -> f32 {
    use fyrox::scene::mesh::buffer::{VertexAttributeUsage, VertexReadTrait};
    if !model.is_ok() {
        return 0.0;
    }
    let model = model.data_ref();
    let graph = &model.get_scene().graph;
    let (low, high) = graph
        .linear_iter()
        .filter_map(|node| node.cast::<Mesh>())
        .flat_map(|mesh| mesh.surfaces().iter())
        .flat_map(|surface| {
            let data = surface.data();
            let data = data.data_ref();
            data.vertex_buffer
                .iter()
                .filter_map(|v| v.read_3_f32(VertexAttributeUsage::Position).ok())
                .map(|p| p.y)
                .collect::<Vec<_>>()
        })
        .fold((f32::MAX, f32::MIN), |(low, high), y| (low.min(y), high.max(y)));
    (high - low).max(0.0)
}

/// Where WILDERNESS_EYE=<x>,<y>,<z> holds the eye, if it is set.
fn held_eye() -> Option<Vector3<f32>> {
    let eye = std::env::var("WILDERNESS_EYE").ok()?;
    let mut parts = eye.split(',').map(|p| p.trim().parse::<f32>().ok());
    Some(Vector3::new(parts.next()??, parts.next()??, parts.next()??))
}

/// Whether the plants sway: unless WILDERNESS_WIND=0.
fn wind_blows() -> bool {
    std::env::var("WILDERNESS_WIND").as_deref() != Ok("0")
}

/// Lays the loam over the `ground`'s squares: the material of its one-meter tile, whose texture
/// the squares repeat a meter apart.
fn lay_loam(scene: &mut Scene, loam: &ModelResource, ground: &[Handle<Node>]) -> Option<MaterialResource> {
    let root = loam.instantiate(scene);
    let graph = &mut scene.graph;
    let material = graph
        .traverse_handle_iter(root)
        .find_map(|handle| graph[handle].cast::<Mesh>()?.surfaces().first().map(|s| s.material().deep_copy()));
    graph.remove_node(root);
    let Some(material) = material else {
        Log::warn(format!("{LOAM} has no surface; the ground stays bare"));
        return None;
    };
    material.data_ref().set_property("texCoordScale", Vector2::new(1.0, 1.0));
    for &square in ground {
        if let Some(mesh) = graph[square].cast_mut::<Mesh>() {
            for surface in mesh.surfaces_mut() {
                surface.set_material(material.clone());
            }
        }
    }
    Some(material)
}

/// Which forest grows: WILDERNESS_SEED, or [`SEED`].
fn seed() -> u64 {
    std::env::var("WILDERNESS_SEED")
        .ok()
        .and_then(|seed| seed.parse().ok())
        .unwrap_or(SEED)
}

/// Invisible walls round the ground's edge, which keep the player in.
fn build_walls(graph: &mut Graph) {
    let half = crate::terrain::half_size();
    let wall_height = 20.0;
    let mut body = BaseBuilder::new().with_name("Walls");
    let pieces = [
        (Vector3::new(0.0, 0.0, half), Vector3::new(half, wall_height, 0.5)),
        (Vector3::new(0.0, 0.0, -half), Vector3::new(half, wall_height, 0.5)),
        (Vector3::new(half, 0.0, 0.0), Vector3::new(0.5, wall_height, half)),
        (Vector3::new(-half, 0.0, 0.0), Vector3::new(0.5, wall_height, half)),
    ];
    for (position, extents) in pieces {
        let collider = ColliderBuilder::new(
            BaseBuilder::new()
                .with_local_transform(TransformBuilder::new().with_local_position(position).build()),
        )
        .with_shape(ColliderShape::cuboid(extents.x, extents.y, extents.z))
        .build(graph);
        body = body.with_child(collider);
    }
    RigidBodyBuilder::new(body)
        .with_body_type(RigidBodyType::Static)
        .build(graph);
}

/// With WILDERNESS_STATS=1 or WILDERNESS_BENCH=1, logs what the renderer did, once a second.
fn log_stats(ctx: &PluginContext) {
    if !crate::stats() {
        return;
    }
    // The longest wait between two updates this second: a pause shows here, where the average
    // hides it.
    thread_local! {
        static LONGEST: std::cell::Cell<(Option<std::time::Instant>, f32)> = const { std::cell::Cell::new((None, 0.0)) };
    }
    let now = std::time::Instant::now();
    let longest = LONGEST.with(|cell| {
        let (last, longest) = cell.get();
        let longest = last.map_or(longest, |last| longest.max((now - last).as_secs_f32()));
        cell.set((Some(now), longest));
        longest
    });
    if (ctx.elapsed_time - ctx.dt).floor() == ctx.elapsed_time.floor() {
        return;
    }
    LONGEST.with(|cell| cell.set((Some(now), 0.0)));
    if let GraphicsContext::Initialized(graphics_context) = &*ctx.graphics_context {
        let stats = graphics_context.renderer.get_statistics();
        Log::info(format!(
            "Stats: {} FPS, frame {:.2} ms, longest {:.1} ms, {} draw calls, {} triangles",
            stats.frames_per_second,
            stats.pure_frame_time * 1000.0,
            longest * 1000.0,
            stats.geometry.draw_calls,
            stats.geometry.triangles_rendered,
        ));
        // Where the GPU's time went, section by section, averaged over the second.
        let timings = graphics_context.renderer.gpu_timings();
        if !timings.is_empty() {
            let total: f32 = timings.iter().map(|(_, ms)| ms).sum();
            let sections: Vec<String> = timings.iter().map(|(label, ms)| format!("{label} {ms:.2}")).collect();
            Log::info(format!("GPU: {total:.2} ms - {}", sections.join(", ")));
        }
    }
}

impl Plugin for Wilderness {
    fn init(&mut self, _scene_path: Option<&str>, mut ctx: PluginContext) -> GameResult {
        self.focused = true;
        self.build_scene(&mut ctx);
        self.build_status(&mut ctx);
        Ok(())
    }

    fn update(&mut self, ctx: &mut PluginContext) -> GameResult {
        // The console open, the world stands still: the scene paused (physics, sounds,
        // particles), and the clock, weather, wind and water left where they were. Only the
        // console's caret goes on blinking.
        let paused = self.console.is_open();
        if let Ok(scene) = ctx.scenes.try_get_mut(self.scene) {
            scene.set_paused(paused);
        }
        if paused {
            self.console.update(ctx.user_interfaces.first_mut(), ctx.dt);
            return Ok(());
        }
        self.pass_time(ctx);
        if !self.plant_when_loaded(ctx) {
            return Ok(());
        }
        // The plants following the calendar: a material a frame, when a day has gone by.
        let day = self.day_of_year();
        if let Some(seasons) = &mut self.seasons {
            seasons.update(&mut ctx.scenes[self.scene].graph, day, false);
        }
        if let Some(litter) = &mut self.litter {
            litter.update(&mut ctx.scenes[self.scene].graph, day);
        }
        let scene = &mut ctx.scenes[self.scene];
        let water = self.terrain.as_ref().and_then(|terrain| {
            let feet = self.player.feet(&scene.graph);
            terrain.water_at(feet.x, feet.z)
        });
        self.player.update(&mut scene.graph, water, ctx.dt);
        // WILDERNESS_EYE=<x>,<y>,<z> holds the eye there, in the air too, for screenshots taken
        // from where plant_life's cameras stand.
        if let Some(eye) = held_eye() {
            self.player.hold_eye(&mut scene.graph, eye);
        }
        // Fallen through the ground, or off the world's edge: caught, and put back on the ground
        // at the nearest place within it - else they would fall forever.
        if let Some(terrain) = &self.terrain {
            let feet = self.player.feet_now(&scene.graph);
            let edge = crate::terrain::half_size() - 1.0;
            let (x, z) = (feet.x.clamp(-edge, edge), feet.z.clamp(-edge, edge));
            let ground = terrain.height(x, z);
            let off_edge = (x - feet.x).abs() > 0.5 || (z - feet.z).abs() > 0.5;
            if feet.y < ground - FALLEN_THROUGH || off_edge {
                Log::warn(format!("The player fell out of the world at {:.1}, {:.1}, {:.1}: put back on the ground", feet.x, feet.y, feet.z));
                self.player.place(&mut scene.graph, Vector3::new(x, ground + 0.05, z));
            }
        }
        // The sun's direction, even at night (the light is the moon's then).
        let toward_sun = match &self.day {
            Some(day) => day.lighting().toward_sun,
            None => scene.graph[self.sun].up_vector().try_normalize(f32::EPSILON).unwrap_or_else(Vector3::y),
        };
        // The light's path over the day, for its shadows baked: every half hour of today's, or
        // where it stands with the clock stopped.
        if let Some(path) = &self.sun_path {
            let day = self.day.as_ref().map_or(-1, |day| day.day_of_year().floor() as i32);
            if self.sun_path_day != Some(day) {
                self.sun_path_day = Some(day);
                path.set(match &self.day {
                    Some(_) => crate::day::light_path(day as f32, SUN_PATH_STEP),
                    None => vec![[toward_sun.x, toward_sun.y, toward_sun.z]],
                });
            }
        }
        // Ripples round the player wading, as round the rocks: the capsule's bounds.
        let feet = self.player.feet(&scene.graph);
        let wading = (feet - Vector3::new(0.3, 0.0, 0.3), feet + Vector3::new(0.3, 1.8, 0.3));
        let eye = scene.graph[self.player.camera()].global_position();
        let lit = self.lighting();
        let lights = crate::water::Lights {
            toward_sun,
            sky: lit.as_ref().map(|lit| (lit.zenith, lit.haze)),
            toward_moon: lit.as_ref().map_or(-toward_sun, |lit| lit.toward_moon),
            night: lit.as_ref().map_or(0.0, |lit| lit.stars),
            star_turn: lit.as_ref().map_or(0.0, |lit| lit.star_turn),
            lamps: crate::water::lamps_near(&scene.graph, eye, &mut self.lamp_nodes),
            rain: if self.weather_now() == crate::weather::Kind::Rain { 1.0 } else { 0.0 },
        };
        self.water.update(scene, &lights, eye, wading, ctx.dt);
        // Fern River's ripples in the wind (none, when it is stilled).
        self.water.blow(self.wind.as_ref().filter(|_| wind_blows()), eye, ctx.dt);
        // Under the water, if the eye has gone under.
        if let Some(terrain) = &self.terrain {
            let level = terrain.water_at(eye.x, eye.z).map(|(level, _)| level);
            let submerged = level.is_some_and(|level| eye.y < level);
            self.falls.set_bubbles_visible(&mut scene.graph, eye, submerged);
            if let Some(weather) = &mut self.weather {
                weather.set_submerged(&mut scene.graph, submerged);
            }
            let camera = &scene.graph[self.player.camera()];
            let view = [camera.look_vector(), -camera.side_vector(), camera.up_vector()].map(|v| v.try_normalize(f32::EPSILON).unwrap_or_else(Vector3::y));
            let light = match &lit {
                Some(lit) => crate::underwater::Light {
                    toward: if lit.elevation > 0.0 { lit.toward_sun } else { lit.toward_moon },
                    sun: lit.color,
                    strength: lit.strength,
                    ambient: lit.ambient,
                    sky: lit.zenith,
                },
                None => crate::underwater::Light { toward: toward_sun, sun: SUN, strength: 1.0, ambient: AMBIENT, sky: HAZE.color },
            };
            self.underwater.update(&mut scene.graph, level, eye, view, crate::player::FOV, &light, ctx.dt);
        }
        // The snow building up as it snows, and melting after; its places laid out the first time
        // it snows.
        if let (Some(weather), Some(terrain)) = (&mut self.weather, &self.terrain) {
            if !weather.has_snow() && weather.kind() == crate::weather::Kind::Snow {
                let all = every_model(&self.models, &self.lods, SPECIES.len());
                let trees: Vec<(&str, &ModelResource)> = all.iter().map(|(path, model)| (path.as_str(), model)).collect();
                weather.set_snow(&mut scene.graph, crate::snow::Snow::lay_out(terrain, &trees));
            }
            let hours = self.day.as_ref().map(|day| {
                let gone = day.hours_gone();
                let passed = gone - self.hours_seen;
                self.hours_seen = gone;
                passed as f32
            });
            weather.pass(&mut scene.graph, hours);
            // What the snow covers whole is not drawn: the plants and rocks on the floor, and the
            // clumps of grass (told how deep it lies each hour of it).
            if let Some(snow) = weather.snow() {
                if let Some(floor) = &mut self.floor {
                    floor.bury(&mut scene.graph, snow.hours(), |x, z| snow.depth_at(terrain, x, z));
                }
                let whole_hours = snow.hours().ceil();
                if let (Some(grass), true) = (&self.grass, self.grass_snow != Some(whole_hours)) {
                    self.grass_snow = Some(whole_hours);
                    grass.set_snow((whole_hours > 0.0).then(|| crate::grass::snow_depths(snow, terrain)));
                }
            }
        }
        // The rain or snow, blown by the wind where the player stands, lit by the sky.
        if let Some(weather) = &mut self.weather {
            let push = self.wind.as_ref().map_or(Vector2::zeros(), |wind| wind.at(eye.x, eye.z));
            let sky = lit.as_ref().map_or_else(|| crate::weather::greyed(HAZE.color, weather.kind().overcast().grey), |lit| lit.haze);
            if let Some(terrain) = &self.terrain {
                weather.see_water(eye, |x, z| terrain.water_at(x, z).map(|(level, _)| level));
            }
            weather.update(push, sky, ctx.dt);
            self.falls.update(sky, ctx.dt);
            self.water.set_mist(self.falls.time(), sky);
        }
        if let Some(terrain) = &self.terrain {
            let velocity = self.player.velocity(&scene.graph);
            // (No footsteps flying with no clip.)
            let grounded = self.player.grounded(&scene.graph) && !self.player.noclip();
            let wind = self.wind.as_ref().map_or(0.0, |wind| wind.strength());
            self.sounds.update(scene, terrain, feet, velocity, grounded, wind, ctx.dt);
        }
        self.flashlight.update(&mut scene.graph, self.player.yaw_pitch(), ctx.dt);
        if let Some(lantern) = &mut self.lantern {
            lantern.update(scene, self.player.camera(), self.player.yaw_pitch(), ctx.dt);
        }
        // The door's controls, while the crosshair is on it within reach or the player holds it.
        let prompt = match &self.cabin_door {
            Some(door) if door.held() => DOOR_HELD_PROMPT,
            Some(door) if self.mouse_captured => {
                let eye = scene.graph[self.player.camera()].global_position();
                let look = self.player.view_axes(&scene.graph).0.normalize();
                if door.in_sight(&scene.graph, eye, look, self.player.collider()) { DOOR_PROMPT } else { "" }
            }
            _ => "",
        };
        if prompt != self.prompting {
            self.prompting = prompt;
            ctx.user_interfaces.first_mut().send(self.prompt, TextMessage::Text(prompt.to_owned()));
        }
        let started = std::time::Instant::now();
        let detailed = self.yoctite_drawing();
        if let Some(wind) = &mut self.wind {
            wind.update(ctx.dt);
            if let Some(door) = &mut self.cabin_door {
                let at = door.at();
                let player = (self.player.feet(&scene.graph), crate::player::RADIUS);
                // WILDERNESS_WIND=0 stills it as it stills the plants.
                let push = if wind_blows() { wind.at(at.x, at.z).norm() } else { 0.0 };
                door.update(&mut scene.graph, push, Some(player), ctx.dt);
            }
            // The grass, bent by the wind where the player stands: its gusts run over the field
            // in the shader.
            if let Some(grass) = &self.grass {
                let at = self.player.feet(&scene.graph);
                let push = wind.at(at.x, at.z);
                grass.set_wind([push.x, push.y], push.norm() / 1.5, 1.6);
            }
            // Far off, a tree's sway is too small to see: faded out, and then left still, which
            // costs nothing to draw.
            let player = self.player.feet(&scene.graph).xz();
            // Without Yoctite, each tree at the level of detail it needs from the player: a few
            // swapped a frame at most.
            let mut swaps = 0;
            for (index, stand) in self.trees.iter_mut().enumerate() {
                let tree = &self.laid_out[index];
                let distance = (tree.position.xz() - player).norm();
                let lods = &self.lods[tree.species];
                let usable = self.tree_sides[tree.species].len() - 1;
                let level = if detailed {
                    0
                } else {
                    crate::lod::level(stand.level, self.tree_heights[tree.species] * tree.scale, distance).min(usable)
                };
                if level == stand.level || swaps >= TREE_SWAPS_PER_FRAME {
                    continue;
                }
                swaps += 1;
                let model = match level {
                    0 => &self.models[tree.species],
                    level => &lods[level - 1],
                };
                let sides = &self.tree_sides[tree.species][level];
                let (root, sway) = forest::set_out(scene, model, sides, tree, &mut self.prepared, wind_blows(), &mut self.tree_random);
                scene.graph.remove_node(stand.root);
                scene.graph.link_nodes(root, self.forest);
                if let Some(seasons) = &self.seasons {
                    seasons.despawn_in(&mut scene.graph, root);
                }
                if let Some(weather) = &self.weather {
                    weather.dress_in(&mut scene.graph, root);
                }
                *stand = forest::Stand { root, level, sway };
            }
            for tree in self.trees.iter_mut().filter_map(|stand| stand.sway.as_mut()) {
                let distance = (tree.at() - player).norm();
                let shown = 1.0 - crate::random::smoothstep(TREES_SWAY.0, TREES_SWAY.1, distance);
                tree.update(wind, ctx.dt, &mut scene.graph, shown, crate::wind::detail_at(distance), crate::wind::every_at(distance));
            }
            if let Some(floor) = &mut self.floor {
                let player = self.player.feet(&scene.graph);
                let planted = floor.update(scene, &mut self.prepared, player, wind, ctx.dt, false, detailed);
                // Flowers out of season are not planted with them.
                if let Some(seasons) = &self.seasons {
                    for root in planted {
                        seasons.despawn_in(&mut scene.graph, root);
                    }
                }
            }
        }
        self.console.update(ctx.user_interfaces.first_mut(), ctx.dt);
        if let Some(wind) = &self.wind {
            let at = self.player.feet(&scene.graph);
            let (look, side) = self.player.view_axes(&scene.graph);
            let blowing = self.trees.iter().any(|stand| stand.sway.is_some());
            self.gauge.update(ctx.user_interfaces.first_mut(), wind, blowing, at, look, side, ctx.dt);
        }
        let scene = &mut ctx.scenes[self.scene];
        let graph = &mut scene.graph;
        if crate::stats()
            && (ctx.elapsed_time - ctx.dt).floor() != ctx.elapsed_time.floor()
        {
            Log::info(format!(
                "Player at {:?}; {} of the floor's plants and rocks in the scene; trees whole, and at plant_life's \
                 distance meshes: {:?}; wind and floor {:.2} ms{}",
                self.player.feet(graph),
                self.floor.as_ref().map_or(0, Floor::spawned),
                (0..crate::lod::LEVELS).map(|level| self.trees.iter().filter(|t| t.level == level).count()).collect::<Vec<_>>(),
                started.elapsed().as_secs_f32() * 1000.0,
                self.day.as_ref().map_or(String::new(), |day| format!(
                    "; {} sun {:.1}°",
                    day.clock(),
                    day.lighting().elevation
                )),
            ));
        }
        log_stats(ctx);
        Ok(())
    }

    fn on_os_event(&mut self, event: &Event<()>, mut ctx: PluginContext) -> GameResult {
        // Measuring, the view stays put whatever is pressed.
        if crate::benchmarking() {
            return Ok(());
        }
        // The console first: while it is open it takes every key.
        if let Event::WindowEvent { event, .. } = event {
            use fyrox::console::ConsoleInput;
            match self.console.handle_event(ctx.user_interfaces.first_mut(), event) {
                ConsoleInput::Ignored => {}
                ConsoleInput::Consumed => return Ok(()),
                ConsoleInput::Toggled(_) => {
                    // Keys held as it opened would never be let go.
                    self.player.release();
                    return Ok(());
                }
                ConsoleInput::Run(invocation) => {
                    self.run_command(&mut ctx, &invocation);
                    return Ok(());
                }
            }
        }
        match event {
            Event::DeviceEvent {
                event: fyrox::event::DeviceEvent::MouseMotion { delta },
                ..
            } => {
                if self.mouse_captured && self.focused && !self.console.is_open() {
                    // Holding the door, the mouse forward and back turns it, not the view.
                    match &mut self.cabin_door {
                        Some(door) if door.held() => {
                            door.drag(-delta.1 as f32);
                            self.player.look(delta.0 as f32, 0.0);
                        }
                        _ => self.player.look(delta.0 as f32, delta.1 as f32),
                    }
                }
            }
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::KeyboardInput {
                    event:
                        KeyEvent {
                            physical_key: PhysicalKey::Code(key),
                            state,
                            ..
                        },
                    ..
                } => {
                    let down = *state == ElementState::Pressed;
                    if *key == KeyCode::Escape && down {
                        // Freed, the mouse lets go of the door too: its release would not come.
                        if let Some(door) = &mut self.cabin_door {
                            door.release();
                        }
                        self.set_mouse_captured(&mut ctx, false);
                    } else if *key == KeyCode::KeyR && down {
                        if let Some(weather) = &mut self.weather {
                            let next = weather.kind().next();
                            weather.set(&mut ctx.scenes[self.scene].graph, next);
                        }
                    } else if matches!(key, KeyCode::KeyF | KeyCode::KeyL) && down {
                        self.light_the_way(&mut ctx.scenes[self.scene].graph, *key == KeyCode::KeyF);
                    } else if let (
                        Some(day),
                        true,
                        KeyCode::BracketLeft
                        | KeyCode::BracketRight
                        | KeyCode::Comma
                        | KeyCode::Period
                        | KeyCode::Minus
                        | KeyCode::Equal
                        | KeyCode::KeyP,
                    ) = (&mut self.day, down, key)
                    {
                        match key {
                            KeyCode::BracketLeft => _ = day.step(-1.0),
                            KeyCode::BracketRight => _ = day.step(1.0),
                            KeyCode::Comma => _ = day.step(-24.0),
                            KeyCode::Period => _ = day.step(24.0),
                            KeyCode::Minus => _ = day.step(-24.0 * 7.0),
                            KeyCode::Equal => _ = day.step(24.0 * 7.0),
                            _ => day.toggle_pause(),
                        }
                    } else {
                        self.player.key(*key, down);
                    }
                }
                WindowEvent::MouseInput {
                    state: ElementState::Pressed,
                    button: MouseButton::Left,
                    ..
                } => {
                    if !self.mouse_captured {
                        self.set_mouse_captured(&mut ctx, true);
                    } else if let Some(door) = &mut self.cabin_door {
                        let graph = &ctx.scenes[self.scene].graph;
                        let eye = graph[self.player.camera()].global_position();
                        let look = self.player.view_axes(graph).0.normalize();
                        if door.in_sight(graph, eye, look, self.player.collider()) {
                            door.grab(eye, look);
                        }
                    }
                }
                WindowEvent::MouseInput {
                    state: ElementState::Released,
                    button: MouseButton::Left,
                    ..
                } => {
                    if let Some(door) = &mut self.cabin_door {
                        door.release();
                    }
                }
                WindowEvent::Focused(focused) => {
                    self.focused = *focused;
                    if !focused {
                        self.player.release();
                        if let Some(door) = &mut self.cabin_door {
                            door.release();
                        }
                        self.set_mouse_captured(&mut ctx, false);
                    }
                }
                _ => {}
            },
            _ => {}
        }
        Ok(())
    }

    fn on_graphics_context_initialized(&mut self, ctx: PluginContext) -> GameResult {
        if let GraphicsContext::Initialized(graphics_context) = &*ctx.graphics_context {
            graphics_context.window.set_title("Wilderness");
        }
        Ok(())
    }
}
