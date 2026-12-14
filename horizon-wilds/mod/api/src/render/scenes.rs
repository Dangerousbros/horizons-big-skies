//! Off-game scenes for the eye: the mod's real passes (render.rs) and its real motes (motes.rs) drawn on this
//! machine's GPU over stand-ins for the world, each a place James reported on: a river running past a rock, a
//! shore with the sea coming in, a hot spring by day and by night, and a meadow swaying in a strong wind. The
//! pictures go to `target/scenes/` beside the manifest (a tag from `WILDS_FRAME_TAG` in front of each name, so a
//! run before a change and one after can sit side by side), and the numbers that tell whether each is right are
//! checked here.
//!
//! The stand-in world is drawn as the game draws its own (reversed depth, the world's colour multiplied by its
//! light, the water writing depth), so the passes meet what they meet in the game. It is not the game.
use super::{DEPTH, Frame, Gpu, Plant, Sea, Target};
use crate::water::WaterMap;
use std::sync::Arc;
use crate::env::Env;
use crate::motes::{self, Column, Drawn, Terrain};
use crate::scan::class;
use horizon_client::mod_api::wgpu;

mod saved;

const SIZE: [u32; 2] = [1280, 720];
/// The water's surface over a water block's top (8/9 of the block: vanilla's still water).
const SURFACE: f32 = 8.0 / 9.0;

/// A vertex of the stand-in world: where, what (`Kind`), its texture's u v (a tuft's), whether it sways, and how
/// far out of the light it is (0 lit as under the open sky; a saved world's caves, saved.rs).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct V {
    pos: [f32; 3],
    kind: f32,
    uv: [f32; 2],
    sway: f32,
    dark: f32,
}

mod kind {
    /// Grass in the sun east of x 0, in shade west of it (the meadow's test).
    pub const LAWN_SPLIT: f32 = 0.0;
    pub const ROCK: f32 = 1.0;
    pub const WATER: f32 = 2.0;
    pub const SAND: f32 = 3.0;
    /// A vanilla grass tuft, drawn by the world (its texture, the biome's tint, the light).
    pub const TUFT: f32 = 4.0;
    pub const LAWN: f32 = 5.0;
    pub const TRAVERTINE: f32 = 6.0;
    pub const DIRT: f32 = 7.0;
    pub const LEAVES: f32 = 8.0;
    pub const MUD: f32 = 9.0;
}

// the wind in plants: the meadow and the trees in calm, a breeze and a storm (scenes/wind.rs)
mod wind;

const WORLD: &str = r#"
    struct U {
        view_proj: mat4x4<f32>,
        eye: vec4<f32>,
        light: vec4<f32>,
        sky: vec4<f32>,
        wind: vec4<f32>,
        inv: mat4x4<f32>,
        // xyz the way to the sun, w daylight
        sun: vec4<f32>,
        // rgb the water's tint (the biome's), w the water's surface (y) the eye may be under, or far below everything
        tint: vec4<f32>,
        // x the cloud cover, y the rain
        weather: vec4<f32>,
    }
    @group(0) @binding(0) var<uniform> u: U;
    @group(0) @binding(1) var tuft: texture_2d_array<f32>;
    @group(0) @binding(2) var tuft_sampler: sampler;
    struct V {
        @builtin(position) p: vec4<f32>,
        @location(0) at: vec3<f32>,
        @location(1) @interpolate(flat) kind: f32,
        @location(2) uv: vec2<f32>,
        // (how far out of the light: a saved world's caves)
        @location(3) @interpolate(flat) dark: f32,
    }
    @vertex fn vs(@location(0) pos: vec4<f32>, @location(1) more: vec4<f32>) -> V {
        var o: V;
        var p = pos.xyz;
        if more.z > 0.5 {
            // (a vanilla tuft waving, as a shader pack's waving plants do: its top in the wind)
            let top = more.y * more.y;
            let wave = sin(u.eye.w * 2.6 + pos.x * 0.9 + pos.z * 0.4) * 0.5 + 0.5;
            p += vec3<f32>(u.wind.x, 0.0, u.wind.y) * top * (0.1 + 0.35 * wave);
        }
        o.p = u.view_proj * vec4<f32>(p - u.eye.xyz, 1.0);
        o.at = pos.xyz;
        o.kind = pos.w;
        o.uv = more.xy;
        o.dark = more.w;
        return o;
    }
    fn hash2(p: vec2<f32>) -> f32 {
        return fract(sin(dot(p, vec2<f32>(12.9898, 78.233))) * 43758.5453);
    }
    fn grain(at: vec2<f32>) -> f32 {
        let texel = floor(at * 16.0);
        return 0.9 + 0.2 * hash2(texel);
    }
    fn vnoise(p: vec2<f32>) -> f32 {
        let i = floor(p);
        let f = p - i;
        let s = f * f * (3.0 - 2.0 * f);
        return mix(mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), s.x), mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), s.x), s.y);
    }
    // A stand-in for vanilla's still water texture: grey, speckled texel by texel, sixteen texels a block and the
    // same tile on every block, its speckle drifting a texel a frame, a frame every tenth of a second; mipmapped as
    // the game's is, its speckle let go to its mean as its texels grow finer than the pixels (`fine`). (Its first
    // stand-in, two crossed waves of light, drew a grid across all water that the game's own doesn't have.)
    fn water_texel(at: vec2<f32>, fine: f32) -> f32 {
        let texel = floor(at * 16.0);
        let frame = floor(u.eye.w * 10.0) % 32.0;
        let tile = texel - 16.0 * floor(texel / 16.0);
        let speck = hash2(vec2<f32>(tile.x, (tile.y + frame) % 16.0)) * 0.7 + hash2(tile + vec2<f32>(5.0, 9.0)) * 0.3;
        return 0.6 + 0.16 * (speck - 0.5) * fine;
    }
    // Under the water's surface: vanilla's water fog, dark blue, near.
    fn under_fog(c: vec3<f32>, at: vec3<f32>) -> vec3<f32> {
        if u.eye.y >= u.tint.w {
            return c;
        }
        let d = length(at - u.eye.xyz);
        return mix(c, vec3<f32>(0.03, 0.09, 0.24) * u.light.rgb, 1.0 - exp(-d / 14.0));
    }
    @fragment fn fs(i: V) -> @location(0) vec4<f32> {
        // (which way the face lies, read before anything branches)
        let level = abs(dpdx(i.at.y)) + abs(dpdy(i.at.y)) < 1e-4;
        let texel_seen = 1.0 - smoothstep(0.04, 0.12, length(fwidth(i.at)));
        var c = vec3<f32>(0.0);
        let k = i.kind;
        if k < 0.5 {
            c = vec3<f32>(0.45, 0.62, 0.25) * grain(i.at.xz) * select(0.28, 1.0, i.at.x > 0.0);
        } else if k < 1.5 {
            c = vec3<f32>(0.42, 0.40, 0.38) * grain(i.at.xz + i.at.yy);
        } else if k < 2.5 {
            // the game's water: its texture times the biome's tint, lit, laid over what is under it
            let along = select(vec2<f32>(i.at.z + i.at.x, i.at.y), i.at.xz, level);
            c = water_texel(along, texel_seen) * u.tint.rgb;
            return vec4<f32>(under_fog(c * u.light.rgb * (1.0 - i.dark), i.at), 0.73);
        } else if k < 3.5 {
            c = vec3<f32>(0.84, 0.78, 0.58) * grain(i.at.xz);
        } else if k < 4.5 {
            // (the same texture as the mod's plants are given, cut out where it is clear, mipmapped as the game's is)
            let texel = textureSample(tuft, tuft_sampler, vec2<f32>(i.uv.x, 1.0 - i.uv.y), 0);
            if texel.a < 0.5 { discard; }
            c = vec3<f32>(0.45, 0.62, 0.25) * texel.rgb * select(0.28, 1.0, i.at.x > 0.0);
        } else if k < 5.5 {
            c = vec3<f32>(0.45, 0.62, 0.25) * grain(i.at.xz);
        } else if k < 6.5 {
            c = vec3<f32>(0.80, 0.68, 0.52) * grain(i.at.xz);
        } else if k < 7.5 {
            c = vec3<f32>(0.47, 0.34, 0.24) * grain(i.at.xz + i.at.yy);
        } else if k < 8.5 {
            // leaves (a tree's: the wind's scenes shade them under the canopy, low down)
            c = vec3<f32>(0.2, 0.42, 0.13) * (0.7 + 0.5 * hash2(floor(i.at.xz * 16.0) + floor(i.at.yy * 16.0)))
                * select(0.6, 1.0, i.at.y > 6.9);
        } else if k < 9.5 {
            // mud
            c = vec3<f32>(0.24, 0.21, 0.17) * grain(i.at.xz);
        } else if k < 10.5 {
            // snow
            c = vec3<f32>(0.9, 0.93, 0.96) * grain(i.at.xz + i.at.yy);
        } else {
            // a lily pad
            c = vec3<f32>(0.13, 0.42, 0.16) * (0.8 + 0.3 * hash2(floor(i.at.xz * 16.0)));
        }
        // (the sides of blocks a little darker, as the game shades them)
        c *= select(0.8, 1.0, level);
        return vec4<f32>(under_fog(c * u.light.rgb * (1.0 - i.dark), i.at), 1.0);
    }

    // The sky: a gradient from the horizon up, the sun's glow and disc (the moon's at night), clouds, and an overcast's
    // grey; seen from under the water, the water's fog.
    struct S { @builtin(position) p: vec4<f32>, @location(0) ndc: vec2<f32> }
    @vertex fn vs_sky(@builtin(vertex_index) index: u32) -> S {
        var o: S;
        let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
        o.p = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
        o.ndc = corner * 2.0 - 1.0;
        return o;
    }
    @fragment fn fs_sky(i: S) -> @location(0) vec4<f32> {
        if u.eye.y < u.tint.w {
            return vec4<f32>(vec3<f32>(0.03, 0.09, 0.24) * u.light.rgb, 1.0);
        }
        // (the way from two points along the pixel's ray: the eye isn't the camera's origin while the view bobs)
        let near = u.inv * vec4<f32>(i.ndc, 0.5, 1.0);
        let far = u.inv * vec4<f32>(i.ndc, 0.001, 1.0);
        let dir = normalize(far.xyz / far.w - near.xyz / near.w);
        let sun = normalize(u.sun.xyz);
        let day = u.sun.w;
        let cover = u.weather.x;
        let horizon = min(u.sky.rgb * vec3<f32>(1.3, 1.22, 1.08) + vec3<f32>(0.06) * day, vec3<f32>(1.0));
        let zenith = u.sky.rgb * vec3<f32>(0.68, 0.78, 0.95);
        var c = mix(horizon, zenith, smoothstep(0.0, 0.55, max(dir.y, 0.0)));
        let low = 1.0 - smoothstep(0.0, 0.35, sun.y);
        let toward = max(dot(dir, sun), 0.0);
        c += vec3<f32>(1.0, 0.55, 0.25) * pow(toward, 6.0) * low * 0.6 * day * (1.0 - cover);
        if toward > 0.9994 && sun.y > -0.05 {
            c = mix(c, vec3<f32>(1.0, 0.92, 0.75) * 1.4, (1.0 - cover * 0.9));
        }
        let moon = max(dot(dir, -sun), 0.0);
        if moon > 0.9996 && day < 0.3 {
            c = mix(c, vec3<f32>(0.85, 0.88, 0.95), 1.0 - cover);
        }
        if dir.y > 0.01 {
            let q = dir.xz / dir.y * 30.0 + vec2<f32>(u.eye.w * 0.3, 0.0);
            let n = vnoise(q * 0.03) * 0.6 + vnoise(q * 0.09 + 3.1) * 0.3 + vnoise(q * 0.3) * 0.1;
            let cloud = smoothstep(0.62 - 0.5 * cover, 0.82, n) * smoothstep(0.01, 0.12, dir.y);
            let white = mix(vec3<f32>(0.97, 0.97, 1.0) * mix(0.12, 1.0, day), vec3<f32>(0.55, 0.57, 0.6) * mix(0.1, 1.0, day), cover);
            c = mix(c, white, cloud * 0.9);
        }
        c = mix(c, vec3<f32>(0.56, 0.58, 0.62) * mix(0.1, 1.0, day), cover * 0.75);
        return vec4<f32>(c, 1.0);
    }
"#;

/// A stand-in world and how it is lit and looked at.
struct Scene {
    verts: Vec<V>,
    eye: [f64; 3],
    look: [f32; 3],
    /// The world's light (its colour multiplied in), and the sky's colour.
    light: [f32; 3],
    sky: [f32; 3],
    /// The world's clock, for the vanilla tufts' waving, and the wind they wave in (x, z).
    seconds: f32,
    wind: [f32; 2],
    /// The way to the sun and the daylight (as `Frame::sun`), the water's tint (the biome's), the cloud cover and the
    /// rain, and the water's surface the eye is under (fogged), if it is.
    sun: [f32; 4],
    tint: [f32; 3],
    cover: f32,
    rain: f32,
    under: Option<f32>,
    /// The camera's pose multiplied into the view as the game's is (its view bobbing as the player walks).
    pose: glam::Mat4,
    /// How far out of the light the faces drawn next are (`V::dark`).
    dark: f32,
}

/// `GameRenderer.bobView`'s pose at walked distance `walked` and bob `bob`: its turn, and the shift it puts before it.
fn bob_pose(walked: f32, bob: f32) -> (glam::Mat4, glam::Vec3) {
    use std::f32::consts::PI;
    let shift = glam::Vec3::new((walked * PI).sin() * bob * 0.5, -((walked * PI).cos() * bob).abs(), 0.0);
    let turn = glam::Mat4::from_rotation_z(((walked * PI).sin() * bob * 3.0).to_radians())
        * glam::Mat4::from_rotation_x((((walked * PI - 0.2).cos() * bob).abs() * 5.0).to_radians());
    (turn, shift)
}

/// Vanilla's water tint (`0x3F76E4`), and a swamp's (`0x617B64`).
const PLAIN_WATER: [f32; 3] = [0.247, 0.463, 0.894];
const SWAMP_WATER: [f32; 3] = [0.38, 0.482, 0.392];

impl Scene {
    fn new(eye: [f64; 3], look: [f32; 3]) -> Self {
        Self {
            verts: Vec::new(),
            eye,
            look,
            light: [1.0; 3],
            sky: [0.5, 0.69, 0.95],
            seconds: 0.0,
            wind: [1.0, 0.0],
            sun: SUN,
            tint: PLAIN_WATER,
            cover: 0.0,
            rain: 0.0,
            under: None,
            pose: glam::Mat4::IDENTITY,
            dark: 0.0,
        }
    }
    /// The game's view bobbing (`GameRenderer.bobView`) at walked distance `walked` (its phase) and bob `bob` (0.1
    /// walking or running, 0 standing).
    fn bobbing(&mut self, walked: f32, bob: f32) {
        let (turn, shift) = bob_pose(walked, bob);
        self.pose = glam::Mat4::from_translation(shift) * turn;
    }
    /// Water as the game has it over x z: its bed's top at `bed` (`bed_kind`), its surface at `y`.
    fn water(&mut self, x: [f32; 2], z: [f32; 2], y: f32, bed: f32, bed_kind: f32) {
        self.floor(x, z, bed, bed_kind);
        self.floor(x, z, y, kind::WATER);
    }
    /// The land and water of `terrain` over x z (blocks), as the game would draw them: each column's top, and its
    /// sides down to its neighbours'; over water its bed (`bed_kind`) and the water's surface.
    fn terrain(&mut self, terrain: &dyn Terrain, x: [i32; 2], z: [i32; 2], bed_kind: f32) {
        // (the top of what is solid in a column, its kind, and the water's surface over it)
        let solid = |cx: i32, cz: i32| -> Option<(f32, f32, Option<f32>)> {
            let c = terrain.column(cx, cz)?;
            if c.water {
                let bed = terrain.bed(cx, cz).unwrap_or(c.ground_top - 3);
                Some(((bed + 1) as f32, bed_kind, Some(c.ground_top as f32 + SURFACE)))
            } else {
                let g = c.ground.wrapping_sub(class::GROUND);
                use crate::habitat::Ground;
                let k = if c.ground < class::GROUND {
                    kind::ROCK
                } else if g == Ground::Sand as u8 || g == Ground::RedSand as u8 {
                    kind::SAND
                } else if g == Ground::Grass as u8 {
                    kind::LAWN
                } else if g == Ground::Mud as u8 {
                    kind::MUD
                } else if g == Ground::Dirt as u8 || g == Ground::Podzol as u8 {
                    kind::DIRT
                } else {
                    kind::ROCK
                };
                Some(((c.ground_top + 1) as f32, k, None))
            }
        };
        for cz in z[0]..z[1] {
            for cx in x[0]..x[1] {
                let Some((top, k, water)) = solid(cx, cz) else { continue };
                let (x0, z0) = (cx as f32, cz as f32);
                self.floor([x0, x0 + 1.0], [z0, z0 + 1.0], top, k);
                if let Some(y) = water {
                    self.floor([x0, x0 + 1.0], [z0, z0 + 1.0], y, kind::WATER);
                }
                let side = if k == kind::LAWN { kind::DIRT } else { k };
                for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let Some((theirs, _, _)) = solid(cx + dx, cz + dz) else { continue };
                    if theirs >= top {
                        continue;
                    }
                    let (ax, az, bx, bz) = match (dx, dz) {
                        (1, 0) => (x0 + 1.0, z0, x0 + 1.0, z0 + 1.0),
                        (-1, 0) => (x0, z0, x0, z0 + 1.0),
                        (0, 1) => (x0, z0 + 1.0, x0 + 1.0, z0 + 1.0),
                        _ => (x0, z0, x0 + 1.0, z0),
                    };
                    self.quad([[ax, theirs, az], [bx, theirs, bz], [bx, top, bz], [ax, top, az]], side);
                }
            }
        }
    }
    fn quad(&mut self, corners: [[f32; 3]; 4], kind: f32) {
        for i in [0, 1, 2, 0, 2, 3] {
            self.verts.push(V { pos: corners[i], kind, uv: [0.0; 2], sway: 0.0, dark: self.dark });
        }
    }
    /// A level rectangle at `y`.
    fn floor(&mut self, x: [f32; 2], z: [f32; 2], y: f32, kind: f32) {
        self.quad([[x[0], y, z[0]], [x[1], y, z[0]], [x[1], y, z[1]], [x[0], y, z[1]]], kind);
    }
    /// A box (its four sides and its top).
    fn cube(&mut self, lo: [f32; 3], hi: [f32; 3], kind: f32) {
        let ([a, b, c], [d, e, f]) = (lo, hi);
        self.quad([[a, b, c], [d, b, c], [d, e, c], [a, e, c]], kind);
        self.quad([[a, b, f], [d, b, f], [d, e, f], [a, e, f]], kind);
        self.quad([[a, b, c], [a, b, f], [a, e, f], [a, e, c]], kind);
        self.quad([[d, b, c], [d, b, f], [d, e, f], [d, e, c]], kind);
        self.floor([a, d], [c, f], e, kind);
    }
    /// A vanilla grass tuft standing at `foot`: two crossed planes, as the game draws one.
    fn tuft(&mut self, foot: [f32; 3], height: f32, turn: f32, sway: bool) {
        for q in 0..2 {
            let t = turn + q as f32 * std::f32::consts::FRAC_PI_2;
            let (dx, dz) = (t.cos() * 0.45, t.sin() * 0.45);
            let corners = [
                ([foot[0] - dx, foot[1], foot[2] - dz], [0.0, 0.0]),
                ([foot[0] + dx, foot[1], foot[2] + dz], [1.0, 0.0]),
                ([foot[0] + dx, foot[1] + height, foot[2] + dz], [1.0, 1.0]),
                ([foot[0] - dx, foot[1] + height, foot[2] - dz], [0.0, 1.0]),
            ];
            for i in [0, 1, 2, 0, 2, 3] {
                let (pos, uv) = corners[i];
                self.verts.push(V { pos, kind: kind::TUFT, uv, sway: f32::from(u8::from(sway)), dark: 0.0 });
            }
        }
    }
}

/// A grass tuft's texture, drawn here (not vanilla's, which isn't the mod's to ship): grey blades on clear, each
/// digit a shade, for the biome's tint to colour.
const BLADES: [&str; 16] = [
    "................",
    "......7.........",
    "......7.....8...",
    "..6...76....8...",
    "..6...67...87...",
    "..56..67...7....",
    "...6..56..77..7.",
    "...65.56..76..7.",
    "7..55.45.66..76.",
    "6..45.45.56..6..",
    "65.44.44.55.65..",
    "55.34.34.45.55.6",
    "45.34.33.44.45.5",
    "34334.3334434445",
    "3333433333433344",
    "2333322333332333",
];

/// `BLADES` as RGBA texels, and its mip levels: each the mean colour of what is solid under it, its alpha set so it
/// covers as much as the full texture does (as the game's own mip levels of a cut-out texture keep their coverage).
fn tuft_levels() -> Vec<Vec<u8>> {
    let mut level: Vec<[f32; 4]> = BLADES
        .iter()
        .flat_map(|row| row.bytes())
        .map(|b| match b {
            b'0'..=b'9' => {
                let v = (120.0 + 16.0 * f32::from(b - b'0')) / 255.0;
                [v, v, v, 1.0]
            }
            _ => [0.0; 4],
        })
        .collect();
    let coverage = level.iter().filter(|t| t[3] >= 0.5).count() as f32 / 256.0;
    let bytes = |l: &[[f32; 4]]| l.iter().flat_map(|t| t.map(|c| (c.clamp(0.0, 1.0) * 255.0).round() as u8)).collect::<Vec<u8>>();
    let mut out = vec![bytes(&level)];
    let mut side = 16;
    while side > 1 {
        side /= 2;
        let mut next = vec![[0.0f32; 4]; side * side];
        for y in 0..side {
            for x in 0..side {
                let mut sum = [0.0f32; 4];
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    let t = level[(2 * y + dy) * side * 2 + 2 * x + dx];
                    for c in 0..3 {
                        sum[c] += t[c] * t[3];
                    }
                    sum[3] += t[3];
                }
                let a = sum[3] / 4.0;
                next[y * side + x] = if sum[3] > 0.0 { [sum[0] / sum[3], sum[1] / sum[3], sum[2] / sum[3], a] } else { [0.0; 4] };
            }
        }
        // (the alpha scaled so as many texels pass the cut as the full texture's share)
        let (mut lo, mut hi) = (0.5f32, 8.0f32);
        for _ in 0..24 {
            let mid = 0.5 * (lo + hi);
            let share = next.iter().filter(|t| t[3] * mid >= 0.5).count() as f32 / (side * side) as f32;
            if share < coverage {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        let scaled: Vec<[f32; 4]> = next.iter().map(|t| [t[0], t[1], t[2], (t[3] * hi).min(1.0)]).collect();
        out.push(bytes(&scaled));
        level = next;
    }
    out
}

/// The GPU, the mod's passes, and a texture of a tuft for them, made once for all the scenes.
struct Kit {
    device: wgpu::Device,
    queue: wgpu::Queue,
    gpu: Gpu,
    /// A second set of the passes, for the pictures without the plants: so the first keeps its plants' light from
    /// frame to frame, as the game's does.
    bare: Gpu,
    world: wgpu::RenderPipeline,
    world_layout: wgpu::BindGroupLayout,
    sky: wgpu::RenderPipeline,
    tuft: wgpu::TextureView,
    nearest: wgpu::Sampler,
}

impl Kit {
    fn new() -> Option<Self> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default())).ok()?;
        eprintln!("scenes drawn on {}", adapter.get_info().name);
        let (device, queue) = pollster::block_on(adapter.request_device(&Default::default())).ok()?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let gpu = Gpu::new(&device, &queue, format).expect("the pipelines");
        let bare = Gpu::new(&device, &queue, format).expect("the pipelines");
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(WORLD.into()) });
        let attributes = wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4];
        // (one layout for the world and its sky: a pipeline's own made layout can't be shared)
        let visible = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let world_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("world"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: visible,
                    ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: visible,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 2, visibility: visible, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&world_layout)],
            ..Default::default()
        });
        let world = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout { array_stride: 32, step_mode: wgpu::VertexStepMode::Vertex, attributes: &attributes })],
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
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let sky = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("sky"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_sky"), compilation_options: Default::default(), buffers: &[] },
            primitive: Default::default(),
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_sky"), compilation_options: Default::default(), targets: &[Some(format.into())] }),
            multiview_mask: None,
            cache: None,
        });
        // the tuft, grey for the tint, as the game's sprite arrays hold vanilla's short grass: blades cut out of a
        // 16 by 16 texture, with its mip levels
        let levels = tuft_levels();
        let tuft_size = wgpu::Extent3d { width: 16, height: 16, depth_or_array_layers: 1 };
        let tuft = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("tuft"),
            size: tuft_size,
            mip_level_count: levels.len() as u32,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        for (level, texels) in levels.iter().enumerate() {
            let side = 16u32 >> level;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &tuft, mip_level: level as u32, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
                texels,
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(side * 4), rows_per_image: None },
                wgpu::Extent3d { width: side, height: side, depth_or_array_layers: 1 },
            );
        }
        let tuft = tuft.create_view(&wgpu::TextureViewDescriptor { dimension: Some(wgpu::TextureViewDimension::D2Array), ..Default::default() });
        // (as the game's sprite sampler: nearest, mip levels nearest)
        let nearest = device.create_sampler(&wgpu::SamplerDescriptor { address_mode_u: wgpu::AddressMode::Repeat, address_mode_v: wgpu::AddressMode::Repeat, ..Default::default() });
        Some(Self { device, queue, gpu, bare, world, world_layout, sky, tuft, nearest })
    }

    /// `draw` with the second set of passes.
    fn draw_bare(&mut self, scene: &Scene, frame: &Frame) -> Vec<u8> {
        std::mem::swap(&mut self.gpu, &mut self.bare);
        let picture = self.draw(scene, frame);
        std::mem::swap(&mut self.gpu, &mut self.bare);
        picture
    }

    /// Draws `scene`, then `frame` over it with the mod's passes; the picture, RGBA.
    fn draw(&mut self, scene: &Scene, frame: &Frame) -> Vec<u8> {
        self.draw_at(scene, frame, SIZE, 1).0
    }

    /// `draw` at `size`, the passes drawn `repeat` times over: the picture, and what the passes cost the GPU a frame
    /// (ms; the world drawn and waited for before them).
    fn draw_at(&mut self, scene: &Scene, frame: &Frame, size: [u32; 2], repeat: u32) -> (Vec<u8>, f64) {
        let (device, queue) = (&self.device, &self.queue);
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let extent = wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 };
        let texture = |label, format, usage| {
            device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: extent, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] })
        };
        let color = texture("world", format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST);
        let depth = texture("world depth", DEPTH, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
        let (color_view, depth_view) = (color.create_view(&Default::default()), depth.create_view(&Default::default()));
        let look = glam::Vec3::from(scene.look).normalize();
        let view = scene.pose * glam::Mat4::look_to_rh(glam::Vec3::ZERO, look, glam::Vec3::Y);
        let view_proj = glam::Mat4::perspective_rh(70f32.to_radians(), size[0] as f32 / size[1] as f32, 1000.0, 0.05) * view;
        let eye = scene.eye;
        // (the world's vertices from the camera's block, so f32 keeps them sharp; the water last, laid over what
        // is under it, as the game draws its translucent terrain after the rest)
        let water = |v: &V| (v.kind - kind::WATER).abs() < 0.1;
        let verts: Vec<V> = scene.verts.iter().filter(|v| !water(v)).chain(scene.verts.iter().filter(|v| water(v))).copied().collect();
        let buffer = |usage, bytes: &[u8]| {
            let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes.len() as u64, usage: usage | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
            queue.write_buffer(&buffer, 0, bytes);
            buffer
        };
        let vertex_buffer = buffer(wgpu::BufferUsages::VERTEX, bytemuck::cast_slice(&verts));
        let mut uniform = view_proj.to_cols_array().to_vec();
        uniform.extend([eye[0] as f32, eye[1] as f32, eye[2] as f32, scene.seconds]);
        uniform.extend([scene.light[0], scene.light[1], scene.light[2], 1.0]);
        uniform.extend([scene.sky[0], scene.sky[1], scene.sky[2], 1.0]);
        uniform.extend([scene.wind[0], scene.wind[1], 0.0, 0.0]);
        uniform.extend(view_proj.inverse().to_cols_array());
        uniform.extend(scene.sun);
        uniform.extend([scene.tint[0], scene.tint[1], scene.tint[2], scene.under.unwrap_or(-1.0e4)]);
        uniform.extend([scene.cover, scene.rain, 0.0, 0.0]);
        let uniform = buffer(wgpu::BufferUsages::UNIFORM, bytemuck::cast_slice(&uniform));
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.world_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: uniform.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&self.tuft) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&self.nearest) },
            ],
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let [r, g, b] = scene.sky.map(f64::from);
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a: 1.0 }), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &depth_view,
                    depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
                    stencil_ops: None,
                }),
                ..Default::default()
            });
            pass.set_bind_group(0, &group, &[]);
            pass.set_pipeline(&self.sky);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(&self.world);
            pass.set_vertex_buffer(0, vertex_buffer.slice(..));
            pass.draw(0..verts.len() as u32, 0..1);
        }
        // (the world drawn and waited for, so what follows is the passes' alone)
        queue.submit([encoder.finish()]);
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        let validation = device.push_error_scope(wgpu::ErrorFilter::Validation);
        // (each draw submitted and waited for on its own, as a frame is: the passes read back what they counted
        // between frames)
        let started = std::time::Instant::now();
        for _ in 0..repeat {
            let mut encoder = device.create_command_encoder(&Default::default());
            self.gpu.draw(
                frame,
                Target {
                    device,
                    queue,
                    encoder: &mut encoder,
                    color: &color,
                    color_view: &color_view,
                    size,
                    depth: &depth_view,
                    depth_size: size,
                    view_proj,
                    camera: glam::DVec3::from(eye),
                    sprites: Some((&self.tuft, &self.nearest)),
                },
            );
            queue.submit([encoder.finish()]);
            device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        }
        let cost = started.elapsed().as_secs_f64() * 1000.0 / f64::from(repeat);
        let mut encoder = device.create_command_encoder(&Default::default());
        let read = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: u64::from(size[0] * size[1] * 4),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        encoder.copy_texture_to_buffer(
            color.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &read, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(size[0] * 4), rows_per_image: None } },
            extent,
        );
        queue.submit([encoder.finish()]);
        if let Some(error) = pollster::block_on(validation.pop()) {
            panic!("the passes are refused: {error}");
        }
        read.slice(..).map_async(wgpu::MapMode::Read, |r| r.unwrap());
        device.poll(wgpu::PollType::wait_indefinitely()).unwrap();
        (read.slice(..).get_mapped_range().unwrap().to_vec(), cost)
    }
}

/// `target/scenes/<tag><name>`, the tag from `WILDS_FRAME_TAG` (e.g. `before-`).
fn save(name: &str, width: usize, height: usize, rgba: &[u8]) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("target").join("scenes");
    std::fs::create_dir_all(&dir).unwrap();
    let tag = std::env::var("WILDS_FRAME_TAG").unwrap_or_default();
    std::fs::write(dir.join(format!("{tag}{name}")), png(width, height, rgba)).unwrap();
}

fn png(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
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
    out
}

static VERSION: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// A frame of the mod's with `plants` and `motes`, at `seconds`, in `wind` (x, z, strength, gust).
fn frame(plants: Vec<Plant>, motes: Vec<Drawn>, seconds: f32, wind: [f32; 4], player: [f64; 3]) -> Frame {
    Frame {
        on: true,
        plants,
        plants_version: VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
        anchor: [0, 0, 0],
        motes,
        seconds,
        wind,
        player,
        reach: 48.0,
        shimmer: 0.0,
        sun: SUN,
        waves: false,
        look: false,
        water: None,
        water_version: 0,
        far: None,
        far_version: 0,
        sea: super::CALM,
        breeze: super::NO_BREEZE,
        noise_anchor: None,
        cave_tint: [0.0; 4],
        overworld: true,
        slag: None,
        slag_version: 0,
    }
}

/// An afternoon sun, low in the south-west behind the camera's left shoulder.
const SUN: [f32; 4] = [-0.55, 0.5, -0.67, 1.0];

/// The motes of `env` over `terrain` after `seconds`, seen from `eye` looking along `look`.
fn simulate(env: &Env, terrain: &dyn Terrain, eye: [f64; 3], look: [f32; 3], seconds: f32) -> Vec<Drawn> {
    let mut motes = motes::Motes::new();
    let l = glam::Vec3::from(look).normalize();
    for _ in 0..(seconds * 60.0) as usize {
        motes.step(1.0 / 60.0, eye, l.into(), env, 1.0, terrain);
    }
    let mut drawn = Vec::new();
    motes.draw(eye, env, &mut drawn);
    drawn
}

// ---- the river ----------------------------------------------------------------------------------------------------

/// A stream eight blocks wide (z 6 to 14) running east at `speed` blocks a second, its surface falling `fall` a
/// block (steeper below `steep_below`, x), maybe a rock standing in it (x 1 to 3, z 9 to 11); its water's top block
/// at y 62, lawn either side, its top at 63. Its flow is read as Ranges' map gives it: the current at the nearest
/// point of a lattice four blocks apart, and the roughness as Ranges works it out (senses.rs: the surface's fall
/// downstream and the current's speed).
struct River {
    speed: f32,
    fall: f32,
    rock: bool,
    /// West of this the stream falls steeply (0.15 a block): the run below a fall.
    steep_below: f64,
}
/// A calm lowland river, a boulder in it.
const CALM: River = River { speed: 1.1, fall: 0.0, rock: true, steep_below: f64::MIN };
const RIVER_Z: [i32; 2] = [6, 14];
fn rock(x: i32, z: i32) -> bool {
    (1..3).contains(&x) && (9..11).contains(&z)
}
/// Ranges' roughness (senses.rs `flow_at`).
fn roughness(fall: f32, speed: f32) -> f32 {
    (crate::env::smoothstep(0.02, 0.2, fall) + 0.6 * crate::env::smoothstep(0.8, 2.2, speed)).min(1.0)
}
impl Terrain for River {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        Some(if self.rock && rock(x, z) {
            Column { ground_top: 62, ground: class::SOLID, water: false, flowing: false }
        } else if (RIVER_Z[0]..RIVER_Z[1]).contains(&z) {
            Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
        } else {
            Column { ground_top: 62, ground: class::GROUND, water: false, flowing: false }
        })
    }
    fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        // (Ranges' lattice: the point nearest, four blocks apart)
        let (px, pz) = ((x / 4.0).round() * 4.0, (z / 4.0).round() * 4.0);
        let (bx, bz) = (px.floor() as i32, pz.floor() as i32);
        if !(RIVER_Z[0]..RIVER_Z[1]).contains(&bz) || self.rock && rock(bx, bz) {
            return None;
        }
        // (slower in the rock's wake)
        let wake = self.rock && (3.0..7.0).contains(&px) && (pz - 10.0).abs() < 2.5;
        let speed = if wake { self.speed * 0.45 } else { self.speed };
        let fall = if px < self.steep_below { 0.15 } else { self.fall };
        Some([speed, 0.0, roughness(fall, speed)])
    }
}

fn river_scene(rock: bool) -> Scene {
    let mut s = Scene::new([-5.5, 66.2, 0.5], [0.45, -0.5, 1.0]);
    let (z0, z1) = (RIVER_Z[0] as f32, RIVER_Z[1] as f32);
    s.floor([-60.0, 80.0], [-30.0, z0], 63.0, kind::LAWN);
    s.floor([-60.0, 80.0], [z1, 90.0], 63.0, kind::LAWN);
    s.water([-60.0, 80.0], [z0, z1], 62.0 + SURFACE, 60.0, kind::DIRT);
    if rock {
        s.cube([1.0, 60.0, 9.0], [3.0, 63.4, 11.0], kind::ROCK);
    }
    s.quad([[-60.0, 60.0, z1], [80.0, 60.0, z1], [80.0, 63.0, z1], [-60.0, 63.0, z1]], kind::DIRT);
    s
}

/// A big river, forty-eight blocks across (z 6 to 54), running east: fastest in its middle (2.6 blocks a second),
/// slack by its banks, deeper in the middle (its bed 56 there, 60 by the banks), over a rapid from x 20 to 40 (the
/// surface falling 0.15 a block there, as Ranges reads it); lawn either side, its top at 63.
struct Wide;
const WIDE_Z: [i32; 2] = [6, 54];
impl Terrain for Wide {
    fn column(&self, _x: i32, z: i32) -> Option<Column> {
        Some(if (WIDE_Z[0]..WIDE_Z[1]).contains(&z) {
            Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
        } else {
            Column { ground_top: 62, ground: class::GROUND, water: false, flowing: false }
        })
    }
    fn bed(&self, _x: i32, z: i32) -> Option<i32> {
        (WIDE_Z[0]..WIDE_Z[1]).contains(&z).then(|| 59 - (4.0 * (1.0 - wide_off(f64::from(z) + 0.5).powi(2))) as i32)
    }
    fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        let off = wide_off(z);
        (off < 1.0).then(|| {
            let speed = (0.5 + 2.1 * (1.0 - off * off)) as f32;
            let fall = if (20.0..40.0).contains(&x) { 0.15 } else { 0.0 };
            [speed, 0.0, roughness(fall, speed)]
        })
    }
}
/// How far z is off the big river's middle: 0 there, 1 at its banks.
fn wide_off(z: f64) -> f64 {
    let (a, b) = (f64::from(WIDE_Z[0]), f64::from(WIDE_Z[1]));
    ((z - (a + b) / 2.0) / ((b - a) / 2.0)).abs()
}
fn wide_scene() -> Scene {
    let mut s = Scene::new([-12.5, 68.5, 2.5], [1.0, -0.3, 0.6]);
    let (z0, z1) = (WIDE_Z[0] as f32, WIDE_Z[1] as f32);
    s.floor([-80.0, 140.0], [-30.0, z0], 63.0, kind::LAWN);
    s.floor([-80.0, 140.0], [z1, 140.0], 63.0, kind::LAWN);
    s.water([-80.0, 140.0], [z0, z1], 62.0 + SURFACE, 57.0, kind::DIRT);
    s.quad([[-80.0, 57.0, z1], [140.0, 57.0, z1], [140.0, 63.0, z1], [-80.0, 63.0, z1]], kind::DIRT);
    s
}

/// The river below a fall: a cliff west of x -2 (its top at 70), the water falling down its face into the stream,
/// looked at from downstream.
fn fall_scene() -> Scene {
    let mut s = river_scene(false);
    s.eye = [14.0, 66.6, 2.5];
    s.look = [-0.85, -0.3, 0.42];
    s.cube([-30.0, 60.0, -30.0], [-2.0, 70.0, 90.0], kind::ROCK);
    let (z0, z1) = (RIVER_Z[0] as f32, RIVER_Z[1] as f32);
    s.quad([[-1.98, 62.9, z0], [-1.98, 62.9, z1], [-1.98, 70.0, z1], [-1.98, 70.0, z0]], kind::WATER);
    s
}

// ---- the shore ----------------------------------------------------------------------------------------------------

/// The sea north of z 10 (its water's top block at y 62), a sand beach south of it (its top at 63).
struct Shore;
impl Terrain for Shore {
    fn column(&self, _x: i32, z: i32) -> Option<Column> {
        Some(if z >= 10 {
            Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
        } else {
            Column { ground_top: 62, ground: class::GROUND + crate::habitat::Ground::Sand as u8, water: false, flowing: false }
        })
    }
}

fn shore_scene() -> Scene {
    let mut s = Scene::new([0.5, 65.4, 1.0], [0.2, -0.3, 1.0]);
    s.floor([-80.0, 80.0], [-30.0, 10.0], 63.0, kind::SAND);
    s.water([-80.0, 80.0], [10.0, 400.0], 62.0 + SURFACE, 58.0, kind::SAND);
    s
}

// ---- the hot spring -----------------------------------------------------------------------------------------------

/// A pool (x -3 to 4, z 9 to 15) in a rim of travertine, lawn round it.
struct Spring;
fn pool(x: i32, z: i32) -> bool {
    (-3..4).contains(&x) && (9..15).contains(&z)
}
impl Terrain for Spring {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        Some(if pool(x, z) {
            Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
        } else {
            Column { ground_top: 62, ground: class::SOLID, water: false, flowing: false }
        })
    }
}

fn spring_scene() -> Scene {
    let mut s = Scene::new([0.5, 64.9, -1.5], [0.0, -0.12, 1.0]);
    s.floor([-80.0, 80.0], [-30.0, 8.0], 63.0, kind::LAWN);
    s.floor([-80.0, 80.0], [16.0, 200.0], 63.0, kind::LAWN);
    s.floor([-80.0, -4.0], [8.0, 16.0], 63.0, kind::LAWN);
    s.floor([5.0, 80.0], [8.0, 16.0], 63.0, kind::LAWN);
    // (the rim, a block wide)
    s.floor([-4.0, 5.0], [8.0, 9.0], 63.0, kind::TRAVERTINE);
    s.floor([-4.0, 5.0], [15.0, 16.0], 63.0, kind::TRAVERTINE);
    s.floor([-4.0, -3.0], [9.0, 15.0], 63.0, kind::TRAVERTINE);
    s.floor([4.0, 5.0], [9.0, 15.0], 63.0, kind::TRAVERTINE);
    s.water([-3.0, 4.0], [9.0, 15.0], 62.0 + SURFACE, 60.0, kind::TRAVERTINE);
    s
}

fn spring_env(day: bool) -> Env {
    Env {
        sun_dir: [SUN[0], SUN[1], SUN[2]],
        springs: 1.0,
        vent: [0.5, 62.9, 12.0],
        vent_size: 7.0,
        vent_column: true,
        sun: if day { 1.0 } else { 0.0 },
        wind: [0.8, 0.6],
        wind_speed: 0.25,
        gust: 0.4,
        ..Env::default()
    }
}

// ---- the meadow ---------------------------------------------------------------------------------------------------

const EYE: f64 = 1.62;

/// Lawn at y 0, sunlit east of x 0: the mod's plants on most blocks, the game's own tufts (waving, as a shader pack
/// waves them) on the rest; `sway` false holds the mod's plants still, to see whether their colour moves anyway.
fn meadow(seconds: f32, sway: bool, tufts: bool) -> (Scene, Frame) {
    let mut s = Scene::new([0.0, EYE, 0.0], [0.0, -0.2, 1.0]);
    s.floor([-60.0, 60.0], [0.2, 120.0], 0.0, kind::LAWN_SPLIT);
    s.seconds = seconds;
    s.wind = [1.0, 0.0];
    let mut plants = Vec::new();
    for z in 1..40 {
        for x in -20..20 {
            let h = crate::scan::hash3(x, 0, z, 7);
            let n = |shift: u32| ((h >> shift) & 255) as f32 / 255.0;
            let foot = [x as f32 + 0.5 + (n(0) - 0.5) * 0.5, 0.0, z as f32 + 0.5 + (n(8) - 0.5) * 0.5];
            if h % 100 >= 55 {
                // (a vanilla tuft on the block: the mod plants none where the game has one)
                if tufts {
                    s.tuft(foot, 0.75, n(24) * 3.14, true);
                }
                continue;
            }
            plants.push(Plant {
                at: [foot[0], 0.0, foot[2], 0.6 + 0.5 * n(16)],
                tint: [115, 158, 64, if sway { 255 } else { 0 }],
                ground: [115, 158, 64, 255],
                more: [0.0, n(24) * 3.14, n(4), 0.0],
            });
        }
    }
    let f = frame(plants, Vec::new(), seconds, [1.0, 0.0, 0.9, 0.9], [-0.5, 0.0, -30.0]);
    (s, f)
}

/// The mean colour (0 to 255) of the pixels where `with` differs from `without`, inside `area` (x0 y0 x1 y1), and how
/// many there are.
fn mean_changed(with: &[u8], without: &[u8], area: [usize; 4]) -> ([f32; 3], usize) {
    let (mut sum, mut n) = ([0.0f32; 3], 0usize);
    for y in area[1]..area[3] {
        for x in area[0]..area[2] {
            let i = (y * SIZE[0] as usize + x) * 4;
            if with[i..i + 3] != without[i..i + 3] {
                for c in 0..3 {
                    sum[c] += f32::from(with[i + c]);
                }
                n += 1;
            }
        }
    }
    (sum.map(|s| s / n.max(1) as f32), n)
}

/// A strip of the same `area` of several pictures, each enlarged `zoom` times, side by side.
fn strip(pictures: &[Vec<u8>], area: [usize; 4], zoom: usize) -> (usize, usize, Vec<u8>) {
    let (w, h) = ((area[2] - area[0]) * zoom, (area[3] - area[1]) * zoom);
    let gap = 6;
    let width = pictures.len() * (w + gap) - gap;
    let mut out = vec![255u8; width * h * 4];
    for (k, p) in pictures.iter().enumerate() {
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = (area[0] + x / zoom, area[1] + y / zoom);
                let i = (sy * SIZE[0] as usize + sx) * 4;
                let o = (y * width + k * (w + gap) + x) * 4;
                out[o..o + 4].copy_from_slice(&p[i..i + 4]);
            }
        }
    }
    (width, h, out)
}

#[test]
fn scenes_for_the_eye() {
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: the scenes were not drawn");
        return;
    };
    let w = SIZE[0] as usize;
    let h = SIZE[1] as usize;

    // the rivers: a calm lowland river round a boulder (a little foam riding the current, gathering by the banks,
    // a short wake behind the boulder); a fast steep stream (rapids); the foot of a fall (white water)
    let fall_env = Env { foam: 1.0, white: 1.0, fall_at: [-1.5, 63.0, 10.0], fall_width: 8.0, sun: 1.0, ..Env::default() };
    let fast = River { speed: 2.4, fall: 0.08, rock: false, steep_below: f64::MIN };
    let below = River { speed: 1.4, fall: 0.0, rock: false, steep_below: 5.0 };
    let rivers: [(&str, Scene, &River); 3] = [("river.png", river_scene(true), &CALM), ("river-fast.png", river_scene(false), &fast), ("river-fall.png", fall_scene(), &below)];
    for (name, scene, terrain) in rivers {
        // (the foam's reading of a stream, as lib.rs makes it: its points in reach, the rougher the more)
        let mut foam = 0.0f32;
        for i in -6..=6 {
            for j in -6..=6 {
                if let Some([_, _, rough]) = terrain.flow(scene.eye[0] + f64::from(i * 4), scene.eye[2] + f64::from(j * 4)) {
                    foam += 0.2 + 0.8 * rough;
                }
            }
        }
        let env = Env { foam: (foam / 10.0).min(1.0), ..if name == "river-fall.png" { fall_env } else { Env { sun: 1.0, wind: [0.0, 1.0], wind_speed: 0.3, ..Env::default() } } };
        let drawn = simulate(&env, terrain, scene.eye, scene.look, 20.0);
        let bare = kit.draw(&scene, &frame(Vec::new(), Vec::new(), 20.0, [0.0, 1.0, 0.3, 0.4], [0.0; 3]));
        let full = kit.draw(&scene, &frame(Vec::new(), drawn.clone(), 20.0, [0.0, 1.0, 0.3, 0.4], [0.0; 3]));
        save(name, w, h, &full);
        // (how much of the water shows foam: its pixels that are the water's in the bare picture)
        let (water, foamy) = (0..w * h).fold((0usize, 0usize), |(n, f), i| {
            let (p, q) = (&bare[i * 4..i * 4 + 3], &full[i * 4..i * 4 + 3]);
            let is_water = u16::from(p[2]) > u16::from(p[0]) + 25 && p[2] > p[1] && i / w > 160;
            (n + usize::from(is_water), f + usize::from(is_water && q.iter().zip(p).any(|(a, b)| a.abs_diff(*b) > 24)))
        });
        eprintln!("{name}: env foam {:.2}, {} motes; {foamy} of {water} water pixels show foam ({:.1}%)", env.foam, drawn.len(), 100.0 * foamy as f32 / water.max(1) as f32);
    }

    // the shore: a wave breaking along the beach and washing up it, then drawing back; the swell coming in
    let scene = shore_scene();
    let env = Env { breakers: 0.9, sea: 1.0, sea_way: [0.0, 1.0], sun: 1.0, wind: [0.0, -1.0], wind_speed: 0.6, gust: 0.6, ..Env::default() };
    for (name, seconds) in [("shore.png", 15.6), ("shore-drawing-back.png", 19.0)] {
        let drawn = simulate(&env, &Shore, scene.eye, scene.look, seconds);
        let bare = kit.draw(&scene, &frame(Vec::new(), Vec::new(), seconds, [0.0, -1.0, 0.6, 0.6], [0.0; 3]));
        let full = kit.draw(&scene, &frame(Vec::new(), drawn.clone(), seconds, [0.0, -1.0, 0.6, 0.6], [0.0; 3]));
        save(name, w, h, &full);
        let (color, px) = mean_changed(&full, &bare, [0, 0, w, h]);
        eprintln!("{name}: {} motes, {px} pixels changed, mean {color:?}", drawn.len());
    }

    // the hot spring, by day and by night
    for (name, day) in [("spring-day.png", true), ("spring-night.png", false)] {
        let mut scene = spring_scene();
        if !day {
            scene.light = [0.09, 0.11, 0.2];
            scene.sky = [0.02, 0.03, 0.07];
        }
        let env = spring_env(day);
        let drawn = simulate(&env, &Spring, scene.eye, scene.look, 25.0);
        let lit = |mut f: Frame| {
            if !day {
                f.sun = [0.55, -0.5, 0.67, 0.0];
            }
            f
        };
        let bare = kit.draw(&scene, &lit(frame(Vec::new(), Vec::new(), 25.0, [0.8, 0.6, 0.25, 0.4], [0.0; 3])));
        let full = kit.draw(&scene, &lit(frame(Vec::new(), drawn.clone(), 25.0, [0.8, 0.6, 0.25, 0.4], [0.0; 3])));
        save(name, w, h, &full);
        let (color, px) = mean_changed(&full, &bare, [0, 0, w, h]);
        eprintln!("{name}: {} motes, {px} pixels changed, mean {color:?}", drawn.len());
    }

    // the meadow in a strong wind, drawn frame after frame (60 a second, as the game draws it): the mod's plants
    // beside the game's own tufts, which wave too (as a shader pack waves them)
    let sunlit = [250, 380, 550, 560];
    let moments: Vec<usize> = (0..6).map(|k| 30 + k * 22).collect();
    let sequence = |kit: &mut Kit, sway: bool, tufts: bool, version: u64| {
        let mut kept = Vec::new();
        for n in 0..=*moments.last().unwrap() {
            let t = 12.0 + n as f32 / 60.0;
            let (scene, mut f) = meadow(t, sway, tufts);
            f.plants_version = version;
            let full = kit.draw(&scene, &f);
            if moments.contains(&n) {
                let bare = kit.draw_bare(&scene, &frame(Vec::new(), Vec::new(), t, f.wind, f.player));
                kept.push((full, bare, t));
            }
        }
        kept
    };
    let swaying = sequence(&mut kit, true, true, 1 << 40);
    let pictures: Vec<Vec<u8>> = swaying.iter().map(|(full, _, _)| full.clone()).collect();
    let (sw, sh, picture) = strip(&pictures, sunlit, 2);
    save("plants-sway.png", sw, sh, &picture);
    save("plants.png", w, h, &pictures[0]);
    for (k, (full, bare, t)) in swaying.iter().enumerate() {
        let (c, n) = mean_changed(full, bare, sunlit);
        // (the game's own tufts in the same stretch, beside them: the colour to match)
        let (scene, _) = meadow(*t, true, false);
        let no_tufts = kit.draw_bare(&scene, &frame(Vec::new(), Vec::new(), *t, [1.0, 0.0, 0.9, 0.9], [0.0; 3]));
        let (v, vn) = mean_changed(bare, &no_tufts, sunlit);
        eprintln!("plants at moment {k}: {n} pixels of the mod's, mean {c:?}; the game's tufts beside them {vn} pixels, mean {v:?}");
    }
    // close by: the blades cut out of the texture, as the game's are, lit by their ground
    {
        let (mut scene, f) = meadow(12.0, true, true);
        scene.look = [0.2, -0.75, 1.0];
        let _ = kit.draw(&scene, &f);
        let close = kit.draw(&scene, &f);
        save("plants-close.png", w, h, &close);
    }
    // the same, the mod's plants held still and nothing waving in front of them: only what their light reads could
    // move their colour now
    let still = sequence(&mut kit, false, false, 2 << 40);
    let mine = |k: usize| {
        let (with, without, _) = &still[k];
        (0..w * h).map(|i| with[i * 4..i * 4 + 3] != without[i * 4..i * 4 + 3]).collect::<Vec<bool>>()
    };
    let every: Vec<bool> = (0..6).map(mine).fold(vec![true; w * h], |a, b| a.iter().zip(b).map(|(x, y)| *x && y).collect());
    let (mut moved, mut most, mut count) = (0usize, 0i32, 0usize);
    for i in (0..w * h).filter(|&i| every[i]) {
        count += 1;
        let first = &still[0].0[i * 4..i * 4 + 3];
        let worst = (1..6).map(|k| (0..3).map(|c| (i32::from(still[k].0[i * 4 + c]) - i32::from(first[c])).abs()).max().unwrap()).max().unwrap();
        most = most.max(worst);
        moved += usize::from(worst > 4);
    }
    eprintln!("plants held still: {moved} of {count} of their pixels changed colour by more than 4/255 (the most {most})");
}

// ---- the waves ----------------------------------------------------------------------------------------------------

/// A beach: the sea north of z 10, its bed shelving a block down for every four out (from 61 to 48); sand south of
/// it, its top at 63 (a hair over the water's surface, as vanilla's beaches are); a rocky headland east of x 12, its
/// top at 67, standing in the sea to z 10.
struct Beach;
fn headland(x: i32, z: i32) -> bool {
    x >= 12 && (2..10).contains(&z)
}
impl Terrain for Beach {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        Some(if headland(x, z) {
            Column { ground_top: 66, ground: class::SOLID, water: false, flowing: false }
        } else if z >= 10 {
            Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
        } else {
            Column { ground_top: 62, ground: class::GROUND + crate::habitat::Ground::Sand as u8, water: false, flowing: false }
        })
    }
    fn bed(&self, _x: i32, z: i32) -> Option<i32> {
        (z >= 10).then(|| (61 - (z - 10) / 4).max(48))
    }
    fn bed_light(&self, _x: i32, z: i32) -> Option<f32> {
        (z >= 10).then_some(0.95)
    }
}

fn beach_scene() -> Scene {
    let mut s = Scene::new([0.5, 65.0, 3.0], [0.35, -0.24, 1.0]);
    s.floor([-80.0, 80.0], [-30.0, 10.0], 63.0, kind::SAND);
    s.cube([12.0, 60.0, 2.0], [80.0, 67.0, 10.0], kind::ROCK);
    // (the bed shelving, a block down for every four out, from 61 to 48)
    for step in 0..14 {
        let (z0, z1) = (10.0 + 4.0 * step as f32, if step == 13 { 400.0 } else { 14.0 + 4.0 * step as f32 });
        let top = 62.0 - step as f32;
        s.floor([-80.0, 80.0], [z0, z1], top, kind::SAND);
        s.quad([[-80.0, top - 1.0, z1], [80.0, top - 1.0, z1], [80.0, top, z1], [-80.0, top, z1]], kind::SAND);
    }
    s.floor([-80.0, 80.0], [10.0, 400.0], 62.0 + SURFACE, kind::WATER);
    s
}

/// A frame of the waves over `map` (uploaded again when `version` changes), at `seconds`, moved by `sea`.
fn waves_frame(map: &Arc<WaterMap>, version: u64, seconds: f32, sea: Sea, motes: Vec<Drawn>) -> Frame {
    Frame {
        waves: true,
        water: Some(map.clone()),
        water_version: version,
        sea,
        ..frame(Vec::new(), motes, seconds, [sea.wind[0], sea.wind[1], sea.wind[2], 0.5], [0.0; 3])
    }
}

/// Pictures at half their size, `columns` to a row.
fn sheet(pictures: &[Vec<u8>], columns: usize) -> (usize, usize, Vec<u8>) {
    let (full, w, h) = (SIZE[0] as usize, SIZE[0] as usize / 2, SIZE[1] as usize / 2);
    let rows = pictures.len().div_ceil(columns);
    let gap = 4;
    let (width, height) = (columns * (w + gap) - gap, rows * (h + gap) - gap);
    let mut out = vec![255u8; width * height * 4];
    for (k, p) in pictures.iter().enumerate() {
        let (cx, cy) = (k % columns, k / columns);
        for y in 0..h {
            for x in 0..w {
                let o = ((cy * (h + gap) + y) * width + cx * (w + gap) + x) * 4;
                for c in 0..4 {
                    let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| u32::from(p[((2 * y + dy) * full + 2 * x + dx) * 4 + c])).sum();
                    out[o + c] = (sum / 4) as u8;
                }
            }
        }
    }
    (width, height, out)
}

/// How much of a picture is foam: pixels near white that weren't in `bare`, inside `area`, as a share of it.
fn foam_share(full: &[u8], bare: &[u8], area: [usize; 4]) -> f32 {
    let (mut n, mut f) = (0usize, 0usize);
    for y in area[1]..area[3] {
        for x in area[0]..area[2] {
            let i = (y * SIZE[0] as usize + x) * 4;
            n += 1;
            // (bright and grey, as foam is in any light; not sand, not sky)
            let (lo, hi) = (full[i..i + 3].iter().min().unwrap(), full[i..i + 3].iter().max().unwrap());
            let white = *lo > 140 && hi - lo < 35;
            f += usize::from(white && full[i..i + 3] != bare[i..i + 3]);
        }
    }
    f as f32 / n.max(1) as f32
}

#[test]
fn waves_for_the_eye() {
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: the waves were not drawn");
        return;
    };
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let version = || VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    // the beach in three weathers, the wind onshore: each a swell's period in six frames, a wave coming in, rising,
    // breaking and running up the sand, then drawing back
    let made = std::time::Instant::now();
    let beach = Arc::new(WaterMap::build(&Beach, [0, 3], [0.0, -1.0]));
    eprintln!("the beach's water map made in {:.1} ms", made.elapsed().as_secs_f64() * 1000.0);
    let base = beach_scene();
    let weathers = [("calm", 0.12f32, 0.0f32), ("windy", 0.65, 0.0), ("storm", 1.0, 1.0)];
    let mut windy_sea = super::CALM;
    for (name, wind, storm) in weathers {
        let mut scene = beach_scene();
        let mut sun = SUN;
        if storm > 0.0 {
            scene.light = [0.62, 0.65, 0.7];
            scene.sky = [0.45, 0.49, 0.54];
            sun[3] = 0.55;
        }
        let sea = Sea { wind: [0.0, -1.0, wind, storm], swell: 1.0, ..super::CALM };
        if name == "windy" {
            windy_sea = sea;
        }
        let period = 5.6 - 1.2 * storm;
        let v = version();
        let mut pictures = Vec::new();
        for k in 0..6 {
            let t = 30.0 + k as f32 * period / 6.0;
            let mut f = waves_frame(&beach, v, t, sea, Vec::new());
            f.sun = sun;
            let full = kit.draw(&scene, &f);
            let mut plain = frame(Vec::new(), Vec::new(), t, f.wind, [0.0; 3]);
            plain.sun = sun;
            let bare = kit.draw_bare(&scene, &plain);
            // (the surf zone and the beach in front of the camera, and the sea further out)
            let surf = foam_share(&full, &bare, [0, 300, w, h]);
            let out = foam_share(&full, &bare, [0, 200, w, 300]);
            let changed = full.chunks(4).zip(bare.chunks(4)).filter(|(a, b)| a != b).count();
            eprintln!("waves {name} {k} (t {t:.2}): {:.1}% of the picture changed; foam {:.1}% near, {:.1}% further out", 100.0 * changed as f32 / (w * h) as f32, 100.0 * surf, 100.0 * out);
            save(&format!("waves-{name}-{k}.png"), w, h, &full);
            pictures.push(full);
        }
        let (sw, sh, picture) = sheet(&pictures, 3);
        save(&format!("waves-{name}.png"), sw, sh, &picture);
    }

    // the headland, looked down on from its top: the swell slamming into its foot rather than running up it (a
    // windy day and a storm)
    for (name, wind, storm) in [("rocks-windy", 0.65f32, 0.0f32), ("rocks-storm", 1.0, 1.0)] {
        let mut scene = beach_scene();
        scene.eye = [16.5, 68.7, 8.6];
        scene.look = [-0.25, -0.62, 1.0];
        let mut sun = SUN;
        if storm > 0.0 {
            scene.light = [0.62, 0.65, 0.7];
            scene.sky = [0.45, 0.49, 0.54];
            sun[3] = 0.55;
        }
        let sea = Sea { wind: [0.0, -1.0, wind, storm], swell: 1.0, ..super::CALM };
        let period = 5.6 - 1.2 * storm;
        let v = version();
        let mut pictures = Vec::new();
        for k in 0..6 {
            let t = 30.0 + k as f32 * period / 6.0;
            let mut f = waves_frame(&beach, v, t, sea, Vec::new());
            f.sun = sun;
            let full = kit.draw(&scene, &f);
            save(&format!("waves-{name}-{k}.png"), w, h, &full);
            pictures.push(full);
        }
        let (sw, sh, picture) = sheet(&pictures, 3);
        save(&format!("waves-{name}.png"), sw, sh, &picture);
    }

    // with the waves off, or the camera under the water, the world is left exactly as the game drew it
    {
        let plain = frame(Vec::new(), Vec::new(), 30.0, [0.0, -1.0, 0.65, 0.5], [0.0; 3]);
        let vanilla = kit.draw_bare(&base, &plain);
        let off = Frame { waves: false, ..waves_frame(&beach, version(), 30.0, windy_sea, Vec::new()) };
        let under = waves_frame(&beach, version(), 30.0, Sea { under: true, ..windy_sea }, Vec::new());
        for (what, f) in [("off", off), ("under the water", under)] {
            let picture = kit.draw(&base, &f);
            let differ = picture.chunks(4).zip(vanilla.chunks(4)).filter(|(a, b)| a != b).count();
            eprintln!("waves {what}: {differ} pixels differ from the game's own picture");
            assert_eq!(differ, 0, "waves {what} changed the picture");
        }
    }

    // what they cost: the same frame drawn over and over, the waves on and off (each draw is the stand-in world,
    // the passes, and the picture read back, waited for)
    {
        let on = waves_frame(&beach, version(), 30.0, windy_sea, Vec::new());
        let off = Frame { waves: false, ..waves_frame(&beach, version(), 30.0, windy_sea, Vec::new()) };
        let _ = (kit.draw(&base, &on), kit.draw(&base, &off));
        let mut time = |f: &Frame| {
            let start = std::time::Instant::now();
            for _ in 0..30 {
                let _ = kit.draw(&base, f);
            }
            start.elapsed().as_secs_f64() * 1000.0 / 30.0
        };
        let (a, b, c, d) = (time(&off), time(&on), time(&off), time(&on));
        eprintln!("frame cost at {}x{}: waves off {:.2} ms, on {:.2} ms a frame (whole draw and read back): {:.2} ms for the waves", SIZE[0], SIZE[1], (a + c) / 2.0, (b + d) / 2.0, (b + d - a - c) / 2.0);
    }

    // the rivers: a calm lowland one round a boulder, a fast steep stream, the foot of a fall, and a big river over a rapid
    let fall_env = Env { foam: 1.0, white: 1.0, fall_at: [-1.5, 63.0, 10.0], fall_width: 8.0, sun: 1.0, waves: true, ..Env::default() };
    let fast = River { speed: 2.4, fall: 0.08, rock: false, steep_below: f64::MIN };
    let below = River { speed: 1.4, fall: 0.0, rock: false, steep_below: 5.0 };
    let rivers: [(&str, Scene, &dyn Terrain); 4] =
        [("waves-river", river_scene(true), &CALM), ("waves-river-fast", river_scene(false), &fast), ("waves-river-fall", fall_scene(), &below), ("waves-river-wide", wide_scene(), &Wide)];
    for (name, scene, terrain) in rivers {
        let centre = [scene.eye[0].floor() as i32, scene.eye[2].floor() as i32];
        let made = std::time::Instant::now();
        let map = Arc::new(WaterMap::build(terrain, centre, [0.0, 1.0]));
        let ms = made.elapsed().as_secs_f64() * 1000.0;
        let fall = name == "waves-river-fall";
        let sea = Sea {
            wind: [0.0, 1.0, 0.3, 0.0],
            fall: if fall { [-1.5, 63.0, 10.0, 1.0] } else { [0.0; 4] },
            pool: 5.8,
            ..super::CALM
        };
        let drawn = if fall { simulate(&fall_env, terrain, scene.eye, scene.look, 20.0) } else { Vec::new() };
        let v = version();
        let bare = kit.draw_bare(&scene, &frame(Vec::new(), Vec::new(), 20.0, [0.0, 1.0, 0.3, 0.4], [0.0; 3]));
        let mut moments = Vec::new();
        for k in 0..4 {
            let t = 20.0 + k as f32 * 0.4;
            moments.push(kit.draw(&scene, &waves_frame(&map, v, t, sea, drawn.clone())));
        }
        save(&format!("{name}.png"), w, h, &moments[0]);
        // (how much of the water shows foam: its pixels that are the water's in the bare picture)
        let (water, foamy) = (0..w * h).fold((0usize, 0usize), |(n, f), i| {
            let (p, q) = (&bare[i * 4..i * 4 + 3], &moments[0][i * 4..i * 4 + 3]);
            let is_water = u16::from(p[2]) > u16::from(p[0]) + 25 && p[2] > p[1] && i / w > 160;
            (n + usize::from(is_water), f + usize::from(is_water && q.iter().all(|c| *c > 170)))
        });
        eprintln!("{name}: map made in {ms:.1} ms; {foamy} of {water} water pixels foam ({:.1}%)", 100.0 * foamy as f32 / water.max(1) as f32);
        // the current shown moving: the same stretch, 0.4 s apart
        let (sw, sh, picture) = strip(&moments, [420, 380, 740, 560], 2);
        save(&format!("{name}-flow.png"), sw, sh, &picture);
    }
}

/// James found a river's look start again as he went along it, the map being made again round him. The same river
/// at the same moment, its map made round the eye and round places a dozen and two dozen blocks off (as it is made
/// again while the player walks): the nearer half of the picture the same in all of them (the shaders read the
/// world's columns and the time, nothing of where the map lies); and, for the measure, the same river 0.4 s on.
#[test]
fn a_river_is_drawn_the_same_wherever_its_map_is_made() {
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: the river was not drawn");
        return;
    };
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let version = || VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let scene = river_scene(true);
    let sea = Sea { wind: [0.0, 1.0, 0.3, 0.0], ..super::CALM };
    let eye = [scene.eye[0].floor() as i32, scene.eye[2].floor() as i32];
    let draw = |kit: &mut Kit, centre: [i32; 2], t: f32| {
        let map = Arc::new(WaterMap::build(&CALM, centre, [0.0, 1.0]));
        kit.draw(&scene, &waves_frame(&map, version(), t, sea, Vec::new()))
    };
    let first = draw(&mut kit, eye, 20.0);
    // (pixels of the nearer half differing by more than two levels in any channel)
    let differ = |a: &[u8], b: &[u8]| (w * h / 2..w * h).filter(|i| (0..3).any(|c| a[i * 4 + c].abs_diff(b[i * 4 + c]) > 2)).count();
    let mut pictures = vec![first.clone()];
    for off in [[12, 0], [-12, 0], [24, 5], [6, -12]] {
        let picture = draw(&mut kit, [eye[0] + off[0], eye[1] + off[1]], 20.0);
        let n = differ(&first, &picture);
        eprintln!("the map made round {off:?} off the eye: {n} of {} pixels of the nearer half differ", w * h / 2);
        assert!(n * 1000 < w * h / 2, "the river is drawn otherwise with its map made {off:?} off: {n} pixels");
        pictures.push(picture);
    }
    let later = draw(&mut kit, eye, 20.4);
    let moved = differ(&first, &later);
    eprintln!("the same river 0.4 s on: {moved} pixels of the nearer half differ");
    assert!(moved * 20 > w * h / 2, "the river moves with the time: {moved}");
    pictures.push(later);
    let (sw, sh, sheet) = sheet(&pictures, 3);
    save("waves-river-recentred.png", sw, sh, &sheet);
}

/// The counts `/wilds waves status` and the log are made from, read back as the game's frames are: the beach and
/// the river drawn over a world whose water writes its depth (as the game's translucent terrain does, before the
/// hook), then the same beach with the game's water left out of the depth, which is what the warning is for.
#[test]
fn the_waves_count_what_they_find() {
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: the waves were not counted");
        return;
    };
    assert!(kit.gpu.counted.is_some(), "this GPU's pixel shaders may write: the waves should count");
    let version = || VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let windy = Sea { wind: [0.0, -1.0, 0.65, 0.0], swell: 1.0, ..super::CALM };

    // the beach, the game's water in the depth: the sea drawn, and found over the game's water
    let beach = Arc::new(WaterMap::build(&Beach, [0, 3], [0.0, -1.0]));
    let f = waves_frame(&beach, version(), 30.0, windy, Vec::new());
    let _ = kit.draw(&beach_scene(), &f);
    let [sea, found, behind, river] = kit.gpu.counted_now(&kit.device).expect("the beach's count read back");
    eprintln!("beach: sea {sea}, over the game's water {found}, behind {behind}, river {river} (each one pixel in 64)");
    assert!(sea > 500, "the sea is drawn over most of the lower picture");
    assert!(found * 2 > sea, "and mostly where the game's water is in the depth");
    let now = std::time::Instant::now();
    let mut seen = super::SEEN.lock().unwrap().clone();
    seen.warned_at = None;
    seen.unfound_since = None;
    assert!(!seen.counted([sea, found, behind, river], now));
    assert!(!seen.counted([sea, found, behind, river], now + super::UNFOUND_WARNING * 2), "found: no warning");

    // the beach with everything east of x 4 unread (its chunks not loaded yet): taken for the open sea, but drawn
    // only over the game's own water, never over the sand or the headland it can't see
    struct Unread;
    impl Terrain for Unread {
        fn column(&self, x: i32, z: i32) -> Option<Column> {
            (x < 4).then(|| Beach.column(x, z)).flatten()
        }
        fn bed(&self, x: i32, z: i32) -> Option<i32> {
            (x < 4).then(|| Beach.bed(x, z)).flatten()
        }
    }
    let half = Arc::new(WaterMap::build(&Unread, [0, 3], [0.0, -1.0]));
    assert!(half.columns().guessed > 5000);
    let f = waves_frame(&half, version(), 30.0, windy, Vec::new());
    let _ = kit.draw(&beach_scene(), &f);
    let [half_sea, half_found, _, _] = kit.gpu.counted_now(&kit.device).expect("the half-read beach's count read back");
    eprintln!("half read: sea {half_sea}, over the game's water {half_found}");
    assert!(half_sea * 10 >= sea * 8, "the unread sea still has its waves");
    assert_eq!(half_found, half_sea, "and every pixel of them is over the game's water");

    // the river: its ripples drawn over the game's own running water
    let map = Arc::new(WaterMap::build(&CALM, [0, 10], [0.0, 1.0]));
    let f = waves_frame(&map, version(), 20.0, Sea { wind: [0.0, 1.0, 0.3, 0.0], ..super::CALM }, Vec::new());
    let _ = kit.draw(&river_scene(true), &f);
    let [_, _, _, river] = kit.gpu.counted_now(&kit.device).expect("the river's count read back");
    eprintln!("river: {river} pixels (one in 64)");
    assert!(river > 200, "the river is drawn");

    // the beach with no water in the world's depth (as a game whose water kept no depth would be): the sea still
    // drawn, but nowhere over the game's water, and after a while that is warned of, once
    let mut dry = beach_scene();
    // (the water's quad, the last of the scene's)
    let keep = dry.verts.len() - 6;
    dry.verts.truncate(keep);
    let f = waves_frame(&beach, version(), 30.0, windy, Vec::new());
    let _ = kit.draw(&dry, &f);
    let counts = kit.gpu.counted_now(&kit.device).expect("the dry beach's count read back");
    eprintln!("no water in the depth: {counts:?}");
    assert!(counts[0] > 500, "the sea is drawn");
    assert_eq!(counts[1], 0, "but found over no game water");
    assert!(!seen.counted(counts, now));
    assert!(!seen.counted(counts, now + super::UNFOUND_WARNING / 2), "not at once");
    assert!(seen.counted(counts, now + super::UNFOUND_WARNING), "warned after a while");
    assert!(!seen.counted(counts, now + super::UNFOUND_WARNING * 2), "and not again within the minute");

    // the waves off: nothing counted, nothing copied
    let mut off = waves_frame(&beach, version(), 30.0, windy, Vec::new());
    off.waves = false;
    let _ = kit.draw(&beach_scene(), &off);
    assert_eq!(kit.gpu.counted_now(&kit.device), None, "no count when no waves are drawn");
    assert_eq!(super::waves_not_drawn(&off), Some("the waves are off"));
}

// ---- the water's look ---------------------------------------------------------------------------------------------

/// A lake round (0, 34), `radius` blocks across its middle, shelving half a block down for every block out to
/// `depth`; lawn round it (its top at 63).
struct Lake {
    radius: f32,
    depth: f32,
    /// The biome's tint of its water, and how light its bed is.
    tint: [f32; 3],
    bed: f32,
}
impl Lake {
    fn out(&self, x: i32, z: i32) -> f32 {
        self.radius - ((x as f32 + 0.5).powi(2) + (z as f32 + 0.5 - 34.0).powi(2)).sqrt()
    }
}
impl Terrain for Lake {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        Some(if self.out(x, z) > 0.0 {
            Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
        } else {
            Column { ground_top: 62, ground: class::GROUND + crate::habitat::Ground::Grass as u8, water: false, flowing: false }
        })
    }
    fn bed(&self, x: i32, z: i32) -> Option<i32> {
        let out = self.out(x, z);
        (out > 0.0).then(|| 61 - (out * 0.5).min(self.depth - 1.0) as i32)
    }
    fn water_tint(&self, _x: i32, _z: i32) -> Option<[f32; 3]> {
        Some(self.tint)
    }
    fn bed_light(&self, _x: i32, _z: i32) -> Option<f32> {
        Some(self.bed)
    }
}

/// The lake seen from its near bank, trees and a ridge on the far side.
fn lake_scene(lake: &Lake, bed: f32) -> Scene {
    let mut s = Scene::new([0.5, 65.2, 3.5], [0.05, -0.13, 1.0]);
    s.terrain(lake, [-70, 70], [-20, 100], bed);
    for (x, z, h) in [(-14.0, 64.0, 6.0), (-6.0, 68.0, 7.0), (5.0, 67.0, 5.0), (13.0, 63.0, 6.0), (22.0, 57.0, 7.0), (-24.0, 55.0, 5.0)] {
        s.cube([x - 0.5, 63.0, z - 0.5], [x + 0.5, 63.0 + h - 2.0, z + 0.5], kind::DIRT);
        s.cube([x - 2.5, 63.0 + h - 3.0, z - 2.5], [x + 2.5, 63.0 + h + 0.5, z + 2.5], kind::LEAVES);
    }
    s.cube([-70.0, 63.0, 80.0], [70.0, 76.0, 100.0], kind::ROCK);
    s
}

/// Open sea: deep water everywhere (its bed's top at 45), an island far off to the north, out past the map.
struct Ocean;
fn island(x: i32, z: i32) -> bool {
    ((x - 20) as f32).hypot((z - 120) as f32) < 14.0
}
impl Terrain for Ocean {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        Some(if island(x, z) {
            Column { ground_top: 67, ground: class::GROUND + crate::habitat::Ground::Grass as u8, water: false, flowing: false }
        } else {
            Column { ground_top: 62, ground: class::WATER, water: true, flowing: false }
        })
    }
    fn bed(&self, x: i32, z: i32) -> Option<i32> {
        (!island(x, z)).then_some(44)
    }
    fn bed_light(&self, _x: i32, _z: i32) -> Option<f32> {
        Some(0.95)
    }
}

/// The sea from `eye`, out to the island and the horizon past the map's edge.
fn ocean_scene(eye: [f64; 3], look: [f32; 3]) -> Scene {
    let mut s = Scene::new(eye, look);
    s.terrain(&Ocean, [-70, 70], [-70, 140], kind::SAND);
    // (past what the blocks were made for: the sea on to the horizon)
    for (x, z) in [([-600.0, -70.0], [-600.0, 600.0]), ([70.0, 600.0], [-600.0, 600.0]), ([-70.0, 70.0], [140.0, 600.0]), ([-70.0, 70.0], [-600.0, -70.0])] {
        s.water(x, z, 62.0 + SURFACE, 45.0, kind::SAND);
    }
    s
}

/// The river below a fall (`fall_scene`): over the cliff west of x -2, the fall's water, its top at 69.
struct Fall(River);
impl Terrain for Fall {
    fn column(&self, x: i32, z: i32) -> Option<Column> {
        if x < -2 && (RIVER_Z[0]..RIVER_Z[1]).contains(&z) {
            return Some(Column { ground_top: 69, ground: class::FLOWING, water: true, flowing: true });
        }
        self.0.column(x, z)
    }
    fn flow(&self, x: f64, z: f64) -> Option<[f32; 3]> {
        self.0.flow(x, z)
    }
}

/// One of the water's places: its name, the stand-in world, the land the map is made of, and what moves the water.
struct Place {
    name: &'static str,
    scene: Scene,
    terrain: Box<dyn Terrain>,
    sea: Sea,
    motes: Vec<Drawn>,
    seconds: f32,
}

fn places() -> Vec<Place> {
    let mut out = Vec::new();
    let calm = Sea { wind: [0.3, 1.0, 0.25, 0.0], swell: 0.6, ..super::CALM };
    let lake = || Lake { radius: 30.0, depth: 7.0, tint: PLAIN_WATER, bed: 0.95 };
    // the lake by day, at sunset (the sun ahead, low) and by night (the moon ahead)
    out.push(Place { name: "lake-day", scene: lake_scene(&lake(), kind::SAND), terrain: Box::new(lake()), sea: Sea { wind: [0.3, 1.0, 0.12, 0.0], ..calm }, motes: Vec::new(), seconds: 30.0 });
    let mut sunset = lake_scene(&lake(), kind::SAND);
    sunset.sun = [0.15, 0.09, 0.98, 0.75];
    sunset.light = [1.0, 0.78, 0.6];
    sunset.sky = [0.62, 0.5, 0.55];
    out.push(Place { name: "lake-sunset", scene: sunset, terrain: Box::new(lake()), sea: Sea { wind: [0.3, 1.0, 0.12, 0.0], ..calm }, motes: Vec::new(), seconds: 30.0 });
    let mut night = lake_scene(&lake(), kind::SAND);
    night.sun = [-0.15, -0.3, -0.94, 0.0];
    night.light = [0.13, 0.15, 0.24];
    night.sky = [0.03, 0.04, 0.09];
    out.push(Place { name: "lake-night", scene: night, terrain: Box::new(lake()), sea: Sea { wind: [0.3, 1.0, 0.12, 0.0], ..calm }, motes: Vec::new(), seconds: 30.0 });
    // rain on the lake
    let mut rain = lake_scene(&lake(), kind::SAND);
    rain.sun = [-0.55, 0.5, -0.67, 0.6];
    rain.light = [0.62, 0.65, 0.7];
    rain.sky = [0.5, 0.53, 0.57];
    rain.cover = 0.95;
    rain.rain = 1.0;
    out.push(Place { name: "lake-rain", scene: rain, terrain: Box::new(lake()), sea: Sea { wind: [0.3, 1.0, 0.35, 0.4], rain: 1.0, cover: 0.95, ..calm }, motes: Vec::new(), seconds: 30.0 });
    // a swamp: shallow, murky, under the trees
    let swamp_lake = || Lake { radius: 24.0, depth: 2.5, tint: SWAMP_WATER, bed: 0.12 };
    let mut swamp = lake_scene(&swamp_lake(), kind::MUD);
    swamp.tint = SWAMP_WATER;
    swamp.light = [0.72, 0.76, 0.62];
    swamp.sky = [0.55, 0.62, 0.6];
    for (x, z) in [(-9.0, 30.0), (8.0, 40.0), (-3.0, 48.0), (12.0, 24.0)] {
        swamp.cube([x - 0.5, 61.0, z - 0.5], [x + 0.5, 68.0, z + 0.5], kind::DIRT);
        swamp.cube([x - 3.5, 67.0, z - 3.5], [x + 3.5, 69.0, z + 3.5], kind::LEAVES);
    }
    out.push(Place { name: "swamp", scene: swamp, terrain: Box::new(swamp_lake()), sea: Sea { wind: [0.3, 1.0, 0.08, 0.0], ..calm }, motes: Vec::new(), seconds: 30.0 });
    // the open sea, calm and in a storm, and the same out to the horizon from higher up
    let storm = Sea { wind: [0.25, 1.0, 1.0, 1.0], swell: 1.0, rain: 0.6, cover: 0.9, ..super::CALM };
    let grey = |mut s: Scene| {
        s.light = [0.6, 0.63, 0.68];
        s.sky = [0.44, 0.48, 0.53];
        s.sun = [-0.55, 0.5, -0.67, 0.55];
        s.cover = 0.9;
        s
    };
    out.push(Place { name: "ocean-calm", scene: ocean_scene([0.5, 66.5, 0.5], [0.2, -0.12, 1.0]), terrain: Box::new(Ocean), sea: calm, motes: Vec::new(), seconds: 30.0 });
    out.push(Place { name: "ocean-storm", scene: grey(ocean_scene([0.5, 66.5, 0.5], [0.2, -0.12, 1.0])), terrain: Box::new(Ocean), sea: storm, motes: Vec::new(), seconds: 30.0 });
    out.push(Place { name: "horizon-calm", scene: ocean_scene([0.5, 76.0, 0.5], [0.2, -0.16, 1.0]), terrain: Box::new(Ocean), sea: calm, motes: Vec::new(), seconds: 30.0 });
    out.push(Place { name: "horizon-storm", scene: grey(ocean_scene([0.5, 76.0, 0.5], [0.2, -0.16, 1.0])), terrain: Box::new(Ocean), sea: storm, motes: Vec::new(), seconds: 30.0 });
    // under the sea, looking up at its surface
    let mut under = ocean_scene([0.5, 56.0, 0.5], [0.15, 0.55, 1.0]);
    under.under = Some(62.0 + SURFACE);
    out.push(Place { name: "underwater", scene: under, terrain: Box::new(Ocean), sea: Sea { under: true, under_by: 62.0 + SURFACE - 56.0, ..calm }, motes: Vec::new(), seconds: 30.0 });
    // the shallows over sand, looked down into from the beach
    let mut shallows = beach_scene();
    shallows.eye = [2.5, 66.0, 7.0];
    shallows.look = [0.1, -0.75, 1.0];
    out.push(Place { name: "shallows", scene: shallows, terrain: Box::new(Beach), sea: Sea { wind: [0.0, -1.0, 0.2, 0.0], swell: 0.5, ..super::CALM }, motes: Vec::new(), seconds: 30.0 });
    // the rivers: a pool round a boulder, a riffle running fast, and the foot of a fall with its spray
    let river_sea = Sea { wind: [0.0, 1.0, 0.3, 0.0], ..super::CALM };
    out.push(Place { name: "river-pool", scene: river_scene(true), terrain: Box::new(CALM), sea: river_sea, motes: Vec::new(), seconds: 20.0 });
    out.push(Place { name: "river-riffle", scene: river_scene(false), terrain: Box::new(River { speed: 1.6, fall: 0.03, rock: false, steep_below: f64::MIN }), sea: river_sea, motes: Vec::new(), seconds: 20.0 });
    out.push(Place { name: "rapids", scene: river_scene(false), terrain: Box::new(River { speed: 2.4, fall: 0.08, rock: false, steep_below: f64::MIN }), sea: river_sea, motes: Vec::new(), seconds: 20.0 });
    let below = River { speed: 1.4, fall: 0.0, rock: false, steep_below: 5.0 };
    let fall_env = Env { foam: 1.0, white: 1.0, fall_at: [-1.5, 63.0, 10.0], fall_width: 8.0, sun: 1.0, waves: true, ..Env::default() };
    let scene = fall_scene();
    let mist = simulate(&fall_env, &below, scene.eye, scene.look, 20.0);
    let below = Fall(below);
    out.push(Place { name: "waterfall", scene, terrain: Box::new(below), sea: Sea { fall: [-1.5, 63.0, 10.0, 1.0], pool: 5.8, ..river_sea }, motes: mist, seconds: 20.0 });
    out
}

/// A frame of `place` at `seconds`: the waves and the water's look as the settings give them.
fn place_frame(place: &Place, map: &Arc<WaterMap>, version: u64, seconds: f32, waves: bool, look: bool) -> Frame {
    let sea = Sea { rain: place.scene.rain.max(place.sea.rain), cover: place.scene.cover.max(place.sea.cover), ..place.sea };
    let mut f = waves_frame(map, version, seconds, sea, place.motes.clone());
    f.sun = place.scene.sun;
    f.waves = waves;
    f.look = look;
    f
}

/// Every place the water was asked to look right in, drawn as it is now (`WILDS_FRAME_TAG` tells a run before a
/// change from one after): `target/scenes/water-<place>.png`, the storm's shore over several moments, and with the
/// waves and the look both off, the game's picture left exactly as it was.
#[test]
fn water_for_the_eye() {
    let Some(mut kit) = Kit::new() else {
        eprintln!("no GPU here: the water was not drawn");
        return;
    };
    let (w, h) = (SIZE[0] as usize, SIZE[1] as usize);
    let version = || VERSION.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    for mut place in places() {
        let centre = [place.scene.eye[0].floor() as i32, place.scene.eye[2].floor() as i32];
        let map = Arc::new(WaterMap::build(place.terrain.as_ref(), centre, [place.sea.wind[0], place.sea.wind[1]]));
        place.scene.seconds = place.seconds;
        let v = version();
        let picture = kit.draw(&place.scene, &place_frame(&place, &map, v, place.seconds, true, true));
        save(&format!("water-{}.png", place.name), w, h, &picture);
        // (and the game's own, the passes all off: it must be left exactly as the game drew it)
        if matches!(place.name, "lake-day" | "ocean-calm" | "underwater" | "rapids") {
            let vanilla = kit.draw_bare(&place.scene, &frame(Vec::new(), place.motes.clone(), place.seconds, [0.0, 1.0, 0.3, 0.4], [0.0; 3]));
            let off = kit.draw(&place.scene, &place_frame(&place, &map, v, place.seconds, false, false));
            let differ = off.chunks(4).zip(vanilla.chunks(4)).filter(|(a, b)| a != b).count();
            save(&format!("water-{}-vanilla.png", place.name), w, h, &vanilla);
            eprintln!("water {}: waves and look off, {differ} pixels differ from the game's picture", place.name);
            assert_eq!(differ, 0, "{}: the waves and the look off changed the picture", place.name);
        }
    }
    // the storm's shore over a swell's period
    let beach = Arc::new(WaterMap::build(&Beach, [0, 3], [0.0, -1.0]));
    let mut scene = beach_scene();
    scene.light = [0.6, 0.63, 0.68];
    scene.sky = [0.44, 0.48, 0.53];
    scene.sun = [-0.55, 0.5, -0.67, 0.55];
    scene.cover = 0.9;
    let storm = Sea { wind: [0.0, -1.0, 1.0, 1.0], swell: 1.0, rain: 0.6, cover: 0.9, ..super::CALM };
    let place = Place { name: "storm-shore", scene, terrain: Box::new(Beach), sea: storm, motes: Vec::new(), seconds: 30.0 };
    let v = version();
    let mut pictures = Vec::new();
    for k in 0..6 {
        let t = 30.0 + k as f32 * 1.1;
        let mut scene = beach_scene();
        (scene.light, scene.sky, scene.sun, scene.cover, scene.seconds) = (place.scene.light, place.scene.sky, place.scene.sun, place.scene.cover, t);
        let picture = kit.draw(&scene, &place_frame(&place, &beach, v, t, true, true));
        save(&format!("water-storm-shore-{k}.png"), w, h, &picture);
        pictures.push(picture);
    }
    let (sw, sh, picture) = sheet(&pictures, 3);
    save("water-storm-shore.png", sw, sh, &picture);

    // what the water costs at James's size (2560x1417): the passes alone, drawn over and over, on and off
    let big = [2560, 1417];
    for place in places().into_iter().filter(|p| matches!(p.name, "lake-day" | "horizon-storm" | "rapids" | "underwater" | "waterfall")) {
        let centre = [place.scene.eye[0].floor() as i32, place.scene.eye[2].floor() as i32];
        let map = Arc::new(WaterMap::build(place.terrain.as_ref(), centre, [place.sea.wind[0], place.sea.wind[1]]));
        let v = version();
        let on = place_frame(&place, &map, v, place.seconds, true, true);
        let off = place_frame(&place, &map, v, place.seconds, false, false);
        let _ = kit.draw_at(&place.scene, &on, big, 2);
        let cost = |kit: &mut Kit, f: &Frame| (0..3).map(|_| kit.draw_at(&place.scene, f, big, 20).1).fold(f64::MAX, f64::min);
        let (with, without) = (cost(&mut kit, &on), cost(&mut kit, &off));
        eprintln!(
            "water cost {}: {:.3} ms a frame for the waves and the look ({with:.3} ms drawn and waited for, {without:.3} ms with both off), at {}x{}",
            place.name,
            with - without,
            big[0],
            big[1]
        );
    }
}
