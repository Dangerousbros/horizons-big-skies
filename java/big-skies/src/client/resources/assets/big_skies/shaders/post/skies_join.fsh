#version 330
#extension GL_ARB_separate_shader_objects : require

// Big Skies' join: skies/mod/shaders/skies.wgsl's fs_join and everything it calls, ported line for line (from
// "---- at full size" to the stages; the shared helpers are in skies_common.glsl). Drawn over the world at full size,
// reading the half-size stage's two pictures. Every `uv` is WGSL's (0,0 top left); pixels are GL's (0,0 bottom left).
#include <big_skies:skies_frame.glsl>
#include <big_skies:skies_common.glsl>

// WGSL scene_color, half_picture, half_extra
uniform sampler2D SceneSampler;
uniform sampler2D HalfPicture;
uniform sampler2D HalfExtra;

layout(location = 0) in vec2 texCoord;
layout(location = 0) out vec4 fragColor;

// (GLSL wants functions declared before they are called; WGSL does not)
vec3 shooting_star(vec3 rd);
vec3 northern_lights(vec3 rd, float amount);

// ---- at full size: the sun, the moon, the stars, lightning ----

// (GLSL: WGSL's `out` is `out_` here and below, a reserved word in GLSL)
vec3 celestial(vec3 rd, vec3 sky) {
    vec3 ro = FrameCameraPosition.xyz;
    vec3 sun = sun_vec();
    vec3 o = vec3(0.0, R_PLANET + max(ro.y, 1.0), 0.0);
    vec3 out_ = vec3(0.0);
    float cs = dot(rd, sun);
    if (cs > 0.995) {
        float ang = acos(min(cs, 1.0));
        float r = ang / SUN_R;
        vec3 ts = light_trans(o, sun, 2.0);
        float limb = 1.0 - 0.6 * (1.0 - sqrt(max(1.0 - r * r, 0.0)));
        float disc = (1.0 - smoothstep(0.92, 1.0, r)) * limb;
        out_ += ts * (disc * 4.0 + exp(-ang / 0.006) * 0.35);
    }
    vec3 m = -sun;
    float cm = dot(rd, m);
    if (cm > 0.995) {
        vec3 tm = light_trans(o, m, 2.0);
        // the disc, lit as the phase has it
        vec3 right = normalize(cross(m, vec3(0.0, 0.0, 1.0)));
        vec3 upv = cross(right, m);
        vec2 p = vec2(dot(rd, right), dot(rd, upv)) / MOON_R;
        float r2 = dot(p, p);
        float ph = moon_phase() * PI / 4.0;
        if (r2 < 1.0) {
            vec3 nrm = vec3(p, sqrt(1.0 - r2));
            vec3 l = vec3(sin(ph), 0.0, cos(ph));
            float lit = smoothstep(-0.04, 0.08, dot(nrm, l));
            // the seas: darker patches
            float mare = vol(vec3(p.x * 5.0 + 3.0, p.y * 5.0 + 9.0, 4.0)).x;
            float albedo = 0.75 + 0.25 * smoothstep(0.35, 0.65, mare);
            out_ += tm * vec3(0.95, 0.97, 1.0) * (lit * albedo * 0.85 + 0.015) * (1.0 - smoothstep(0.9, 1.0, r2));
        }
        // its glow, as bright as the moon is full
        float full = 0.5 + 0.5 * cos(ph);
        out_ += tm * vec3(0.6, 0.7, 0.9) * exp(-acos(min(cm, 1.0)) / 0.03) * 0.08 * full;
    }
    // the stars, turning with the sky
    float dark = 1.0 - smoothstep(0.01, 0.07, luminance(sky));
    if (dark > 0.0) {
        float a = -FrameSun.w;
        vec3 cr = vec3(rd.x * cos(a) - rd.y * sin(a), rd.x * sin(a) + rd.y * cos(a), rd.z);
        float sc = 240.0;
        vec3 qv = cr * sc;
        vec3 cell = floor(qv);
        ivec3 ci = ivec3(cell);
        float h = hash3i(ci.x, ci.y, ci.z);
        if (h > 0.965) {
            vec3 j = vec3(hash3i(ci.x + 7, ci.y, ci.z), hash3i(ci.x, ci.y + 7, ci.z), hash3i(ci.x, ci.y, ci.z + 7));
            vec3 sp = normalize(cell + 0.3 + 0.4 * j);
            float d2 = 2.0 * max(1.0 - dot(sp, cr), 0.0);
            float pix = 2.0 * tan(FrameViewParams.w * 0.5) * FrameResolution.w;
            float size = pix * 0.9;
            float mag = pow(fract(h * 37.31), 7.0);
            float tw = 0.75 + 0.25 * sin(FrameTime.x * 4.0 + h * 400.0);
            vec3 tint = mix(vec3(1.0, 0.85, 0.7), vec3(0.75, 0.85, 1.0), fract(h * 91.7));
            out_ += tint * exp(-d2 / (size * size)) * (0.06 + 1.4 * mag) * tw * dark;
        }
        out_ += (shooting_star(rd) + northern_lights(rd, tailf(14u))) * dark;
    }
    return out_;
}

// Now and then a shooting star: a short bright streak across the upper sky, gone in under a second. About one
// every ten seconds somewhere overhead, so a few a minute where you look.
vec3 shooting_star(vec3 rd) {
    float slot_len = 2.5;
    float t = FrameTime.x;
    float slot = floor(t / slot_len);
    int si = int(slot);
    if (hash3i(si, 71, 3) > 0.25) {
        return vec3(0.0);
    }
    // where it starts, which way it goes, and when
    float az = hash3i(si, 72, 3) * 2.0 * PI;
    float el = 0.45 + 0.75 * hash3i(si, 73, 3);
    vec3 s0 = vec3(cos(az) * cos(el), sin(el), sin(az) * cos(el));
    vec3 east = normalize(cross(vec3(0.0, 1.0, 0.0), s0));
    vec3 down = cross(east, s0);
    float turn = (hash3i(si, 74, 3) - 0.5) * 2.4;
    vec3 dir = normalize(down * 0.8 + east * turn);
    vec3 side = cross(s0, dir);
    float life = 0.45 + 0.4 * hash3i(si, 75, 3);
    float start = hash3i(si, 76, 3) * (slot_len - life);
    float age = (t - slot * slot_len - start) / life;
    if (age < 0.0 || age > 1.0) {
        return vec3(0.0);
    }
    float c = dot(rd, s0);
    if (c < 0.8) {
        return vec3(0.0);
    }
    // in the plane of the sky round its start: along its path and across it
    vec2 q = vec2(dot(rd, dir), dot(rd, side)) / c;
    float reach = 0.18 + 0.2 * hash3i(si, 77, 3);
    float head = age * reach;
    float tail = max(head - 0.1, 0.0);
    float along = clamp((q.x - tail) / max(head - tail, 1.0e-4), 0.0, 1.0);
    float inside = step(tail, q.x) * step(q.x, head + 0.004);
    float pix = 2.0 * tan(FrameViewParams.w * 0.5) * FrameResolution.w;
    float w = pix * 0.8;
    float across = exp(-q.y * q.y / (w * w));
    // flares up, burns, fades
    float glow = smoothstep(0.0, 0.15, age) * (1.0 - smoothstep(0.6, 1.0, age));
    return vec3(0.9, 0.95, 1.0) * across * inside * along * along * glow * 1.6;
}

// The northern lights (the mod's strength for tonight, 0..1): curtains a few hundred kilometres to the north,
// 100 to 300 km up, so low over the northern horizon: green at their foot fading to violet at the top, with fine
// rays along them, folding and drifting slowly.
vec3 northern_lights(vec3 rd, float amount) {
    if (amount <= 0.001 || rd.y <= 0.0 || rd.z >= -0.05) {
        return vec3(0.0);
    }
    float t = FrameTime.x;
    vec3 acc = vec3(0.0);
    // two curtains, the nearer brighter (distances in 100 km)
    for (int k = 0; k < 2; k += 1) {
        float kf = float(k);
        float base = 5.0 + 2.5 * kf;
        // where the line of sight reaches the curtain's wavy path: a couple of steps of z = path(x)
        float u = base / -rd.z;
        for (int i = 0; i < 3; i += 1) {
            float x = rd.x * u;
            float zc = base + 1.1 * sin(x * 0.3 + t * 0.012 + kf * 2.0) + 0.45 * sin(x * 0.85 - t * 0.02 + kf);
            u = zc / -rd.z;
        }
        float x = rd.x * u;
        float h = rd.y * u;
        // its foot wavers a little; it is brightest just above the foot and fades upward
        float foot = 1.0 + 0.12 * sin(x * 1.7 + t * 0.05 + kf * 3.0);
        float rise = h - foot;
        float shape = smoothstep(-0.06, 0.05, rise) * exp(-max(rise, 0.0) * 1.6);
        if (shape < 0.002) {
            continue;
        }
        // rays: fine bright streaks up the curtain, sliding along it
        float r1 = 0.5 + 0.5 * sin(x * 9.0 + sin(x * 2.1 + t * 0.07) * 2.5 + t * 0.12);
        float r2 = 0.5 + 0.5 * sin(x * 23.0 - t * 0.2 + kf * 5.0);
        float rays = 0.35 + 0.65 * r1 * (0.6 + 0.4 * r2);
        // the curtain's length: brighter in parts, ending east and west
        float span = exp(-x * x / 160.0) * (0.55 + 0.45 * sin(x * 0.45 - t * 0.015 + kf * 4.0));
        float hue = clamp(rise / 1.6, 0.0, 1.0);
        vec3 col = mix(vec3(0.15, 1.0, 0.45), vec3(0.55, 0.2, 0.75), smoothstep(0.15, 0.9, hue));
        acc += col * shape * rays * span * (1.0 - 0.45 * kf);
    }
    // a slow pulse through the night, and haze low on the horizon
    float pulse = 0.75 + 0.25 * sin(t * 0.04) * sin(t * 0.017 + 1.0);
    return acc * amount * pulse * 0.12 * smoothstep(0.0, 0.08, rd.y);
}

// Rain (or snow) falling close by, drawn here in place of the game's own (whose streaks would stand in front of
// this pass's sky as if they were the world). Each drop falls down a straight line in the world, slanted with the
// wind, so the streaks stay straight however the view turns. The lines stand on a grid of cells (one line a cell, or
// none), finer close by: three layers, out to 6, 14 and 35 m. A drop is hidden behind whatever is nearer and under
// whatever keeps the rain off (the mod's cover map: roofs, trees, the cave's ceiling, the ground and water).

// what keeps the rain off: after the waterfalls (src/sim.rs COVER_AT)
const uint COVER_AT = 98388u;
const int COVER_N = 64;

// The height rain falls down to over the column at (x, z): a huge one where the map has not come yet or does not
// reach (so no rain is drawn there), and none where the column is not loaded.
float cover_top(vec2 xz) {
    if (COVER_AT + 4u + uint(COVER_N * COVER_N) > mod_data_length() || mod_word(COVER_AT + 2u) == 0u) {
        return 1.0e9;
    }
    // (uint to int keeps the bits, as WGSL's bitcast<i32>)
    ivec2 o = ivec2(int(mod_word(COVER_AT)), int(mod_word(COVER_AT + 1u)));
    ivec2 c = ivec2(floor(xz)) - o;
    if (c.x < 0 || c.y < 0 || c.x >= COVER_N || c.y >= COVER_N) {
        return 1.0e9;
    }
    int h = int(mod_word(COVER_AT + 4u + uint(c.y * COVER_N + c.x)));
    if (h == -2147483647 - 1) {
        return -1.0e9;
    }
    return float(h);
}

struct Precip {
    bool snow;
    float t;
    float pix;
    float fall;
    float amt;
    float drizzle;
    float heavy;
    vec3 col;
    // how far a drop drifts sideways for each metre it falls
    vec2 sh;
};

// One layer of drops: the lines in the cells the ray crosses (seen from above, where every line is a point once the
// wind's slant is taken out) between t0 and t1 along the ray.
vec3 precip_layer(vec3 ro, vec3 rd, float ts, float t0, float t1, float cell, int k, Precip pr, vec3 rgb) {
    float tend = min(t1, ts);
    if (tend <= t0) {
        return rgb;
    }
    // the ray in the slant-free plan, in cells
    vec2 o2 = (ro.xz + pr.sh * (ro.y - 64.0)) / cell;
    vec2 d2 = (rd.xz + pr.sh * rd.y) / cell;
    float dd = dot(d2, d2);
    if (dd < 1.0e-8) {
        return rgb;
    }
    vec2 p0 = o2 + d2 * t0;
    ivec2 ci = ivec2(floor(p0));
    ivec2 stp = ivec2(d2.x >= 0.0 ? 1 : -1, d2.y >= 0.0 ? 1 : -1);
    vec2 inv = 1.0 / max(abs(d2), vec2(1.0e-6));
    vec2 fr = p0 - floor(p0);
    float tx = t0 + (d2.x >= 0.0 ? 1.0 - fr.x : fr.x) * inv.x;
    float tz = t0 + (d2.y >= 0.0 ? 1.0 - fr.y : fr.y) * inv.y;
    float colw = pr.snow ? 0.025 : mix(0.012, 0.008, pr.drizzle);
    float gap = pr.snow ? 0.9 : mix(mix(4.0, 1.3, pr.drizzle), 3.0, pr.heavy);
    float len = pr.snow ? 0.05 : mix(mix(0.7, 0.18, pr.drizzle), 1.15, pr.heavy);
    float strength = (pr.snow ? 0.75 : mix(mix(0.3, 0.18, pr.drizzle), 0.42, pr.heavy)) * (1.0 - float(k) * 0.18);
    vec3 out_ = rgb;
    float tc0 = t0;
    for (int n = 0; n < 20; n += 1) {
        if (tc0 >= tend) {
            break;
        }
        float h = hash3i(ci.x, ci.y, 101 + k * 17);
        if (h < pr.amt * mix(0.8, 1.0, pr.heavy)) {
            // the line's place in its cell, kept off the cell's edges
            vec2 c2 = vec2(ci) + 0.2 + 0.6 * vec2(hash3i(ci.x, ci.y, 211 + k), hash3i(ci.x, ci.y, 307 + k));
            float tc = clamp(dot(c2 - o2, d2) / dd, t0, tend);
            float perp = length(o2 + d2 * tc - c2) * cell;
            float width = max(colw, tc * pr.pix * 0.6);
            float y = ro.y + rd.y * tc;
            float v = y + pr.t * pr.fall + h * 53.0;
            float wob = pr.snow ? sin(v * 1.7 + h * 40.0) * 0.08 : 0.0;
            float across = 1.0 - smoothstep(0.0, width, abs(perp + wob));
            // where the line is at this height, in the world, for what keeps the rain off it
            vec2 at = c2 * cell - pr.sh * (y - 64.0);
            if (across > 0.0 && y >= cover_top(at)) {
                float cl = floor(v / gap);
                float fv = (v / gap - cl) * gap;
                float along = smoothstep(0.0, len * 0.3, fv) * (1.0 - smoothstep(len * 0.5, len, fv));
                // (and gone where the lines are too close together on screen to draw without shimmering)
                float fine = smoothstep(1.5, 4.0, cell / max(tc * pr.pix, 1.0e-5));
                // the gusts' sheets, sweeping round
                float ang = atan(rd.z, rd.x) * 6.0;
                float sheet = 1.0 - pr.heavy * 0.55 * (0.5 + 0.5 * sin(ang + pr.t * 2.2 + sin(pr.t * 0.7) * 2.0));
                // and thinning out toward the layer's far end, where the next takes over
                float ends = 1.0 - 0.5 * smoothstep(t1 * 0.75, t1, tc);
                out_ = mix(out_, pr.col, across * along * strength * sheet * fine * ends);
            }
        }
        // on to the next cell
        if (tx < tz) {
            tc0 = tx;
            tx += inv.x;
            ci.x += stp.x;
        } else {
            tc0 = tz;
            tz += inv.y;
            ci.y += stp.y;
        }
    }
    return out_;
}

vec3 near_precip(vec3 rd, float ts, vec3 rgb) {
    vec3 ro = FrameCameraPosition.xyz;
    Cell c = grid(ro.xz);
    if (c.precip <= 0.03) {
        return rgb;
    }
    Precip pr;
    pr.snow = tailf(9u) > 0.3;
    // it falls in real time, however fast the weather runs
    pr.t = FrameTime.x;
    pr.pix = 2.0 * tan(FrameViewParams.w * 0.5) * FrameResolution.w;
    // Drizzle (a deck's, a shower's edge): fine, short, slow drops, many of them. Rain: streaks. A downpour (a storm's
    // core, a heavy shower): long dense streaks, swept round in sheets by the gusts.
    pr.drizzle = pr.snow ? 0.0 : 1.0 - smoothstep(0.12, 0.3, c.precip);
    pr.heavy = pr.snow ? 0.0 : smoothstep(0.6, 0.95, c.precip + 0.3 * c.storm);
    pr.fall = pr.snow ? 1.1 : mix(mix(8.5, 4.5, pr.drizzle), 10.0, pr.heavy);
    // how many of the cells hold a line of drops: drizzle is many fine ones even when it is light
    pr.amt = max(smoothstep(0.03, 0.45, c.precip), smoothstep(0.03, 0.1, c.precip) * 0.75 * pr.drizzle);
    vec3 sky = srgb_to_linear(FrameSkyColor.rgb);
    pr.col = (pr.snow ? vec3(0.95, 0.96, 1.0) : vec3(0.62, 0.66, 0.72)) * (0.1 + 0.9 * luminance(sky));
    pr.sh = wind_vec() / pr.fall;
    float cell = pr.snow ? 0.6 : mix(0.45, 0.32, pr.drizzle);
    vec3 out_ = precip_layer(ro, rd, ts, 0.3, 6.0, cell, 0, pr, rgb);
    out_ = precip_layer(ro, rd, ts, 6.0, 14.4, cell * 2.2, 1, pr, out_);
    out_ = precip_layer(ro, rd, ts, 14.4, 34.6, cell * 4.8, 2, pr, out_);
    return out_;
}

// One step of a bolt's path: down a stretch, wandering sideways (a random walk, so it jags like the real thing).
vec3 bolt_step(int k, int seed, int branch, float drop, float wander) {
    vec2 j = vec2(hash3i(k, seed, 1 + branch * 7), hash3i(k, seed, 2 + branch * 7)) - 0.5;
    return vec3(j.x * wander, -drop * (0.6 + 0.8 * hash3i(k, seed, 3 + branch * 7)), j.y * wander);
}
// The closest approach of the ray `ro + rd t` to the segment `a b`: distance, and t there.
vec2 seg_dist(vec3 ro, vec3 rd, vec3 a, vec3 b) {
    vec3 ba = b - a;
    vec3 oa = ro - a;
    float bb = dot(rd, ba);
    float cc = dot(ba, ba);
    float dd = dot(rd, oa);
    float ee = dot(ba, oa);
    float u = clamp((ee - bb * dd) / max(cc - bb * bb, 1.0e-4), 0.0, 1.0);
    float t = max(u * bb - dd, 0.0);
    return vec2(length(oa + rd * t - ba * u), t);
}
// The bolt's segment nearest the ray, core and glow; `lit` keeps the brightest.
vec2 bolt_seg(vec3 ro, vec3 rd, vec3 a, vec3 b, float ts, float pix, float k, vec2 lit) {
    vec2 r = seg_dist(ro, rd, a, b);
    if (r.y >= ts) {
        return lit;
    }
    float w = max(1.5, r.y * pix * 1.2) * k;
    float core = (1.0 - smoothstep(0.0, w, r.x)) * k;
    float glow = exp(-r.x / max(12.0, r.y * pix * 14.0)) * k;
    return max(lit, vec2(core, glow));
}
// (`uv` is WGSL's, 0,0 top left)
vec3 lightning(vec2 uv, float depth, vec3 rgb) {
    vec4 s = P(2u);
    if (s.z > 1.2 || s.z < 0.0) {
        return rgb;
    }
    vec3 ro = FrameCameraPosition.xyz;
    vec3 rd = ray_dir(uv);
    float ts = 1.0e9;
    if (!is_sky(depth)) {
        ts = length(world_offset(uv, depth));
    }
    vec3 out_ = rgb;
    float vis = strokes(s.z);
    if (vis > 0.0) {
        Cell c = grid(s.xy);
        float top = clamp(c.base, 300.0, 2500.0) + 60.0;
        float pix = 2.0 * tan(FrameViewParams.w * 0.5) * FrameResolution.w;
        int seed = int(s.w);
        float drop = (top - 50.0) / 22.0;
        vec2 lit = vec2(0.0);
        vec3 a = vec3(s.x, top, s.y);
        vec3 fork = a;
        for (int k = 0; k < 22; k += 1) {
            vec3 b = a + bolt_step(k, seed, 0, drop, 90.0);
            lit = bolt_seg(ro, rd, a, b, ts, pix, 1.0, lit);
            if (k == 6) {
                fork = b;
            }
            a = b;
        }
        // a fainter branch off the upper part
        float side = hash3i(seed, 9, 9) > 0.5 ? 1.0 : -1.0;
        a = fork;
        for (int k = 0; k < 9; k += 1) {
            vec3 b = a + bolt_step(k, seed, 1, drop * 0.7, 100.0) + vec3(side * 30.0, 0.0, 12.0);
            lit = bolt_seg(ro, rd, a, b, ts, pix, 0.5, lit);
            a = b;
        }
        out_ += vec3(0.85, 0.9, 1.0) * (lit.x * 2.0 + lit.y * 0.35) * vis;
    }
    // a strike close by lights up everything
    float dcam = distance(ro.xz, s.xy);
    out_ *= 1.0 + flicker(s.z) * 0.7 * exp(-dcam / 1800.0);
    return out_;
}

// ---- the stage ----

// (`uv` is WGSL's, 0,0 top left)
vec4 finish(vec2 uv, float d, vec4 scene, vec4 c, vec3 through) {
    vec3 rgb;
    if (is_sky(d)) {
        vec3 cel = celestial(ray_dir(uv), c.rgb) * c.a;
        rgb = c.rgb + vec3(1.0) - exp(-cel);
    } else {
        rgb = srgb_to_linear(scene.rgb) * through + c.rgb;
    }
    float ts = 1.0e9;
    if (!is_sky(d)) {
        ts = length(world_offset(uv, d));
    }
    rgb = near_precip(ray_dir(uv), ts, rgb);
    rgb = lightning(uv, d, rgb);
    return vec4(linear_to_srgb(clamp(rgb, vec3(0.0), vec3(1.0))), scene.a);
}

// fs_join. WGSL's in.uv is vec2(texCoord.x, 1 - texCoord.y) (texCoord counts from the bottom). WGSL's in.position and
// textureLoad are GL's gl_FragCoord and texelFetch here, which count from the bottom: the half-size stage wrote its
// pictures the same way, so the tent below reads the half-size pixels over this one as WGSL's does. The world's colour
// and depth are read at this pixel (WGSL's nearest sample at in.uv); the half-size pictures with texelFetch (WGSL's
// textureLoad), whatever their samplers.
void main() {
    vec2 uv = vec2(texCoord.x, 1.0 - texCoord.y);
    ivec2 px = ivec2(gl_FragCoord.xy);
    vec4 scene = texelFetch(SceneSampler, px, 0);
    float d = depth_at_pixel(px);
    float ld = SKY_LD;
    if (!is_sky(d)) {
        ld = linear_depth(d);
    }
    ivec2 hs = textureSize(HalfPicture, 0);
    // a tent three half-size texels across: wide enough to melt the march's dither on soft, thin cloud
    vec2 h = gl_FragCoord.xy * 0.5 - 0.5;
    // (roundEven: WGSL's round goes to even at a half)
    ivec2 c0 = ivec2(roundEven(h));
    // Land takes only land's half-size texels and sky only the sky's, unless it has none of its own kind about it. The
    // weights alone don't part them at the sky's edge: the sky's distance (SKY_LD) is infinite in the half-size
    // texture, so a sky pixel weighed the land's texels beside it the same as the sky's and took on the land's haze,
    // and a ridge's top over a nearer slope matched neither and took an even share of the sky's light.
    vec4 acc = vec4(0.0), accO = vec4(0.0);
    vec3 thr = vec3(0.0), thrO = vec3(0.0);
    float wsum = 0.0, wsumO = 0.0;
    bool skyHere = is_sky(d);
    for (int k = 0; k < 9; k += 1) {
        ivec2 q0 = c0 + ivec2(k % 3 - 1, k / 3 - 1);
        ivec2 q = clamp(q0, ivec2(0), hs - 1);
        vec2 dd = abs(h - vec2(q0)) / 1.5;
        float bw = max(1.0 - dd.x, 0.0) * max(1.0 - dd.y, 0.0);
        vec4 ex = texelFetch(HalfExtra, q, 0);
        float rel = abs(ex.x - ld) / max(min(ex.x, ld), 1.0);
        float w = bw * (exp(-rel * 24.0) + 1.0e-4);
        vec4 pic = texelFetch(HalfPicture, q, 0);
        if ((ex.x >= SKY_LD * 0.5) == skyHere) {
            acc += pic * w;
            thr += ex.yzw * w;
            wsum += w;
        } else {
            accO += pic * w;
            thrO += ex.yzw * w;
            wsumO += w;
        }
    }
    if (wsum <= 0.0) {
        acc = accO;
        thr = thrO;
        wsum = wsumO;
    }
    float iw = 1.0 / max(wsum, 1.0e-6);
    fragColor = finish(uv, d, scene, acc * iw, thr * iw);
}
