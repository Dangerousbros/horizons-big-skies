// Put before each of the wilds' shaders: what every pass is given of the frame. (data/common.wgsl)
//
// The picture's `uv` here is the WGSL's: x to the right, y down from the top, as render.rs had it. On 26.4 a
// texture is read at (x, 1 - y) and the clip space's y is up (vanilla's screentriangle.vsh), so `tex_uv` and
// `project`/`seen_at` turn between them; the depth is reverse Z (1 near, 0 the sky) as on Horizon, its NDC z in
// 0 to 1 or -1 to 1 as RENDERPEARL_DEPTH_IS_ZERO_TO_ONE says.
layout(std140) uniform WildsGlobals {
    // camera-relative world to clip space (the world's own), and back
    mat4 view_proj;
    mat4 inv_view_proj;
    // xyz: the undergrowth's anchor from the camera; w: seconds
    vec4 anchor;
    // xy: the way the wind blows (x, z); z: how hard, 0 to 1; w: the gust of the moment
    vec4 wind;
    // xyz: the player's feet from the camera; w: how far the undergrowth reaches, in blocks
    vec4 player;
    // xy: the picture's size; zw: the depth's
    vec4 screen;
    // xyz: the camera's right-hand side in the world; w: how strongly the air shimmers
    vec4 right;
    // xyz: the camera's up; w: how far the gusts have travelled downwind, blocks (wind.rs `TRAVEL_WRAP`)
    vec4 up;
    // xyz: the way to the sun (a unit vector); w: daylight, 0 at night to 1 by day
    vec4 sun;
    // x: how many plants there are; y: 1 with the wind in plants on, else 0; zw: the undergrowth's anchor block's
    // x and z in the world, modulo 1024 (wind.rs `PLACE_WRAP`)
    vec4 extra;
    // xyz: the eye from the camera (the game's view bobbing moves it off the camera as the player walks); w: the
    // game's render distance in blocks while Distant Horizons draws past it, else 0 (dh_fade)
    vec4 eye;
} g;
// the world's picture as it was before the wilds drew (a copy), and its depth, reversed: 1 near, 0 the sky
uniform sampler2D SceneSampler;
uniform sampler2D SceneDepthSampler;

// The texture coordinate of the picture's `uv`.
vec2 tex_uv(vec2 uv) {
    return vec2(uv.x, 1.0 - uv.y);
}
// A depth as read from the depth texture, as the clip space's z over w, and back.
float ndc_z(float depth) {
#ifdef RENDERPEARL_DEPTH_IS_ZERO_TO_ONE
    return depth;
#else
    return depth * 2.0 - 1.0;
#endif
}
float depth_of_ndc(float z) {
#ifdef RENDERPEARL_DEPTH_IS_ZERO_TO_ONE
    return z;
#else
    return z * 0.5 + 0.5;
#endif
}

// The world's depth under the picture's `uv`.
float depth_at(vec2 uv) {
    ivec2 at_ = ivec2(tex_uv(clamp(uv, vec2(0.0), vec2(0.9999))) * g.screen.zw);
    at_ = clamp(at_, ivec2(0), ivec2(g.screen.zw) - 1);
    return texelFetch(SceneDepthSampler, at_, 0).r;
}
// What the world shows under the picture's `uv`, from the camera (very far for the sky).
vec3 seen_at(vec2 uv) {
    vec4 at_ = g.inv_view_proj * vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, ndc_z(max(depth_at(uv), 0.000001)), 1.0);
    return at_.xyz / at_.w;
}
// How far the water's look has given way at `p` (from the camera) to the picture as the game and Distant Horizons drew
// it, so the near water meets DH's far water at the same colour (James, RC3): 0 without DH; over the last stretch of
// the game's render distance (g.eye.w, blocks: a quarter of it, 48 blocks at least), to 1 a block and a half of
// chunks short of it, before its outermost chunks' stepped edge.
float dh_fade(vec3 p) {
    float r = g.eye.w;
    if (r <= 0.0) {
        return 0.0;
    }
    float end = r - 24.0;
    return smoothstep(end - max(48.0, 0.25 * r), end, length(p.xz));
}
// Where a point from the camera lands on the picture: xy its uv, z its depth, w its clip w (behind the camera
// when not positive).
vec4 project(vec3 p) {
    vec4 clip = g.view_proj * vec4(p, 1.0);
    float w = max(clip.w, 0.0001);
    return vec4(clip.x / w * 0.5 + 0.5, 0.5 - clip.y / w * 0.5, depth_of_ndc(clip.z / w), clip.w);
}

// ---- the wind's gusts (wind.rs, the same field there): patches of stronger air, longer across the wind than along
// it, travelling downwind at about the wind's speed

float wind_hash(int x, int y) {
    uint h = (uint(x) * 0x8DA6B343u) ^ (uint(y) * 0xD8163841u) ^ 0x2C1B3C6Du;
    h ^= h >> 13u;
    h = h * 0x5bd1e995u;
    h ^= h >> 15u;
    return float(h & 0xFFFFu) / 65535.0;
}
// (WGSL's `((i % period) + period) % period`, the same for negative i: GLSL's % on a negative int is undefined)
int wind_wrap(int i, int period) {
    return i - period * int(floor(float(i) / float(period)));
}
float wind_noise(vec2 p, int period) {
    vec2 f = floor(p);
    vec2 t = p - f;
    vec2 s = t * t * (3.0 - 2.0 * t);
    ivec2 i = ivec2(f);
    int x0 = wind_wrap(i.x, period);
    int x1 = wind_wrap(i.x + 1, period);
    float a = mix(wind_hash(x0, i.y), wind_hash(x1, i.y), s.x);
    float b = mix(wind_hash(x0, i.y + 1), wind_hash(x1, i.y + 1), s.x);
    return mix(a, b, s.y);
}
// The gust at `p` (the world's x z modulo 1024), 0 a lull to 1 the heart of a gust.
float gust_field(vec2 p, vec2 dir, float travel, float seconds) {
    float along_ = dot(p, dir) - travel;
    float across = -p.x * dir.y + p.y * dir.x;
    float a = wind_noise(vec2(along_ / 11.0, across / 17.0 + seconds * 0.12), 720);
    float b = wind_noise(vec2(along_ / 4.5 + 37.0, across / 6.0 - seconds * 0.13), 1760);
    return smoothstep(0.34, 0.76, 0.68 * a + 0.32 * b);
}
