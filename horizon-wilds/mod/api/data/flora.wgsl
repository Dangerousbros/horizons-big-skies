// The undergrowth: each plant two crossed planes of a vanilla texture, as its block is drawn, bending in the wind
// and away from the player's feet.
//
// A plant has no light of its own to go by (the game's lightmap and a shader pack's shadows are not the mod's to
// read), so it takes its light from the ground it stands on: the picture's colour there, divided by what that
// ground looks like in plain light, is the light falling on it, whatever made it (the sun, a torch, a pack's
// shadows and grading, the fog). A grass tuft on grass comes out exactly the colour of its ground.
@group(0) @binding(4) var sprites: texture_2d_array<f32>;
@group(0) @binding(5) var sprite_sampler: sampler;

struct Plant {
    // xyz: the middle of its foot from the anchor; w: its height in blocks
    @location(0) at: vec4<f32>,
    // rgb: its tint; a: how far it bends in the wind
    @location(1) tint: vec4<f32>,
    // rgb: its ground in plain light
    @location(2) ground: vec4<f32>,
    // x: its texture's layer; y: its turn about the vertical, radians; z: a number of its own, 0 to 1
    @location(3) more: vec4<f32>,
}
struct Stage {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) @interpolate(flat) color: vec3<f32>,
}

@vertex fn vs_main(@builtin(vertex_index) index: u32, plant: Plant) -> Stage {
    // two quads of two triangles
    var corners = array<u32, 6>(0u, 1u, 2u, 0u, 2u, 3u);
    let corner = corners[index % 6u];
    let u = f32(corner == 1u || corner == 2u);
    let v = f32(corner >= 2u);
    let foot = g.anchor.xyz + plant.at.xyz;
    let far = length(foot);
    // it rises out of the ground as the player nears, rather than appearing
    let grown = smoothstep(g.player.w, g.player.w * 0.78, far);
    let height = plant.at.w * grown;
    let turn = plant.more.y + f32(index / 6u) * 1.5707963;
    let across = vec3<f32>(cos(turn), 0.0, sin(turn));
    var p = foot + across * (u - 0.5) * plant.at.w * (0.55 + 0.45 * grown) + vec3<f32>(0.0, v * height, 0.0);

    // the wind: a steady lean, gusts that travel across the field as waves, and a quick flutter
    let wind = vec3<f32>(g.wind.x, 0.0, g.wind.y);
    let world = foot - g.anchor.xyz;
    let along = dot(world.xz, g.wind.xy);
    let seconds = g.anchor.w;
    let wave = sin(along * 0.42 - seconds * (1.2 + 2.6 * g.wind.z) + plant.more.z * 2.0)
        + 0.5 * sin(along * 0.17 - seconds * 0.9 + world.x * 0.13);
    let flutter = sin(seconds * 5.3 + plant.more.z * 40.0) * 0.25;
    let lean = (0.05 + 0.3 * g.wind.z * g.wind.w) + (0.035 + 0.11 * g.wind.z) * (wave + flutter);
    let top = v * v * plant.tint.a;
    p += wind * lean * top * plant.at.w;
    // brushed aside by the player
    let apart = foot - g.player.xyz;
    let gap = length(apart.xz);
    if gap < 1.3 && abs(apart.y) < 1.6 {
        let aside = normalize(apart.xz + vec2<f32>(0.0001, 0.0));
        p += vec3<f32>(aside.x, -0.25, aside.y) * (1.0 - gap / 1.3) * 0.4 * top;
    }

    // the light on its ground, read off the picture at four points round its foot (those in view and not hidden)
    var light = vec3<f32>(0.0);
    var seen = 0.0;
    var round = array<vec2<f32>, 4>(vec2<f32>(0.3, 0.1), vec2<f32>(-0.1, 0.3), vec2<f32>(-0.3, -0.1), vec2<f32>(0.1, -0.3));
    for (var i = 0; i < 4; i++) {
        let spot = project(foot + vec3<f32>(round[i].x, 0.01, round[i].y));
        let on_screen = spot.w > 0.0 && all(spot.xy > vec2<f32>(0.0)) && all(spot.xy < vec2<f32>(1.0));
        // (hidden when the world there is nearer than the ground: a trunk, a wall)
        if on_screen && depth_at(spot.xy) < spot.z * 1.03 {
            light += textureSampleLevel(scene, scene_sampler, spot.xy, 0.0).rgb;
            seen += 1.0;
        }
    }
    let ground = max(plant.ground.rgb, vec3<f32>(0.04));
    // (none of its ground in view: the picture straight behind it is the best guess)
    var lit = vec3<f32>(1.0);
    if seen > 0.0 {
        lit = clamp(light / seen / ground, vec3<f32>(0.0), vec3<f32>(3.0));
    } else {
        let here = project(foot + vec3<f32>(0.0, 0.3 * plant.at.w, 0.0));
        let behind = textureSampleLevel(scene, scene_sampler, clamp(here.xy, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
        lit = vec3<f32>(clamp(dot(behind, vec3<f32>(0.3, 0.6, 0.1)) / max(dot(ground, vec3<f32>(0.3, 0.6, 0.1)), 0.04), 0.0, 2.0));
    }

    var out: Stage;
    out.position = g.view_proj * vec4<f32>(p, 1.0);
    // (one in two mirrored, so a field isn't one tuft over and over)
    out.uv = vec2<f32>(select(u, 1.0 - u, plant.more.z > 0.5), 1.0 - v);
    out.layer = u32(plant.more.x);
    out.color = plant.tint.rgb * lit;
    return out;
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    let texel = textureSample(sprites, sprite_sampler, in.uv, in.layer);
    if texel.a < 0.5 {
        discard;
    }
    // behind the world (reversed depth: smaller is farther), with a little room for a plant standing on its ground
    if in.position.z < depth_at(in.position.xy / g.screen.xy) * 0.994 {
        discard;
    }
    return vec4<f32>(texel.rgb * in.color, 1.0);
}
