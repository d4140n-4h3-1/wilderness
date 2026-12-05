//! The player: a capsule-shaped rigid body that walks, runs, jumps, wades and swims, with a
//! camera at eye height that the mouse turns. With no clip on (the console's `tnc`), it flies
//! instead: no gravity, through everything, the way it looks.

use fyrox::{
    core::{
        algebra::{Point3, UnitQuaternion, Vector2, Vector3},
        pool::Handle,
    },
    keyboard::KeyCode,
    scene::{
        base::BaseBuilder,
        camera::CameraBuilder,
        collider::{Collider, ColliderBuilder, ColliderShape},
        graph::{Graph, physics::RayCastOptions},
        node::Node,
        rigidbody::{RigidBody, RigidBodyBuilder},
        transform::TransformBuilder,
    },
};

/// The capsule's radius, and half the height of its straight middle, in meters: 1.8 m tall.
pub const RADIUS: f32 = 0.3;
const HALF_HEIGHT: f32 = 0.6;
/// From the body's middle to the soles of its feet.
const TO_FEET: f32 = HALF_HEIGHT + RADIUS;
/// From the body's middle up to the eyes: 1.65 m above the feet.
const TO_EYES: f32 = 0.75;
/// How fast the player walks and runs, in meters per second.
const WALK: f32 = 3.5;
const RUN: f32 = 7.0;
/// How fast the player swims, and swims hard (running), in meters a second: a steady breaststroke
/// and a crawl.
const SWIM: f32 = 1.2;
const SWIM_HARD: f32 = 2.0;
/// How deep the water has to be over the feet for the player to swim, not wade: chest deep; and
/// how shallow, swimming, before they stand again with their feet on the bottom.
const SWIM_DEPTH: f32 = 1.25;
const STAND_DEPTH: f32 = 1.05;
/// How far under the surface the feet hang, floating: the eyes 20 cm over it.
const FLOATING: f32 = TO_FEET + TO_EYES - 0.2;
/// How quickly the water brings the player to the way they swim, as a share a second: its drag.
const WATER_DRAG: f32 = 3.0;
/// How much wading slows the player, in water up to their chest: a little at the knee, half at
/// the waist.
const WADING: f32 = 0.6;
/// How fast the player leaves the ground when jumping, in meters per second.
const JUMP: f32 = 4.8;
/// How fast the player flies with no clip, and with Shift held, in meters a second.
const NOCLIP: f32 = 8.0;
const NOCLIP_FAST: f32 = 24.0;
/// How quickly the player can change direction in the air, as a share per second.
const AIR_CONTROL: f32 = 2.0;
/// Radians the view turns per mouse count.
const SENSITIVITY: f32 = 0.0025;
/// How far the view tips up or down, in radians: not quite straight.
const PITCH_LIMIT: f32 = 1.5;
/// The view's field, top to bottom, in radians.
pub const FOV: f32 = 75.0 * std::f32::consts::PI / 180.0;
/// How far the camera sees, in meters: the haze has all but hidden everything by then.
const VIEW: f32 = 400.0;

/// What the player is holding down.
#[derive(Debug, Default, Clone, Copy, PartialEq)]
struct Held {
    forward: bool,
    back: bool,
    left: bool,
    right: bool,
    run: bool,
    jump: bool,
    /// Ctrl: down, flying with no clip.
    down: bool,
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct Player {
    body: Handle<RigidBody>,
    collider: Handle<Collider>,
    camera: Handle<Node>,
    /// The view's turn about the vertical, and its tip up or down, in radians.
    yaw: f32,
    pitch: f32,
    held: Held,
    /// Whether the player is swimming.
    swimming: bool,
    /// Whether no clip is on: flying through everything, gravity off.
    noclip: bool,
}

impl Player {
    /// Puts the player into `graph`, with its feet at `feet`.
    pub fn spawn(graph: &mut Graph, feet: Vector3<f32>) -> Self {
        let camera = CameraBuilder::new(
            BaseBuilder::new().with_local_transform(
                TransformBuilder::new()
                    .with_local_position(Vector3::new(0.0, TO_EYES, 0.0))
                    .build(),
            ),
        )
        .with_fov(FOV)
        .with_z_near(0.05)
        .with_z_far(VIEW)
        // Seeing as a camera does: adapting to the light (see `grade.rs`).
        .with_exposure(crate::grade::EXPOSURE)
        .with_tone_mapping(crate::grade::TONE_MAPPING)
        .with_hdr_adaptation_speed(crate::grade::ADAPTATION)
        .build(graph)
        .to_base();

        let collider = ColliderBuilder::new(BaseBuilder::new())
            .with_shape(ColliderShape::capsule_y(HALF_HEIGHT, RADIUS))
            // No friction, so the player slides along trunks rather than sticking to them.
            .with_friction(0.0)
            .build(graph);

        let body = RigidBodyBuilder::new(
            BaseBuilder::new()
                .with_name("Player")
                .with_local_transform(
                    TransformBuilder::new()
                        .with_local_position(feet + Vector3::new(0.0, TO_FEET, 0.0))
                        .build(),
                )
                .with_child(collider)
                .with_child(camera),
        )
        .with_locked_rotations(true)
        .with_can_sleep(false)
        .build(graph);

        Self {
            body,
            collider,
            camera,
            ..Default::default()
        }
    }

    /// Where the player's feet are.
    pub fn feet(&self, graph: &Graph) -> Vector3<f32> {
        graph[self.body].global_position() - Vector3::new(0.0, TO_FEET, 0.0)
    }

    /// Where the player's feet are, by the body's own position: right from the first frame,
    /// before the world's transforms are worked out (the body has no parent).
    pub fn feet_now(&self, graph: &Graph) -> Vector3<f32> {
        **graph[self.body].local_transform().position() - Vector3::new(0.0, TO_FEET, 0.0)
    }

    /// Puts the player's feet at `feet`, standing still: to catch them where they fell through
    /// the ground, or walked off the world's edge.
    pub fn place(&mut self, graph: &mut Graph, feet: Vector3<f32>) {
        let body = &mut graph[self.body];
        body.local_transform_mut().set_position(feet + Vector3::new(0.0, TO_FEET, 0.0));
        body.set_lin_vel(Vector3::zeros());
    }

    /// Holds the eye at `eye`, wherever that is, in the air too: for screenshots taken from where
    /// a camera in plant_life's scenes stands (WILDERNESS_EYE).
    pub fn hold_eye(&mut self, graph: &mut Graph, eye: Vector3<f32>) {
        let body = &mut graph[self.body];
        body.local_transform_mut().set_position(eye - Vector3::new(0.0, TO_EYES, 0.0));
        body.set_lin_vel(Vector3::zeros());
        body.set_gravity_scale(0.0);
    }

    /// Which way the player looks, and which way is to their right, in the world. (The view is
    /// right-handed: the camera's own x runs to the left of the screen.)
    pub fn view_axes(&self, graph: &Graph) -> (Vector3<f32>, Vector3<f32>) {
        let camera = &graph[self.camera];
        (camera.look_vector(), -camera.side_vector())
    }

    /// The player's collider.
    pub fn collider(&self) -> Handle<Collider> {
        self.collider
    }

    /// The camera, which looks along its +z with +x to the left of the screen.
    pub fn camera(&self) -> Handle<Node> {
        self.camera
    }

    /// The view's turn about the vertical and its tip down, in radians.
    pub fn yaw_pitch(&self) -> (f32, f32) {
        (self.yaw, self.pitch)
    }

    /// Turns the view to `yaw` about the vertical and `pitch` down, in radians.
    pub fn set_view(&mut self, yaw: f32, pitch: f32) {
        self.yaw = yaw;
        self.pitch = pitch.clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Turns the view by a mouse movement, in counts.
    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw -= dx * SENSITIVITY;
        self.pitch = (self.pitch + dy * SENSITIVITY).clamp(-PITCH_LIMIT, PITCH_LIMIT);
    }

    /// Notes a key going down or up. Whether it was one the player uses.
    pub fn key(&mut self, key: KeyCode, down: bool) -> bool {
        let held = match key {
            KeyCode::KeyW | KeyCode::ArrowUp => &mut self.held.forward,
            KeyCode::KeyS | KeyCode::ArrowDown => &mut self.held.back,
            KeyCode::KeyA | KeyCode::ArrowLeft => &mut self.held.left,
            KeyCode::KeyD | KeyCode::ArrowRight => &mut self.held.right,
            KeyCode::ShiftLeft | KeyCode::ShiftRight => &mut self.held.run,
            KeyCode::Space => &mut self.held.jump,
            KeyCode::ControlLeft | KeyCode::ControlRight => &mut self.held.down,
            _ => return false,
        };
        *held = down;
        true
    }

    /// Lets go of every key: when the window loses focus, keys let go elsewhere never reach it.
    pub fn release(&mut self) {
        self.held = Held::default();
    }

    /// Whether no clip is on.
    pub fn noclip(&self) -> bool {
        self.noclip
    }

    /// Turns no clip on or off: gravity off and the player passing through everything, or back
    /// to walking, falling from wherever they are.
    pub fn set_noclip(&mut self, graph: &mut Graph, on: bool) {
        self.noclip = on;
        self.swimming = false;
        graph[self.collider].set_is_sensor(on);
        let body = &mut graph[self.body];
        body.set_gravity_scale(if on { 0.0 } else { 1.0 });
        body.set_lin_vel(Vector3::zeros());
    }

    /// Moves the player on by `dt` seconds, as the held keys say, in `water` (its surface's
    /// height and its current - see `Terrain::water_at`) where their feet are, if any.
    pub fn update(&mut self, graph: &mut Graph, water: Option<(f32, Vector2<f32>)>, dt: f32) {
        graph[self.camera].local_transform_mut().set_rotation(
            UnitQuaternion::from_axis_angle(&Vector3::y_axis(), self.yaw)
                * UnitQuaternion::from_axis_angle(&Vector3::x_axis(), self.pitch),
        );

        if self.noclip {
            self.fly(graph);
            return;
        }
        let grounded = self.grounded(graph);
        // The camera looks along +z, and +x is to its left.
        let forward = Vector3::new(self.yaw.sin(), 0.0, self.yaw.cos());
        let right = Vector3::new(-self.yaw.cos(), 0.0, self.yaw.sin());
        let axis = |plus: bool, minus: bool| plus as i8 as f32 - minus as i8 as f32;
        let mut wish = forward * axis(self.held.forward || crate::walking(), self.held.back)
            + right * axis(self.held.right, self.held.left);
        if let Some(direction) = wish.try_normalize(f32::EPSILON) {
            wish = direction * if self.held.run { RUN } else { WALK };
        }

        // How deep the feet are in the water: swimming from chest deep, standing again once the
        // feet are on the bottom and it is shallower.
        let feet = self.feet(graph);
        let (level, current) = water.unwrap_or((f32::MIN, Vector2::zeros()));
        let immersion = (level - feet.y).max(0.0);
        self.swimming = immersion > SWIM_DEPTH || (self.swimming && !(grounded && immersion < STAND_DEPTH));
        let current = Vector3::new(current.x, 0.0, current.y);

        let body = &mut graph[self.body];
        // The water bears the swimmer up: gravity is the swimming's own.
        body.set_gravity_scale(if self.swimming { 0.0 } else { 1.0 });
        let mut velocity = body.lin_vel();
        if self.swimming {
            // The way they look, down or up too: diving, or making for the surface.
            let look = Vector3::new(self.yaw.sin() * self.pitch.cos(), -self.pitch.sin(), self.yaw.cos() * self.pitch.cos());
            let mut stroke = look * axis(self.held.forward || crate::walking(), self.held.back)
                + right * axis(self.held.right, self.held.left);
            if self.held.jump {
                stroke.y += 1.0;
            }
            if let Some(direction) = stroke.try_normalize(f32::EPSILON) {
                stroke = direction * if self.held.run { SWIM_HARD } else { SWIM };
            }
            // Afloat, or diving: borne up toward floating at the surface, the eyes over it, unless
            // swimming down; never on up out of it.
            let under = immersion - FLOATING;
            let buoyancy = if stroke.y < -0.2 { 0.25 } else { (under * 1.5).clamp(-1.5, 0.8) };
            let mut wish = stroke + current + Vector3::new(0.0, buoyancy, 0.0);
            if under < 0.0 {
                wish.y = wish.y.min(under * 2.0);
            }
            velocity += (wish - velocity) * (WATER_DRAG * dt).min(1.0);
        } else if grounded {
            // Wading: slowed by the water, pushed along by its current, the deeper the more.
            let deep = (immersion / SWIM_DEPTH).clamp(0.0, 1.0);
            let wish = wish * (1.0 - WADING * deep) + current * 0.5 * deep;
            velocity.x = wish.x;
            velocity.z = wish.z;
            if self.held.jump && immersion < 0.8 {
                velocity.y = JUMP;
            }
        } else {
            let share = (AIR_CONTROL * dt).min(1.0);
            velocity.x += (wish.x - velocity.x) * share;
            velocity.z += (wish.z - velocity.z) * share;
        }
        body.set_lin_vel(velocity);
    }

    /// Flies the way the player looks, Space up and Ctrl down, stopping where the keys are let go.
    fn fly(&mut self, graph: &mut Graph) {
        let axis = |plus: bool, minus: bool| plus as i8 as f32 - minus as i8 as f32;
        let look = Vector3::new(self.yaw.sin() * self.pitch.cos(), -self.pitch.sin(), self.yaw.cos() * self.pitch.cos());
        let right = Vector3::new(-self.yaw.cos(), 0.0, self.yaw.sin());
        let mut velocity = look * axis(self.held.forward, self.held.back)
            + right * axis(self.held.right, self.held.left)
            + Vector3::y() * axis(self.held.jump, self.held.down);
        if let Some(direction) = velocity.try_normalize(f32::EPSILON) {
            velocity = direction * if self.held.run { NOCLIP_FAST } else { NOCLIP };
        }
        let body = &mut graph[self.body];
        body.set_gravity_scale(0.0);
        body.set_lin_vel(velocity);
    }

    /// How fast the player is moving, in meters a second, along x, y and z.
    pub fn velocity(&self, graph: &Graph) -> Vector3<f32> {
        graph[self.body].lin_vel()
    }

    /// Whether the player's feet are on something, or within a few centimeters of it.
    pub fn grounded(&self, graph: &Graph) -> bool {
        // A rising player is jumping, not standing, even at the moment it leaves the ground.
        if graph[self.body].lin_vel().y > 0.5 {
            return false;
        }
        let middle = graph[self.body].global_position();
        let mut hits = Vec::new();
        graph.physics.cast_ray(
            RayCastOptions {
                ray_origin: Point3::from(middle),
                ray_direction: -Vector3::y(),
                max_len: TO_FEET + 0.1,
                groups: Default::default(),
                sort_results: false,
            },
            &mut hits,
        );
        hits.iter().any(|hit| hit.collider != self.collider)
    }
}
