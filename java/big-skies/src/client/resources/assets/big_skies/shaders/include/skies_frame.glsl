// Big Skies' frame (skies/native/post.rs PRELUDE, the WGSL `Frame`, ported to GLSL for Minecraft 26.4): what the
// sky's passes are given. The world's depth is reversed (1 at the near plane, 0 at the far plane and for the sky).
layout(std140) uniform SkiesFrame {
    mat4 FrameView;
    mat4 FrameProjection;
    mat4 FrameInverseView;
    mat4 FrameInverseProjection;
    // xyz: where the camera is in the world
    vec4 FrameCameraPosition;
    // width, height, 1 / width, 1 / height, of the world's picture in pixels
    vec4 FrameResolution;
    // seconds since the game started, frames drawn, the time of day (0 sunrise, 0.25 noon), the partial tick
    vec4 FrameTime;
    // xyz: towards the sun; w: the sun's angle in radians
    vec4 FrameSun;
    vec4 FrameSkyColor;
    vec4 FrameFogColor;
    // near plane, far plane, render distance in blocks, vertical field of view in radians
    vec4 FrameViewParams;
    // the sixteen floats the mod sets (lib.rs push_params)
    vec4 FrameModParams[4];
    // xyz: what FrameCameraPosition leaves out of where the camera is (its f32 rounding); w: the stretch in blocks
    // over which the world's far edge (FrameViewParams.z) melts into what lies beyond
    vec4 FrameCameraRest;
};

uniform sampler2D DepthSampler;
// The mod's words (lib.rs render::set_data): four to a texel.
uniform usamplerBuffer SkiesData;

uint mod_word(uint k) {
    uvec4 t = texelFetch(SkiesData, int(k >> 2u));
    uint c = k & 3u;
    return c == 0u ? t.x : (c == 1u ? t.y : (c == 2u ? t.z : t.w));
}
uint mod_data_length() {
    return uint(textureSize(SkiesData)) * 4u;
}

// Coordinates. The ported pass keeps WGSL's: `uv` is 0,0 at the TOP left of the picture, 1,1 at the bottom right (in
// a GLSL stage, vec2(texCoord.x, 1.0 - texCoord.y)). Pixels are GL's (gl_FragCoord, texelFetch): 0,0 at the BOTTOM
// left, so a pixel turned into a uv has its y flipped.

// The depth at a pixel of the world's picture (GL pixels, 0,0 bottom left), as the renderer stores it.
float depth_at_pixel(ivec2 p) {
    ivec2 size = textureSize(DepthSampler, 0);
    return texelFetch(DepthSampler, clamp(p, ivec2(0), size - 1), 0).r;
}
// The depth at `uv` (WGSL uv, 0,0 top left), as the renderer stores it: the pixel under it (WGSL's nearest sample).
float depth_at(vec2 uv) {
    return depth_at_pixel(ivec2(floor(vec2(uv.x, 1.0 - uv.y) * FrameResolution.xy)));
}
bool is_sky(float depth) {
    return depth <= 0.0;
}
// The distance from the eye along the view direction, in blocks (WGSL's: from the reversed depth and the near and far
// planes of FrameViewParams).
float linear_depth(float depth) {
    float n = FrameViewParams.x;
    float f = FrameViewParams.y;
    return n * f / (depth * (f - n) + n);
}
// The point under `uv` (WGSL uv: 0,0 top left) at `depth`, in view space.
vec3 view_position(vec2 uv, float depth) {
#ifdef RENDERPEARL_DEPTH_IS_ZERO_TO_ONE
    float z = depth;
#else
    float z = depth * 2.0 - 1.0;
#endif
    vec4 ndc = vec4(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, z, 1.0);
    vec4 p = FrameInverseProjection * ndc;
    return p.xyz / p.w;
}
// The point under `uv` (WGSL uv) at `depth`, relative to the camera in world axes (add FrameCameraPosition.xyz for the
// world).
vec3 world_offset(vec2 uv, float depth) {
    return (FrameInverseView * vec4(view_position(uv, depth), 1.0)).xyz;
}
// The ray through `uv` (WGSL uv), in world axes: from the near plane to the far plane of the projection the world was
// drawn with, so the sky turns with the world under walking's view bob (as vanilla's sky does) and the bob's small
// shift of the eye moves it by nothing, as anything at infinity. (A point a short way along the pixel, such as depth
// 0.5 at 0.1 block, swings tens of degrees under the bob's 0.1-block shift: the sky then swung far more than the world.)
vec3 sky_ray(vec2 uv) {
    vec3 a = view_position(uv, 1.0);
    vec3 b = view_position(uv, 0.0);
    return normalize((FrameInverseView * vec4(b - a, 0.0)).xyz);
}
float luminance(vec3 c) {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}
vec3 srgb_to_linear(vec3 c) {
    vec3 lo = c / 12.92;
    vec3 hi = pow((c + vec3(0.055)) / 1.055, vec3(2.4));
    return mix(hi, lo, lessThanEqual(c, vec3(0.04045)));
}
vec3 linear_to_srgb(vec3 c) {
    vec3 lo = c * 12.92;
    vec3 hi = 1.055 * pow(max(c, vec3(0.0)), vec3(1.0 / 2.4)) - vec3(0.055);
    return mix(hi, lo, lessThanEqual(c, vec3(0.0031308)));
}
