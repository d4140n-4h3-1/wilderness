// The Birch Glade's flowing water (plant_life environments/birch-glade/hydroxus, d1984be), with
// its refraction and nearby reflections of the opaque scene (Hydroxus's forward scene-color copy),
// and ripples round what stands in it. Changed for Wilderness, each marked: carried downstream by
// gravity at each stretch's own speed; its own colour and foam lit as the renderer lights a
// surface; less of the sky mirrored under the trees; the bed under it wet, and wobbling under
// shallow water too; white water on steep stretches; hazed as the scene's fog is.
(
    name: "WildernessWater",

    resources: [
        (
            name: "fyrox_sceneColor",
            kind: Texture(kind: Sampler2D, fallback: Black),
            binding: 1
        ),
        (
            name: "fyrox_sceneDepth",
            kind: Texture(kind: DepthSampler2D, fallback: White),
            binding: 0
        ),
        (
            name: "properties",
            kind: PropertyGroup([
                (name: "flowPhase", kind: Float(value: 0.0)),
                (name: "bankRippleStrength", kind: Float(value: 0.0)),
                // Wilderness: 1 to fade the ripples in the shallows by the shore, as plant_life's
                // upper river (76a79b1: its bump 0.065 at the shore to 0.23 from 80 cm deep).
                (name: "shoreRipple", kind: Float(value: 0.0)),
                (name: "sunDirection", kind: Vector3(value: (-0.4234, 0.7460, -0.5141))),
                (name: "foamStrength", kind: Float(value: 0.72)),
                (name: "waveStrength", kind: Float(value: 1.0)),
                (name: "rainRipples", kind: Float(value: 0.0)),
                (name: "rainClock", kind: Float(value: 0.0)),
                (name: "sceneColorWeight", kind: Float(value: 0.0)),
                (name: "reflectionWeight", kind: Float(value: 0.0)),
                (name: "confluencePhase", kind: Float(value: 0.0)),
                (name: "confluences", kind: Vector4Array(value: [], max_len: 8)),
                (name: "obstaclePhase", kind: Float(value: 0.0)),
                (name: "obstacleCount", kind: Int(value: 0)),
                (name: "obstacles", kind: Vector4Array(value: [], max_len: 8)),
                (name: "obstacleCurrent", kind: Float(value: 0.0)),
                // The center, half width and ripple reach of the waterfall's impact.
                // A zero reach disables the effect on every other body of water.
                (name: "fallsImpact", kind: Vector4(value: (0.0, 0.0, 0.0, 0.0))),
                // Wilderness: seconds gone by, which carries the water downstream at each
                // stretch's own speed (see the vertex normal); and the haze, as the renderer's fog
                // pass lays it, which the water, drawn after that pass, must lay over itself.
                (name: "flowTime", kind: Float(value: 0.0)),
                // Wilderness: how much light each meter of water takes out of the view of its bed,
                // red, green and blue: the Birch Glade's by default; Fern Falls' freshwater (its
                // absorption and sediment scatter, plant_life eeb58c9) in its rivers.
                (name: "extinction", kind: Vector3(value: (0.88, 0.38, 0.30))),
                // Wilderness: the sky's own colours now, linear, overhead and at the horizon, for
                // the water to mirror where its trace finds nothing nearer.
                (name: "skyZenith", kind: Vector3(value: (0.32, 0.42, 0.55))),
                (name: "skyHorizon", kind: Vector3(value: (0.19, 0.23, 0.24))),
                // Wilderness: everything that gives light, mirrored. The moon (toward it); how much
                // it is night, 0 by day to 1, for the moon and the stars; how far round the stars
                // have turned, in radians. And the scene's lamps, nearest first: each one's place
                // and reach; its colour times its brightness, and the cosine where its beam is
                // whole; which way it shines, and the cosine where its beam is gone (-1 for a light
                // all round).
                (name: "moonDirection", kind: Vector3(value: (0.0, -1.0, 0.0))),
                (name: "night", kind: Float(value: 0.0)),
                (name: "starTurn", kind: Float(value: 0.0)),
                (name: "lampCount", kind: Int(value: 0)),
                (name: "lampPlaces", kind: Vector4Array(value: [], max_len: 8)),
                (name: "lampColors", kind: Vector4Array(value: [], max_len: 8)),
                (name: "lampAims", kind: Vector4Array(value: [], max_len: 8)),
                // Wilderness: the falls - its middle along x, the height of its lip, how far it
                // drops and its width there - and how much wider it spreads by its foot.
                (name: "fallsFrame", kind: Vector4(value: (0.0, 0.0, 1.0, 1.0))),
                (name: "fallsSpread", kind: Float(value: 0.0)),
                // Wilderness: water coloured as plant_life's Fern Falls colours it - a Principled
                // surface whose base colour is a tint by the water's depth, letting through as
                // much of the light as its opacity by depth leaves (3a2013a), tinted by it - rather
                // than clear water absorbing along the light's path: 1 for the upper river and its
                // falls (`upper_water_tint`), 2 for Fern River (its "Water depth tint"), 0 for
                // neither.
                (name: "depthTint", kind: Float(value: 0.0)),
                // Wilderness: how deep the upper river is over the lip's rock at the middle of the
                // falls: the depth the drop carries over the edge.
                (name: "lipDepth", kind: Float(value: 1.8)),
                (name: "fallsLaunch", kind: Float(value: 14.0)),
                // Wilderness: Fern River's wind ripples (see `water::wind_ripples`): each wave's
                // wavevector over x and z, its height and its phase; their beats' phases.
                (name: "windRipples", kind: Vector4Array(value: [], max_len: 32)),
                // (How they lie on this water: 0 not at all, 1 in place of its own waves, 2 over
                // them.)
                (name: "windRippleMode", kind: Float(value: 0.0)),
                (name: "windRippleTurns", kind: Vector4Array(value: [], max_len: 8)),
                // Where they turn with the wind about, along x and z, and their beat's
                // wavevector; the wind over the water about the eye, as much as it roughens it,
                // on a grid (13 a side), and the grid's corner, its step, and how high the long
                // waves stand.
                (name: "windPivot", kind: Vector4(value: (0.0, 0.0, 0.0, 0.0))),
                (name: "windGrid", kind: Vector4Array(value: [], max_len: 43)),
                (name: "windGridFrame", kind: Vector4(value: (0.0, 0.0, 8.0, 1.0))),
                // Along-channel coordinate at the upper river's join with the curtain.
                (name: "upperJoinDistance", kind: Float(value: -1.0)),
                // Wilderness: the falls' mist (see `mist.shader`): its box, how dense, the time
                // it has drifted for and the light on it; the water in it or behind it seen through
                // it. A density of 0: none.
                (name: "mistMin", kind: Vector3(value: (0.0, 0.0, 0.0))),
                (name: "mistMax", kind: Vector3(value: (0.0, 0.0, 0.0))),
                (name: "mistDensity", kind: Float(value: 0.0)),
                (name: "mistTime", kind: Float(value: 0.0)),
                (name: "mistLight", kind: Vector3(value: (0.5, 0.5, 0.5))),
                (name: "hazeColor", kind: Vector3(value: (0.45, 0.53, 0.6))),
                (name: "hazeDensity", kind: Float(value: 0.0)),
                (name: "hazeStart", kind: Float(value: 0.0)),
                (name: "hazeBase", kind: Float(value: 0.0)),
                (name: "hazeFalloff", kind: Float(value: 0.0)),
            ]),
            binding: 2
        ),
        (
            name: "fyrox_instanceData",
            kind: PropertyGroup([
                // Autogenerated
            ]),
            binding: 0
        ),
        (
            name: "fyrox_cameraData",
            kind: PropertyGroup([
                // Autogenerated
            ]),
            binding: 1
        ),
    ],

    disabled_passes: ["GBuffer", "DirectionalShadow", "PointShadow", "SpotShadow"],

    passes: [
        (
            name: "Forward",
            draw_parameters: DrawParameters(
                cull_face: None,
                color_write: ColorMask(
                    red: true,
                    green: true,
                    blue: true,
                    alpha: true,
                ),
                depth_write: false,
                stencil_test: None,
                depth_test: Some(Less),
                blend: Some(BlendParameters(
                    func: BlendFunc(
                        sfactor: SrcAlpha,
                        dfactor: OneMinusSrcAlpha,
                        alpha_sfactor: SrcAlpha,
                        alpha_dfactor: OneMinusSrcAlpha,
                    ),
                    equation: BlendEquation(
                        rgb: Add,
                        alpha: Add
                    )
                )),
                stencil_op: StencilOp(
                    fail: Keep,
                    zfail: Keep,
                    zpass: Keep,
                    write_mask: 0xFFFF_FFFF,
                ),
                scissor_box: None
            ),
            vertex_shader:
               r#"
                struct VertexOutput {
                    @builtin(position) position: vec4f,
                    @location(0) flowUv: vec2f,
                    @location(1) worldPosition: vec3f,
                    // Wilderness: how fast the water runs here (m/s), and how steeply it falls.
                    @location(2) flow: vec2f,
                    // Wilderness: how much its ripples smooth out, the falls' clear crest
                    // (plant_life 80a17a9's _WATER_CREST), 0 to 1.
                    @location(3) crest: f32,
                };

                @vertex fn vs_main(@location(0) position: vec3f, @location(1) uv: vec2f, @location(2) normal: vec3f) -> VertexOutput {
                    var output: VertexOutput;
                    var local = vec4f(position, 1.0);
                    let impact = properties.fallsImpact;
                    if (impact.w > 0.0) {
                        let world = (fyrox_instanceData.worldMatrix * local).xyz;
                        let offset = world.xz - impact.xy;
                        let delta = offset - vec2f(clamp(offset.x, -impact.z, impact.z), 0.0);
                        let radius = length(delta);
                        let reach = 1.6 * impact.w;
                        if (radius < reach) {
                            // Wavelengths longer than the river grid can resolve cleanly.
                            // The impact drives a raised boil and two outgoing wave trains.
                            let clock = 6.2831853 * properties.obstaclePhase;
                            let fade = 1.0 - smoothstep(2.0, reach, radius);
                            let boil = 1.0 - smoothstep(0.2, 2.6, radius);
                            let phase = 1.24 * radius - clock + 0.18 * offset.x;
                            let surge = 0.22 * sin(phase) + 0.08 * sin(1.72 * radius - 2.0 * clock - 0.33 * offset.x);
                            local.y += fade * (0.12 * boil + smoothstep(0.12, 0.65, radius) * surge);
                        }
                    }
                    output.position = fyrox_instanceData.worldViewProjection * local;
                    output.worldPosition = (fyrox_instanceData.worldMatrix * local).xyz;
                    output.flowUv = uv;
                    output.flow = normal.xy;
                    output.crest = normal.z;
                    return output;
                }
               "#,

           fragment_shader:
               r#"
                // Wilderness: water carried by gravity. Each stretch runs at its own speed, so a
                // pattern carried along would stretch and tear between fast and slow water as
                // time went on: instead two copies of it are carried, each for a short cycle and
                // then sent back, half a cycle apart, and crossfaded so that neither's jump shows.
                const FLOW_CYCLE: f32 = 1.6;
                // Wilderness: how much of the sky a river in a forest sees, against open ground.
                const SKY_SEEN: f32 = 0.35;
                // Wilderness: the stars, as `sky.shader` draws them (the same functions), for the
                // water to mirror.
                // The celestial pole, 48 degrees up in the north (+z), as the sun's path assumes.
                const SKY_POLE: vec3f = vec3f(0.0, 0.7431448, 0.6691306);

                fn skyHash(v0: vec3u) -> vec3u {
                    var v = v0 * 1664525u + 1013904223u;
                    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
                    v ^= v >> vec3u(16u);
                    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
                    return v;
                }

                fn skyRandom(cell: vec3f, seed: u32) -> vec3f {
                    let c = vec3i(cell);
                    let h = skyHash(vec3u(bitcast<u32>(c.x), bitcast<u32>(c.y), bitcast<u32>(c.z) ^ seed));
                    return vec3f(h) / 4294967295.0;
                }

                // Turns `v` by `angle` about the unit axis `axis`.
                fn skyTurn(v: vec3f, axis: vec3f, angle: f32) -> vec3f {
                    let c = cos(angle);
                    let s = sin(angle);
                    return v * c + cross(axis, v) * s + axis * dot(axis, v) * (1.0 - c);
                }

                // One layer of stars: the sky cut into cells `scale` to a radian or so, a star in
                // `density` of them, somewhere inside it (never at its edge, so never cut off),
                // as bright as chance has it - most faint, a few bright - a pixel or two across.
                fn skyStars(d: vec3f, scale: f32, density: f32, seed: u32) -> vec3f {
                    let cell = floor(d * scale);
                    let r = skyRandom(cell, seed);
                    if (r.x > density) {
                        return vec3f(0.0);
                    }
                    let spot = normalize(cell + 0.25 + 0.5 * skyRandom(cell, seed ^ 0x9e3779b9u));
                    let away = length(d - spot) * scale;
                    // Wilderness: a pixel's breadth fixed (about 1.5 milliradians, as the view's is),
                    // not measured: the water's stars are worked out past an early return, where
                    // screen-space derivatives are not allowed.
                    let pixel = scale * 0.0015;
                    let point = 1.0 - smoothstep(0.0, pixel * 1.6, away);
                    let bright = pow(r.y, 10.0) * 2.5 + 0.012;
                    // Some bluish, some yellowish, as stars are.
                    let tint = mix(vec3f(0.75, 0.85, 1.0), vec3f(1.0, 0.85, 0.65), r.z);
                    // Twinkling, a little.
                    let twinkle = 0.8 + 0.2 * sin(properties.flowTime * (2.0 + 5.0 * r.z) + r.y * 40.0);
                    return tint * bright * point * twinkle;
                }

                // A soft, uneven cloud of light: the Milky Way's.
                fn skyHaze(p: vec3f) -> f32 {
                    return 0.5 + 0.25 * sin(p.x * 5.1 + sin(p.y * 3.3)) * sin(p.y * 4.7 + p.z * 2.1)
                               + 0.25 * sin(p.z * 9.3 - p.x * 6.2 + sin(p.y * 7.7));
                }

                // Wilderness: how fast water runs for what stands in it to draw its rings out
                // fully downstream, in meters a second.
                const FULL_STRETCH: f32 = 2.0;
                // Wilderness: how much of the light a wet bed sends back, against a dry one's.
                const WET_BED: vec3f = vec3f(0.58, 0.66, 0.62);
                // Wilderness: how thick falling water is, for the light through it (the falls'
                // curtain is 0.08 to 0.32 m).
                const SHEET_THICKNESS: f32 = 0.25;
                // Rain's impact rings (plant_life a43fea9, `animate_rain_water`): one drop to each
                // cell of a 2D Voronoi of 0.32 m cells, randomness 0.64.
                const RAIN_CELL: f32 = 0.32;
                const RAIN_RANDOMNESS: f32 = 0.64;

                // Wilderness: a cell's random point and phase, as Blender's Voronoi gives each cell
                // its own (its hash is not Blender's, so the drops fall elsewhere, as randomly).
                fn rainHash(cell: vec2f) -> vec3f {
                    var v = vec3u(vec3i(i32(cell.x), i32(cell.y), 7919));
                    v = v * 1664525u + 1013904223u;
                    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
                    v ^= v >> vec3u(16u);
                    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
                    return vec3f(v) * (1.0 / 4294967295.0);
                }

                // The rings' slope at `p` (world x and z), as the bump node makes it of plant_life's
                // ring height times its fade, at a Distance of 0.0028. Wilderness: a ring `width`
                // cells wide, plant_life's 0.044 up close and wider where a pixel is (see below).
                fn rainSlope(p: vec2f, clock: f32, width: f32) -> vec2f {
                    let scaled = p / RAIN_CELL;
                    let base = floor(scaled);
                    var nearest = 8.0;
                    var toPoint = vec2f(0.0);
                    var phase = 0.0;
                    for (var j = -1; j <= 1; j += 1) {
                        for (var i = -1; i <= 1; i += 1) {
                            let cell = base + vec2f(f32(i), f32(j));
                            let random = rainHash(cell);
                            let delta = cell + random.xy * RAIN_RANDOMNESS - scaled;
                            let d = length(delta);
                            if (d < nearest) {
                                nearest = d;
                                toPoint = delta;
                                phase = random.z;
                            }
                        }
                    }
                    let age = fract(clock + phase);
                    let wave = (nearest - 0.40 * age) / width;
                    let envelope = exp(-wave * wave);
                    let fade = min(age * 10.0, 1.0) * (1.0 - age);
                    // d(ring)/d(distance), in cells, then per meter.
                    let rise = envelope * (-2.0 * wave * cos(2.5 * wave) - 2.5 * sin(2.5 * wave)) / width;
                    let outward = -toPoint / max(nearest, 0.0001);
                    return 0.0028 * fade * rise / RAIN_CELL * outward;
                }

                struct Waves {
                    roll: f32,
                    ripple: f32,
                    grain: f32,
                };

                // The channel's waves, the pattern carried `shift` meters downstream.
                fn channelWaves(uv: vec2f, shift: f32, phase: f32) -> Waves {
                    let u = uv.x - shift;
                    let v = uv.y;
                    let bend = 0.67 * sin(u * 0.89 + v * 2.13)
                                    + 0.31 * sin(u * 2.27 - v * 3.41 + phase);
                    var w: Waves;
                    w.roll = u * 3.05 + v * 2.2 + bend - phase;
                    w.ripple = u * 8.4 - v * 3.9 + bend - 3.0 * phase;
                    w.grain = u * 16.7 + v * 7.2 - bend - 5.0 * phase;
                    return w;
                }

                fn waveHeight(w: Waves, broadWeight: f32, fineWeight: f32, grainWeight: f32) -> f32 {
                    return sin(w.roll) * (0.014 * broadWeight)
                         + sin(w.ripple) * (0.006 * fineWeight)
                         + sin(w.grain) * (0.0018 * grainWeight);
                }

                // Wilderness: gradient noise, as Blender's, about 0 to 1 round 0.5, in three
                // octaves - for the falling water's foam and ripples.
                // (Its lattice cells hashed as integers: `sin` of a cell's place - which grows
                // with the time the water has fallen - lost its precision and turned to blocks.)
                fn fallsHash(i: vec2f) -> f32 {
                    var v = bitcast<u32>(i32(i.x)) * 0x27d4eb2du ^ (bitcast<u32>(i32(i.y)) + 0x165667b1u) * 0x9e3779b1u;
                    v ^= v >> 15u;
                    v *= 0x85ebca6bu;
                    v ^= v >> 13u;
                    v *= 0xc2b2ae35u;
                    v ^= v >> 16u;
                    return f32(v) / 4294967295.0;
                }
                fn fallsGradient(i: vec2f) -> vec2f {
                    let angle = 6.2831853 * fallsHash(i);
                    return vec2f(cos(angle), sin(angle));
                }
                fn fallsOctave(p: vec2f) -> f32 {
                    let i = floor(p);
                    let f = fract(p);
                    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
                    let a = dot(fallsGradient(i), f);
                    let b = dot(fallsGradient(i + vec2f(1.0, 0.0)), f - vec2f(1.0, 0.0));
                    let c = dot(fallsGradient(i + vec2f(0.0, 1.0)), f - vec2f(0.0, 1.0));
                    let d = dot(fallsGradient(i + vec2f(1.0, 1.0)), f - vec2f(1.0, 1.0));
                    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
                }
                // Its value at `p`, seen with `footprint` of its cells to a pixel: each octave fades to
                // its mean, nothing, as its cells shrink below a pixel or two, so that far off the
                // falls' foam and ripples average out instead of breaking into blocks and moire
                // (the prototype's are seen close, and Blender averages many samples a pixel).
                fn fallsNoiseSeen(p: vec2f, footprint: f32) -> f32 {
                    let seen = vec3f(1.0, 2.03, 4.11) * footprint;
                    let weights = vec3f(1.0) - smoothstep(vec3f(0.3), vec3f(0.75), seen);
                    let n = weights.x * fallsOctave(p) + 0.5 * weights.y * fallsOctave(p * 2.03 + vec2f(17.0, 3.0))
                          + 0.25 * weights.z * fallsOctave(p * 4.11 + vec2f(5.0, 29.0));
                    return clamp(0.5 + 0.75 * n / 1.75 * 1.4, 0.0, 1.0);
                }

                // Wilderness: the falls' mist, as `mist.shader` marches it (the same noise, envelope
                // and density): how much of what lies at `p` is seen through it from `eye`.
                fn mistHash(p: vec3i) -> u32 {
                    var v = bitcast<u32>(p.x) * 0x27d4eb2du ^ (bitcast<u32>(p.y) + 0x165667b1u) * 0x9e3779b1u
                          ^ (bitcast<u32>(p.z) + 0x7f4a7c15u) * 0x85ebca77u;
                    v ^= v >> 15u;
                    v *= 0x85ebca6bu;
                    v ^= v >> 13u;
                    v *= 0xc2b2ae35u;
                    v ^= v >> 16u;
                    return v;
                }
                fn mistGradient(p: vec3i, f: vec3f) -> f32 {
                    let h = mistHash(p);
                    let g = vec3f(f32(h & 1023u), f32((h >> 10u) & 1023u), f32((h >> 20u) & 1023u)) / 511.5 - vec3f(1.0);
                    return dot(normalize(g + vec3f(1e-4)), f);
                }
                fn mistNoise(p: vec3f) -> f32 {
                    let i = vec3i(floor(p));
                    let f = fract(p);
                    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
                    let x00 = mix(mistGradient(i, f), mistGradient(i + vec3i(1, 0, 0), f - vec3f(1.0, 0.0, 0.0)), s.x);
                    let x10 = mix(mistGradient(i + vec3i(0, 1, 0), f - vec3f(0.0, 1.0, 0.0)), mistGradient(i + vec3i(1, 1, 0), f - vec3f(1.0, 1.0, 0.0)), s.x);
                    let x01 = mix(mistGradient(i + vec3i(0, 0, 1), f - vec3f(0.0, 0.0, 1.0)), mistGradient(i + vec3i(1, 0, 1), f - vec3f(1.0, 0.0, 1.0)), s.x);
                    let x11 = mix(mistGradient(i + vec3i(0, 1, 1), f - vec3f(0.0, 1.0, 1.0)), mistGradient(i + vec3i(1, 1, 1), f - vec3f(1.0, 1.0, 1.0)), s.x);
                    return mix(mix(x00, x10, s.y), mix(x01, x11, s.y), s.z);
                }
                fn mistTurbulence(g: vec3f, w: f32) -> f32 {
                    let p = g * 6.0 + vec3f(w * 1.7, w * 0.9, -w * 1.3);
                    let n = mistNoise(p) + 0.5 * mistNoise(p * 2.0 + vec3f(19.0, 7.0, 3.0) - vec3f(w * 1.1, 0.0, w * 0.7));
                    return clamp(0.5 + 0.75 * n / 1.5 * 1.4, 0.0, 1.0);
                }
                // Keep this profile in sync with the other mist pass. The impact is dense
                // near the water, with a lighter plume curling up and away from the cliff.
                fn mistEnvelope(g: vec3f) -> f32 {
                    let core = (g - vec3f(0.46, 0.20, 0.55)) * vec3f(0.96, 1.32, 1.14);
                    let drift = (g - vec3f(0.49, 0.40, 0.42)) * vec3f(1.12, 1.0, 1.16);
                    let impact = 1.0 - smoothstep(0.015, 0.19, dot(core, core));
                    let plume = 1.0 - smoothstep(0.01, 0.16, dot(drift, drift));
                    let edges = min(g, vec3f(1.0) - g);
                    let fade = smoothstep(0.0, 0.095, min(edges.x, min(edges.y, edges.z)));
                    return (0.80 * impact + 0.35 * plume) * fade;
                }

                fn mistThrough(eye: vec3f, p: vec3f, jitter: f32) -> f32 {
                    if (properties.mistDensity <= 0.0) {
                        return 1.0;
                    }
                    let lo = properties.mistMin;
                    let hi = properties.mistMax;
                    let toward = p - eye;
                    let reach = length(toward);
                    let direction = toward / max(reach, 1e-4);
                    let safe = select(direction, vec3f(1e-6), abs(direction) < vec3f(1e-6));
                    let a = (lo - eye) / safe;
                    let b = (hi - eye) / safe;
                    let near = min(a, b);
                    let far = max(a, b);
                    let enter = max(max(max(near.x, near.y), near.z), 0.0);
                    let leave = min(min(min(far.x, far.y), far.z), reach);
                    if (leave <= enter) {
                        return 1.0;
                    }
                    let size = hi - lo;
                    let travel = leave - enter;
                    let steps = i32(clamp(ceil(length(direction / size) * travel * 12.0), 3.0, 12.0));
                    let step = travel / f32(steps);
                    let w = properties.mistTime * 0.027 * 24.0;
                    var opticalDepth = 0.0;
                    for (var i = 0; i < steps; i += 1) {
                        let q = eye + direction * (enter + (f32(i) + jitter) * step);
                        let g = (q - lo) / size;
                        let envelope = mistEnvelope(g);
                        if (envelope > 0.0) {
                            opticalDepth += mistTurbulence(g, w) * envelope;
                        }
                    }
                    return exp(-properties.mistDensity * step * opticalDepth);
                }

                fn linearDepth(z: f32) -> f32 {
                    return (fyrox_cameraData.zFar * fyrox_cameraData.zNear)
                         / (fyrox_cameraData.zFar - z * fyrox_cameraData.zRange);
                }

                // Three bounded steps against the opaque depth snapshot, with sky fallback.
                fn traceReflection(origin: vec3f, direction: vec3f) -> vec4f {
                    let viewProjection = fyrox_cameraData.viewProjectionMatrix;
                    let start = viewProjection * vec4f(origin + vec3f(0.0, 0.045, 0.0), 1.0);
                    let ray = viewProjection * vec4f(direction, 0.0);
                    let bounds = vec2f(textureDimensions(fyrox_sceneDepth_tex, 0));
                    var previousUv = vec2f(0.0);
                    var previousGap = -1.0;
                    var haveFront = false;
                    for (var i = 0; i < 3; i += 1) {
                        let step = array<f32, 3>(0.65, 1.9, 4.4)[i];
                        let point = start + ray * step;
                        if (point.w <= 0.001) { break; }
                        let uv = point.xy / point.w * vec2f(0.5, -0.5) + 0.5;
                        if (any(uv < vec2f(0.008)) || any(uv > vec2f(0.992))) { break; }
                        let depth = textureLoad(fyrox_sceneDepth_tex, vec2i(uv * bounds), 0);
                        let gap = point.w - linearDepth(depth);
                        if (haveFront && gap >= 0.0) {
                            let crossing = mix(previousUv, uv, -previousGap / max(gap-previousGap, 0.001));
                            let border = min(min(crossing.x, crossing.y), min(1.0-crossing.x, 1.0-crossing.y));
                            let confidence = smoothstep(0.01, 0.13, border)
                                * (1.0 - smoothstep(0.14, 0.64, gap))
                                * (1.0 - smoothstep(2.6, 4.8, step));
                            if (confidence <= 0.0) { break; }
                            let color = textureSampleLevel(fyrox_sceneColor_tex, fyrox_sceneColor_samp, crossing, 0.0).rgb;
                            return vec4f(color, confidence);
                        }
                        previousUv = uv;
                        previousGap = gap;
                        haveFront = gap < 0.0;
                    }
                    return vec4f(0.0);
                }

                @fragment fn fs_main(
                    @location(0) uv: vec2f,
                    @location(1) worldPosition: vec3f,
                    @location(2) flow: vec2f,
                    @location(3) crestMark: f32,
                    @builtin(position) fragCoord: vec4f,
                    @builtin(front_facing) frontFacing: bool,
                ) -> @location(0) vec4f {
                    // Wilderness: 2 more than its crest on a closed body of water (the falls'
                    // curtain): only its outside drawn, as a solid's - seen through, its
                    // underside and walls doubled the water at the lip and showed as a tube.
                    // (Its triangles are wound facing into it: its outside is their back.)
                    let closedBody = crestMark > 1.5;
                    if (closedBody && frontFacing) {
                        discard;
                    }
                    let crest = select(crestMark, crestMark - 2.0, closedBody);
                    // The river and curtain share their downstream coordinate at the join.
                    // Use it on both surfaces so the quiet water never ends at a mesh edge.
                    let pool = select(0.0, smoothstep(-9.0, -1.0, uv.x - properties.upperJoinDistance),
                                      properties.upperJoinDistance >= 0.0);
                    let fallingDepth = max(properties.fallsFrame.y - worldPosition.y, 0.0);
                    let quietWater = pool * (1.0 - smoothstep(0.04, 1.45, fallingDepth));
                    // Reconstruct the distance from this fragment to the opaque riverbed.
                    let sceneDepth = textureLoad(fyrox_sceneDepth_tex, vec2i(fragCoord.xy), 0);
                    let fragmentDepth = linearDepth(fragCoord.z);
                    let eye = fyrox_cameraData.position - worldPosition;
                    let eyeDistance = max(length(eye), 0.001);
                    let viewDir = eye / eyeDistance;
                    let sceneGap = clamp((linearDepth(sceneDepth) - fragmentDepth)
                                         * eyeDistance / max(fragmentDepth, 0.001), 0.0, 10.0);
                    // Wilderness: which way the surface itself faces - for falling water (its
                    // flow's fall -1 or less: the falls' curtain, or the upper river's drop),
                    // which is no level water. Light goes through such a sheet only as far as it
                    // is thick (as plant_life's transmission does), not on to the rock behind it;
                    // nor does it lie on a bed, to show shallows, shore foam or caustics.
                    var sheetNormal = cross(dpdx(worldPosition), dpdy(worldPosition));
                    sheetNormal = sheetNormal * sign(dot(sheetNormal, viewDir)) / max(length(sheetNormal), 0.0000001);
                    let inSheet = flow.y < -0.01;
                    // The flow flag changes within one mesh row. Use the baked drop distance
                    // to blend the optical properties across the rollover instead.
                    let fallMask = smoothstep(0.02, 0.75, -flow.y);
                    let sheetWeight = fallMask * smoothstep(0.0, 1.65, fallingDepth);
                    let tilt = 1.0 - abs(sheetNormal.y);
                    let normalWeight = fallMask * smoothstep(0.0, 0.30, tilt);
                    let sheetPath = min(sceneGap, SHEET_THICKNESS / max(abs(dot(viewDir, sheetNormal)), 0.25));
                    let pathLength = mix(sceneGap, sheetPath, sheetWeight);
                    let bedDepth = mix(sceneGap * clamp(abs(viewDir.y), 0.12, 1.0), 2.0, sheetWeight);
                    let contact = smoothstep(0.0, 0.043, pathLength);

                    // Wilderness: the waves carried downstream at this stretch's speed, by gravity, in
                    // two crossfaded copies (see FLOW_CYCLE); their own slow roll on top, which
                    // integer phase multipliers keep seamless. Steeper water runs rougher.
                    let phase = properties.flowPhase * 6.2831853;
                    let speed = flow.x;
                    let fall = flow.y;
                    let cycleA = fract(properties.flowTime / FLOW_CYCLE);
                    let cycleB = fract(properties.flowTime / FLOW_CYCLE + 0.5);
                    let weightA = 1.0 - abs(2.0 * cycleA - 1.0);
                    let wa = channelWaves(uv, speed * FLOW_CYCLE * cycleA, phase);
                    let wb = channelWaves(uv, speed * FLOW_CYCLE * cycleB, phase);
                    let broadWeight = 1.0 - smoothstep(0.65, 2.7, fwidth(wa.roll));
                    let fineWeight = 1.0 - smoothstep(0.65, 2.7, fwidth(wa.ripple));
                    let grainWeight = 1.0 - smoothstep(0.65, 2.7, fwidth(wa.grain));
                    let rough = 1.0 + 0.6 * smoothstep(0.03, 0.12, fall);
                    // Shallow depth contours follow the visible banks, including curves in the bed.
                    // Wilderness: as strong as the water runs fast here (see FULL_STRETCH).
                    let bankBend = 0.67 * sin(uv.x * 0.89 + uv.y * 2.13)
                                 + 0.31 * sin(uv.x * 2.27 - uv.y * 3.41 + phase);
                    let bankPhase = 115.0 * bedDepth - 1.8 * uv.x + 2.0 * phase;
                    let bankBand = smoothstep(0.008, 0.026, bedDepth)
                                 * (1.0 - smoothstep(0.075, 0.17, bedDepth));
                    let bankDetail = 1.0 - smoothstep(0.55, 2.5, fwidth(bankPhase));
                    let bankRipple = 0.0018 * properties.bankRippleStrength * clamp(speed / FULL_STRETCH, 0.0, 1.0)
                                   * bankBand * bankDetail * sin(bankPhase + 0.55 * bankBend);
                    let shallowRipple = mix(1.0, mix(0.065 / 0.23, 1.0, smoothstep(0.0, 0.8, bedDepth)), properties.shoreRipple);
                    let wave = bankRipple + (waveHeight(wa, broadWeight, fineWeight, grainWeight) * weightA
                              + waveHeight(wb, broadWeight, fineWeight, grainWeight) * (1.0 - weightA)) * rough * shallowRipple;

                    // Use a level tangent plane so the ribbon's triangle slopes cannot
                    // imprint stripes on the optical normal.
                    let farRipple = mix(1.0, 0.18, smoothstep(6.0, 15.0, eyeDistance));
                    let bumped = vec3f(worldPosition.x, wave * properties.waveStrength * farRipple, worldPosition.z);
                    let surfaceDx = dpdx(bumped);
                    let surfaceDy = dpdy(bumped);
                    let gradient = cross(surfaceDx, surfaceDy);
                    // Recover the horizontal direction of increasing downstream U.
                    let uDx = dpdx(uv.x);
                    let uDy = dpdy(uv.x);
                    let along = vec2f(uDx * surfaceDy.z - uDy * surfaceDx.z,
                        surfaceDx.x * uDy - surfaceDy.x * uDx) * sign(-gradient.y);
                    // Wilderness: the rings drawn out as far as the water here runs fast - fully from
                    // FULL_STRETCH meters a second - not by the whole surface's one current.
                    let current = properties.obstacleCurrent * clamp(speed / FULL_STRETCH, 0.0, 1.0);
                    let flowDirection = along * (current / max(length(along), 0.00000001));
                    let upward = vec3f(0.0, 1.0, 0.0);
                    let tangentNormal = gradient * sign(gradient.y) / max(length(gradient), 0.0000001);
                    // World-space capillary waves remain continuous across UV and mesh seams.
                    let crossGust = sin(dot(worldPosition.xz, vec2f(3.7, -2.8)) - 2.0 * phase);
                    let capillaryA = dot(worldPosition.xz, vec2f(25.1, -14.2)) + 1.35 * crossGust - 7.0 * phase;
                    let capillaryB = dot(worldPosition.xz, vec2f(13.3, 32.6)) - 1.1 * crossGust - 9.0 * phase;
                    let capillaryWeight = 1.0 - smoothstep(0.38, 2.0,
                        max(fwidth(capillaryA), fwidth(capillaryB)));
                    let gust = 0.58 + 0.42 * sin(dot(worldPosition.xz, vec2f(1.4, 2.1)) - phase);
                    let capillary = (cos(capillaryA) * vec2f(0.031, -0.018)
                        + cos(capillaryB) * vec2f(0.012, 0.030))
                        * capillaryWeight * gust * properties.waveStrength;
                    // Wilderness: the falls' crest smoother, its ripples' bump 56% less at most
                    // (plant_life 80a17a9), so it mirrors the sky at a grazing look.
                    let crestRipples = mix(1.0 - 0.56 * crest, 0.35, quietWater);
                    var channelNormal = normalize(mix(upward, mix(upward, tangentNormal, 0.72)
                        + vec3f(-capillary.x, 0.0, -capillary.y), crestRipples));
                    // Wilderness: Fern River's surface broken by the wind's ripples instead
                    // (plant_life b2c5f12: its normal map in place of the water's bump) - long
                    // crests across the wind and a weaker set crossing them, each swelling and
                    // fading along a slow beat, running downwind and carried downstream (see
                    // `water::WindRipples`): the long ones as high as the wind has lately been,
                    // the fine ones as high as it is here and now, so gusts darken the water in
                    // passing patches. Each wave let go as it grows too fine for a pixel to show;
                    // the slope it would have given kept, as roughness, for the sun's highlight
                    // (Toksvig's), so that the river far off glitters as broadly as it does near,
                    // rather than turning to a mirror.
                    let ripplePixel = max(length(fwidth(worldPosition.xz)), 0.0001);
                    var rippleVariance = 0.0;
                    // (Over the upper river's own waves, and gone from its crest and its falls.)
                    let rippleWeight = select(1.0, (1.0 - sheetWeight) * (1.0 - clamp(crest, 0.0, 1.0)), properties.windRippleMode > 1.5);
                    if (properties.windRippleMode > 0.5) {
                        let at = worldPosition.xz - properties.windPivot.xy;
                        let beatK = properties.windPivot.zw;
                        // The wind here, between the grid's four nearest samples (at its edge
                        // beyond it).
                        let frame = properties.windGridFrame;
                        let cell = clamp((worldPosition.xz - frame.xy) / frame.z, vec2f(0.0), vec2f(11.999));
                        let corner = vec2u(floor(cell));
                        let within = cell - floor(cell);
                        var near = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
                        for (var c = 0u; c < 4u; c += 1u) {
                            let n = (corner.y + c / 2u) * 13u + corner.x + c % 2u;
                            near[c] = properties.windGrid[n / 4u][n % 4u];
                        }
                        let gusting = mix(mix(near[0], near[1], within.x), mix(near[2], near[3], within.x), within.y);
                        var slope = vec2f(0.0);
                        for (var i = 0u; i < 32u; i += 1u) {
                            let wave = properties.windRipples[i];
                            let kLength = length(wave.xy);
                            let height = wave.z * select(gusting, frame.w, i < 16u) * rippleWeight;
                            let seen = 1.0 - smoothstep(0.9, 2.4, kLength * ripplePixel);
                            // (A beaten sine's mean square slope: (h k)² / 2, by the beat's mean
                            // square, 0.72² + 0.28² / 2.)
                            rippleVariance += (1.0 - seen * seen) * 0.5 * 0.5576 * (height * kLength) * (height * kLength);
                            if (seen <= 0.0) {
                                continue;
                            }
                            let turn = properties.windRippleTurns[i / 4u][i % 4u];
                            let theta = dot(wave.xy, at) + wave.w;
                            let psi = dot(beatK, at) + turn;
                            let beat = 0.72 + 0.28 * sin(psi);
                            slope += seen * height * (0.28 * cos(psi) * sin(theta) * beatK + beat * cos(theta) * wave.xy);
                        }
                        if (properties.windRippleMode > 1.5) {
                            channelNormal = normalize(channelNormal + vec3f(-slope.x, 0.0, -slope.y));
                        } else {
                            channelNormal = normalize(vec3f(-slope.x, 1.0, -slope.y));
                        }
                    }

                    // How wide a pixel is here, in rain's cells (see below): taken before any pixel
                    // returns, as derivatives must be.
                    let rainPixel = length(fwidth(worldPosition.xz)) / RAIN_CELL;
                    if (contact < 0.001) {
                        return vec4f(0.0);
                    }

                    // Evaluate shared waves only at active junctions. Use squared distance.
                    var junctionWeight = 0.0;
                    for (var i = 0u; i < 8u; i += 1u) {
                        let junction = properties.confluences[i];
                        if (junction.w > 0.001) {
                            let delta = worldPosition.xz - junction.xz;
                            let radius2 = junction.w * junction.w;
                            junctionWeight = max(junctionWeight,
                                1.0 - smoothstep(radius2 * 0.1225, radius2, dot(delta, delta)));
                        }
                    }
                    // Advect the foam in fall time rather than world height. Its detail starts
                    // compact at the crest and stretches as the water accelerates.
                    let fallDepth = fallingDepth;
                    let fallSeconds = sqrt(2.0 * fallDepth / 9.81);
                    let carried = fallSeconds - properties.flowTime;
                    let acrossFall = worldPosition.x - properties.fallsFrame.x;
                    let drifting = vec2f(acrossFall * 5.8 + worldPosition.z * 0.31, carried * 7.2);
                    let longStreaks = vec2f(acrossFall * 1.45, carried * 1.85);
                    let tears = vec2f(acrossFall * 2.3 + 11.0, carried * 3.1 + 5.0);
                    let driftingSeen = fwidth(drifting);
                    let longSeen = fwidth(longStreaks);
                    let tearsSeen = fwidth(tears);
                    let driftingFootprint = max(driftingSeen.x, driftingSeen.y);
                    let longFootprint = max(longSeen.x, longSeen.y);
                    let tearsFootprint = max(tearsSeen.x, tearsSeen.y);
                    // plant_life's river ripples on its falls (its water's bump: noise of scale 3.8
                    // over the world, stretched 0.70 along x and 1 up, where the sheet lies), still
                    // as the prototype's; and its foam's drifting noise, for the foam's own bump.
                    let ripples = vec2f(worldPosition.x * 3.8 * 0.70, worldPosition.y * 3.8);
                    let ripplesSeen = fwidth(ripples);
                    let ripplesFootprint = max(ripplesSeen.x, ripplesSeen.y);
                    var curtainPattern = 0.0;
                    var streakWeight = 0.5;
                    var curtainFoam = 0.0;
                    var aeration = 0.0;
                    var holding = 1.0;
                    var normal = channelNormal;
                    if (inSheet) {
                        let foamNoise = fallsNoiseSeen(drifting, driftingFootprint);
                        streakWeight = smoothstep(0.28, 0.72, fallsNoiseSeen(longStreaks, longFootprint));
                        curtainPattern = smoothstep(0.40, 0.65, mix(foamNoise, streakWeight, 0.24)) * 0.72;
                        let down = clamp(fallDepth / max(properties.fallsFrame.z, 0.01), 0.0, 1.0);
                        let halfWidth = 0.5 * properties.fallsFrame.w * (1.0 + properties.fallsSpread * down * down);
                        let edge = smoothstep(0.64, 1.0, abs(acrossFall) / max(halfWidth, 0.01));
                        let fray = edge * smoothstep(0.16, 0.72, down) * (1.0 - smoothstep(0.84, 1.0, down));
                        let gaps = 1.0 - smoothstep(0.31, 0.57, fallsNoiseSeen(tears, tearsFootprint));
                        holding = 1.0 - 0.88 * fray * gaps;
                        // Falling water: shaded as it faces (the level water's waves, worked out on a
                        // level plane, break up on a falling one), bumped as plant_life's falls are -
                        // two Blender bumps, one on the other. First its river ripples: the height
                        // over 0.13 m, as strong as the water at its lip is deep (0.065 to 0.23 over
                        // its first 0.8 m), 56% less at the crest. Then its foam: the height over
                        // 0.023 m, as strong as the foam is.
                        let air = clamp(-fall - 1.0, 0.0, 1.0);
                        let foamStart = mix(0.16, 0.62, streakWeight);
                        aeration = air * smoothstep(foamStart, foamStart + 2.1, fallDepth);
                        let e = 0.01;
                        let r0 = fallsNoiseSeen(ripples, ripplesFootprint);
                        let rippleSlope = vec2f(
                            fallsNoiseSeen(ripples + vec2f(3.8 * 0.70 * e, 0.0), ripplesFootprint) - r0,
                            fallsNoiseSeen(ripples + vec2f(0.0, 3.8 * e), ripplesFootprint) - r0) / e;
                        let rippleStrength = 0.23 * crestRipples; // (the lip 1.8 m deep: past the ramp)
                        curtainFoam = curtainPattern * aeration;
                        // Convert a small height step to a fall-time step.
                        let phasePerMeter = 7.2 / max(9.81 * fallSeconds, 2.0);
                        let foamSlope = vec2f(
                            fallsNoiseSeen(drifting + vec2f(5.8 * e, 0.0), driftingFootprint) - foamNoise,
                            fallsNoiseSeen(drifting + vec2f(0.0, -phasePerMeter * e), driftingFootprint) - foamNoise) / e;
                        let foamStrength = curtainFoam;
                        // Bumped against the sheet: the slopes along x and up, less what lies along
                        // its normal.
                        var bumped = sheetNormal;
                        for (var k = 0; k < 2; k += 1) {
                            let slope = select(foamSlope * (0.023 * foamStrength), rippleSlope * (0.13 * rippleStrength), k == 0);
                            let gradient = vec3f(slope.x, slope.y, 0.0);
                            bumped = normalize(bumped - (gradient - bumped * dot(bumped, gradient)));
                        }
                        normal = normalize(mix(channelNormal, bumped, normalWeight));
                    }
                    var commonA = 0.0;
                    var commonB = 0.0;
                    if (junctionWeight > 0.0) {
                        let sharedPhase = properties.confluencePhase * 6.2831853;
                        commonA = dot(worldPosition.xz, vec2f(5.1, -6.4)) - 2.0 * sharedPhase;
                        commonB = dot(worldPosition.xz, vec2f(9.2, 4.8)) - 3.0 * sharedPhase;
                        let slope = cos(commonA) * vec2f(0.075, -0.094)
                                   + cos(commonB) * vec2f(0.048, 0.025);
                        let junctionNormal = normalize(vec3f(-slope.x, 1.0, -slope.y));
                        normal = normalize(mix(channelNormal, junctionNormal, junctionWeight));
                    }
                    // Surface-piercing obstacles emit damped, outward-moving elliptical rings.
                    var contactSlope = vec2f(0.0);
                    for (var i = 0; i < min(properties.obstacleCount, 8); i += 1) {
                        let obstacle = properties.obstacles[i];
                        let delta = worldPosition.xz - obstacle.xy;
                        let radii = max(obstacle.zw, vec2f(0.035));
                        let scale = min(radii.x, radii.y);
                        let range = clamp(0.38 + scale, 0.45, 1.4);
                        if (any(abs(delta) >= radii + vec2f(range * 1.95))) { continue; }
                        let ellipse = delta / radii;
                        let radial = length(ellipse);
                        let distanceFromObstacle = (radial - 1.0) * scale;
                        let heading = dot(delta, flowDirection) / max(length(delta), 0.001)
                            * (1.0 - junctionWeight);
                        // Keep the wave anchored to the contact ellipse while changing its spacing.
                        let stretch = 1.0 + 0.95 * max(heading, 0.0)
                            + 0.26 * min(heading, 0.0);
                        let clearance = distanceFromObstacle / stretch;
                        if (clearance <= -0.018 || clearance >= range) { continue; }
                        let envelope = smoothstep(-0.018, 0.055, clearance)
                            * (1.0 - smoothstep(0.09, range, clearance))
                            * (1.0 - smoothstep(9.0, 20.0, eyeDistance));
                        let outward = ellipse / radii * (scale / max(radial, 0.001));
                        let angle = 6.2831853 * properties.obstaclePhase;
                        let ring = 0.083 * cos(25.0 * clearance - angle)
                            + 0.028 * cos(43.0 * clearance - 2.0 * angle + ellipse.x * 0.9);
                        contactSlope += outward * ring * envelope / stretch;
                    }
                    var impactFoam = 0.0;
                    let impact = properties.fallsImpact;
                    if (impact.w > 0.0 && eyeDistance < 36.0) {
                        let offset = worldPosition.xz - impact.xy;
                        if (all(abs(offset) < vec2f(impact.z + 2.0 * impact.w))) {
                            // Measure outward from a short line across the sheet. Downstream
                            // current stretches the wavefront; it stays anchored at the impact.
                            let delta = offset - vec2f(clamp(offset.x, -impact.z, impact.z), 0.0);
                            let radius = length(delta);
                            let outward = delta / max(radius, 0.01);
                            let stretch = 1.0 + 0.65 * max(dot(outward, flowDirection), 0.0);
                            let distance = radius / stretch;
                            let envelope = smoothstep(0.12, 0.45, distance)
                                * (1.0 - smoothstep(1.3, impact.w, distance))
                                * (1.0 - smoothstep(17.0, 36.0, eyeDistance));
                            let clock = 6.2831853 * properties.obstaclePhase;
                            let ring = 0.14 * cos(distance * 12.4 - 2.0 * clock)
                                + 0.060 * cos(distance * 19.6 - 3.0 * clock + offset.x * 1.8);
                            let crest = sin(1.24 * radius - clock + 0.18 * offset.x);
                            let breakup = 0.5 + 0.5 * sin(offset.x * 4.6 + 1.1 * sin(offset.y * 3.7)
                                + 4.0 * radius - 2.0 * clock);
                            let crestFoam = 0.64 * smoothstep(0.48, 0.92, crest) * envelope;
                            let boilFoam = 0.44 * (1.0 - smoothstep(0.25, 2.0, radius));
                            impactFoam = max(crestFoam, boilFoam) * smoothstep(0.18, 0.78, breakup);
                            contactSlope += outward * ring * envelope / stretch;
                        }
                    }
                    if (dot(contactSlope, contactSlope) > 0.0) {
                        normal = normalize(normal - vec3f(contactSlope.x, 0.0, contactSlope.y));
                    }
                    // Rain's impact rings, over the current, projected flat so that a channel's
                    // slope does not skew them (plant_life a43fea9). Wilderness: a ring 1.4 cm
                    // wide is a pixel's width a few meters off, and flickers or vanishes there;
                    // so a ring is drawn at least a pixel and a half wide, as gently as it is
                    // widened, and goes on showing.
                    if (properties.rainRipples > 0.001 && eyeDistance < 40.0) {
                        let rain = rainSlope(worldPosition.xz, properties.rainClock,
                            max(0.044, 1.5 * rainPixel)) * properties.rainRipples;
                        normal = normalize(normal - vec3f(rain.x, 0.0, rain.y));
                    }
                    let grazing = 1.0 - clamp(dot(normal, viewDir), 0.0, 1.0);
                    let grazing2 = grazing * grazing;
                    // Wilderness: Fern River's water as plant_life cdf1655 sets it: its specular
                    // level at .62 (Blender's F0 by 2 x .62) under a clear coat - weight .40, IOR
                    // 1.333 - on the same ripples; the coat's share of the light taken from the
                    // water's below it, as Blender's layering does.
                    let fernRiver = properties.depthTint > 1.5 && !inSheet;
                    let schlick = grazing2 * grazing2 * grazing;
                    let coatFresnel = select(0.0, 0.40 * (0.0204 + 0.9796 * schlick), fernRiver);
                    let baseF0 = select(0.0204, 0.0204 * 1.24, fernRiver);
                    let fresnel = (baseF0 + (1.0 - baseF0) * schlick) * (1.0 - coatFresnel) + coatFresnel;
                    let reflected = reflect(-viewDir, normal);

                    // Analytic sky reflection and a broad, broken highlight from the main light.
                    let skyHeight = smoothstep(-0.08, 0.58, reflected.y);
                    // Wilderness: the sky as it is now (see `sky.shader`), not a fixed pale grey.
                    var sky = mix(properties.skyHorizon, properties.skyZenith, skyHeight);
                    // Wilderness: the moon's glow mirrored, as `sky.shader` draws it round the
                    // moon: drawn out by the ripples into a path across the water.
                    let moon = normalize(properties.moonDirection);
                    let moonUp = smoothstep(-0.05, 0.03, moon.y) * properties.night;
                    let moonColor = vec3f(0.75, 0.8, 0.9);
                    let cosMoon = clamp(dot(reflected, moon), 0.0, 1.0);
                    sky += moonColor * moonUp * (0.02 * pow(cosMoon, 40.0) + 0.12 * pow(cosMoon, 400.0)) / SKY_SEEN;
                    // Wilderness: and the stars and the Milky Way, as `sky.shader` draws them,
                    // turned about the pole; the ripples set them shimmering.
                    if (properties.night > 0.001) {
                        let c = skyTurn(reflected, SKY_POLE, -properties.starTurn);
                        var night = skyStars(c, 160.0, 0.01, 0x1234u) + skyStars(c, 55.0, 0.012, 0x8765u) * 3.0;
                        let band = exp(-pow(dot(c, normalize(vec3f(0.3, 0.45, -0.84))), 2.0) * 22.0);
                        night += vec3f(0.55, 0.6, 0.75) * 0.012 * band * skyHaze(c * 3.0);
                        let clear = smoothstep(-0.02, 0.2, reflected.y) * (1.0 - 0.8 * moonUp * pow(cosMoon, 24.0));
                        sky += night * properties.night * clear;
                    }
                    // FlowingWater ships a unit direction for the sun.
                    let sun = properties.sunDirection;
                    let daylight = smoothstep(-0.12, 0.22, sun.y);
                    var highlight = pow(clamp(dot(reflected, sun), 0.0, 1.0), 105.0);
                    if (inSheet) {
                        // Clear moving water has a tighter highlight. Suspended air broadens it,
                        // most where the foam thickens.
                        let roughness = 0.12 + 0.09 * aeration + 0.14 * curtainFoam;
                        let a2 = roughness * roughness * roughness * roughness;
                        let lobe = clamp(0.5 / a2 - 0.5, 4.0, 20000.0);
                        let sheetGlint = pow(clamp(dot(reflected, sun), 0.0, 1.0), lobe)
                            * min((lobe + 2.0) / 107.0, 4.0);
                        highlight = mix(highlight, sheetGlint, sheetWeight);
                    } else if (fernRiver) {
                        // Wilderness: Fern River's highlight as plant_life's water's: the water's
                        // own lobe (roughness .105, cdf1655; was .17, b2c5f12) at its raised
                        // specular level, and the coat's sharper one (roughness .08) at its weight
                        // - each in the old highlight's terms, F0 .0204 - both widened by the
                        // wind's ripples too fine to draw here.
                        let cosSun = clamp(dot(reflected, sun), 0.0, 1.0);
                        let baseLobe = clamp(0.5 / (0.105 * 0.105 * 0.105 * 0.105 + rippleVariance) - 0.5, 4.0, 20000.0);
                        let coatLobe = clamp(0.5 / (0.08 * 0.08 * 0.08 * 0.08 + rippleVariance) - 0.5, 4.0, 20000.0);
                        highlight = 1.24 * (1.0 - 0.4 * 0.0204) * pow(cosSun, baseLobe) * min((baseLobe + 2.0) / 107.0, 4.0)
                            + 0.40 * pow(cosSun, coatLobe) * min((coatLobe + 2.0) / 107.0, 4.0);
                    } else if (properties.windRippleMode > 0.5) {
                        // Wilderness: the other waters' highlight as sharp as ever (a lobe of
                        // 105), widened by the wind's ripples too fine to draw here.
                        let a2 = 0.5 / 105.5 + rippleVariance;
                        let lobe = clamp(0.5 / a2 - 0.5, 4.0, 20000.0);
                        highlight = pow(clamp(dot(reflected, sun), 0.0, 1.0), lobe) * min((lobe + 2.0) / 107.0, 4.0);
                    }
                    highlight *= smoothstep(0.015, 0.16, sun.y)
                               * mix(0.45 + 0.55 * broadWeight, 1.0, junctionWeight);
                    // Wilderness: under a forest, most of what the water mirrors is trees and banks:
                    // where the trace below misses them, less of the sky.
                    // (The sky's colours already dim with the day.)
                    // (Not the falls: hanging off the open cliff, their sheet sees the whole sky -
                    // more of it the further down, starting from the river's own at the lip, so
                    // the water going over it shades as one with the water before it.)
                    let skySeen = mix(SKY_SEEN, 1.0, smoothstep(0.0, 0.5, aeration));
                    var reflectedScene = sky * skySeen;
                    // Wilderness: the scenery mirrored at every angle, not only grazing ones - the
                    // fresnel term below still decides how much of it shows.
                    let reflectionBudget = clamp(properties.reflectionWeight, 0.0, 1.0)
                        * (1.0 - smoothstep(12.0, 24.0, eyeDistance));
                    if (reflectionBudget > 0.0 && reflected.y > 0.015) {
                        let hit = traceReflection(worldPosition, reflected);
                        reflectedScene = mix(reflectedScene, hit.rgb, hit.a * reflectionBudget);
                    }
                    // Wilderness: the moon's glint, as the sun's; and the light in the player's hand
                    // shining back off the ripples (Blinn's, normalised, at the water's fresnel),
                    // within its beam and its reach.
                    let moonGlint = pow(cosMoon, 105.0) * moonUp;
                    var lampGlint = vec3f(0.0);
                    for (var i = 0; i < min(properties.lampCount, 8); i += 1) {
                        let place = properties.lampPlaces[i];
                        let color = properties.lampColors[i];
                        let aim = properties.lampAims[i];
                        let toLamp = place.xyz - worldPosition;
                        let lampDistance = max(length(toLamp), 0.05);
                        if (lampDistance >= place.w) { continue; }
                        let towardLamp = toLamp / lampDistance;
                        var aimed = 1.0;
                        if (aim.w > -0.999) {
                            aimed = smoothstep(aim.w, color.w, dot(-towardLamp, aim.xyz));
                        }
                        let reach = 1.0 - pow(lampDistance / place.w, 2.0);
                        let halfway = normalize(towardLamp + viewDir);
                        let facing = max(dot(normal, halfway), 0.0);
                        let lampSchlick = pow(1.0 - clamp(dot(viewDir, halfway), 0.0, 1.0), 5.0);
                        // (Fern River's coat over its water, as above.)
                        let lampCoat = select(0.0, 0.40 * (0.0204 + 0.9796 * lampSchlick), fernRiver);
                        let lampFresnel = (baseF0 + (1.0 - baseF0) * lampSchlick) * (1.0 - lampCoat) + lampCoat;
                        lampGlint += color.rgb * aimed * reach * reach * lampFresnel
                            * (16.0 * pow(facing, 400.0) + 2.7 * pow(facing, 60.0));
                    }
                    let glints = vec3f(1.0, 0.88, 0.67) * highlight * 0.15 + moonColor * moonGlint * 0.15 + lampGlint;
                    let reflection = reflectedScene * fresnel + glints;

                    var absorption = 1.0 - exp(-1.18 * pathLength);
                    // Wilderness: the water's own colour, and its foam's, lit as the renderer lights a
                    // surface, its colour over pi: as bright as the loam beside it.
                    let surfaceLight = 1.0 / 3.14159265;
                    var body = mix(vec3f(0.088, 0.103, 0.060), vec3f(0.019, 0.062, 0.054), absorption) * mix(0.22, 1.0, daylight) * surfaceLight;
                    // Wilderness: plant_life's depth tint, where its water is drawn as plant_life's.
                    var tint = vec3f(1.0);
                    if (properties.depthTint > 0.5) {
                        if (properties.depthTint < 1.5) {
                            let deep = clamp(bedDepth / 1.45, 0.0, 1.0);
                            let shallow = 1.0 - deep * deep * (3.0 - 2.0 * deep);
                            let upperTint = vec3f(0.018 + 0.107 * shallow, 0.075 + 0.061 * shallow, 0.076 + 0.018 * shallow);
                            let poolTint = vec3f(0.013, 0.056, 0.053);
                            tint = mix(upperTint, poolTint, quietWater * (1.0 - shallow) * 0.78);
                        } else {
                            let shallow = pow(1.0 - clamp(bedDepth / 1.35, 0.0, 1.0), 1.6);
                            // (plant_life b2c5f12's muted blue-green, varying a little along it.)
                            let variation = 0.004 * sin(1.3 * worldPosition.z - 0.41 * worldPosition.x);
                            tint = vec3f(0.025 + 0.090 * shallow, 0.061 + 0.068 * shallow, 0.078 + 0.037 * shallow) + variation;
                        }
                        // What it does not let through, it scatters as a surface its colour does.
                        body = tint * mix(0.22, 1.0, daylight) * surfaceLight;
                    }
                    // plant_life 3a2013a's opacity by depth, `water_opacity`: shallow edges show
                    // their gravel, the deep channel hides it. Of the depth measured here (plant_life
                    // bakes it from the depth straight down, for renderers that cannot measure it);
                    // over the drop, of the depth carried over the lip, thinning as the sheet speeds
                    // up; and the falling water's air covering most of what is left.
                    let levelDepth = sceneGap * clamp(abs(viewDir.y), 0.12, 1.0);
                    let fallen = sqrt(clamp(fallingDepth / max(properties.fallsFrame.z, 0.01), 0.0, 1.0));
                    // (The depth over the lip across it: this upper river's, which is still half
                    // as deep at its steep banks as in its middle (plant_life's pinches out to
                    // nothing there, and a curtain that thin at its edges showed only its side
                    // walls, as lines apart from it); then the curtain's own thickness, as
                    // plant_life 10e5c31 measures it off the geometry: once airborne, the flanks
                    // taking their depth from further in, and the flow kept as it speeds up.)
                    // (Across it as wide as it has spread by here.)
                    let spreadWidth = properties.fallsFrame.w * (1.0 + properties.fallsSpread * fallen * fallen * fallen * fallen);
                    let acrossLip = clamp(2.0 * acrossFall / max(spreadWidth, 0.01), -1.0, 1.0);
                    let acrossSq = acrossLip * acrossLip;
                    let acrossDepth = acrossLip - acrossLip * acrossSq * acrossSq * acrossSq * 0.46 * smoothstep(0.0, 0.14, fallen);
                    let lipHere = properties.lipDepth * (1.0 - 0.5 * acrossDepth * acrossDepth);
                    let speedUp = properties.fallsLaunch * fallen;
                    let sheetDepth = max(lipHere / sqrt(1.0 + speedUp * speedUp), 0.018);
                    var coverage = 1.0 - 0.97 * exp(-2.8 * mix(levelDepth, sheetDepth, sheetWeight));
                    coverage += (1.0 - coverage) * aeration * 0.72 * fallMask;
                    if (properties.depthTint > 0.5) {
                        absorption = coverage;
                    }

                    // Foam is a shallow contact effect. Keep the deep channel clear.
                    // Wilderness: the patches crossfaded with the waves' two copies.
                    let patchesA = 0.53 + 0.25 * sin(wa.roll * 2.0 + 0.55 * sin(wa.ripple)) + 0.19 * sin(wa.grain - wa.roll);
                    let patchesB = 0.53 + 0.25 * sin(wb.roll * 2.0 + 0.55 * sin(wb.ripple)) + 0.19 * sin(wb.grain - wb.roll);
                    var foam = 0.0;
                    if (bedDepth > 0.012 && bedDepth < 0.24 && properties.foamStrength > 0.0) {
                        let channelPatches = mix(patchesB, patchesA, weightA);
                        var patches = channelPatches;
                        if (junctionWeight > 0.0) {
                            patches = mix(channelPatches,
                                0.52 + 0.22 * sin(commonA) + 0.14 * sin(commonB), junctionWeight);
                        }
                        let band = smoothstep(0.012, 0.045, bedDepth)
                                   * (1.0 - smoothstep(0.082, 0.24, bedDepth));
                        // Twisted filaments break contacts into small patches and reveal water between them.
                        // Wilderness: crossfaded with the waves' two copies.
                        let filamentA = 0.5 + 0.5 * sin(2.3 * wa.ripple + 0.75 * sin(wa.grain)
                            + dot(worldPosition.xz, vec2f(2.8, -4.1)));
                        let filamentB = 0.5 + 0.5 * sin(2.3 * wb.ripple + 0.75 * sin(wb.grain)
                            + dot(worldPosition.xz, vec2f(2.8, -4.1)));
                        let filament = mix(filamentB, filamentA, weightA);
                        let bubbles = 0.5 + 0.5 * sin(capillaryA + 0.8 * sin(capillaryB));
                        let channelDetail = mix(0.62, filament * (0.58 + 0.42 * bubbles), capillaryWeight);
                        let detail = mix(channelDetail, 0.65, junctionWeight);
                        foam = band * smoothstep(0.51, 0.89, patches) * detail
                             * mix(0.30 + 0.70 * fineWeight, 0.65, junctionWeight) * properties.foamStrength;
                    }
                    // Wilderness: white water where it falls steeply.
                    let whiteWater = smoothstep(0.08, 0.2, fall) * 0.35;
                    foam = max(foam, whiteWater * smoothstep(0.80, 0.97, mix(patchesB, patchesA, weightA)) * fineWeight * properties.foamStrength);
                    // Convert premultiplied terms to the forward pass's straight-alpha blend.
                    let bodyWeight = absorption * (1.0 - fresnel);
                    // Wilderness: every glint, not only the sun's.
                    let glinting = max(glints.r, max(glints.g, glints.b));
                    var alpha = clamp((bodyWeight + fresnel + 0.23 * glinting) * contact, 0.0, 1.0);
                    var premultiplied = (body * bodyWeight + reflection) * contact;
                    // Fade refraction before distant or deep water would hide the riverbed.
                    let refraction = clamp(properties.sceneColorWeight, 0.0, 1.0)
                        * smoothstep(0.02, 0.10, pathLength)
                        * (1.0 - smoothstep(1.6, 3.6, pathLength))
                        * mix(1.0 - smoothstep(28.0, 58.0, eyeDistance), 1.0, sheetWeight)
                        * (1.0 - smoothstep(0.65, 0.95, fresnel));
                    if (refraction > 0.0) {
                        let size = vec2f(textureDimensions(fyrox_sceneColor_tex, 0));
                        let screen = fragCoord.xy / size;
                        let incident = -viewDir;
                        let transmitted = refract(incident, normal, 1.0 / 1.333);
                        let surfaceClip = fyrox_cameraData.viewProjectionMatrix * vec4f(worldPosition, 1.0);
                        // (Through falling water, on to what is behind it: the sheet bends the
                        // view of it by its ripples.)
                        let travel = min(mix(pathLength, sceneGap, sheetWeight), 2.4);
                        let targetClip = fyrox_cameraData.viewProjectionMatrix
                            * vec4f(worldPosition + transmitted * travel, 1.0);
                        var sampleUv = screen;
                        if (targetClip.w > 0.001 && surfaceClip.w > 0.001) {
                            let projectionOffset = (targetClip.xy / targetClip.w
                                - surfaceClip.xy / surfaceClip.w) * vec2f(0.5, -0.5);
                            let offset = clamp(projectionOffset, vec2f(-0.04), vec2f(0.04));
                            // Wilderness: the bed wobbles under shallow water too (plant_life's
                            // ramp, 0.04 to 0.32 m, left a stream's bed all but still).
                            let candidate = screen + offset * mix(0.45, 1.0, smoothstep(0.04, 0.32, pathLength));
                            if (all(candidate > vec2f(0.001)) && all(candidate < vec2f(0.999))) {
                                let candidateDepth = textureLoad(fyrox_sceneDepth_tex, vec2i(candidate * size), 0);
                                let clearance = linearDepth(candidateDepth) - fragmentDepth;
                                sampleUv = mix(screen, candidate, smoothstep(0.025, 0.14, clearance));
                            }
                        }
                        var bed = textureSampleLevel(fyrox_sceneColor_tex, fyrox_sceneColor_samp, sampleUv, 0.0).rgb;
                        // Modulate the existing bed sample with faint, moving caustics.
                        let causticWeight = daylight * fineWeight
                            * smoothstep(0.05, 0.13, bedDepth) * (1.0 - smoothstep(0.25, 0.65, bedDepth));
                        if (causticWeight > 0.0) {
                            // Wilderness: crossfaded with the waves' two copies.
                            let channelCrest = mix(0.5 + 0.5 * sin(wb.ripple + 0.6 * sin(wb.roll)),
                                                   0.5 + 0.5 * sin(wa.ripple + 0.6 * sin(wa.roll)), weightA);
                            let sharedCrest = 0.5 + 0.5 * sin(commonA + 0.6 * sin(commonB));
                            let crest = mix(channelCrest, sharedCrest, junctionWeight);
                            let fold = mix(0.73 + 0.27 * sin(wb.roll - wb.ripple),
                                           0.73 + 0.27 * sin(wa.roll - wa.ripple), weightA);
                            let ridge = crest * crest * mix(fold, 0.86, junctionWeight);
                            bed *= 1.0 + causticWeight * (0.24 * ridge * ridge - 0.047);
                        }
                        // Wilderness: a bed under water is wet - darker, and a little green
                        // from what grows on its stones - so that even a few centimeters of
                        // clear water show where they lie, as a stream's do.
                        bed *= mix(WET_BED, vec3f(1.0), sheetWeight);
                        var transmission = exp(-properties.extinction * pathLength);
                        var inScatter = body * (vec3f(1.0) - transmission);
                        if (properties.depthTint > 0.5) {
                            // plant_life's Principled water (its `configure_water_preview`): as
                            // much of the light through as its opacity leaves, tinted by its base
                            // colour; the rest its colour, scattered. A falling sheet's light
                            // through it is untinted, clear water's (Wilderness).
                            // Blend smoothly as the surface turns away from the bed.
                            let clear = 1.0 - coverage;
                            inScatter = body * mix(vec3f(coverage), vec3f(1.0) - clear * transmission, sheetWeight);
                            transmission = clear * mix(tint, transmission, sheetWeight);
                        }
                        let throughWater = (bed * transmission + inScatter) * (1.0 - fresnel);
                        premultiplied = mix(premultiplied, (throughWater + reflection) * contact, refraction);
                        alpha = mix(alpha, contact, refraction);
                    }
                    premultiplied = mix(premultiplied, vec3f(0.68, 0.76, 0.68) * mix(0.16, 1.0, daylight) * surfaceLight, foam);
                    alpha = mix(alpha, 1.0, foam);
                    let impactWhite = vec3f(0.87, 0.94, 0.92) * mix(0.16, 1.0, daylight) * surfaceLight;
                    premultiplied = mix(premultiplied, impactWhite, impactFoam);
                    alpha = mix(alpha, 1.0, impactFoam);
                    if (aeration > 0.0) {
                        // Air entrained downstream of the crest scatters light before the foam
                        // is dense enough to hide the reflected and refracted water.
                        let whitewater = mix(vec3f(0.28, 0.38, 0.40), vec3f(0.91, 0.94, 0.93), aeration);
                        let scattered = (0.38 - 0.16 * aeration) * aeration
                            * mix(0.80, 1.12, streakWeight);
                        premultiplied = mix(premultiplied, whitewater * mix(0.16, 1.0, daylight) * surfaceLight, scattered);
                        alpha = mix(alpha, 1.0, scattered);
                    }
                    premultiplied = mix(premultiplied, vec3f(0.91, 0.96, 0.95) * mix(0.16, 1.0, daylight) * surfaceLight, curtainFoam);
                    alpha = mix(alpha, 1.0, curtainFoam);

                    // Wilderness: hazed as the fog pass would have.
                    let hazeReach = max(eyeDistance - properties.hazeStart, 0.0);
                    let above = max(0.5 * (worldPosition.y + fyrox_cameraData.position.y) - properties.hazeBase, 0.0);
                    let haze = 1.0 - exp(-properties.hazeDensity * exp(-properties.hazeFalloff * above) * hazeReach);
                    var straight = mix(premultiplied / max(alpha, 0.001), properties.hazeColor, haze);
                    // Wilderness: seen through the falls' mist, where it lies in it or behind it.
                    let mistJitter = fract(sin(dot(fragCoord.xy, vec2f(12.9898, 78.233))) * 43758.547 + properties.mistTime * 7.31);
                    let misted = mistThrough(fyrox_cameraData.position, worldPosition, mistJitter);
                    straight = mix(vec3f(0.87, 0.94, 0.96) * properties.mistLight, straight, misted);
                    return vec4f(straight, mix(alpha, 1.0, haze * contact) * holding);
                }
               "#,
        )
    ],
)
