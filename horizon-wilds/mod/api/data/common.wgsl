// Put before each of the wilds' shaders: what every pass is given of the frame.
struct Globals {
    // camera-relative world to clip space (the world's own, without TAA's jitter), and back
    view_proj: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    // xyz: the undergrowth's anchor from the camera; w: seconds
    anchor: vec4<f32>,
    // xy: the way the wind blows (x, z); z: how hard, 0 to 1; w: the gust of the moment
    wind: vec4<f32>,
    // xyz: the player's feet from the camera; w: how far the undergrowth reaches, in blocks
    player: vec4<f32>,
    // xy: the picture's size; zw: the depth's (smaller when the world draws at a lower resolution)
    screen: vec4<f32>,
    // xyz: the camera's right-hand side in the world; w: how strongly the air shimmers
    right: vec4<f32>,
    // xyz: the camera's up; w: how far the gusts have travelled downwind, blocks (wind.rs `TRAVEL_WRAP`)
    up: vec4<f32>,
    // xyz: the way to the sun (a unit vector); w: daylight, 0 at night to 1 by day
    sun: vec4<f32>,
    // x: how many plants there are; y: 1 with the wind in plants on (wind.rs), else 0; zw: the undergrowth's anchor
    // block's x and z in the world, modulo 1024 (wind.rs `PLACE_WRAP`)
    extra: vec4<f32>,
    // xyz: the eye from the camera (the game's view bobbing moves it off the camera as the player walks, by up to a
    // tenth of a block); w: unused
    eye: vec4<f32>,
}
@group(0) @binding(0) var<uniform> g: Globals;
// the world's picture as it was before the wilds drew (a copy), and its depth, reversed: 1 near, 0 the sky
@group(0) @binding(1) var scene: texture_2d<f32>;
@group(0) @binding(2) var scene_sampler: sampler;
@group(0) @binding(3) var scene_depth: texture_depth_2d;

// The world's depth under the picture's `uv`.
fn depth_at(uv: vec2<f32>) -> f32 {
    let at = vec2<i32>(clamp(uv, vec2<f32>(0.0), vec2<f32>(0.9999)) * g.screen.zw);
    return textureLoad(scene_depth, at, 0);
}
// What the world shows under the picture's `uv`, from the camera (very far for the sky).
fn seen_at(uv: vec2<f32>) -> vec3<f32> {
    let at = g.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, max(depth_at(uv), 0.000001), 1.0);
    return at.xyz / at.w;
}
// Where a point from the camera lands on the picture: xy its uv, z its depth, w its clip w (behind the camera
// when not positive).
fn project(p: vec3<f32>) -> vec4<f32> {
    let clip = g.view_proj * vec4<f32>(p, 1.0);
    let w = max(clip.w, 0.0001);
    return vec4<f32>(clip.x / w * 0.5 + 0.5, 0.5 - clip.y / w * 0.5, clip.z / w, clip.w);
}

// ---- the wind's gusts (wind.rs, the same field there): patches of stronger air, longer across the wind than along
// it, travelling downwind at about the wind's speed

fn wind_hash(x: i32, y: i32) -> f32 {
    var h = (bitcast<u32>(x) * 0x8DA6B343u) ^ (bitcast<u32>(y) * 0xD8163841u) ^ 0x2C1B3C6Du;
    h ^= h >> 13u;
    h = h * 0x5bd1e995u;
    h ^= h >> 15u;
    return f32(h & 0xFFFFu) / 65535.0;
}
fn wind_noise(p: vec2<f32>, period: i32) -> f32 {
    let f = floor(p);
    let t = p - f;
    let s = t * t * (3.0 - 2.0 * t);
    let i = vec2<i32>(f);
    let x0 = ((i.x % period) + period) % period;
    let x1 = (((i.x + 1) % period) + period) % period;
    let a = mix(wind_hash(x0, i.y), wind_hash(x1, i.y), s.x);
    let b = mix(wind_hash(x0, i.y + 1), wind_hash(x1, i.y + 1), s.x);
    return mix(a, b, s.y);
}
// The gust at `p` (the world's x z modulo 1024), 0 a lull to 1 the heart of a gust.
fn gust_field(p: vec2<f32>, dir: vec2<f32>, travel: f32, seconds: f32) -> f32 {
    let along = dot(p, dir) - travel;
    let across = -p.x * dir.y + p.y * dir.x;
    let a = wind_noise(vec2<f32>(along / 11.0, across / 17.0 + seconds * 0.12), 720);
    let b = wind_noise(vec2<f32>(along / 4.5 + 37.0, across / 6.0 - seconds * 0.13), 1760);
    return smoothstep(0.34, 0.76, 0.68 * a + 0.32 * b);
}
