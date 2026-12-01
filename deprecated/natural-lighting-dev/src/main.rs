//! Natural Lighting off the game: its material stage, composed as Horizon composes it, drawn on this machine's GPU
//! over a small world of stone terraces, a tree and a hedge of leaves, with a shadow map placed, turned and
//! distorted as Horizon's (native_shadow.rs, pack_uniforms.rs). For each view, a run of frames with the sun moving
//! on and the player walking across the shadow map's 8-block cell, from a still camera, so that whatever changes
//! from frame to frame is the shadows' own doing. Measured against the light ray-cast through the same blocks:
//!
//! - acne: points the sun plainly reaches (every ray over a half-block patch around them clear) left shadowed;
//! - leaks: points plainly in a block's shadow left lit;
//! - flicker: pixels whose light goes up and then down again (or down and up) over three frames running;
//! - leaves: the hedge's coverage with the pack against without it (the cutout is the same, or the pack broke it);
//! - turning: the light at the same texel of a face, seen from two camera angles a fraction of a degree apart.
//!
//! `natural-lighting-dev <pack folder> <out folder> [label]` prints the measures and keeps PNGs of the first frame
//! and of the worst frame-to-frame change. It fails (exit 1) when the pack fails Horizon's own check.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use glam::{DMat4, DVec3, Mat4, Vec3, Vec4};
use horizon_shader_api::{Frame, Pack, StageKind, compose};

const SIZE: [u32; 2] = [960, 540];
const SHADOW_RESOLUTION: u32 = 2048;
const SHADOW_DISTANCE: f32 = 160.0;
/// native_shadow.rs's cell and centre texel.
const SNAP: f64 = 8.0;
const CENTRE_TEXEL: f32 = 1.0 / 32.0;

// ---------------------------------------------------------------------------------------------------------------
// The world: 64 x 96 x 64 blocks.

const AIR: u8 = 0;
const STONE: u8 = 1;
const LOG: u8 = 2;
const LEAVES: u8 = 3;
const WX: i32 = 64;
const WY: i32 = 96;
const WZ: i32 = 64;

struct World {
    blocks: Vec<u8>,
}

fn hash(mut x: u32) -> u32 {
    x ^= x >> 16;
    x = x.wrapping_mul(0x7feb_352d);
    x ^= x >> 15;
    x = x.wrapping_mul(0x846c_a68b);
    x ^ (x >> 16)
}

/// The ground's top block at a column: terraces rising east (a step a block high every 2 blocks) and south (every
/// 3), so there are faces turned west and north toward the camera, some to the sun and some edge-on to it.
fn ground(x: i32, z: i32) -> i32 {
    60 + ((x - 10).max(0) / 2).min(14) + ((z - 10).max(0) / 3).min(8)
}

impl World {
    fn new() -> World {
        let mut w = World { blocks: vec![AIR; (WX * WY * WZ) as usize] };
        for x in 0..WX {
            for z in 0..WZ {
                for y in 0..=ground(x, z) {
                    w.set(x, y, z, STONE);
                }
            }
        }
        // a tree on the terraces
        let (tx, tz) = (22, 16);
        let base = ground(tx, tz) + 1;
        for y in base..base + 5 {
            w.set(tx, y, tz, LOG);
        }
        for dx in -3i32..=3 {
            for dy in -2i32..=2 {
                for dz in -3i32..=3 {
                    let r2 = dx * dx + dz * dz + 2 * dy * dy;
                    let (x, y, z) = (tx + dx, base + 5 + dy, tz + dz);
                    if r2 <= 11 && w.get(x, y, z) == AIR && hash((x * 73 + y * 991 + z * 7) as u32) % 10 != 0 {
                        w.set(x, y, z, LEAVES);
                    }
                }
            }
        }
        // a hedge of leaves one block thick, against the sky from the leafy view
        for x in 12..19 {
            let g = ground(x, 8);
            for y in g + 1..g + 4 {
                w.set(x, y, 8, LEAVES);
            }
        }
        w
    }
    fn index(x: i32, y: i32, z: i32) -> Option<usize> {
        ((0..WX).contains(&x) && (0..WY).contains(&y) && (0..WZ).contains(&z))
            .then(|| ((y * WZ + z) * WX + x) as usize)
    }
    fn get(&self, x: i32, y: i32, z: i32) -> u8 {
        World::index(x, y, z).map_or(AIR, |i| self.blocks[i])
    }
    fn set(&mut self, x: i32, y: i32, z: i32, b: u8) {
        if let Some(i) = World::index(x, y, z) {
            self.blocks[i] = b;
        }
    }

    /// What a ray from `p` toward `l` meets first within `reach` blocks: None (the sky), or the block and how far.
    fn cast(&self, p: Vec3, l: Vec3, reach: f32) -> Option<(u8, f32)> {
        let mut cell = p.floor().as_ivec3();
        let step = l.signum().as_ivec3();
        let next = |c: f32, d: f32| if d > 0.0 { c.floor() + 1.0 } else { c.floor() };
        let t_at = |c: f32, d: f32| if d.abs() < 1e-9 { f32::INFINITY } else { (next(c, d) - c) / d };
        let mut t_max = Vec3::new(t_at(p.x, l.x), t_at(p.y, l.y), t_at(p.z, l.z));
        let t_delta = Vec3::new(1.0 / l.x.abs().max(1e-9), 1.0 / l.y.abs().max(1e-9), 1.0 / l.z.abs().max(1e-9));
        let mut t = 0.0;
        while t < reach {
            let b = self.get(cell.x, cell.y, cell.z);
            if b != AIR {
                return Some((b, t));
            }
            if cell.y >= WY && l.y > 0.0 {
                return None;
            }
            if t_max.x < t_max.y && t_max.x < t_max.z {
                cell.x += step.x;
                t = t_max.x;
                t_max.x += t_delta.x;
            } else if t_max.y < t_max.z {
                cell.y += step.y;
                t = t_max.y;
                t_max.y += t_delta.y;
            } else {
                cell.z += step.z;
                t = t_max.z;
                t_max.z += t_delta.z;
            }
        }
        None
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 3],
    uv: [f32; 2],
    layer: u32,
    tint: [f32; 4],
}

/// The faces between a block and air (and, for leaves, between leaves too: fancy leaves), with vanilla's face
/// shading in the tint.
fn mesh(w: &World) -> (Vec<Vertex>, Vec<u32>) {
    // (normal, the four corners from the block's origin, the shade)
    let faces: [([i32; 3], [[f32; 3]; 4], f32); 6] = [
        ([0, 1, 0], [[0., 1., 0.], [0., 1., 1.], [1., 1., 1.], [1., 1., 0.]], 1.0),
        ([0, -1, 0], [[0., 0., 0.], [1., 0., 0.], [1., 0., 1.], [0., 0., 1.]], 0.5),
        ([0, 0, -1], [[1., 1., 0.], [1., 0., 0.], [0., 0., 0.], [0., 1., 0.]], 0.8),
        ([0, 0, 1], [[0., 1., 1.], [0., 0., 1.], [1., 0., 1.], [1., 1., 1.]], 0.8),
        ([-1, 0, 0], [[0., 1., 0.], [0., 0., 0.], [0., 0., 1.], [0., 1., 1.]], 0.6),
        ([1, 0, 0], [[1., 1., 1.], [1., 0., 1.], [1., 0., 0.], [1., 1., 0.]], 0.6),
    ];
    let uvs = [[0., 0.], [0., 1.], [1., 1.], [1., 0.]];
    let (mut v, mut i) = (Vec::new(), Vec::new());
    for y in 0..WY {
        for z in 0..WZ {
            for x in 0..WX {
                let b = w.get(x, y, z);
                if b == AIR {
                    continue;
                }
                for (n, corners, shade) in &faces {
                    let o = w.get(x + n[0], y + n[1], z + n[2]);
                    let open = o == AIR || (o == LEAVES && b != LEAVES) || (b == LEAVES && o == LEAVES);
                    if !open || (n[1] == -1 && y == 0) {
                        continue;
                    }
                    let start = v.len() as u32;
                    for (c, uv) in corners.iter().zip(uvs) {
                        v.push(Vertex {
                            pos: [x as f32 + c[0], y as f32 + c[1], z as f32 + c[2]],
                            uv,
                            layer: u32::from(b),
                            tint: [*shade, *shade, *shade, 1.0],
                        });
                    }
                    i.extend_from_slice(&[start, start + 1, start + 2, start, start + 2, start + 3]);
                }
            }
        }
    }
    (v, i)
}

// ---------------------------------------------------------------------------------------------------------------
// The shadow camera, as Horizon's.

/// `pack_uniforms::shadow_camera` for an orthographic map with native_shadow.rs's settings, times the GL-to-wgpu
/// depth: the map of a point relative to `player`.
fn shadow_view_proj(light: Vec3, player: DVec3) -> Mat4 {
    let untilted = light.as_dvec3();
    let zenith = untilted.x.atan2(untilted.y);
    let rotation = DMat4::from_rotation_x(std::f64::consts::FRAC_PI_2) * DMat4::from_rotation_z(zenith);
    let origin = DVec3::splat(SNAP / 2.0) - player.rem_euclid(DVec3::splat(SNAP));
    let view = (rotation * DMat4::from_translation(-origin)).as_mat4();
    let d = SHADOW_DISTANCE;
    let (near, far) = (-356.0f32, 2.0 * SHADOW_DISTANCE + 384.0);
    let side = 2.0 / (d - -d);
    let projection = Mat4::from_cols(
        Vec4::new(side, 0.0, 0.0, 0.0),
        Vec4::new(0.0, side, 0.0, 0.0),
        Vec4::new(0.0, 0.0, 1.0 / (near - far) * 2.0, 0.0),
        Vec4::new(0.0, 0.0, near / (near - far) * 2.0 - 1.0, 1.0),
    );
    let depth = Mat4::from_cols(Vec4::X, Vec4::Y, Vec4::new(0.0, 0.0, 0.5, 0.0), Vec4::new(0.0, 0.0, 0.5, 1.0));
    depth * projection * view
}

fn distortion() -> f32 {
    let texel = 2.0 * SHADOW_DISTANCE / SHADOW_RESOLUTION as f32;
    (1.0 - CENTRE_TEXEL / texel).clamp(0.0, 0.95)
}

// ---------------------------------------------------------------------------------------------------------------
// The harness's own shader: entry points around the pack's `material`, and the shadow pass.

const HARNESS: &str = r#"
fn h_hash(a: u32) -> f32 {
    var x = a;
    x ^= x >> 16u;
    x *= 0x7feb352du;
    x ^= x >> 15u;
    x *= 0x846ca68bu;
    x ^= x >> 16u;
    return f32(x & 0xffffffu) / 16777216.0;
}
// 16 x 16 textures, nearest: stone, a log, and leaves with 40% of their texels clear.
fn h_albedo(uv: vec2<f32>, layer: u32) -> vec4<f32> {
    let t = vec2<u32>(clamp(floor(uv * 16.0), vec2<f32>(0.0), vec2<f32>(15.0)));
    let r = h_hash(t.x + t.y * 16u + layer * 256u);
    let r2 = h_hash(t.x * 7u + t.y * 131u + layer * 977u + 5u);
    switch layer {
        case 1u: { return vec4<f32>(vec3<f32>(0.49) * (0.8 + 0.4 * r), 1.0); }
        case 2u: { return vec4<f32>(vec3<f32>(0.40, 0.30, 0.18) * (0.8 + 0.4 * r), 1.0); }
        case 3u: { return vec4<f32>(vec3<f32>(0.22, 0.50, 0.15) * (0.6 + 0.6 * r2), select(1.0, 0.0, r < 0.4)); }
        default: { return vec4<f32>(1.0, 0.0, 1.0, 1.0); }
    }
}
struct HVert {
    @location(0) pos: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) layer: u32,
    @location(3) tint: vec4<f32>,
}
struct HIn {
    @builtin(position) position: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) uv: vec2<f32>,
    @location(2) @interpolate(flat) layer: u32,
    @location(3) tint: vec4<f32>,
}
@vertex fn h_vs(v: HVert) -> HIn {
    var o: HIn;
    let rel = v.pos - frame.camera_position;
    o.position = frame.projection * frame.view * vec4<f32>(rel, 1.0);
    o.world = rel;
    o.uv = v.uv;
    o.layer = v.layer;
    o.tint = v.tint;
    return o;
}
// 0: the pack's material; 1: vanilla's (albedo times tint), the same cutout after it.
override h_mode: u32 = 0u;
struct HOut {
    @location(0) color: vec4<f32>,
    @location(1) data: vec4<f32>,
    @location(2) normal: vec4<f32>,
}
@fragment fn h_fs(in: HIn) -> HOut {
    let albedo = h_albedo(in.uv, in.layer);
    let normal = horizon_material_normal(in.world);
    let tangent = horizon_material_tangent(in.world, in.uv, normal);
    let input = MaterialInput(albedo, in.tint, vec2<f32>(0.0, 1.0), vec3<f32>(1.0), in.world, in.uv, false, 0u, 0u,
        in.position.xy / frame.resolution, 0u, 0u, 0.0, normal, tangent, vec3<f32>(0.0), 0.0);
    var c = albedo * in.tint;
    var sun = -1.0;
    if (h_mode == 0u) {
        c = material(input).color;
        sun = a_sun(in.world, normal, in.position.xy);
    }
    // Horizon's cutout, after the material (native_material.rs `horizon_material_solid`)
    if (c.a < 0.5) {
        discard;
    }
    var o: HOut;
    o.color = vec4<f32>(c.rgb, 1.0);
    o.data = vec4<f32>(in.world + frame.camera_position, sun);
    o.normal = vec4<f32>(normal * 0.5 + 0.5, f32(in.layer) / 4.0);
    return o;
}
// The sky: vanilla's blue, brighter toward the sun, and the sun's disc (bright enough for the sunrays to take).
struct HSky {
    @builtin(position) position: vec4<f32>,
    @location(0) ndc: vec2<f32>,
}
@vertex fn h_sky_vs(@builtin(vertex_index) i: u32) -> HSky {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0;
    var o: HSky;
    o.position = vec4<f32>(p, 0.0, 1.0);
    o.ndc = p;
    return o;
}
@fragment fn h_sky_fs(in: HSky) -> HOut {
    let v = frame.projection_inverse * vec4<f32>(in.ndc, 0.5, 1.0);
    let dir = normalize((frame.view_inverse * vec4<f32>(v.xyz / v.w, 0.0)).xyz);
    let toward = max(dot(dir, frame.sun_direction), 0.0);
    var c = vec3<f32>(0.47, 0.65, 1.0);
    c = mix(c, vec3<f32>(1.0, 0.98, 0.9), pow(toward, 24.0) * 0.6);
    c = mix(c, vec3<f32>(1.0), smoothstep(0.9990, 0.9994, toward));
    var o: HOut;
    o.color = vec4<f32>(c, 1.0);
    o.data = vec4<f32>(0.0, 0.0, 0.0, -1.0);
    o.normal = vec4<f32>(0.0);
    return o;
}
struct HShadow {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
}
// As native_shadow.rs's `horizon_shadow_vertex` and `horizon_shadow_cutout`.
@vertex fn h_shadow_vs(v: HVert) -> HShadow {
    let clip = frame.shadow_view_proj * vec4<f32>(v.pos - frame.camera_position, 1.0);
    let xy = shadow_distort(clip.xy);
    var o: HShadow;
    o.clip = vec4<f32>(xy, clamp(clip.z, 0.0, 1.0), 1.0);
    o.uv = v.uv;
    o.layer = v.layer;
    return o;
}
@fragment fn h_shadow_fs(in: HShadow) {
    if (h_albedo(in.uv, in.layer).a < 0.5) {
        discard;
    }
}
"#;

// ---------------------------------------------------------------------------------------------------------------
// The GPU.

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    terrain: [wgpu::RenderPipeline; 2],
    sky: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
    frame: wgpu::Buffer,
    bind: wgpu::BindGroup,
    shadow_bind: wgpu::BindGroup,
    shadow_map: wgpu::TextureView,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
    count: u32,
}

const COLOR: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
const DATA: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

fn texture(device: &wgpu::Device, size: [u32; 3], dim: wgpu::TextureDimension, format: wgpu::TextureFormat,
           usage: wgpu::TextureUsages) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: size[2] },
        mip_level_count: 1,
        sample_count: 1,
        dimension: dim,
        format,
        usage,
        view_formats: &[],
    })
}

impl Gpu {
    fn new(source: &str, world: &World) -> Option<Gpu> {
        use wgpu::util::DeviceExt;
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        eprintln!("drawn on {} ({:?})", adapter.get_info().name, adapter.get_info().backend);
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).unwrap();
        device.on_uncaptured_error(std::sync::Arc::new(|e| panic!("wgpu: {e}")));
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("natural lighting + harness"),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let vis = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let tex = |binding, sample_type, view_dimension| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false },
            count: None,
        };
        let float = wgpu::TextureSampleType::Float { filterable: true };
        let d2 = wgpu::TextureViewDimension::D2;
        let uniform = |binding| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: vis,
            ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
            count: None,
        };
        let sampler = |binding, kind| wgpu::BindGroupLayoutEntry { binding, visibility: vis, ty: wgpu::BindingType::Sampler(kind), count: None };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                uniform(0),
                tex(1, float, d2),
                sampler(2, wgpu::SamplerBindingType::Filtering),
                tex(3, wgpu::TextureSampleType::Depth, d2),
                sampler(4, wgpu::SamplerBindingType::Comparison),
                tex(6, wgpu::TextureSampleType::Depth, d2),
                tex(7, wgpu::TextureSampleType::Depth, d2),
                tex(8, float, d2),
                tex(9, float, wgpu::TextureViewDimension::D3),
                uniform(10),
                tex(11, float, d2),
            ],
        });
        let shadow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[uniform(0)] });
        let frame = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: size_of::<Frame>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let grid = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: None,
            contents: bytemuck::cast_slice(&[0.0f32, -1000.0, 0.0, 1.0]),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sampled = wgpu::TextureUsages::TEXTURE_BINDING;
        let d = wgpu::TextureDimension::D2;
        let shadow_map = texture(&device, [SHADOW_RESOLUTION, SHADOW_RESOLUTION, 1], d, wgpu::TextureFormat::Depth32Float,
            sampled | wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
        // the translucent map and its colour: nothing translucent here (cleared: far, and clear)
        let one_depth = texture(&device, [1, 1, 1], d, wgpu::TextureFormat::Depth32Float, sampled | wgpu::TextureUsages::RENDER_ATTACHMENT);
        let one_color = texture(&device, [1, 1, 1], d, COLOR, sampled | wgpu::TextureUsages::RENDER_ATTACHMENT);
        let one_3d = texture(&device, [1, 1, 1], wgpu::TextureDimension::D3, COLOR, sampled);
        {
            let mut enc = device.create_command_encoder(&Default::default());
            enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &one_color.create_view(&Default::default()),
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &one_depth.create_view(&Default::default()),
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            queue.submit([enc.finish()]);
        }
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        // native_shadow.rs's comparison sampler
        let compare = device.create_sampler(&wgpu::SamplerDescriptor {
            compare: Some(wgpu::CompareFunction::LessEqual),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let v1 = one_color.create_view(&Default::default());
        let vd = one_depth.create_view(&Default::default());
        let v3 = one_3d.create_view(&Default::default());
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&v1) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&linear) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&shadow_map) },
                wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::Sampler(&compare) },
                wgpu::BindGroupEntry { binding: 6, resource: wgpu::BindingResource::TextureView(&vd) },
                wgpu::BindGroupEntry { binding: 7, resource: wgpu::BindingResource::TextureView(&vd) },
                wgpu::BindGroupEntry { binding: 8, resource: wgpu::BindingResource::TextureView(&v1) },
                wgpu::BindGroupEntry { binding: 9, resource: wgpu::BindingResource::TextureView(&v3) },
                wgpu::BindGroupEntry { binding: 10, resource: grid.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 11, resource: wgpu::BindingResource::TextureView(&v1) },
            ],
        });
        let shadow_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &shadow_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: frame.as_entire_binding() }],
        });
        let attributes = wgpu::vertex_attr_array![0 => Float32x3, 1 => Float32x2, 2 => Uint32, 3 => Float32x4];
        let buffers = [Some(wgpu::VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &attributes,
        })];
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let terrain = |mode: f64| {
            let constants = [("h_mode", mode)];
            let options = wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&pipeline_layout),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("h_vs"), buffers: &buffers, compilation_options: options.clone() },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("h_fs"),
                    targets: &[Some(COLOR.into()), Some(DATA.into()), Some(COLOR.into())],
                    compilation_options: options,
                }),
                primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: wgpu::TextureFormat::Depth32Float,
                    depth_write_enabled: Some(true),
                    depth_compare: Some(wgpu::CompareFunction::Greater),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: Default::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let terrain = [terrain(0.0), terrain(1.0)];
        let sky = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("h_sky_vs"), buffers: &[], compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("h_sky_fs"),
                targets: &[Some(COLOR.into()), Some(DATA.into()), Some(COLOR.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let shadow_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&shadow_layout)],
            immediate_size: 0,
        });
        // native_shadow.rs's: Depth32Float, LessEqual, no culling, slope-scaled bias 1.5
        let shadow = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&shadow_pipeline_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("h_shadow_vs"), buffers: &buffers, compilation_options: Default::default() },
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("h_shadow_fs"), targets: &[], compilation_options: Default::default() }),
            primitive: wgpu::PrimitiveState { cull_mode: None, ..Default::default() },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: wgpu::DepthBiasState { constant: 0, slope_scale: 1.5, clamp: 0.0 },
            }),
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let (v, i) = mesh(world);
        let vertices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&v), usage: wgpu::BufferUsages::VERTEX });
        let indices = device.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: bytemuck::cast_slice(&i), usage: wgpu::BufferUsages::INDEX });
        Some(Gpu { device, queue, terrain, sky, shadow, frame, bind, shadow_bind, shadow_map, vertices, indices, count: i.len() as u32 })
    }

    /// Draws a frame: the shadow map, then the terrain. Returns the colour (RGBA8), the data (world xyz and the
    /// pack's `a_sun`, -1 in the sky) and the normal and layer (RGBA8).
    fn draw(&self, frame: &Frame, mode: usize) -> (Vec<u8>, Vec<f32>, Vec<u8>) {
        let (c, d, n, _) = self.draw_post(frame, mode, &[]);
        (c, d, n)
    }

    /// `draw`, then post stages of the pack in order over the picture, as Horizon runs them: each reads the picture
    /// so far as `previous` and `scene_color`; a stage with an `output` writes that target (at its scale) instead.
    fn draw_post(&self, frame: &Frame, mode: usize, posts: &[Post]) -> (Vec<u8>, Vec<f32>, Vec<u8>, Vec<u8>) {
        let device = &self.device;
        self.queue.write_buffer(&self.frame, 0, bytemuck::bytes_of(frame));
        let usage = wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::TEXTURE_BINDING;
        let d = wgpu::TextureDimension::D2;
        let size = [SIZE[0], SIZE[1], 1];
        let color = texture(device, size, d, COLOR, usage);
        let data = texture(device, size, d, DATA, usage);
        let normal = texture(device, size, d, COLOR, usage);
        let depth = texture(device, size, d, wgpu::TextureFormat::Depth32Float,
            wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);

        let mut enc = device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.shadow_map,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_pipeline(&self.shadow);
            pass.set_bind_group(0, &self.shadow_bind, &[]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
        }
        {
            let views = [&color, &data, &normal].map(|t| t.create_view(&Default::default()));
            fn target(view: &wgpu::TextureView, c: wgpu::Color) -> Option<wgpu::RenderPassColorAttachment<'_>> {
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(c), store: wgpu::StoreOp::Store },
                })
            }
            let sky = wgpu::Color { r: 0.47, g: 0.65, b: 1.0, a: 1.0 };
            let none = wgpu::Color { r: 0.0, g: 0.0, b: 0.0, a: -1.0 };
            let depth_view = depth.create_view(&Default::default());
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[target(&views[0], sky), target(&views[1], none), target(&views[2], wgpu::Color::TRANSPARENT)],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &self.bind, &[]);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.terrain[mode]);
            pass.set_vertex_buffer(0, self.vertices.slice(..));
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
        }
        let read = |enc: &mut wgpu::CommandEncoder, t: &wgpu::Texture, bytes: u32| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size: u64::from(SIZE[0] * SIZE[1] * bytes),
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            });
            enc.copy_texture_to_buffer(
                t.as_image_copy(),
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE[0] * bytes), rows_per_image: None },
                },
                wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
            );
            buffer
        };
        let mut outputs: Vec<(String, wgpu::Texture)> = Vec::new();
        let mut main: Option<wgpu::Texture> = None;
        for post in posts {
            let scaled = [((SIZE[0] as f32 * post.scale) as u32).max(1), ((SIZE[1] as f32 * post.scale) as u32).max(1), 1];
            let target = texture(device, scaled, d, COLOR, usage);
            post.run(self, &mut enc, main.as_ref().unwrap_or(&color), &depth, &outputs, &target);
            match &post.output {
                Some(name) => outputs.push((name.clone(), target)),
                None => main = Some(target),
            }
        }
        let posted = main.unwrap_or_else(|| texture(device, size, d, COLOR, usage));
        let (b_color, b_data, b_normal) = (read(&mut enc, &color, 4), read(&mut enc, &data, 16), read(&mut enc, &normal, 4));
        let b_post = read(&mut enc, &posted, 4);
        self.queue.submit([enc.finish()]);
        let fetch = |b: &wgpu::Buffer| {
            b.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
            let v = b.slice(..).get_mapped_range().unwrap().to_vec();
            b.unmap();
            v
        };
        (fetch(&b_color), bytemuck::cast_slice(&fetch(&b_data)).to_vec(), fetch(&b_normal), fetch(&b_post))
    }
}

/// A post stage of the pack, composed as Horizon composes it, with its bindings read from its WGSL (naga): the
/// frame, the picture as `previous` and `scene_color`, the depth as `scene_depth`, and stand-ins for the rest.
struct Post {
    output: Option<String>,
    scale: f32,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    slots: Vec<(u32, String, Slot)>,
}

#[derive(Clone, Copy)]
enum Slot {
    Uniform,
    Float(wgpu::TextureViewDimension),
    Uint,
    Depth,
    Sampler(bool),
}

impl Post {
    fn new(gpu: &Gpu, pack: &Pack, file: &str) -> Post {
        let device = &gpu.device;
        let mut source = compose(pack, StageKind::Post, file).text;
        for g in 1..8 {
            source = source.replace(&format!("@group({g})"), "@group(0)");
        }
        let module = naga::front::wgsl::parse_str(&source).unwrap_or_else(|e| panic!("{file}: {e}"));
        let mut slots = Vec::new();
        for (_, g) in module.global_variables.iter() {
            let Some(b) = &g.binding else { continue };
            let slot = match &module.types[g.ty].inner {
                naga::TypeInner::Image { dim, class, .. } => match class {
                    naga::ImageClass::Depth { .. } => Slot::Depth,
                    naga::ImageClass::Sampled { kind: naga::ScalarKind::Uint, .. } => Slot::Uint,
                    _ => Slot::Float(if *dim == naga::ImageDimension::D3 {
                        wgpu::TextureViewDimension::D3
                    } else {
                        wgpu::TextureViewDimension::D2
                    }),
                },
                naga::TypeInner::Sampler { comparison } => Slot::Sampler(*comparison),
                _ => Slot::Uniform,
            };
            slots.push((b.binding, g.name.clone().unwrap_or_default(), slot));
        }
        let vis = wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT;
        let texture_type = |sample_type, view_dimension| wgpu::BindingType::Texture { sample_type, view_dimension, multisampled: false };
        let entries: Vec<wgpu::BindGroupLayoutEntry> = slots
            .iter()
            .map(|(binding, _, slot)| wgpu::BindGroupLayoutEntry {
                binding: *binding,
                visibility: vis,
                ty: match slot {
                    Slot::Uniform => wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    Slot::Float(dim) => texture_type(wgpu::TextureSampleType::Float { filterable: true }, *dim),
                    Slot::Uint => texture_type(wgpu::TextureSampleType::Uint, wgpu::TextureViewDimension::D2),
                    Slot::Depth => texture_type(wgpu::TextureSampleType::Depth, wgpu::TextureViewDimension::D2),
                    Slot::Sampler(true) => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    Slot::Sampler(false) => wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                },
                count: None,
            })
            .collect();
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries });
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some(file),
            source: wgpu::ShaderSource::Wgsl(source.into()),
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(file),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("horizon_vs_post"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("horizon_fs_post"),
                targets: &[Some(COLOR.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let stage = pack.manifest.post.iter().find(|s| s.file == file).expect("a [[post]] of the manifest");
        Post { output: stage.output.clone(), scale: stage.scale.unwrap_or(1.0), pipeline, layout, slots }
    }

    fn run(&self, gpu: &Gpu, enc: &mut wgpu::CommandEncoder, color: &wgpu::Texture, depth: &wgpu::Texture,
           outputs: &[(String, wgpu::Texture)], out: &wgpu::Texture) {
        let named: Vec<(String, wgpu::TextureView)> = outputs.iter().map(|(n, t)| (n.clone(), t.create_view(&Default::default()))).collect();
        let device = &gpu.device;
        let d = wgpu::TextureDimension::D2;
        let sampled = wgpu::TextureUsages::TEXTURE_BINDING;
        let view = |t: wgpu::Texture| t.create_view(&Default::default());
        let f2 = view(texture(device, [1, 1, 1], d, COLOR, sampled));
        let f3 = view(texture(device, [1, 1, 1], wgpu::TextureDimension::D3, COLOR, sampled));
        let u = view(texture(device, [1, 1, 1], d, wgpu::TextureFormat::Rgba32Uint, sampled));
        let dz = view(texture(device, [1, 1, 1], d, wgpu::TextureFormat::Depth32Float, sampled));
        let cv = color.create_view(&Default::default());
        let dv = depth.create_view(&Default::default());
        let linear = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let nearest = device.create_sampler(&Default::default());
        let compare = device.create_sampler(&wgpu::SamplerDescriptor { compare: Some(wgpu::CompareFunction::LessEqual), ..Default::default() });
        let zeros = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 1024,
            usage: wgpu::BufferUsages::UNIFORM,
            mapped_at_creation: false,
        });
        let entries: Vec<wgpu::BindGroupEntry> = self
            .slots
            .iter()
            .map(|(binding, name, slot)| wgpu::BindGroupEntry {
                binding: *binding,
                resource: match (slot, name.as_str()) {
                    (Slot::Uniform, "frame") => gpu.frame.as_entire_binding(),
                    (Slot::Uniform, _) => zeros.as_entire_binding(),
                    (Slot::Float(_), "previous" | "scene_color") => wgpu::BindingResource::TextureView(&cv),
                    (Slot::Float(_), n) if named.iter().any(|(m, _)| m == n) => {
                        wgpu::BindingResource::TextureView(&named.iter().find(|(m, _)| m == n).unwrap().1)
                    }
                    (Slot::Float(wgpu::TextureViewDimension::D3), _) => wgpu::BindingResource::TextureView(&f3),
                    (Slot::Float(_), _) => wgpu::BindingResource::TextureView(&f2),
                    (Slot::Uint, _) => wgpu::BindingResource::TextureView(&u),
                    (Slot::Depth, "scene_depth") => wgpu::BindingResource::TextureView(&dv),
                    (Slot::Depth, _) => wgpu::BindingResource::TextureView(&dz),
                    (Slot::Sampler(true), _) => wgpu::BindingResource::Sampler(&compare),
                    (Slot::Sampler(false), n) if n.contains("nearest") => wgpu::BindingResource::Sampler(&nearest),
                    (Slot::Sampler(false), _) => wgpu::BindingResource::Sampler(&linear),
                },
            })
            .collect();
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.layout, entries: &entries });
        let ov = out.create_view(&Default::default());
        let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &ov,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.draw(0..3, 0..1);
    }
}


// ---------------------------------------------------------------------------------------------------------------
// A frame's uniforms.

struct View {
    eye: Vec3,
    yaw: f32,
    pitch: f32,
}

fn frame_for(view: &View, player: DVec3, light: Vec3, time: f32) -> Frame {
    let dir = Vec3::new(view.yaw.sin() * view.pitch.cos(), view.pitch.sin(), -view.yaw.cos() * view.pitch.cos());
    let rotation = Mat4::look_to_rh(Vec3::ZERO, dir, Vec3::Y);
    let projection = Mat4::perspective_infinite_reverse_rh(70f32.to_radians(), SIZE[0] as f32 / SIZE[1] as f32, 0.05);
    let camera = view.eye.as_dvec3();
    // the map of a point relative to the camera, placed as it is for the player (the camera stays still while the
    // map moves as though it walked)
    let shadow = shadow_view_proj(light, player) * Mat4::from_translation((camera - player).as_vec3());
    let k = distortion();
    let mut f = Frame::default();
    f.view = rotation.to_cols_array_2d();
    f.projection = projection.to_cols_array_2d();
    f.view_inverse = rotation.inverse().to_cols_array_2d();
    f.projection_inverse = projection.inverse().to_cols_array_2d();
    f.camera_position = view.eye.to_array();
    f.time = time;
    f.sun_direction = light.to_array();
    f.moon_direction = (-light).to_array();
    f.day_time = 0.3;
    f.sky_color = [0.47, 0.65, 1.0];
    f.fog_color = [0.7, 0.8, 1.0];
    f.resolution = [SIZE[0] as f32, SIZE[1] as f32];
    f.eye_light = [0.0, 15.0];
    f.render_distance = 192.0;
    f.far = 192.0;
    f.water_plane = -1000.0;
    f.light_direction = light.to_array();
    f.has_shadow = 1;
    f.shadow_view_proj = shadow.to_cols_array_2d();
    f.shadow_distance = SHADOW_DISTANCE;
    f.shadow_distortion = k;
    f.shadow_resolution = SHADOW_RESOLUTION as f32;
    f.shadow_center_texel = 2.0 * SHADOW_DISTANCE / SHADOW_RESOLUTION as f32 * (1.0 - k);
    f.headroom = 1.0;
    f.paper_white = 80.0;
    f.peak = 80.0;
    f
}

/// Toward the sun, `zenith` degrees from straight up, westward (afternoon: the sun's path runs east to west).
fn sun(zenith: f64) -> Vec3 {
    let z = zenith.to_radians();
    Vec3::new(-z.sin() as f32, z.cos() as f32, 0.0)
}

// ---------------------------------------------------------------------------------------------------------------
// Measures.

fn luma(c: &[u8], i: usize) -> f32 {
    0.299 * f32::from(c[i * 4]) + 0.587 * f32::from(c[i * 4 + 1]) + 0.114 * f32::from(c[i * 4 + 2])
}

struct Truth {
    acne: usize,
    lit: usize,
    leaks: usize,
    shadowed: usize,
    grazing_dark: usize,
    grazing: usize,
    grazing_sum: f32,
}

/// The pack's light against the ray-cast light at every other pixel of stone.
fn truth(world: &World, data: &[f32], normal: &[u8], light: Vec3) -> Truth {
    let mut t = Truth { acne: 0, lit: 0, leaks: 0, shadowed: 0, grazing_dark: 0, grazing: 0, grazing_sum: 0.0 };
    for y in (0..SIZE[1] as usize).step_by(2) {
        for x in (0..SIZE[0] as usize).step_by(2) {
            let i = y * SIZE[0] as usize + x;
            let sun = data[i * 4 + 3];
            if sun < -0.5 || normal[i * 4 + 3] != 64 {
                continue;
            }
            let p = Vec3::new(data[i * 4], data[i * 4 + 1], data[i * 4 + 2]);
            let n = Vec3::new(f32::from(normal[i * 4]), f32::from(normal[i * 4 + 1]), f32::from(normal[i * 4 + 2])) / 127.5 - 1.0;
            let n = n.round();
            if n.length() < 0.5 {
                continue;
            }
            let facing = n.dot(light);
            if facing < -0.05 {
                continue;
            }
            // rays from a patch of the face half a block across
            let (a, b) = if n.y.abs() > 0.5 { (Vec3::X, Vec3::Z) } else { (Vec3::Y, n.cross(Vec3::Y)) };
            let (mut clear, mut blocked, mut leafy) = (0, 0, false);
            for (da, db) in [(0.0, 0.0), (0.25, 0.0), (-0.25, 0.0), (0.0, 0.25), (0.0, -0.25), (0.25, 0.25), (-0.25, -0.25), (0.25, -0.25), (-0.25, 0.25)] {
                let q = p + a * da + b * db + n * 0.002;
                match world.cast(q, light, 120.0) {
                    None => clear += 1,
                    Some((LEAVES, _)) => leafy = true,
                    Some((_, d)) if d > 1.0 => blocked += 1,
                    Some(_) => {}
                }
            }
            if leafy {
                continue;
            }
            if facing > 0.15 {
                if clear == 9 {
                    t.lit += 1;
                    if sun < 0.9 {
                        t.acne += 1;
                    }
                }
                if blocked == 9 {
                    t.shadowed += 1;
                    if sun > 0.3 {
                        t.leaks += 1;
                    }
                }
            } else if clear == 9 {
                // edge-on to the light, nothing in the way: the pack lights it (its smoothstep keeps such faces at
                // vanilla's side shading), so its shadow should too
                t.grazing += 1;
                t.grazing_sum += sun;
                if sun < 0.95 {
                    t.grazing_dark += 1;
                }
            }
        }
    }
    t
}

fn png(path: &Path, rgba: &[u8]) {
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
    let mut chunk = |kind: &[u8], data: &[u8]| {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    };
    let mut header = Vec::new();
    header.extend_from_slice(&(width as u32).to_be_bytes());
    header.extend_from_slice(&(height as u32).to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(b"IHDR", &header);
    chunk(b"IDAT", &zlib);
    chunk(b"IEND", &[]);
    std::fs::write(path, out).unwrap();
}

/// The changes from frame to frame over a run: (the share of pixels changed by over 3 of 255 between two frames, at
/// worst; the share that flickered, changing one way and then back, over three frames, at worst; which frame).
fn flicker(frames: &[Vec<u8>]) -> (f32, f32, usize, usize, f32, f32) {
    let n = (SIZE[0] * SIZE[1]) as usize;
    let (mut changed_worst, mut flick_worst, mut at_changed, mut at_flick) = (0.0f32, 0.0f32, 0, 0);
    let (mut all, mut worst_mean) = (Vec::new(), 0.0f32);
    for f in 1..frames.len() {
        let d: Vec<f32> = (0..n).map(|i| (luma(&frames[f], i) - luma(&frames[f - 1], i)).abs()).filter(|&d| d > 3.0).collect();
        let changed = d.len() as f32 / n as f32;
        all.push(changed);
        if changed > changed_worst {
            (changed_worst, at_changed) = (changed, f);
            worst_mean = d.iter().sum::<f32>() / d.len().max(1) as f32;
        }
        if f >= 2 {
            let flick = (0..n)
                .filter(|&i| {
                    let (a, b, c) = (luma(&frames[f - 2], i), luma(&frames[f - 1], i), luma(&frames[f], i));
                    (b - a).abs() > 3.0 && (c - b).abs() > 3.0 && (b - a).signum() != (c - b).signum()
                })
                .count() as f32
                / n as f32;
            if flick > flick_worst {
                (flick_worst, at_flick) = (flick, f);
            }
        }
    }
    all.sort_by(f32::total_cmp);
    (changed_worst, flick_worst, at_changed, at_flick, all[all.len() / 2], worst_mean)
}

/// How differently two drawings from slightly different angles light the same texel of the same face: the mean
/// and the 99th percentile of |a_sun| differences, over texels both see.
fn turning(a: (&[f32], &[u8]), b: (&[f32], &[u8])) -> (f32, f32, f32) {
    let bucket = |data: &[f32], normal: &[u8]| {
        let mut m: HashMap<(i32, i32, i32, u8), (f32, u32)> = HashMap::new();
        for i in 0..(SIZE[0] * SIZE[1]) as usize {
            if data[i * 4 + 3] < -0.5 {
                continue;
            }
            let p = Vec3::new(data[i * 4], data[i * 4 + 1], data[i * 4 + 2]) * 16.0;
            let face = normal[i * 4] / 64 * 16 + normal[i * 4 + 1] / 64 * 4 + normal[i * 4 + 2] / 64;
            let e = m.entry((p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32, face)).or_default();
            e.0 += data[i * 4 + 3];
            e.1 += 1;
        }
        m
    };
    let (ma, mb) = (bucket(a.0, a.1), bucket(b.0, b.1));
    let mut d: Vec<f32> = ma
        .iter()
        .filter_map(|(k, (s, c))| mb.get(k).map(|(s2, c2)| (s / *c as f32 - s2 / *c2 as f32).abs()))
        .collect();
    d.sort_by(f32::total_cmp);
    if d.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    let flashes = d.iter().filter(|&&x| x > 0.2).count() as f32 / d.len() as f32;
    (d.iter().sum::<f32>() / d.len() as f32, d[d.len() * 99 / 100], flashes)
}

// ---------------------------------------------------------------------------------------------------------------

fn main() {
    // (or NL_PACK, NL_OUT and NL_LABEL: run.py's way)
    let args: Vec<String> = std::env::args().collect();
    let arg = |i: usize, var: &str| args.get(i).cloned().or_else(|| std::env::var(var).ok());
    let pack_dir = PathBuf::from(arg(1, "NL_PACK").expect("usage: natural-lighting-dev <pack folder> <out folder> [label]"));
    let out = PathBuf::from(arg(2, "NL_OUT").expect("an out folder"));
    let label = arg(3, "NL_LABEL").unwrap_or_else(|| "run".into());
    std::fs::create_dir_all(&out).unwrap();
    let pack = Pack::read(&pack_dir).unwrap_or_else(|e| panic!("{e}"));
    // Horizon's own check: naga parses and validates every stage, as the game does on loading the pack
    match horizon_shader_api::check(&pack) {
        Ok(_) => println!("horizon-shader check: every stage passes (naga)"),
        Err(problems) => {
            for p in problems {
                println!("problem: {p:?}");
            }
            std::process::exit(1);
        }
    }
    let composed = compose(&pack, StageKind::Material, "material.wgsl").text;
    assert!(composed.contains("@group(3)"), "the material prelude's group moved");
    let source = composed.replace("@group(3)", "@group(0)") + HARNESS;
    std::fs::write(out.join("composed.wgsl"), &source).unwrap();
    let world = World::new();
    let Some(gpu) = Gpu::new(&source, &world) else {
        println!("no GPU here: nothing drawn");
        return;
    };

    let views = [
        ("stairs", View { eye: Vec3::new(4.5, 62.62, 4.5), yaw: 135f32.to_radians(), pitch: -12f32.to_radians() }),
        // the terraces' north faces (edge-on to the sun all day), 8 to 35 blocks off
        ("north", View { eye: Vec3::new(30.5, 72.62, 1.5), yaw: 180f32.to_radians(), pitch: -14f32.to_radians() }),
        ("leaves", View { eye: Vec3::new(15.5, ground(15, 13) as f32 + 2.62, 13.5), yaw: 40f32.to_radians(), pitch: 14f32.to_radians() }),
        ("hedge", View { eye: Vec3::new(15.5, ground(15, 14) as f32 + 1.62, 14.5), yaw: 0.0, pitch: 18f32.to_radians() }),
    ];
    // (degrees from the zenith: west of it in the afternoon, east (negative) in the morning)
    // Under the tree looking toward the sun through its leaves, walking slowly sideways: the sunrays pass over the
    // picture. Their share (the picture after the pass less before it) should move with the view, not sparkle.
    {
        // the pack's sunrays: its post stages up to and with post/rays.wgsl
        let mut rays = Vec::new();
        for stage in &pack.manifest.post {
            rays.push(Post::new(&gpu, &pack, &stage.file));
            if stage.file == "post/rays.wgsl" {
                break;
            }
        }
        for (zenith, tag) in [(-25.0f64, "e25"), (-45.0, "e45")] {
            let n = (SIZE[0] * SIZE[1]) as usize;
            let mut shares: Vec<Vec<f32>> = Vec::new();
            let mut pres: Vec<Vec<f32>> = Vec::new();
            for f in 0..24 {
                let eye = Vec3::new(18.5, ground(18, 16) as f32 + 2.62, 12.6 + 0.05 * f as f32);
                let view = View { eye, yaw: 90f32.to_radians(), pitch: (90.0 - zenith.abs() as f32).to_radians() };
                let (c, _, _, p) = gpu.draw_post(&frame_for(&view, eye.as_dvec3(), sun(zenith), f as f32 / 60.0), 0, &rays);
                if f == 0 {
                    png(&out.join(format!("{label}-canopy-{tag}.png")), &p);
                    png(&out.join(format!("{label}-canopy-{tag}-norays.png")), &c);
                }
                shares.push((0..n).map(|i| luma(&p, i) - luma(&c, i)).collect());
                pres.push((0..n).map(|i| luma(&c, i)).collect());
            }
            let (mut worst, mut mean) = (0.0f32, 0.0f32);
            for f in 2..shares.len() {
                let (a, b, c) = (&shares[f - 2], &shares[f - 1], &shares[f]);
                let still = |i: usize| (pres[f - 1][i] - pres[f - 2][i]).abs() <= 2.0 && (pres[f][i] - pres[f - 1][i]).abs() <= 2.0;
                let flick = (0..n)
                    .filter(|&i| {
                        still(i) && (b[i] - a[i]).abs() > 3.0 && (c[i] - b[i]).abs() > 3.0 && (b[i] - a[i]).signum() != (c[i] - b[i]).signum()
                    })
                    .count() as f32
                    / n as f32;
                worst = worst.max(flick);
                mean += flick / (shares.len() - 2) as f32;
            }
            // the same, by over 10 of 255: a flicker that shows
            let mut big = 0.0f32;
            for f in 2..shares.len() {
                let (a, b, c) = (&shares[f - 2], &shares[f - 1], &shares[f]);
                let still = |i: usize| (pres[f - 1][i] - pres[f - 2][i]).abs() <= 2.0 && (pres[f][i] - pres[f - 1][i]).abs() <= 2.0;
                let flick = (0..n)
                    .filter(|&i| still(i) && (b[i] - a[i]).abs() > 10.0 && (c[i] - b[i]).abs() > 10.0 && (b[i] - a[i]).signum() != (c[i] - b[i]).signum())
                    .count() as f32
                    / n as f32;
                big = big.max(flick);
            }
            println!("{label} canopy {tag} sunrays: rays flickering by over 10 of 255: {:.3}% at worst", 100.0 * big);
            let top = shares.iter().flatten().fold(0.0f32, |m, &v| m.max(v));
            println!(
                "{label} canopy {tag} sunrays: up to {top:.0} of 255 added; pixels whose rays flicker (up, then down, by over 3 of 255): {:.3}% a frame on average, {:.3}% at worst",
                100.0 * mean,
                100.0 * worst
            );
        }
    }
    for (zenith, sun_name, sun_tag) in [
        (15.0, "noon W15 ", "w15"),
        (-25.0, "morn E25 ", "e25"),
        (45.0, "aftn W45 ", "w45"),
        (-70.0, "early E70", "e70"),
    ] {
        for (name, view) in &views {
            let frames = 32;
            let mut colors = Vec::new();
            let mut first = None;
            for f in 0..frames {
                // the player walks east at a walk (4.3 blocks a second at 60 frames a second) across the cell's edge
                // at x = 8, the sun moving on as the game's does (0.3 degrees a second)
                let player = DVec3::new(6.5 + 0.072 * f as f64, view.eye.y as f64, view.eye.z as f64);
                let light = sun(zenith + 0.005 * f as f64);
                let (c, d, n) = gpu.draw(&frame_for(view, player, light, f as f32 / 60.0), 0);
                if f == 0 {
                    first = Some((d.clone(), n.clone(), light));
                    png(&out.join(format!("{label}-{name}-{sun_tag}.png")), &c);
                    let gray: Vec<u8> = d.chunks(4).flat_map(|p| {
                        let v = if p[3] < -0.5 { 0 } else { (p[3].clamp(0.0, 1.0) * 255.0) as u8 };
                        [v, v, v, 255]
                    }).collect();
                    png(&out.join(format!("{label}-{name}-{sun_tag}-sun.png")), &gray);
                }
                colors.push(c);
            }
            let (changed, flick, at_c, at_f, median, size) = flicker(&colors);
            let (d, n, light) = first.unwrap();
            let t = truth(&world, &d, &n, light);
            let per = |a: usize, b: usize| if b == 0 { 0.0 } else { 100.0 * a as f32 / b as f32 };
            println!(
                "{label} {sun_name} {name:<7} acne {:5.2}% of {:6} lit | leaks {:5.2}% of {:5} shadowed | edge-on dimmed {:5.2}% of {:5} (mean {:.3}) | changed {:5.2}% at frame {at_c} by {size:4.1}, median frame {:5.2}% | flicker {:5.3}% (frame {at_f})",
                per(t.acne, t.lit), t.lit, per(t.leaks, t.shadowed), t.shadowed, per(t.grazing_dark, t.grazing), t.grazing,
                t.grazing_sum / t.grazing.max(1) as f32, 100.0 * changed, 100.0 * median, 100.0 * flick
            );
            if *name == "stairs" || *name == "north" {
                // a pair of frames either side of the cell's edge, to look at
                png(&out.join(format!("{label}-{name}-{sun_tag}-cell-a.png")), &colors[20]);
                png(&out.join(format!("{label}-{name}-{sun_tag}-cell-b.png")), &colors[21]);
                // turning the camera a fraction of a degree: the light on each texel should stay
                let light = sun(zenith);
                let player = DVec3::new(6.5, view.eye.y as f64, view.eye.z as f64);
                let (_, d0, n0) = gpu.draw(&frame_for(view, player, light, 0.0), 0);
                let turned = View { yaw: view.yaw + 0.15f32.to_radians(), ..*view };
                let (_, d1, n1) = gpu.draw(&frame_for(&turned, player, light, 0.0), 0);
                let (mean, p99, _) = turning((&d0, &n0), (&d1, &n1));
                println!("{label} {sun_name} {name:<7} turning 0.15 degrees: the light on a texel moves {mean:.4} on average, {p99:.3} at the 99th percentile");
                // walking: the camera with the player across the cell's edge, the sun moving on; each world texel's
                // light from one frame to the next (the camera's own motion doesn't count: texels, not pixels)
                let x0 = 8.0 * (view.eye.x / 8.0).round() - 1.5;
                let mut prev: Option<(Vec<f32>, Vec<u8>)> = None;
                let mut steps = Vec::new();
                for f in 0..32 {
                    let walking = View { eye: Vec3::new(x0 + 0.072 * f as f32, view.eye.y, view.eye.z), ..*view };
                    let (_, d, n) = gpu.draw(&frame_for(&walking, walking.eye.as_dvec3(), sun(zenith + 0.005 * f as f64), f as f32 / 60.0), 0);
                    if let Some((pd, pn)) = &prev {
                        steps.push((turning((pd, pn), (&d, &n)), f));
                    }
                    prev = Some((d, n));
                }
                let worst = steps.iter().max_by(|a, b| a.0.2.total_cmp(&b.0.2)).unwrap();
                let mut flashes: Vec<f32> = steps.iter().map(|s| s.0.2).collect();
                flashes.sort_by(f32::total_cmp);
                let mut p99s: Vec<f32> = steps.iter().map(|s| s.0.1).collect();
                p99s.sort_by(f32::total_cmp);
                println!(
                    "{label} {sun_name} {name:<7} walking: texels whose light jumps by over 0.2 between frames: {:.3}% in the median frame, {:.3}% at worst (frame {}, the cell's edge at 21); 99th percentile of the change {:.3} median, {:.3} at worst",
                    100.0 * flashes[flashes.len() / 2], 100.0 * worst.0.2, worst.1, p99s[p99s.len() / 2], p99s[p99s.len() - 1]
                );
            }
            if *name == "hedge" {
                // the cutout: the pack's drawing covers the same pixels as vanilla's
                let player = DVec3::new(6.5, view.eye.y as f64, view.eye.z as f64);
                let f0 = frame_for(view, player, sun(zenith), 0.0);
                let (_, with, _) = gpu.draw(&f0, 0);
                let (vc, without, _) = gpu.draw(&f0, 1);
                let covered = |d: &[f32]| d.chunks(4).filter(|p| p[3] > -0.5 || p[0] != 0.0).count();
                let sky = |d: &[f32]| d.chunks(4).filter(|p| p[0] == 0.0 && p[1] == 0.0 && p[2] == 0.0).count();
                let differ = with.chunks(4).zip(without.chunks(4)).filter(|(a, b)| (a[0] == 0.0 && a[1] == 0.0) != (b[0] == 0.0 && b[1] == 0.0)).count();
                png(&out.join(format!("{label}-hedge-vanilla.png")), &vc);
                println!(
                    "{label} {sun_name} hedge   cutout: sky through it {} px with the pack, {} px with vanilla's material; {differ} px covered differently ({} drawn)",
                    sky(&with), sky(&without), covered(&with)
                );
            }
        }
    }
}
