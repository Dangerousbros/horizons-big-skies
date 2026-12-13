// Every water pixel the moving surface doesn't draw (after sea.wgsl), over the game's own, in one pass over the
// picture: running water, still water past the moving surface (out to the horizon, past the map too: the game's
// water's top lies 8/9 up its block), the face of a fall and the mist at its foot, and from under the water its
// surface's underside and the light on the bed. The surface stays where the game has it: only its light changes.
//
// With the water's look off (the waves on), the water is lit as the waves always lit it, over the game's own colour.

struct Stage {
    @builtin(position) position: vec4<f32>,
    // the picture's sky over the model's (`sky_gain`)
    @location(0) @interpolate(flat) gain: vec3<f32>,
}

@vertex fn vs_main(@builtin(vertex_index) index: u32) -> Stage {
    var out: Stage;
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    out.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    out.gain = sky_gain_of_picture();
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

// A river's water carried by its current `flow` (blocks a second): two copies of a pattern sliding along it,
// taking turns, each fading out before it has gone far (`period` seconds), so the pattern moves with the water but
// never stretches, and how far it has slid is never more than the current carries it in a period: the same current
// read a little differently (the map made again as the player goes) moves it a little, not across the river. The
// phase (0 to 1) and weight of copy `k` now, and where at `x` it reads its pattern from.
struct Carried {
    at: array<vec2<f32>, 2>,
    w: array<f32, 2>,
}
fn carried(x: vec2<f32>, flow: vec2<f32>, period: f32, seed: f32) -> Carried {
    var c: Carried;
    let t = water.sea.w;
    for (var k = 0; k < 2; k++) {
        let phase = fract(t / period + 0.5 * f32(k));
        c.w[k] = 1.0 - abs(2.0 * phase - 1.0);
        // (each turn of a copy starts its pattern somewhere new, so no stretch of it is seen to slide back)
        let turn = floor(t / period + 0.5 * f32(k));
        let start = vec2<f32>(hash(vec2<f32>(turn, seed + f32(k))), hash(vec2<f32>(seed + f32(k), turn + 7.1))) * 37.0;
        c.at[k] = x - flow * phase * period + start;
    }
    return c;
}

// How big a river is, 0 (a brook) to 1 (a river forty blocks across or more), from its breadth (water.rs: running
// water's fourth entry).
fn river_size(breadth: f32) -> f32 {
    return smoothstep(4.0, 40.0, breadth);
}

// The water's height (as far as the light is concerned) at x: ripples carried by the current and drawn out along
// it (`run`: its current and roughness), the longer and stronger the faster it runs, and larger on a big river; slow
// water nearly still (a pool mirrors); standing waves where it runs rough, staying where they are; the foot of a fall
// `near` (0 to 1) boiling. A pixel `footprint` blocks across.
fn river_height(x: vec2<f32>, run: vec4<f32>, size: f32, near: f32, footprint: f32) -> f32 {
    let t = water.sea.w;
    let flow = run.xy;
    let speed = length(flow);
    let dir = along(flow);
    let fast = smoothstep(0.15, 1.6, speed);
    let long = 1.0 + (1.5 + 2.0 * size) * fast;
    let scale = mix(1.0, 0.55, size);
    var h = 0.0;
    let c = carried(x, flow, 2.4, 3.0);
    for (var k = 0; k < 2; k++) {
        let y = c.at[k] * scale;
        h += c.w[k] * (noise_along(y * 0.8, dir, long, true) + 0.5 * shown(0.6 / scale, footprint) * noise_along(y * 1.9 + 5.3, dir, long, true)
            + 0.25 * shown(0.3 / scale, footprint) * noise_along(y * 3.7 + 9.1, dir, long, true));
    }
    h *= (0.012 + 0.07 * fast) / scale * mix(1.0, 1.3, size);
    // standing waves where it runs rough: crests across the current that stay where they are, their shapes changing
    // as one set fades into the next
    let rough = smoothstep(0.3, 1.0, run.z);
    if rough > 0.0 {
        let across = vec2<f32>(-dir.y, dir.x);
        for (var k = 0; k < 2; k++) {
            let phase = fract(t / 1.7 + 0.5 * f32(k));
            let w = 1.0 - abs(2.0 * phase - 1.0);
            let turn = floor(t / 1.7 + 0.5 * f32(k));
            let o = vec2<f32>(hash(vec2<f32>(turn, 1.3 + f32(k))), hash(vec2<f32>(2.9 + f32(k), turn))) * 29.0;
            h += rough * 0.16 * w * shown(1.2, footprint) * (noise_along(x * 0.9 + o, across, 3.0, true) - 0.5);
        }
    }
    // the foot of a fall, boiling
    h += near * 0.1 * (gnoise(x * 1.6 + vec2<f32>(t * 1.1, -t * 0.7)) + 0.6 * shown(0.3, footprint) * gnoise(x * 3.3 - vec2<f32>(t * 1.7, t * 0.4)));
    return h;
}

// Whether the moving surface draws the still water at `u` (mesh.wgsl's cell there: sea.wgsl's `cell_drawn`).
fn meshed(u: vec2<f32>) -> bool {
    return cell_drawn(floor((u - 0.25) * 2.0) * 0.5 + 0.25);
}

// The mist at a fall's foot between the camera and `p` (the way `dir`, `far` away): a cloud round the pool, lying
// low over it, drifting; as much of it as the way to `p` passes through (so ground inside it takes only the
// little in front of it, and nothing has an edge). 0 to 1.
fn mist(dir: vec3<f32>, far: f32) -> f32 {
    let fall = water.fall;
    if fall.w <= 0.0 || !look_on() {
        return 0.0;
    }
    // (a pool's width and a little: thick there, not a veil over the whole view)
    let r = min(water.more.x * 0.5 + 1.5, 6.0);
    let squash = vec3<f32>(1.0, 2.0, 1.0);
    let centre = (fall.xyz + vec3<f32>(0.0, 0.6, 0.0)) * squash;
    let way = dir * squash;
    let stretch = length(way);
    let e = way / stretch;
    let along = dot(centre, e);
    let aside = max(dot(centre, centre) - along * along, 0.0);
    // (a gaussian cloud summed along the way, to `far`: erf as tanh, near enough)
    let passed = 0.5 * (tanh(1.2 * (far * stretch - along) / r) + tanh(1.2 * along / r));
    let t = water.sea.w;
    let x = (dir * clamp(along / stretch, 0.0, far) - fall.xyz).xz + water.sea.xy;
    let drift = 0.65 + 0.35 * noise(x * 0.5 + vec2<f32>(t * 0.4, -t * 0.25));
    return min(clamp(fall.w, 0.0, 1.0) * 0.8 * exp(-aside / (r * r)) * clamp(passed, 0.0, 1.0) * drift, 0.4);
}

// A face of water standing up at `p` (facing `facing`): a fall pouring down it, or a step in a stream. `falls` 0 for
// a step a block high, 1 for a fall several blocks high; `below` how far under the lip the point is; `edge` how near
// the point is to an edge of the fall the water doesn't go on past (0 none, 1 at it). The sheet poured over the lip
// clear and dark, breaking up and whitening as it falls, a narrow mountain fall mostly white, in broken wavy streaks
// carried down at the speed the water has fallen to (faster lower down); ragged and thin at its edges, so a fall a
// block wide is a ribbon of water, not a box; lit the same on every side (the game's own shade on a block's sides,
// darker one way than the other, taken out), so its corners don't show. Texel by texel, sixteen a block.
fn fall_face(p: vec3<f32>, facing: vec3<f32>, uv: vec2<f32>, u: vec2<f32>, falls: f32, below: f32, edge: f32, footprint: f32) -> vec3<f32> {
    let side = normalize(vec2<f32>(-facing.z, facing.x) + vec2<f32>(0.0001, 0.0));
    let x = p.xz - water.map.xy + water.sea.xy;
    let t = water.sea.w;
    let across = floor(dot(x, side) * 16.0) / 16.0;
    let y = floor((p.y + water.map.z) * 16.0) / 16.0;
    // (blocks a second: falling from rest at the lip, as a body does, though slowed by the air)
    let speed = 2.0 + 0.8 * sqrt(19.6 * max(below, 0.0));
    var streak = 0.0;
    var clump = 0.0;
    let period = 0.7;
    for (var k = 0; k < 2; k++) {
        let phase = fract(t / period + 0.5 * f32(k));
        let w = 1.0 - abs(2.0 * phase - 1.0);
        let turn = floor(t / period + 0.5 * f32(k));
        let start = hash(vec2<f32>(turn, 5.0 + f32(k))) * 41.0;
        let yy = y + speed * phase * period + start;
        // (each streak wandering a little side to side as it falls)
        let wave = across + 0.1 * (noise(vec2<f32>(across * 1.5, yy * 0.4)) - 0.5);
        // (threads down it, broken into clots and gaps, not ruled lines)
        let thread = noise(vec2<f32>(wave * 9.0, yy * 0.5 + 3.0 * hash(vec2<f32>(floor(wave * 9.0), 2.0))));
        streak += w * mix(thread, noise(vec2<f32>(wave * 4.5 + 2.0, yy * 1.7)), 0.45);
        clump += w * noise(vec2<f32>(wave * 3.0 + 7.0, yy * 1.4));
    }
    var body: Body;
    let c = smooth_c(u);
    body.tint = c.rgb;
    body.bed = 0.0;
    body.depth = 1.0;
    body.paw = 0.0;
    body.glint = 0.0;
    body.white = 0.0;
    // (the water itself, as it faces: what is behind it through it, the sky and the shore mirrored a little; turned
    // toward the eye, so a fall's sides are lit as its front is)
    let toward = -from_eye(p);
    let n = normalize(vec3<f32>(facing.x, 0.08, facing.z) + vec3<f32>(toward.x, 0.0, toward.z) * 0.8);
    let water_seen = shade_water(p, n, uv, uv, body, footprint);
    // (smooth and glassy where it curves over the lip, but light, the sky on it, never a dark band; white within a
    // block, even a short step's; the bigger the fall the whiter, only a few darker streaks of water left through it)
    let lip = 1.0 - smoothstep(0.0, 0.7, below);
    let aerated = mix(0.5, 1.0, smoothstep(0.0, 0.8, below)) * mix(0.8, 0.97, falls);
    var white = aerated * (0.28 + 0.85 * streak + 0.22 * clump) - 0.08 * (1.0 - aerated);
    // (ragged and thin at an edge, gaps through it, the water behind showing)
    let rag = noise(vec2<f32>(across * 5.0 + 3.0, y * 0.9 + t * speed * 0.5));
    white *= 1.0 - edge * smoothstep(0.3, 0.8, rag) * 0.5;
    white = clamp(white, 0.0, 0.96);
    // (the game shades a block's x sides darker than its z sides: lit as if all one, not a box's faces)
    let shade = select(0.8, 0.6, abs(facing.x) > abs(facing.z));
    let seen = picture(uv) * (0.7 / shade);
    // (and the white itself rushing down, texel by texel: droplets and threads in it, carried at the water's speed)
    let rush = noise(vec2<f32>(across * 16.0, (y + t * speed) * 2.2)) * shown(0.1, footprint);
    let lit = foam_light(seen) * (0.72 + 0.14 * streak + 0.28 * rush);
    // (the water between the white light, not dark: lit through, the sky on its curve at the lip; in a cave only
    // what light is there)
    let glassy = mix(water_seen, foam_light(seen) * 0.82, 0.3 + 0.25 * lip) + vec3<f32>(0.1, 0.11, 0.12) * lip * (1.0 - smoothstep(0.0, 0.25, below)) * (1.0 - cave_now);
    var color = mix(glassy, lit, white);
    // (where the water thins at an edge, what is behind it through it more than the water)
    color = mix(color, glassy, edge * (1.0 - white) * 0.3);
    return color;
}

// Whether `q` (from the camera) is on a fall's water: on or just inside a falling column, between its top and its
// bed. (The column a face of it belongs to may be either side of the face.)
fn on_fall(q: vec3<f32>) -> bool {
    let u = q.xz - water.map.xy;
    for (var k = 0; k < 4; k++) {
        let off = select(vec2<f32>(0.0, select(-0.04, 0.04, k == 3)), vec2<f32>(select(-0.04, 0.04, k == 1), 0.0), k < 2);
        let cell = vec2<i32>(floor(u + off));
        if load_d(cell).y > 0.9 {
            let a = load_a(cell);
            let top = a.x - water.map.z;
            if q.y < top + 0.15 && q.y > top - a.z - 0.05 {
                return true;
            }
        }
    }
    return false;
}

// The way a fall's side faces at `p`, where `p` is on one: its column's side nearest the point, level (the faces
// are the game's blocks', upright and square). At a fall's outline the slope read from the neighbouring pixels runs
// off onto what is behind, and says nothing; this doesn't. w 0 off a fall's sides.
fn fall_facing(p: vec3<f32>) -> vec4<f32> {
    let u = p.xz - water.map.xy;
    for (var k = 0; k < 4; k++) {
        let off = select(vec2<f32>(0.0, select(-0.04, 0.04, k == 3)), vec2<f32>(select(-0.04, 0.04, k == 1), 0.0), k < 2);
        let cell = vec2<i32>(floor(u + off));
        if load_d(cell).y > 0.9 {
            let a = load_a(cell);
            let top = a.x - water.map.z;
            let local = u - (vec2<f32>(cell) + 0.5);
            if p.y < top - 0.02 && p.y > top - a.z - 0.05 && max(abs(local.x), abs(local.y)) > 0.45 {
                let n = select(vec2<f32>(0.0, sign(local.y)), vec2<f32>(sign(local.x), 0.0), abs(local.x) > abs(local.y));
                return vec4<f32>(n.x, 0.0, n.y, 1.0);
            }
        }
    }
    return vec4<f32>(0.0);
}

// What is behind a fall at the picture's `uv` (its water at `p`, `footprint` blocks a pixel), where the water frays
// away and the fall is narrower than the block it stands in: the nearest thing beside it in the picture, across the
// screen either way, that is further off and is neither the fall's water nor any other water (the game's own,
// whose colour the look hasn't given it yet); the rock or the sky beside the fall. w 0 where nothing is found within
// a block or so.
fn behind_fall(uv: vec2<f32>, p: vec3<f32>, footprint: f32) -> vec4<f32> {
    let far = length(p);
    let step = max(0.06 / max(footprint, 0.0005), 1.0) / g.screen.x;
    for (var k = 1; k <= 24; k++) {
        for (var s = -1; s <= 1; s += 2) {
            let uv2 = uv + vec2<f32>(f32(s * k) * step, 0.0);
            if uv2.x < 0.0 || uv2.x > 1.0 {
                continue;
            }
            if depth_at(uv2) <= 0.0 {
                return vec4<f32>(picture(uv2), 1.0);
            }
            let q = seen_at(uv2);
            // (the rock a fall stands against may be as far off as the back of its side: not nearer than that)
            if length(q) < far - 0.25 || on_fall(q) {
                continue;
            }
            let u2 = q.xz - water.map.xy;
            let b2 = load_b(vec2<i32>(floor(u2)));
            let wet2 = abs(b2.w - STILL) < 0.5 || abs(b2.w - RUNNING) < 0.5;
            if wet2 && abs(q.y - (load_a(vec2<i32>(floor(u2))).x - water.map.z)) < 0.2 {
                continue;
            }
            return vec4<f32>(picture(uv2), 1.0);
        }
    }
    return vec4<f32>(0.0);
}

// Whether the picture's colour `seen` is the game's water's, tinted `tint` (its hue, whatever the light; over a pale
// bed too), not stone, sand, snow or grass: past the map, where the far map can't tell the water from the land
// beside it at its height (by a far shore, along a stream).
fn game_water_seen(seen: vec3<f32>, tint: vec3<f32>) -> bool {
    return dot(normalize(seen + vec3<f32>(0.001)), normalize(tint + vec3<f32>(0.001))) > 0.94;
}

// The game's water in a cave: as `tint` (the map's), or as the cave's own biome's water where the player is
// (`water.cave`: a crystal cave's lavender, a copper cave's verdigris).
fn cave_water_seen(seen: vec3<f32>, tint: vec3<f32>) -> bool {
    return game_water_seen(seen, tint) || (water.cave.w > 0.5 && game_water_seen(seen, water.cave.rgb));
}

// The game's water far off past the map at `p`, seen so low its slope can't be read from its neighbours: its top
// 8/9 up a block; or, so far off the depth no longer holds a ninth of a block, at the sea's level.
fn past_map(p: vec3<f32>, mapped: bool, low: bool) -> bool {
    if mapped || p.y >= 0.0 || (low && -p.y > 0.1 * length(p)) {
        return false;
    }
    let sea = water.tint.w;
    return abs(fract(p.y + water.look.w) - 8.0 / 9.0) < 0.006 || (sea > -1000.0 && abs(p.y - sea) < 0.0002 * length(p));
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    sky_gain_now = in.gain;
    let uv = in.position.xy / g.screen.xy;
    let p = seen_at(uv);
    // (the surface's slope from its neighbours, and blocks across a pixel, before anything is left out)
    let dx = dpdx(p);
    let dy = dpdy(p);
    let footprint = max(length(dx.xz), length(dy.xz));
    let sky = depth_at(uv) <= 0.0;
    let seen = picture(uv);
    cave_seen_now = seen;
    cave_at_now = p;
    cave_light_now = luma(seen) * 1.2;
    let dir = way_at(uv);
    let haze = mist(dir, select(length(p), 1000.0, sky));
    var facing = normalize(cross(dy, dx));
    if dot(facing, p) > 0.0 {
        facing = -facing;
    }
    let t = water.sea.w;
    let u = p.xz - water.map.xy;
    let x = u + water.sea.xy;
    let mapped = inside_map(u);
    // (in a cave, the water lit by the light there, not the sky's: 0 off the map)
    cave_now = select(0.0, cave_at(u), mapped);
    let a = load_a(vec2<i32>(floor(u)));
    let b = load_b(vec2<i32>(floor(u)));
    let level = a.x - water.map.z;
    let under = water.look.x;
    var color = seen;
    var drawn = false;
    // (what is behind a fall where it frays, shown in its place: the rock's, hazed as the rock is)
    var beside = false;

    if sky {
        // (only the mist)
    } else if under > 0.0 {
        // under the water: its surface's underside, and the light on the bed
        if !look_on() {
            discard;
        }
        let fade = smoothstep(0.0, 0.3, under);
        let day = day_here();
        let cover = clamp(water.look.z, 0.0, 1.0);
        let light = mix(0.04, 1.0, day) * (1.0 - 0.45 * cover);
        let tint = select(water.tint.rgb, smooth_c(u).rgb, mapped);
        let murk = clamp((max(tint.r, tint.g) - tint.b) / max(tint.b, 0.05) * 2.5 + 0.25, 0.0, 1.0);
        let deep = mix(vec3<f32>(0.03, 0.13, 0.2), vec3<f32>(0.07, 0.08, 0.03), murk) * light;
        if abs(p.y - under) < 0.15 && facing.y < -0.5 {
            // the surface from under it: the waves' underside; the sky through it inside the window straight up
            // (Snell's), beyond it the depths mirrored; foam on it dark against the sky, the light rippling on it
            // (not read texel by texel from below: the window's rim would break into blocks)
            let smooth_print = max(footprint, 0.072);
            var slope = ripple_slope(x, smooth_print, 0.5 + 1.2 * water.wind.z);
            var foam = 0.0;
            if mapped && water.more.y > 0.5 {
                let here = here_at(u);
                let s = surface_at(u, here, footprint);
                let n = still_normal(u, here, s, smooth_print).xyz;
                slope = vec2<f32>(-n.x, -n.z) / max(n.y, 0.2);
                foam = s.foam;
            } else {
                let sea = wind_sea();
                let w = wind_waves(x, sea.x, sea.y, footprint);
                slope += w.slope;
                foam = w.foam;
            }
            let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
            let up = from_eye(p);
            let out = refract(up, -n, 1.33);
            var c = deep * 1.3;
            if dot(out, out) > 0.0 {
                let f = 0.02 + 0.98 * pow(1.0 - clamp(dot(up, n), 0.0, 1.0), 5.0);
                let window = sky_model(out) * sky_gain() * (1.0 - f) * 1.1;
                c = mix(c, window, smoothstep(0.0, 0.25, out.y));
            }
            c *= 0.85 + 0.35 * caustics(x * 0.8);
            let foam_seen = foam_texel(floor(x * 16.0), foam) * (1.0 - smoothstep(0.045, 0.11, footprint)) + foam_cover(x, foam, footprint) * smoothstep(0.045, 0.11, footprint);
            c = mix(c, vec3<f32>(0.72, 0.78, 0.8) * light * 0.8, clamp(foam_seen, 0.0, 1.0) * 0.85);
            // (the water's own fog over it, as far off as it is: the game's, as its picture has it there)
            c = mix(c, seen, smoothstep(0.0, 1.0, 1.0 - exp(-length(p) / 28.0)));
            color = mix(seen, c, fade);
            drawn = true;
        } else if p.y < under - 0.1 && facing.y > 0.5 && day > 0.01 {
            // the bed, light lines playing on it, fading with depth and distance
            let lines = caustics(x) * day * (1.0 - 0.8 * cover) * exp(-(under - p.y) * 0.12) * exp(-length(p) / 30.0);
            color = seen * (1.0 + 0.9 * lines * fade * (1.0 - murk));
            drawn = true;
        }
    } else {
        // what the map has here: water (still or running) whose surface is this pixel's, or a block of it under
        let kind = b.w;
        let is_running = abs(kind - RUNNING) < 0.5;
        let wet = mapped && (is_running || abs(kind - STILL) < 0.5 || abs(kind - GUESSED) < 0.1);
        // (up to a block's top: the game raises a corner of water to it where water stands over a neighbour, a fall's
        // foot in its pool; not so high as a lily pad lying on it)
        let in_water = wet && p.y < level + 0.117 && p.y > level - 1.0;
        // a face of water standing up: a fall, or a step in a stream (the column behind it holding water above here)
        var face_of = -1.0;
        var below = 0.0;
        var edge = 0.0;
        // (how far in from the nearest edge the water doesn't go on past, blocks along the face, and which way it is)
        var open = 9.0;
        var open_way = 0.0;
        var column = vec2<f32>(0.0);
        // (the way the fall pours: to the lowest water beside its column; and how far back from its front a point on
        // a side of it is, 0 at the front, 1 at the back)
        var down = vec2<f32>(0.0);
        var back = 0.0;
        // (on a fall's side, its own way, whatever the neighbouring pixels say at its outline)
        if look_on() && mapped && facing.y < 0.9 {
            let snapped = fall_facing(p);
            if snapped.w > 0.5 {
                facing = snapped.xyz;
            }
        }
        if abs(facing.y) < 0.35 && look_on() {
            var behind = p.xz - facing.xz * 0.05 - water.map.xy;
            // (at a fall's corner the point is on two of its faces at once: its column the one either way along)
            if load_d(vec2<i32>(floor(behind))).y < 0.9 {
                let tangent = vec2<f32>(-facing.z, facing.x) * 0.06;
                if load_d(vec2<i32>(floor(behind + tangent))).y > 0.9 {
                    behind += tangent;
                } else if load_d(vec2<i32>(floor(behind - tangent))).y > 0.9 {
                    behind -= tangent;
                }
            }
            if inside_map(behind) {
                let cell = vec2<i32>(floor(behind));
                let ka = load_a(cell);
                let kb = load_b(cell).w;
                let wet_behind = abs(kb - STILL) < 0.5 || abs(kb - RUNNING) < 0.5;
                // (right up to its top, where the game raises the column's corners a little over the water behind;
                // and no lower than its bed: a cave's walls under a river are rock, not a fall down from it)
                let top_behind = ka.x - water.map.z;
                if wet_behind && top_behind > p.y - 0.12 && p.y > top_behind - ka.z - 0.1 && (ka.z >= 1.5 || top_behind > p.y + 0.1) {
                    // (how much it falls: a column of water standing several blocks, not a step one block high)
                    face_of = smoothstep(1.5, 4.0, ka.z);
                    column = vec2<f32>(cell);
                    // (a fall's own: its lip's at its lip, its foot's a block and a half under it and on down: down a
                    // shaft into a cave the game lights it with the shaft's full sky light, the cave round it dark)
                    let caves = cave_of(cell);
                    cave_now = mix(caves.x, caves.y, smoothstep(0.0, 1.5, ka.x - water.map.z - p.y));
                    cave_light_now = -1.0;
                    var low = 1.0e9;
                    for (var r = 0; r < 4; r++) {
                        let way = select(vec2<i32>(0, select(-1, 1, r == 3)), vec2<i32>(select(-1, 1, r == 1), 0), r < 2);
                        let na = load_a(cell + way);
                        let nk = load_b(cell + way).w;
                        if (abs(nk - STILL) < 0.5 || abs(nk - RUNNING) < 0.5) && na.x < low && na.x < ka.x - 0.9 {
                            low = na.x;
                            down = vec2<f32>(way);
                        }
                    }
                    back = 0.5 - dot(behind - (vec2<f32>(cell) + 0.5), down);
                    below = max(ka.x - water.map.z - p.y, 0.0);
                    // (its edges: either way along the face, where the column beside holds no water at this height)
                    let along = vec2<f32>(-facing.z, facing.x);
                    let step = vec2<i32>(round(along / max(abs(along.x), abs(along.y))));
                    let q = dot(behind - (vec2<f32>(cell) + 0.5), vec2<f32>(step));
                    for (var e = -1; e <= 1; e += 2) {
                        let n = load_a(cell + step * e);
                        let nb = load_b(cell + step * e).w;
                        let holds = (abs(nb - STILL) < 0.5 || abs(nb - RUNNING) < 0.5) && n.x - water.map.z > p.y && n.x - water.map.z - n.z < p.y;
                        if !holds {
                            edge = max(edge, 1.0 - smoothstep(0.0, 0.4, 0.5 - q * f32(e)));
                            if 0.5 - q * f32(e) < open {
                                open = 0.5 - q * f32(e);
                                open_way = f32(e);
                            }
                        }
                    }
                }
            }
        }
        // (a fall is a sheet poured off the front of its lip, not a block: seen from the side only a thin edge of
        // water at the front, wavering; seen from the front narrower than its block, a ribbon, frayed away at its open
        // edges in long ragged lobes carried down with the water, so its sides are never a box's; whole at the lip,
        // where it pours over, and fraying the more the further it has fallen)
        var frayed = false;
        let poured = smoothstep(0.0, 0.6, face_of) * mix(0.3, 1.0, smoothstep(0.0, 1.2, below));
        let speed = 2.0 + 0.8 * sqrt(19.6 * below);
        let yy = p.y + water.map.z;
        let sheet_side = face_of >= 0.0 && dot(down, down) > 0.5 && abs(dot(facing.xz, down)) < 0.5;
        var cut = false;
        if sheet_side {
            let seed = dot(column, vec2<f32>(1.7, 9.3)) + 11.0 + dot(facing.xz, vec2<f32>(3.1, 7.7));
            let thick = 0.1 + 0.16 * noise(vec2<f32>((yy + t * speed * 0.7) * 0.8, seed));
            cut = back > mix(1.0, thick, poured);
        } else if face_of >= 0.0 && open < 0.5 {
            let seed = dot(column, vec2<f32>(1.7, 9.3)) + open_way * 5.3;
            var fray = 0.02 + 0.3 * noise(vec2<f32>((yy + t * speed * 0.8) * 0.55, seed)) + 0.1 * noise(vec2<f32>((yy + t * speed) * 1.6, seed + 3.1));
            fray = min(fray * poured * (1.0 + 0.4 * smoothstep(3.0, 12.0, below)), 0.36);
            cut = open < fray;
        }
        if cut {
            let gap = behind_fall(uv, p, footprint);
            // (in a cave, not the game's own water past the ribbon: lit by a shaft's full sky light, it would stand
            // out against the cave as the fall did; toned as the cave's water is instead, `in_cave`)
            let caved = cave_now > 0.004;
            if gap.w > 0.5 && !(caved && game_water_seen(gap.rgb, smooth_c(u).rgb)) {
                color = gap.rgb;
                drawn = true;
                frayed = true;
                beside = true;
            } else if caved && game_water_seen(seen, smooth_c(u).rgb) {
                color = seen;
                drawn = true;
                frayed = true;
            }
        }
        if frayed {
            // (what is behind it, beside it)
        } else if face_of >= 0.0 {
            color = fall_face(p, facing, uv, u, face_of, below, edge * face_of, footprint);
            drawn = true;
        } else if facing.y > 0.55 || in_water || !mapped {
            // (a top: by its slope, or wherever the map has water at this height, so no edge between blocks, no
            // flowing block's slope and no seam where two waters meet is left out; or past the map, where the far
            // map has the game's water at this height, or where nothing is known of it, the game's water's top)
            var past = false;
            var far: Far;
            if !mapped {
                far = far_at(p);
                past = select((past_map(p, mapped, false) && facing.y > 0.55) || past_map(p, mapped, true), far.water, far.known);
                if past && far.ask {
                    past = game_water_seen(seen, far.tint);
                }
            }
            if in_water && is_running {
                color = running_water(p, u, a, uv, footprint);
                drawn = true;
            } else if (in_water && (!meshed(u) || p.y > level + 0.03)) || past {
                color = still_water(p, u, uv, footprint, mapped, far);
                drawn = true;
            }
        }
        // a pool or a stream in a cave under the land (not the map's water): the game's own, toned as the cave's water
        // is (`in_cave`)
        // (its top, or a side of it where it runs down a step: read in its own column, a hair behind a side)
        let pool_cell = vec2<i32>(floor(u - select(vec2<f32>(0.0), facing.xz * 0.05, abs(facing.y) < 0.5)));
        let pool = cave_pool_of(pool_cell) - water.map.z;
        if !drawn && mapped && look_on() && p.y > pool - 3.05 && p.y < pool + 1.02 && cave_water_seen(seen, smooth_c(u).rgb) {
            cave_now = cave_of(pool_cell).x;
            color = seen;
            drawn = cave_now > 0.004;
        }
        // water deep in a cave, under the land where the map has nothing of it (a lake, a river far down under the
        // rock), a block or more under the land's top: the game's own water, toned as the cave's water is. Its top, at
        // a height no block's top is (not a step of blue ice, a block of lapis); or a side of it, on a block's side
        // (not an amethyst's slanted crystals) and as deep a blue as the game's water (not ice's paler blue)
        if !drawn && mapped && look_on() {
            let side = abs(facing.y) < 0.35;
            let roof = land_over(vec2<i32>(floor(u - select(vec2<f32>(0.0), facing.xz * 0.05, side)))) - water.map.z;
            let f = fract(p.y + water.look.w);
            let across = select(fract(u.y), fract(u.x), abs(facing.x) > abs(facing.z));
            let hi = max(seen.r, max(seen.g, seen.b));
            let lo = min(seen.r, min(seen.g, seen.b));
            let shaped = select(facing.y > 0.5 && f > 0.06 && f < 0.95, min(across, 1.0 - across) < 0.03 && hi - lo > 0.55 * hi, side);
            var tint = smooth_c(u).rgb;
            if dot(tint, tint) < 0.01 {
                tint = water.tint.rgb;
            }
            if shaped && p.y < roof - 1.0 && cave_water_seen(seen, tint) {
                cave_now = smoothstep(1.0, 2.5, roof - p.y);
                color = seen;
                drawn = cave_now > 0.004;
            }
        }
    }
    if drawn && !beside {
        color = in_cave(color);
    }
    // (the mist hangs over the water and the fall; on the rock round it only faintly, never a halo)
    if haze > 0.002 {
        let on = select(0.3, 1.0, (drawn && !beside) || sky);
        color = mix(color, foam_light(seen) * 0.95, haze * on);
        drawn = true;
    }
    if !drawn {
        discard;
    }
    return vec4<f32>(color, 1.0);
}

// Still water at `p` (the picture's `uv`), the moving surface's way but flat: its waves' light and foam (the map's,
// or past it the wind's on open water).
fn still_water(p: vec3<f32>, u: vec2<f32>, uv: vec2<f32>, footprint: f32, mapped: bool, far: Far) -> vec3<f32> {
    let x = u + water.sea.xy;
    let seen = picture(uv);
    let waves = water.more.y > 0.5;
    var n = vec3<f32>(0.0, 1.0, 0.0);
    var foam = 0.0;
    var spray = 0.0;
    var paw = 0.0;
    var body: Body;
    body.tint = water.tint.rgb;
    body.bed = 0.45;
    body.depth = 24.0;
    var here: Here;
    if mapped {
        here = here_at(u);
        let c = smooth_c(u);
        body.tint = c.rgb;
        body.bed = c.w;
        body.depth = max(here.depth, 0.05);
        body = far_blend(p, u, body);
    } else {
        // (past the map: the far map's water, or where it has none, the map's on average, deep)
        body.tint = far.tint;
        body.depth = far.depth;
        body.bed = far.bed;
    }
    if waves && mapped {
        let s = surface_at(u, here, footprint);
        let tipped = still_normal(u, here, s, footprint);
        n = tipped.xyz;
        paw = tipped.w;
        foam = s.foam;
        spray = s.spray;
    } else if waves {
        let sea = wind_sea();
        let w = wind_waves(x, sea.x, sea.y, footprint);
        paw = catspaw(x);
        var slope = w.slope + ripple_slope(x, footprint, 0.35 + 1.2 * water.wind.z + 2.2 * paw);
        if look_on() {
            slope += rain_slope(x, footprint);
        }
        n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
        foam = w.foam;
        spray = w.spray;
    } else {
        // (the waves off: only the light's shimmer, and the rain)
        let slope = ripple_slope(x, footprint, 0.3 + 0.5 * water.wind.z) + rain_slope(x, footprint);
        n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    }
    body.paw = paw;
    body.white = 0.0;
    body.glint = 1.0;
    var color: vec3<f32>;
    if look_on() {
        color = shade_water(p, n, uv, uv, body, footprint) * grain_at(p, uv, footprint);
    } else {
        color = water_light(seen, n, p);
    }
    // foam, as the moving surface has it: texel by texel near, the share it covers further off
    let fine = 1.0 - smoothstep(0.045, 0.11, footprint);
    let texel = floor(x * 16.0);
    let texel_foam = foam_texel_sea(texel, foam);
    let f = texel_foam.x * fine;
    let cover = foam_cover(x, foam, footprint) * (1.0 - fine) * (1.0 - 0.5 * smoothstep(0.3, 3.0, footprint));
    if f > 0.0 || cover > 0.0 {
        let shade = 0.8 + 0.3 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0)) * (1.0 - cave_now) + 0.2;
        let white = foam_light(seen) * clamp(shade, 0.6, 1.1);
        color = mix(select(color, mix(color, white * f, fine * texel_foam.y), f > 0.0), white * 0.94, cover);
    }
    color = mix(color, foam_light(seen), clamp(spray, 0.0, 1.0) * 0.4);
    // (white water where a fall lands, churned)
    if look_on() && mapped {
        let ch = churned(x, u, smooth_d(u).x, footprint);
        color = mix(color, foam_light(seen) * ch.y, ch.x);
    }
    return color;
}

// Running water at `p` (column entries `a`, the picture's `uv`): ripples carried by the current and drawn out along
// it, standing waves where it runs rough, the foot of a fall boiling; foam in lines along the banks, drawn out by the
// current, white water where it runs rough over a steep or narrow bed; with the look, slow water dark and mirroring,
// riffles bright, rapids white; a big river's features larger and its current plainer than a brook's. Everything
// read from where it is in the world and the current there, carried no further than the current takes it in a few
// seconds: as the map is made again round the player, the river's look goes on as it was.
fn running_water(p: vec3<f32>, u: vec2<f32>, a: vec4<f32>, uv: vec2<f32>, footprint: f32) -> vec3<f32> {
    // (its running let in over a stretch, from 38 blocks off to 28: the current is known only round the player, out to
    // about 40, and a river first heard there would otherwise start running all at once as you walk toward it)
    let shown_run = 1.0 - smoothstep(28.0, 38.0, length(p.xz));
    let run_heard = running_at(u);
    let run = vec4<f32>(run_heard.xyz * shown_run, run_heard.w);
    let t = water.sea.w;
    let x = u + water.sea.xy;
    let fall = water.fall;
    let near = select(0.0, fall.w * (1.0 - smoothstep(water.more.x * 0.4, water.more.x + 2.0, length(p.xz - fall.xz))), fall.w > 0.0);
    let round_about = smooth_a(u);
    let size = river_size(max(a.w, round_about.w));
    let speed = length(run.xy);
    let fast = smoothstep(0.15, 1.6, speed);
    let dir = along(run.xy);
    // (its detail let go only as it gets finer than the pixels: not by how far off it is, which would change as you
    // walk)
    let far = 1.0 - smoothstep(0.6, 2.0, footprint);
    // the light, tipped by the ripples
    let e = 0.06;
    let h = river_height(x, run, size, near, footprint);
    let hx = river_height(x + vec2<f32>(e, 0.0), run, size, near, footprint);
    let hz = river_height(x + vec2<f32>(0.0, e), run, size, near, footprint);
    var slope = vec2<f32>(hx - h, hz - h) / e * far;
    if look_on() {
        slope += rain_slope(x, footprint) * 0.6;
    }
    let n = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
    // (what is under the water seen a little out of place through it, where that is water still)
    var base = picture(uv);
    let bent = uv + slope * vec2<f32>(0.004, -0.004);
    let under = seen_at(bent);
    if abs(under.y - p.y) < 0.15 && abs(load_b(vec2<i32>(floor(under.xz - water.map.xy))).w - RUNNING) < 0.5 {
        base = picture(bent);
    }
    // the current's streaks: long, carried by it, a big river's longer and wider apart; what the lines on it and its
    // white water follow
    let c = carried(x, run.xy, 3.0, 11.0);
    let runs = smoothstep(0.04, 0.7, speed);
    var lines = 0.5;
    if runs > 0.0 {
        let scale = mix(0.5, 0.25, size);
        lines = 0.0;
        for (var k = 0; k < 2; k++) {
            lines += c.w[k] * noise_along(c.at[k] * scale, dir, 3.0 + 6.0 * runs, false);
        }
    }
    let streak = smoothstep(0.3, 0.75, lines);
    // foam: lines along both banks (the shore's distance, read smoothly), broken and carried by the current; white
    // water where it runs rough, the more where the bed is narrow, in streaks down the current; the foot of a fall; a
    // few flecks on slow water. Never the most of it, even running fast: broken, see-through at its edges.
    let s = round_about.y;
    let bank = smoothstep(0.12, 0.35, s) * (1.0 - smoothstep(0.7, 1.4 + 1.6 * size, s));
    let rapids = smoothstep(0.55, 1.0, run.z);
    let rough = smoothstep(0.1, 0.9, run.z);
    let narrow = 1.0 - smoothstep(3.0, 12.0, max(a.w, 1.0));
    var clumps = 0.0;
    for (var k = 0; k < 2; k++) {
        clumps += c.w[k] * noise_along(c.at[k] * vec2<f32>(0.45), dir, 1.0 + 2.5 * fast, false);
    }
    clumps = smoothstep(0.35, 0.75, clumps);
    let white_water = (rough * (0.14 + 0.26 * narrow) * (0.5 + 0.8 * clumps) + rapids * (0.1 + 0.3 * clumps)) * (0.55 + 0.75 * streak);
    var amount = min(0.03 * (1.0 - fast) + bank * (0.4 + 0.2 * fast) * (0.8 + 0.4 * clumps) + white_water, 0.5);
    // (a fall's lip: the water smooth and quick as it goes over, no foam lying on it; where a fall lands, churned
    // white, drawn below, not foam's clumps)
    let falling = smooth_d(u);
    amount *= 1.0 - 0.85 * falling.y;
    amount *= 1.0 - smoothstep(0.2, 0.6, falling.x);
    amount += near * (0.12 + 0.2 * noise(x * 0.9 + vec2<f32>(t * 0.4, -t * 0.3)));
    var color: vec3<f32>;
    if look_on() {
        var body: Body;
        let tint = smooth_c(u);
        body.tint = tint.rgb;
        body.bed = tint.w;
        body.depth = max(a.z, 0.1);
        body = far_blend(p, u, body);
        // (shallow water running fast and rough: brighter, aerated, a little white showing through it in streaks)
        let shallow = 1.0 - smoothstep(0.6, 2.5, a.z);
        body.white = min(rough * (0.08 + 0.16 * shallow + 0.08 * narrow) * (0.5 + 0.5 * clumps) + rapids * 0.06, 0.24) * (0.3 + 0.9 * streak) + near * 0.35;
        body.paw = 0.0;
        // (slow water a mirror, its glitter whole; fast water's broken)
        body.glint = mix(0.9, 0.35, fast) * (1.0 - 0.7 * near);
        // (the game's own texture's grain only on slow water: on running water it stands still under the current,
        // a lake's)
        color = shade_water(p, n, uv, uv, body, footprint) * mix(grain_at(p, uv, footprint), 1.0, 0.8 * fast);
    } else {
        color = water_light(base, n, p);
    }
    // the current's lines: paler water along the streaks and darker between, plain from the bank however far off its
    // ripples are finer than the pixels, so the water reads as running, not lying still
    if look_on() && runs > 0.0 {
        let paler = smoothstep(0.5, 0.8, lines) * runs * (0.17 + 0.1 * size) * (1.0 - 0.6 * rapids);
        let darker = (1.0 - smoothstep(0.2, 0.45, lines)) * runs * 0.16;
        color = mix(color, foam_light(base) * 0.85, paler) * (1.0 - darker);
    }
    // (texel by texel while a texel is a pixel or more, thin at a clump's rim; further off, the share of the water it
    // covers; drawn out along the current, the more the faster it runs, and longest along the banks)
    let fine = 1.0 - smoothstep(0.045, 0.11, footprint);
    let stretch = 1.4 + 2.2 * fast + 4.0 * bank * (0.4 + fast) + 1.5 * rapids * (1.0 - near);
    var foam = 0.0;
    var cover = 0.0;
    for (var k = 0; k < 2; k++) {
        let w = smoothstep(0.0, 0.35, c.w[k]);
        if fine > 0.0 && amount * w > 0.003 {
            let d = foam_depth(floor(c.at[k] * 16.0), min(amount, 1.0) * w, dir, stretch);
            foam = max(foam, smoothstep(0.0, 0.08, d.x) * (0.75 + 0.22 * smoothstep(0.08, 0.25, d.x)));
        }
        cover += c.w[k] * foam_cover(c.at[k], min(amount, 1.0) * 0.85, footprint);
    }
    foam *= fine;
    cover = min(cover, 0.5) * (1.0 - fine) * (0.6 + 0.5 * streak);
    if foam > 0.0 || cover > 0.0 {
        let shade = 1.0 + 0.6 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0)) * (1.0 - cave_now);
        let white = foam_light(base) * clamp(shade, 0.6, 1.1);
        color = mix(mix(color, white, foam), white * 0.94, cover);
    }
    if look_on() {
        let ch = churned(x, u, max(falling.x, near * 0.8), footprint);
        color = mix(color, foam_light(base) * ch.y, ch.x);
    }
    tally(3u, uv * g.screen.xy);
    return color;
}
