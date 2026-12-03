// Running water moving: over the game's own surface of a stream or river (the picture where the map says the water
// runs and the world's depth shows its top), ripples carried along by the current and tipping the light, drawn out
// along the way it runs; standing waves where it runs rough; the water boiling at the foot of a fall; and foam, in
// texels sixteen to a block, drifting with it: a few flecks on calm water, lines of it by the banks and behind rocks,
// white water in rapids and under a fall. The surface stays where the game has it: only its light changes.

struct Stage {
    @builtin(position) position: vec4<f32>,
}

@vertex fn vs_main(@builtin(vertex_index) index: u32) -> Stage {
    var out: Stage;
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    out.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    return out;
}

// How the water runs at `u` (columns from the map's corner), from the running columns round it only: its current
// (x, z, blocks a second), how rough, and how much running water there is to go by (0 none).
fn running_at(u: vec2<f32>) -> vec4<f32> {
    let p = u - 0.5;
    let i = vec2<i32>(floor(p));
    // (blended smoothly, not straight, between the columns' middles: a straight blend bends the current's slope at
    // every column's middle, and the ripples it carries would show the bend as a crease in the light)
    let g = p - floor(p);
    let f = g * g * (3.0 - 2.0 * g);
    var sum = vec4<f32>(0.0);
    var corners = array<vec2<i32>, 4>(vec2<i32>(0, 0), vec2<i32>(1, 0), vec2<i32>(0, 1), vec2<i32>(1, 1));
    for (var c = 0; c < 4; c++) {
        let o = corners[c];
        let b = load_b(i + o);
        let w = mix(1.0 - f.x, f.x, f32(o.x)) * mix(1.0 - f.y, f.y, f32(o.y)) * select(0.0, 1.0, abs(b.w - RUNNING) < 0.5);
        sum += vec4<f32>(b.xyz * w, w);
    }
    if sum.w < 0.001 {
        return vec4<f32>(0.0);
    }
    return vec4<f32>(sum.xyz / sum.w, sum.w);
}

// The way along the current at `flow`, and across it.
fn along(flow: vec2<f32>) -> vec2<f32> {
    let speed = length(flow);
    return select(vec2<f32>(1.0, 0.0), flow / speed, speed > 0.01);
}

// `dir` turned `angle` radians.
fn turned(dir: vec2<f32>, angle: f32) -> vec2<f32> {
    let c = cos(angle);
    let s = sin(angle);
    return vec2<f32>(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
}

// How much of a feature `size` blocks across can be shown where a pixel is `footprint` blocks across: all of it
// while it spans several pixels, none once it would be finer than two or three (it would only shimmer and band).
fn shown(size: f32, footprint: f32) -> f32 {
    return 1.0 - smoothstep(size / 10.0, size / 4.0, footprint);
}

// Ripples at x (world columns, wrapped), drawn out along the current `dir`: three sizes, each a little askew of
// the current and of each other, none finer than the pixel can hold.
fn ripples(x: vec2<f32>, dir: vec2<f32>, footprint: f32) -> f32 {
    var h = 0.0;
    var angles = array<f32, 3>(0.0, 0.45, -0.6);
    var scales = array<vec2<f32>, 3>(vec2<f32>(0.5, 1.3), vec2<f32>(1.1, 2.6), vec2<f32>(2.3, 4.8));
    var weights = array<f32, 3>(1.0, 0.5, 0.25);
    for (var i = 0; i < 3; i++) {
        let d = turned(dir, angles[i]);
        let q = vec2<f32>(dot(x, d), dot(x, vec2<f32>(-d.y, d.x)));
        h += weights[i] * shown(1.0 / scales[i].y, footprint) * gnoise(q * scales[i] + vec2<f32>(3.7, 8.1) * f32(i));
    }
    return h;
}

// The water's height (as far as the light is concerned) at x, its current `run`, the foot of a fall `near` (0 to 1),
// a pixel `footprint` blocks across.
fn river_height(x: vec2<f32>, run: vec4<f32>, near: f32, footprint: f32) -> f32 {
    let t = water.sea.w;
    let flow = run.xy;
    let speed = length(flow);
    let dir = along(flow);
    // two layers of ripples, carried along and taking turns, so the current shows without them stretching away
    let period = 2.4;
    var h = 0.0;
    for (var k = 0; k < 2; k++) {
        let phase = fract(t / period + 0.5 * f32(k));
        let w = 1.0 - abs(2.0 * phase - 1.0);
        h += w * ripples(x - flow * phase * period + vec2<f32>(17.0, 5.0) * f32(k), dir, footprint);
    }
    h *= 0.045 + 0.05 * min(speed, 2.0);
    // standing waves where it runs rough: short crests across the current that stay where they are, three trains a
    // little askew of each other, their phase and height wandering, so they lie in broken, uneven rows
    let rough = smoothstep(0.3, 1.0, run.z);
    var angles = array<f32, 3>(0.0, 0.38, -0.33);
    var sizes = array<f32, 3>(1.4, 1.05, 1.9);
    var shares = array<f32, 3>(0.5, 0.3, 0.35);
    for (var i = 0; i < 3; i++) {
        let d = turned(dir, angles[i]);
        let o = vec2<f32>(5.1, 2.7) * f32(i);
        let phase = dot(x, d) * TAU / sizes[i] + 3.0 * gnoise(x * 0.3 + o) + 0.5 * sin(t * 2.1 + f32(i) * 1.7);
        let height = shares[i] * smoothstep(0.4, 0.85, gnoise(x * vec2<f32>(0.33, 0.47) + o + 1.9));
        h += rough * 0.14 * height * sin(phase) * shown(sizes[i], footprint);
    }
    // the foot of a fall, boiling
    h += near * 0.28 * (gnoise(x * 1.6 + vec2<f32>(t * 1.1, -t * 0.7)) + 0.6 * shown(0.3, footprint) * gnoise(x * 3.3 - vec2<f32>(t * 1.7, t * 0.4)));
    return h;
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    let uv = in.position.xy / g.screen.xy;
    let p = seen_at(uv);
    // (the surface's slope from its neighbours, before anything is left out)
    let dx = dpdx(p);
    let dy = dpdy(p);
    if water.more.y < 0.5 || depth_at(uv) <= 0.0 {
        discard;
    }
    let u = p.xz - water.map.xy;
    if !inside_map(u) {
        discard;
    }
    let a = load_a(vec2<i32>(floor(u)));
    let b = load_b(vec2<i32>(floor(u)));
    let level = a.x - water.map.z;
    // the top of running water: on a running column, at or a little under the top of its water, facing up
    let facing = normalize(cross(dy, dx));
    if abs(b.w - RUNNING) > 0.5 || p.y > level + 0.06 || p.y < level - 1.0 || abs(facing.y) < 0.55 {
        discard;
    }
    let run = running_at(u);
    let t = water.sea.w;
    let x = u + water.sea.xy;
    let fall = water.fall;
    let near = select(0.0, fall.w * (1.0 - smoothstep(water.more.x * 0.4, water.more.x + 2.0, length(p.xz - fall.xz))), fall.w > 0.0);
    let far = 1.0 - smoothstep(40.0, 60.0, length(p));
    // (blocks across a pixel here)
    let footprint = max(length(dx.xz), length(dy.xz));

    // the light, tipped by the ripples
    let e = 0.06;
    let h = river_height(x, run, near, footprint);
    let hx = river_height(x + vec2<f32>(e, 0.0), run, near, footprint);
    let hz = river_height(x + vec2<f32>(0.0, e), run, near, footprint);
    let slope = vec2<f32>(hx - h, hz - h) / e * far;
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    // (what is under the water seen a little out of place through it, where that is water still)
    var base = textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb;
    let bent = uv + slope * vec2<f32>(0.004, -0.004);
    let under = seen_at(bent);
    if abs(under.y - p.y) < 0.15 && abs(load_b(vec2<i32>(floor(under.xz - water.map.xy))).w - RUNNING) < 0.5 {
        base = textureSampleLevel(scene, scene_sampler, bent, 0.0).rgb;
    }
    var color = water_light(base, n, p);

    // foam, carried along: a few flecks on calm water, lines by the banks and in the slack behind rocks, white water
    // where it runs rough and at the foot of a fall
    let dir = along(run.xy);
    let q = vec2<f32>(dot(x, dir), dot(x, vec2<f32>(-dir.y, dir.x)));
    let s = a.y;
    let bank = smoothstep(0.3, 0.9, s) * (1.0 - smoothstep(1.3, 2.8, s));
    var amount = 0.1 + 0.32 * bank * noise(q * vec2<f32>(0.25, 1.4) + vec2<f32>(-t * 0.3, 0.0));
    // (rapids: clumps drawn out along the current and torn into streaks, carried along with it, the rougher the more)
    let rapids = smoothstep(0.55, 1.0, run.z);
    let drift = q - vec2<f32>(t * length(run.xy) * 0.9, 0.0);
    let clumps = smoothstep(0.42, 0.72, 0.65 * noise(drift * vec2<f32>(0.28, 0.75)) + 0.35 * noise(drift * vec2<f32>(0.7, 1.6) + 5.3));
    let torn = smoothstep(0.3, 0.6, noise(drift * vec2<f32>(0.9, 3.2) + 9.1));
    amount += rapids * (0.03 + 0.6 * clumps * mix(0.35, 1.0, torn));
    // (the foot of a fall: white where it falls, breaking up as it spreads)
    amount += near * (0.45 + 0.5 * noise(x * 0.9 + vec2<f32>(t * 0.4, -t * 0.3))) * mix(0.6, 1.0, near);
    amount *= far;
    let period = 3.0;
    var foam = 0.0;
    // (texel by texel while a texel is a pixel or more; further off, the share of the water it covers)
    let fine = 1.0 - smoothstep(0.045, 0.11, footprint);
    if fine > 0.0 {
        for (var k = 0; k < 2; k++) {
            let phase = fract(t / period + 0.5 * f32(k));
            let w = smoothstep(0.0, 0.35, 1.0 - abs(2.0 * phase - 1.0));
            let texel = floor((x - run.xy * phase * period) * 16.0) + vec2<f32>(37.0, 91.0) * f32(k);
            foam = max(foam, foam_texel_along(texel, min(amount, 1.0) * w, dir, 1.6 + 1.8 * rapids * (1.0 - near)));
        }
    }
    let cover = foam_cover(x - run.xy * t * 0.5, min(amount, 1.0) * 0.85, footprint) * (1.0 - fine);
    if foam > 0.0 || cover > 0.0 {
        // (lit as the water under it faces the sun)
        let shade = 1.0 + 0.6 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0));
        let white = foam_light(base) * clamp(shade, 0.6, 1.1);
        // (the texels fading out as the cover fades in, never darkened)
        color = mix(select(color, mix(color, white * foam, fine), foam > 0.0), white * 0.94, cover);
    }
    tally(3u, in.position.xy);
    return vec4<f32>(color, 1.0);
}
