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
    let f = p - floor(p);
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

// Ripples at x (world columns, wrapped), drawn out along the current `dir`.
fn ripples(x: vec2<f32>, dir: vec2<f32>) -> f32 {
    let q = vec2<f32>(dot(x, dir), dot(x, vec2<f32>(-dir.y, dir.x)));
    return noise(q * vec2<f32>(0.55, 1.5)) + 0.5 * noise(q * vec2<f32>(1.2, 3.0) + 3.7) + 0.25 * noise(q * vec2<f32>(2.5, 5.5) + 8.1);
}

// The water's height (as far as the light is concerned) at x, its current `run`, the foot of a fall `near` (0 to 1).
fn river_height(x: vec2<f32>, run: vec4<f32>, near: f32) -> f32 {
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
        h += w * ripples(x - flow * phase * period + vec2<f32>(17.0, 5.0) * f32(k), dir);
    }
    h *= 0.035 + 0.05 * min(speed, 2.0);
    // standing waves where it runs rough: crests across the current that stay where they are
    let q = vec2<f32>(dot(x, dir), dot(x, vec2<f32>(-dir.y, dir.x)));
    let rough = smoothstep(0.3, 1.0, run.z);
    h += rough * 0.16 * sin(q.x * TAU / 1.4 + 2.0 * noise(q * 0.35) + 0.6 * sin(t * 2.3)) * (0.45 + 0.55 * noise(q * vec2<f32>(0.4, 1.3)));
    // the foot of a fall, boiling
    h += near * 0.28 * (noise(x * 1.6 + vec2<f32>(t * 1.1, -t * 0.7)) + 0.6 * noise(x * 3.3 - vec2<f32>(t * 1.7, t * 0.4)));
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

    // the light, tipped by the ripples
    let e = 0.06;
    let h = river_height(x, run, near);
    let hx = river_height(x + vec2<f32>(e, 0.0), run, near);
    let hz = river_height(x + vec2<f32>(0.0, e), run, near);
    let slope = vec2<f32>(hx - h, hz - h) / e * far;
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    // (what is under the water seen a little out of place through it, where that is water still)
    var base = textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb;
    let bent = uv + slope * vec2<f32>(0.004, -0.004);
    if abs(seen_at(bent).y - p.y) < 0.15 {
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
    // (rapids: in streaks along the current, the rougher the more)
    let rapids = smoothstep(0.55, 1.0, run.z);
    amount += rapids * (0.05 + 0.4 * smoothstep(0.35, 0.8, noise(q * vec2<f32>(0.35, 1.3) - vec2<f32>(t * 0.5, 0.0))));
    // (the foot of a fall: white where it falls, breaking up as it spreads)
    amount += near * (0.45 + 0.5 * noise(x * 0.9 + vec2<f32>(t * 0.4, -t * 0.3))) * mix(0.6, 1.0, near);
    amount *= far;
    let period = 3.0;
    var foam = 0.0;
    for (var k = 0; k < 2; k++) {
        let phase = fract(t / period + 0.5 * f32(k));
        let w = smoothstep(0.0, 0.35, 1.0 - abs(2.0 * phase - 1.0));
        let texel = floor((x - run.xy * phase * period) * 16.0) + vec2<f32>(37.0, 91.0) * f32(k);
        foam = max(foam, foam_texel_along(texel, min(amount, 1.0) * w, dir, 1.6 + 1.8 * rapids * (1.0 - near)));
    }
    if foam > 0.0 {
        // (lit as the water under it faces the sun)
        let shade = 1.0 + 0.6 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0));
        color = foam_light(base) * foam * clamp(shade, 0.6, 1.1);
    }
    return vec4<f32>(color, 1.0);
}
