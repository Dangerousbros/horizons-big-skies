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
    // x: the fall's pool's radius; y: 1 when the moving surface is drawn; z: daylight; w: 1 when the water's look
    // is on
    more: vec4<f32>,
    // x: how far under the water's surface the camera is (0 over it); y: the rain, 0 to 1; z: the cloud cover, 0
    // clear to 1 overcast; w: the camera's height past the block it is in (for the game's water's top, 8/9 up a block)
    look: vec4<f32>,
    // rgb: the map's water's tint on average (for water past it); w: the level of its still water from the camera,
    // or far below
    tint: vec4<f32>,
    // the far map (water.rs `FarMap`): xy its corner (x, z) from the camera; z blocks to a cell; w cells across (0:
    // none)
    far: vec4<f32>,
    // rgb: deep in a cave, its biome's water colour (render.rs `Frame::cave_tint`); w: 1 then, else 0
    cave: vec4<f32>,
}
@group(0) @binding(6) var<uniform> water: Water;
// the water's tint (the biome's) and how light its bed is (0 mud to 1 sand), each column's (water.rs `c`)
@group(0) @binding(8) var water_c: texture_2d<f32>;
// the water out to the render distance, coarsely (water.rs `FarMap`): surface y, depth, tint packed, drop * 256 +
// kind * 16 + bed
@group(0) @binding(9) var water_far: texture_2d<f32>;
// the falls (water.rs `d`): how churned the water is where one lands, whether a column is a fall's lip, the drop
@group(0) @binding(10) var water_d: texture_2d<f32>;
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
fn load_c(t: vec2<i32>) -> vec4<f32> {
    let side = i32(water.map.w);
    return textureLoad(water_c, clamp(t, vec2<i32>(0), vec2<i32>(side - 1)), 0);
}
fn smooth_c(u: vec2<f32>) -> vec4<f32> {
    let p = u - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let a = mix(load_c(i), load_c(i + vec2<i32>(1, 0)), f.x);
    let b = mix(load_c(i + vec2<i32>(0, 1)), load_c(i + vec2<i32>(1, 1)), f.x);
    return mix(a, b, f.y);
}
fn load_d(t: vec2<i32>) -> vec4<f32> {
    let side = i32(water.map.w);
    return textureLoad(water_d, clamp(t, vec2<i32>(0), vec2<i32>(side - 1)), 0);
}
// How far in under the land the water in column `t` is, 0 under the open sky to 1 in a cave (`WaterMap::d`'s
// fourth, water.rs's `caves`): at its top, and at its foot (a block over its bed) where it stands deep.
fn cave_of(t: vec2<i32>) -> vec2<f32> {
    let all = max(load_d(t).w, 0.0);
    let v = all - 1024.0 * floor(all / 1024.0 + 0.0001);
    let foot = floor(v / 32.0 + 0.001);
    return vec2<f32>(v - 32.0 * foot, foot) / 31.0;
}
// The y of the block of water in a cave under the land at column `t` (a pool or a stream under the rock, which the
// map doesn't take for its water: `WaterMap::d`'s fourth over 1024, water.rs's `caves`); below -1000 where none.
fn cave_pool_of(t: vec2<i32>) -> f32 {
    let pool = floor(max(load_d(t).w, 0.0) / 1024.0 + 0.0001);
    return select(-1.0e4, pool - 128.0, pool > 0.5 && pool < 511.5);
}
// The y (the world's) under which column `t` is under the land: its ground's top (`cave::pack_ground`), a cave's
// pool's block, or the map's water's bed; far over everything where nothing is known of it.
fn land_over(t: vec2<i32>) -> f32 {
    let n = floor(max(load_d(t).w, 0.0) / 1024.0 + 0.0001);
    if n > 511.5 {
        return n - 640.0;
    }
    if n > 0.5 {
        return n - 128.0;
    }
    let kind = load_b(t).w;
    if abs(kind - STILL) < 0.5 || abs(kind - RUNNING) < 0.5 {
        let a = load_a(t);
        return a.x - a.z;
    }
    return 1.0e4;
}
// Its top's, between the columns' middles at `u`.
fn cave_at(u: vec2<f32>) -> f32 {
    let p = u - 0.5;
    let i = vec2<i32>(floor(p));
    let f = p - floor(p);
    let a = mix(cave_of(i).x, cave_of(i + vec2<i32>(1, 0)).x, f.x);
    let b = mix(cave_of(i + vec2<i32>(0, 1)).x, cave_of(i + vec2<i32>(1, 1)).x, f.x);
    return mix(a, b, f.y);
}

// The water this pixel is of: how far in a cave it is (`cave_at`), and the game's own water as the picture has it
// there, lit by whatever light is there (the sky's down a shaft, a torch's, lava's). Set by each pass's pixels; 0
// (the open sky) elsewhere, and then the water looks just as it does without it.
var<private> cave_now: f32 = 0.0;
var<private> cave_seen_now: vec3<f32> = vec3<f32>(0.0);
// (and where it is, from the camera: for the rock round it, `rock_round`)
var<private> cave_at_now: vec3<f32> = vec3<f32>(0.0);
// How bright it is to be in a cave, where the game's own light on it says (flat water, which the game lights with the
// light there); below 0 by the rock round it (a fall down a shaft, which the game lights with the shaft's sky light).
var<private> cave_light_now: f32 = -1.0;
// The day's light as the water here has it: none of it in a cave, where the light is the picture's.
fn day_here() -> f32 {
    return clamp(water.more.z, 0.0, 1.0) * (1.0 - cave_now);
}
// What water in a cave mirrors in place of the sky: the rock round it, lit as the water is.
fn cave_rock() -> vec3<f32> {
    return vec3<f32>(0.9, 0.95, 1.0) * luma(cave_seen_now) * 1.4;
}
// Whether `q` (from the camera) is in water the map has: under a column's surface, no deeper than its water.
fn mapped_water_at(q: vec3<f32>) -> bool {
    let u = q.xz - water.map.xy;
    if !inside_map(u) {
        return false;
    }
    let cell = vec2<i32>(floor(u));
    let kind = load_b(cell).w;
    let a = load_a(cell);
    let top = a.x - water.map.z;
    let pool = cave_pool_of(cell) - water.map.z;
    return ((abs(kind - STILL) < 0.5 || abs(kind - RUNNING) < 0.5) && q.y < top + 0.2 && q.y > top - a.z - 0.1)
        || (q.y > pool - 0.1 && q.y < pool + 1.1);
}

// How bright the rock round the water at `p` (from the camera) is, as the picture has it, lit as it is there: the
// mean of a few points a block or two to either side of it, above and below, that aren't water (the map's, or the
// game's own blue); where all of them are, the game's water's own light, dimmed.
fn rock_round(p: vec3<f32>, seen: vec3<f32>) -> f32 {
    let toward = normalize(p);
    let side = normalize(vec3<f32>(-toward.z, 0.0, toward.x) + vec3<f32>(0.0001, 0.0, 0.0));
    let up = vec3<f32>(0.0, 1.0, 0.0);
    var ways = array<vec3<f32>, 8>(side * 1.3, -side * 1.3, side * 2.3, -side * 2.3, up * 1.5 + side * 0.7,
        up * 1.5 - side * 0.7, -up * 1.3 + side * 0.9, -up * 1.3 - side * 0.9);
    var sum = 0.0;
    var n = 0.0;
    for (var i = 0; i < 8; i++) {
        let s = project(p + ways[i]);
        if !on_picture(s) || depth_at(s.xy) <= 0.0 {
            continue;
        }
        let c = picture(s.xy);
        if mapped_water_at(seen_at(s.xy)) || dot(normalize(c + vec3<f32>(0.001)), normalize(water.tint.rgb + vec3<f32>(0.001))) > 0.94 {
            continue;
        }
        sum += luma(c);
        n += 1.0;
    }
    return select(luma(seen) * 0.6, sum / max(n, 1.0), n > 0.5);
}

// Water in a cave: the game's own colour for it (the biome's: a crystal cave's lavender, a copper cave's verdigris),
// darker and calmer, its hue kept and its saturation lowered (to 0.43 of the game's: still water, never the
// cave's stone), its streaks and glints kept as the look has them over the game's water; flat water as bright as the
// game's own light on it says (`cave_light_now`), a fall as the rock round it (the game lights it with a shaft's full
// sky light, which stands out against the dark cave round it; and the rock read pixel by pixel would speckle a pool's
// surface with the rock's grain).
fn in_cave(c: vec3<f32>) -> vec3<f32> {
    if cave_now <= 0.004 {
        return c;
    }
    let rock = select(rock_round(cave_at_now, cave_seen_now), cave_light_now, cave_light_now >= 0.0);
    let pattern = clamp(luma(c) / max(luma(cave_seen_now), 0.004), 0.55, 1.5);
    // (the game's colour, each channel brought toward its brightest: the hue as it was, the saturation 0.43 of it;
    // then as bright as the light there)
    let top = max(cave_seen_now.r, max(cave_seen_now.g, cave_seen_now.b));
    let calm = top - (top - cave_seen_now) * 0.43;
    let toned = calm / max(luma(calm), 0.004) * rock * 1.1 * pattern;
    return mix(c, toned, cave_now);
}

fn smooth_d(u: vec2<f32>) -> vec4<f32> {
    let p = u - 0.5;
    let i = vec2<i32>(floor(p));
    // (eased between the columns' middles, so the churn has no corners where they meet)
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), p - floor(p));
    let a = mix(load_d(i), load_d(i + vec2<i32>(1, 0)), f.x);
    let b = mix(load_d(i + vec2<i32>(0, 1)), load_d(i + vec2<i32>(1, 1)), f.x);
    return mix(a, b, f.y);
}

// White water where a fall lands (`churn` 0 to 1, water.rs `d`), at world columns `x` (the map's `u`): the water
// boiling, and white foam in broken streaks driven out from the plunge (down the churn's slope), thinning as it goes,
// a ring of disturbed, flecked water round its edge, and a fizz of bubbles texel by texel near; how white (0 to 1) and
// how bright its white is (about 1).
fn churned(x: vec2<f32>, u: vec2<f32>, churn: f32, footprint: f32) -> vec2<f32> {
    if churn <= 0.01 {
        return vec2<f32>(0.0, 1.0);
    }
    let t = water.sea.w;
    let boil = noise(x * 1.1 + vec2<f32>(t * 0.8, -t * 0.55)) * 0.6 + noise(x * 2.6 - vec2<f32>(t * 1.3, t * 0.45)) * 0.4;
    // (out from the plunge: down the churn's slope)
    let e = 0.6;
    let slope = vec2<f32>(smooth_d(u + vec2<f32>(e, 0.0)).x - smooth_d(u - vec2<f32>(e, 0.0)).x, smooth_d(u + vec2<f32>(0.0, e)).x - smooth_d(u - vec2<f32>(0.0, e)).x);
    let out = select(vec2<f32>(0.7071, 0.7071), -normalize(slope), length(slope) > 0.004);
    // (streaks: the foam's pattern carried out along that way and drawn out along it, smeared over a block of its
    // way; in the world's own directions, so no whorls where the way turns)
    var streaks = 0.0;
    for (var k = 0; k < 2; k++) {
        let phase = fract(t / 1.3 + 0.5 * f32(k));
        let w = 1.0 - abs(2.0 * phase - 1.0);
        let xx = (x - out * (phase * 1.3 * 1.5)) * 1.7 + vec2<f32>(17.3, 5.1) * f32(k);
        streaks += w * (noise(xx) + noise(xx + out * 0.6) + noise(xx - out * 0.6) + noise(xx + out * 1.2)) * 0.25;
    }
    let broken = smoothstep(0.32, 0.72, 0.7 * streaks + 0.4 * boil);
    let fizz = shown(0.12, footprint) * (hash(floor(x * 16.0) + vec2<f32>(floor(t * 6.0), 0.0)) - 0.5) * smoothstep(0.3, 0.7, churn);
    // (the ring past the white: the water still disturbed, flecked)
    let ring = smoothstep(0.03, 0.14, churn) * (1.0 - smoothstep(0.2, 0.45, churn));
    let flecks = smoothstep(0.66, 0.85, noise(x * 2.4 + out * t * 1.2)) * ring * 0.3;
    let white = clamp(churn * 1.3 * (0.35 + 0.72 * broken) + 0.12 * fizz + flecks - 0.05, 0.0, 0.94);
    return vec2<f32>(white, 0.86 + 0.16 * boil);
}

fn inside_map(u: vec2<f32>) -> bool {
    return all(u >= vec2<f32>(0.0)) && all(u < vec2<f32>(water.map.w));
}

// The far map's water about a point (from the camera): whether anything is known there, whether the game's water is
// at this height there, and the water's depth, tint and bed, blended over the cells of water about it.
struct Far {
    known: bool,
    water: bool,
    // (found where a cell can't tell the water from the land beside it at its height: by a far shore, where a cell
    // round it is dry, or at a stream's cells, at their level or down their drop, a stream being narrower than a
    // cell; the picture is asked which, look.wgsl's `game_water_seen`)
    ask: bool,
    wet: f32,
    depth: f32,
    tint: vec3<f32>,
    bed: f32,
}
fn far_at(p: vec3<f32>) -> Far {
    var out: Far;
    out.tint = water.tint.rgb;
    out.depth = 24.0;
    out.bed = 0.45;
    let side = i32(water.far.w);
    if side <= 0 {
        return out;
    }
    let q = (p.xz - water.far.xy) / water.far.z - 0.5;
    let i = vec2<i32>(floor(q));
    let f = q - floor(q);
    var known = 0.0;
    var wet = 0.0;
    var depth = 0.0;
    var tint = vec3<f32>(0.0);
    var bed = 0.0;
    var offsets = array<vec2<i32>, 4>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    // (a little more height allowed far off, where the depth holds it less exactly)
    let slack = 0.06 + 0.0005 * length(p);
    for (var c = 0; c < 4; c++) {
        let t = i + offsets[c];
        if any(t < vec2<i32>(0)) || any(t >= vec2<i32>(side)) {
            continue;
        }
        let v = textureLoad(water_far, t, 0);
        let packed = u32(v.w);
        let kind = f32((packed >> 4u) & 15u);
        // (how far running water falls from here to its lowest neighbour: its surface lies anywhere between)
        let drop = f32(packed >> 8u);
        let w = mix(1.0 - f.x, f.x, f32(offsets[c].x)) * mix(1.0 - f.y, f.y, f32(offsets[c].y)) + 0.0001;
        if kind > 0.5 {
            known += w;
        }
        if kind > 1.5 {
            let level = v.x - water.map.z;
            // (its surface here: a stream may step down a block within a cell)
            let stream = abs(kind - RUNNING) < 0.5;
            if p.y < level + slack && p.y > level - 1.0 - slack && !stream {
                out.water = true;
            } else if p.y < level + slack && p.y > level - 1.0 - drop - slack {
                out.ask = true;
            }
            let rgb = u32(v.z);
            wet += w;
            depth += v.y * w;
            tint += vec3<f32>(f32((rgb >> 16u) & 255u), f32((rgb >> 8u) & 255u), f32(rgb & 255u)) / 255.0 * w;
            bed += f32(packed & 15u) / 15.0 * w;
        }
    }
    out.known = known > 0.0;
    out.ask = (out.ask && !out.water) || (out.water && wet < 0.999);
    out.water = out.water || out.ask;
    out.wet = wet;
    if wet > 0.0 {
        out.depth = depth / wet;
        out.tint = tint / wet;
        out.bed = bed / wet;
    }
    return out;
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

// Noise (`noise`, or with `gradient` `gnoise`) drawn out `long` times along `dir` (a unit vector), by averaging
// samples spread along it: a streak lies along the current (or the wind) wherever it turns, and the pattern keeps its
// place in the world. (Turning the world's coordinates to the current's way instead, about the far-off origin they're
// measured from, swept the whole pattern across the water at the smallest turn of the current, and a river's look
// started again whenever the current it was read with changed a little.)
fn noise_along(p: vec2<f32>, dir: vec2<f32>, long: f32, gradient: bool) -> f32 {
    if long <= 1.05 {
        return select(noise(p), gnoise(p), gradient);
    }
    let d = dir * (long - 1.0) * 0.5;
    var v = 0.0;
    var at = array<f32, 4>(-1.0, -0.333, 0.333, 1.0);
    for (var i = 0; i < 4; i++) {
        let q = p + d * at[i];
        v += select(noise(q), gnoise(q), gradient);
    }
    // (an average of four is flatter than one: its contrast given back)
    return clamp(0.5 + (v * 0.25 - 0.5) * mix(1.0, 1.8, smoothstep(1.05, 2.5, long)), 0.0, 1.0);
}

// What foam looks like at a texel of it (sixteen to a block, as the game's textures are): `amount` 0 to 1 of the
// texels show, in clumps a few texels across with ragged edges, the clumps' hearts the brightest, drawn out
// `stretch` times along `dir` (a unit vector: the way the water carries it). How far into a clump the texel lies
// (below 0 bare), and the amount as it is drawn. Even the thickest foam keeps a few holes in it.
fn foam_depth(texel: vec2<f32>, amount_in: f32, dir: vec2<f32>, stretch: f32) -> vec2<f32> {
    // (in a gale, netted by veins and drawn into streaks down the wind: a lace over the darker water)
    let lacy = gale();
    let amount = min(amount_in, 0.78) * (1.0 - 0.3 * lacy);
    let p = texel;
    let blobs = noise_along(p * 0.22, dir, stretch, false) * 0.62 + noise_along(p * 0.55 + 7.3, dir, stretch, false) * 0.25 + hash(texel) * 0.13;
    var clump = blobs;
    if lacy > 0.0 {
        let vein = smoothstep(0.45, 0.9, 1.0 - abs(2.0 * noise_along(p * 0.06 + vec2<f32>(3.1, 8.7), dir, stretch, false) - 1.0));
        let streak = noise_along(p * 0.13 + vec2<f32>(1.3, 6.1), dir, 3.25 * stretch, false);
        clump = mix(blobs, vein * 0.45 + noise_along(p * 0.2, dir, stretch, false) * 0.32 + streak * 0.1 + hash(texel) * 0.13, lacy);
    }
    return vec2<f32>(clump - (1.0 - amount), amount);
}
// The same as a brightness: 0 bare, the heart of a clump white, its rim a little grey.
fn foam_texel_along(texel: vec2<f32>, amount_in: f32, dir: vec2<f32>, stretch: f32) -> f32 {
    if amount_in <= 0.003 {
        return 0.0;
    }
    let d = foam_depth(texel, amount_in, dir, stretch);
    if d.x < 0.0 {
        return 0.0;
    }
    return select(0.82, 1.0, d.x > 0.08 + 0.1 * (1.0 - d.y));
}
fn foam_texel(texel: vec2<f32>, amount: f32) -> f32 {
    return foam_texel_along(texel, amount, vec2<f32>(1.0, 0.0), 1.0);
}
// The sea's foam at a texel: its brightness and how much of the water it hides. As `foam_texel`, but in a gale
// streaked down the wind and see-through: thin at a clump's rim, the water showing through it, thickest at its heart,
// and its edge breaking up into scattered bubbles rather than cut off.
fn foam_texel_sea(texel: vec2<f32>, amount: f32) -> vec2<f32> {
    if amount <= 0.003 {
        return vec2<f32>(0.0);
    }
    let lacy = gale();
    let dir = select(vec2<f32>(1.0, 0.0), wind_dir(), lacy > 0.0);
    let d = foam_depth(texel, amount, dir, 1.0 + 1.6 * lacy);
    if d.x < 0.0 {
        if lacy > 0.0 && d.x > -0.12 && hash(texel + vec2<f32>(11.3, 4.7)) > 0.6 + 2.5 * -d.x {
            return vec2<f32>(1.0, 0.5 * lacy);
        }
        return vec2<f32>(0.0);
    }
    let bright = select(0.82, 1.0, d.x > 0.08 + 0.1 * (1.0 - d.y));
    let thick = smoothstep(0.0, 0.22, d.x);
    let hides = mix(1.0, (0.5 + 0.45 * thick) * (0.82 + 0.18 * hash(texel + vec2<f32>(5.9, 2.3))), lacy);
    return vec2<f32>(mix(bright, 1.0, lacy * 0.5), hides);
}
// Foam seen from far off, where its texels are smaller than a pixel: the share of the water it covers (about as
// `foam_texel` would cover it), broken up a little at the scale of a block while blocks are still a few pixels
// across. `x`: world columns (wrapped); `footprint`: blocks across a pixel.
fn foam_cover(x: vec2<f32>, amount: f32, footprint: f32) -> f32 {
    let share = smoothstep(0.12, 0.95, min(amount, 0.78)) * 0.9 * (1.0 - 0.2 * gale());
    // (broken up at every distance: finer patches near, coarser ones further off, never a flat sheet)
    let patches = mix(noise(x * 0.7), noise(x * 0.23 + vec2<f32>(3.7, 1.3)), smoothstep(0.25, 0.8, footprint));
    let broken = 0.5 + 0.9 * patches;
    return clamp(share * broken, 0.0, 0.85);
}

// How foam is lit: white in the day's light, dim at night, shaded where the picture under it is in shadow.
fn foam_light(under: vec3<f32>) -> vec3<f32> {
    let day = day_here();
    let bright = dot(under, vec3<f32>(0.3, 0.6, 0.1));
    // (in a cave, only the light there: the picture's)
    let lit = clamp(mix(0.1, 0.72, day) * (1.0 - 0.7 * cave_now) + 1.1 * bright, 0.0, 1.0);
    return vec3<f32>(0.96, 0.98, 1.0) * lit;
}

// The sky's light as the water mirrors it, roughly: a pale blue by day, a deep one at night.
fn sky_light() -> vec3<f32> {
    let day = clamp(water.more.z, 0.0, 1.0);
    return mix(mix(vec3<f32>(0.03, 0.04, 0.08), vec3<f32>(0.62, 0.74, 0.9), day), cave_rock(), cave_now);
}

// The light on water whose surface is tipped to `n`, seen from the camera at `p`, over `base` (the water's colour as
// the game drew it, flat): brighter where it faces the sun or mirrors more of the sky than flat water does, darker
// where it faces away, and the sun's glint.
fn water_light(base: vec3<f32>, n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
    let day = day_here();
    let v = -from_eye(p);
    let sun = normalize(g.sun.xyz);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0);
    let flat_fresnel = 0.02 + 0.98 * pow(1.0 - clamp(dot(up, v), 0.0, 1.0), 5.0);
    let diffuse = (max(dot(n, sun), 0.0) - max(sun.y, 0.0)) * 0.55 * day;
    var c = base * (1.0 + diffuse) + sky_light() * (fresnel - flat_fresnel) * 0.7;
    let glint = pow(max(dot(reflect(-v, n), sun), 0.0), 220.0) * day * smoothstep(-0.02, 0.15, sun.y);
    c += vec3<f32>(1.0, 0.95, 0.85) * glint * 1.6;
    // (in a cave a wet glint off whatever light is there, from above)
    let wet = pow(max(dot(reflect(-v, n), up), 0.0), 60.0) * cave_now;
    c += cave_rock() * wet * 0.8;
    return max(c, vec3<f32>(0.0));
}

// ---- the water's look ---------------------------------------------------------------------------------------------
// (shared by the moving surface, mesh.wgsl, and the pass over every other water pixel, look.wgsl: where one hands
// over to the other, both shade the water the same)

fn look_on() -> bool {
    return water.more.w > 0.5;
}
fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}
// The way the picture's `uv` looks from the camera.
// (from two points along its ray, not from the camera: the point a depth of 0.5 lands on is a tenth of a block out,
// and the game's view bobbing moves the eye about as far off the camera, which would turn the way right round)
fn way_at(uv: vec2<f32>) -> vec3<f32> {
    let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
    let near = g.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
    let far = g.inv_view_proj * vec4<f32>(ndc, 0.001, 1.0);
    return normalize(far.xyz / far.w - near.xyz / near.w);
}
// The way from the eye to `p` (a point from the camera).
fn from_eye(p: vec3<f32>) -> vec3<f32> {
    return normalize(p - g.eye.xyz);
}
// What the picture has at `uv`.
fn picture(uv: vec2<f32>) -> vec3<f32> {
    return textureSampleLevel(scene, scene_sampler, clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
}
fn on_picture(s: vec4<f32>) -> bool {
    return s.w > 0.0 && all(s.xy > vec2<f32>(0.0)) && all(s.xy < vec2<f32>(1.0));
}

// The sky the way `dir` (a unit vector) looks, roughly: a clear sky through the day, warm toward a low sun, deep blue
// at night, flat grey under cloud. (Its colour is the picture's own where the picture shows open sky: `sky_gain`.)
fn sky_model(dir: vec3<f32>) -> vec3<f32> {
    let day = clamp(water.more.z, 0.0, 1.0);
    let sun = normalize(g.sun.xyz);
    let up = clamp(dir.y, 0.0, 1.0);
    let zenith = mix(vec3<f32>(0.01, 0.016, 0.04), vec3<f32>(0.25, 0.45, 0.86), day);
    let horizon = mix(vec3<f32>(0.03, 0.04, 0.075), vec3<f32>(0.68, 0.79, 0.92), day);
    var c = mix(horizon, zenith, pow(up, 0.55));
    let low = smoothstep(-0.18, 0.02, sun.y) * (1.0 - smoothstep(0.08, 0.42, sun.y));
    let flat_dir = normalize(vec3<f32>(dir.x, 0.0, dir.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let flat_sun = normalize(vec3<f32>(sun.x, 0.0, sun.z) + vec3<f32>(0.0001, 0.0, 0.0));
    let toward = pow(max(dot(flat_dir, flat_sun), 0.0), 3.0);
    c = mix(c, vec3<f32>(1.0, 0.56, 0.32) * (0.35 + 0.65 * day), low * (0.25 + 0.75 * toward) * (1.0 - up) * 0.8);
    let cover = clamp(water.look.z, 0.0, 1.0);
    let grey = vec3<f32>(0.56, 0.59, 0.63) * mix(0.05, 0.85, day);
    return mix(c, grey, cover * 0.85);
}
// The picture's open sky over the model's (so the sky the water mirrors is the one the game draws, Big Skies' or
// vanilla's): a few points along the picture's top, 1 where none of them is sky.
// Worked out once a frame, in the vertex shaders (`sky_gain_of_picture`), and handed on to the pixels as it is: the
// same for every pixel, and a dozen reads of the picture a pixel otherwise.
var<private> sky_gain_now: vec3<f32> = vec3<f32>(1.0);
fn sky_gain() -> vec3<f32> {
    return sky_gain_now;
}
fn sky_gain_of_picture() -> vec3<f32> {
    var seen = vec3<f32>(0.0);
    var model = vec3<f32>(0.0);
    for (var i = 0; i < 3; i++) {
        let uv = vec2<f32>(0.2 + 0.3 * f32(i), 0.035);
        if depth_at(uv) <= 0.0 {
            seen += picture(uv);
            model += sky_model(way_at(uv));
        }
    }
    if luma(model) < 0.0001 {
        return vec3<f32>(1.0);
    }
    return clamp((seen + 0.01) / (model + 0.01), vec3<f32>(0.35), vec3<f32>(2.5));
}

// What the water at `p` mirrors the way `r` (a unit vector, upward): what the picture shows there, found by marching
// the ray across the world's depth (when `march`: little of it shows where the water is seen from high above); else
// the sky that way: the picture's own, at its edge where that way is off it (the sky barely changes along the
// picture's edge, and the model's would show as a seam), the model's past anything but sky.
fn mirrored(p: vec3<f32>, r_in: vec3<f32>, march: bool) -> vec3<f32> {
    let r = normalize(vec3<f32>(r_in.x, max(r_in.y, 0.015), r_in.z));
    let far = project(r * 600.0);
    // (off the picture's side, its edge there: the sky barely changes along it, and the model's would show as a seam;
    // off its top, the model's)
    let held = vec2<f32>(clamp(far.x, 0.002, 0.998), far.y);
    let aside = max(-far.x, far.x - 1.0);
    var sky: vec3<f32>;
    if far.w > 0.0 && far.y > 0.0 && far.y < 1.0 && aside < 0.4 && depth_at(held) <= 0.0 {
        sky = picture(held);
        if aside > 0.1 {
            sky = mix(sky, sky_model(r) * sky_gain(), smoothstep(0.1, 0.4, aside));
        }
    } else {
        sky = sky_model(r) * sky_gain();
    }
    sky = mix(sky, cave_rock(), cave_now);
    if !march {
        return sky;
    }
    var t = 0.4 + 0.02 * length(p);
    var last = 0.0;
    for (var i = 0; i < 10; i++) {
        let q = p + r * t;
        let s = project(q);
        if !on_picture(s) {
            break;
        }
        let d = depth_at(s.xy);
        if d > s.z {
            // (behind what the picture shows there: found, unless far behind it; then closer in on it)
            var lo = last;
            var hi = t;
            for (var k = 0; k < 4; k++) {
                let mid = 0.5 * (lo + hi);
                let m = project(p + r * mid);
                if depth_at(m.xy) > m.z {
                    hi = mid;
                } else {
                    lo = mid;
                }
            }
            let at = project(p + r * hi);
            // (and not the water itself, flat: far off, where the depth no longer tells the water from just above it,
            // or from a wave's trough under the game's flat water, where the ray starts under it (by a wall, where
            // the waves stand high and low, the game's water would be mirrored in a wedge of its own blue). Nothing
            // flat under the camera can be: a flat face seen from above faces up, and the mirrored way goes up, to
            // its underside. The foot of a wall or a trunk standing in it is kept, and a ledge's underside overhead)
            let hit = seen_at(at.xy);
            let behind = length(p + r * hi) - length(hit);
            let pixel = 1.0 / g.screen.xy;
            let face = cross(seen_at(at.xy + vec2<f32>(pixel.x, 0.0)) - hit, seen_at(at.xy + vec2<f32>(0.0, pixel.y)) - hit);
            let level = abs(face.y) > 0.8 * length(face) && hit.y < 0.0;
            if behind < 0.8 + hi * 0.25 && !level {
                let edge = smoothstep(0.0, 0.08, min(at.y, 1.0 - at.y)) * smoothstep(0.0, 0.01, min(at.x, 1.0 - at.x));
                return mix(sky, picture(at.xy), edge);
            }
            break;
        }
        last = t;
        t *= 1.6;
    }
    return sky;
}

// Light lines on a sunlit bed under shallow water, at x (world columns).
fn caustics(x: vec2<f32>) -> f32 {
    let t = water.sea.w;
    let a = 1.0 - abs(2.0 * gnoise(x * 0.9 + vec2<f32>(t * 0.31, t * 0.17)) - 1.0);
    let b = 1.0 - abs(2.0 * gnoise(x * 1.3 - vec2<f32>(t * 0.23, -t * 0.29) + 4.7) - 1.0);
    return pow(a * b, 4.0);
}

// A storm with the wind to go with it, 0 to 1 (the game's rain alone counts for a little storm: not for this).
fn gale() -> f32 {
    return water.wind.w * smoothstep(0.3, 0.8, water.wind.z);
}

// The wind's way over the water, a unit.
fn wind_dir() -> vec2<f32> {
    let d = water.wind.xy;
    return select(vec2<f32>(1.0, 0.0), normalize(d), length(d) > 0.01);
}

// The wind's own waves on open water: how high they stand (the sum of their heights, before anything near a shore
// lessens them), and the longest's length. A storm's are long and high, slow for their size as deep water's are.
fn wind_sea() -> vec2<f32> {
    let wind = water.wind.z;
    let storm = water.wind.w;
    return vec2<f32>(0.03 + 0.24 * wind * wind + 0.12 * storm + 0.38 * gale(), 2.5 + 7.0 * wind + 5.0 * storm + 13.0 * gale());
}

// How much of a feature `size` blocks across can be shown where a pixel is `footprint` blocks across: all of it
// while it spans several pixels, none once it would be finer than two or three (it would only shimmer and band).
fn shown(size: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(size / 10.0, size / 4.0, footprint);
}

struct WindWaves {
    h: f32,
    push: vec2<f32>,
    slope: vec2<f32>,
    // the whitecaps on their crests, and the foam left behind them, 0 to 1; the spray blown off them
    foam: f32,
    spray: f32,
}

// The wind's waves at x (world columns, wrapped), `height` high in all, the longest `length0`: a handful of
// trochoids round the way it blows, each left out once it would be finer than a pixel `footprint` blocks across.
fn wind_waves(x: vec2<f32>, height: f32, length0: f32, footprint: f32) -> WindWaves {
    var out: WindWaves;
    let t = water.sea.w;
    let wind = water.wind.z;
    let storm = gale();
    let dir = wind_dir();
    var turns = array<f32, 5>(0.0, 0.5, -0.42, 0.95, -0.8);
    var lengths = array<f32, 5>(1.0, 0.67, 0.51, 0.36, 0.26);
    var shares = array<f32, 5>(0.42, 0.26, 0.16, 0.1, 0.06);
    var starts = array<f32, 5>(0.0, 1.7, 4.1, 2.6, 5.3);
    let capping = smoothstep(0.45, 0.95, wind + 0.4 * water.wind.w);
    // (whitecaps come and go along a crest: patches of it white, never a whole line)
    let patchy = mix(1.0, smoothstep(0.38, 0.72, noise(x / 5.5 + vec2<f32>(t * 0.15, 0.0)) * 0.7 + noise(x / 1.8) * 0.3), smoothstep(0.0, 0.3, storm));
    for (var i = 0; i < 5; i++) {
        let c = cos(turns[i]);
        let s = sin(turns[i]);
        let d = vec2<f32>(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
        let l = length0 * lengths[i];
        let k = TAU / l;
        let w = sqrt(9.8 * k);
        let a = height * shares[i] * shown(l, footprint);
        let phase = k * dot(d, x) - w * t + starts[i];
        out.h += a * sin(phase);
        out.push += d * (0.75 * a * cos(phase));
        out.slope += d * (a * k * cos(phase));
        // (the tops of the longest two whiten in a strong wind; in a storm the white is left behind them too,
        // thinning over the next part of the wave)
        if i < 2 {
            let crest = smoothstep(0.82 - 0.27 * storm, 1.0, sin(phase));
            let since = fract((phase - 1.5707963) / TAU);
            let trail = storm * exp(-5.0 * since) * smoothstep(0.35, 0.7, noise(x / 3.0 + d * 1.7 + f32(i) * 3.1));
            out.foam = max(out.foam, min(capping * (crest * (0.55 + 0.25 * storm) + 0.45 * trail) * select(0.7 * storm, 1.0, i == 0) * patchy, 0.75));
            // (spray torn off the highest crests in a storm)
            if i == 0 {
                out.spray = storm * pow(crest, 3.0) * smoothstep(0.4, 0.8, noise(x / 4.0 + vec2<f32>(t * 0.9, 0.0))) * patchy;
            }
        }
    }
    // in a storm, streaks of foam drawn out down the wind, drifting with it
    if storm > 0.01 {
        let q = vec2<f32>(dot(x, dir), dot(x, vec2<f32>(-dir.y, dir.x)));
        let drift = q - vec2<f32>(t * 1.2, 0.0);
        // (broken and wandering, in lanes that come and go: not ruled lines)
        let bend = drift + vec2<f32>(0.0, 2.5 * noise(drift * 0.05 + 3.3));
        let streak = smoothstep(0.6, 0.85, 0.65 * noise(bend * vec2<f32>(0.11, 0.8)) + 0.35 * noise(bend * vec2<f32>(0.3, 2.1) + 7.0));
        let lanes = smoothstep(0.45, 0.75, noise(drift / 14.0 + 1.9));
        out.foam = max(out.foam, storm * 0.35 * streak * lanes);
    }
    return out;
}

// Cat's-paws: where a gust touches the water, a patch of it ruffled dark, running on down the wind. 0 to 1.
fn catspaw(x: vec2<f32>) -> f32 {
    let wind = water.wind.z;
    let t = water.sea.w;
    let dir = wind_dir();
    let q = (x - dir * t * (2.0 + 4.0 * wind)) / 20.0;
    let gust = clamp(g.wind.w, 0.0, 1.0);
    let blot = noise(q) * 0.65 + noise(q * 2.7 + vec2<f32>(5.1, 1.7)) * 0.35;
    return smoothstep(0.62, 0.82, blot + 0.22 * gust) * smoothstep(0.08, 0.35, wind + water.wind.w);
}

// Small ripples (the light's shimmer on any water), as a slope: the wind's, ruffled more in a cat's-paw. Near the
// camera read texel by texel, sixteen to a block, as the game's textures are: each texel tipped its own way.
fn ripple_slope(x_in: vec2<f32>, footprint: f32, strength: f32) -> vec2<f32> {
    let t = water.sea.w;
    let dir = wind_dir();
    let texels = 1.0 - smoothstep(0.03, 0.07, footprint);
    let x = select(x_in, (floor(x_in * 16.0) + 0.5) / 16.0, texels > 0.5);
    var slope = vec2<f32>(0.0);
    var scales = array<f32, 2>(1.1, 2.7);
    var weights = array<f32, 2>(1.0, 0.45);
    for (var i = 0; i < 2; i++) {
        let q = x * scales[i] - dir * t * (0.5 + 0.4 * f32(i)) + vec2<f32>(9.2, 3.3) * f32(i);
        let e = 0.08;
        let h = gnoise(q);
        let gx = (gnoise(q + vec2<f32>(e, 0.0)) - h) / e;
        let gz = (gnoise(q + vec2<f32>(0.0, e)) - h) / e;
        slope += vec2<f32>(gx, gz) * weights[i] * shown(1.0 / scales[i], footprint);
    }
    return slope * strength * 0.07;
}

// Rain's rings: each drop's ring spreading and fading, as a slope; none where a pixel is too wide to hold one.
fn rain_slope(x: vec2<f32>, footprint: f32) -> vec2<f32> {
    let rain = water.look.y;
    if rain < 0.01 || footprint > 0.2 {
        return vec2<f32>(0.0);
    }
    let t = water.sea.w;
    var slope = vec2<f32>(0.0);
    // (texel by texel near, as the game's textures are)
    let at = select(x, (floor(x * 16.0) + 0.5) / 16.0, footprint < 0.05);
    for (var layer = 0; layer < 2; layer++) {
        let q = at * 1.1 + vec2<f32>(0.37, 0.71) * f32(layer) * 3.0;
        let cell = floor(q);
        let side = select(vec2<f32>(0.0), vec2<f32>(-1.0), fract(q) < vec2<f32>(0.5));
        for (var c = 0; c < 4; c++) {
            let id = cell + side + vec2<f32>(f32(c % 2), f32(c / 2));
            let seed = hash(id + vec2<f32>(17.0, 5.0) * f32(layer));
            if seed > 0.25 + 0.75 * rain {
                continue;
            }
            let life = fract(t * 1.1 + seed * 7.0);
            let centre = id + vec2<f32>(hash(id + 3.1), hash(id + 7.7));
            let d = q - centre;
            let r = length(d);
            let ring = (r - life * 0.8) * 8.0;
            let fade = (1.0 - life) * (1.0 - life);
            slope += d / max(r, 0.001) * sin(ring * 1.6) * exp(-ring * ring * 0.35) * fade * 0.9;
        }
    }
    return slope * rain * (1.0 - smoothstep(0.08, 0.2, footprint));
}

// What a body of water is to the look: its tint (the biome's), how light its bed is, how deep it is under the
// surface here, how much white water churns in it (0 to 1) and how far a cat's-paw darkens it.
struct Body {
    tint: vec3<f32>,
    bed: f32,
    depth: f32,
    white: f32,
    paw: f32,
    // how much of the sun's glitter it takes (running water, lumpy, less)
    glint: f32,
}

// A body as the map has it at `u` (`p` from the camera), drawn toward the far map's over the map's last twenty
// blocks: so the water looks the same either side of where the map ends.
fn far_blend(p: vec3<f32>, u: vec2<f32>, body_in: Body) -> Body {
    var body = body_in;
    if water.far.w <= 0.0 {
        return body;
    }
    let edge = min(min(u.x, u.y), min(water.map.w - u.x, water.map.w - u.y));
    let w = 1.0 - smoothstep(0.0, 20.0, edge);
    if w <= 0.0 {
        return body;
    }
    let f = far_at(p);
    if f.wet <= 0.0 {
        return body;
    }
    body.depth = mix(body.depth, f.depth, w);
    body.tint = mix(body.tint, f.tint, w);
    body.bed = mix(body.bed, f.bed, w);
    return body;
}

// The game's water's own light at the picture's `uv`: its colour as lit there over the colour it has in full day
// (so torchlight, shade, night and whatever a shader pack does all carry over).
fn light_of(seen: vec3<f32>) -> f32 {
    return clamp(luma(seen) / 0.24, 0.015, 1.6);
}

// The water's look at `p` (from the camera) on the picture's `uv`, its surface tipped to `n`, a pixel `footprint`
// blocks across: clear in the shallows and the bed through it (turquoise over sand), deepening to navy (or a swamp's
// murk, as its tint has it) with depth; the sky and the shore mirrored as the angle lowers; the sun's (or the moon's)
// glitter; white water where it churns. `flat_uv`: where the water lies flat on the picture (the game's own).
fn shade_water(p: vec3<f32>, n_in: vec3<f32>, uv: vec2<f32>, flat_uv: vec2<f32>, body: Body, footprint: f32) -> vec3<f32> {
    let v = -from_eye(p);
    var n = n_in;
    if dot(n, v) < 0.02 {
        n = normalize(n + v * (0.02 - dot(n, v)));
    }
    let day = day_here();
    let cover = clamp(water.look.z, 0.0, 1.0);
    let seen = picture(flat_uv);
    let light = light_of(seen);
    // what is under the water, seen through it a little out of place (where that is still this water)
    var through = seen;
    let offset = vec3<f32>(n.x, 0.0, n.z) * min(body.depth, 3.0) * 0.35;
    let bent = project(p - offset);
    if on_picture(bent) && abs(length(seen_at(bent.xy)) - length(p)) < 0.6 + 0.04 * length(p) {
        through = picture(bent.xy);
    }
    // (clearer than the game's: its tint partly taken back out, so the bed shows its own colour, then turquoise over
    // a pale bed; light lines on it in the sun)
    let murk = clamp((max(body.tint.r, body.tint.g) - body.tint.b) / max(body.tint.b, 0.05) * 2.5 + 0.25, 0.0, 1.0);
    let own_tint = body.tint / max(luma(body.tint), 0.05);
    through = through / mix(vec3<f32>(1.0), own_tint, 0.42 * (1.0 - murk)) * 1.12;
    let hue = body.tint / max(max(body.tint.r, max(body.tint.g, body.tint.b)), 0.05);
    let plain = vec3<f32>(0.276, 0.518, 1.0);
    let toward_tint = clamp(mix(vec3<f32>(1.0), hue / plain, 0.6), vec3<f32>(0.4), vec3<f32>(2.6));
    let x = p.xz - water.map.xy + water.sea.xy;
    let shallow = exp(-0.5 * body.depth);
    let lines = caustics(x - offset.xz * 2.0) * day * (1.0 - 0.8 * cover) * body.bed * shallow * (1.0 - murk);
    through = through * mix(vec3<f32>(1.0), vec3<f32>(0.9, 1.14, 1.08), body.bed * (1.0 - murk)) * 1.08 + vec3<f32>(0.9, 0.95, 0.8) * lines * 0.35 * light;
    // the water's own colour, deeper with depth: navy out at sea (turquoise where the light still reaches the bed),
    // a swamp's green-brown murk
    let scatter = mix(vec3<f32>(0.03, 0.16, 0.19), vec3<f32>(0.075, 0.08, 0.028), murk) * mix(vec3<f32>(1.0), toward_tint, 0.3);
    let deep = mix(vec3<f32>(0.014, 0.05, 0.095) * toward_tint, vec3<f32>(0.04, 0.045, 0.016), murk * 0.85);
    let colour = mix(scatter, deep, smoothstep(1.0, 14.0, body.depth)) * light;
    let path = min(body.depth / max(abs(v.y), 0.22), 48.0);
    let absorb = 1.0 - exp(-mix(0.3, 1.0, murk) * path);
    var c = mix(through, colour, absorb);
    // (the game's texture's own grain kept on it, sixteen texels to a block)
    // the sky and the shore mirrored, more as the angle lowers (and less in a cat's-paw's ruffle)
    let r = reflect(-v, n);
    let fresnel = (0.02 + 0.98 * pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 5.0)) * (1.0 - 0.3 * body.paw);
    c = mix(c, mirrored(p, r, fresnel > 0.035), fresnel);
    // the sun's glitter on it, warm and long as the sun gets low, and the moon's at night; little under cloud
    let sun = normalize(g.sun.xyz);
    let shine = mix(1200.0, 160.0, smoothstep(0.02, 1.2, footprint));
    let sun_colour = mix(vec3<f32>(1.0, 0.52, 0.25), vec3<f32>(1.0, 0.95, 0.86), smoothstep(0.03, 0.4, sun.y))
        * smoothstep(-0.04, 0.05, sun.y) * day;
    let moon = -sun;
    let moon_colour = vec3<f32>(0.55, 0.62, 0.8) * 0.55 * smoothstep(-0.02, 0.12, moon.y) * (1.0 - day);
    let glint_sun = pow(max(dot(n, normalize(sun + v)), 0.0), shine);
    let glint_moon = pow(max(dot(n, normalize(moon + v)), 0.0), shine);
    let strength = (0.4 + shine / 260.0) * (1.0 - 0.93 * cover) * (0.35 + 0.65 * fresnel * 4.0);
    // (bright, but not blown out to a white blob where the ripples that would break it into glitter are finer than
    // a pixel, and the water a mirror: far off, a stream or a calm lake seen from high up toward the sun)
    let peak = mix(0.6, 3.5, shown(0.9, footprint));
    // (none in a cave: there the glint is off the light that is there, from above, as faint as it)
    let wet = pow(max(dot(n, normalize(vec3<f32>(0.0, 1.0, 0.0) + v)), 0.0), shine * 0.25);
    c += ((sun_colour * glint_sun + moon_colour * glint_moon) * (1.0 - cave_now) + cave_rock() * 1.5 * wet * cave_now) * min(strength, peak) * body.glint;
    // white water where it churns, lit as the water is
    c = mix(c, foam_light(seen) * 0.92, clamp(body.white, 0.0, 1.0) * 0.85);
    return max(c, vec3<f32>(0.0));
}

// The game's water's own grain at the picture's `uv` (its texture, sixteen texels to a block): the picture there
// over its mean round about, where its texels are still a pixel or more across; 1 elsewhere.
fn grain_at(p: vec3<f32>, uv: vec2<f32>, footprint: f32) -> f32 {
    let near = 1.0 - smoothstep(0.04, 0.1, footprint);
    if near <= 0.0 {
        return 1.0;
    }
    let e = 1.5 / 16.0;
    var mean = 0.0;
    var taps = array<vec3<f32>, 4>(vec3<f32>(e, 0.0, 0.0), vec3<f32>(-e, 0.0, 0.0), vec3<f32>(0.0, 0.0, e), vec3<f32>(0.0, 0.0, -e));
    for (var i = 0; i < 4; i++) {
        mean += luma(picture(project(p + taps[i]).xy));
    }
    let here = luma(picture(uv));
    return mix(1.0, clamp(here / max(mean * 0.25, 0.004), 0.75, 1.3), near * 0.7);
}
