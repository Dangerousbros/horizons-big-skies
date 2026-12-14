// The motes: every one a small picture facing the camera, but foam, which lies flat on the water, stretched along
// the way it drifts. How each is lit (`more.y`, motes.rs's `light`):
//   0  by the picture behind it, so it shines in a sunbeam and vanishes in the dark (pollen, dust, a butterfly);
//   1  its own light, added to the picture (a firefly, a glint);
//   2  vapour, by the sun and the sky: bright on its side toward the sun, silvered when it stands against the sun,
//      soft and dim at night (steam, spray);
//   3  foam: white in the light falling on the water (the dark water behind it says too little of that light);
//   4  a falling leaf (wind.rs): by the day's light, shaded where the picture behind it is dark.
@group(0) @binding(4) var sheet: texture_2d<f32>;
@group(0) @binding(5) var sheet_sharp: sampler;

// the sheet's cells (sprites.rs), and the first soft one past the glow
const CELLS: f32 = 28.0;
const SOFT_FROM: f32 = 7.0;
// the leaves' cells (sharp pixel art, the game's own leaf sprites once read)
const LEAF_FROM: f32 = 12.0;

struct Mote {
    // xyz: where it is from the camera; w: its width in blocks
    @location(0) at: vec4<f32>,
    @location(1) color: vec4<f32>,
    // x: its cell of the sheet; y: how it is lit (above); z: its turn about the view, radians (lying flat, the way
    // it points: radians from east toward south); w: 0 facing the camera, above 0 lying flat, that many times longer
    // than wide, below 0 facing the camera and as wide across as its negative (a leaf turning edge on)
    @location(2) more: vec4<f32>,
}
struct Stage {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) more: vec3<f32>,
    // how far it is from the camera
    @location(3) away: f32,
    // where it is from the camera, and (facing the camera) which way its corner is: the vapour's shape
    @location(4) at: vec3<f32>,
    @location(5) corner: vec2<f32>,
    // (vapour in a cave) the light about it, gathered once for the whole of it (`caught`)
    @location(6) @interpolate(flat) caught: vec3<f32>,
}

// The light round a wisp of vapour in a cave (James 1.0, the vents' steam catching the copper bulbs' light): the
// picture about it, out to a little past its edge, its brightest the most; once for the whole wisp, so it takes the
// light's colour and never the pattern of what lies behind it.
fn caught_light(at: vec3<f32>, size: f32) -> vec3<f32> {
    let clip = g.view_proj * vec4<f32>(at, 1.0);
    if clip.w <= 0.05 {
        return vec3<f32>(0.0);
    }
    let ndc = clip.xy / clip.w;
    let middle = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let reach = clamp(1.2 * size / clip.w, 0.01, 0.2);
    var gathered = vec3<f32>(0.0);
    var weight = 0.001;
    for (var k = 0; k < 16; k++) {
        let a = f32(k) * 2.39996;
        let r = reach * sqrt((f32(k) + 0.5) / 16.0);
        let uv = clamp(middle + vec2<f32>(cos(a), sin(a) * g.screen.x / g.screen.y) * r, vec2<f32>(0.0), vec2<f32>(1.0));
        let near = textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb;
        let l = dot(near, vec3<f32>(0.3, 0.6, 0.1));
        gathered += near * l;
        weight += l;
    }
    // (the brightest-weighted colour, as bright as the light round it is on the whole)
    let mean = weight / 16.0;
    return gathered / weight * min(2.0 * mean / max(dot(gathered / weight, vec3<f32>(0.3, 0.6, 0.1)), 0.001), 1.0);
}

@vertex fn vs_main(@builtin(vertex_index) index: u32, mote: Mote) -> Stage {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let corner = corners[index];
    let c = cos(mote.more.z);
    let s = sin(mote.more.z);
    // (a leaf fluttering: narrower across, before it turns)
    let narrow = select(1.0, -mote.more.w, mote.more.w < 0.0);
    let flat_at = (corner - 0.5) * mote.at.w * vec2<f32>(narrow, 1.0);
    let turned = vec2<f32>(flat_at.x * c - flat_at.y * s, flat_at.x * s + flat_at.y * c);
    var p = mote.at.xyz + g.right.xyz * turned.x + g.up.xyz * turned.y;
    if mote.more.w > 0.0 {
        // (flat on the water: long along its heading, its width across)
        let along = vec3<f32>(c, 0.0, s);
        let across = vec3<f32>(-s, 0.0, c);
        p = mote.at.xyz + along * flat_at.x * mote.more.w + across * flat_at.y;
    }
    var out: Stage;
    out.position = g.view_proj * vec4<f32>(p, 1.0);
    // (across its own cell, 0 to 1: the fragment keeps it off the cells beside it)
    out.uv = vec2<f32>(corner.x, 1.0 - corner.y);
    out.color = mote.color;
    out.more = vec3<f32>(mote.more.xy, mote.more.w);
    out.away = length(p);
    out.at = mote.at.xyz;
    out.corner = (corner - 0.5) * 2.0;
    out.caught = vec3<f32>(0.0);
    let mode = mote.more.y;
    if mode > 1.5 && mode < 2.5 && mode - floor(mode + 0.5) > 0.0 {
        out.caught = caught_light(mote.at.xyz, mote.at.w);
    }
    return out;
}

// The light of the sky and the sun on vapour at `at` (from the camera), its face's corner `corner` (-1 to 1 across
// it, as it faces the camera): it is lit like a soft ball, its side toward the sun the brighter, and seen against
// the sun the light shines through its edges.
fn vapour_light(at: vec3<f32>, corner: vec2<f32>) -> vec3<f32> {
    let day = clamp(g.sun.w, 0.0, 1.0);
    let sun = normalize(g.sun.xyz);
    let toward = -normalize(at);
    let bulge = sqrt(max(1.0 - dot(corner, corner) * 0.6, 0.0));
    let normal = normalize(g.right.xyz * corner.x * 0.8 + g.up.xyz * corner.y * 0.8 + toward * bulge);
    // (low sun: warmer)
    let low = 1.0 - smoothstep(0.0, 0.35, sun.y);
    let sun_color = mix(vec3<f32>(1.0, 0.97, 0.9), vec3<f32>(1.0, 0.72, 0.48), low);
    let sky = mix(vec3<f32>(0.1, 0.12, 0.19), vec3<f32>(0.74, 0.8, 0.9), day);
    let lit_side = clamp(dot(normal, sun) * 0.6 + 0.4, 0.0, 1.0);
    let through = pow(max(dot(normalize(at), sun), 0.0), 8.0) * (1.0 - bulge * 0.5);
    let up_face = 0.75 + 0.25 * normal.y;
    let sunlit = day * smoothstep(-0.05, 0.1, sun.y);
    return sky * up_face + sun_color * sunlit * (0.55 * lit_side + 0.9 * through);
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    let cell = in.more.x;
    let mode = in.more.y;
    // the soft cells (a glow, mist, foam, steam, a swirl) are sampled smooth, the pixel art sharp
    let soft = cell == 1.0 || (cell >= SOFT_FROM && cell < LEAF_FROM);
    // (half a texel in from the cell's edges, so a smooth sample never reaches into the next cell)
    let within = clamp(in.uv, vec2<f32>(0.5 / 16.0), vec2<f32>(1.0 - 0.5 / 16.0));
    let sheet_uv = vec2<f32>((cell + within.x) / CELLS, within.y);
    let smooth_texel = textureSampleLevel(sheet, scene_sampler, sheet_uv, 0.0);
    let sharp_texel = textureSampleLevel(sheet, sheet_sharp, sheet_uv, 0.0);
    var texel = select(sharp_texel, smooth_texel, soft);
    if cell == 0.0 {
        // (a speck: round and soft-edged, never a square however near)
        texel.a *= 1.0 - smoothstep(0.55, 1.0, length(in.corner));
    }
    let uv = in.position.xy / g.screen.xy;
    let lying = in.more.z > 0.0;
    // fading where it meets the world, rather than cut by it. What lies on the water is on the water's own
    // surface (the world's depth there): it shows in full on it and fades only where something stands in front;
    // the rest fade as they near what is behind them, the soft ones (mist, steam) softly over a block or so
    let room = length(seen_at(uv)) - in.away;
    var clear = clamp(room / select(0.12, 1.2, soft), 0.0, 1.0);
    if lying {
        clear = clamp((room + 0.25 + 0.004 * in.away) / 0.25, 0.0, 1.0);
    }
    let alpha = texel.a * in.color.a * clear;
    if alpha < 0.004 {
        discard;
    }
    let behind = textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb;
    let bright = dot(behind, vec3<f32>(0.3, 0.6, 0.1));
    // (how far in a cave what is lit as the water is: its light's fraction, motes.rs's `in_cave`; there lit by the
    // light that is there, the picture's, not the sky's)
    let cave = clamp((mode - floor(mode + 0.5)) * 2.5, 0.0, 1.0);
    var color = texel.rgb * in.color.rgb * clamp(0.12 + 1.7 * bright, 0.0, 1.1);
    if mode > 3.5 {
        // a leaf: the day's light on it (none to speak of at night), dimmed where what is behind it is in shadow
        let day = clamp(g.sun.w, 0.0, 1.0);
        let lit = mix(0.12, 0.95, day) * mix(0.55, 1.0, clamp(bright * 2.2, 0.0, 1.0));
        color = texel.rgb * in.color.rgb * lit;
    } else if mode > 2.5 {
        // foam: as white as the light on the water allows; the day's light, and the picture's for a shadow
        let day = clamp(g.sun.w, 0.0, 1.0) * (1.0 - cave);
        let ambient = mix(0.07, 0.62, day) * (1.0 - 0.7 * cave);
        color = texel.rgb * in.color.rgb * clamp(ambient + 1.5 * bright, 0.0, 1.05);
    } else if mode > 1.5 {
        // vapour, by the sun and the sky; dimmed a little where the picture is in shadow
        let shade = mix(1.0, clamp(bright * 3.0, 0.45, 1.0), 0.35);
        // (in a cave, the light round it caught in it: a copper bulb's warm glow, a torch's, `caught_light`; never
        // much darker than what is just behind it)
        let in_cave = clamp(vec3<f32>(0.02) + 1.6 * max(in.caught, vec3<f32>(0.5 * bright)), vec3<f32>(0.0), vec3<f32>(1.2));
        let lit = mix(min(vapour_light(in.at, in.corner) * shade, vec3<f32>(1.1)), in_cave, cave);
        color = texel.rgb * in.color.rgb * lit;
    } else if mode > 0.5 {
        color = texel.rgb * in.color.rgb;
    }
    // (premultiplied: what glows is added, what doesn't covers)
    let own = select(1.0, 0.0, mode > 0.5 && mode < 1.5);
    return vec4<f32>(color * alpha, alpha * own);
}
