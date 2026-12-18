#version 330
#extension GL_ARB_separate_shader_objects : require

// The light on each plant's ground (data/light.wgsl), read once a frame for every plant (not once for every corner of
// it), and kept between frames. A plant has no light of its own to go by, so it takes the light falling on the ground
// it stands on: the picture there divided by what that ground looks like in plain light (flora.vsh).
//
// What the picture shows round a plant's foot moves: the game's own grass waving in front of it, a leaf, a mob. Read
// at a few points, that came straight through as the plant's colour flickering while things swayed. So the ground is
// read at twelve points in three rings, a point is used only where the ground itself is what is seen (nothing standing
// in front of it), the brightest and darkest readings are let go (a flower, a shadow's edge), the light's colour is
// kept near white (a sunset or a torch tints it, a red poppy doesn't), and the reading is eased in over a few frames.
//
// How it runs on 26.4: render.rs ran this as a compute pass writing a storage buffer. Here it is a pass over a texture
// of a texel a plant (64 a row, as the plants' texture), each pixel one plant's reading, the last frame's reading
// read from the other of two such textures (FloraPass swaps them each frame). Where the WGSL returned without writing,
// the last reading is written again.

#include <wilds:common.glsl>

uniform sampler2D PlantsSampler;
// rgb: the light on the plant's ground as last read; w: 1 read, 0.25 a guess (none of its ground seen yet), 0 nothing yet
uniform sampler2D LightBeforeSampler;

layout(location = 0) out vec4 fragColor;

float luma(vec3 c) {
    return dot(c, vec3(0.3, 0.6, 0.1));
}

vec4 read_light(int i, vec4 before) {
    // (FloraPass's plant: at, tint, ground, more, its sprite; five texels)
    ivec2 base = ivec2((i % 64) * 5, i / 64);
    vec4 at_ = texelFetch(PlantsSampler, base, 0);
    vec3 ground = max(texelFetch(PlantsSampler, base + ivec2(2, 0), 0).rgb, vec3(0.04));
    vec3 foot = g.anchor.xyz + at_.xyz;
    float far_ = length(foot);
    // (out of reach: not drawn)
    if (far_ > g.player.w + 2.0) {
        return before;
    }
    vec2 ring[12] = vec2[12](
        vec2(0.25, 0.0), vec2(0.0, 0.25), vec2(-0.25, 0.0), vec2(0.0, -0.25),
        vec2(0.42, 0.42), vec2(-0.42, 0.42), vec2(-0.42, -0.42), vec2(0.42, -0.42),
        vec2(1.3, 0.0), vec2(0.0, 1.3), vec2(-1.3, 0.0), vec2(0.0, -1.3));
    vec3 ratio[12];
    float lum[12];
    int n = 0;
    for (int k = 0; k < 12; k++) {
        vec3 p = foot + vec3(ring[k].x, 0.002, ring[k].y);
        vec4 spot = project(p);
        if (spot.w <= 0.0 || any(lessThanEqual(spot.xy, vec2(0.0))) || any(greaterThanEqual(spot.xy, vec2(1.0)))) {
            continue;
        }
        // (the ground itself must be what is seen there: nothing nearer in front of it. The depth's texel is a
        // little off the point, the more so the more glancing the look along the ground: so is the slack.)
        float glance = max(-p.y, 0.05) / max(length(p.xz), 0.05);
        float slack = 0.006 + 0.0015 / max(glance, 0.03);
        // (render.rs compared reversed depths; here, as the distances they stand for, so both depth conventions
        // agree: `seen > z (1 + slack)` is what is seen being nearer by that much, `seen < z (1 - 2 slack)` farther)
        float seen = length(seen_at(spot.xy));
        float d = length(p);
        if (seen * (1.0 + slack) < d || seen * (1.0 - 2.0 * slack) > d) {
            // (something in front of it, or no ground there: the land drops away past an edge)
            continue;
        }
        vec3 r = textureLod(SceneSampler, tex_uv(spot.xy), 0.0).rgb / ground;
        ratio[n] = r;
        lum[n] = luma(r);
        n++;
    }
    if (n == 0) {
        // none of its ground in view: the picture straight behind it is the best guess, its brightness only and kept
        // modest
        vec4 here = project(foot + vec3(0.0, 0.3 * at_.w, 0.0));
        vec3 behind = textureLod(SceneSampler, tex_uv(clamp(here.xy, vec2(0.0), vec2(1.0))), 0.0).rgb;
        float l = clamp(luma(behind) / max(luma(ground), 0.04), 0.15, 1.2);
        if (before.w > 0.5) {
            // (a reading of its own already: kept while its ground is hidden, but drawn slowly toward the guess, so
            // a reading from the day is never kept into the night. RC4, James: desert shrubs far below "seem to glow
            // at night", lit as they were by day)
            return vec4(mix(before.rgb, before.rgb / max(luma(before.rgb), 0.0001) * l, 0.02), 1.0);
        }
        // (nothing read yet: marked a guess, so the first real reading takes its place outright)
        return vec4(vec3(l), 0.25);
    }
    // the middle reading, and the mean of those near it
    float sorted[12] = lum;
    for (int a = 1; a < n; a++) {
        float v = sorted[a];
        int j = a;
        while (j > 0 && sorted[j - 1] > v) {
            sorted[j] = sorted[j - 1];
            j--;
        }
        sorted[j] = v;
    }
    float middle = sorted[n / 2];
    vec3 sum = vec3(0.0);
    float kept = 0.0;
    for (int k = 0; k < n; k++) {
        if (lum[k] >= 0.75 * middle && lum[k] <= 1.35 * middle) {
            sum += ratio[k];
            kept += 1.0;
        }
    }
    vec3 light = sum / max(kept, 1.0);
    float l = max(luma(light), 0.0001);
    light = clamp(l * clamp(light / l, vec3(0.75), vec3(1.3)), vec3(0.0), vec3(3.0));
    if (before.w > 0.5) {
        light = mix(before.rgb, light, 0.12);
    }
    return vec4(light, 1.0);
}

void main() {
    ivec2 at_ = ivec2(gl_FragCoord.xy);
    int i = at_.y * 64 + at_.x;
    vec4 before = texelFetch(LightBeforeSampler, at_, 0);
    if (i >= int(g.extra.x)) {
        fragColor = before;
        return;
    }
    fragColor = read_light(i, before);
}
