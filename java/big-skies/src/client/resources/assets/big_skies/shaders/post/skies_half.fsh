#version 330
#extension GL_ARB_separate_shader_objects : require

// Big Skies' half-size stage: skies/mod/shaders/skies.wgsl's fs_half and everything it calls, ported line for line
// (from "struct Air" to "fn shade"; the shared helpers are in skies_common.glsl). Drawn at half the world's size into
// two RGBA16F pictures. Every `uv` is WGSL's (0,0 top left); pixels are GL's (0,0 bottom left).
#include <big_skies:skies_frame.glsl>
#include <big_skies:skies_common.glsl>

layout(location = 0) in vec2 texCoord;
layout(location = 0) out vec4 halfPicture;
layout(location = 1) out vec4 halfExtra;

// (GLSL wants functions declared before they are called; WGSL does not: the few called before they are defined are
// declared ahead)
float dust(Cell c);

struct Air {
    // light scattered towards the eye (from the eye out to a, to b, and all the way), and what gets through
    vec3 sa;
    vec3 ta;
    vec3 sb;
    vec3 tb;
    vec3 s;
    vec3 t;
    // where the ray meets the ground, or -1
    float ground;
};
float mie_phase(float mu, float g) {
    // Cornette-Shanks
    float g2 = g * g;
    return 3.0 / (8.0 * PI) * (1.0 - g2) * (1.0 + mu * mu) / ((2.0 + g2) * pow(max(1.0 + g2 - 2.0 * g * mu, 1.0e-4), 1.5));
}
// The air along the ray from height `alt` in the direction `rd`, `n` steps: single scattering of the sun's and the
// moon's light by molecules and haze, with a little more for the light scattered many times over. Under the cloud
// overhead (`under`: what gets through of the sunlight, and the cloud base) the air sees little of the sun, out to
// some kilometres away.
Air atmosphere(float alt, vec3 rd, float ta, float tb, float haze, int n, vec2 under) {
    vec3 o = vec3(0.0, R_PLANET + max(alt, 1.0), 0.0);
    vec3 sun = sun_vec();
    float top = ray_sphere(o, rd, R_ATMO).y;
    vec2 gr = ray_sphere(o, rd, R_PLANET);
    Air a;
    a.ground = gr.x > 0.0 ? gr.x : -1.0;
    float tend = gr.x > 0.0 ? gr.x : top;
    float mu_s = dot(rd, sun);
    float ph_rs = 3.0 / (16.0 * PI) * (1.0 + mu_s * mu_s);
    float ph_ms = mie_phase(mu_s, 0.8);
    float ph_mm = mie_phase(-mu_s, 0.8);
    bool sun_on = sun.y > -0.35;
    bool moon_on = sun.y < 0.3;
    vec3 s = vec3(0.0);
    vec3 t = vec3(1.0);
    a.sa = s;
    a.ta = t;
    a.sb = s;
    a.tb = t;
    bool got_a = ta <= 0.0;
    bool got_b = tb <= 0.0;
    float t0 = 0.0;
    for (int i = 0; i < n; i += 1) {
        float u = float(i + 1) / float(n);
        float t1 = tend * u * u;
        float dt = t1 - t0;
        float tm = t0 + dt * 0.5;
        vec3 p = o + rd * tm;
        float h = max(length(p) - R_PLANET, 0.0);
        float shaded = mix(under.x, 1.0, max(smoothstep(under.y - 150.0, under.y + 150.0, h),
            smoothstep(6000.0, 20000.0, tm * length(rd.xz))));
        float dr = exp2(-h / H50_R);
        float dm = exp2(-h / H50_M) * haze;
        float doz = max(0.0, 1.0 - abs(h - 25000.0) / 15000.0);
        vec3 sr = BETA_R * dr;
        float sm = BETA_M * dm;
        vec3 ext = sr + vec3(sm * 1.11) + BETA_O * doz;
        vec3 l = vec3(0.0);
        if (sun_on) {
            vec3 ts = light_trans(p, sun, haze) * shaded;
            l += ts * (sr * ph_rs + vec3(sm * ph_ms));
            // light scattered more than once, roughly: an even glow in proportion to the sunlight about
            l += (sr + vec3(sm)) * ts * 0.1 * smoothstep(-0.2, 0.2, sun.y + 0.1);
        }
        if (moon_on) {
            vec3 tmo = light_trans(p, -sun, haze) * shaded;
            l += tmo * (sr * ph_rs + vec3(sm * ph_mm)) * moon_e();
        }
        vec3 ex = exp(-ext * dt);
        vec3 k = (vec3(1.0) - ex) / max(ext, vec3(1.0e-12));
        if (!got_a && ta < t1) {
            vec3 e = exp(-ext * (ta - t0));
            a.sa = s + t * l * (vec3(1.0) - e) / max(ext, vec3(1.0e-12));
            a.ta = t * e;
            got_a = true;
        }
        if (!got_b && tb < t1) {
            vec3 e = exp(-ext * (tb - t0));
            a.sb = s + t * l * (vec3(1.0) - e) / max(ext, vec3(1.0e-12));
            a.tb = t * e;
            got_b = true;
        }
        s += t * l * k;
        t *= ex;
        t0 = t1;
    }
    if (!got_a) {
        a.sa = s;
        a.ta = t;
    }
    if (!got_b) {
        a.sb = s;
        a.tb = t;
    }
    a.s = s;
    a.t = t;
    return a;
}

// ---- light ----

struct Lights {
    vec3 sun;
    // what lights the clouds: the sun, or the moon at night; its colour low (1.5 km) and high (9 km) in the sky and at
    // the ground
    vec3 dir;
    vec3 lo;
    vec3 hi;
    vec3 gnd_light;
    // the sky's light from above, and the ground's from below
    vec3 amb;
    vec3 bounce;
    float haze;
    float night;
    // how far the eye has opened to a dim sky
    float adapt;
    // what gets through of the sunlight, past the cloud over the eye
    float sun_cam;
};
float sun_through(vec3 g, Lights lt);
Lights lights(vec3 ro, Cell here) {
    Lights lt;
    vec3 sun = sun_vec();
    lt.sun = sun;
    lt.haze = 1.0 + 2.5 * here.hum + 12.0 * here.precip + 6.0 * dust(here);
    bool by_sun = sun.y > -0.07;
    lt.dir = by_sun ? sun : -sun;
    float e = by_sun ? 1.0 : moon_e();
    lt.lo = e * light_trans(vec3(0.0, R_PLANET + 1500.0, 0.0), lt.dir, lt.haze);
    lt.hi = e * light_trans(vec3(0.0, R_PLANET + 9000.0, 0.0), lt.dir, lt.haze);
    lt.gnd_light = e * light_trans(vec3(0.0, R_PLANET + max(ro.y, 1.0), 0.0), lt.dir, lt.haze);
    // the sky overhead from the cloud layer, as the light falling on a cloud from all round above
    vec3 zen = atmosphere(1500.0, vec3(0.0, 1.0, 0.0), 0.0, 0.0, lt.haze, 6, vec2(1.0, 0.0)).s;
    lt.amb = zen * 1.7 + vec3(0.0004, 0.0006, 0.0011);
    // the ground's light, as much of it as the clouds let through here
    // (the fields sun_through reads, sun, are set; the rest are given values first, as WGSL's zeroed `var` has them)
    lt.bounce = vec3(0.0);
    lt.night = 0.0;
    lt.adapt = 0.0;
    lt.sun_cam = 0.0;
    lt.sun_cam = sun_through(ro, lt);
    lt.bounce = lt.gnd_light * max(lt.dir.y, 0.0) * (0.15 + 0.85 * lt.sun_cam) * vec3(0.10, 0.11, 0.08) / PI + lt.amb * 0.12;
    lt.night = 1.0 - smoothstep(-0.2, 0.02, sun.y);
    // through dusk and by night the eye opens up, part of the way: the night stays darker than the day
    lt.adapt = clamp(sqrt(ZENITH_REF / max(luminance(zen), 1.0e-7)), 1.0, ADAPT_MAX);
    return lt;
}
// The dust in the air of hot dry country: the desert's pale haze, thicker in a wind, laid by rain.
float dust(Cell c) {
    float blow = 0.45 + 0.55 * smoothstep(3.0, 12.0, P(3u).y);
    return smoothstep(0.72, 0.95, c.warm) * (1.0 - smoothstep(0.3, 0.55, c.hum)) * (1.0 - smoothstep(0.02, 0.15, c.precip)) * blow;
}
vec3 light_at(Lights lt, float alt) {
    return mix(lt.lo, lt.hi, smoothstep(1500.0, 9000.0, alt));
}

// (strokes and flicker: in skies_common.glsl)
// The flash lighting up the cloud round a strike, two kilometres up in the storm.
float flash_at(vec3 p) {
    vec4 s = P(2u);
    if (s.z > 1.2 || s.z < 0.0) {
        return 0.0;
    }
    float d = distance(p, vec3(s.x, 2500.0, s.y));
    return flicker(s.z) * 0.5 * exp(-d / 2200.0);
}

// ---- clouds ----

// The cloud at `air` (a point in the drifting air) at height `alt`, for the weather `c` over it: 0 clear .. 1 the
// densest. Heaped cumulus have flat bases and billowing heads; layered cloud is a slab with a soft, lumpy top.
float density(Cell c, vec3 air, float alt, bool detail) {
    if (c.cov < 0.004) {
        return 0.0;
    }
    float span = max(c.top - c.base, 60.0);
    float h = (alt - c.base) / span;
    if (h <= 0.0 || h >= 1.0) {
        return 0.0;
    }
    // (a thunderstorm's tower stays broad right up to its top, where it spreads into the anvil)
    float heap = smoothstep(0.0, 0.06, h) * (1.0 - smoothstep(mix(0.35, 0.9, c.storm), 1.0, h));
    float slab = smoothstep(0.0, 0.18, h) * (1.0 - smoothstep(0.6, 1.0, h));
    float prof = mix(heap, slab, c.layered);
    float t = wtime();
    // masses a kilometre or so across (the volume spans 4096 m), slowly boiling upwards; in a tall tower they are
    // drawn out upwards, so it holds together as one column
    float vs = 1.4 * clamp(2200.0 / span, 0.6, 1.0);
    vec4 sh = vol(vec3(air.x, alt * vs + t * 0.6144, air.z) / 128.0);
    float base = clamp(remap(sh.x, sh.y - 1.0, 1.0, 0.0, 1.0), 0.0, 1.0);
    // towers lean back into rounded domes
    base = base * mix(1.0 - 0.35 * h, 1.0, max(c.layered, c.storm));
    // a sky a tenth covered still holds plenty of separate cumulus: the threshold falls fast at first
    // and a storm's head flares out under the anvil
    float flare = c.high * min(c.storm * 4.0, 1.0) * smoothstep(0.72, 0.92, h);
    float cov = clamp(c.cov * (1.0 + 0.25 * c.storm) + 0.3 * flare, 0.0, 1.0);
    float thr = 1.0 - 0.88 * sqrt(cov);
    float d = clamp(remap(base * mix(0.6 + 0.4 * prof, prof, c.layered), thr, 1.0, 0.0, 1.0), 0.0, 1.0) * prof;
    if (detail && d > 0.0) {
        // billows tens of metres across eat into the edges: wisps underneath, cauliflower heads above
        vec4 dn = vol(vec3(air.x, alt + t * 1.536, air.z) / 16.0);
        float fbm = dn.y * 0.625 + dn.z * 0.25 + dn.w * 0.125;
        float det = mix(fbm, 1.0 - fbm, clamp(h * 4.0, 0.0, 1.0));
        d = clamp(remap(d, det * mix(0.38, 0.18, c.layered), 1.0, 0.0, 1.0), 0.0, 1.0);
    }
    // denser with height in a heaped cloud
    return d * mix(0.55 + 0.45 * smoothstep(0.0, 0.5, h), 0.85, c.layered);
}

// The sunlight (or moonlight) inside a cloud at `air`, `alt`, scattered towards the eye.
vec3 cloud_light(Lights lt, float mu, Cell c, vec3 air, float alt, float h, int steps, vec3 p) {
    float tau = 0.0;
    float s = 0.0;
    float ds = 45.0;
    for (int k = 0; k < steps; k += 1) {
        float q = s + ds * 0.5;
        tau += density(c, air + lt.dir * q, alt + lt.dir.y * q, false) * ds;
        s += ds;
        ds *= 2.3;
    }
    tau *= SIGMA;
    // and the bulk of a deep cloud above, which a short march misses: a storm or a deck sits in its own shade. Not
    // where the march already came out into the open: the sunlit flank of a tower, or the top of a deck
    float deep = c.cov * c.cov * max(0.5, max(c.layered, c.storm));
    float inside = smoothstep(0.3, 3.0, tau);
    float above = max(c.top - (alt + lt.dir.y * s), 0.0) * deep;
    tau += above * SIGMA * 0.25 / max(lt.dir.y, 0.12) * inside;
    // multiple scattering, after Wrenninge: fainter, softer, more forward copies of the single scattering
    float ms = 0.0;
    float a = 1.0;
    float b = 1.0;
    float g = 1.0;
    for (int k = 0; k < 3; k += 1) {
        // forwards and back, and (light bounced about inside a thick cloud) some every way
        float ph = mix(hg(mu, 0.8 * g), hg(mu, -0.3 * g), 0.3) + 0.05;
        ms += a * ph * exp(-tau * b);
        a *= 0.5;
        b *= 0.45;
        g *= 0.5;
    }
    // light diffusing down through a thick layer from its sunlit top
    float diffuse = 0.06 / (1.0 + 0.02 * above * SIGMA * 40.0);
    vec3 sunlit = light_at(lt, alt) * (ms + diffuse * deep);
    float ao = exp(-above * SIGMA * 0.005 * mix(0.3, 1.0, inside));
    // the sky lights the tops; the flat bases see only the dim ground
    vec3 amb = lt.amb * (0.15 + 0.85 * h * h) * ao + lt.bounce * (1.0 - h);
    // a storm's base and its rain core go slate dark
    float dark = (1.0 - 0.7 * c.storm * (1.0 - h) * (1.0 - h)) * (1.0 - 0.25 * c.precip * (1.0 - h));
    return (sunlit + amb) * dark + vec3(0.75, 0.8, 1.0) * flash_at(p);
}

// Heights along the ray where the air is `a` metres up over the curved ground (near enough for a few hundred km):
// the ray is above `a` between the two.
vec2 crossings(float roy, float rdy, float k, float a) {
    // k t^2 - rdy t + (a - roy) = 0
    float c = a - roy;
    float d = rdy * rdy - 4.0 * k * c;
    if (d < 0.0) {
        return vec2(1.0e9, -1.0e9);
    }
    float q = 0.5 * (rdy + (rdy >= 0.0 ? 1.0 : -1.0) * sqrt(d));
    float r1 = q / max(k, 1.0e-12);
    float r2 = c / (abs(q) < 1.0e-9 ? 1.0e-9 : q);
    return vec2(min(r1, r2), max(r1, r2));
}

struct Clouds {
    vec3 col;
    float tr;
    // the clouds' distance, weighted by what they add
    float depth;
    // rain along the ray, as optical depth (for rainbows)
    float rain;
};
// Clouds and rain along a ray, up to `tscene` (the world's surface, or the sky): light added, and what gets through.
// (GLSL: WGSL's `out` is `out_`, `step` is `step_`, `flat` is `flat_`: reserved or built-in names in GLSL)
Clouds clouds(vec3 ro, vec3 rd, float tscene, float jit, Lights lt) {
    Clouds out_;
    out_.col = vec3(0.0);
    out_.tr = 1.0;
    out_.depth = 0.0;
    out_.rain = 0.0;
    uint q = quality();
    float k = (1.0 - rd.y * rd.y) / (2.0 * R_PLANET);
    float hi = clamp(tailf(8u) + 300.0, 2500.0, 15000.0);
    // the march runs from the ground (for the rain) to the tallest tops
    vec2 lo_x = crossings(ro.y, rd.y, k, 0.0);
    vec2 hi_x = crossings(ro.y, rd.y, k, hi);
    float t0 = max(lo_x.x, 0.0);
    float t1 = min(min(lo_x.y, tscene), 160000.0);
    if (ro.y < hi && hi_x.x < 1.0e8 && hi_x.x > 0.0) {
        t1 = min(t1, hi_x.x);
    }
    int steps = q == 0u ? 72 : (q == 2u ? 150 : 110);
    float grow = q == 0u ? 0.016 : (q == 2u ? 0.007 : 0.010);
    float detail_far = q == 0u ? 8000.0 : (q == 2u ? 30000.0 : 16000.0);
    int lsteps = q == 0u ? 3 : 4;
    float mu = dot(rd, lt.dir);
    vec3 dr = drift3();
    vec2 wv = wind_vec();
    float tm = wtime();
    float wsum = 0.0;
    float dsum = 0.0;
    if (t1 > t0) {
        float t = t0 + jit * 40.0;
        for (int i = 0; i < steps; i += 1) {
            if (t > t1 || out_.tr < 0.01) {
                break;
            }
            float step_ = clamp(t * grow, 40.0, 1800.0);
            vec3 p = ro + rd * t;
            vec2 off = rd.xz * t;
            float alt = p.y - dot(off, off) / (2.0 * R_PLANET);
            Cell c = grid(p.xz);
            bool in_cloud = c.cov > 0.004 && alt > c.base - 10.0 && alt < c.top + 10.0;
            bool in_rain = c.precip > 0.01 && alt < c.base + 10.0;
            if (!in_cloud && !in_rain) {
                // clear air: stride on
                t += max(step_ * 3.0, t * 0.04);
                continue;
            }
            vec3 air = p - dr;
            float sig = 0.0;
            vec3 lc = vec3(0.0);
            if (in_cloud) {
                float d = density(c, air, alt, t < detail_far);
                if (d > 0.0) {
                    sig = d * SIGMA;
                    float h = clamp((alt - c.base) / max(c.top - c.base, 60.0), 0.0, 1.0);
                    lc = cloud_light(lt, mu, c, air, alt, h, lsteps, p);
                }
            }
            // rain shafts under the cloud base, leaning with the wind; near the eye vanilla's rain takes over. Above
            // the freezing level it falls as snow: slower (so it leans further), softer, whiter, and thicker to see
            // through; it melts to rain through the 150 m below.
            if (in_rain) {
                float sn = smoothstep(c.freeze - 150.0, c.freeze, alt);
                vec2 lean = wv * (c.base - alt) / mix(9.0, 3.0, sn);
                vec2 ra = air.xz - lean;
                float scale = mix(128.0, 220.0, sn);
                // broad shafts, streaked finely top to bottom (the fall streaks seen from far off)
                float broad = vol(vec3(ra.x / scale, tm * 0.0128, ra.y / scale)).x;
                float streak = vol(vec3(ra.x / 34.0 + 17.0, tm * 0.04, ra.y / 34.0)).x;
                float curtain = broad * 0.78 + streak * 0.3 - 0.04;
                float shafts = smoothstep(mix(0.35, 0.2, sn), 0.75, curtain * 0.7 + c.precip * 0.4);
                // Light rain from a high base dries out before it reaches the ground (virga): how far below the base
                // it gets, more the heavier it is.
                float reach = c.base * 0.4 + 4000.0 * c.precip + 3000.0 * c.storm;
                float lands = smoothstep(c.base - reach - 150.0, c.base - reach + 150.0, alt);
                // heavier rain is thicker than its share: a downpour's core goes dark and solid, a sprinkle stays thin
                float r = c.precip * (0.5 + 0.9 * c.precip) * shafts * 0.0016 * (1.0 + 2.0 * c.storm)
                    * (1.0 - smoothstep(c.base - 200.0, c.base + 10.0, alt)) * (1.0 + 1.5 * sn) * lands;
                out_.rain += r * step_;
                float rn = r * smoothstep(150.0, 600.0, t);
                if (rn > 0.0) {
                    // in the shadow of the cloud it falls from: a heavy cloud's rain (or snow) hangs grey under it,
                    // darkest in a storm's core; a thin shower's stays pale
                    float shade = 1.0 - 0.65 * c.cov * smoothstep(300.0, 4500.0, c.top - c.base);
                    // (the sun reaches it only round the cloud's edges)
                    float sun = shade * shade * (1.0 - c.cov);
                    vec3 wet = lt.amb * 0.9 * shade * (1.0 - 0.5 * c.storm) + lt.gnd_light * hg(mu, 0.6) * 0.25 * sun;
                    vec3 flake = lt.amb * 1.15 * shade * (1.0 - 0.4 * c.storm) + lt.gnd_light * (hg(mu, 0.3) * 0.35 + 0.1) * sun;
                    vec3 rcol = mix(wet, flake, sn) + vec3(0.75, 0.8, 1.0) * flash_at(p) * 0.3;
                    lc = (lc * sig + rcol * rn) / (sig + rn);
                    sig += rn;
                }
            }
            if (sig > 0.0) {
                float ex = exp(-sig * step_);
                float add = out_.tr * (1.0 - ex);
                out_.col += add * lc;
                wsum += add;
                dsum += add * t;
                out_.tr *= ex;
            }
            t += step_;
        }
    }
    // the high layer: anvils spreading off storm tops, cirrus ahead of fronts
    if (rd.y > -0.02 && out_.tr > 0.01) {
        float high_y = clamp(tailf(11u), 5000.0, 14000.0);
        float th = crossings(ro.y, rd.y, k, high_y).x;
        {
            if (th > 0.0 && th < min(tscene, 2.4e5)) {
                vec3 p = ro + rd * th;
                Cell c = grid(p.xz);
                if (c.high > 0.01) {
                    vec2 air = p.xz - dr.xz;
                    vec2 w = normalize(wv + vec2(1.0e-4, 0.0));
                    float along = dot(air, w);
                    float across = dot(air, vec2(-w.y, w.x));
                    // cirrus: streaks drawn out along the wind; an anvil: a broad, dense sheet
                    float sheet = max(c.storm, smoothstep(0.55, 0.95, c.high));
                    // (two fixed stretches blended: a stretch that changed from place to place would wind the noise
                    // into rings)
                    float cirrus = vol(vec3(along / 900.0, tm * 0.0032, across / 260.0)).x * 0.7
                        + vol(vec3(along / 220.0, 7.0, across / 75.0)).y * 0.3;
                    float flat_ = vol(vec3(along / 900.0, 11.0 + tm * 0.0032, across / 760.0)).x * 0.75
                        + vol(vec3(along / 140.0, 19.0, across / 120.0)).y * 0.25;
                    float n = mix(cirrus, flat_, sheet);
                    float a = clamp((n - (1.0 - c.high)) * mix(2.4, 4.0, sheet), 0.0, 1.0) * mix(0.55, 0.95, sheet);
                    // seen from beneath, an anvil is a grey ceiling; its sunlit edges and top are bright
                    float under = ro.y < high_y ? 1.0 - 0.75 * sheet : 1.0;
                    vec3 hc = lt.hi * (hg(mu, 0.6) * 1.6 + 0.08 + 0.06 * sheet) * under + lt.amb * mix(0.9, 0.5, sheet * (1.0 - under))
                        + vec3(0.75, 0.8, 1.0) * flash_at(p) * 0.4;
                    float add = out_.tr * a;
                    out_.col += add * hc;
                    wsum += add;
                    dsum += add * th;
                    out_.tr *= 1.0 - a;
                }
            }
        }
    }
    out_.depth = wsum > 1.0e-4 ? dsum / max(wsum, 1.0e-6) : 0.0;
    return out_;
}

// What gets through to the ground at `g` of the sunlight, past the clouds.
float sun_through(vec3 g, Lights lt) {
    vec3 s = lt.sun;
    if (s.y < 0.02) {
        return 1.0;
    }
    Cell c0 = grid(g.xz);
    float ym0 = c0.base + (c0.top - c0.base) * 0.3;
    if (g.y > ym0) {
        return 1.0;
    }
    // the cloud above, towards the sun
    vec3 q0 = g + s * (ym0 - g.y) / s.y;
    Cell c = grid(q0.xz);
    float ym = c.base + min(c.top - c.base, 3000.0) * 0.3;
    vec3 q = g + s * (ym - g.y) / s.y;
    float d = density(c, q - drift3(), ym, false);
    float thick = min(c.top - c.base, 2500.0);
    float tau = d * SIGMA * thick * 0.3 / max(s.y, 0.2) + c.cov * max(c.layered, c.storm) * 3.0;
    return exp(-tau);
}
// The ground in the clouds' shade keeps the sky's light: about half.
float shadow(vec3 g, Lights lt) {
    float day = smoothstep(0.02, 0.2, lt.sun.y);
    Cell c = grid(g.xz);
    float wet = 1.0 - 0.12 * c.precip - 0.1 * c.storm;
    return mix(1.0, 0.5 + 0.5 * sun_through(g, lt), day) * wet;
}

// The land's valley floors (src/land.rs): present only with the pack's terrain mod.
bool floors_live() {
    return FLOORS_AT + 8u + uint(FLOOR_N * FLOOR_N) <= mod_data_length() && mod_word(FLOORS_AT + 3u) == uint(FLOOR_N);
}
float floorf(uint k) {
    return uintBitsToFloat(mod_word(FLOORS_AT + k));
}
struct Floor {
    // the floor (y), how deep the fog over it may lie, its mist and sea-fog weights, and whether the land is known here
    float y;
    float depth;
    float mist;
    float sea;
    float known;
};
vec4 unpack_floor(uint w);
vec4 floor_cell(int i, int j) {
    if (i < 0 || j < 0 || i >= FLOOR_N || j >= FLOOR_N) {
        return vec4(0.0);
    }
    return unpack_floor(mod_word(FLOORS_AT + 8u + uint(j * FLOOR_N + i)));
}
vec4 unpack_floor(uint w) {
    return vec4(float(w & 0xfffu) - 64.0, float((w >> 12u) & 0xffu), float((w >> 20u) & 63u) / 63.0, float(w >> 26u) / 63.0);
}
float floor_known(int i, int j) {
    if (i < 0 || j < 0 || i >= FLOOR_N || j >= FLOOR_N) {
        return 0.0;
    }
    return mod_word(FLOORS_AT + 8u + uint(j * FLOOR_N + i)) != 0u ? 1.0 : 0.0;
}
Floor floor_at(vec2 xz) {
    // (uint to int keeps the bits, as WGSL's bitcast<i32>)
    vec2 corner = vec2(float(int(mod_word(FLOORS_AT))), float(int(mod_word(FLOORS_AT + 1u))));
    vec2 g = (xz - corner) / float(mod_word(FLOORS_AT + 2u)) - 0.5;
    vec2 fl = floor(g);
    vec2 f = g - fl;
    ivec2 i = ivec2(fl);
    vec4 w = vec4((1.0 - f.x) * (1.0 - f.y) * floor_known(i.x, i.y), f.x * (1.0 - f.y) * floor_known(i.x + 1, i.y),
        (1.0 - f.x) * f.y * floor_known(i.x, i.y + 1), f.x * f.y * floor_known(i.x + 1, i.y + 1));
    float sum = w.x + w.y + w.z + w.w;
    // (zeroed, as WGSL's `var o: Floor;` is)
    Floor o = Floor(0.0, 0.0, 0.0, 0.0, 0.0);
    if (sum < 0.05) {
        return o;
    }
    vec4 v = (floor_cell(i.x, i.y) * w.x + floor_cell(i.x + 1, i.y) * w.y + floor_cell(i.x, i.y + 1) * w.z
        + floor_cell(i.x + 1, i.y + 1) * w.w) / sum;
    o.y = v.x;
    o.depth = v.y;
    o.mist = v.z;
    o.sea = v.w;
    o.known = smoothstep(0.05, 0.4, sum);
    return o;
}
// How a layer from `bot` to `top` fills height y: soft at its top and its foot.
float layer(float y, float bot, float top) {
    float h = max(top - bot, 1.0);
    return (1.0 - smoothstep(top - min(12.0, 0.45 * h), top, y)) * smoothstep(bot, bot + min(8.0, 0.3 * h), y);
}

// Fog lying in the valleys: morning fog whose top sits above the valley floors and below the hills, gathering in the
// small hours, then rising off the ground and thinning away after sunrise. With the terrain mod's land it lies on the
// land's own floors: level across each valley, deep in the troughs and fjords, a thin ground fog on a plain; low mist
// hangs in the deep troughs and over their water whenever the air is damp, and sea fog rolls in over a cold sea and its
// shore. Without it, a layer at a fixed height.
// (GLSL: WGSL's `all` is `all_`, a built-in's name in GLSL)
vec4 valley_fog(vec3 ro, vec3 rd, float tscene, float jit, Lights lt) {
    float amt = fog_amount();
    bool land = floors_live();
    float sea_amt = 0.0;
    float mist_amt = 0.0;
    float top = 0.0;
    float bot = 0.0;
    float lift = P(3u).x;
    if (land) {
        sea_amt = floorf(4u);
        mist_amt = floorf(5u);
        top = max(floorf(6u) + lift * 16.0, sea_amt > 0.004 ? 100.0 : 0.0);
        bot = min(floorf(7u), sea_amt > 0.004 ? 57.0 : 1.0e4);
    } else {
        top = 80.0 + lift * 16.0;
        bot = 20.0 + lift * lift * 72.0;
    }
    if (amt + sea_amt + mist_amt < 0.004 || top <= bot) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    float t0 = 0.0;
    float t1 = min(tscene, 3600.0);
    if (abs(rd.y) > 1.0e-4) {
        float ta = (bot - ro.y) / rd.y;
        float tb = (top - ro.y) / rd.y;
        t0 = max(t0, min(ta, tb));
        t1 = min(t1, max(ta, tb));
    } else if (ro.y < bot || ro.y > top) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    if (t1 <= t0) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    int n = quality() == 0u ? 10 : ((quality() == 2u && land) ? 20 : 14);
    float dt = (t1 - t0) / float(n);
    float mu = dot(rd, lt.dir);
    vec3 light = lt.amb * 1.1 + lt.gnd_light * (0.03 + hg(mu, 0.55) * 0.6) * 0.8;
    // (sea fog is whiter, lit from above by a sky it barely hides)
    vec3 sea_light = lt.amb * 1.3 + lt.gnd_light * (0.05 + hg(mu, 0.6) * 0.55) * 0.85;
    vec3 dr = drift3() * 0.375;
    float tm = wtime();
    float thin = pow(1.0 - lift, 1.6);
    vec3 col = vec3(0.0);
    float tr = 1.0;
    for (int i = 0; i < n; i += 1) {
        float t = t0 + (float(i) + jit) * dt;
        vec3 p = ro + rd * t;
        vec3 air = p - dr;
        float w = vol(vec3(air.x / 8.0, p.y / 3.0 + tm * 0.0128, air.z / 8.0)).y;
        float dens = 0.0;
        float sea_d = 0.0;
        if (land) {
            Floor f = floor_at(p.xz);
            if (f.known <= 0.0) {
                continue;
            }
            if (amt > 0.004) {
                Cell c = grid(p.xz);
                float ftop = f.y + max(f.depth, 4.0) + lift * 16.0;
                float fbot = f.y - 3.0 + lift * lift * f.depth * 0.9;
                dens += amt * c.fog * layer(p.y, fbot, ftop) * (0.35 + 1.3 * w) * 0.028 * thin;
            }
            if (mist_amt > 0.004 && f.mist > 0.0) {
                float mtop = f.y + 4.0 + 0.5 * min(f.depth, 40.0);
                dens += mist_amt * f.mist * layer(p.y, f.y - 4.0, mtop) * (0.3 + 1.2 * w) * 0.014;
            }
            if (sea_amt > 0.004 && f.sea > 0.0) {
                // rolling banks, some tens of blocks across
                float b = vol(vec3(air.x / 36.0, p.y / 9.0 + tm * 0.006, air.z / 36.0)).x;
                float stop = 92.0 + 8.0 * b;
                sea_d = sea_amt * f.sea * layer(p.y, 57.0, stop) * (0.25 + 1.4 * b * b) * (0.6 + 0.6 * w) * 0.03;
            }
            dens *= f.known;
            sea_d *= f.known;
        } else {
            Cell c = grid(p.xz);
            if (c.fog < 0.01) {
                continue;
            }
            dens = amt * c.fog * layer(p.y, bot, top) * (0.35 + 1.3 * w) * 0.028 * thin;
        }
        float all_ = dens + sea_d;
        if (all_ < 1.0e-5) {
            continue;
        }
        float a = 1.0 - exp(-all_ * dt);
        col += tr * a * mix(light, sea_light, sea_d / all_);
        tr *= 1.0 - a;
        if (tr < 0.02) {
            break;
        }
    }
    return vec4(col, tr);
}

// The rainbow: sunlight turned back by the raindrops of a passing shower, at 42 degrees round the point opposite the
// sun (red outside), with a fainter second bow at 51 (red inside) and the sky brighter within the first.
vec3 bow_colour(float x) {
    // 0 violet .. 1 red
    // (pow of a negative base, as in the WGSL: undefined in both languages; kept as it is)
    float r = max(1.0 - pow((x - 0.85) / 0.32, 2.0), 0.0);
    float g = max(1.0 - pow((x - 0.52) / 0.28, 2.0), 0.0);
    float b = max(1.0 - pow((x - 0.18) / 0.3, 2.0), 0.0);
    return vec3(r + 0.35 * b * smoothstep(0.2, 0.0, x), g, b);
}
// The bows at `ang` degrees from the point opposite the light.
vec3 bows(float ang) {
    float p1 = (ang - 40.6) / 1.8;
    float p2 = (53.4 - ang) / 3.0;
    vec3 c = vec3(0.0);
    if (p1 > -0.1 && p1 < 1.1) {
        c += bow_colour(p1) * smoothstep(-0.1, 0.1, p1) * (1.0 - smoothstep(0.9, 1.1, p1));
    }
    if (p2 > -0.1 && p2 < 1.1) {
        c += bow_colour(p2) * 0.2 * smoothstep(-0.1, 0.1, p2) * (1.0 - smoothstep(0.9, 1.1, p2));
    }
    c += vec3(0.08) * smoothstep(30.0, 40.0, ang) * (1.0 - smoothstep(40.0, 41.0, ang));
    return c;
}
vec3 rainbow(vec3 rd, Lights lt, float rain, float sun_t, float ts) {
    float amt = rainbow_amount();
    float up = smoothstep(0.0, 0.06, lt.sun.y) * (1.0 - smoothstep(0.6, 0.75, lt.sun.y));
    if (amt < 0.01 || up <= 0.0) {
        return vec3(0.0);
    }
    vec3 c = bows(degrees(acos(clamp(dot(rd, -lt.sun), -1.0, 1.0))));
    // the drops between the eye and the ground in front: few, against nearby land
    float drops = max(1.0 - exp(-rain * 2.0), 0.45) * (1.0 - exp(-min(ts, 1.0e5) / 2500.0));
    return c * lt.gnd_light * amt * up * sun_t * drops * 0.14;
}

// The land and sea beyond the world's edge, `t` away: dark, blue-grey (mostly sea and forest seen from far), lit by
// the sun and the moon through the air and by the sky.
vec3 distant_land(float alt, vec3 rd, float t, Lights lt) {
    vec3 p = vec3(0.0, R_PLANET + max(alt, 1.0), 0.0) + rd * min(t, 2.0e4);
    vec3 n = normalize(p);
    vec3 sun = lt.sun;
    vec3 lit = light_trans(p, sun, lt.haze) * max(dot(n, sun), 0.0) + light_trans(p, -sun, lt.haze) * max(dot(n, -sun), 0.0) * moon_e();
    return vec3(0.05, 0.065, 0.08) / PI * lit + lt.amb * 0.09;
}

// ---- waterfalls ----

struct Fall {
    // the plunge point, on the pool's surface
    vec3 p;
    float drop;
    float width;
    float power;
    float seed;
};
uint fall_count() {
    if (FALLS_AT + 4u + MAX_FALLS * 8u > mod_data_length()) {
        return 0u;
    }
    return min(mod_word(FALLS_AT), MAX_FALLS);
}
Fall fall_at(uint i) {
    uint k = FALLS_AT + 4u + i * 8u;
    Fall f;
    f.p = vec3(uintBitsToFloat(mod_word(k)), uintBitsToFloat(mod_word(k + 1u)), uintBitsToFloat(mod_word(k + 2u)));
    f.drop = uintBitsToFloat(mod_word(k + 3u));
    f.width = uintBitsToFloat(mod_word(k + 4u));
    f.power = uintBitsToFloat(mod_word(k + 5u));
    f.seed = uintBitsToFloat(mod_word(k + 6u));
    return f;
}
// The spray of one fall at `q` (from its plunge point), `r` across: a cloud of fine drops boiling up off the pool where
// the water strikes it, rolling outwards and upwards and climbing the fall's foot. As the clouds are drawn: billows a
// few blocks across, the more of them the nearer the foot, their edges eaten into wisps.
float spray(Fall f, vec3 q, float r, float tm) {
    float h = q.y / r;
    if (h < -0.05 || h > 1.5) {
        return 0.0;
    }
    float rh = length(q.xz) / r;
    // where the spray reaches: a cloud over the pool, thinning upwards, and a sheath round the foot of the fall
    float k = length(q.xz) / (1.2 + 0.5 * f.width);
    float reach = exp(-rh * rh * 2.0) * exp(-max(h, 0.0) * 2.0) + 0.8 * exp(-k * k) * exp(-max(q.y, 0.0) / (1.5 + 0.3 * f.drop));
    if (reach < 0.02) {
        return 0.0;
    }
    // boiling up and out from the foot
    float rise = tm * (0.7 + 0.03 * f.drop);
    float spread = 1.0 / (1.0 + 0.3 * max(h, 0.0));
    vec3 p = vec3(q.x * spread, q.y - rise, q.z * spread) + vec3(f.seed * 2.9, 0.0, f.seed * 1.7);
    vec4 sh = vol(p / 0.8);
    float base = clamp(remap(sh.x, sh.y - 1.0, 1.0, 0.0, 1.0), 0.0, 1.0);
    // (no stray puffs far out: the cloud holds together round the foot)
    float thr = 1.0 - 1.05 * sqrt(min(reach, 1.0));
    float d = clamp(remap(base, thr, 1.0, 0.0, 1.0), 0.0, 1.0) * smoothstep(0.03, 0.15, reach);
    if (d > 0.0) {
        vec4 dn = vol(p / 0.3 + vec3(0.0, tm * 0.6, 0.0));
        float fbm = dn.y * 0.625 + dn.z * 0.25 + dn.w * 0.125;
        d = clamp(remap(d, fbm * 0.45, 1.0, 0.0, 1.0), 0.0, 1.0);
    }
    return (d + 0.15 * reach) * smoothstep(-0.05, 0.1, h) * f.power;
}
// The mist of the falls near enough to see: light laid over the world (rgb) and what shows through (a). In sunlight
// from behind you, a bow in the spray at 42 degrees round your shadow's head.
vec4 falls_mist(vec3 ro, vec3 rd, float tscene, float jit, Lights lt) {
    uint nf = fall_count();
    if (nf == 0u) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    float tm = FrameTime.x;
    float mu = dot(rd, lt.dir);
    // drops scatter forward strongly; many scatterings flatten that
    vec3 lit = lt.gnd_light * lt.sun_cam;
    vec3 light = lt.amb * 1.1 + lt.bounce + lit * (hg(mu, 0.72) * 0.45 + hg(mu, -0.15) * 0.35 + 0.05);
    // (by sunlight only: a moonbow is too faint to show its colours)
    vec3 bow = bows(degrees(acos(clamp(-mu, -1.0, 1.0)))) * lit * smoothstep(-0.02, 0.08, lt.sun.y) * 0.65;
    uint q = quality();
    int steps = q == 0u ? 14 : (q == 2u ? 32 : 24);
    vec3 col = vec3(0.0);
    float tr = 1.0;
    for (uint i = 0u; i < nf; i += 1u) {
        Fall f = fall_at(i);
        // a small fall's spray stays round its foot; a big one's billows up and out
        float r = clamp(1.5 + 0.3 * f.drop + 0.5 * f.width, 2.5, 22.0);
        // a sphere round the cloud
        vec3 c = f.p + vec3(0.0, r * 0.5, 0.0);
        float rad = r * 1.6;
        vec3 oc = ro - c;
        if (dot(oc, oc) > 400.0 * 400.0) {
            continue;
        }
        float b = dot(oc, rd);
        float disc = b * b - (dot(oc, oc) - rad * rad);
        if (disc <= 0.0) {
            continue;
        }
        float sq = sqrt(disc);
        float t0 = max(-b - sq, 0.0);
        float t1 = min(-b + sq, tscene);
        if (t1 <= t0) {
            continue;
        }
        float dt = (t1 - t0) / float(steps);
        for (int s = 0; s < steps; s += 1) {
            float t = t0 + (float(s) + jit) * dt;
            float d = spray(f, ro + rd * t - f.p, r, tm);
            if (d < 1.0e-3) {
                continue;
            }
            float a = 1.0 - exp(-d * 0.3 * dt);
            // (the bow shows in the billows, not in the thin haze round them)
            col += tr * a * (light + bow * smoothstep(0.08, 0.45, d / max(f.power, 0.1)));
            tr *= 1.0 - a;
        }
        if (tr < 0.02) {
            break;
        }
    }
    return vec4(col, tr);
}

// ---- the steam of hot ground (with the terrain mod: its geothermal sites) ----

struct Vent {
    vec3 p;
    float size;
    uint kind;
    float power;
    float seed;
    uint site;
};
uint vent_count() {
    if (VENTS_AT + 4u + MAX_VENTS * 8u > mod_data_length()) {
        return 0u;
    }
    return min(mod_word(VENTS_AT), MAX_VENTS);
}
Vent vent_at(uint i) {
    uint k = VENTS_AT + 4u + i * 8u;
    Vent v;
    v.p = vec3(uintBitsToFloat(mod_word(k)), uintBitsToFloat(mod_word(k + 1u)), uintBitsToFloat(mod_word(k + 2u)));
    v.size = uintBitsToFloat(mod_word(k + 3u));
    v.kind = uint(uintBitsToFloat(mod_word(k + 4u)));
    v.power = uintBitsToFloat(mod_word(k + 5u));
    v.seed = uintBitsToFloat(mod_word(k + 6u));
    v.site = uint(uintBitsToFloat(mod_word(k + 7u)));
    return v;
}
// A plume's shape: how high it climbs, how wide it starts, how thick it is. A spring's pool smokes; a steam vent
// roars a column; a fissure breathes a wall of it; a geyser steams between its eruptions and shoots a tall white
// column in them. The Dead Sea's salt pans hardly steam at all.
vec3 plume_form(Vent v) {
    float h = 10.0 + 0.6 * min(v.size, 30.0);
    float r0 = clamp(0.35 * v.size, 1.0, 9.0);
    float thick = 0.6;
    if (v.kind == 1u) {
        h = 14.0 + v.power * (45.0 + 0.8 * min(v.size, 20.0));
        r0 = clamp(0.25 * v.size, 1.0, 4.0) * (1.0 + 0.4 * v.power);
        thick = 0.5 + 1.6 * v.power;
    } else if (v.kind == 2u) {
        h = 26.0 + 1.5 * min(v.size, 20.0);
        r0 = clamp(0.5 * v.size, 1.2, 10.0);
        thick = 0.9;
    } else if (v.kind == 3u) {
        h = 14.0;
        r0 = clamp(0.2 * v.size, 2.0, 12.0);
        thick = 0.55;
    }
    if (v.site == 2u) {
        thick *= 0.2;
    }
    return vec3(h, r0, thick);
}
// The steam at `q` (from the vent), bent downwind as it climbs and spreading, its billows rolling upwards.
float plume(Vent v, vec3 form, vec3 q, vec2 wind, float lean, float tm) {
    float H = form.x;
    float h = q.y;
    if (h < -2.0 || h > H * 1.4) {
        return 0.0;
    }
    float hn = max(h, 0.0) / H;
    vec2 off = wind * lean * max(h, 0.0) * (0.35 + 0.65 * hn);
    float r = form.y + 0.28 * max(h, 0.0) * (1.0 + 0.5 * lean);
    vec2 dxz = q.xz - off;
    float rr = length(dxz) / r;
    float reach = exp(-rr * rr * 1.6) * (1.0 - smoothstep(0.55, 1.35, hn)) * smoothstep(-2.0, 0.5, h);
    if (reach < 0.02) {
        return 0.0;
    }
    float rise = tm * (1.4 + 0.08 * H * (v.kind == 1u ? 1.0 : 0.4));
    float sc = 1.6 + 0.06 * H;
    vec3 pn = vec3(dxz.x, h - rise, dxz.y) / sc + vec3(v.seed * 3.1, 0.0, v.seed * 1.9);
    vec4 sh = vol(pn);
    float base = clamp(remap(sh.x, sh.y - 1.0, 1.0, 0.0, 1.0), 0.0, 1.0);
    float thr = 1.0 - 1.1 * sqrt(min(reach, 1.0));
    float d = clamp(remap(base, thr, 1.0, 0.0, 1.0), 0.0, 1.0);
    return (d + 0.1 * reach) * form.z;
}
// The steam of the vents near enough to see (to some kilometres off: the plumes tell where a site is from far away),
// as light over the world (rgb) and what shows through (a). Cold damp air shows more of it.
vec4 steam_plumes(vec3 ro, vec3 rd, float tscene, float jit, Lights lt, Cell here) {
    uint nv = vent_count();
    if (nv == 0u) {
        return vec4(0.0, 0.0, 0.0, 1.0);
    }
    float tm = FrameTime.x;
    float mu = dot(rd, lt.dir);
    vec3 lit = lt.gnd_light * lt.sun_cam;
    vec3 light = lt.amb * 1.25 + lt.bounce + lit * (hg(mu, 0.6) * 0.5 + hg(mu, -0.2) * 0.25 + 0.1);
    vec2 wv = wind_vec();
    float ws = length(wv);
    vec2 wind = ws > 1.0e-3 ? wv / max(ws, 1.0e-3) : vec2(1.0, 0.0);
    float lean = clamp(ws / 3.0, 0.12, 3.0);
    float shows = (0.55 + 0.6 * (1.0 - smoothstep(0.35, 0.9, here.warm))) * (0.8 + 0.4 * here.hum);
    uint q = quality();
    int steps = q == 0u ? 9 : (q == 2u ? 20 : 14);
    vec3 col = vec3(0.0);
    float tr = 1.0;
    for (uint i = 0u; i < nv; i += 1u) {
        Vent v = vent_at(i);
        vec3 form = plume_form(v);
        if (form.z < 0.01) {
            continue;
        }
        // a sphere round the plume, bent over in the wind
        float H = form.x * 1.4;
        vec3 c = v.p + vec3(wind * lean * H * 0.4, H * 0.5).xzy;
        float rad = H * 0.55 + form.y + 0.28 * H * (1.0 + 0.5 * lean) + lean * H * 0.4;
        vec3 oc = ro - c;
        if (dot(oc, oc) > 4500.0 * 4500.0) {
            continue;
        }
        float b = dot(oc, rd);
        float disc = b * b - (dot(oc, oc) - rad * rad);
        if (disc <= 0.0) {
            continue;
        }
        float sq = sqrt(disc);
        float t0 = max(-b - sq, 0.0);
        float t1 = min(-b + sq, tscene);
        if (t1 <= t0) {
            continue;
        }
        float dt = (t1 - t0) / float(steps);
        for (int s = 0; s < steps; s += 1) {
            float t = t0 + (float(s) + jit) * dt;
            float d = plume(v, form, ro + rd * t - v.p, wind, lean, tm) * shows;
            if (d < 1.0e-3) {
                continue;
            }
            float a = 1.0 - exp(-d * 0.22 * dt);
            col += tr * a * light;
            tr *= 1.0 - a;
        }
        if (tr < 0.02) {
            break;
        }
    }
    return vec4(col, tr);
}

// (ray_dir: in skies_common.glsl)

struct Half {
    // (locations 0 and 1: halfPicture, halfExtra)
    vec4 color;
    vec4 extra;
};

// Everything the half-size stage draws for one pixel: the light laid over the world, what shows through of the sky's
// lights (colour.a) and of the world (extra.yzw). `uv` is WGSL's (0,0 top left).
Half shade(vec2 uv, float depth, float jit) {
    vec3 ro = FrameCameraPosition.xyz;
    vec3 rd = ray_dir(uv);
    bool sky = is_sky(depth);
    float ts = 1.0e9;
    float ld = SKY_LD;
    if (!sky) {
        ts = length(world_offset(uv, depth));
        ld = linear_depth(depth);
    }
    Cell here = grid(ro.xz);
    Lights lt = lights(ro, here);
    Clouds cl = clouds(ro, rd, ts, jit, lt);
    uint q = quality();
    int n = q == 0u ? 10 : (q == 2u ? 18 : 14);
    // (the clouds hazed as if a little nearer than they are: in a game's view the distant storms should still tell)
    Air air = atmosphere(ro.y, rd, cl.depth * 0.65, ts, lt.haze, n, vec2(0.12 + 0.88 * lt.sun_cam, here.base));
    // the light of the clouds, reddened and hazed by the air between, then the air beyond them
    vec3 add = air.sa + air.ta * cl.col + cl.tr * (air.sb - air.sa);
    vec3 through = cl.tr * air.tb;
    float fade = 1.0;
    if (!sky) {
        // the world's far edge melts into the land and sky beyond it. Over the last tenth of the distance (4 to 64
        // blocks), as vanilla's own fog does: Horizon's far terrain let it start at 0.8 of the way, which on Java hid
        // a fifth of what the game draws (land 130 blocks off at a render distance of 10). Over Distant Horizons'
        // land, the last quarter of its reach (FrameCameraRest.w, the stretch in blocks): its coarsest land, whose
        // lit tops ended crisp against the night sky as a flickering light line along the far hills while DH's own
        // fog (off while the sky draws its own) no longer hid them.
        float dh = length((rd * ts).xz);
        float z = FrameViewParams.z;
        fade = smoothstep(z - FrameCameraRest.w, z, dh);
        through *= (1.0 - fade) * shadow(ro + rd * ts, lt);
    }
    // the faint glow of the night sky itself (airglow and starlight), dimmed towards the horizon by the air
    vec3 beyond = air.s - air.sb + vec3(0.00012, 0.00016, 0.00032) * luminance(air.t) * (air.ground > 0.0 ? 0.0 : 1.0);
    if (air.ground > 0.0) {
        // Past the drawn world, below the horizon: no land is known there (on Horizon the far terrain always filled
        // it). It carries on as distant land and sea seen through the air: never nearer than the world's edge (nor
        // than 4 km: whatever lies past the edge, it is seen from far), at the
        // distance a plane at sea level would be in this direction, so the air thickens to the sky's own horizon
        // colour at the horizon line (blue-grey on a clear day, grey under a deck, dark at night).
        float z = FrameViewParams.z;
        float above = max(ro.y - 63.0, 40.0);
        float dist = max(above / max(-rd.y, 1.0e-5), max(z, 4000.0));
        vec3 level = normalize(vec3(rd.x, 0.0, rd.z) + vec3(0.0, 1.0e-4, 0.0));
        Air hz = atmosphere(ro.y, level, 0.0, dist, lt.haze, 4, vec2(0.12 + 0.88 * lt.sun_cam, here.base));
        // toward the horizon line the far world's own haze takes over: the air all the way out, as the sky has it
        vec3 seen = hz.sb + hz.tb * distant_land(ro.y, rd, dist, lt);
        beyond = mix(seen, hz.s, exp(rd.y / 0.07)) - air.sb;
    }
    add += cl.tr * beyond * fade;
    vec4 fg = valley_fog(ro, rd, ts, jit, lt);
    add = fg.rgb + fg.a * add;
    through *= fg.a;
    add += rainbow(rd, lt, cl.rain, lt.sun_cam, ts) * fg.a;
    // the steam of hot ground, then the mist of waterfalls, close by and so in front of the rest
    vec4 st = steam_plumes(ro, rd, ts, jit, lt, here);
    add = st.rgb + st.a * add;
    through *= st.a;
    vec4 ms = falls_mist(ro, rd, ts, jit, lt);
    add = ms.rgb + ms.a * add;
    through *= ms.a;
    float exposure = EXPOSURE * lt.adapt;
    vec3 col = aces(add * exposure);
    float shows = 0.0;
    if (sky && air.ground < 0.0) {
        shows = cl.tr * fg.a * st.a * ms.a * luminance(air.t);
    }
    if (sky) {
        through = vec3(0.0);
    }
    return Half(vec4(col, shows), vec4(ld, through));
}

// ---- the stage ----

// fs_half. Pixels here are GL's (gl_FragCoord and texelFetch, 0,0 at the bottom left: WGSL's in.position and
// textureLoad count from the top), the same way in this stage, in the join and in the world's depth, so the two by two
// each half-size pixel stands for and the join's reading of it agree. The pixel picked is turned into WGSL's uv (y
// flipped) for shade. (The checkerboard and the dither, ign, run on GL's pixels: the same patterns, upside down.)
void main() {
    ivec2 hp = ivec2(gl_FragCoord.xy);
    ivec2 res = ivec2(FrameResolution.xy);
    ivec2 base = hp * 2;
    // the nearest and the farthest of each two by two, alternately, so both sides of an edge are drawn
    bool near = ((hp.x + hp.y) & 1) == 0;
    ivec2 best = min(base, res - 1);
    float bd = texelFetch(DepthSampler, best, 0).r;
    for (int k = 1; k < 4; k += 1) {
        ivec2 q = min(base + ivec2(k & 1, k >> 1), res - 1);
        float d = texelFetch(DepthSampler, q, 0).r;
        if ((near && d > bd) || (!near && d < bd)) {
            bd = d;
            best = q;
        }
    }
    // (GL's pixel centre as a uv from the bottom, then WGSL's from the top)
    vec2 up = (vec2(best) + 0.5) * FrameResolution.zw;
    vec2 uv = vec2(up.x, 1.0 - up.y);
    Half o = shade(uv, bd, ign(gl_FragCoord.xy));
    halfPicture = o.color;
    halfExtra = o.extra;
}
