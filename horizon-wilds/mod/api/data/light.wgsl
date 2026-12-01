// The light on each plant's ground, read once a frame for every plant (not once for every corner of it, as before),
// and kept between frames. A plant has no light of its own to go by, so it takes the light falling on the ground it
// stands on: the picture there divided by what that ground looks like in plain light (flora.wgsl).
//
// What the picture shows round a plant's foot moves: the game's own grass waving in front of it (a shader pack waves
// it), a leaf, a mob. Read at a few points, as before, that came straight through as the plant's colour flickering
// while things swayed. So the ground is read at twelve points in three rings, a point is used only where the ground
// itself is what is seen (nothing standing in front of it), the brightest and darkest readings are let go (a flower,
// a shadow's edge), the light's colour is kept near white (a sunset or a torch tints it, a red poppy doesn't), and the
// reading is eased in over a few frames.
@group(0) @binding(4) var<storage, read> plants: array<u32>;
// rgb: the light on the plant's ground; w: 1 read, 0.25 a guess (none of its ground seen yet), 0 nothing yet
@group(0) @binding(5) var<storage, read_write> lights: array<vec4<f32>>;

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.3, 0.6, 0.1));
}

@compute @workgroup_size(64) fn cs_main(@builtin(global_invocation_id) id: vec3<u32>) {
    let i = id.x;
    if i >= u32(g.extra.x) {
        return;
    }
    // (render.rs's Plant: at, 4 floats; tint and ground, 4 bytes each; more, 4 floats)
    let b = i * 10u;
    let at = vec4<f32>(bitcast<f32>(plants[b]), bitcast<f32>(plants[b + 1u]), bitcast<f32>(plants[b + 2u]), bitcast<f32>(plants[b + 3u]));
    let ground = max(unpack4x8unorm(plants[b + 5u]).rgb, vec3<f32>(0.04));
    let foot = g.anchor.xyz + at.xyz;
    let far = length(foot);
    let before = lights[i];
    // (out of reach: not drawn)
    if far > g.player.w + 2.0 {
        return;
    }
    var ring = array<vec2<f32>, 12>(
        vec2<f32>(0.25, 0.0), vec2<f32>(0.0, 0.25), vec2<f32>(-0.25, 0.0), vec2<f32>(0.0, -0.25),
        vec2<f32>(0.42, 0.42), vec2<f32>(-0.42, 0.42), vec2<f32>(-0.42, -0.42), vec2<f32>(0.42, -0.42),
        vec2<f32>(1.3, 0.0), vec2<f32>(0.0, 1.3), vec2<f32>(-1.3, 0.0), vec2<f32>(0.0, -1.3));
    var ratio: array<vec3<f32>, 12>;
    var lum: array<f32, 12>;
    var n = 0u;
    for (var k = 0u; k < 12u; k++) {
        let p = foot + vec3<f32>(ring[k].x, 0.002, ring[k].y);
        let spot = project(p);
        if spot.w <= 0.0 || any(spot.xy <= vec2<f32>(0.0)) || any(spot.xy >= vec2<f32>(1.0)) {
            continue;
        }
        // (the ground itself must be what is seen there: nothing nearer in front of it. The depth's texel is a
        // little off the point, the more so the more glancing the look along the ground: so is the slack.)
        let glance = max(-p.y, 0.05) / max(length(p.xz), 0.05);
        let slack = 0.006 + 0.0015 / max(glance, 0.03);
        let seen = depth_at(spot.xy);
        if seen > spot.z * (1.0 + slack) || seen < spot.z * (1.0 - 2.0 * slack) {
            // (something in front of it, or no ground there: the land drops away past an edge)
            continue;
        }
        let r = textureSampleLevel(scene, scene_sampler, spot.xy, 0.0).rgb / ground;
        ratio[n] = r;
        lum[n] = luma(r);
        n++;
    }
    if n == 0u {
        if before.w > 0.5 {
            // (a reading of its own already: kept until its ground shows again)
            return;
        }
        // none of its ground in view, and nothing read yet: the picture straight behind it is the best guess, its
        // brightness only and kept modest, marked a guess so the first real reading takes its place outright
        let here = project(foot + vec3<f32>(0.0, 0.3 * at.w, 0.0));
        let behind = textureSampleLevel(scene, scene_sampler, clamp(here.xy, vec2<f32>(0.0), vec2<f32>(1.0)), 0.0).rgb;
        let l = clamp(luma(behind) / max(luma(ground), 0.04), 0.15, 1.2);
        lights[i] = vec4<f32>(vec3<f32>(l), 0.25);
        return;
    }
    // the middle reading, and the mean of those near it
    var sorted = lum;
    for (var a = 1u; a < n; a++) {
        let v = sorted[a];
        var j = a;
        while j > 0u && sorted[j - 1u] > v {
            sorted[j] = sorted[j - 1u];
            j--;
        }
        sorted[j] = v;
    }
    let middle = sorted[n / 2u];
    var sum = vec3<f32>(0.0);
    var kept = 0.0;
    for (var k = 0u; k < n; k++) {
        if lum[k] >= 0.75 * middle && lum[k] <= 1.35 * middle {
            sum += ratio[k];
            kept += 1.0;
        }
    }
    var light = sum / max(kept, 1.0);
    let l = max(luma(light), 0.0001);
    light = clamp(l * clamp(light / l, vec3<f32>(0.75), vec3<f32>(1.3)), vec3<f32>(0.0), vec3<f32>(3.0));
    if before.w > 0.5 {
        light = mix(before.rgb, light, 0.12);
    }
    lights[i] = vec4<f32>(light, 1.0);
}
