// The still water moving (after sea.wgsl): a grid of half-block cells over the map's still water (water.rs), each
// corner raised and moved by the waves (sea.wgsl's `surface_at`), the movement flattening out over a wide band
// toward the map's edge, where look.wgsl's flat water takes over, shaded the same.

struct Stage {
    @builtin(position) position: vec4<f32>,
    // where it is from the camera, and where it would be on still water
    @location(0) at: vec3<f32>,
    @location(1) flat_at: vec3<f32>,
    // columns from the map's corner (where on the water it is, however the waves move it)
    @location(2) u: vec2<f32>,
    // 1 where there is water (or swash) to draw
    @location(3) shown: f32,
    // the picture's sky over the model's (`sky_gain`)
    @location(4) @interpolate(flat) gain: vec3<f32>,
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
    // (a cell is drawn whole or not at all: sea.wgsl's `cell_drawn`)
    if !cell_drawn(low) {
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
        let s = surface_at(u, here, 0.0);
        // (held flat right round a camera close over the water, so the surface stays where the game has it; and
        // flattening out toward the map's edge)
        let near = smoothstep(0.6, 5.0, length(flat_at.xz)) + smoothstep(2.0, 4.0, -level);
        // (and held flat where the cells stop, by a fall's foot or a step in the water: look.wgsl draws the water
        // past them flat, so the edge must meet it there, not draw back from it and leave the game's water between)
        var edge = false;
        var round = array<vec2<f32>, 4>(vec2<f32>(0.0, 0.0), vec2<f32>(0.5, 0.0), vec2<f32>(0.0, 0.5), vec2<f32>(0.5, 0.5));
        for (var c = 0; c < 4; c++) {
            edge = edge || !cell_drawn(u - round[c]);
        }
        let calm = select(min(near, 1.0) * moving_at(u), 0.0, edge);
        at += vec3<f32>(s.push.x, s.h, s.push.y) * calm;
    }
    out.at = at;
    out.flat_at = flat_at;
    out.gain = sky_gain_of_picture();
    out.position = g.view_proj * vec4<f32>(at, 1.0);
    return out;
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    sky_gain_now = in.gain;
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
    let s = surface_at(in.u, here, footprint);
    // what the world has at this pixel: the game's water itself (drawn over, whatever the waves do), or something in
    // front of the waves (left be), or behind them
    let seen = seen_at(uv);
    let seen_u = seen.xz - water.map.xy;
    var on_water = false;
    if inside_map(seen_u) {
        let a = load_a(vec2<i32>(floor(seen_u)));
        let kind = load_b(vec2<i32>(floor(seen_u))).w;
        // (up to a block's top: the game raises a corner of its water there where water stands over a neighbour; not so
        // high as a lily pad lying on it)
        let over = seen.y - (a.x - water.map.z);
        on_water = abs(kind - STILL) < 0.5 && over > -0.08 && over < 0.117;
    }
    // (over the land: the swash; but where the game's water is what shows, water: a wave's trough by a block standing
    // in the sea is seen past the block's foot, under its face, through the game's water, which would show there in
    // a wedge of its own blue, or as wet sand)
    let land = here.s <= 0.0 && !on_water;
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
    var base_uv = uv;
    if flat_seen.w > 0.0 && all(flat_seen.xy > vec2<f32>(0.0)) && all(flat_seen.xy < vec2<f32>(1.0))
        && abs(depth_at(flat_seen.xy) - flat_seen.z) < 0.0005 + 0.02 * flat_seen.z {
        base = textureSampleLevel(scene, scene_sampler, flat_seen.xy, 0.0).rgb;
        base_uv = flat_seen.xy;
    }
    // (in a cave, the water lit by the light there, not the sky's)
    cave_now = cave_at(in.u);
    cave_seen_now = base;
    cave_at_now = in.at;
    cave_light_now = luma(base) * 1.2;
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
        let v = -from_eye(in.at);
        let fresnel = 0.02 + 0.98 * pow(1.0 - clamp(v.y, 0.0, 1.0), 5.0);
        let through = wet_sand * vec3<f32>(0.66, 0.8, 0.86);
        let sheen = 0.9 + 0.2 * noise((in.u + water.sea.xy) * vec2<f32>(2.2, 2.6) + here.toward * water.sea.w * 0.8);
        color = mix(wet_sand, mix(through, sky_light() * mix(0.3, 1.0, water.more.z), clamp(fresnel * 1.4 * sheen, 0.0, 0.85)), s.sheet);
    } else {
        // the surface tipped by the waves, from the heights round it (as the water past the moving surface is: the
        // same light either side of where it stops)
        let tipped = still_normal(in.u, here, s, footprint);
        n = tipped.xyz;
        if look_on() {
            var body: Body;
            let c = smooth_c(in.u);
            body.tint = c.rgb;
            body.bed = c.w;
            body.depth = max(here.depth + s.h, 0.05);
            body.white = 0.0;
            body.paw = tipped.w;
            body.glint = 1.0;
            body = far_blend(in.flat_at, in.u, body);
            color = shade_water(in.at, n, uv, base_uv, body, footprint) * grain_at(in.flat_at, base_uv, footprint);
        } else {
            color = water_light(base, n, in.at);
        }
        // (a crest's thin water lets the light through, greener)
        color += vec3<f32>(0.01, 0.05, 0.04) * clamp(s.h * 3.0, 0.0, 1.0) * clamp(water.more.z, 0.0, 1.0);
        // (spray off a storm's crests)
        color = mix(color, foam_light(base), clamp(s.spray, 0.0, 1.0) * 0.4);
    }
    // foam, texel by texel, as it lies on the water there
    let texel = floor((in.u + water.sea.xy) * 16.0);
    let middle = (texel + 0.5) / 16.0 - water.sea.xy;
    // (and how far the waves stretch the water here as it is seen: on a wave's face, texels would stand in bars)
    let v = -from_eye(in.at);
    let stretch = max(abs(dot(v, n)) / max(n.y * abs(v.y), 0.001), drawn_out);
    let fine = (1.0 - smoothstep(0.045, 0.11, footprint)) * (1.0 - smoothstep(1.3, 2.2, stretch));
    // (only where there is foam to place: `select` would work the surface out again everywhere)
    var amount = s.foam;
    if fine > 0.0 && s.foam > 0.0 {
        amount = surface_at(middle, here, footprint).foam;
    }
    let texel_foam = foam_texel_sea(texel, amount);
    let foam = texel_foam.x;
    let cover = foam_cover(in.u + water.sea.xy, s.foam, footprint) * (1.0 - fine) * (1.0 - 0.5 * smoothstep(0.3, 3.0, footprint));
    if foam > 0.0 || cover > 0.0 {
        // (lit as the water under it faces the sun)
        let shade = 0.8 + 0.3 * (max(dot(n, normalize(g.sun.xyz)), 0.0) - max(g.sun.y, 0.0)) * (1.0 - cave_now) + 0.2;
        let white = foam_light(base) * clamp(shade, 0.6, 1.1);
        // (on the sand the swash leaves only a thin lace of it, broken and see-through, where its water still runs:
        // never solid white texels lying on the beach)
        var lay = 1.0;
        if land {
            let lace = smoothstep(0.35, 0.8, noise((in.u + water.sea.xy) * 3.1 + vec2<f32>(7.0, 2.0)));
            lay = (0.2 + 0.4 * lace) * smoothstep(0.03, 0.4, s.sheet);
        }
        // (the texels fading out as the cover fades in, never darkened)
        color = mix(select(color, mix(color, white * foam, fine * texel_foam.y * lay), foam > 0.0), white * 0.94, cover * lay);
    }
    // (white water where a fall lands, churned: with the look)
    if look_on() && !land {
        let ch = churned(in.u + water.sea.xy, in.u, smooth_d(in.u).x, footprint);
        color = mix(color, foam_light(base) * ch.y, ch.x);
    }
    // (in a cave, its water toned as the cave's; never the land it lies over by the water, which it draws as the
    // picture has it: toned, its quads would show)
    return vec4<f32>(select(in_cave(color), color, land), 1.0);
}
