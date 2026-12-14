//! Drawing the wilds, on the renderer's own hook (`world_drawn`): after the world and its post pass, before the
//! hand and the HUD. Three small passes over the world's picture:
//!
//! 1. heat shimmer, when the air calls for it (the picture read back a little out of place);
//! 2. the undergrowth, every plant an instance of two crossed quads sampling the game's own block textures (the
//!    player's resource packs included), lit by the ground it stands on: that light read once a frame for every plant
//!    by a small compute pass (light.wgsl) and kept from frame to frame, so it holds steady while things sway;
//! 3. the motes, every one a quad facing the camera (foam lying flat on the water), from the sheet sprites.rs draws;
//! 4. the waves, when they are on: running water's ripples, standing waves and foam over the game's own surface
//!    (river.wgsl), and still water drawn again as a moving surface of its own, the sea's swell shoaling, breaking
//!    and running up the beach (sea.wgsl), both from a map of the water round the player (water.rs). Nothing of the
//!    game's water changes: with the waves off nothing of theirs is drawn at all.
//!
//! The world's depth is read rather than attached (it may be smaller than the picture, when the world draws at a
//! lower resolution), and a depth buffer of the passes' own sorts the plants among themselves.
use crate::motes::Drawn;
use bytemuck::{Pod, Zeroable};
use horizon_client::mod_api::{RenderHooks, RenderNeedsEvent, WorldDrawnEvent, wgpu};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// A plant as the undergrowth's shader takes it (flora.wgsl's `Plant`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct Plant {
    /// The middle of its foot from the anchor, and its height in blocks.
    pub at: [f32; 4],
    /// Its tint, and how far it bends in the wind.
    pub tint: [u8; 4],
    /// Its ground in plain light.
    pub ground: [u8; 4],
    /// Its texture's layer, its turn about the vertical in radians, a number of its own (0 to 1), nothing.
    pub more: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Mote {
    at: [f32; 4],
    color: [f32; 4],
    more: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Globals {
    view_proj: [[f32; 4]; 4],
    inv_view_proj: [[f32; 4]; 4],
    anchor: [f32; 4],
    wind: [f32; 4],
    player: [f32; 4],
    screen: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    sun: [f32; 4],
    extra: [f32; 4],
    eye: [f32; 4],
}

/// What moves the water (render.rs's side of it; the map is `Frame::water`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sea {
    /// The wind over the water: the way it blows (x, z), how hard (0 to 1), and the storm (0 to 1).
    pub wind: [f32; 4],
    /// How strongly the sea's swell comes in, 0 to 1 (with none, any wide water still has a little).
    pub swell: f32,
    /// The foot of the nearest fall (x, y, z), how hard it falls (0 none), and its pool's radius.
    pub fall: [f64; 4],
    pub pool: f32,
    /// The camera under the water, and how far under its surface (blocks).
    pub under: bool,
    pub under_by: f32,
    /// The rain (0 to 1) and the cloud cover (0 clear to 1 overcast): rings on the water, a flat grey sky in it.
    pub rain: f32,
    pub cover: f32,
}

/// The wind in plants (wind.rs), render.rs's side of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Breeze {
    /// The setting: the undergrowth leans and sways in the gusts (flora.wgsl); off, it bends as it always has.
    pub on: bool,
    /// How far the gusts have travelled downwind, blocks (wind.rs `TRAVEL_WRAP`).
    pub travel: f32,
    /// The game's own leaf sprites for the sheet's leaf cells (sprites.rs `leaf_art`), and their version: written
    /// over the sheet when it changes.
    pub leaf_art: Option<(u64, Arc<Vec<u8>>)>,
}

pub const NO_BREEZE: Breeze = Breeze { on: false, travel: 0.0, leaf_art: None };

pub const CALM: Sea = Sea { wind: [1.0, 0.0, 0.0, 0.0], swell: 0.0, fall: [0.0; 4], pool: 0.0, under: false, under_by: 0.0, rain: 0.0, cover: 0.0 };

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct WaterUniform {
    map: [f32; 4],
    wind: [f32; 4],
    sea: [f32; 4],
    fall: [f32; 4],
    more: [f32; 4],
    look: [f32; 4],
    tint: [f32; 4],
    far: [f32; 4],
    cave: [f32; 4],
}

/// What the game's thread gives the renderer's: the latest of everything to draw.
pub struct Frame {
    /// Nothing is drawn while this is false (the mod is off, no world is shown).
    pub on: bool,
    /// The undergrowth, placed from `anchor` (a block): uploaded again when `plants_version` changes.
    pub plants: Vec<Plant>,
    pub plants_version: u64,
    pub anchor: [i32; 3],
    pub motes: Vec<Drawn>,
    pub seconds: f32,
    /// The way the wind blows (x, z), how hard, and the gust of the moment.
    pub wind: [f32; 4],
    /// The player's feet.
    pub player: [f64; 3],
    /// How far the undergrowth reaches, in blocks.
    pub reach: f32,
    pub shimmer: f32,
    /// The way to the sun (a unit vector) and the daylight, 0 to 1: what lights the steam.
    pub sun: [f32; 4],
    /// The waves (the setting), the water round the player they move (uploaded again when `water_version`
    /// changes), and what moves it.
    pub waves: bool,
    /// The water's own look (the setting "Water look"): deep, clear, mirroring, white where it runs fast.
    pub look: bool,
    pub water: Option<Arc<crate::water::WaterMap>>,
    pub water_version: u64,
    /// The water out to the render distance, coarsely, for the look past the map (uploaded again when `far_version`
    /// changes).
    pub far: Option<Arc<crate::water::FarMap>>,
    pub far_version: u64,
    pub sea: Sea,
    pub breeze: Breeze,
    /// The block the water's patterns are measured from (a multiple of 1024 near the map), moved on only when no one
    /// sees them jump (lib.rs); none: the map's corner wrapped at 1024.
    pub noise_anchor: Option<[i32; 2]>,
    /// Deep in a cave, its biome's water colour (rgb; w 1, else 0): the cave's water matched by it as well as by the
    /// map's tint (which is the surface's), so a crystal cave's lavender lake or a copper cave's verdigris one is
    /// toned as the cave's water.
    pub cave_tint: [f32; 4],
    /// The player is in the overworld (by its biome: `Habitat::overworld`). Elsewhere, the Nether and the End, no
    /// water is drawn: the waves, the water's look and its far map are all the overworld's (RC8: the look's guess at
    /// the game's water past its map, a top 8/9 up a block, took the Nether's lava sea's edges for water).
    pub overworld: bool,
    /// The slag round the player (the lava of the overworld's copper caves, slag.rs), uploaded again when
    /// `slag_version` changes: drawn as molten metal with the water's look on (slag.wgsl), only in the overworld.
    pub slag: Option<Arc<crate::slag::SlagMap>>,
    pub slag_version: u64,
}

pub static FRAME: Mutex<Frame> = Mutex::new(Frame {
    on: false,
    plants: Vec::new(),
    plants_version: 0,
    anchor: [0; 3],
    motes: Vec::new(),
    seconds: 0.0,
    wind: [1.0, 0.0, 0.0, 0.0],
    player: [0.0; 3],
    reach: 48.0,
    shimmer: 0.0,
    sun: [0.0, 1.0, 0.0, 1.0],
    waves: false,
    look: false,
    water: None,
    water_version: 0,
    far: None,
    far_version: 0,
    sea: CALM,
    breeze: NO_BREEZE,
    noise_anchor: None,
    cave_tint: [0.0; 4],
    overworld: true,
    slag: None,
    slag_version: 0,
});

pub const COMMON: &str = include_str!("../data/common.wgsl");
pub const FLORA: &str = include_str!("../data/flora.wgsl");
pub const MOTES: &str = include_str!("../data/motes.wgsl");
pub const SHIMMER: &str = include_str!("../data/shimmer.wgsl");
pub const LIGHT: &str = include_str!("../data/light.wgsl");
pub const WATER: &str = include_str!("../data/water.wgsl");
pub const SEA: &str = include_str!("../data/sea.wgsl");
pub const MESH: &str = include_str!("../data/mesh.wgsl");
pub const LOOK: &str = include_str!("../data/look.wgsl");
pub const SLAG: &str = include_str!("../data/slag.wgsl");

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct SlagUniform {
    map: [f32; 4],
    world: [f32; 4],
}
/// The water's passes counting what they draw (binding 7), and the same `tally` doing nothing, for a device whose
/// pixel shaders may not write to a buffer.
pub const COUNTED: &str = include_str!("../data/seen.wgsl");
pub const UNCOUNTED: &str = "fn tally(what: u32, pixel: vec2<f32>) {}\n";

/// What the waves' drawing has seen, for `/wilds waves status` and the log: written on the renderer's thread.
#[derive(Clone, Debug)]
pub struct Seen {
    /// The passes: made for this picture format (and whether the water's count what they draw), or why not.
    pub made: Option<Result<(String, bool), String>>,
    /// The last time the world was drawn with the mod on (the hook called).
    pub hooked: Option<Instant>,
    /// Why no waves were drawn the last frame (None: they were).
    pub not_drawn: Option<&'static str>,
    /// Frames with the waves drawn, and the last.
    pub frames: u64,
    pub drawn_at: Option<Instant>,
    /// The picture and the world's depth (they differ when the world is drawn smaller).
    pub size: [u32; 2],
    pub depth_size: [u32; 2],
    /// The latest count read back (see seen.wgsl; each one pixel in 64), and when.
    pub counts: [u32; 4],
    pub counted_at: Option<Instant>,
    /// The last count that found the game's water in the depth.
    pub found_at: Option<Instant>,
    /// Since when the sea has been drawn without the game's water found in the depth, and the last warning of it.
    pub unfound_since: Option<Instant>,
    pub warned_at: Option<Instant>,
}

pub static SEEN: Mutex<Seen> = Mutex::new(Seen {
    made: None,
    hooked: None,
    not_drawn: None,
    frames: 0,
    drawn_at: None,
    size: [0; 2],
    depth_size: [0; 2],
    counts: [0; 4],
    counted_at: None,
    found_at: None,
    unfound_since: None,
    warned_at: None,
});

/// The sea drawn this long without the game's water found under it is warned of (at most once a minute).
pub const UNFOUND_WARNING: Duration = Duration::from_secs(10);

impl Seen {
    /// A count read back: kept, and warned of when the sea has gone on being drawn with no game water under it.
    /// Gives back whether it warned.
    pub fn counted(&mut self, counts: [u32; 4], now: Instant) -> bool {
        self.counts = counts;
        self.counted_at = Some(now);
        if counts[1] > 0 {
            self.found_at = Some(now);
            self.unfound_since = None;
        } else if counts[0] > 0 || counts[2] > 0 {
            let since = *self.unfound_since.get_or_insert(now);
            if now - since >= UNFOUND_WARNING && self.warned_at.is_none_or(|at| now - at >= Duration::from_secs(60)) {
                self.warned_at = Some(now);
                log::warn!(
                    target: "horizon_mod_wilds",
                    "[mod wilds] waves: the sea has been drawn for {}s without finding the game's water in the world's depth \
                     (sea pixels drawn ~{}, hidden behind something ~{}; picture {}x{}, depth {}x{}): its surface will not \
                     show as it should",
                    (now - since).as_secs(),
                    u64::from(counts[0]) * 64,
                    u64::from(counts[2]) * 64,
                    self.size[0],
                    self.size[1],
                    self.depth_size[0],
                    self.depth_size[1],
                );
                return true;
            }
        } else {
            self.unfound_since = None;
        }
        false
    }
}

/// The water's count (seen.wgsl) and the buffers it is read back through: each copied into after a frame, mapped two
/// frames later (when that frame's work has surely gone to the GPU), read and freed once mapped.
struct Counted {
    counts: wgpu::Buffer,
    reads: Vec<(wgpu::Buffer, Arc<AtomicU8>, u64)>,
}

const IDLE: u8 = 0;
const COPIED: u8 = 1;
const MAPPING: u8 = 2;
const MAPPED: u8 = 3;

impl Counted {
    fn new(device: &wgpu::Device) -> Self {
        let buffer = |label, usage| device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: 16, usage, mapped_at_creation: false });
        Self {
            counts: buffer("Wilds water seen", wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST),
            reads: (0..3)
                .map(|_| (buffer("Wilds water seen, read", wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST), Arc::new(AtomicU8::new(IDLE)), 0))
                .collect(),
        }
    }

    /// Maps what was copied at least `after` frames ago, and gives back the latest of what has been mapped since,
    /// freeing it.
    fn collect(&mut self, frame: u64, after: u64) -> Option<[u32; 4]> {
        let mut latest: Option<(u64, [u32; 4])> = None;
        for (buffer, state, copied) in &mut self.reads {
            match state.load(Ordering::Acquire) {
                MAPPED => {
                    if let Ok(range) = buffer.slice(..).get_mapped_range() {
                        let counts: [u32; 4] = bytemuck::pod_read_unaligned(&range[..16]);
                        drop(range);
                        if latest.is_none_or(|(at, _)| at < *copied) {
                            latest = Some((*copied, counts));
                        }
                    }
                    buffer.unmap();
                    state.store(IDLE, Ordering::Release);
                }
                COPIED if frame >= copied.saturating_add(after) => {
                    state.store(MAPPING, Ordering::Release);
                    let done = state.clone();
                    buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                        done.store(if result.is_ok() { MAPPED } else { IDLE }, Ordering::Release);
                    });
                }
                _ => {}
            }
        }
        latest.map(|(_, counts)| counts)
    }

    /// Copies this frame's count out to a free buffer (none free: this frame's is not read).
    fn copy_out(&mut self, encoder: &mut wgpu::CommandEncoder, frame: u64) {
        if let Some((buffer, state, copied)) = self.reads.iter_mut().find(|(_, state, _)| state.load(Ordering::Acquire) == IDLE) {
            encoder.copy_buffer_to_buffer(&self.counts, 0, buffer, 0, 16);
            state.store(COPIED, Ordering::Release);
            *copied = frame;
        }
    }
}

const DEPTH: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

struct Gpu {
    format: wgpu::TextureFormat,
    /// The bindings every pass has (common.wgsl), then with the block textures, then with the motes' sheet.
    base_layout: wgpu::BindGroupLayout,
    flora_layout: wgpu::BindGroupLayout,
    motes_layout: wgpu::BindGroupLayout,
    light_layout: wgpu::BindGroupLayout,
    /// With the water's map and what moves it (water.wgsl).
    water_layout: wgpu::BindGroupLayout,
    shimmer: wgpu::RenderPipeline,
    sea: wgpu::RenderPipeline,
    look: wgpu::RenderPipeline,
    water_uniform: wgpu::Buffer,
    /// The slag's pass (slag.wgsl): its bindings, its uniform, its map as last uploaded (its version).
    slag_layout: wgpu::BindGroupLayout,
    slag: wgpu::RenderPipeline,
    slag_uniform: wgpu::Buffer,
    slag_map: Option<(u64, wgpu::TextureView)>,
    /// What the water's passes draw, counted (None where they cannot count), and the frames drawn so far.
    counted: Option<Counted>,
    frame: u64,
    /// The water's map as last uploaded (its version, and its two halves).
    water_map: Option<(u64, wgpu::TextureView, wgpu::TextureView, wgpu::TextureView, wgpu::TextureView)>,
    /// The map's stand-ins where there is none (the water's look past any map): a column each, nothing in it.
    no_map: (wgpu::TextureView, wgpu::TextureView, wgpu::TextureView, wgpu::TextureView),
    /// The far map as last uploaded (its version), and its stand-in where there is none.
    far_map: Option<(u64, wgpu::TextureView)>,
    no_far: wgpu::TextureView,
    /// Reads the light on every plant's ground into `lights` (light.wgsl).
    light: wgpu::ComputePipeline,
    flora: wgpu::RenderPipeline,
    motes: wgpu::RenderPipeline,
    globals: wgpu::Buffer,
    smooth: wgpu::Sampler,
    sharp: wgpu::Sampler,
    sheet: wgpu::TextureView,
    /// The sheet itself, and the version of the game's leaves last written over it.
    sheet_texture: wgpu::Texture,
    leaf_art: u64,
    plants: wgpu::Buffer,
    plants_room: u64,
    plants_count: u32,
    plants_version: u64,
    /// The light on each plant's ground, kept from frame to frame: four floats a plant, an instance buffer of the
    /// undergrowth's as well.
    lights: wgpu::Buffer,
    motes_buffer: wgpu::Buffer,
    motes_room: u64,
    /// The copy of the world's picture the passes read, and the passes' own depth, at the picture's size.
    targets: Option<([u32; 2], wgpu::Texture, wgpu::TextureView, wgpu::TextureView)>,
}

fn instances(device: &wgpu::Device, label: &str, bytes: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some(label),
        size: bytes.max(64),
        // (and read by the light's compute pass)
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::STORAGE,
        mapped_at_creation: false,
    })
}

/// The light buffer for `plants_room` bytes of plants.
fn lights_for(device: &wgpu::Device, plants_room: u64) -> wgpu::Buffer {
    instances(device, "Wilds undergrowth light", (plants_room / size_of::<Plant>() as u64 + 1) * 16)
}

impl Gpu {
    /// The pipelines for a picture of `format`; an error is the shaders' or the driver's, in words.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, format: wgpu::TextureFormat) -> Result<Self, String> {
        let stages = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: stages, ty, count: None };
        let texture = |binding, sample_type, view_dimension| {
            entry(binding, wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false })
        };
        let sampler = |binding| entry(binding, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering));
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let base = [
            entry(
                0,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
            texture(1, float, wgpu::TextureViewDimension::D2),
            sampler(2),
            texture(3, wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2),
        ];
        let with = |more: [wgpu::BindGroupLayoutEntry; 2]| -> Vec<wgpu::BindGroupLayoutEntry> {
            base.iter().copied().chain(more).collect()
        };
        let layout = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: Some(label), entries })
        };
        // popped in the reverse order
        let out_of_memory = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let internal = device.push_error_scope(wgpu::ErrorFilter::Internal);
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);

        let base_layout = layout("Wilds", &base);
        let flora_layout = layout("Wilds undergrowth", &with([texture(4, float, wgpu::TextureViewDimension::D2Array), sampler(5)]));
        let motes_layout = layout("Wilds motes", &with([texture(4, float, wgpu::TextureViewDimension::D2), sampler(5)]));
        let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let light_entries: Vec<wgpu::BindGroupLayoutEntry> = base
            .iter()
            .map(|e| wgpu::BindGroupLayoutEntry { visibility: wgpu::ShaderStages::COMPUTE, ..*e })
            .chain([storage(4, true), storage(5, false)])
            .collect();
        let light_layout = layout("Wilds undergrowth light", &light_entries);
        let map = wgpu::TextureSampleType::Float { filterable: false };
        let water_entries: Vec<wgpu::BindGroupLayoutEntry> = base
            .iter()
            .copied()
            .chain([
                texture(4, map, wgpu::TextureViewDimension::D2),
                texture(5, map, wgpu::TextureViewDimension::D2),
                texture(8, map, wgpu::TextureViewDimension::D2),
                texture(9, map, wgpu::TextureViewDimension::D2),
                texture(10, map, wgpu::TextureViewDimension::D2),
                entry(
                    6,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
            ])
            .collect();
        let counter = wgpu::BindGroupLayoutEntry {
            binding: 7,
            visibility: wgpu::ShaderStages::FRAGMENT,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Storage { read_only: false }, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let module = |label: &'static str, source: &str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{source}").into()),
            })
        };
        let plant_attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Unorm8x4, 2 => Unorm8x4, 3 => Float32x4];
        let light_attributes = wgpu::vertex_attr_array![4 => Float32x4];
        let mote_attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4];
        let pipeline = |label: &'static str,
                        group: &wgpu::BindGroupLayout,
                        source: &str,
                        attributes: &[(u64, &[wgpu::VertexAttribute])],
                        blend: Option<wgpu::BlendState>,
                        depth: Option<bool>| {
            let module = module(label, source);
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &[Some(group)],
                ..Default::default()
            });
            let buffers: Vec<Option<wgpu::VertexBufferLayout>> = attributes
                .iter()
                .map(|&(array_stride, attributes)| {
                    Some(wgpu::VertexBufferLayout { array_stride, step_mode: wgpu::VertexStepMode::Instance, attributes })
                })
                .collect();
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_main"),
                    compilation_options: Default::default(),
                    buffers: &buffers,
                },
                primitive: Default::default(),
                depth_stencil: depth.map(|write| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(write),
                    // (reversed, as the world's is: nearer is greater)
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_main"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState { format, blend, write_mask: wgpu::ColorWrites::COLOR })],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let shimmer = pipeline("Wilds shimmer", &base_layout, SHIMMER, &[], None, None);
        // the water's passes, counting what they draw if this device lets a pixel shader write to a buffer, else not
        let water = |counting: bool| {
            let entries: Vec<wgpu::BindGroupLayoutEntry> = water_entries.iter().copied().chain(counting.then_some(counter)).collect();
            let water_layout = layout("Wilds water", &entries);
            let tally = if counting { COUNTED } else { UNCOUNTED };
            let sea = pipeline("Wilds sea", &water_layout, &format!("{WATER}\n{tally}\n{SEA}\n{MESH}"), &[], None, Some(true));
            let look = pipeline("Wilds water look", &water_layout, &format!("{WATER}\n{tally}\n{SEA}\n{LOOK}"), &[], None, Some(false));
            (water_layout, sea, look)
        };
        let counting = {
            let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
            let made = water(true);
            match pollster::block_on(scope.pop()) {
                None => Some(made),
                Some(error) => {
                    log::info!(target: "horizon_mod_wilds", "[mod wilds] waves: drawn without counting what they draw ({error})");
                    None
                }
            }
        };
        let counted = counting.is_some();
        let (water_layout, sea, look) = counting.unwrap_or_else(|| water(false));
        let one = |label, texel: [f32; 4]| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                texture.as_image_copy(),
                bytemuck::cast_slice(&[texel]),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(16), rows_per_image: None },
                wgpu::Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            );
            texture.create_view(&Default::default())
        };
        let plain = crate::water::PLAIN_TINT;
        let no_map = (
            one("Wilds no water a", [-1.0e4, -crate::water::SHORE_REACH, 0.0, 0.0]),
            one("Wilds no water b", [0.0; 4]),
            one("Wilds no water c", [plain[0], plain[1], plain[2], 0.45]),
            one("Wilds no water d", [0.0; 4]),
        );
        let no_far = one("Wilds no far water", [-1.0e4, 0.0, 0.0, 0.0]);
        let slag_entries: Vec<wgpu::BindGroupLayoutEntry> = base
            .iter()
            .copied()
            .chain([
                texture(4, map, wgpu::TextureViewDimension::D2),
                entry(6, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }),
            ])
            .collect();
        let slag_layout = layout("Wilds slag", &slag_entries);
        let slag = pipeline("Wilds slag", &slag_layout, SLAG, &[], None, Some(false));
        let flora = pipeline(
            "Wilds undergrowth",
            &flora_layout,
            FLORA,
            &[(size_of::<Plant>() as u64, &plant_attributes), (16, &light_attributes)],
            None,
            Some(true),
        );
        let motes = pipeline(
            "Wilds motes",
            &motes_layout,
            MOTES,
            &[(size_of::<Mote>() as u64, &mote_attributes)],
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
            Some(false),
        );

        let light = {
            let module = module("Wilds undergrowth light", LIGHT);
            let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("Wilds undergrowth light"),
                bind_group_layouts: &[Some(&light_layout)],
                ..Default::default()
            });
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some("Wilds undergrowth light"),
                layout: Some(&pipeline_layout),
                module: &module,
                entry_point: Some("cs_main"),
                compilation_options: Default::default(),
                cache: None,
            })
        };
        let filter = |label, filter| {
            device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some(label),
                mag_filter: filter,
                min_filter: filter,
                address_mode_u: wgpu::AddressMode::ClampToEdge,
                address_mode_v: wgpu::AddressMode::ClampToEdge,
                ..Default::default()
            })
        };
        let size = wgpu::Extent3d {
            width: crate::sprites::WIDTH as u32,
            height: crate::sprites::HEIGHT as u32,
            depth_or_array_layers: 1,
        };
        let sheet = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Wilds motes"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        queue.write_texture(
            sheet.as_image_copy(),
            &crate::sprites::sheet(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(crate::sprites::WIDTH as u32 * 4),
                rows_per_image: None,
            },
            size,
        );
        let gpu = Self {
            format,
            shimmer,
            sea,
            look,
            water_uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Wilds water"),
                size: size_of::<WaterUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            slag_layout,
            slag,
            slag_uniform: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Wilds slag"),
                size: size_of::<SlagUniform>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            slag_map: None,
            water_map: None,
            no_map,
            far_map: None,
            no_far,
            counted: counted.then(|| Counted::new(device)),
            frame: 0,
            water_layout,
            light,
            flora,
            motes,
            globals: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Wilds frame"),
                size: size_of::<Globals>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            smooth: filter("Wilds smooth", wgpu::FilterMode::Linear),
            sharp: filter("Wilds sharp", wgpu::FilterMode::Nearest),
            sheet: sheet.create_view(&Default::default()),
            sheet_texture: sheet.clone(),
            leaf_art: 0,
            plants: instances(device, "Wilds undergrowth", 0),
            plants_room: 64,
            plants_count: 0,
            plants_version: u64::MAX,
            lights: lights_for(device, 64),
            motes_buffer: instances(device, "Wilds motes", 0),
            motes_room: 64,
            targets: None,
            base_layout,
            flora_layout,
            motes_layout,
            light_layout,
        };
        let validation = pollster::block_on(validation.pop());
        let internal = pollster::block_on(internal.pop());
        let out_of_memory = pollster::block_on(out_of_memory.pop());
        match validation.or(internal).or(out_of_memory) {
            Some(error) => Err(error.to_string()),
            None => Ok(gpu),
        }
    }
}

/// The renderer's side of the mod: its pipelines, made the first time a world is drawn (and again if the picture's
/// format changes), or why it has none.
#[derive(Default)]
pub struct Renderer {
    gpu: Mutex<Option<Result<Gpu, wgpu::TextureFormat>>>,
}

impl RenderHooks for Renderer {
    fn render_needs(&self, event: &mut RenderNeedsEvent<'_>) {
        if FRAME.lock().is_ok_and(|f| f.on) {
            event.needs.world_depth = true;
        }
    }

    fn world_drawn(&self, event: &mut WorldDrawnEvent<'_, '_>) {
        let _watch = crate::watch::enter(crate::WHO, "the wilds' drawing");
        let world = &mut *event.world;
        let (Ok(frame), Ok(mut slot)) = (FRAME.lock(), self.gpu.lock()) else {
            return;
        };
        if !frame.on || world.size[0] == 0 || world.size[1] == 0 {
            return;
        }
        if let Ok(mut seen) = SEEN.lock() {
            seen.hooked = Some(Instant::now());
            seen.size = world.size;
            seen.depth_size = world.depth_size;
        }
        let format = world.color_format;
        let stale = match &*slot {
            Some(Ok(gpu)) => gpu.format != format,
            // (it failed for this format: not again every frame)
            Some(Err(failed)) => *failed != format,
            None => true,
        };
        if stale {
            let made = Gpu::new(world.device, world.queue, format);
            match &made {
                Ok(gpu) => log::info!(
                    target: "horizon_mod_wilds",
                    "[mod wilds] drawing ready (undergrowth, motes and the waves' pipelines) for a {format:?} picture {}x{}, \
                     the world's depth {}x{}; the waves' drawing {}",
                    world.size[0],
                    world.size[1],
                    world.depth_size[0],
                    world.depth_size[1],
                    if gpu.counted.is_some() { "counted" } else { "not counted (this device's pixel shaders may not write)" },
                ),
                Err(error) => log::warn!(target: "horizon_mod_wilds", "[mod wilds] nothing will be drawn: {error}"),
            }
            if let Ok(mut seen) = SEEN.lock() {
                seen.made = Some(match &made {
                    Ok(gpu) => Ok((format!("{format:?}"), gpu.counted.is_some())),
                    Err(error) => Err(error.clone()),
                });
            }
            *slot = Some(made.map_err(|_| format));
        }
        let Some(Ok(gpu)) = slot.as_mut() else {
            return;
        };
        let sprites = &world.block_sprites;
        gpu.draw(
            &frame,
            Target {
                device: world.device,
                queue: world.queue,
                encoder: &mut *world.encoder,
                color: world.color,
                color_view: world.color_view,
                size: world.size,
                depth: world.depth,
                depth_size: world.depth_size,
                view_proj: world.view_proj,
                camera: world.camera,
                sprites: sprites.views.first().map(|view| (view, sprites.nearest)),
            },
        );
    }
}

/// The eye from the camera, by the world's projection back (`inverse`): where every ray through the picture starts.
/// The camera itself, unless the game's view bobbing has moved the eye off it (as it does while the player walks).
fn eye_of(inverse: glam::Mat4) -> glam::Vec3 {
    // (the eye is what the projection takes to (0, 0, z, 0): the point its rays all meet at)
    let e = inverse * glam::Vec4::new(0.0, 0.0, 1.0, 0.0);
    if e.w.abs() < 1.0e-12 { glam::Vec3::ZERO } else { e.truncate() / e.w }
}

/// What a frame is drawn into and with: the world's picture and depth, its camera, and the block textures.
struct Target<'a> {
    device: &'a wgpu::Device,
    queue: &'a wgpu::Queue,
    encoder: &'a mut wgpu::CommandEncoder,
    color: &'a wgpu::Texture,
    color_view: &'a wgpu::TextureView,
    size: [u32; 2],
    depth: &'a wgpu::TextureView,
    depth_size: [u32; 2],
    view_proj: glam::Mat4,
    camera: glam::DVec3,
    /// The first block sprite array and its sampler; without them no undergrowth is drawn.
    sprites: Option<(&'a wgpu::TextureView, &'a wgpu::Sampler)>,
}

impl Gpu {
    /// Draws `frame` over `world`.
    fn draw(&mut self, frame: &Frame, world: Target<'_>) {
        let gpu = self;
        let format = gpu.format;
        let (device, queue) = (world.device, world.queue);
        gpu.frame += 1;
        if let Some(counts) = gpu.counted.as_mut().and_then(|c| c.collect(gpu.frame, 2))
            && let Ok(mut seen) = SEEN.lock()
        {
            seen.counted(counts, Instant::now());
        }

        // the latest undergrowth and motes
        if gpu.plants_version != frame.plants_version {
            let bytes: &[u8] = bytemuck::cast_slice(&frame.plants);
            if bytes.len() as u64 > gpu.plants_room {
                gpu.plants_room = (bytes.len() as u64).next_power_of_two();
                gpu.plants = instances(device, "Wilds undergrowth", gpu.plants_room);
                gpu.lights = lights_for(device, gpu.plants_room);
            }
            queue.write_buffer(&gpu.plants, 0, bytes);
            // (other plants now: their light is read afresh)
            world.encoder.clear_buffer(&gpu.lights, 0, None);
            gpu.plants_count = frame.plants.len() as u32;
            gpu.plants_version = frame.plants_version;
        }
        // the game's own leaves into the sheet's leaf cells, once read
        if let Some((version, art)) = &frame.breeze.leaf_art
            && *version != gpu.leaf_art
            && art.len() == crate::sprites::leaf::COUNT * crate::sprites::CELL * crate::sprites::CELL * 4
        {
            let cell = crate::sprites::CELL as u32;
            let width = crate::sprites::leaf::COUNT as u32 * cell;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &gpu.sheet_texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: crate::sprites::leaf::FROM as u32 * cell, y: 0, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                art,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * 4), rows_per_image: None },
                wgpu::Extent3d { width, height: cell, depth_or_array_layers: 1 },
            );
            gpu.leaf_art = *version;
        }
        let camera = world.camera;
        let motes: Vec<Mote> = frame
            .motes
            .iter()
            .map(|m| Mote {
                at: [(m.pos[0] - camera.x) as f32, (m.pos[1] - camera.y) as f32, (m.pos[2] - camera.z) as f32, m.size],
                color: m.color,
                more: [m.sprite, m.glow, m.spin, m.flat],
            })
            .collect();
        if !motes.is_empty() {
            let bytes: &[u8] = bytemuck::cast_slice(&motes);
            if bytes.len() as u64 > gpu.motes_room {
                gpu.motes_room = (bytes.len() as u64).next_power_of_two();
                gpu.motes_buffer = instances(device, "Wilds motes", gpu.motes_room);
            }
            queue.write_buffer(&gpu.motes_buffer, 0, bytes);
        }
        let shimmer = frame.shimmer;
        // the map, for the waves (not under the water) and the water's look (anywhere)
        // (and for the look, a map with no water but its land's ground: water deep in a cave under it, `land_over`)
        // (no water drawn outside the overworld: `Frame::overworld`)
        let (frame_waves, frame_look) = (frame.waves && frame.overworld, frame.look && frame.overworld);
        let water = frame.water.as_ref().filter(|m| m.wet && (frame_waves && !frame.sea.under || frame_look) || m.caved && frame_look);
        if let Some(map) = water
            && gpu.water_map.as_ref().is_none_or(|m| m.0 != frame.water_version)
        {
            let side = crate::water::SIDE as u32;
            let extent = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
            let half = |label, texels: &[[f32; 4]]| {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some(label),
                    size: extent,
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                });
                queue.write_texture(
                    texture.as_image_copy(),
                    bytemuck::cast_slice(texels),
                    wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 16), rows_per_image: None },
                    extent,
                );
                texture.create_view(&Default::default())
            };
            gpu.water_map = Some((
                frame.water_version,
                half("Wilds water a", &map.a),
                half("Wilds water b", &map.b),
                half("Wilds water c", &map.c),
                half("Wilds water d", &map.d),
            ));
        }
        // the water out to the render distance, coarsely, for the look past the map
        // (even with no water in it: where it knows the land, lava's tops included, the look's guess at the game's
        // water by its height, 8/9 up a block, is never made; RC8)
        let far = frame.far.as_ref().filter(|_| frame_look);
        if let Some(map) = far
            && gpu.far_map.as_ref().is_none_or(|m| m.0 != frame.far_version)
        {
            let side = crate::water::FAR_SIDE as u32;
            let extent = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Wilds far water"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                texture.as_image_copy(),
                bytemuck::cast_slice(&map.cells),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 16), rows_per_image: None },
                extent,
            );
            gpu.far_map = Some((frame.far_version, texture.create_view(&Default::default())));
        }
        let far_drawn = far.is_some() && gpu.far_map.is_some();
        // the slag (the overworld's copper caves' lava, nowhere else's): its map uploaded when it changes
        let slag = frame.slag.as_ref().filter(|m| frame_look && m.count > 0);
        if let Some(map) = slag
            && gpu.slag_map.as_ref().is_none_or(|m| m.0 != frame.slag_version)
        {
            let side = crate::slag::SIDE as u32;
            let extent = wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 };
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Wilds slag"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            });
            queue.write_texture(
                texture.as_image_copy(),
                bytemuck::cast_slice(&map.cells),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 16), rows_per_image: None },
                extent,
            );
            gpu.slag_map = Some((frame.slag_version, texture.create_view(&Default::default())));
        }
        let slag = slag.filter(|_| gpu.slag_map.is_some());
        // the moving surface over the map's still water; the water's look (and the waves' far off, and on running
        // water) over every water pixel, the map's or not
        let waves = frame_waves && !frame.sea.under && water.is_some_and(|m| m.wet) && gpu.water_map.is_some();
        let looked = frame_look || waves;
        let mapped = water.is_some() && gpu.water_map.is_some();
        if let Ok(mut seen) = SEEN.lock() {
            seen.not_drawn = waves_not_drawn(frame);
            if waves {
                seen.frames += 1;
                seen.drawn_at = Some(Instant::now());
            } else {
                // (the time without the game's water found counts only while the sea is drawn)
                seen.unfound_since = None;
            }
        }
        if gpu.plants_count == 0 && motes.is_empty() && shimmer < 0.01 && !looked && slag.is_none() {
            return;
        }

        // the frame
        let inverse = world.view_proj.inverse();
        let at = |x: f32, y: f32| {
            let p = inverse * glam::Vec4::new(x, y, 0.5, 1.0);
            p.truncate() / p.w
        };
        let right = (at(1.0, 0.0) - at(-1.0, 0.0)).normalize_or_zero();
        let eye = eye_of(inverse);
        let up = (at(0.0, 1.0) - at(0.0, -1.0)).normalize_or_zero();
        let from_camera = |p: [f64; 3]| [(p[0] - camera.x) as f32, (p[1] - camera.y) as f32, (p[2] - camera.z) as f32];
        let anchor = from_camera(frame.anchor.map(f64::from));
        let player = from_camera(frame.player);
        let globals = Globals {
            view_proj: world.view_proj.to_cols_array_2d(),
            inv_view_proj: inverse.to_cols_array_2d(),
            anchor: [anchor[0], anchor[1], anchor[2], frame.seconds],
            wind: frame.wind,
            player: [player[0], player[1], player[2], frame.reach],
            screen: [world.size[0] as f32, world.size[1] as f32, world.depth_size[0] as f32, world.depth_size[1] as f32],
            right: [right.x, right.y, right.z, shimmer],
            up: [up.x, up.y, up.z, frame.breeze.travel],
            sun: frame.sun,
            extra: [
                if world.sprites.is_some() { gpu.plants_count as f32 } else { 0.0 },
                if frame.breeze.on { 1.0 } else { 0.0 },
                frame.anchor[0].rem_euclid(crate::wind::PLACE_WRAP) as f32,
                frame.anchor[2].rem_euclid(crate::wind::PLACE_WRAP) as f32,
            ],
            eye: [eye.x, eye.y, eye.z, 0.0],
        };
        queue.write_buffer(&gpu.globals, 0, bytemuck::bytes_of(&globals));
        if looked {
            let sea = &frame.sea;
            // (without a map, one far off, a column across: nothing on it)
            let (origin, side) = match water.filter(|_| mapped) {
                Some(map) => (map.origin, crate::water::SIDE as f32),
                None => ([camera.x.floor() as i32 + 1_000_000, camera.z.floor() as i32 + 1_000_000], 1.0),
            };
            let tint = water.map_or(crate::water::PLAIN_TINT, |m| m.tint);
            let sea_level = water.filter(|_| mapped).and_then(|m| m.sea).map_or(-1.0e4, |y| (f64::from(y) - camera.y) as f32);
            let uniform = WaterUniform {
                map: [(f64::from(origin[0]) - camera.x) as f32, (f64::from(origin[1]) - camera.z) as f32, camera.y as f32, side],
                wind: sea.wind,
                // (the map's corner, wrapped, for the noise: so it keeps its place in the world as the map moves)
                sea: {
                    let at = match frame.noise_anchor.filter(|_| mapped) {
                        Some(a) => [origin[0] - a[0], origin[1] - a[1]],
                        None => [origin[0].rem_euclid(1024), origin[1].rem_euclid(1024)],
                    };
                    [at[0] as f32, at[1] as f32, sea.swell, frame.seconds]
                },
                fall: [
                    (sea.fall[0] - camera.x) as f32,
                    (sea.fall[1] - camera.y) as f32,
                    (sea.fall[2] - camera.z) as f32,
                    sea.fall[3] as f32,
                ],
                more: [sea.pool, if frame_waves && mapped && water.is_some_and(|m| m.wet) { 1.0 } else { 0.0 }, frame.sun[3], if frame_look { 1.0 } else { 0.0 }],
                look: [if frame.sea.under { sea.under_by.max(0.001) } else { 0.0 }, sea.rain, sea.cover, (camera.y.rem_euclid(1.0)) as f32],
                tint: [tint[0], tint[1], tint[2], sea_level],
                // (the far map's corner from the camera, its cell, its side; none: side 0)
                far: match far.filter(|_| far_drawn) {
                    Some(f) => [
                        (f64::from(f.origin[0]) - camera.x) as f32,
                        (f64::from(f.origin[1]) - camera.z) as f32,
                        crate::water::FAR_CELL as f32,
                        crate::water::FAR_SIDE as f32,
                    ],
                    None => [0.0, 0.0, crate::water::FAR_CELL as f32, 0.0],
                },
                cave: frame.cave_tint,
            };
            queue.write_buffer(&gpu.water_uniform, 0, bytemuck::bytes_of(&uniform));
        }
        if let Some(map) = slag {
            let uniform = SlagUniform {
                map: [
                    (f64::from(map.origin[0]) - camera.x) as f32,
                    (f64::from(map.origin[1]) - camera.z) as f32,
                    crate::slag::SIDE as f32,
                    frame.seconds,
                ],
                world: [map.origin[0].rem_euclid(1024) as f32, map.origin[1].rem_euclid(1024) as f32, camera.y as f32, 0.0],
            };
            queue.write_buffer(&gpu.slag_uniform, 0, bytemuck::bytes_of(&uniform));
        }

        // the picture as it is now, to read, and a depth of the passes' own
        let size = world.size;
        if gpu.targets.as_ref().is_none_or(|t| t.0 != size) {
            let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
            let copy = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Wilds picture"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: world.color.format(),
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[format],
            });
            let copy_view = copy.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() });
            let depth = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("Wilds depth"),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: DEPTH,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
                view_formats: &[],
            });
            gpu.targets = Some((size, copy, copy_view, depth.create_view(&Default::default())));
        }
        let (_, copy, copy_view, depth_view) = gpu.targets.as_ref().expect("made above");
        world.encoder.copy_texture_to_texture(
            world.color.as_image_copy(),
            copy.as_image_copy(),
            wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        );

        let base = [
            wgpu::BindGroupEntry { binding: 0, resource: gpu.globals.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(copy_view) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&gpu.smooth) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(world.depth) },
        ];
        let group = |label, layout: &wgpu::BindGroupLayout, more: Option<(&wgpu::TextureView, &wgpu::Sampler)>| {
            let mut entries = base.to_vec();
            if let Some((view, sampler)) = more {
                entries.push(wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(view) });
                entries.push(wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(sampler) });
            }
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some(label), layout, entries: &entries })
        };
        let color = |view| {
            [Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
            })]
        };

        if shimmer >= 0.01 {
            let group = group("Wilds shimmer", &gpu.base_layout, None);
            let attachments = color(world.color_view);
            let mut pass = world.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Wilds shimmer"),
                color_attachments: &attachments,
                ..Default::default()
            });
            pass.set_pipeline(&gpu.shimmer);
            pass.set_bind_group(0, &group, &[]);
            pass.draw(0..3, 0..1);
        }
        let plants = if world.sprites.is_none() { 0 } else { gpu.plants_count };
        if plants == 0 && motes.is_empty() && !looked && slag.is_none() {
            return;
        }
        if plants > 0 {
            // the light on every plant's ground, read off the picture before anything is drawn over it
            let mut entries = base.to_vec();
            entries.push(wgpu::BindGroupEntry { binding: 4, resource: gpu.plants.as_entire_binding() });
            entries.push(wgpu::BindGroupEntry { binding: 5, resource: gpu.lights.as_entire_binding() });
            let light_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Wilds undergrowth light"),
                layout: &gpu.light_layout,
                entries: &entries,
            });
            let mut pass = world.encoder.begin_compute_pass(&wgpu::ComputePassDescriptor { label: Some("Wilds undergrowth light"), timestamp_writes: None });
            pass.set_pipeline(&gpu.light);
            pass.set_bind_group(0, &light_group, &[]);
            pass.dispatch_workgroups(plants.div_ceil(64), 1, 1);
        }
        let flora_group = world.sprites.filter(|_| plants > 0).map(|sprites| group("Wilds undergrowth", &gpu.flora_layout, Some(sprites)));
        let motes_group = (!motes.is_empty()).then(|| group("Wilds motes", &gpu.motes_layout, Some((&gpu.sheet, &gpu.sharp))));
        let water_group = looked.then(|| {
            let (a, b, c, d) = match gpu.water_map.as_ref().filter(|_| mapped) {
                Some((_, a, b, c, d)) => (a, b, c, d),
                None => (&gpu.no_map.0, &gpu.no_map.1, &gpu.no_map.2, &gpu.no_map.3),
            };
            let mut entries = base.to_vec();
            entries.push(wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(a) });
            entries.push(wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::TextureView(b) });
            entries.push(wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(c) });
            entries.push(wgpu::BindGroupEntry { binding: 10, resource: wgpu::BindingResource::TextureView(d) });
            let far_view = gpu.far_map.as_ref().filter(|_| far_drawn).map_or(&gpu.no_far, |f| &f.1);
            entries.push(wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(far_view) });
            entries.push(wgpu::BindGroupEntry { binding: 6, resource: gpu.water_uniform.as_entire_binding() });
            if let Some(counted) = &gpu.counted {
                entries.push(wgpu::BindGroupEntry { binding: 7, resource: counted.counts.as_entire_binding() });
            }
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Wilds water"), layout: &gpu.water_layout, entries: &entries })
        });
        let slag_group = slag.and(gpu.slag_map.as_ref()).map(|(_, view)| {
            let mut entries = base.to_vec();
            entries.push(wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(view) });
            entries.push(wgpu::BindGroupEntry { binding: 6, resource: gpu.slag_uniform.as_entire_binding() });
            device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("Wilds slag"), layout: &gpu.slag_layout, entries: &entries })
        });
        if water_group.is_some()
            && let Some(counted) = &gpu.counted
        {
            world.encoder.clear_buffer(&counted.counts, 0, None);
        }
        let attachments = color(world.color_view);
        let mut pass = world.encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Wilds"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth_view,
                depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Discard }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        if let Some(group) = &water_group {
            // every water pixel over the game's own (no depth of its own): running water, still water past the moving
            // surface, the falls, the surface from under it; then the still water near drawn again, moving: a grid of
            // half-block cells over the whole map, made in the vertex shader
            pass.set_bind_group(0, group, &[]);
            pass.set_pipeline(&gpu.look);
            pass.draw(0..3, 0..1);
            if waves {
                pass.set_pipeline(&gpu.sea);
                let cells = (crate::water::SIDE * 2) as u32;
                pass.draw(0..cells * cells * 6, 0..1);
            }
        }
        if let Some(group) = &slag_group {
            // the slag over the game's lava, and the air over it shimmering (after the water: its look never takes
            // the slag for water)
            pass.set_bind_group(0, group, &[]);
            pass.set_pipeline(&gpu.slag);
            pass.draw(0..3, 0..1);
        }
        if let Some(group) = &flora_group {
            pass.set_pipeline(&gpu.flora);
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(0, gpu.plants.slice(..));
            pass.set_vertex_buffer(1, gpu.lights.slice(..));
            pass.draw(0..12, 0..plants);
        }
        if let Some(group) = &motes_group {
            pass.set_pipeline(&gpu.motes);
            pass.set_bind_group(0, group, &[]);
            pass.set_vertex_buffer(0, gpu.motes_buffer.slice(..));
            pass.draw(0..6, 0..motes.len() as u32);
        }
        drop(pass);
        if water_group.is_some()
            && let Some(counted) = gpu.counted.as_mut()
        {
            counted.copy_out(world.encoder, gpu.frame);
        }
    }

    /// The water's count from the last frame drawn, read at once (that frame's work submitted): for the tests.
    #[cfg(test)]
    fn counted_now(&mut self, device: &wgpu::Device) -> Option<[u32; 4]> {
        let counted = self.counted.as_mut()?;
        counted.collect(u64::MAX, 0);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        counted.collect(u64::MAX, 0)
    }
}

/// Why the waves are not drawn in `frame`, if they are not.
fn waves_not_drawn(frame: &Frame) -> Option<&'static str> {
    if !frame.waves {
        Some("the waves are off")
    } else if frame.sea.under {
        Some("the camera is under water")
    } else {
        match &frame.water {
            None => Some("no map of the water yet"),
            Some(map) if !map.wet => Some("no water in the map"),
            Some(_) => None,
        }
    }
}

#[cfg(test)]
mod scenes;

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    /// The eye is found where the game's view bobbing puts it, off the camera, and at the camera without it.
    #[test]
    fn the_eye_is_where_the_bobbing_puts_it() {
        let projection = glam::Mat4::perspective_rh(70f32.to_radians(), 16.0 / 9.0, 1000.0, 0.05);
        let view = glam::Mat4::look_to_rh(glam::Vec3::ZERO, glam::Vec3::new(0.4, -0.15, 0.9).normalize(), glam::Vec3::Y);
        assert!(eye_of((projection * view).inverse()).length() < 1.0e-4);
        let shift = glam::Vec3::new(0.05, -0.1, 0.0);
        let bob = glam::Mat4::from_translation(shift) * glam::Mat4::from_rotation_z(0.3f32.to_radians()) * glam::Mat4::from_rotation_x(0.5f32.to_radians());
        let eye = eye_of((projection * bob * view).inverse());
        // (where the view takes the eye to the origin of its own space)
        let back = (bob * view).inverse().transform_point3(glam::Vec3::ZERO);
        assert!((eye - back).length() < 1.0e-4, "{eye} {back}");
        assert!(eye.length() > 0.1);
    }

    /// Every shader parses and validates as wgpu would have it, so a mistake in one is a failed test rather than a
    /// world with nothing drawn.
    #[test]
    fn the_shaders_validate() {
        let (sea, look) = (format!("{WATER}\n{COUNTED}\n{SEA}\n{MESH}"), format!("{WATER}\n{COUNTED}\n{SEA}\n{LOOK}"));
        let (sea_uncounted, look_uncounted) = (format!("{WATER}\n{UNCOUNTED}\n{SEA}\n{MESH}"), format!("{WATER}\n{UNCOUNTED}\n{SEA}\n{LOOK}"));
        for (name, source) in [
            ("flora", FLORA),
            ("motes", MOTES),
            ("shimmer", SHIMMER),
            ("light", LIGHT),
            ("sea", &sea),
            ("slag", SLAG),
            ("look", &look),
            ("sea (uncounted)", &sea_uncounted),
            ("look (uncounted)", &look_uncounted),
        ] {
            let module = naga::front::wgsl::parse_str(&format!("{COMMON}\n{source}"))
                .unwrap_or_else(|e| panic!("{name}.wgsl: {}", e.emit_to_string(&format!("{COMMON}\n{source}"))));
            naga::valid::Validator::new(naga::valid::ValidationFlags::all(), naga::valid::Capabilities::empty())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{name}.wgsl: {e:?}"));
            let stages: &[&str] = if name == "light" { &["cs_main"] } else { &["vs_main", "fs_main"] };
            for &stage in stages {
                assert!(module.entry_points.iter().any(|e| e.name == stage), "{name}.wgsl has no {stage}");
            }
        }
    }

    // ---- a frame drawn for real, on this machine's GPU ----------------------------------------------------------

    /// A stand-in for the world, drawn the way the game draws its own (reversed depth): a lawn, sunlit to the east
    /// and in shadow to the west, with a wall standing on it.
    const WORLD: &str = r#"
        struct U { view_proj: mat4x4<f32> }
        @group(0) @binding(0) var<uniform> u: U;
        struct V { @builtin(position) p: vec4<f32>, @location(0) at: vec3<f32>, @location(1) kind: f32 }
        @vertex fn vs(@location(0) pos: vec4<f32>) -> V {
            var o: V;
            o.p = u.view_proj * vec4<f32>(pos.xyz, 1.0);
            o.at = pos.xyz;
            o.kind = pos.w;
            return o;
        }
        @fragment fn fs(i: V) -> @location(0) vec4<f32> {
            if i.kind > 0.5 { return vec4<f32>(0.42, 0.36, 0.33, 1.0); }
            let texel = floor(i.at.xz * 16.0);
            let grain = 0.9 + 0.2 * fract(sin(dot(texel, vec2<f32>(12.9898, 78.233))) * 43758.5453);
            let light = select(0.28, 1.0, i.at.x > 0.0);
            return vec4<f32>(vec3<f32>(0.45, 0.62, 0.25) * grain * light, 1.0);
        }
    "#;
    const SIZE: [u32; 2] = [1280, 720];
    const EYE: f64 = 1.62;

    fn png(name: &str, rgba: &[u8]) {
        fn crc32(bytes: &[u8]) -> u32 {
            let mut crc = !0u32;
            for &b in bytes {
                crc ^= u32::from(b);
                for _ in 0..8 {
                    crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
                }
            }
            !crc
        }
        let (width, height) = (SIZE[0] as usize, SIZE[1] as usize);
        let mut raw = Vec::new();
        for row in rgba.chunks(width * 4) {
            raw.push(0);
            raw.extend_from_slice(row);
        }
        let mut zlib = vec![0x78, 0x01];
        let mut blocks = raw.chunks(65_535).peekable();
        while let Some(block) = blocks.next() {
            zlib.push(u8::from(blocks.peek().is_none()));
            zlib.extend_from_slice(&(block.len() as u16).to_le_bytes());
            zlib.extend_from_slice(&(!(block.len() as u16)).to_le_bytes());
            zlib.extend_from_slice(block);
        }
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + u32::from(byte)) % 65_521;
            b = (b + a) % 65_521;
        }
        zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
        let mut out = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        let mut header = Vec::new();
        header.extend_from_slice(&(width as u32).to_be_bytes());
        header.extend_from_slice(&(height as u32).to_be_bytes());
        header.extend_from_slice(&[8, 6, 0, 0, 0]);
        for (kind, data) in [(b"IHDR", &header[..]), (b"IDAT", &zlib[..]), (b"IEND", &[][..])] {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            let body: Vec<u8> = kind.iter().chain(data).copied().collect();
            out.extend_from_slice(&body);
            out.extend_from_slice(&crc32(&body).to_be_bytes());
        }
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(name), out).unwrap();
    }

    /// Draws the stand-in world, then `frame` over it with the mod's own passes, and gives back the picture.
    fn draw(device: &wgpu::Device, queue: &wgpu::Queue, gpu: &mut Gpu, frame: &Frame) -> Vec<u8> {
        draw_at(device, queue, gpu, frame, 0.0)
    }

    /// `draw`, the world's ground `rise` up its block (the camera as far over it as ever).
    fn draw_at(device: &wgpu::Device, queue: &wgpu::Queue, gpu: &mut Gpu, frame: &Frame, rise: f64) -> Vec<u8> {
        draw_in(device, queue, gpu, frame, rise, WORLD)
    }

    /// The stand-in world as a dark cave: the lawn and the wall rock, lit only by a copper bulb's warm glow hung
    /// over the lawn at (-0.8, 2.5, 10) (as the camera sees it).
    const CAVE: &str = r#"
        struct U { view_proj: mat4x4<f32> }
        @group(0) @binding(0) var<uniform> u: U;
        struct V { @builtin(position) p: vec4<f32>, @location(0) at: vec3<f32>, @location(1) kind: f32 }
        @vertex fn vs(@location(0) pos: vec4<f32>) -> V {
            var o: V;
            o.p = u.view_proj * vec4<f32>(pos.xyz, 1.0);
            o.at = pos.xyz;
            o.kind = pos.w;
            return o;
        }
        @fragment fn fs(i: V) -> @location(0) vec4<f32> {
            let texel = floor(i.at.xz * 16.0 + i.at.y * 16.0);
            let grain = 0.85 + 0.3 * fract(sin(dot(texel, vec2<f32>(12.9898, 78.233))) * 43758.5453);
            let d = length(i.at - vec3<f32>(-0.8, 0.9, 10.0));
            let bulb = 3.5 / (1.0 + d * d * 0.09);
            let rock = vec3<f32>(0.34, 0.31, 0.29) * grain;
            return vec4<f32>(rock * (vec3<f32>(0.04) + bulb * vec3<f32>(1.0, 0.62, 0.3)), 1.0);
        }
    "#;

    /// `draw_at`, the world drawn by `world` (a shader of `WORLD`'s shape).
    fn draw_in(device: &wgpu::Device, queue: &wgpu::Queue, gpu: &mut Gpu, frame: &Frame, rise: f64, world: &str) -> Vec<u8> {
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let extent = wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 };
        let texture = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: extent,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage,
                view_formats: &[],
            })
        };
        let color = texture("world", format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC);
        let depth = texture("world depth", DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let (color_view, depth_view) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));

        // the camera: at eye height, looking north-ish and a little down; near and far swapped for reversed depth
        let view = glam::Mat4::look_to_rh(glam::Vec3::ZERO, glam::Vec3::new(0.0, -0.2, 1.0).normalize(), glam::Vec3::Y);
        let view_proj = glam::Mat4::perspective_rh(70f32.to_radians(), SIZE[0] as f32 / SIZE[1] as f32, 1000.0, 0.05) * view;
        let ground = -EYE as f32;
        let quad = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3], kind: f32| {
            [a, b, c, a, c, d].map(|p| [p[0], p[1], p[2], kind])
        };
        let vertices: Vec<[f32; 4]> = quad([-60.0, ground, 0.2], [60.0, ground, 0.2], [60.0, ground, 120.0], [-60.0, ground, 120.0], 0.0)
            .into_iter()
            .chain(quad([2.0, ground, 9.0], [7.0, ground, 9.0], [7.0, ground + 3.0, 9.0], [2.0, ground + 3.0, 9.0], 1.0))
            .collect();
        let buffer = |label, usage, bytes: &[u8]| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some(label), size: bytes.len() as u64, usage, mapped_at_creation: false });
            queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let vertex_buffer = buffer("world", wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, bytemuck::cast_slice(&vertices));
        let uniform = buffer("world", wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, bytemuck::cast_slice(&view_proj.to_cols_array()));
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(world.into()) });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 16, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attributes })],
            },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            multiview_mask: None,
            cache: None,
        });
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() }],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(if world == CAVE { wgpu::Color { r: 0.012, g: 0.01, b: 0.01, a: 1.0 } } else { wgpu::Color { r: 0.5, g: 0.69, b: 0.95, a: 1.0 } }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&pipeline);
            pass.set_bind_group(0, &group, &[]);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            pass.draw(0..vertices.len() as u32, 0..1);
        }

        // one block texture, as the game's sprite arrays hold them: a tuft of grass, grey for the tint
        let tuft_size = wgpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 1 };
        let tuft = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tuft"),
            size: tuft_size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut texels = vec![0u8; 16 * 16 * 4];
        for x in 0..16usize {
            let tall = [5, 11, 8, 13, 3, 9, 14, 7, 12, 4, 10, 15, 6, 12, 9, 5][x];
            if x % 2 == 1 && x % 5 != 0 {
                continue;
            }
            for y in 16 - tall..16 {
                let shade = 150 + ((x * 37 + y * 11) % 90) as u8;
                texels[(y * 16 + x) * 4..][..4].copy_from_slice(&[shade, shade, shade, 255]);
            }
        }
        queue.write_texture(
            tuft.as_image_copy(),
            &texels,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(64), rows_per_image: None },
            tuft_size,
        );
        let tuft_view = tuft.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, ..Default::default() });

        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        gpu.draw(
            frame,
            Target {
                device,
                queue,
                encoder: &mut encoder,
                color: &color,
                color_view: &color_view,
                size: SIZE,
                depth: &depth_view,
                depth_size: SIZE,
                view_proj,
                camera: glam::DVec3::new(0.0, EYE + rise, 0.0),
                sprites: Some((&tuft_view, &nearest)),
            },
        );
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(SIZE[0] * SIZE[1] * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &read,
                layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE[0] * 4), rows_per_image: None },
            },
            extent,
        );
        queue.submit([encoder.finish()]);
        if let Some(error) = pollster::block_on(validation.pop()) {
            panic!("the passes are refused: {error}");
        }
        read.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let pixels = read.slice(..).get_mapped_range().unwrap().to_vec();
        pixels
    }

    fn meadow(shimmer: f32) -> Frame {
        // a field of tufts on the lawn, thinning with distance, and one of each kind of mote
        let mut plants = Vec::new();
        for z in 1..70 {
            for x in -30..30 {
                let h = crate::scan::hash3(x, 0, z, 7);
                if h % 100 >= 55 {
                    continue;
                }
                let n = |shift: u32| ((h >> shift) & 255) as f32 / 255.0;
                plants.push(Plant {
                    at: [x as f32 + 0.5 + (n(0) - 0.5) * 0.5, 0.0, z as f32 + 0.5 + (n(8) - 0.5) * 0.5, 0.6 + 0.5 * n(16)],
                    tint: [115, 158, 64, 255],
                    ground: [115, 158, 64, 255],
                    more: [0.0, n(24) * 3.14, n(4), 0.0],
                });
            }
        }
        let mote = |pos: [f64; 3], size: f32, sprite: f32, color: [f32; 4], glow: f32| Drawn { pos, size, sprite, color, glow, spin: 0.0, flat: 0.0 };
        use crate::motes::sprite;
        let mut motes = vec![
            mote([-1.5, 1.4, 4.0], 0.3, sprite::WINGS_OPEN, [1.0, 0.62, 0.12, 1.0], 0.0),
            mote([-0.6, 1.6, 4.0], 0.3, sprite::WINGS_HALF, [0.45, 0.68, 1.0, 1.0], 0.0),
            mote([0.3, 1.3, 4.0], 0.3, sprite::WINGS_SHUT, [0.98, 0.98, 0.95, 1.0], 0.0),
            mote([1.3, 1.5, 4.0], 0.13, sprite::FLUFF, [1.0, 1.0, 0.97, 0.85], 0.0),
            mote([-2.5, 1.0, 5.0], 0.5, sprite::SOFT, [0.78, 1.0, 0.3, 0.5], 1.0),
            mote([-2.5, 1.0, 5.0], 0.08, sprite::SOLID, [0.93, 1.0, 0.6, 1.0], 1.0),
            mote([2.2, 0.9, 5.0], 0.14, sprite::SPARKLE, [1.0, 1.0, 1.0, 1.0], 1.0),
            mote([-4.0, 0.5, 9.0], 4.0, sprite::MIST, [0.86, 0.9, 0.94, 0.35], 0.0),
            // (behind the wall: not to be seen)
            mote([4.5, 1.2, 11.0], 0.6, sprite::WINGS_OPEN, [1.0, 0.0, 1.0, 1.0], 0.0),
        ];
        for i in 0..160 {
            let h = crate::scan::hash3(i, 1, 0, 3);
            let n = |shift: u32| ((h >> shift) & 255) as f32 / 255.0;
            motes.push(mote([f64::from(n(0)) * 16.0 - 8.0, 0.2 + f64::from(n(8)) * 2.0, 4.0 + f64::from(n(16)) * 10.0], 0.045, sprite::SOLID, [1.0, 0.95, 0.72, 0.6], 0.0));
        }
        Frame {
            on: true,
            plants,
            plants_version: 1,
            anchor: [0, 0, 0],
            motes,
            seconds: 12.0,
            wind: [1.0, 0.0, 0.5, 0.7],
            player: [-0.5, 0.0, 3.2],
            reach: 48.0,
            shimmer,
            sun: [0.5, 0.8, 0.3, 1.0],
            waves: false,
            water: None,
            water_version: 0,
            far: None,
            far_version: 0,
            look: false,
            sea: CALM,
            breeze: NO_BREEZE,
            noise_anchor: None,
            cave_tint: [0.0; 4],
            overworld: true,
            slag: None,
            slag_version: 0,
        }
    }

    /// The whole of the drawing, on a real device: the pipelines are made, a frame is drawn over a stand-in world
    /// without one complaint from wgpu, and the picture is kept (`dev/target/frame*.png`) to be looked at.
    #[test]
    fn a_frame_draws_on_this_gpu() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no GPU here: the frame was not drawn");
            return;
        };
        eprintln!("drawn on {}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut gpu = Gpu::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm).expect("the pipelines");
        let nothing = Frame { plants: Vec::new(), motes: Vec::new(), plants_version: 9, ..meadow(0.0) };
        let bare = draw(&device, &queue, &mut gpu, &nothing);
        png("frame-bare.png", &bare);
        let full = draw(&device, &queue, &mut gpu, &meadow(0.0));
        png("frame.png", &full);
        png("frame-shimmer.png", &draw(&device, &queue, &mut gpu, &meadow(1.0)));

        // with nothing to draw the world is left as it was; with a meadow, a good part of the lawn is covered
        let changed = bare.chunks(4).zip(full.chunks(4)).filter(|(a, b)| a != b).count();
        assert!(changed > (SIZE[0] * SIZE[1] / 50) as usize, "{changed} pixels changed");
        let sky_changed = bare.chunks(4).zip(full.chunks(4)).take((SIZE[0] * 40) as usize).filter(|(a, b)| a != b).count();
        assert_eq!(sky_changed, 0, "nothing is drawn in the sky");
    }

    /// RC8: James saw a black void along the edges of the Nether's lava sea. Past its map (and with no map at all,
    /// as in the Nether) the water's look takes any top 8/9 up a block, the game's water's height, for the game's
    /// water and draws deep water over it: so it did over the lava's tops there. Outside the overworld it draws
    /// nothing, the waves and the look both on.
    #[test]
    fn nothing_is_drawn_over_the_nethers_lava() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no GPU here: the frame was not drawn");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut gpu = Gpu::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm).expect("the pipelines");
        // (a flat top 8/9 up its block: a lava sea's, a lava pool's; no map of any water)
        let top = 8.0 / 9.0;
        let frame = |look: bool, overworld: bool| Frame { plants: Vec::new(), motes: Vec::new(), plants_version: 9, waves: look, look, overworld, ..meadow(0.0) };
        let bare = draw_at(&device, &queue, &mut gpu, &frame(false, true), top);
        let guessed = draw_at(&device, &queue, &mut gpu, &frame(true, true), top);
        let nether = draw_at(&device, &queue, &mut gpu, &frame(true, false), top);
        png("frame-lava-guessed.png", &guessed);
        png("frame-lava-nether.png", &nether);
        let changed = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count();
        let by_the_guess = changed(&bare, &guessed);
        eprintln!("the overworld's look over a top 8/9 up: {by_the_guess} pixels; the Nether's: {}", changed(&bare, &nether));
        assert!(by_the_guess > 1000, "the guess (the overworld's, kept) is drawn: {by_the_guess}");
        assert_eq!(changed(&bare, &nether), 0, "nothing over the Nether's lava");
    }

    /// A slag channel (slag.rs) on the stand-in lawn, raised to a lava source's top: a strip 6 blocks wide running
    /// away from the camera, its middle the hottest.
    fn slag_channel() -> crate::slag::SlagMap {
        use crate::slag::{SIDE, SlagMap};
        let mut map = SlagMap::empty([-32, -8]);
        for z in 1..48 {
            for x in -3..3 {
                let heat = 1.0 - (x as f32 + 0.5).abs() / 3.0;
                map.cells[(z + 8) as usize * SIDE + (x + 32) as usize] = [8.0 / 9.0, 0.0, 1.0, heat];
                map.count += 1;
            }
        }
        map.middle = [0.0, 8.0 / 9.0, 10.0];
        map
    }

    /// James (1.0): "lava (slag metal) streams ... the same shader tech for the water". The copper caves' lava drawn
    /// as molten metal, in the overworld, with the look on; and nothing at all drawn for the Nether's lava, for the
    /// overworld's lava elsewhere (no slag map, or a map with none) or with the look off: pixel for pixel as before.
    /// Saves `frame-slag.png` and a second a second later (the crust drifting).
    #[test]
    fn slag_is_drawn_only_on_the_copper_caves_lava() {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no GPU here: the frame was not drawn");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut gpu = Gpu::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm).expect("the pipelines");
        let top = 8.0 / 9.0;
        let channel = Arc::new(slag_channel());
        let none = Arc::new(crate::slag::SlagMap::empty([-32, -8]));
        let mut version = 0;
        let mut frame = |look: bool, overworld: bool, slag: Option<&Arc<crate::slag::SlagMap>>, seconds: f32| {
            version += 1;
            Frame {
                plants: Vec::new(),
                motes: Vec::new(),
                plants_version: 9,
                look,
                overworld,
                slag: slag.cloned(),
                slag_version: version,
                seconds,
                ..meadow(0.0)
            }
        };
        let mut at = |f: Frame| draw_at(&device, &queue, &mut gpu, &f, top);
        let looked = at(frame(true, true, None, 12.0));
        let slag = at(frame(true, true, Some(&channel), 12.0));
        let later = at(frame(true, true, Some(&channel), 13.0));
        let plain = at(frame(true, true, Some(&none), 12.0));
        let bare = at(frame(false, false, None, 12.0));
        let nether = at(frame(true, false, Some(&channel), 12.0));
        let off = at(frame(false, true, Some(&channel), 12.0));
        let bare_overworld = at(frame(false, true, None, 12.0));
        png("frame-slag.png", &slag);
        png("frame-slag-later.png", &later);
        let changed = |a: &[u8], b: &[u8]| a.chunks(4).zip(b.chunks(4)).filter(|(a, b)| a != b).count();
        let drawn = changed(&looked, &slag);
        // (its colours: the glowing seams bright and orange, the crust dark)
        let (mut glow, mut crust) = (0, 0);
        for (a, b) in looked.chunks(4).zip(slag.chunks(4)) {
            if a != b {
                let (r, g, bl) = (f32::from(b[0]), f32::from(b[1]), f32::from(b[2]));
                if r > 200.0 && r > g * 1.2 && g > bl {
                    glow += 1;
                } else if r + g + bl < 150.0 {
                    crust += 1;
                }
            }
        }
        eprintln!(
            "slag: {drawn} pixels drawn ({glow} glowing seam, {crust} dark crust), {} moved a second later; plain overworld \
             lava {}, the Nether's {}, the look off {}",
            changed(&slag, &later),
            changed(&looked, &plain),
            changed(&bare, &nether),
            changed(&bare_overworld, &off)
        );
        assert!(drawn > 20_000, "the channel drawn: {drawn}");
        assert!(glow > 1000 && crust > 1000, "seams glowing over a dark crust: {glow} / {crust}");
        assert!(changed(&slag, &later) > 2000, "the crust drifts");
        assert_eq!(changed(&looked, &plain), 0, "the overworld's lava elsewhere: nothing drawn");
        assert_eq!(changed(&bare, &nether), 0, "the Nether's lava: nothing drawn");
        assert_eq!(changed(&bare_overworld, &off), 0, "the look off: nothing drawn");
    }

    /// James (1.0): "steam vents could be more dramatic". Two copper-cave vents a minute into their beats, drawn
    /// in a dark cave lit by a copper bulb's warm light: steady plumes, and one bursting. Saves `frame-vent-calm.png`
    /// and `frame-vent-burst.png`; prints the wisps drawn.
    #[test]
    fn a_vent_burst_is_drawn() {
        use crate::env::Env;
        use crate::motes::Motes;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let Ok(adapter) = pollster::block_on(instance.request_adapter(&Default::default())) else {
            eprintln!("no GPU here: the frame was not drawn");
            return;
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        let mut gpu = Gpu::new(&device, &queue, wgpu::TextureFormat::Rgba8Unorm).expect("the pipelines");
        // (the stand-in lawn's ground is world y 0 here: the grates' tops at 0, the camera's eye 1.62 over it; a
        // cave's roof 20 blocks up)
        struct Floor;
        impl crate::motes::Terrain for Floor {
            fn column(&self, _x: i32, _z: i32) -> Option<crate::motes::Column> {
                Some(crate::motes::Column { ground_top: 20, ground: crate::scan::class::SOLID, water: false, flowing: false })
            }
        }
        let mut cave = Env {
            habitat: crate::habitat::habitat("ranges:copper_caves"),
            under: 1.0,
            enclosed: 1.0,
            grates: [[-3.0, -1.0, 9.0], [1.0, -1.0, 11.0], [0.0; 3], [0.0; 3]],
            grate_count: 2,
            ..Env::default()
        };
        let eye = [0.0, EYE, 0.0];
        let burst_at = |g: [f64; 3]| (0..6000).map(|k| f64::from(k) * 0.01).find(|&t| t > 14.0 && crate::env::vent_burst(g, t) >= 1.0).unwrap();
        // (a calm moment, all quiet; and two seconds into the first vent's burst)
        let first = burst_at(cave.grates[0]);
        let calm = (0..6000)
            .map(|k| f64::from(k) * 0.01)
            .find(|&t| t > 8.0 && cave.grates[..2].iter().all(|g| crate::env::vent_burst(*g, t) == 0.0))
            .unwrap();
        let shoot = |cave: &mut Env, until: f64| {
            let mut motes = Motes::new();
            let start = until - 12.0;
            for k in 0..(12 * 60) {
                cave.clock = start + f64::from(k) / 60.0;
                (cave.vent_burst, cave.vent_bursting) = crate::env::vent_bursts(cave, eye);
                motes.step(1.0 / 60.0, eye, [0.0, -0.2, 1.0], cave, 1.0, &Floor);
            }
            let mut drawn = Vec::new();
            motes.draw(eye, cave, &mut drawn);
            drawn
        };
        let burst = shoot(&mut cave, first + 2.0);
        let still = shoot(&mut cave, calm);
        // (in a dark cave lit by a copper bulb between the vents: the steam catches its light)
        let mut picture = |drawn: Vec<Drawn>| {
            let frame = Frame { plants: Vec::new(), motes: drawn, plants_version: 9, sun: [0.5, 0.8, 0.3, 0.0], ..meadow(0.0) };
            draw_in(&device, &queue, &mut gpu, &frame, 0.0, CAVE)
        };
        let (n_burst, n_still) = (burst.len(), still.len());
        let tall = |d: &[Drawn]| d.iter().map(|m| m.pos[1]).fold(0.0f64, f64::max);
        eprintln!("vent drawn: calm {n_still} wisps, up to {:.1} blocks; bursting {n_burst} wisps, up to {:.1}", tall(&still), tall(&burst));
        png("frame-vent-calm.png", &picture(still));
        png("frame-vent-burst.png", &picture(burst));
        assert!(n_burst > n_still, "{n_burst} / {n_still}");
    }

    #[test]
    fn the_instances_are_laid_out_as_the_shaders_read_them() {
        assert_eq!(size_of::<Plant>(), 40);
        assert_eq!(size_of::<Mote>(), 48);
        assert_eq!(size_of::<Globals>(), 272);
        assert_eq!(size_of::<WaterUniform>(), 144);
        // (motes.wgsl's cells are the sheet's)
        assert!(MOTES.contains(&format!("const CELLS: f32 = {}.0;", crate::sprites::CELLS)));
        assert!(MOTES.contains(&format!("const SOFT_FROM: f32 = {}.0;", crate::sprites::SOFT_FROM)));
    }
}
