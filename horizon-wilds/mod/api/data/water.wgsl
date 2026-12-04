// Put before sea.wgsl and river.wgsl (after common.wgsl): the water's map (water.rs) and what moves it.
@group(0) @binding(4) var water_a: texture_2d<f32>;
@group(0) @binding(5) var water_b: texture_2d<f32>;
struct Water {
    // xy: the map's corner (x, z) from the camera; z: the camera's height; w: the map's side, in columns
    map: vec4<f32>,
    // xy: the way the wind blows (x, z); z: how hard, 0 to 1; w: the storm, 0 to 1
    wind: vec4<f32>,
    // xy: the map's corner, wrapped (for noise that keeps its place as the map moves); z: how strongly the sea's
    // swell comes in (0 to 1); w: seconds
    sea: vec4<f32>,
    // xyz: the foot of the nearest fall from the camera; w: how hard it falls (0 none); its pool's radius in more.x
    fall: vec4<f32>,
    // x: the fall's pool's radius; y: 1 when the waves are drawn at all; z: daylight; w: nothing
    more: vec4<f32>,
}
@group(0) @binding(6) var<uniform> water: Water;
// (`tally`, what the passes saw, comes from seen.wgsl, or does nothing where a pixel shader may not write)

const TAU: f32 = 6.2831853;
const STILL: f32 = 1.0;
const RUNNING: f32 = 2.0;
const SOFT: f32 = 3.0;
const HARD: f32 = 4.0;
// (a column nothing was read of, taken for the open sea: still water, drawn only over the game's own; water.rs)
const GUESSED: f32 = 1.25;

fn load_a(t: vec2<i32>) -> vec4<f32> {
    let side = i32(water.map.w);
    return textureLoad(water_a, clamp(t, vec2<i32>(0), vec2<i32>(side - 1)), 0);
}
fn load_b(t: vec2<i32>) -> vec4<f32> {
    let side = i32(water.map.w);
    return textureLoad(water_b, clamp(t, vec2<i32>(0), vec2<i32>(side - 1)), 0);
}
// Between the columns' middles, at `u` (columns from the map's corner).
fn smooth_a(u: vec2<f32>) -> vec4<f32> {
    let p = u - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let a = mix(load_a(i), load_a(i + vec2<i32>(1, 0)), f.x);
    let b = mix(load_a(i + vec2<i32>(0, 1)), load_a(i + vec2<i32>(1, 1)), f.x);
    return mix(a, b, f.y);
}
fn smooth_b(u: vec2<f32>) -> vec4<f32> {
    let p = u - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let a = mix(load_b(i), load_b(i + vec2<i32>(1, 0)), f.x);
    let b = mix(load_b(i + vec2<i32>(0, 1)), load_b(i + vec2<i32>(1, 1)), f.x);
    return mix(a, b, f.y);
}
fn inside_map(u: vec2<f32>) -> bool {
    return all(u >= vec2<f32>(0.0)) && all(u < vec2<f32>(water.map.w));
}

fn hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.1030));
    let r = q + dot(q, q.yx + 33.33);
    return fract((r.x + r.y) * r.x);
}
// Smooth noise, 0 to 1, a feature a unit apart. (Blended with a quintic, so its slope bends smoothly too: the
// waves' light is read from its slope, and a cubic blend shows the noise's lattice there as straight lines.)
fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let a = hash(i);
    let b = hash(i + vec2<f32>(1.0, 0.0));
    let c = hash(i + vec2<f32>(0.0, 1.0));
    let d = hash(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}

// Smooth gradient noise, about 0 to 1, a feature a unit apart. For what the light is read from (a surface's slope):
// value noise's slope falls to nothing along every line of its lattice, and the light shows the lattice as lines.
fn gnoise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let s = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let ga = hash(i) * TAU;
    let gb = hash(i + vec2<f32>(1.0, 0.0)) * TAU;
    let gc = hash(i + vec2<f32>(0.0, 1.0)) * TAU;
    let gd = hash(i + vec2<f32>(1.0, 1.0)) * TAU;
    let a = dot(vec2<f32>(cos(ga), sin(ga)), f);
    let b = dot(vec2<f32>(cos(gb), sin(gb)), f - vec2<f32>(1.0, 0.0));
    let c = dot(vec2<f32>(cos(gc), sin(gc)), f - vec2<f32>(0.0, 1.0));
    let d = dot(vec2<f32>(cos(gd), sin(gd)), f - vec2<f32>(1.0, 1.0));
    return clamp(0.5 + 0.75 * mix(mix(a, b, s.x), mix(c, d, s.x), s.y), 0.0, 1.0);
}

// What foam looks like at a texel of it (sixteen to a block, as the game's textures are): `amount` 0 to 1 of the
// texels show, in clumps a few texels across with ragged edges, the clumps' hearts the brightest, drawn out
// `stretch` times along `dir` (a unit vector: the way the water carries it). 0 bare, else its brightness. Even the
// thickest foam keeps a few holes in it, so it never lies as a flat slab.
fn foam_texel_along(texel: vec2<f32>, amount_in: f32, dir: vec2<f32>, stretch: f32) -> f32 {
    if amount_in <= 0.003 {
        return 0.0;
    }
    let amount = min(amount_in, 0.78);
    let p = vec2<f32>(dot(texel, dir) / stretch, dot(texel, vec2<f32>(-dir.y, dir.x)));
    let clump = noise(p * 0.22) * 0.62 + noise(p * 0.55 + 7.3) * 0.25 + hash(texel) * 0.13;
    let cut = 1.0 - amount;
    if clump < cut {
        return 0.0;
    }
    // (the heart of a clump white, its rim a little grey)
    return select(0.82, 1.0, clump > cut + 0.08 + 0.1 * (1.0 - amount));
}
fn foam_texel(texel: vec2<f32>, amount: f32) -> f32 {
    return foam_texel_along(texel, amount, vec2<f32>(1.0, 0.0), 1.0);
}
// Foam seen from far off, where its texels are smaller than a pixel: the share of the water it covers (about as
// `foam_texel` would cover it), broken up a little at the scale of a block while blocks are still a few pixels
// across. `x`: world columns (wrapped); `footprint`: blocks across a pixel.
fn foam_cover(x: vec2<f32>, amount: f32, footprint: f32) -> f32 {
    let share = smoothstep(0.12, 0.95, min(amount, 0.78)) * 0.9;
    // (broken up at every distance: finer patches near, coarser ones further off, never a flat sheet)
    let patches = mix(noise(x * 0.7), noise(x * 0.23 + vec2<f32>(3.7, 1.3)), smoothstep(0.25, 0.8, footprint));
    let broken = 0.5 + 0.9 * patches;
    return clamp(share * broken, 0.0, 0.85);
}

// How foam is lit: white in the day's light, dim at night, shaded where the picture under it is in shadow.
fn foam_light(under: vec3<f32>) -> vec3<f32> {
    let day = clamp(water.more.z, 0.0, 1.0);
    let bright = dot(under, vec3<f32>(0.3, 0.6, 0.1));
    let lit = clamp(mix(0.1, 0.72, day) + 1.1 * bright, 0.0, 1.0);
    return vec3<f32>(0.96, 0.98, 1.0) * lit;
}

// The sky's light as the water mirrors it, roughly: a pale blue by day, a deep one at night.
fn sky_light() -> vec3<f32> {
    let day = clamp(water.more.z, 0.0, 1.0);
    return mix(vec3<f32>(0.03, 0.04, 0.08), vec3<f32>(0.62, 0.74, 0.9), day);
}

// The light on water whose surface is tipped to `n`, seen from the camera at `p`, over `base` (the water's colour as
// the game drew it, flat): brighter where it faces the sun or mirrors more of the sky than flat water does, darker
// where it faces away, and the sun's glint.
fn water_light(base: vec3<f32>, n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let day = clamp(water.more.z, 0.0, 1.0);
    let v = -normalize(p);
    let sun = normalize(g.sun.xyz);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
    let flat_fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(up, v), 0.0, 1.0), 5.0);
    let diffuse = (max(dot(n, sun), 0.0) - max(sun.y, 0.0)) * 0.55 * day;
    var c = base * (1.0 + diffuse) + sky_light() * (fresnel - flat_fresnel) * 0.7;
    let glint = pow(max(dot(reflect(-v, n), sun), 0.0), 220.0) * day * smoothstep(-0.02, 0.15, sun.y);
    c += vec3<f32>(1.0, 0.95, 0.85) * glint * 1.6;
    return max(c, vec3<f32>(0.0));
}
