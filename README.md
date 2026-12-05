# Wilderness

A first-person walk through a wild forest, built in Rust on the
[Hydroxus](https://github.com/d4140n-4h3-1/Hydroxus) engine (a Fyrox fork, `vulkan` branch,
wgpu backend only).

The world is Fern Falls, after plant_life's prototype: a plateau a hundred feet high with a
waterfall over its cliff into Fern River, and a forest round it grown from a seed - streams
traced downhill from their springs, ponds, some 2,000 trees and tens of thousands of plants on
the forest floor. The days go by, the seasons turn, the wind blows and the weather changes while
you walk.

## Features

- **Terrain and water** – Fern Falls: a plateau climbing from the west at a quarter grade to
  30.5 m, its stratified cliff (ledges, bluffs, and dipping faults that step its beds up and
  down; textured as plant_life's weathered stone with soil seams feathering into it through
  mineral dust and stone chips, lichen, moss and wet rock by the falls; vines on its upper face,
  fallen slabs at its foot) with a ledge path along its foot; Fern River, about 15 m wide and 4.2 m deep, its
  banks tapering into it, water-crowfoot and pondweed under its water, a ford at the plateau's
  low western end, gravel bars along its far shore with grass in broken patches and loose rocks
  half sunk in the gravel; the upper river crossing the plateau, 11.5 m
  wide and 6 m deep in a rounded trough between eroded banks, narrowing and shoaling through a
  quiet lip pool to 1.8 m at the falls' edge, where its own water rolls over the lip in a bowed
  curtain, smooth and clear at the crest (mirroring the sky at a grazing look) and foaming as it
  falls 30 m into Fern River, boulders standing in the water at its foot; spray thrown off the
  lip bouncing off rock, boulders and water; still
  pools in the plateau's and the riverbank's hollows, filled to where they would spill. Streams
  that rise at springs and join the river, and ponds; channels and banks carved after
  plant_life's tools.
  The water flows,
  refracts the bed beneath it, reflects the sky, lamps and moon, and ripples round rocks and
  your legs.
- **Forest** – eleven tree species (pine, Norway spruce, silver fir, European larch, silver
  birch, English oak, rowan, European beech, European aspen, common alder, white willow), alders
  and willows placed along the water; 19+ floor plants (wild garlic in the shade, water mint on
  the banks), grasses, granite rocks and fallen branches, laid out by habitat and streamed in
  around the player; a wild bee nest hanging from an oak's or beech's limb near the start.
- **The woodland cabin** – plant_life's hewn-log cabin on its fieldstone footing, a short walk
  from the start in a clearing levelled for it, its door open; walk in past the fireplace, under
  an oil lantern swinging lit from a tie beam.
- **Wind** – a wandering, gusting wind field drives each plant's baked morph targets through
  its own damped springs; a wind gauge in the bottom-left corner shows direction and Beaufort
  strength.
- **Day and seasons** – a 72-minute day (20× real time, as in Skyrim and Fallout 4) starting
  09:00 on 18 October, a sky with sun, moon, stars and the Milky Way; leaves come out, turn and fall, flowers bloom only in season.
- **Weather** – clear, rain or snow (after plant_life's Birch Glade presets); snow builds up on
  the ground and branches as it falls and melts once it stops.
- **Lighting** – the sun's shadows baked for every half hour of the day, with the leaves as they
  are, and ray traced near the player, where plants sway; soft shadows that see through gaps in
  the leaves; **Yoctite** (Nanite-style virtualized geometry) and **Candelite** (Lumen-style
  global illumination), with automatic fallbacks on hardware that can't run them; where Yoctite
  isn't drawing, trees and plants far off are swapped for plant_life's distance meshes.
- **Lights in hand** – a flashlight and a lantern for the night.
- **Sound** – footsteps on the forest floor and wading in water, spatial running water, and
  wind in the trees.

## Building and running

Requires a recent stable Rust toolchain (edition 2024) and a GPU with Vulkan support (on Linux
wgpu drives Vulkan). Ray-traced shadows and Candelite need hardware ray queries.

```sh
cargo run --release
```

The dev profile optimizes the engine fully and the game a little (`opt-level = 1`), so
`cargo run` is playable too, if slower.

## Controls

| Key | Action |
| --- | --- |
| Left click | Capture the mouse (look around) |
| Esc | Release the mouse |
| W A S D / arrow keys | Walk; in deep water, swim the way you look (look down to dive) |
| Shift | Run; swim harder |
| Space | Jump; swim up |
| F | Flashlight |
| L | Lantern |
| R | Next weather (clear → rain → snow) |
| `[` / `]` | One hour back / forward |
| `,` / `.` | One day back / forward |
| `-` / `=` | One week back / forward |
| P | Pause / resume the clock |

## Options

Set through environment variables, e.g. `WILDERNESS_SEED=7 WILDERNESS_WEATHER=snow cargo run --release`.

| Variable | Effect |
| --- | --- |
| `WILDERNESS_SEED=<n>` | Grow a different forest round Fern Falls (default 4430) |
| `WILDERNESS_FULLSCREEN=1` | Fill the screen (windowed by default) |
| `WILDERNESS_SPAWN=<x>,<z>` | Start at this point, in meters |
| `WILDERNESS_VIEW=<yaw>,<pitch>` | Start with the view turned so, in degrees |
| `WILDERNESS_DAY=<minutes>` | Length of a day; `0` stops the clock in the afternoon |
| `WILDERNESS_HOUR=<hour>` | Hour the day starts at (default 9) |
| `WILDERNESS_DATE=<month>-<day>` | Date it starts on (default `10-18`) |
| `WILDERNESS_WEATHER=clear\|rain\|snow` | Starting weather (default clear) |
| `WILDERNESS_SNOW_HOURS=<0-24>` | Hours of snow already fallen when starting in snow (default 12) |
| `WILDERNESS_RT=0` | Shadow maps instead of ray-traced shadows |
| `WILDERNESS_BAKED=0` | Trace the sun's shadows everywhere, instead of baking them and tracing only near the player |
| `WILDERNESS_HARD_SHADOWS=1` | Ray-traced shadows with sharp edges |
| `WILDERNESS_CANDELITE=0` | Yoctite only, no global illumination |
| `WILDERNESS_YOCTITE=0` | Neither Yoctite nor Candelite; the standard renderer draws |
| `WILDERNESS_YOCTITE_VIEW=1` | Show Yoctite's clusters (`cpu` chooses them on the CPU) |
| `WILDERNESS_CANDELITE_VIEW=1` | Show what Candelite's rays see (`lit` with light applied) |
| `WILDERNESS_WIND=0` | Still the wind |
| `WILDERNESS_FLOOR=0` | Leave the forest floor bare |
| `WILDERNESS_COVER=0` | Leave only the ground cover out |
| `WILDERNESS_GRASS=0` | Grow no grass |
| `WILDERNESS_STATS=1` | Log frame times and GPU pass timings |
| `WILDERNESS_VSYNC=0` | Don't wait for the screen |
| `WILDERNESS_BENCH=1` | Benchmark: stats on, no vsync, input ignored (`walk` walks straight on) |

## Project layout

| Path | Contents |
| --- | --- |
| `src/game.rs` | The plugin: scene setup, input, the frame loop |
| `src/terrain.rs`, `src/bed.rs` | Valley, river, streams, springs, ponds, channel beds |
| `src/water.rs`, `src/water.shader` | Water surfaces and their shading |
| `src/underwater.rs`, `src/underwater.shader` | The view from under the water (plant_life's river medium) |
| `src/grade.rs` | The camera's exposure, adapting to the light |
| `src/forest.rs` | Tree layout, waterside trees, trunk colliders |
| `src/floor.rs`, `src/grass.rs`, `src/litter.rs` | Forest floor plants, grass and fallen branches, streamed in chunks |
| `src/wind.rs` | Wind field and per-plant morph-target sway |
| `src/day.rs`, `src/sky.rs`, `src/sky.shader` | Time of day, sun and moon, sky |
| `src/seasons.rs` | Leaf colour and fall, flowering by date |
| `src/weather.rs`, `src/snow.rs`, `src/precipitation.shader` | Rain, snow and snow cover |
| `src/player.rs` | First-person capsule walker |
| `src/flashlight.rs`, `src/lantern.rs` | Lights in hand |
| `src/cabin.rs` | The woodland cabin, its levelled ground, and the lantern hanging in it |
| `src/bee_nest.rs` | plant_life's wild bee nest, hung under a limb near the start |
| `src/lod.rs` | Plants' levels of detail, for when Yoctite isn't drawing |
| `src/sound.rs` | Footsteps, water and wind audio |
| `src/hud.rs` | Wind gauge |
| `src/models.rs` | Model loading fix-ups (double-sided surfaces, morph textures) |
| `data/` | Trees, plants, rocks, ground, props and audio |
| `tools/bake_cabin.py` | Bakes plant_life's cabin and its procedural materials into a GLB (Blender) |
| `tools/plant_lods.py` | Exports plant_life's distance meshes beside the game's plant models (Blender) |

## Credits

Models, materials and environment presets come from the companion **plant_life** project.
Shallow-water footstep sounds are edited from
[Wading in Shallow Water by ryansitz](https://freesound.org/people/ryansitz/sounds/342932/)
(CC0 1.0); see `data/audio/water-footsteps-sources.md`.

## License

[MIT](LICENSE). Third-party audio keeps its own license (see Credits).
