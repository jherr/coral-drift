use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, TAU};

use crate::boat::Boat;
use crate::world::{Archipelago, Wind, ocean_wave_height};

pub struct AtmospherePlugin;

impl Plugin for AtmospherePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(WakePoolState::default())
            .add_systems(Startup, spawn_atmosphere_entities)
            .add_systems(
                Update,
                (
                    update_wake_particles,
                    update_wind_streaks,
                    update_seagulls,
                    update_clouds,
                    update_dolphins,
                ),
            );
    }
}

#[derive(Resource, Default)]
struct WakePoolState {
    next_idx: usize,
    spawn_accum: f32,
}

#[derive(Component)]
struct WakeParticle {
    pool_idx: usize,
    age: f32,
    lifetime: f32,
    vel_xz: Vec2,
    start_scale: f32,
    end_scale: f32,
    active: bool,
}

#[derive(Component)]
struct WindStreak {
    offset_local: Vec3,
    speed_mult: f32,
    phase: f32,
    length: f32,
}

#[derive(Component)]
struct Seagull {
    orbit_center: Vec2,
    orbit_radius: f32,
    altitude: f32,
    angle: f32,
    angular_speed: f32,
    flap_phase: f32,
}

#[derive(Component)]
struct GullWing {
    side: f32, // -1.0 left, +1.0 right
}

#[derive(Component)]
struct SkyCloud {
    pos_xz: Vec2,
    altitude: f32,
    speed: f32,
}

#[derive(Component)]
struct Dolphin {
    pod_center: Vec2,
    orbit_radius: f32,
    orbit_angle: f32,
    angular_speed: f32,
    leap_phase: f32,
    leap_period: f32,
    radial_offset: f32,
}

#[derive(Component)]
struct DolphinSplashRing {
    dolphin_idx: usize,
}

const WAKE_POOL_SIZE: usize = 120;

fn spawn_atmosphere_entities(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    archipelago: Res<Archipelago>,
) {
    // 1. Pooled boat wake foam discs (flat, soft white surf rings)
    let wake_mesh = meshes.add(Cylinder::new(0.55, 0.06));
    for i in 0..WAKE_POOL_SIZE {
        let mat = materials.add(StandardMaterial {
            base_color: Color::srgba(0.95, 0.99, 1.0, 0.0),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        });
        commands.spawn((
            WakeParticle {
                pool_idx: i,
                age: 99.0,
                lifetime: 1.0,
                vel_xz: Vec2::ZERO,
                start_scale: 0.4,
                end_scale: 1.8,
                active: false,
            },
            Mesh3d(wake_mesh.clone()),
            MeshMaterial3d(mat),
            Transform::from_xyz(0.0, -50.0, 0.0),
            Visibility::Hidden,
        ));
    }

    // 2. Stylized tropical wind ribbons gliding over the sea around the player
    let streak_mesh = meshes.add(Cuboid::new(1.0, 0.05, 0.14));
    let streak_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.99, 1.0, 0.34),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });
    for i in 0..28 {
        let fi = i as f32;
        let ox = ((fi * 37.3).sin()) * 72.0;
        let oz = ((fi * 53.7).cos()) * 72.0;
        let oy = 2.6 + (fi * 1.9).sin().abs() * 7.5;
        let len = 5.5 + (fi * 2.7).sin().abs() * 5.0;
        commands.spawn((
            WindStreak {
                offset_local: Vec3::new(ox, oy, oz),
                speed_mult: 0.8 + (fi % 5.0) * 0.12,
                phase: fi * 0.71,
                length: len,
            },
            Mesh3d(streak_mesh.clone()),
            MeshMaterial3d(streak_mat.clone()),
            Transform::from_xyz(ox, oy, oz).with_scale(Vec3::new(len, 1.0, 1.0)),
        ));
    }

    // 3. Flapping tropical seagulls circling lazily above every island
    let gull_body_mesh = meshes.add(Capsule3d::new(0.18, 0.65));
    let gull_wing_mesh = meshes.add(Cuboid::new(0.42, 0.06, 1.05));
    let gull_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.98, 0.98, 0.96),
        perceptual_roughness: 0.7,
        ..default()
    });

    for island in &archipelago.islands {
        for g in 0..2 {
            let angle = island.seed + g as f32 * 3.1;
            let orbit_radius = island.land_radius * (0.85 + g as f32 * 0.42);
            let altitude = island.max_height + 9.0 + g as f32 * 3.8;
            let start_x = island.position.x + angle.cos() * orbit_radius;
            let start_z = island.position.y + angle.sin() * orbit_radius;

            commands
                .spawn((
                    Seagull {
                        orbit_center: island.position,
                        orbit_radius,
                        altitude,
                        angle,
                        angular_speed: 0.34 + g as f32 * 0.08,
                        flap_phase: island.seed * 2.0 + g as f32 * 1.8,
                    },
                    Transform::from_xyz(start_x, altitude, start_z),
                    Visibility::default(),
                ))
                .with_children(|bird| {
                    bird.spawn((
                        Mesh3d(gull_body_mesh.clone()),
                        MeshMaterial3d(gull_mat.clone()),
                        Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                    ));
                    for &side in &[-1.0_f32, 1.0_f32] {
                        bird.spawn((
                            GullWing { side },
                            Mesh3d(gull_wing_mesh.clone()),
                            MeshMaterial3d(gull_mat.clone()),
                            Transform::from_xyz(0.0, 0.0, side * 0.55),
                        ));
                    }
                });
        }
    }

    // 4. High puffy white tropical clouds drifting gently across the sky
    let cloud_puff_mesh = meshes.add(Sphere::new(1.0));
    let cloud_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.99, 0.98, 0.72),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });

    for i in 0..14 {
        let fi = i as f32;
        let cx = ((fi * 71.3).sin()) * 290.0;
        let cz = ((fi * 43.9).cos()) * 290.0;
        let alt = 68.0 + (fi % 4.0) * 6.5;

        commands
            .spawn((
                SkyCloud {
                    pos_xz: Vec2::new(cx, cz),
                    altitude: alt,
                    speed: 2.2 + (fi % 3.0) * 0.8,
                },
                Transform::from_xyz(cx, alt, cz),
                Visibility::default(),
            ))
            .with_children(|cloud| {
                let puffs = [
                    (Vec3::new(0.0, 0.0, 0.0), Vec3::new(11.0, 3.8, 7.5)),
                    (Vec3::new(7.5, -0.6, 1.8), Vec3::new(7.8, 3.0, 6.2)),
                    (Vec3::new(-7.0, -0.5, -1.5), Vec3::new(8.2, 3.2, 6.4)),
                    (Vec3::new(2.2, 1.2, -3.5), Vec3::new(6.8, 3.4, 5.8)),
                ];
                for (offset, scale) in puffs {
                    cloud.spawn((
                        Mesh3d(cloud_puff_mesh.clone()),
                        MeshMaterial3d(cloud_mat.clone()),
                        Transform::from_translation(offset).with_scale(scale),
                    ));
                }
            });
    }

    // 5. Playful leaping tropical dolphin pods!
    let dolphin_body_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.32, 0.56, 0.72),
        metallic: 0.12,
        perceptual_roughness: 0.22,
        ..default()
    });
    let dolphin_belly_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.84, 0.91, 0.96),
        perceptual_roughness: 0.30,
        ..default()
    });
    let splash_ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.95, 0.99, 1.0, 0.65),
        unlit: true,
        alpha_mode: AlphaMode::Blend,
        ..default()
    });

    let d_body_mesh = meshes.add(Capsule3d::new(0.42, 1.85));
    let d_snout_mesh = meshes.add(Cone::new(0.24, 0.75));
    let d_fin_mesh = meshes.add(Cuboid::new(0.55, 0.52, 0.10));
    let d_flipper_mesh = meshes.add(Cuboid::new(0.36, 0.08, 0.65));
    let d_fluke_mesh = meshes.add(Cuboid::new(0.42, 0.09, 1.15));
    let d_splash_mesh = meshes.add(Torus::new(0.85, 1.22));

    // 6 scenic pods (2 dolphins each = 12 leaping dolphins across the turquoise sea!)
    let pod_centers = [
        (Vec2::new(42.0, -14.0), 14.0),   // Right near Palm Haven -> Coral Atoll!
        (Vec2::new(-52.0, -28.0), 16.0),  // Toward Lighthouse Key
        (Vec2::new(38.0, 56.0), 15.0),    // Emerald Cove channel
        (Vec2::new(-64.0, 48.0), 16.0),   // Starfish Shoal lagoon
        (Vec2::new(155.0, 8.0), 18.0),    // Coral Atoll -> Tiki Ridge
        (Vec2::new(14.0, -112.0), 18.0),  // Northern Volcano channel
    ];

    let mut d_idx = 0usize;
    for (pod_i, &(center, radius)) in pod_centers.iter().enumerate() {
        for member in 0..2 {
            let phase_off = pod_i as f32 * 1.1 + member as f32 * 0.42;
            let orbit_ang = pod_i as f32 * 1.3 + member as f32 * 0.24;
            let radial_offset = if member == 0 { -1.8 } else { 1.8 };
            let cur_r = radius + radial_offset;
            let sx = center.x + orbit_ang.cos() * cur_r;
            let sz = center.y + orbit_ang.sin() * cur_r;

            commands
                .spawn((
                    Dolphin {
                        pod_center: center,
                        orbit_radius: radius,
                        orbit_angle: orbit_ang,
                        angular_speed: 0.46 + (pod_i % 2) as f32 * 0.06,
                        leap_phase: phase_off,
                        leap_period: 3.1,
                        radial_offset,
                    },
                    Transform::from_xyz(sx, -1.0, sz),
                    Visibility::default(),
                ))
                .with_children(|d| {
                    // Sleek arched body (oriented along +X forward)
                    d.spawn((
                        Mesh3d(d_body_mesh.clone()),
                        MeshMaterial3d(dolphin_body_mat.clone()),
                        Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                    ));
                    // Light silver belly
                    d.spawn((
                        Mesh3d(d_body_mesh.clone()),
                        MeshMaterial3d(dolphin_belly_mat.clone()),
                        Transform::from_xyz(0.0, -0.14, 0.0)
                            .with_rotation(Quat::from_rotation_z(FRAC_PI_2))
                            .with_scale(Vec3::new(0.84, 0.88, 0.84)),
                    ));
                    // Snout
                    d.spawn((
                        Mesh3d(d_snout_mesh.clone()),
                        MeshMaterial3d(dolphin_body_mat.clone()),
                        Transform::from_xyz(1.42, -0.04, 0.0)
                            .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
                    ));
                    // Dorsal fin
                    d.spawn((
                        Mesh3d(d_fin_mesh.clone()),
                        MeshMaterial3d(dolphin_body_mat.clone()),
                        Transform::from_xyz(-0.08, 0.52, 0.0)
                            .with_rotation(Quat::from_rotation_z(0.42)),
                    ));
                    // Side flippers
                    for &side in &[-1.0_f32, 1.0_f32] {
                        d.spawn((
                            Mesh3d(d_flipper_mesh.clone()),
                            MeshMaterial3d(dolphin_body_mat.clone()),
                            Transform::from_xyz(0.25, -0.18, side * 0.46)
                                .with_rotation(Quat::from_rotation_y(side * -0.35)),
                        ));
                    }
                    // Tail flukes
                    d.spawn((
                        Mesh3d(d_fluke_mesh.clone()),
                        MeshMaterial3d(dolphin_body_mat.clone()),
                        Transform::from_xyz(-1.42, 0.02, 0.0),
                    ));
                });

            commands.spawn((
                DolphinSplashRing { dolphin_idx: d_idx },
                Mesh3d(d_splash_mesh.clone()),
                MeshMaterial3d(splash_ring_mat.clone()),
                Transform::from_xyz(sx, 0.0, sz),
                Visibility::Hidden,
            ));

            d_idx += 1;
        }
    }
}

fn update_wake_particles(
    time: Res<Time>,
    wind: Res<Wind>,
    mut pool: ResMut<WakePoolState>,
    boat_q: Query<(&Transform, &Boat)>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut wake_q: Query<
        (
            &mut WakeParticle,
            &mut Transform,
            &mut Visibility,
            &MeshMaterial3d<StandardMaterial>,
        ),
        Without<Boat>,
    >,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let wdir = wind.dir();

    // Determine if we should emit new V-wake foam puffs this frame
    let mut emit_list: Vec<(usize, Vec2, Vec2, f32, f32, f32)> = Vec::new();
    if let Ok((boat_tf, boat)) = boat_q.single() {
        let spd = boat.speed.abs();
        if spd > 1.8 {
            pool.spawn_accum += dt * (4.5 + spd * 0.85);
            let fwd = Vec2::new(boat.heading.cos(), boat.heading.sin());
            let right = Vec2::new(-fwd.y, fwd.x);
            let boat_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);

            while pool.spawn_accum >= 1.0 {
                pool.spawn_accum -= 1.0;

                // Spawn port & starboard V-wake pair near the stern + occasional bow spray
                for &side in &[-1.0_f32, 1.0_f32] {
                    let idx = pool.next_idx;
                    pool.next_idx = (pool.next_idx + 1) % WAKE_POOL_SIZE;

                    let jitter = ((t * 17.3 + idx as f32).sin()) * 0.25;
                    let origin = boat_xz - fwd * 2.4 + right * (side * (0.95 + jitter.abs()));
                    let drift = right * (side * (1.5 + spd * 0.11)) - fwd * (spd * 0.14);
                    let life = (1.35 + (spd / 22.0) * 1.1).min(2.6);
                    let s0 = 0.42 + (spd / 24.0) * 0.32;
                    let s1 = 1.9 + (spd / 24.0) * 1.8;

                    emit_list.push((idx, origin, drift, life, s0, s1));
                }
            }
        }
    }

    for (mut wp, mut tf, mut vis, mat_handle) in &mut wake_q {
        if let Some(&(_, origin, drift, life, s0, s1)) =
            emit_list.iter().find(|e| e.0 == wp.pool_idx)
        {
            wp.active = true;
            wp.age = 0.0;
            wp.lifetime = life;
            wp.vel_xz = drift;
            wp.start_scale = s0;
            wp.end_scale = s1;
            let wy = ocean_wave_height(origin.x, origin.y, t, wdir);
            tf.translation = Vec3::new(origin.x, wy + 0.08, origin.y);
            tf.scale = Vec3::new(s0, 1.0, s0);
            *vis = Visibility::Visible;
        }

        if !wp.active {
            continue;
        }

        wp.age += dt;
        if wp.age >= wp.lifetime {
            wp.active = false;
            *vis = Visibility::Hidden;
            continue;
        }

        let frac = (wp.age / wp.lifetime).clamp(0.0, 1.0);
        tf.translation.x += wp.vel_xz.x * dt;
        tf.translation.z += wp.vel_xz.y * dt;
        wp.vel_xz *= 1.0 - (dt * 1.4).min(0.8);

        let wy = ocean_wave_height(tf.translation.x, tf.translation.z, t, wdir);
        tf.translation.y = wy + 0.09;

        let sc = wp.start_scale + (wp.end_scale - wp.start_scale) * frac.sqrt();
        tf.scale = Vec3::new(sc, 1.0, sc);

        let alpha = (1.0 - frac).powf(1.5) * 0.62;
        if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
            mat.base_color = Color::srgba(0.95, 0.99, 1.0, alpha);
        }
    }
}

fn update_wind_streaks(
    time: Res<Time>,
    wind: Res<Wind>,
    boat_q: Query<&Transform, With<Boat>>,
    mut streak_q: Query<(&mut WindStreak, &mut Transform), Without<Boat>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let wdir = wind.dir();
    let center = boat_q
        .single()
        .map(|b| Vec2::new(b.translation.x, b.translation.z))
        .unwrap_or(Vec2::ZERO);

    let span = 78.0;
    let speed = 26.0 * wind.strength;

    for (mut streak, mut tf) in &mut streak_q {
        streak.offset_local.x += wdir.x * speed * streak.speed_mult * dt;
        streak.offset_local.z += wdir.y * speed * streak.speed_mult * dt;

        // Wrap smoothly around the player's viewport volume
        if streak.offset_local.x > span {
            streak.offset_local.x -= span * 2.0;
        } else if streak.offset_local.x < -span {
            streak.offset_local.x += span * 2.0;
        }
        if streak.offset_local.z > span {
            streak.offset_local.z -= span * 2.0;
        } else if streak.offset_local.z < -span {
            streak.offset_local.z += span * 2.0;
        }

        // Gentle pulsing length so wind streaks feel airy and fleeting
        let pulse = ((t * 1.8 + streak.phase).sin() * 0.5 + 0.5).powf(1.4);
        let bob = (t * 2.2 + streak.phase).sin() * 0.4;

        tf.translation = Vec3::new(
            center.x + streak.offset_local.x,
            streak.offset_local.y + bob,
            center.y + streak.offset_local.z,
        );
        tf.rotation = Quat::from_rotation_y(-wind.angle);
        tf.scale = Vec3::new(streak.length * (0.25 + 0.95 * pulse), 1.0, 1.0);
    }
}

fn update_seagulls(
    time: Res<Time>,
    mut gull_q: Query<(&mut Seagull, &mut Transform)>,
    mut wing_q: Query<(&GullWing, &mut Transform), Without<Seagull>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();

    for (mut gull, mut tf) in &mut gull_q {
        gull.angle = (gull.angle + gull.angular_speed * dt) % TAU;
        let x = gull.orbit_center.x + gull.angle.cos() * gull.orbit_radius;
        let z = gull.orbit_center.y + gull.angle.sin() * gull.orbit_radius;
        let y = gull.altitude + (t * 1.4 + gull.flap_phase).sin() * 0.85;

        // Tangent flight direction along circular orbit
        let heading = gull.angle + FRAC_PI_2;
        tf.translation = Vec3::new(x, y, z);
        tf.rotation = Quat::from_rotation_y(-heading) * Quat::from_rotation_x(0.18);
    }

    for (wing, mut tf) in &mut wing_q {
        let flap = (t * 6.5).sin() * 0.45;
        tf.rotation = Quat::from_rotation_x(wing.side * flap);
    }
}

fn update_clouds(
    time: Res<Time>,
    wind: Res<Wind>,
    mut cloud_q: Query<(&mut SkyCloud, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    let wdir = wind.dir();
    let limit = 340.0;

    for (mut cloud, mut tf) in &mut cloud_q {
        let spd = cloud.speed;
        cloud.pos_xz += wdir * spd * wind.strength * dt;
        if cloud.pos_xz.x > limit {
            cloud.pos_xz.x -= limit * 2.0;
        } else if cloud.pos_xz.x < -limit {
            cloud.pos_xz.x += limit * 2.0;
        }
        if cloud.pos_xz.y > limit {
            cloud.pos_xz.y -= limit * 2.0;
        } else if cloud.pos_xz.y < -limit {
            cloud.pos_xz.y += limit * 2.0;
        }
        tf.translation = Vec3::new(cloud.pos_xz.x, cloud.altitude, cloud.pos_xz.y);
    }
}

fn update_dolphins(
    time: Res<Time>,
    wind: Res<Wind>,
    mut dolphin_q: Query<(&mut Dolphin, &mut Transform), Without<DolphinSplashRing>>,
    mut splash_q: Query<(&DolphinSplashRing, &mut Transform, &mut Visibility), Without<Dolphin>>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let wdir = wind.dir();

    let mut splash_states: Vec<(Vec2, f32, f32, bool)> = Vec::new();

    for (mut d, mut tf) in &mut dolphin_q {
        d.orbit_angle = (d.orbit_angle + d.angular_speed * dt) % TAU;
        let cur_r = d.orbit_radius + d.radial_offset;
        let x = d.pod_center.x + d.orbit_angle.cos() * cur_r;
        let z = d.pod_center.y + d.orbit_angle.sin() * cur_r;
        let heading = d.orbit_angle + FRAC_PI_2;
        let wy = ocean_wave_height(x, z, t, wdir);

        // Cyclic leap: 0.0..0.52 = graceful airborne leap arc; 0.52..1.0 = underwater swim!
        let cycle = ((t + d.leap_phase) % d.leap_period) / d.leap_period;
        let (y_off, pitch, splash_prog, show_splash) = if cycle < 0.52 {
            let u = cycle / 0.52; // 0..1 across the leap
            let arc = (u * std::f32::consts::PI).sin();
            let y = -0.7 + arc * 4.1;
            // Nose pitches up on breach (+0.85 rad), levels at apex, dives nose-down (-0.85 rad)
            let p = (u * std::f32::consts::PI).cos() * 0.88;
            // Splash ring expands right at breach (u < 0.25) and entry (u > 0.78)
            if u < 0.25 {
                (y, p, u / 0.25, true)
            } else if u > 0.78 {
                (y, p, (u - 0.78) / 0.22, true)
            } else {
                (y, p, 0.0, false)
            }
        } else {
            // Cruising smoothly just below the translucent turquoise surface
            let sub_u = (cycle - 0.52) / 0.48;
            let y = -0.8 - (sub_u * std::f32::consts::PI).sin() * 1.4;
            let p = -(sub_u * std::f32::consts::PI).cos() * 0.22;
            (y, p, 0.0, false)
        };

        tf.translation = Vec3::new(x, wy + y_off, z);
        tf.rotation = Quat::from_rotation_y(-heading) * Quat::from_rotation_z(pitch);
        splash_states.push((Vec2::new(x, z), wy, splash_prog, show_splash));
    }

    for (ring, mut stf, mut vis) in &mut splash_q {
        if let Some(&(pos, wy, prog, show)) = splash_states.get(ring.dolphin_idx) {
            if show {
                *vis = Visibility::Visible;
                stf.translation = Vec3::new(pos.x, wy + 0.14, pos.y);
                let sc = 0.55 + prog * 1.45;
                stf.scale = Vec3::new(sc, 1.0, sc);
            } else {
                *vis = Visibility::Hidden;
            }
        }
    }
}
