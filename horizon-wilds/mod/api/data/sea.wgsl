// Still water moving: the sea, lakes and ponds drawn again over the game's own water as a surface of their own, a
// grid of half-block cells over the map (water.rs), each corner raised and moved by the waves:
//
// - the wind's own waves on open water, a handful of trochoids round the way it blows, the higher the harder it
//   blows and the further it has blown over the water (a pond stays nearly still), higher again in a storm;
// - near a shore, the swell coming in: its crests turning to meet the shore, slowing and bunching as the water
//   shallows, rising, steepening and pitching forward until they break, and the white water running on;
// - up a soft shore (sand, gravel, mud), the swash: a sheet of water running up the beach and draining back, its
//   front a line of foam, a lace of foam left on the wet sand as it goes; against a hard one (rock, a bank too high
//   to run up), the swell slamming into it, heaving up its foot and bursting white.
//
// Its colour is the game's own water under each corner (the picture as the world drew it, read where the water lies
// flat), tipped to the light by the waves, so it keeps the game's lighting, its fog and whatever a shader pack made
// of it. Foam is drawn on it in texels sixteen to a block, as the game's textures are, where the waves make it.

struct Here {
    // the shore's distance (out on the water above 0), the depth (land: its height over the water), the fetch, how
    // far the open water reaches out to sea
    s: f32,
    depth: f32,
    fetch: f32,
    open: f32,
    // the way to the shore (x, z), a unit
    toward: vec2<f32>,
    // 1 on a beach the swash runs up; 1 on water whose shore is hard (blended over a few blocks); how freely the
    // waves move here (0 at a wall or where nothing is known, rising over a few blocks off it)
    soft: f32,
    hard: f32,
    free: f32,
}

struct Surface {
    // up, and across (x, z)
    h: f32,
    push: vec2<f32>,
    // the foam on it, 0 to 1; the swash's sheet over the sand, 0 to 1; how wet the sand is, 0 to 1
    foam: f32,
    sheet: f32,
    wet: f32,
}

fn here_at(u: vec2<f32>) -> Here {
    var h: Here;
    let a = smooth_a(u);
    let b = smooth_b(u);
    h.s = a.y;
    h.depth = a.z;
    h.fetch = a.w;
    h.open = max(b.x, 0.0);
    // (the shore's distance falls toward the shore)
    let e = 0.75;
    let grad = vec2<f32>(smooth_a(u + vec2<f32>(e, 0.0)).y - smooth_a(u - vec2<f32>(e, 0.0)).y,
                         smooth_a(u + vec2<f32>(0.0, e)).y - smooth_a(u - vec2<f32>(0.0, e)).y);
    h.toward = select(vec2<f32>(0.0, 1.0), -normalize(grad), length(grad) > 0.001);
    h.soft = select(0.0, 1.0, abs(load_b(vec2<i32>(floor(u))).w - SOFT) < 0.5);
    // (the map's own blend of them: no step where a beach meets a headland)
    h.free = clamp(b.y, 0.0, 1.0);
    h.hard = clamp(b.z, 0.0, 1.0) * select(0.0, 1.0, h.s > 0.0);
    return h;
}

// How hard the swell comes in at the shore here, its height out at sea, its length and its period.
fn swell(here: Here) -> vec3<f32> {
    let wind = water.wind.z;
    let storm = water.wind.w;
    // (the map's sea, or without it any wide water, a little)
    let strength = max(water.sea.z, 0.45) * smoothstep(14.0, 70.0, here.open);
    let height = (0.08 + 0.18 * wind + 0.32 * storm) * strength;
    return vec3<f32>(height, 10.0 + 6.0 * storm, 5.6 - 1.2 * storm);
}

// The swell's phase at x (columns from the map's corner, in the world's frame for its noise) and the shore's
// distance `s`: it comes in toward the shore (the phase rises as the distance falls), its crests slowing and closing
// up over the last few blocks, and wandering along the shore so no two lines are straight.
fn swell_phase(x: vec2<f32>, s: f32, length: f32, period: f32) -> f32 {
    let t = water.sea.w;
    let k = TAU / length;
    let s_pos = max(s, 0.0);
    let bunched = s + 0.8 * 6.0 * (1.0 - exp(-s_pos / 6.0));
    let wander = 1.4 * noise(x / 23.0) + 0.7 * noise(x / 9.0 + 3.1);
    return TAU * t / period + k * bunched + wander * TAU * 0.35;
}

fn surface_at(u: vec2<f32>, here: Here) -> Surface {
    var out: Surface;
    let t = water.sea.w;
    let x = u + water.sea.xy;
    let wind = water.wind.z;
    let storm = water.wind.w;
    // fading out far off, where the map ends (the game's flat water beyond)
    let centre = water.map.w * 0.5;
    let far = 1.0 - smoothstep(centre * 0.72, centre * 0.95, length(u - vec2<f32>(centre)));

    // the wind's waves on open water
    if here.s > 0.0 {
        var dir = water.wind.xy;
        dir = select(vec2<f32>(1.0, 0.0), normalize(dir), length(dir) > 0.01);
        // (smaller in the surf, where the swell is the thing)
        let height = (0.03 + 0.24 * wind * wind + 0.12 * storm) * (0.2 + 0.8 * smoothstep(3.0, 48.0, here.fetch))
            * smoothstep(0.0, 2.5, here.s) * (0.45 + 0.55 * smoothstep(2.0, 12.0, here.s)) * here.free;
        let length0 = 2.5 + 7.0 * wind + 5.0 * storm;
        var turns = array<f32, 5>(0.0, 0.5, -0.42, 0.95, -0.8);
        var lengths = array<f32, 5>(1.0, 0.67, 0.51, 0.36, 0.26);
        var shares = array<f32, 5>(0.42, 0.26, 0.16, 0.1, 0.06);
        var starts = array<f32, 5>(0.0, 1.7, 4.1, 2.6, 5.3);
        for (var i = 0; i < 5; i++) {
            let c = cos(turns[i]);
            let s = sin(turns[i]);
            let d = vec2<f32>(dir.x * c - dir.y * s, dir.x * s + dir.y * c);
            let k = TAU / (length0 * lengths[i]);
            let w = sqrt(9.8 * k);
            let a = height * shares[i];
            let phase = k * dot(d, x) - w * t + starts[i];
            out.h += a * sin(phase);
            out.push += d * (0.75 * a * cos(phase));
            // (the tops of the steepest whiten in a strong wind)
            if i == 0 {
                out.foam += smoothstep(0.45, 0.95, wind + 0.4 * storm) * smoothstep(0.82, 1.0, sin(phase)) * 0.55
                    * smoothstep(8.0, 30.0, here.fetch);
            }
        }
    }

    // the swell coming in to the shore
    let sw = swell(here);
    if sw.x > 0.005 && here.s > -12.0 && here.s < 26.0 {
        let phase = swell_phase(x, here.s, sw.y, sw.z);
        let phi = phase - TAU * floor(phase / TAU);
        // (0 just behind the crest, rising to 1 just in front of it)
        let theta = phi / TAU;
        if here.s > 0.0 {
            let d = max(here.depth, 0.05);
            // rising as the water shallows; breaking once it is near as high as the water is deep
            let shoal = 1.0 + 1.1 * (1.0 - smoothstep(0.6, 7.0, d));
            // (at most a block and a half from trough to crest before it breaks: the heaviest surf about two at
            // the break; dying away toward a wall)
            let a = min(sw.x * shoal, 0.75) * smoothstep(-0.2, 1.5, here.s) * (1.0 - smoothstep(15.0, 25.0, here.s))
                * here.free;
            let breaking = smoothstep(0.18, 0.45, a / (d + 0.2)) * (1.0 - here.hard);
            // before it breaks: a trochoid, its crest sharpening, then its top pitching forward over its face
            let q = 0.55 + 0.3 * breaking;
            var h = a * cos(phi);
            var push = here.toward * (q * a * sin(phi));
            let lip = pow(max(cos(phi - 0.35), 0.0), 6.0);
            push += here.toward * (breaking * (1.0 - breaking) * 4.0 * a * 0.7 * lip);
            h += breaking * (1.0 - breaking) * 4.0 * a * 0.25 * lip;
            // once broken: a bore, a step of white water running in, falling away behind its front (the front a
            // short slope, not a cliff, so it never folds or shows the cells it lies across)
            let bore_height = min(a, 0.42 * (d + 0.25));
            let rise = smoothstep(0.88, 1.0, theta);
            let behind = exp(-3.2 * theta);
            let bore = bore_height * mix(1.2 * behind - 0.4, 0.8, rise);
            let broken = smoothstep(0.7, 1.0, breaking);
            out.h += mix(h, bore, broken);
            out.push += mix(push, here.toward * (bore_height * 0.25 * mix(behind, 1.0, rise)), broken);
            // foam: its crest whitening as it breaks, and the white water behind
            let crest = smoothstep(0.2, 0.7, breaking) * smoothstep(0.86, 1.0, cos(phi - 0.2));
            let white = broken * (0.1 + 0.85 * mix(exp(-3.0 * theta), 1.0, rise)) * (0.6 + 0.7 * noise(x / 2.5 + vec2<f32>(0.0, t * 0.2)));
            out.foam = max(out.foam, max(crest, white));
            // against a hard shore: the crest arriving heaves the water up its foot and bursts white, the foam
            // spreading back off it and thinning
            let foot = here.hard * (1.0 - smoothstep(0.0, 2.8, here.s));
            let slam = exp(-5.0 * fract(theta + 0.08));
            out.h += foot * sw.x * 0.5 * slam;
            out.foam = max(out.foam, foot * (1.1 * slam + 0.35 * exp(-1.5 * theta) * (1.0 - smoothstep(0.0, 4.0, here.s))));
        } else if here.soft > 0.5 {
            // the swash up the beach: the bore reaching the water's edge (the phase there) runs up the sand, slowing,
            // then drains back; the foam on its front, and a lace of it left on the sand as it goes
            let edge = swell_phase(x, 0.0, sw.y, sw.z);
            let th = (edge - TAU * floor(edge / TAU)) / TAU;
            let climb = here.depth;
            // (further in some places than others along the beach)
            let lobes = 0.6 + 0.8 * noise(x / 5.0 + 11.0);
            let reach = ((0.5 + 3.5 * sw.x + 0.4 * storm) * (1.0 - smoothstep(0.0, 0.8, climb)) * lobes + 0.25);
            var front = 0.0;
            if th < 0.28 {
                front = reach * sin(th / 0.28 * 1.5707963);
            } else {
                front = reach * (1.0 - smoothstep(0.28, 0.78, th));
            }
            let inland = -here.s;
            out.sheet = 1.0 - smoothstep(front - 0.15, front + 0.02, inland);
            out.h = 0.025 * out.sheet;
            let on_front = out.sheet * smoothstep(front - 0.55, front - 0.05, inland) * select(0.55, 1.0, th < 0.28);
            let lace = select(0.0, 1.0, inland < reach) * (1.0 - smoothstep(0.28, 1.0, th)) * 0.5;
            out.foam = max(on_front, lace * (1.0 - out.sheet * 0.6));
            out.wet = select(0.0, 1.0, inland < reach + 0.1) * (1.0 - smoothstep(0.35, 1.0, th));
        }
    }

    // the foot of a fall: the water boiling
    let fall = water.fall;
    if fall.w > 0.0 {
        let to = (u + water.map.xy) - fall.xz;
        let r = water.more.x;
        let near = 1.0 - smoothstep(r * 0.5, r + 2.5, length(to));
        out.h += near * fall.w * 0.08 * (noise(x * 1.7 + vec2<f32>(t * 1.3, -t * 0.9)) - 0.5);
        out.foam = max(out.foam, near * fall.w * 0.85);
    }
    out.h *= far;
    out.push *= far;
    out.foam *= far;
    return out;
}

struct Stage {
    @builtin(position) position: vec4<f32>,
    // where it is from the camera, and where it would be on still water
    @location(0) at: vec3<f32>,
    @location(1) flat_at: vec3<f32>,
    // columns from the map's corner (where on the water it is, however the waves move it)
    @location(2) u: vec2<f32>,
    // 1 where there is water (or swash) to draw
    @location(3) shown: f32,
}

@vertex fn vs_main(@builtin(vertex_index) index: u32) -> Stage {
    var out: Stage;
    let side = u32(water.map.w) * 2u;
    let cell = index / 6u;
    var corners = array<vec2<f32>, 6>(vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
                                      vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let corner = corners[index % 6u];
    // (half a block apart, a quarter in from the columns' edges: each corner in one column)
    let low = vec2<f32>(f32(cell % side), f32(cell / side)) * 0.5 + 0.25;
    let u = low + corner * 0.5;
    let a = load_a(vec2<i32>(floor(u)));
    let kind = load_b(vec2<i32>(floor(u))).w;
    out.u = u;
    // (a cell is drawn whole or not at all: not where any corner's column is unknown, nor where none shows water,
    // nor out past where the waves have faded away)
    var known = true;
    var any = false;
    var corner_cells = array<vec2<f32>, 4>(vec2<f32>(0.0, 0.0), vec2<f32>(0.5, 0.0), vec2<f32>(0.0, 0.5), vec2<f32>(0.5, 0.5));
    for (var c = 0; c < 4; c++) {
        let t = vec2<i32>(floor(low + corner_cells[c]));
        let k = load_b(t).w;
        known = known && load_a(t).x > -1000.0;
        any = any || abs(k - STILL) < 0.5 || abs(k - SOFT) < 0.5;
    }
    let centre = water.map.w * 0.5;
    if !known || !any || water.more.y < 0.5 || length(low + 0.25 - vec2<f32>(centre)) > centre * 0.95 {
        out.position = vec4<f32>(0.0, 0.0, -2.0, 1.0);
        return out;
    }
    let level = a.x - water.map.z;
    let still = abs(kind - STILL) < 0.5;
    let soft = abs(kind - SOFT) < 0.5;
    out.shown = select(0.0, 1.0, still || soft);
    // (the land's own top under the swash)
    let base_y = select(level, level + a.z, soft);
    let flat_at = vec3<f32>(u.x + water.map.x, base_y, u.y + water.map.y);
    var at = flat_at;
    if still || soft {
        let here = here_at(u);
        let s = surface_at(u, here);
        // (held flat right round a camera close over the water, so the surface stays where the game has it)
        let near = smoothstep(0.6, 5.0, length(flat_at.xz)) + smoothstep(2.0, 4.0, -level);
        let calm = min(near, 1.0);
        at += vec3<f32>(s.push.x, s.h, s.push.y) * calm;
    }
    out.at = at;
    out.flat_at = flat_at;
    out.position = g.view_proj * vec4<f32>(at, 1.0);
    return out;
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    // (blocks across a pixel here: where a texel of foam is smaller than a pixel or two, it is drawn as the share
    // of the water it covers, not texel by texel, so it can't shimmer or band)
    let footprint = max(length(dpdx(in.u)), length(dpdy(in.u)));
    // (and how far the cells are drawn out across the screen, the waves' push and all)
    let drawn_out = max(length(dpdx(in.at)) / max(length(dpdx(in.u)), 1e-5), length(dpdy(in.at)) / max(length(dpdy(in.u)), 1e-5));
    if in.shown < 0.5 {
        discard;
    }
    let uv = in.position.xy / g.screen.xy;
    let here = here_at(in.u);
    let s = surface_at(in.u, here);
    let land = here.s <= 0.0;
    // what the world has at this pixel: the game's water itself (drawn over, whatever the waves do), or something in
    // front of the waves (left be), or behind them
    let seen = seen_at(uv);
    let seen_u = seen.xz - water.map.xy;
    var on_water = false;
    if inside_map(seen_u) {
        let a = load_a(vec2<i32>(floor(seen_u)));
        let kind = load_b(vec2<i32>(floor(seen_u))).w;
        on_water = abs(kind - STILL) < 0.5 && abs(seen.y - (a.x - water.map.z)) < 0.08;
    }
    let me = length(in.at);
    // (over a column nothing was read of, or blended with one, only where the game's own water is, at the level the
    // sea was taken at: the four columns the surface is blended from, as smooth_a blends them)
    let blended = vec2<i32>(floor(in.u - 0.5));
    var guessed = false;
    for (var c = 0; c < 4; c++) {
        guessed = guessed || abs(load_b(blended + vec2<i32>(c % 2, c / 2)).w - GUESSED) < 0.1;
    }
    if !on_water && guessed {
        discard;
    }
    if !on_water && length(seen) < me - 0.04 - 0.002 * me {
        tally(2u, in.position.xy);
        discard;
    }
    // the game's water under it, as the game drew it, flat (or the picture here, where that is out of sight)
    let flat_seen = project(in.flat_at);
    var base = textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb;
    if flat_seen.w > 0.0 && all(flat_seen.xy > vec2<f32>(0.0)) && all(flat_seen.xy < vec2<f32>(1.0))
        && abs(depth_at(flat_seen.xy) - flat_seen.z) < 0.0005 + 0.02 * flat_seen.z {
        base = textureSampleLevel(scene, scene_sampler, flat_seen.xy, 0.0).rgb;
    }
    var color: vec3<f32>;
    var n = vec3<f32>(0.0, 1.0, 0.0);
    if !land {
        tally(0u, in.position.xy);
        if on_water {
            tally(1u, in.position.xy);
        }
    }
    if land {
        // the swash over the sand: a thin sheet, the sand darker for the water in it
        if s.sheet < 0.02 && s.foam < 0.02 && s.wet < 0.02 {
            discard;
        }
        // (a sheet of water a finger deep: the sand through it, darker and bluer, the sky in it at a low look)
        let sand = textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb;
        let wet_sand = sand * mix(1.0, 0.72, s.wet);
        let v = -normalize(in.at);
        let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(v.y, 0.0, 1.0), 5.0);
        let through = wet_sand * vec3<f32>(0.66, 0.8, 0.86);
        let sheen = 0.9 + 0.2 * noise((in.u + water.sea.xy) * vec2<f32>(2.2, 2.6) + here.toward * water.sea.w * 0.8);
        color = mix(wet_sand, mix(through, sky_light() * mix(0.3, 1.0, water.more.z), clamp(fresnel * 1.4 * sheen, 0.0, 0.85)), s.sheet);
    } else {
        // the surface tipped by the waves, from the heights round it
        let e = 0.1;
        let hx = surface_at(in.u + vec2<f32>(e, 0.0), here).h;
        let hz = surface_at(in.u + vec2<f32>(0.0, e), here).h;
        n = normalize(vec3<f32>(-(hx - s.h) / e, 1.0, -(hz - s.h) / e));
        // (fading to the game's own water as the waves fade out toward the map's edge)
        let centre = water.map.w * 0.5;
        let far = 1.0 - smoothstep(centre * 0.72, centre * 0.95, length(in.u - vec2<f32>(centre)));
        color = mix(base, water_light(base, n, in.at), far);
        // (a crest's thin water lets the light through, greener)
        color += vec3<f32>(0.01, 0.05, 0.04) * clamp(s.h * 3.0, 0.0, 1.0) * clamp(water.more.z, 0.0, 1.0);
    }
    // foam, texel by texel, as it lies on the water there
    let texel = floor((in.u + water.sea.xy) * 16.0);
    let middle = (texel + 0.5) / 16.0 - water.sea.xy;
    // (and how far the waves stretch the water here as it is seen: on a wave's face, texels would stand in bars)
    let v = -normalize(in.at);
    let stretch = max(abs(dot(v, n)) / max(n.y * abs(v.y), 0.001), drawn_out);
    let fine = (1.0 - smoothstep(0.045, 0.11, footprint)) * (1.0 - smoothstep(1.3, 2.2, stretch));
    let amount = select(s.foam, surface_at(middle, here).foam, fine > 0.0);
    let foam = foam_texel(texel, amount);
    let cover = foam_cover(in.u + water.sea.xy, s.foam, footprint) * (1.0 - fine);
    if foam > 0.0 || cover > 0.0 {
        // (lit as the water under it faces the sun)
        let shade = 0.8 + 0.3 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0)) + 0.2;
        let white = foam_light(base) * clamp(shade, 0.6, 1.1);
        // (the texels fading out as the cover fades in, never darkened)
        color = mix(select(color, mix(color, white * foam, fine), foam > 0.0), white * 0.94, cover);
    }
    return vec4<f32>(color, 1.0);
}
