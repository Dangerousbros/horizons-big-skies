// Heat shimmer: over hot ground at midday the far view ripples, most where the line of sight runs long and low
// through the hot air near the ground. Drawn as the world's picture read back a little out of place.
struct Stage {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex fn vs_main(@builtin(vertex_index) i: u32) -> Stage {
    let corner = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: Stage;
    out.position = vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(corner.x, 1.0 - corner.y);
    return out;
}

// How much hot air the view crosses to what is seen at `uv`, 0 to 1.
fn hot_air(uv: vec2<f32>) -> f32 {
    let seen = seen_at(uv);
    let away = length(seen);
    let dir = seen / max(away, 0.001);
    // the hot layer is a few blocks deep: a level view stays in it, a steep one leaves it soon
    let path = min(away, 5.0 / max(abs(dir.y), 0.02));
    return smoothstep(9.0, 64.0, path);
}

@fragment fn fs_main(in: Stage) -> @location(0) vec4<f32> {
    let seconds = g.anchor.w;
    let here = hot_air(in.uv);
    // ripples that rise
    let a = sin(in.uv.y * 260.0 + seconds * 3.4 + 2.0 * sin(in.uv.x * 41.0 + seconds * 1.1));
    let b = sin(in.uv.y * 173.0 + seconds * 2.3 + in.uv.x * 67.0);
    let ripple = vec2<f32>(a + 0.5 * b, 0.6 * b) * 0.003 * g.right.w * here;
    var uv = clamp(in.uv + ripple, vec2<f32>(0.0), vec2<f32>(1.0));
    // (never something near pulled over something far)
    if hot_air(uv) < here * 0.5 {
        uv = in.uv;
    }
    return textureSampleLevel(scene, scene_sampler, uv, 0.0);
}
