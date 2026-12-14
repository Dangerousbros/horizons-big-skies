//! Offscreen frames of Big Skies' pass in the pack, without the game: Ranges' map read through its own reader, handed to
//! Big Skies by its bridge (as the window's tick does), Big Skies' own code run headless on its SDK (ticks, its fog,
//! steam and haze written into its pass's data), and its post pass drawn by the game's own `ModPost` over a stand-in
//! scene: the depth and a plain shaded colour of Ranges' ground, raycast from the place's heights.
//!
//!     python tools/build_modpack.py --frames DIR      (staged into crates/native-game/examples)
//!
//! Rough by design: the stand-in has no blocks, trees or water shading, and the game's own sky, clouds and fog are
//! absent (Big Skies draws its own over them anyway). The frames show the pass's fog, plumes and haze sit where the
//! land says, not that they look finished.
use horizon_client::game::ranges_glue::map as continents;
use horizon_client::mod_api::{Host, NativeClock, NativePlayer, wgpu};
use horizon_client_render::{camera, skies_post::{FrameUniform, ModPost}};
use horizon_skies::horizon_sdk::{__host as host, game as g, world};
use mod_0 as ranges;
use mod_1 as big_skies;
use std::sync::Arc;
use std::time::{Duration, Instant};

const SEED: i64 = 20261112;
const SIZE: [u32; 2] = [768, 432];
const FOV: f32 = 70.0;
const FAR: f32 = 3000.0;
/// How far the stand-in ground reaches round the eye (blocks), and its grid.
const REACH: f32 = 1400.0;
const STEP: f32 = 4.0;

struct Scene {
    name: &'static str,
    /// x y z yaw pitch, as go.cmd places it
    at: [f32; 5],
    day_time: u64,
    commands: &'static [&'static str],
    /// Ranges' land handed to the sky (false: the sky alone, as on a vanilla world)
    land: bool,
    /// The biome the stand-in server answers Big Skies' climate reads with: name, temperature, downfall
    biome: (&'static str, f32, f32),
    /// Ticks the clock then runs on after the commands, the weather with it (a new world's first minutes), before
    /// the frame is drawn at `day_time + run`
    run: u64,
}

const SCENES: &[Scene] = &[
    Scene { name: "valley-fog-trough", at: [1000.0, 108.0, -2200.0, 90.0, 18.0], day_time: 23350, commands: &["clear", "fog"], land: true, biome: ("minecraft:taiga", 0.25, 0.8), run: 0 },
    Scene { name: "valley-fog-without-ranges", at: [1000.0, 108.0, -2200.0, 90.0, 18.0], day_time: 23350, commands: &["clear", "fog"], land: false, biome: ("minecraft:taiga", 0.25, 0.8), run: 0 },
    Scene { name: "steam-plume-geyser", at: [-2290.0, 112.0, -870.0, 36.0, 15.0], day_time: 5000, commands: &["clear"], land: true, biome: ("minecraft:plains", 0.8, 0.4), run: 0 },
    // a new world's sky as the weather leaves it (no command but `reset`, which seeds a fresh sky as a first run
    // does): a minute in, four, eight and twelve
    Scene { name: "new-world-1min", at: [-2290.0, 150.0, -870.0, 210.0, -7.0], day_time: 0, commands: &["reset"], land: true, biome: ("minecraft:plains", 0.8, 0.4), run: 1200 },
    Scene { name: "new-world-4min", at: [-2290.0, 150.0, -870.0, 210.0, -7.0], day_time: 0, commands: &["reset"], land: true, biome: ("minecraft:plains", 0.8, 0.4), run: 4800 },
    Scene { name: "new-world-8min", at: [-2290.0, 150.0, -870.0, 210.0, -7.0], day_time: 0, commands: &["reset"], land: true, biome: ("minecraft:plains", 0.8, 0.4), run: 9600 },
    Scene { name: "new-world-12min", at: [-2290.0, 150.0, -870.0, 210.0, -7.0], day_time: 0, commands: &["reset"], land: true, biome: ("minecraft:plains", 0.8, 0.4), run: 14400 },
    Scene { name: "desert-haze", at: [5800.0, 124.0, 4000.0, 180.0, 4.0], day_time: 6500, commands: &["clear"], land: true, biome: ("minecraft:desert", 2.0, 0.0), run: 0 },
];

/// The game as the bridge sees it: the player and the clock; the geysers' sulfur says they erupt.
struct Game {
    at: [f32; 5],
    game_time: i64,
    day_time: i64,
}

impl Host for Game {
    fn window(&self) -> bool {
        true
    }
    fn player(&self) -> Option<NativePlayer> {
        let [x, y, z, yaw, pitch] = self.at;
        Some(NativePlayer { x: x.into(), y: y.into(), z: z.into(), yaw, pitch, dimension: "minecraft:overworld" })
    }
    fn clock(&self) -> Option<NativeClock> {
        Some(NativeClock { game_time: self.game_time, day_time: self.day_time })
    }
    fn block_property(&self, _pos: [i32; 3], key: &str) -> Option<String> {
        (key == "potent_sulfur_state").then(|| "erupting".to_string())
    }
}

/// What the game's world generation does as a player arrives: it builds the map's tiles under the land round them.
/// Ranges' reader builds none and reads only those built (docs/modpack-synergy.md, section 6), so a test without a
/// game builds them itself, on its own thread, before it asks: every tile within `reach` blocks of x z.
fn worldgen_round(x: f64, z: f64, reach: f64) {
    let map = horizon_client::game::ranges_glue::map::world(SEED);
    // (a lattice finer than a tile, 16384 blocks, past the reach by more than the map's warp moves a point)
    let r = reach + 1000.0;
    let steps = (2.0 * r / 2048.0).ceil() as i32;
    for j in 0..=steps {
        for i in 0..=steps {
            let (u, v) = (x - r + f64::from(i) * 2048.0, z - r + f64::from(j) * 2048.0);
            map.cached_column(u.min(x + r) as i32, v.min(z + r) as i32);
        }
    }
}

fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("the folder for the frames"));
    std::fs::create_dir_all(&out).unwrap();
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = pollster::block_on(instance.request_adapter(&Default::default())).expect("a GPU");
    println!("drawn on {}", adapter.get_info().name);
    let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let mut post = ModPost::new(&device, format);
    let depth_writer = DepthWriter::new(&device);

    host::with(|s| {
        s.id = "big_skies".to_owned();
        s.name = "Big Skies".to_owned();
        s.data_dir = std::env::temp_dir().join("skies-frames-data");
        // (the world the frames are drawn in, as the glue learns it from the server half: one, begun afresh each run)
        let world = std::env::temp_dir().join("skies-frames-world");
        let _ = std::fs::remove_dir_all(&world);
        s.world = Some(("00000000f4a3e500".to_owned(), world));
    });
    (horizon_skies::__EXPORTS.init)().expect("Big Skies starts");
    let mut ticks = 0u64;
    for scene in SCENES {
        let started = Instant::now();
        ranges::__test_seed(scene.land.then_some(SEED));
        if scene.land {
            // (the senses' 4.6 km and the floors' 8 km grid; the climate's cells further out stay the biomes' where
            // no tile is built, as in the game until it builds them)
            worldgen_round(f64::from(scene.at[0]), f64::from(scene.at[2]), 6000.0);
        }
        let mut game = Game { at: scene.at, game_time: 20 * 4000 + ticks as i64, day_time: scene.day_time as i64 };
        let mut tick = |game: &mut Game, ticks: &mut u64| {
            let [x, y, z, yaw, pitch] = game.at;
            host::with(|s| {
                s.snapshot = host::Snapshot {
                    player: Some(g::Player { x: x.into(), y: y.into(), z: z.into(), yaw, pitch, health: 20.0, food: 20, dimension: "minecraft:overworld".into() }),
                    clock: Some(g::Clock { game_time: game.game_time as u64, day_time: game.day_time as u64 }),
                    ..host::Snapshot::default()
                };
            });
            *ticks += 1;
            (horizon_skies::__EXPORTS.tick)(*ticks);
            big_skies::__feed(game);
            (horizon_skies::__EXPORTS.frame)(0.05);
            // (the server half's answer to the mod's climate reads, as the glue gives it: one biome all round)
            let biome = scene.biome;
            host::with(|s| {
                for o in std::mem::take(&mut s.out) {
                    if let host::Output::Climate { tag, columns } = o {
                        s.climate.push(world::BiomeClimate {
                            tag,
                            biomes: vec![biome.0.to_string()],
                            temperatures: vec![biome.1],
                            downfalls: vec![biome.2],
                            columns: vec![Some(0); columns.len()],
                        });
                    }
                }
            });
            game.game_time += 1;
            game.day_time += 1;
        };
        tick(&mut game, &mut ticks);
        for c in scene.commands {
            let said = (horizon_skies::__EXPORTS.command)("skies", c);
            println!("  /skies {c}: {said:?}");
        }
        // (the land's grids come from Ranges' own thread: wait for them, then let the sky settle on them)
        if scene.land {
            let wait = Instant::now();
            // (the place and the floors first; the climate grid once the mod has its biomes' answer, if it comes)
            while !world::with_land(|l| l.here.is_some() && l.floors.is_some() && (l.climate.is_some() || wait.elapsed() > Duration::from_secs(240))) {
                tick(&mut game, &mut ticks);
                game.day_time = scene.day_time as i64;
                assert!(wait.elapsed() < Duration::from_secs(600), "{}: no land from Ranges", scene.name);
                std::thread::sleep(Duration::from_millis(20));
            }
        }
        for _ in 0..scene.run {
            tick(&mut game, &mut ticks);
        }
        let day_time = scene.day_time + scene.run;
        for _ in 0..400 {
            tick(&mut game, &mut ticks);
            game.day_time = day_time as i64;
        }
        let (source, params, data) = host::with(|s| (s.post_source.clone(), s.post_params, s.post_data.clone()));
        let (Some((source, version)), Some(params)) = (source, params) else {
            panic!("{}: Big Skies gave no pass", scene.name);
        };
        let land = world::with_land(|l| (l.here.is_some(), l.vents.len(), l.floors.is_some(), l.climate.is_some()));
        let status = (horizon_skies::__EXPORTS.command)("skies", "status");
        println!("  /skies status: {status:?}");
        println!("{}: land here {} vents {} floors {} climate {} ({:.0} s)", scene.name, land.0, land.1, land.2, land.3, started.elapsed().as_secs_f32());
        assert!(post.prepare(&device, version, &source, false), "{}: the pass does not build", scene.name);
        post.set_data(&device, &queue, data.as_ref().map(|(d, v)| (&d[..], *v)));

        // the stand-in scene: Ranges' ground round the eye
        let [x, y, z, yaw, pitch] = scene.at;
        let view = camera::view_matrix(yaw, pitch);
        let aspect = SIZE[0] as f32 / SIZE[1] as f32;
        let projection = glam::Mat4::perspective_rh(FOV.to_radians(), aspect, FAR, 0.05);
        let day = (day_time % 24000) as f32 / 24000.0;
        let sun_angle = celestial(day_time) * std::f32::consts::TAU;
        let sun = glam::Vec3::new(0.0, sun_angle.cos(), -sun_angle.sin());
        let ground = Ground::read(x, z);
        let (color, depth) = ground.draw([x, y, z], view, projection, sun);
        let color_tex = texture(&device, format, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::COPY_SRC);
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: &color_tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            &color,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE[0] * 4), rows_per_image: Some(SIZE[1]) },
            wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
        );
        let depth_tex = depth_writer.write(&device, &queue, &depth);
        let target = texture(&device, format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let uniform = FrameUniform {
            view: view.to_cols_array_2d(),
            projection: projection.to_cols_array_2d(),
            inverse_view: view.inverse().to_cols_array_2d(),
            inverse_projection: projection.inverse().to_cols_array_2d(),
            camera_position: [x, y + 1.62, z, 0.0],
            time: [0.0, 0.0, day, 0.0],
            sun: [sun.x, sun.y, sun.z, sun_angle],
            sky_color: [0.47, 0.65, 1.0, 1.0],
            fog_color: [0.75, 0.84, 1.0, 1.0],
            view_params: [0.05, FAR, 512.0, FOV.to_radians()],
            mod_params: std::array::from_fn(|i| std::array::from_fn(|j| params[i * 4 + j])),
            ..FrameUniform::default()
        };
        let mut encoder = device.create_command_encoder(&Default::default());
        let color_view = color_tex.create_view(&Default::default());
        let depth_view = depth_tex.create_view(&Default::default());
        let target_view = target.create_view(&Default::default());
        post.run(&device, &queue, &mut encoder, &color_view, &depth_view, SIZE, uniform, &target_view);
        queue.submit([encoder.finish()]);
        save(&device, &queue, &color_tex, &out.join(format!("{}-scene.png", scene.name)));
        save(&device, &queue, &target, &out.join(format!("{}.png", scene.name)));
        println!("  wrote {}", out.join(format!("{}.png", scene.name)).display());
    }
}

/// Vanilla's celestial angle (a turn, 0 at noon).
fn celestial(day_time: u64) -> f32 {
    let f = ((day_time % 24000) as f32 / 24000.0 - 0.25).rem_euclid(1.0);
    let e = 0.5 - (f * std::f32::consts::PI).cos() / 2.0;
    (f * 2.0 + e) / 3.0
}

fn texture(device: &wgpu::Device, format: wgpu::TextureFormat, usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
    })
}

fn save(device: &wgpu::Device, queue: &wgpu::Queue, tex: &wgpu::Texture, path: &std::path::Path) {
    let padded = (SIZE[0] * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(padded * SIZE[1]),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(SIZE[1]) } },
        wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
    device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
    let data = buffer.slice(..).get_mapped_range().unwrap();
    let mut rgba = Vec::with_capacity((SIZE[0] * SIZE[1] * 4) as usize);
    for row in data.chunks(padded as usize) {
        rgba.extend_from_slice(&row[..SIZE[0] as usize * 4]);
    }
    let file = std::io::BufWriter::new(std::fs::File::create(path).unwrap());
    let mut enc = png::Encoder::new(file, SIZE[0], SIZE[1]);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header().unwrap().write_image_data(&rgba).unwrap();
}

/// Writes a depth picture (reversed Z, as the game's) from a buffer of depths, through a pass of its own (a depth
/// texture can't be written directly).
struct DepthWriter {
    pipeline: wgpu::RenderPipeline,
}

impl DepthWriter {
    fn new(device: &wgpu::Device) -> Self {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(
                "@group(0) @binding(0) var<storage, read> depths: array<f32>;
                 @vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
                     let c = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
                     return vec4<f32>(c * 2.0 - 1.0, 0.0, 1.0);
                 }
                 struct Out { @builtin(frag_depth) depth: f32 }
                 @fragment fn fs(@builtin(position) p: vec4<f32>) -> Out {
                     var o: Out;
                     o.depth = depths[u32(p.y) * WIDTHu + u32(p.x)];
                     return o;
                 }"
                .replace("WIDTH", &SIZE[0].to_string())
                .into(),
            ),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("stand-in depth"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs"), compilation_options: Default::default(), targets: &[] }),
            multiview_mask: None,
            cache: None,
        });
        Self { pipeline }
    }

    fn write(&self, device: &wgpu::Device, queue: &wgpu::Queue, depths: &[f32]) -> wgpu::Texture {
        use wgpu::util::DeviceExt;
        let buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(depths),
            usage: wgpu::BufferUsages::STORAGE,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() }],
        });
        let tex = texture(device, wgpu::TextureFormat::Depth32Float, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let view = tex.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        queue.submit([encoder.finish()]);
        tex
    }
}

/// Ranges' ground round a place: the surface (water's where it lies over the ground) and whether it is water, on a
/// grid of STEP blocks.
struct Ground {
    corner: [f32; 2],
    n: usize,
    height: Vec<f32>,
    water: Vec<bool>,
    arid: f32,
}

impl Ground {
    fn read(x: f32, z: f32) -> Self {
        let world = continents::world(SEED);
        let n = (2.0 * REACH / STEP) as usize + 1;
        let corner = [x - REACH, z - REACH];
        let rows: Vec<Vec<(f32, bool)>> = std::thread::scope(|s| {
            let threads = 12;
            let jobs: Vec<_> = (0..threads)
                .map(|t| {
                    let world = Arc::clone(&world);
                    s.spawn(move || {
                        let mut rows = Vec::new();
                        for j in (t..n).step_by(threads) {
                            let row: Vec<(f32, bool)> = (0..n)
                                .map(|i| {
                                    let c = world.cached_column((corner[0] + i as f32 * STEP) as i32, (corner[1] + j as f32 * STEP) as i32);
                                    let sea = c.ground < 63.0 && c.water <= c.ground;
                                    if sea {
                                        (63.0, true)
                                    } else if c.water > c.ground + 0.2 {
                                        (c.water, true)
                                    } else {
                                        (c.ground, false)
                                    }
                                })
                                .collect();
                            rows.push((j, row));
                        }
                        rows
                    })
                })
                .collect();
            let mut all: Vec<(usize, Vec<(f32, bool)>)> = jobs.into_iter().flat_map(|j| j.join().unwrap()).collect();
            all.sort_by_key(|r| r.0);
            all.into_iter().map(|r| r.1).collect()
        });
        let height = rows.iter().flatten().map(|c| c.0).collect();
        let water = rows.iter().flatten().map(|c| c.1).collect();
        let arid = ranges::senses(x.into(), z.into()).map_or(-1.0, |s| s.aridity);
        Self { corner, n, height, water, arid }
    }

    fn at(&self, x: f32, z: f32) -> Option<(f32, bool)> {
        let (fi, fj) = ((x - self.corner[0]) / STEP, (z - self.corner[1]) / STEP);
        if fi < 0.0 || fj < 0.0 || fi >= (self.n - 1) as f32 || fj >= (self.n - 1) as f32 {
            return None;
        }
        let (i, j) = (fi as usize, fj as usize);
        let (u, v) = (fi.fract(), fj.fract());
        let h = |i: usize, j: usize| self.height[j * self.n + i];
        let top = h(i, j) * (1.0 - u) + h(i + 1, j) * u;
        let bot = h(i, j + 1) * (1.0 - u) + h(i + 1, j + 1) * u;
        Some((top * (1.0 - v) + bot * v, self.water[(j + v.round() as usize) * self.n + i + u.round() as usize]))
    }

    /// The colour (sRGB bytes) and depth of each pixel.
    fn draw(&self, eye: [f32; 3], view: glam::Mat4, projection: glam::Mat4, sun: glam::Vec3) -> (Vec<u8>, Vec<f32>) {
        let eye = glam::Vec3::new(eye[0], eye[1] + 1.62, eye[2]);
        let (iv, ip) = (view.inverse(), projection.inverse());
        let vp = projection * view;
        let mut color = vec![0u8; (SIZE[0] * SIZE[1] * 4) as usize];
        let mut depth = vec![0f32; (SIZE[0] * SIZE[1]) as usize];
        for py in 0..SIZE[1] {
            for px in 0..SIZE[0] {
                let (u, v) = ((px as f32 + 0.5) / SIZE[0] as f32, (py as f32 + 0.5) / SIZE[1] as f32);
                let p = ip * glam::Vec4::new(u * 2.0 - 1.0, 1.0 - v * 2.0, 0.5, 1.0);
                let dir = iv.transform_vector3((p.truncate() / p.w).normalize()).normalize();
                let k = (py * SIZE[0] + px) as usize;
                // the sky: the game's own, plain
                let mut rgb = glam::Vec3::new(0.62, 0.74, 0.95).lerp(glam::Vec3::new(0.35, 0.52, 0.9), dir.y.max(0.0));
                let mut t = 0.5;
                let mut last = 0.0;
                while t < REACH {
                    let q = eye + dir * t;
                    let Some((h, wet)) = self.at(q.x, q.z) else { break };
                    if q.y <= h {
                        // (halve back to the surface)
                        let (mut a, mut b) = (last, t);
                        for _ in 0..8 {
                            let m = 0.5 * (a + b);
                            let qm = eye + dir * m;
                            if self.at(qm.x, qm.z).is_some_and(|(hm, _)| qm.y <= hm) {
                                b = m;
                            } else {
                                a = m;
                            }
                        }
                        let q = eye + dir * b;
                        let clip = vp * (dir * b).extend(1.0);
                        depth[k] = clip.z / clip.w;
                        let d = STEP;
                        let hx = self.at(q.x + d, q.z).map_or(h, |v| v.0) - self.at(q.x - d, q.z).map_or(h, |v| v.0);
                        let hz = self.at(q.x, q.z + d).map_or(h, |v| v.0) - self.at(q.x, q.z - d).map_or(h, |v| v.0);
                        let normal = glam::Vec3::new(-hx, 2.0 * d, -hz).normalize();
                        let slope = 1.0 - normal.y;
                        let base = if wet {
                            glam::Vec3::new(0.12, 0.24, 0.36)
                        } else if q.y > 240.0 {
                            glam::Vec3::new(0.9, 0.92, 0.95)
                        } else if slope > 0.35 {
                            glam::Vec3::new(0.42, 0.4, 0.37)
                        } else if self.arid > 0.0 {
                            glam::Vec3::new(0.78, 0.66, 0.46)
                        } else {
                            glam::Vec3::new(0.27, 0.45, 0.2)
                        };
                        let lit = 0.35 + 0.75 * normal.dot(sun).max(0.0);
                        rgb = base * lit;
                        break;
                    }
                    last = t;
                    t += (t * 0.006).max(0.5);
                }
                let srgb = |c: f32| (c.clamp(0.0, 1.0).powf(1.0 / 2.2) * 255.0) as u8;
                color[k * 4..k * 4 + 4].copy_from_slice(&[srgb(rgb.x), srgb(rgb.y), srgb(rgb.z), 255]);
            }
        }
        (color, depth)
    }
}
