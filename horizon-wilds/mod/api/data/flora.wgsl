// The undergrowth: each plant two crossed planes of a vanilla texture, as its block is drawn, bending in the wind
// and away from the player's feet.
//
// A plant has no light of its own to go by (the game's lightmap and a shader pack's shadows are not the mod's to
// read), so it takes its light from the ground it stands on: the picture's colour there, divided by what that
// ground looks like in plain light, is the light falling on it, whatever made it (the sun, a torch, a pack's
// shadows and grading, the fog). A grass tuft on grass comes out exactly the colour of its ground. That light is
// read once a frame for each plant, steadily (light.wgsl), and comes in here as `light`: nothing a plant does as it
// sways changes its colour, and nor does anything swaying over its ground.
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
    // rgb: the light on its ground (light.wgsl); w: above 0 once read
    @location(4) light: vec4<f32>,
}
struct Stage {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) layer: u32,
    @location(2) @interpolate(flat) color: vec3<f32>,
    // the texture's mip level, from the plant's size on the picture as it stands (not as it bends: a bend that
    // changed the level would change its colour)
    @location(3) @interpolate(flat) lod: f32,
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

    let world = foot - g.anchor.xyz;
    let seconds = g.anchor.w;
    let top = v * v * plant.tint.a;
    // (a gust's sheen: grass bent hard shows its paler side)
    var sheen = 1.0;
    if g.extra.y > 0.5 {
        // the wind in plants (wind.rs): leaning downwind as hard as it blows, the gusts crossing the field as they
        // travel (each plant leaning further as one reaches it, and settling after), swaying about its lean, and a
        // flutter that quickens with the wind; in still air, only a faint sway of each plant's own
        let dir = g.wind.xy;
        let strength = g.wind.z;
        let place = g.extra.zw + plant.at.xz;
        let gust = gust_field(place, dir, g.up.w, seconds);
        let n = plant.more.z;
        let mean = 0.42 * pow(strength, 1.1) * (0.8 + 0.4 * g.wind.w);
        let lean = mean * (0.65 + 0.7 * gust) + 0.07 * strength * gust;
        let rate = 1.1 + 1.6 * strength;
        let sway = (0.02 + 0.07 * strength) * (0.6 + 0.6 * gust) * sin(seconds * rate * 6.2832 * (0.85 + 0.3 * n) + n * 40.0 - dot(place, dir) * 0.35);
        let quick = 4.5 + 9.0 * strength;
        let flutter = (0.006 + 0.05 * strength * (0.4 + 0.8 * gust)) * sin(seconds * quick * (0.8 + 0.4 * n) + n * 97.0);
        let across = vec2<f32>(-dir.y, dir.x) * (0.4 * flutter + 0.25 * sway * strength * sin(seconds * 0.9 + n * 13.0));
        let still = 1.0 - smoothstep(0.0, 0.3, strength);
        let idle = vec2<f32>(sin(seconds * 0.73 + n * 21.0), cos(seconds * 0.57 + n * 34.0)) * 0.03 * still;
        var bend = dir * (lean + sway + flutter) + across + idle;
        // (a plant is two rows of corners, its foot and its top, so it can only lean, not curve: never further than
        // a storm's grass goes, and lower as it leans, so it keeps its length rather than stretching)
        let reach = length(bend);
        bend *= min(reach, 0.62) / max(reach, 0.0001);
        let over = min(reach, 0.62);
        let curve = pow(v, 1.6) * plant.tint.a;
        p += vec3<f32>(bend.x, -0.5 * over * over * v, bend.y) * curve * plant.at.w;
        sheen = 1.0 + 0.07 * gust * smoothstep(0.3, 0.75, strength) * v;
    } else {
        // the wind: a steady lean, gusts that travel across the field as waves, and a quick flutter
        let wind = vec3<f32>(g.wind.x, 0.0, g.wind.y);
        let along = dot(world.xz, g.wind.xy);
        let wave = sin(along * 0.42 - seconds * (1.2 + 2.6 * g.wind.z) + plant.more.z * 2.0)
            + 0.5 * sin(along * 0.17 - seconds * 0.9 + world.x * 0.13);
        let flutter = sin(seconds * 5.3 + plant.more.z * 40.0) * 0.25;
        let lean = (0.05 + 0.3 * g.wind.z * g.wind.w) + (0.035 + 0.11 * g.wind.z) * (wave + flutter);
        p += wind * lean * top * plant.at.w;
    }
    // brushed aside by the player
    let apart = foot - g.player.xyz;
    let gap = length(apart.xz);
    if gap < 1.3 && abs(apart.y) < 1.6 {
        let aside = normalize(apart.xz + vec2<f32>(0.0001, 0.0));
        p += vec3<f32>(aside.x, -0.25, aside.y) * (1.0 - gap / 1.3) * 0.4 * top;
    }

    let lit = select(vec3<f32>(1.0), plant.light.rgb, plant.light.w > 0.0);
    let base = project(foot);
    let crown = project(foot + vec3<f32>(0.0, plant.at.w, 0.0));
    let tall = length((crown.xy - base.xy) * g.screen.xy);
    let texels = f32(textureDimensions(sprites).y);
    let lod = select(0.0, max(log2(texels / max(tall, 0.5)), 0.0), base.w > 0.0 && crown.w > 0.0);

    var out: Stage;
    out.position = g.view_proj * vec4<f32>(p, 1.0);
    // (one in two mirrored, so a field isn't one tuft over and over)
    out.uv = vec2<f32>(select(u, 1.0 - u, plant.more.z > 0.5), 1.0 - v);
    out.layer = u32(plant.more.x);
    out.color = plant.tint.rgb * lit * sheen;
    out.lod = lod;
    return out;
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    let texel = textureSampleLevel(sprites, sprite_sampler, in.uv, in.layer, in.lod);
    if texel.a < 0.5 {
        discard;
    }
    // behind the world (reversed depth: smaller is farther), with a little room for a plant standing on its ground
    if in.position.z < depth_at(in.position.xy / g.screen.xy) * 0.994 {
        discard;
    }
    return vec4<f32>(texel.rgb * in.color, 1.0);
}
