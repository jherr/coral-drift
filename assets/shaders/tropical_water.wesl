import bevy_pbr::render::{
    forward_io::{Vertex, VertexOutput, decompress_vertex},
    mesh_functions,
    mesh_view_bindings::view,
    view_transformations::position_world_to_clip,
};

struct WaterUniform {
    // x = elapsed time, y = wind_dir.x, z = wind_dir.y, w = wind_strength
    time_wind: vec4<f32>,
    // xy = boat world XZ, z = boat heading rad, w = boat speed
    boat_info: vec4<f32>,
    // xyz = sun/moon direction (toward light), w = daylight factor (0.18 night .. 1.0 noon)
    sun_dir: vec4<f32>,
    // rgb = linear sun/moon specular tint, w = sunset warmth (0..1)
    sun_color: vec4<f32>,
    // rgb = horizon/sky color
    sky_color: vec4<f32>,
    // xy = island center XZ, z = land_radius, w = shallow_radius
    islands: array<vec4<f32>, 8>,
    // x = seed, y = dock_angle, z = unused, w = unused
    island_meta: array<vec4<f32>, 8>,
};

@group(3) @binding(0) var<uniform> water: WaterUniform;

fn wave_height(p: vec2<f32>, t: f32, wind_dir: vec2<f32>) -> f32 {
    let perp = vec2<f32>(-wind_dir.y, wind_dir.x);
    let d2 = normalize(wind_dir * 0.72 + perp * 0.69);
    let d3 = normalize(wind_dir * 0.55 - perp * 0.83);

    let w1 = sin(dot(p, wind_dir) * 0.14 - t * 1.55) * 0.24;
    let w2 = sin(dot(p, d2) * 0.23 - t * 2.05 + 1.3) * 0.14;
    let w3 = sin(dot(p, d3) * 0.34 - t * 2.60 + 3.1) * 0.08;
    return w1 + w2 + w3;
}

fn wave_normal(p: vec2<f32>, t: f32, wind_dir: vec2<f32>) -> vec3<f32> {
    let eps = 0.35;
    let h_c = wave_height(p, t, wind_dir);
    let h_x = wave_height(p + vec2<f32>(eps, 0.0), t, wind_dir);
    let h_z = wave_height(p + vec2<f32>(0.0, eps), t, wind_dir);
    let dx = (h_x - h_c) / eps;
    let dz = (h_z - h_c) / eps;
    return normalize(vec3<f32>(-dx, 1.0, -dz));
}

@vertex
fn vertex(vertex_in: Vertex) -> VertexOutput {
    var out: VertexOutput;
    let v = decompress_vertex(vertex_in, vertex_in.instance_index);
    let world_from_local = mesh_functions::get_world_from_local(vertex_in.instance_index);

    var world_pos = mesh_functions::mesh_position_local_to_world(world_from_local, vec4<f32>(v.position, 1.0));
    let t = water.time_wind.x;
    let wind_dir = normalize(water.time_wind.yz);

    let h = wave_height(world_pos.xz, t, wind_dir);
    world_pos.y += h;

    out.world_position = world_pos;
    out.position = position_world_to_clip(world_pos.xyz);
    out.world_normal = wave_normal(world_pos.xz, t, wind_dir);
    @if(VERTEX_UVS_A) {
        out.uv = v.uv;
    }
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// Smooth tropical Voronoi-like caustic web
fn caustic_pattern(p: vec2<f32>, t: f32) -> f32 {
    let uv1 = p * 0.22 + vec2<f32>(t * 0.14, t * 0.09);
    let uv2 = p * 0.29 - vec2<f32>(t * 0.11, -t * 0.16);

    let n1 = sin(uv1.x * 3.1 + sin(uv1.y * 2.7 + t * 0.9)) * cos(uv1.y * 2.9 + cos(uv1.x * 2.5 - t * 0.7));
    let n2 = sin(uv2.x * 3.4 - cos(uv2.y * 3.2 - t * 1.1)) * cos(uv2.y * 2.6 + sin(uv2.x * 3.1 + t * 0.8));

    let ridge1 = 1.0 - abs(n1);
    let ridge2 = 1.0 - abs(n2);
    let combined = pow(clamp(ridge1 * ridge2, 0.0, 1.0), 2.6);
    return combined;
}

fn angle_diff_rad(a: f32, b: f32) -> f32 {
    let pi = 3.14159265;
    let tau = 6.28318530;
    var d = (b - a) % tau;
    if d > pi {
        d -= tau;
    } else if d < -pi {
        d += tau;
    }
    return d;
}

fn island_shore_radius(land_radius: f32, seed: f32, dock_angle: f32, angle: f32) -> f32 {
    let n1 = sin(angle * 2.0 + seed * 1.7) * 0.11;
    let n2 = cos(angle * 3.0 - seed * 2.3) * 0.08;
    let n3 = sin(angle * 5.0 + seed * 4.1) * 0.04;
    let diff = abs(angle_diff_rad(angle, dock_angle));
    let dock_flatten = pow(1.0 - min(diff / 0.55, 1.0), 2.0);
    let variation = (n1 + n2 + n3) * (1.0 - dock_flatten * 0.75);
    return land_radius * (1.0 + variation);
}

@fragment
fn fragment(in: VertexOutput) -> @location(0) vec4<f32> {
    let wp = in.world_position.xyz;
    let p = wp.xz;
    let t = water.time_wind.x;
    let wind_dir = normalize(water.time_wind.yz);
    let perp = vec2<f32>(-wind_dir.y, wind_dir.x);

    // 1. Compute distance to closest island shoreline & normalized shallow factor
    var min_shore_dist = 999.0;
    var shallow_factor = 0.0; // 1.0 right at beach, 0.0 in deep ocean

    for (var i: u32 = 0u; i < 8u; i = i + 1u) {
        let isl = water.islands[i];
        let isl_meta = water.island_meta[i];
        let rel = p - isl.xy;
        let dist_center = length(rel);
        // Fast reject for distant islands
        if dist_center < isl.w + 25.0 {
            let ang = atan2(rel.y, rel.x);
            let shore_r = island_shore_radius(isl.z, isl_meta.x, isl_meta.y, ang);
            let d_shore = dist_center - shore_r;
            min_shore_dist = min(min_shore_dist, d_shore);

            let shallow_span = max(isl.w - shore_r, 8.0);
            let local_shallow = 1.0 - smoothstep(-1.0, shallow_span, d_shore);
            shallow_factor = max(shallow_factor, local_shallow);
        }
    }

    // 2. High-frequency surface ripples for crisp sunlight sparkle
    let r_uv1 = vec2<f32>(dot(p, wind_dir), dot(p, perp)) * 0.38 - vec2<f32>(t * 0.65, t * 0.12);
    let r_uv2 = vec2<f32>(dot(p, perp), -dot(p, wind_dir)) * 0.62 - vec2<f32>(t * 0.45, -t * 0.38);
    let rn1 = value_noise(r_uv1) - 0.5;
    let rn2 = value_noise(r_uv2) - 0.5;
    let rn3 = value_noise(p * 0.12 - wind_dir * t * 0.45) - 0.5;

    let normal = normalize(
        in.world_normal + vec3<f32>(
            rn1 * 0.16 + rn2 * 0.10,
            0.0,
            rn2 * 0.16 - rn1 * 0.09
        )
    );

    // 3. Crystal-blue tropical water palette modulated cleanly by Time of Day!
    let daylight = clamp(water.sun_dir.w, 0.15, 1.0);
    let night_factor = clamp((0.55 - daylight) / 0.37, 0.0, 1.0);
    let sunset_warmth = clamp(water.sun_color.w, 0.0, 1.0);

    let sandy_shoal = vec3<f32>(0.24, 0.88, 0.80);   // Luminous shallow aquamarine
    let turquoise   = vec3<f32>(0.02, 0.64, 0.74);   // Bright tropical reef turquoise
    let cerulean    = vec3<f32>(0.01, 0.34, 0.66);   // Crystal mid-sea blue
    let deep_azure  = vec3<f32>(0.005, 0.16, 0.44);  // Rich open tropical ocean

    let ocean_var = clamp(0.5 + rn3 * 0.5 + wp.y * 0.35, 0.0, 1.0);
    var water_col = mix(deep_azure, cerulean, ocean_var * 0.75 + 0.15);

    let mid_shallow = smoothstep(0.05, 0.68, shallow_factor);
    let ultra_shallow = smoothstep(0.62, 0.98, shallow_factor);
    water_col = mix(water_col, turquoise, mid_shallow);
    water_col = mix(water_col, sandy_shoal, ultra_shallow * 0.85);

    // Dim base ocean gracefully at night, while adding magical bioluminescent reef glow in shallows!
    let brightness = mix(0.24, 1.0, daylight);
    water_col *= brightness;
    water_col += vec3<f32>(0.04, 0.38, 0.44) * shallow_factor * night_factor * 0.75;

    // 4. Shimmering tropical caustics (vivid in shallow reefs, softly glowing at night!)
    let c1 = caustic_pattern(p, t);
    let c2 = caustic_pattern(p * 1.45 + vec2<f32>(17.3, -9.1), t * 1.25);
    let caustics = clamp(c1 * 0.7 + c2 * 0.45, 0.0, 1.0);
    let caustic_strength = mix(0.11, 0.46, shallow_factor) * mix(0.45, 1.0, daylight);
    let caustic_tint = mix(
        mix(vec3<f32>(0.18, 0.82, 0.96), vec3<f32>(0.70, 0.98, 0.95), shallow_factor),
        vec3<f32>(1.0, 0.72, 0.38),
        sunset_warmth * 0.55
    );
    water_col += caustic_tint * caustics * caustic_strength;

    // 5. Subsurface tropical crest glow (turquoise by day, warm amber-gold at sunset!)
    let sun_dir = normalize(water.sun_dir.xyz);
    let view_dir = normalize(view.world_position.xyz - wp);
    let crest_glow = smoothstep(0.05, 0.42, wp.y) * 0.22 * mix(0.3, 1.0, daylight);
    let crest_tint = mix(vec3<f32>(0.05, 0.65, 0.75), vec3<f32>(0.95, 0.48, 0.16), sunset_warmth * 0.75);
    water_col += crest_tint * crest_glow;

    // 6. Specular sunlight/sunset/moonlight sparkle & Fresnel sky reflection
    let half_vec = normalize(sun_dir + view_dir);
    let n_dot_h = max(dot(normal, half_vec), 0.0);
    let spec_broad = pow(n_dot_h, mix(48.0, 22.0, sunset_warmth)) * (0.48 + sunset_warmth * 0.65);
    let spec_glint = pow(n_dot_h, mix(240.0, 140.0, sunset_warmth)) * (1.65 + sunset_warmth * 1.15);

    let n_dot_v = max(dot(normal, view_dir), 0.0);
    let fresnel = pow(1.0 - n_dot_v, 3.0);
    let sky_reflect = mix(water.sky_color.rgb, vec3<f32>(1.0, 0.58, 0.28), sunset_warmth * 0.35);
    water_col = mix(water_col, sky_reflect, fresnel * (0.44 + sunset_warmth * 0.24));
    water_col += water.sun_color.rgb * (spec_broad + spec_glint);

    // 7. Animated white shoreline surf foam lapping around every island
    let foam_noise = value_noise(p * 0.55 - wind_dir * t * 0.4) * 0.65 + value_noise(p * 1.3 + t * 0.35) * 0.35;
    let inner_foam = 1.0 - smoothstep(-0.6, 1.6 + foam_noise * 1.1, min_shore_dist);
    let wave_ring_phase = sin(min_shore_dist * 1.9 - t * 2.5 + foam_noise * 2.8);
    let outer_ring = smoothstep(0.62, 0.92, wave_ring_phase)
        * smoothstep(7.2, 1.2, min_shore_dist)
        * smoothstep(-0.8, 0.4, min_shore_dist);

    let whitecap = smoothstep(0.32, 0.46, wp.y + rn1 * 0.12) * 0.25;

    // 8. Soft boat-hull foam collar & bow froth
    let boat_rel = p - water.boat_info.xy;
    let boat_dist = length(boat_rel);
    let boat_speed = water.boat_info.w;
    let boat_foam = (1.0 - smoothstep(1.3, 3.4 + boat_speed * 0.12, boat_dist))
        * smoothstep(0.4, 0.85, foam_noise + 0.25)
        * clamp(0.28 + boat_speed * 0.06, 0.28, 0.85);

    let total_foam = clamp(inner_foam * 0.92 + outer_ring * 0.62 + whitecap + boat_foam * 0.7, 0.0, 1.0);
    let foam_color = mix(
        mix(vec3<f32>(0.93, 0.98, 1.0), vec3<f32>(1.0, 0.84, 0.68), sunset_warmth * 0.65),
        vec3<f32>(0.42, 0.68, 0.82),
        night_factor * 0.65
    );
    water_col = mix(water_col, foam_color, total_foam);

    // 9. Atmospheric tropical horizon fade
    let cam_dist = length(view.world_position.xz - p);
    let fog_factor = smoothstep(260.0, 620.0, cam_dist);
    let final_col = mix(water_col, water.sky_color.rgb, fog_factor * 0.88);

    return vec4<f32>(final_col, 1.0);
}
