// Still water moving: the sea, lakes and ponds drawn again over the game's own water as a surface of their own, a
// grid of half-block cells over the map (water.rs), each corner raised and moved by the waves (data/sea.wgsl):
//
// - the wind's own waves on open water, a handful of trochoids round the way it blows, the higher the harder it
//   blows and the further it has blown over the water (a pond stays nearly still), higher again in a storm;
// - near a shore, the swell coming in: its crests turning to meet the shore, slowing and bunching as the water
//   shallows, rising, steepening and pitching forward until they break, and the white water running on;
// - up a soft shore (sand, gravel, mud), the swash: a sheet of water running up the beach and draining back, its
//   front a line of foam, a lace of foam left on the wet sand as it goes; against a hard one (rock, a bank too high
//   to run up), the swell slamming into it, heaving up its foot and bursting white.
//
// Its colour is the game's own water under each corner (the picture as the world drew it, read where the water lies
// flat), tipped to the light by the waves, so it keeps the game's lighting, its fog and whatever a shader pack made
// of it. Foam is drawn on it in texels sixteen to a block, as the game's textures are, where the waves make it.
// (After water.glsl.)

struct Here {
    // the shore's distance (out on the water above 0), the depth (land: its height over the water), the fetch, how
    // far the open water reaches out to sea
    float s;
    float depth;
    float fetch;
    float open;
    // the way to the shore (x, z), a unit
    vec2 toward;
    // 1 on a beach the swash runs up; 1 on water whose shore is hard (blended over a few blocks); how freely the
    // waves move here (0 at a wall or where nothing is known, rising over a few blocks off it)
    float soft;
    float hard;
    float free;
};
Here here_none() {
    return Here(0.0, 0.0, 0.0, 0.0, vec2(0.0), 0.0, 0.0, 0.0);
}

struct Surface {
    // up, and across (x, z)
    float h;
    vec2 push;
    // the foam on it, 0 to 1; the swash's sheet over the sand, 0 to 1; how wet the sand is, 0 to 1; spray off it,
    // 0 to 1
    float foam;
    float sheet;
    float wet;
    float spray;
    // the wind's waves' own share of `h`, and their slope (x, z), worked out as they are (not from neighbours)
    float wind_h;
    vec2 wind_slope;
};

Here here_at(vec2 u) {
    Here h = here_none();
    vec4 a = smooth_a(u);
    vec4 b = smooth_b(u);
    h.s = a.y;
    h.depth = a.z;
    h.fetch = a.w;
    h.open = max(b.x, 0.0);
    // (the shore's distance falls toward the shore)
    float e = 0.75;
    vec2 grad = vec2(smooth_a(u + vec2(e, 0.0)).y - smooth_a(u - vec2(e, 0.0)).y,
                     smooth_a(u + vec2(0.0, e)).y - smooth_a(u - vec2(0.0, e)).y);
    h.toward = length(grad) > 0.001 ? -normalize(grad) : vec2(0.0, 1.0);
    h.soft = abs(load_b(ivec2(floor(u))).w - SOFT) < 0.5 ? 1.0 : 0.0;
    // (the map's own blend of them: no step where a beach meets a headland)
    h.free = clamp(b.y, 0.0, 1.0);
    h.hard = clamp(b.z, 0.0, 1.0) * (h.s > 0.0 ? 1.0 : 0.0);
    return h;
}

// How hard the swell comes in at the shore here, its height out at sea, its length and its period.
vec3 swell(Here here) {
    float wind = water.wind.z;
    float storm = water.wind.w;
    // (the map's sea, or without it any wide water, a little)
    float strength = max(water.sea.z, 0.45) * smoothstep(14.0, 70.0, here.open);
    float gust = gale();
    float height = (0.08 + 0.18 * wind + 0.32 * storm + 0.18 * gust) * strength;
    // (a storm's swell long and high, its period a deep sea's for its length: slow, heavy)
    float len = 10.0 + 6.0 * storm + 24.0 * gust;
    return vec3(height, len, mix(5.6 - 1.2 * storm, sqrt(TAU * len / 9.8) * 1.2, gust));
}

// The swell's phase at x (columns from the map's corner, in the world's frame for its noise) and the shore's
// distance `s`: it comes in toward the shore (the phase rises as the distance falls), its crests slowing and closing
// up over the last few blocks, and wandering along the shore so no two lines are straight.
float swell_phase(vec2 x, float s, float len, float period) {
    float t = water.sea.w;
    float k = TAU / len;
    float s_pos = max(s, 0.0);
    float bunched = s + 0.8 * 6.0 * (1.0 - exp(-s_pos / 6.0));
    float wander = 1.4 * noise(x / 23.0) + 0.7 * noise(x / 9.0 + 3.1);
    return TAU * t / period + k * bunched + wander * TAU * 0.35;
}

Surface surface_of(vec2 u, Here here, float footprint, bool wind_on);

// The surface at `u` (columns from the map's corner), where a pixel is `footprint` blocks across (0: all of it).
Surface surface_at(vec2 u, Here here, float footprint) {
    return surface_of(u, here, footprint, true);
}
// The same, the wind's waves left out unless `wind`.
Surface surface_of(vec2 u, Here here, float footprint, bool wind_on) {
    Surface out_ = Surface(0.0, vec2(0.0), 0.0, 0.0, 0.0, 0.0, 0.0, vec2(0.0));
    float t = water.sea.w;
    vec2 x = u + water.sea.xy;
    float wind = water.wind.z;
    float storm = water.wind.w;

    // the wind's waves on open water (smaller in the surf, where the swell is the thing)
    if (here.s > 0.0 && wind_on) {
        vec2 sea = wind_sea();
        float height = sea.x * (0.2 + 0.8 * smoothstep(3.0, 48.0, here.fetch))
            * smoothstep(0.0, 2.5, here.s) * (0.45 + 0.55 * smoothstep(2.0, 12.0, here.s)) * here.free;
        WindWaves w = wind_waves(x, height, sea.y, footprint);
        out_.h += w.h;
        out_.wind_h = w.h;
        out_.wind_slope = w.slope;
        out_.push += w.push;
        out_.foam = w.foam * smoothstep(8.0, 30.0, here.fetch);
        out_.spray = w.spray * smoothstep(8.0, 30.0, here.fetch);
    }

    // the swell coming in to the shore
    vec3 sw = swell(here);
    if (sw.x > 0.005 && here.s > -12.0 && here.s < 26.0) {
        float phase = swell_phase(x, here.s, sw.y, sw.z);
        float phi = phase - TAU * floor(phase / TAU);
        // (0 just behind the crest, rising to 1 just in front of it)
        float theta = phi / TAU;
        if (here.s > 0.0) {
            float d = max(here.depth, 0.05);
            // rising as the water shallows; breaking once it is near as high as the water is deep
            float shoal = 1.0 + 1.1 * (1.0 - smoothstep(0.6, 7.0, d));
            // (at most a block and a half from trough to crest before it breaks: the heaviest surf about two at
            // the break; dying away toward a wall)
            float a = min(sw.x * shoal, 0.75) * smoothstep(-0.2, 1.5, here.s) * (1.0 - smoothstep(15.0, 25.0, here.s))
                * here.free;
            float breaking = smoothstep(0.18, 0.45, a / (d + 0.2)) * (1.0 - here.hard);
            // (how much the swell has to break with: a calm sea's low swell lapping, a faint ring against a rock or a
            // wreck awash in it, a thinner line on a beach; a rough one's the whole of it)
            float energy = smoothstep(0.06, 0.32, sw.x);
            // before it breaks: a trochoid, its crest sharpening, then its top pitching forward over its face
            float q = 0.55 + 0.3 * breaking;
            float h = a * cos(phi);
            vec2 push = here.toward * (q * a * sin(phi));
            float lip = pow(max(cos(phi - 0.35), 0.0), 6.0);
            push += here.toward * (breaking * (1.0 - breaking) * 4.0 * a * 0.7 * lip);
            h += breaking * (1.0 - breaking) * 4.0 * a * 0.25 * lip;
            // once broken: a bore, a step of white water running in, falling away behind its front (the front a
            // short slope, not a cliff, so it never folds or shows the cells it lies across)
            float bore_height = min(a, 0.42 * (d + 0.25));
            float rise = smoothstep(0.88, 1.0, theta);
            float behind = exp(-3.2 * theta);
            float bore = bore_height * mix(1.2 * behind - 0.4, 0.8, rise);
            float broken = smoothstep(0.7, 1.0, breaking);
            out_.h += mix(h, bore, broken);
            out_.push += mix(push, here.toward * (bore_height * 0.25 * mix(behind, 1.0, rise)), broken);
            // foam: its crest whitening as it breaks, and the white water behind
            float crest = smoothstep(0.2, 0.7, breaking) * smoothstep(0.86, 1.0, cos(phi - 0.2));
            float white = broken * (0.1 + 0.85 * mix(exp(-3.0 * (1.0 - 0.4 * gale()) * theta), 1.0, rise)) * (0.6 + 0.7 * noise(x / 2.5 + vec2(0.0, t * 0.2)));
            out_.foam = max(out_.foam, max(crest, white) * mix(0.65, 1.0, energy));
            out_.spray = max(out_.spray, gale() * crest * 0.8);
            // in a storm the whole surf churns white, the foam lingering and drifting in
            // (marbled: veins of it netted over darker water, thicker patches here and there, never one sheet)
            vec2 drifting = x + here.toward * t * 0.5;
            float vein = 1.0 - smoothstep(0.0, 0.2, abs(noise(drifting / 3.5) - 0.5));
            float thick = smoothstep(0.5, 0.82, noise(drifting / 1.3 + vec2(t * 0.1, 0.0)));
            float churn = gale() * (1.0 - smoothstep(4.0, 24.0, here.s)) * (0.12 + 0.6 * vein + 0.3 * thick);
            out_.foam = max(out_.foam, churn * 0.62);
            // against a hard shore: the crest arriving heaves the water up its foot and bursts white, the foam
            // spreading back off it and thinning
            // (in a calm, a narrow ring hugging it)
            float foot = here.hard * (1.0 - smoothstep(0.0, mix(1.1, 2.8, energy), here.s));
            float slam = exp(-5.0 * fract(theta + 0.08));
            out_.h += foot * sw.x * 0.5 * slam;
            out_.foam = max(out_.foam, foot * mix(0.45, 1.0, energy) * (1.1 * slam + 0.35 * exp(-1.5 * theta) * (1.0 - smoothstep(0.0, 4.0, here.s))));
        } else if (here.soft > 0.5) {
            // the swash up the beach: the bore reaching the water's edge (the phase there) runs up the sand, slowing,
            // then drains back; the foam on its front, and a lace of it left on the sand as it goes
            float edge = swell_phase(x, 0.0, sw.y, sw.z);
            float th = (edge - TAU * floor(edge / TAU)) / TAU;
            float climb = here.depth;
            // (further in some places than others along the beach)
            float lobes = 0.6 + 0.8 * noise(x / 5.0 + 11.0);
            float reach = ((0.5 + 3.5 * sw.x + 0.4 * storm) * (1.0 - smoothstep(0.0, 0.8, climb)) * lobes + 0.25);
            float front = 0.0;
            if (th < 0.28) {
                front = reach * sin(th / 0.28 * 1.5707963);
            } else {
                front = reach * (1.0 - smoothstep(0.28, 0.78, th));
            }
            float inland = -here.s;
            out_.sheet = 1.0 - smoothstep(front - 0.15, front + 0.02, inland);
            out_.h = 0.025 * out_.sheet;
            float on_front = out_.sheet * smoothstep(front - 0.55, front - 0.05, inland) * (th < 0.28 ? 1.0 : 0.55);
            float lace = (inland < reach ? 1.0 : 0.0) * (1.0 - smoothstep(0.28, 1.0, th)) * 0.5;
            out_.foam = max(on_front, lace * (1.0 - out_.sheet * 0.6));
            out_.wet = (inland < reach + 0.1 ? 1.0 : 0.0) * (1.0 - smoothstep(0.35, 1.0, th));
        }
    }

    // on open water, however calm, the water lapping at a hard shore (rock, a wreck, a raised bank) leaves a narrow
    // line of foam hugging it, broken here and there; not on a pond or a pool, whose still water leaves none
    float lapped = smoothstep(16.0, 48.0, here.open);
    if (here.s > 0.0 && lapped > 0.0) {
        float lapping = here.hard * lapped * (1.0 - smoothstep(0.2, 1.1, here.s)) * (0.46 + 0.08 * wind + 0.14 * noise(x / 1.7 + vec2(t * 0.15, 0.0)));
        out_.foam = max(out_.foam, lapping);
    }

    // the foot of a fall: the water boiling
    vec4 fall = water.fall;
    // (on the water only: not on a bank)
    if (fall.w > 0.0 && here.s > 0.0) {
        vec2 to = (u + water.map.xy) - fall.xz;
        float r = water.more.x;
        float near_ = 1.0 - smoothstep(r * 0.5, r + 2.5, length(to));
        out_.h += near_ * fall.w * 0.08 * (noise(x * 1.7 + vec2(t * 1.3, -t * 0.9)) - 0.5);
        // (its white water churned, drawn as such: the look's `churned`; here only flecks spreading off it)
        out_.foam = max(out_.foam, near_ * fall.w * 0.3);
    }
    return out_;
}


// The still water's surface at `u`, tipped by the waves (from its heights round about: `s` is the surface at `u`
// itself), the small ripples on it, a cat's-paw's ruffle and the rain's rings: xyz the normal, w the cat's-paw.
vec4 still_normal(vec2 u, Here here, Surface s, float footprint) {
    // (the swell and the shore's from the heights round about; the wind's waves' as they are)
    float e = 0.1;
    float hx = surface_of(u + vec2(e, 0.0), here, footprint, false).h;
    float hz = surface_of(u + vec2(0.0, e), here, footprint, false).h;
    float rest = s.h - s.wind_h;
    vec2 slope = vec2(hx - rest, hz - rest) / e + s.wind_slope;
    vec2 x = u + water.sea.xy;
    float paw = catspaw(x) * smoothstep(1.0, 6.0, here.s) * here.free;
    slope += ripple_slope(x, footprint, (0.35 + 1.2 * water.wind.z + 2.2 * paw) * smoothstep(0.0, 1.5, here.s));
    if (look_on()) {
        slope += rain_slope(x, footprint);
    }
    return vec4(normalize(vec3(-slope.x, 1.0, -slope.y)), paw);
}

// How far the moving surface still moves at `u`: all of it near, nothing by the map's edge (past it the water is
// shaded the same, flat: water_look), over a wide band so no line shows where it stops.
float moving_at(vec2 u) {
    // (by the distance from the camera, so it fades the same however the map lies round it as it is made again; and
    // never out to the map's edge)
    float centre = water.map.w * 0.5;
    float from_camera = length(u + water.map.xy);
    float from_centre = length(u - vec2(centre));
    return (1.0 - smoothstep(centre * 0.42, centre * 0.75, from_camera)) * (1.0 - smoothstep(centre * 0.85, centre * 0.95, from_centre));
}

// Whether the moving surface draws the half-block cell whose low corner is `low` (water_sea's grid; water_look draws
// the water it doesn't): where the waves still move, every corner's column known, one of them still water (or a
// beach's swash), and no two of its corners at levels apart (a cell bridging the sea and a fall's or a stream's water
// above it would stand on end; so would one bridging the sea and land carrying a fall's level, a rock in the fall's
// foot).
bool cell_drawn(vec2 low) {
    if (water.more.y < 0.5 || moving_at(low + vec2(0.25)) <= 0.0) {
        return false;
    }
    bool known = true;
    bool any_ = false;
    float lowest = 1.0e9;
    float highest = -1.0e9;
    vec2 corner_cells[4] = vec2[4](vec2(0.0, 0.0), vec2(0.5, 0.0), vec2(0.0, 0.5), vec2(0.5, 0.5));
    for (int c = 0; c < 4; c++) {
        ivec2 t = ivec2(floor(low + corner_cells[c]));
        vec4 a = load_a(t);
        float k = load_b(t).w;
        known = known && a.x > -1000.0;
        bool open = abs(k - STILL) < 0.5 || abs(k - SOFT) < 0.5;
        any_ = any_ || open;
        // (every corner: land's vertex stands at the level of the water nearest it)
        lowest = min(lowest, a.x);
        highest = max(highest, a.x);
    }
    return known && any_ && highest - lowest < 0.5;
}
