// Sunrays, first step, at half size: how much bright sky each spot of the picture shows, and how much of it the world
// covers, each averaged over the 4 x 4 pixels round it. The rays then sample these areas, not single pixels: through
// leaves a pixel flips between sky and leaf as the view moves by a pixel, and rays summed from single pixels sparkle.

override sunrays: f32 = 0.7;

// How much light a pixel gives the rays (x: bright sky only), and whether the world is in the way there (y: 1).
fn a_ray_source(uv: vec2<f32>) -> vec2<f32> {
    if (depth_at(uv) > 0.0) {
        return vec2<f32>(0.0, 1.0);
    }
    let c = textureSampleLevel(previous, linear_sampler, uv, 0.0).rgb;
    return vec2<f32>(smoothstep(0.6, 1.0, a_luma(c)), 0.0);
}

fn post(input: PostInput) -> vec4<f32> {
    if (sunrays <= 0.0 || frame.dimension != 0 || frame.sun_direction.y <= 0.0 || frame.eye_in != 0u) {
        return vec4<f32>(0.0, 1.0, 0.0, 1.0);
    }
    let texel = 1.0 / frame.resolution;
    var s = vec2<f32>(0.0);
    for (var i = 0; i < 4; i += 1) {
        for (var j = 0; j < 4; j += 1) {
            s += a_ray_source(input.uv + (vec2<f32>(f32(i), f32(j)) - 1.5) * texel);
        }
    }
    return vec4<f32>(s / 16.0, 0.0, 1.0);
}
