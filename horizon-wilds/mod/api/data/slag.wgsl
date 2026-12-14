// Slag: the lava of the overworld's deep copper caves drawn as molten metal, over the game's own picture (slag.rs).
// A dark crust in plates drifting slowly down the channel, bright seams glowing between them and breathing, the
// crust thinner and the glow hotter in the channel's middle, and over it the air shimmering with the heat. Only where
// the map has slag: every other pixel is left as the game drew it.

@group(0) @binding(4) var slag_map: texture_2d<f32>;
struct Slag {
    // xy: the map's corner from the camera (x, z); z: the map's side (0: no map); w: seconds
    map: vec4<f32>,
    // xy: the map's corner in the world, modulo 1024 (for the patterns: they keep their place as the map moves); z:
    // the camera's y in the world
    world: vec4<f32>,
}
@group(0) @binding(6) var<uniform> slag: Slag;

const NONE: f32 = -1.0e3;
// how fast the crust drifts, blocks a second
const DRIFT: f32 = 0.22;
// how high over the slag the air shimmers, blocks
const HOT_AIR: f32 = 3.5;

struct Stage {
    @builtin(position) position: vec4<f32>,
}

@vertex fn vs_main(@builtin(vertex_index) i: u32) -> Stage {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: Stage;
    out.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

// The map's column under `u` (from the map's corner, blocks): [the surface's y in the world, way
// x, way z, heat]; x NONE outside the map or where there is no slag.
fn column(u: vec2<f32>) -> vec4<f32> {
    let side = i32(slag.map.z);
    let c = vec2<i32>(floor(u));
    if side <= 0 || any(c < vec2<i32>(0)) || any(c >= vec2<i32>(side)) {
        return vec4<f32>(-1.0e4, 0.0, 0.0, 0.0);
    }
    return textureLoad(slag_map, c, 0);
}

fn hash2(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}
fn hash1(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(41.3, 289.1))) * 15731.743);
}
fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let s = f * f * (3.0 - 2.0 * f);
    let a = hash1(i);
    let b = hash1(i + vec2<f32>(1.0, 0.0));
    let c = hash1(i + vec2<f32>(0.0, 1.0));
    let d = hash1(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, s.x), mix(c, d, s.x), s.y);
}
// The crust's plates: (the distance to the nearest plate's middle, to the second nearest, the nearest's own number)
fn plates(p: vec2<f32>, t: f32) -> vec3<f32> {
    let i = floor(p);
    let f = fract(p);
    var f1 = 8.0;
    var f2 = 8.0;
    var id = 0.0;
    for (var y = -1; y <= 1; y++) {
        for (var x = -1; x <= 1; x++) {
            let o = vec2<f32>(f32(x), f32(y));
            let h = hash2(i + o);
            // (each plate's middle wanders a little: the crust heaving)
            let m = o + 0.5 + 0.38 * sin(t * 0.35 + 6.2831 * h);
            let d = length(m - f);
            if d < f1 {
                f2 = f1;
                f1 = d;
                id = hash1(i + o);
            } else if d < f2 {
                f2 = d;
            }
        }
    }
    return vec3<f32>(f1, f2, id);
}

// The slag's look at `q` (the world's x, z, wrapped), drifting along `way`, its `heat` (1 mid-channel), `away` from
// the camera (blocks).
fn molten(q: vec2<f32>, way: vec2<f32>, heat: f32, t: f32, away: f32) -> vec3<f32> {
    let across = vec2<f32>(-way.y, way.x);
    // (in the channel's own frame, the plates drawn out along it a little, drifting down it)
    let along = dot(q, way) - t * DRIFT;
    let side = dot(q, across);
    let frame = vec2<f32>(along * 0.75, side);
    let big = plates(frame * 0.9, t);
    let small = plates(frame * 2.3 + vec2<f32>(17.0, 3.0), t * 1.3);
    // seams: the gap between plates, wider (and hotter) mid-channel; the small cracks only in the hottest
    let width = mix(0.05, 0.16, heat);
    let seam = 1.0 - smoothstep(0.0, width, big.y - big.x);
    let crack = (1.0 - smoothstep(0.0, 0.05, small.y - small.x)) * smoothstep(0.35, 0.9, heat);
    // (blurred far off, where a seam is thinner than a pixel: the glow spread over the crust instead)
    let far = smoothstep(18.0, 48.0, away);
    let glow_line = max(seam, 0.6 * crack) * (1.0 - far) + far * (0.22 + 0.25 * heat);
    // the glow breathing, slowly, plate by plate
    let pulse = 0.75 + 0.25 * sin(t * 1.1 + big.z * 6.2831 + 0.8 * value_noise(frame * 0.4 + t * 0.05));
    // the crust: dark slag with a dull red in it, a plate here and there still bright from the melt; the surface
    // stirring under it (a slow pattern the light moves over)
    let stir = value_noise(frame * 0.55 + vec2<f32>(t * 0.08, -t * 0.05));
    let warm = smoothstep(0.75, 1.0, big.z) * heat;
    var crust = mix(vec3<f32>(0.075, 0.045, 0.04), vec3<f32>(0.24, 0.07, 0.03), 0.35 * stir + 0.65 * warm);
    // (thinner near the plate's edge: it glows through it)
    crust += vec3<f32>(0.55, 0.13, 0.02) * smoothstep(0.32, 0.02, big.y - big.x) * (0.35 + 0.65 * heat);
    let hot = mix(vec3<f32>(1.25, 0.42, 0.08), vec3<f32>(1.6, 1.05, 0.45), 0.55 * heat * pulse);
    return mix(crust, hot * pulse, clamp(glow_line, 0.0, 1.0));
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    let uv = in.position.xy / g.screen.xy;
    let t = slag.map.w;
    let sky = depth_at(uv) <= 0.0;
    let p = seen_at(uv);
    let away = length(p);
    let dx = dpdx(p);
    let dy = dpdy(p);
    var facing = normalize(cross(dy, dx));
    if dot(facing, p) > 0.0 {
        facing = -facing;
    }

    // the air over the slag shimmering: how much of the way to what is seen runs through it (a few samples along
    // the line of sight, near ones only)
    var hot = 0.0;
    let reach = min(select(away, 40.0, sky), 40.0);
    let dir = p / max(away, 0.001);
    for (var k = 0; k < 10; k++) {
        let s = (f32(k) + 0.5) / 10.0 * reach;
        let q = dir * s;
        let c = column(q.xz - slag.map.xy);
        if c.x > NONE {
            let over = q.y + slag.world.z - c.x;
            hot += (1.0 - smoothstep(0.0, HOT_AIR, over)) * step(-0.3, over) * (0.4 + 0.6 * c.w);
        }
    }
    hot = clamp(hot / 3.0, 0.0, 1.0);

    // the slag's own surface: a top at the map's height there
    var color = vec3<f32>(0.0);
    var drawn = false;
    if !sky {
        let u = p.xz - slag.map.xy;
        let c = column(u);
        let y = p.y + slag.world.z;
        if c.x > NONE && facing.y > 0.5 && y > c.x - 0.35 && y < c.x + 0.12 {
            // the way and the heat, smoothly across the columns (no seam where one column hands over to the next)
            let f = fract(u - 0.5);
            let base = floor(u - 0.5);
            var way = vec2<f32>(0.0);
            var heat = 0.0;
            var weight = 0.0;
            for (var k = 0; k < 4; k++) {
                let o = vec2<f32>(f32(k & 1), f32(k >> 1));
                let n = column(base + o + 0.5);
                let w = mix(1.0 - f.x, f.x, o.x) * mix(1.0 - f.y, f.y, o.y) * step(NONE, n.x);
                way += n.yz * w;
                heat += n.w * w;
                weight += w;
            }
            way = select(c.yz, way / max(length(way), 0.001), length(way) > 0.01);
            heat = heat / max(weight, 0.001);
            let q = u + slag.world.xy;
            color = molten(q, way, heat, t, away);
            drawn = true;
        }
    }
    if !drawn && hot < 0.02 {
        discard;
    }
    // the shimmer: the picture read back a little out of place, rippling upward (never something near pulled over
    // something far)
    let a = sin(uv.y * 310.0 - t * 5.0 + 2.0 * sin(uv.x * 47.0 + t * 1.7));
    let b = sin(uv.y * 190.0 - t * 3.6 + uv.x * 71.0);
    var look_uv = clamp(uv + vec2<f32>(a + 0.5 * b, 0.7 * b) * 0.0022 * hot, vec2<f32>(0.0), vec2<f32>(1.0));
    if length(seen_at(look_uv)) < away - 1.0 {
        look_uv = uv;
    }
    if drawn {
        // (the slag itself wavers too, a little, under the hot air over it)
        return vec4<f32>(color, 1.0);
    }
    return vec4<f32>(textureSampleLevel(scene, scene_sampler, look_uv, 0.0).rgb, 1.0);
}
