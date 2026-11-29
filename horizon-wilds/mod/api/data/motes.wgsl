// The motes: every one a small picture facing the camera, but foam, which lies flat on the water, stretched along
// the way it drifts. Those that give no light of their own (pollen, dust, a butterfly, foam) are lit by the picture
// behind them, so they shine in a sunbeam and vanish in the dark; those that do (a firefly, a glint) are added to it.
@group(0) @binding(4) var sheet: texture_2d<f32>;
@group(0) @binding(5) var sheet_sharp: sampler;

struct Mote {
    // xyz: where it is from the camera; w: its width in blocks
    @location(0) at: vec4<f32>,
    @location(1) color: vec4<f32>,
    // x: its cell of the sheet; y: 0 lit by the scene, 1 its own light; z: its turn about the view, radians (lying
    // flat, the way it points: radians from east toward south); w: 0 facing the camera, above 0 lying flat, that
    // many times longer than wide
    @location(2) more: vec4<f32>,
}
struct Stage {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) @interpolate(flat) more: vec3<f32>,
    // how far it is from the camera
    @location(3) away: f32,
}

@vertex fn vs_main(@builtin(vertex_index) index: u32, mote: Mote) -> Stage {
    var corners = array<vec2<f32>, 6>(
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
        vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
    let corner = corners[index];
    let c = cos(mote.more.z);
    let s = sin(mote.more.z);
    let flat_at = (corner - 0.5) * mote.at.w;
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
    return out;
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    // the soft cells (a glow, mist) are sampled smooth, the pixel art sharp
    let soft = in.more.x == 1.0 || in.more.x == 7.0;
    // (half a texel in from the cell's edges, so a smooth sample never reaches into the next cell)
    let within = clamp(in.uv, vec2<f32>(0.5 / 16.0), vec2<f32>(1.0 - 0.5 / 16.0));
    let sheet_uv = vec2<f32>((in.more.x + within.x) / 8.0, within.y);
    let smooth_texel = textureSampleLevel(sheet, scene_sampler, sheet_uv, 0.0);
    let sharp_texel = textureSampleLevel(sheet, sheet_sharp, sheet_uv, 0.0);
    let texel = select(sharp_texel, smooth_texel, soft);
    let uv = in.position.xy / g.screen.xy;
    // fading where it meets the world, rather than cut by it (foam lies on the water's surface: a little of it
    // behind what is there is let be)
    let lying = in.more.z > 0.0;
    let clear = clamp((length(seen_at(uv)) - in.away + select(0.0, 0.3, lying)) / select(0.12, 1.2, soft), 0.0, 1.0);
    let alpha = texel.a * in.color.a * clear;
    if alpha < 0.004 {
        discard;
    }
    let behind = textureSampleLevel(scene, scene_sampler, uv, 0.0).rgb;
    let bright = dot(behind, vec3<f32>(0.3, 0.6, 0.1));
    // (foam is whiter than the water it lies on, as lit as it is)
    let lift = select(vec2<f32>(0.12, 1.7), vec2<f32>(0.25, 2.2), lying);
    let lit = texel.rgb * in.color.rgb * clamp(lift.x + lift.y * bright, 0.0, select(1.1, 1.15, lying));
    let own = texel.rgb * in.color.rgb;
    let color = mix(lit, own, in.more.y);
    // (premultiplied: what glows is added, what doesn't covers)
    return vec4<f32>(color * alpha, alpha * (1.0 - in.more.y));
}
