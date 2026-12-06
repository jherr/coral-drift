use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::audio::SfxEvent;
use crate::boat::Boat;
use crate::trade::{GoodId, PlayerEconomy, TradeUiState};
use crate::world::{
    Archipelago, VoyageState, WORLD_HALF_EXTENT, Wind, angle_diff, ocean_wave_height,
};

pub struct PiratesPlugin;

impl Plugin for PiratesPlugin {
    fn build(&self, app: &mut App) {
        app.add_message::<FireCannonRequest>()
            .init_resource::<PlayerCannonState>()
            .add_systems(Startup, spawn_pirate_fleet)
            .add_systems(
                Update,
                (
                    handle_player_cannons,
                    update_pirate_ai_and_motion,
                    update_cannonballs,
                    update_vfx_bursts,
                    update_loot_chests,
                    update_pirate_hp_bars,
                )
                    .chain(),
            );
    }
}

pub const NUM_PIRATES: usize = 4;

#[derive(Message, Default, Clone, Copy, Debug)]
pub struct FireCannonRequest;

#[derive(Resource)]
pub struct PlayerCannonState {
    pub cooldown: f32,
    pub max_cooldown: f32,
    pub alert_cooldown: f32,
}

impl Default for PlayerCannonState {
    fn default() -> Self {
        Self {
            cooldown: 0.0,
            max_cooldown: 1.5,
            alert_cooldown: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PirateState {
    Patrol,
    Chase,
    Sinking,
    Respawning,
}

#[derive(Component)]
pub struct PirateShip {
    pub id: usize,
    pub name: &'static str,
    pub patrol_center: Vec2,
    pub patrol_radius: f32,
    pub patrol_angle: f32,
    pub heading: f32,
    pub speed: f32,
    pub max_speed: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub fire_cooldown: f32,
    pub bounty_gold: u32,
    pub state: PirateState,
    pub sink_timer: f32,
    pub respawn_timer: f32,
    pub alert_spoken: bool,
}

#[derive(Component)]
struct PirateVisualRoot;

#[derive(Component)]
struct PirateHpBarFill {
    pirate_id: usize,
}

#[derive(Component)]
struct PirateHpBarContainer {
    pirate_id: usize,
}

#[derive(Component)]
struct Cannonball {
    vel: Vec3,
    from_player: bool,
    damage: f32,
    age: f32,
}

#[derive(Component)]
struct VfxBurst {
    age: f32,
    lifetime: f32,
    vel: Vec3,
    start_scale: f32,
    end_scale: f32,
}

#[derive(Component)]
struct PirateLootChest {
    pos_xz: Vec2,
    gold: u32,
    bonus_good: GoodId,
    bonus_qty: u32,
    phase: f32,
    age: f32,
}

#[derive(Resource)]
struct CombatAssets {
    cannonball_mesh: Handle<Mesh>,
    cannonball_mat: Handle<StandardMaterial>,
    smoke_mesh: Handle<Mesh>,
    smoke_mat: Handle<StandardMaterial>,
    splash_mesh: Handle<Mesh>,
    splash_mat: Handle<StandardMaterial>,
    fire_mat: Handle<StandardMaterial>,
    chest_wood_mat: Handle<StandardMaterial>,
    chest_gold_mat: Handle<StandardMaterial>,
    chest_body_mesh: Handle<Mesh>,
    chest_trim_mesh: Handle<Mesh>,
    chest_ring_mesh: Handle<Mesh>,
    chest_ring_mat: Handle<StandardMaterial>,
}

/// Sculpted charred-oak & crimson pirate hull mesh.
fn build_pirate_hull_mesh(length: f32, half_beam: f32, depth: f32) -> Mesh {
    let stations: [(f32, f32, f32, f32); 7] = [
        (-0.50, 0.58, -0.35, 0.66),
        (-0.34, 0.85, -0.58, 0.56),
        (-0.12, 1.00, -0.72, 0.48),
        (0.10, 0.94, -0.68, 0.52),
        (0.28, 0.72, -0.50, 0.64),
        (0.42, 0.36, -0.22, 0.78),
        (0.54, 0.03, 0.14, 0.98),
    ];

    let dark_hull = [0.11, 0.09, 0.09, 1.0];
    let crimson_trim = [0.68, 0.10, 0.12, 1.0];
    let charred_keel = [0.06, 0.05, 0.05, 1.0];
    let dark_deck = [0.24, 0.16, 0.11, 1.0];

    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut colors = Vec::new();
    let mut indices = Vec::new();

    for (si, &(xf, wf, ky, sy)) in stations.iter().enumerate() {
        let x = xf * length;
        let w = wf * half_beam;
        let y_keel = ky * depth;
        let y_sheer = sy * depth;
        let y_chine = y_keel * 0.45 + y_sheer * 0.25;
        let w_chine = w * 0.74;
        let u = si as f32 / (stations.len() - 1) as f32;

        let pts = [
            ([x, y_sheer, -w], [0.0, 0.35, -0.94], crimson_trim),
            ([x, y_chine, -w_chine], [0.0, -0.35, -0.94], dark_hull),
            ([x, y_keel, 0.0], [0.0, -1.0, 0.0], charred_keel),
            ([x, y_chine, w_chine], [0.0, -0.35, 0.94], dark_hull),
            ([x, y_sheer, w], [0.0, 0.35, 0.94], crimson_trim),
        ];
        for (pi, (pos, nrm, col)) in pts.iter().enumerate() {
            positions.push(*pos);
            normals.push(*nrm);
            uvs.push([u, pi as f32 / 4.0]);
            colors.push(*col);
        }
    }

    for s in 0..(stations.len() as u32 - 1) {
        let r0 = s * 5;
        let r1 = (s + 1) * 5;
        for p in 0..4u32 {
            let a = r0 + p;
            let b = r0 + p + 1;
            let c = r1 + p;
            let d = r1 + p + 1;
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let deck_base = positions.len() as u32;
    for &(xf, wf, _, sy) in &stations {
        let x = xf * length;
        let w = wf * half_beam * 0.93;
        let y = sy * depth - 0.06;
        positions.push([x, y, -w]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push([xf + 0.5, 0.0]);
        colors.push(dark_deck);
        positions.push([x, y, w]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push([xf + 0.5, 1.0]);
        colors.push(dark_deck);
    }
    for s in 0..(stations.len() as u32 - 1) {
        let i0 = deck_base + s * 2;
        indices.extend_from_slice(&[i0, i0 + 1, i0 + 2, i0 + 1, i0 + 3, i0 + 2]);
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(indices));
    mesh.duplicate_vertices();
    mesh.compute_flat_normals();
    mesh
}

fn build_pirate_sail_mesh(foot_len: f32, luff_height: f32, camber: f32) -> Mesh {
    let seg_u = 5u32;
    let seg_v = 7u32;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for iv in 0..=seg_v {
        let v = iv as f32 / seg_v as f32;
        let row_width = foot_len * (1.0 - v * 0.90);
        let y = v * luff_height;
        for iu in 0..=seg_u {
            let u = iu as f32 / seg_u as f32;
            let x = -u * row_width;
            let belly = (u * PI).sin() * (v * PI).sin() * camber;
            positions.push([x, y, belly]);
            normals.push([0.0, 0.15, 1.0]);
            uvs.push([u, v]);
        }
    }

    let stride = seg_u + 1;
    for iv in 0..seg_v {
        for iu in 0..seg_u {
            let a = iv * stride + iu;
            let b = a + 1;
            let c = a + stride;
            let d = c + 1;
            indices.extend_from_slice(&[a, b, c, b, d, c]);
            indices.extend_from_slice(&[a, c, b, b, c, d]);
        }
    }

    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
    );
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, normals);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uvs);
    mesh.insert_indices(Indices::U32(indices));
    mesh.compute_smooth_normals();
    mesh
}

fn spawn_pirate_fleet(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    // Shared combat & loot assets
    let combat_assets = CombatAssets {
        cannonball_mesh: meshes.add(Sphere::new(0.42)),
        cannonball_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.10, 0.10, 0.12),
            emissive: LinearRgba::rgb(0.55, 0.18, 0.03),
            metallic: 0.7,
            perceptual_roughness: 0.35,
            ..default()
        }),
        smoke_mesh: meshes.add(Sphere::new(1.0)),
        smoke_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.92, 0.93, 0.94, 0.78),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        splash_mesh: meshes.add(Cylinder::new(0.95, 1.6)),
        splash_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(0.90, 0.98, 1.0, 0.80),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
        fire_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.56, 0.14),
            emissive: LinearRgba::rgb(3.2, 1.2, 0.15),
            unlit: true,
            ..default()
        }),
        chest_wood_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(0.46, 0.24, 0.10),
            perceptual_roughness: 0.75,
            ..default()
        }),
        chest_gold_mat: materials.add(StandardMaterial {
            base_color: Color::srgb(1.0, 0.85, 0.24),
            emissive: LinearRgba::rgb(0.85, 0.62, 0.10),
            metallic: 0.7,
            perceptual_roughness: 0.22,
            ..default()
        }),
        chest_body_mesh: meshes.add(Cuboid::new(2.2, 1.35, 1.5)),
        chest_trim_mesh: meshes.add(Cuboid::new(2.35, 0.26, 1.62)),
        chest_ring_mesh: meshes.add(Torus::new(2.45, 3.0)),
        chest_ring_mat: materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.84, 0.22, 0.72),
            emissive: LinearRgba::rgb(1.1, 0.82, 0.15),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        }),
    };
    commands.insert_resource(combat_assets);

    let hull_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.68,
        ..default()
    });
    let mast_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.20, 0.13, 0.08),
        perceptual_roughness: 0.85,
        ..default()
    });
    let black_sail_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.10, 0.12),
        perceptual_roughness: 0.85,
        cull_mode: None,
        ..default()
    });
    let crimson_sail_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.12, 0.14),
        perceptual_roughness: 0.80,
        cull_mode: None,
        ..default()
    });
    let skull_white_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.94, 0.90),
        emissive: LinearRgba::rgb(0.18, 0.18, 0.16),
        unlit: true,
        ..default()
    });
    let hp_bg_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.12, 0.06, 0.08),
        unlit: true,
        ..default()
    });
    let hp_fill_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.95, 0.22, 0.20),
        emissive: LinearRgba::rgb(0.7, 0.1, 0.1),
        unlit: true,
        ..default()
    });

    // 4 Patrol routes carefully placed across the open-water shipping channels (away from Palm Haven spawn!)
    let specs: [(&'static str, Vec2, f32, f32, f32, u32, bool); NUM_PIRATES] = [
        (
            "Blackfin Raider",
            Vec2::new(68.0, -135.0),
            36.0,
            13.2,
            85.0,
            150,
            false,
        ),
        (
            "Crimson Corsair",
            Vec2::new(-160.0, 12.0),
            38.0,
            12.8,
            95.0,
            175,
            false,
        ),
        (
            "Dread Marauder",
            Vec2::new(165.0, 118.0),
            40.0,
            12.4,
            120.0,
            210,
            true,
        ),
        (
            "Redbeard's Scourge",
            Vec2::new(-65.0, 165.0),
            42.0,
            12.0,
            150.0,
            275,
            true,
        ),
    ];

    for (id, (name, center, radius, max_speed, max_hp, bounty, twin_mast)) in
        specs.into_iter().enumerate()
    {
        let start_ang = id as f32 * 1.5;
        let start_xz = center + Vec2::new(start_ang.cos(), start_ang.sin()) * radius;
        let heading = start_ang + FRAC_PI_2;
        let (len, beam, depth) = if twin_mast {
            (7.4, 1.72, 1.38)
        } else {
            (6.0, 1.44, 1.18)
        };
        let hull_mesh = meshes.add(build_pirate_hull_mesh(len, beam, depth));
        let main_sail = meshes.add(build_pirate_sail_mesh(3.2, 5.4, 0.55));
        let jib_sail = meshes.add(build_pirate_sail_mesh(2.0, 4.2, 0.34));

        commands
            .spawn((
                PirateShip {
                    id,
                    name,
                    patrol_center: center,
                    patrol_radius: radius,
                    patrol_angle: start_ang,
                    heading,
                    speed: max_speed * 0.65,
                    max_speed,
                    hp: max_hp,
                    max_hp,
                    fire_cooldown: 1.8,
                    bounty_gold: bounty,
                    state: PirateState::Patrol,
                    sink_timer: 0.0,
                    respawn_timer: 0.0,
                    alert_spoken: false,
                },
                Transform::from_xyz(start_xz.x, 0.0, start_xz.y)
                    .with_rotation(Quat::from_rotation_y(-heading)),
                Visibility::default(),
            ))
            .with_children(|pirate| {
                pirate
                    .spawn((
                        PirateVisualRoot,
                        Transform::default(),
                        Visibility::default(),
                    ))
                    .with_children(|vis| {
                        vis.spawn((Mesh3d(hull_mesh), MeshMaterial3d(hull_mat.clone())));

                        // Stern cabin
                        vis.spawn((
                            Mesh3d(meshes.add(Cuboid::new(1.8, 0.65, beam * 1.15))),
                            MeshMaterial3d(mast_mat.clone()),
                            Transform::from_xyz(-len * 0.28, depth * 0.55 + 0.3, 0.0),
                        ));

                        // Bowsprit
                        vis.spawn((
                            Mesh3d(meshes.add(Cylinder::new(0.07, 1.9))),
                            MeshMaterial3d(mast_mat.clone()),
                            Transform::from_xyz(len * 0.54, depth * 0.55 + 0.5, 0.0)
                                .with_rotation(Quat::from_rotation_z(-FRAC_PI_2 + 0.18)),
                        ));

                        let mast_xs: Vec<f32> = if twin_mast {
                            vec![1.45, -1.05]
                        } else {
                            vec![0.45]
                        };
                        for (mi, mx) in mast_xs.iter().enumerate() {
                            let mh = if twin_mast && mi == 1 { 7.6 } else { 6.6 };
                            vis.spawn((
                                Mesh3d(meshes.add(Cylinder::new(0.12, mh))),
                                MeshMaterial3d(mast_mat.clone()),
                                Transform::from_xyz(*mx, depth * 0.5 + mh * 0.5, 0.0),
                            ));
                            // Black pirate sail with crisp white skull-cross emblem!
                            vis.spawn((
                                Mesh3d(main_sail.clone()),
                                MeshMaterial3d(black_sail_mat.clone()),
                                Transform::from_xyz(*mx, depth * 0.55 + 0.8, 0.0)
                                    .with_rotation(Quat::from_rotation_y(0.32)),
                            ));
                            if mi == 0 {
                                // White emblem dot + crossed bars on the black sail
                                vis.spawn((
                                    Mesh3d(meshes.add(Sphere::new(0.45))),
                                    MeshMaterial3d(skull_white_mat.clone()),
                                    Transform::from_xyz(*mx - 0.9, depth * 0.55 + 3.0, 0.45)
                                        .with_scale(Vec3::new(1.0, 1.0, 0.35)),
                                ));
                                // Black Jolly Roger masthead pennant
                                vis.spawn((
                                    Mesh3d(meshes.add(Cuboid::new(1.5, 0.45, 0.04))),
                                    MeshMaterial3d(black_sail_mat.clone()),
                                    Transform::from_xyz(*mx - 0.75, depth * 0.5 + mh + 0.1, 0.0),
                                ));
                            }
                        }

                        // Blood-crimson jib sail
                        vis.spawn((
                            Mesh3d(jib_sail),
                            MeshMaterial3d(crimson_sail_mat.clone()),
                            Transform::from_xyz(len * 0.54, depth * 0.55 + 0.75, 0.0)
                                .with_rotation(Quat::from_rotation_y(0.22)),
                        ));
                    });

                // Floating 3D Health Bar above the pirate mast (hidden until damaged or chasing)
                pirate
                    .spawn((
                        PirateHpBarContainer { pirate_id: id },
                        Transform::from_xyz(0.0, 9.6, 0.0),
                        Visibility::Hidden,
                    ))
                    .with_children(|bar| {
                        bar.spawn((
                            Mesh3d(meshes.add(Cuboid::new(4.4, 0.48, 0.25))),
                            MeshMaterial3d(hp_bg_mat.clone()),
                        ));
                        bar.spawn((
                            PirateHpBarFill { pirate_id: id },
                            Mesh3d(meshes.add(Cuboid::new(4.1, 0.34, 0.32))),
                            MeshMaterial3d(hp_fill_mat.clone()),
                            Transform::from_xyz(0.0, 0.0, 0.0),
                        ));
                    });
            });
    }
}

fn spawn_cannonball(
    commands: &mut Commands,
    assets: &CombatAssets,
    origin: Vec3,
    vel: Vec3,
    from_player: bool,
    damage: f32,
) {
    commands.spawn((
        Cannonball {
            vel,
            from_player,
            damage,
            age: 0.0,
        },
        Mesh3d(assets.cannonball_mesh.clone()),
        MeshMaterial3d(assets.cannonball_mat.clone()),
        Transform::from_translation(origin),
    ));

    // White cannon smoke puff at muzzle
    commands.spawn((
        VfxBurst {
            age: 0.0,
            lifetime: 0.65,
            vel: Vec3::new(vel.x * 0.08, 2.2, vel.z * 0.08),
            start_scale: 0.65,
            end_scale: 2.5,
        },
        Mesh3d(assets.smoke_mesh.clone()),
        MeshMaterial3d(assets.smoke_mat.clone()),
        Transform::from_translation(origin),
    ));

    // Brief orange muzzle flash
    commands.spawn((
        VfxBurst {
            age: 0.0,
            lifetime: 0.14,
            vel: Vec3::ZERO,
            start_scale: 0.9,
            end_scale: 1.7,
        },
        Mesh3d(assets.smoke_mesh.clone()),
        MeshMaterial3d(assets.fire_mat.clone()),
        Transform::from_translation(origin),
    ));
}

#[allow(clippy::too_many_arguments)]
fn handle_player_cannons(
    mut commands: Commands,
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    mut fire_reqs: MessageReader<FireCannonRequest>,
    economy: Res<PlayerEconomy>,
    ui_state: Res<TradeUiState>,
    assets: Res<CombatAssets>,
    mut cannon_state: ResMut<PlayerCannonState>,
    mut sfx: MessageWriter<SfxEvent>,
    boat_q: Query<(&Transform, &Boat)>,
    pirate_q: Query<(&Transform, &PirateShip), Without<Boat>>,
) {
    let dt = time.delta_secs();
    cannon_state.max_cooldown = economy.cannon_reload();
    if cannon_state.cooldown > 0.0 {
        cannon_state.cooldown = (cannon_state.cooldown - dt).max(0.0);
    }
    if cannon_state.alert_cooldown > 0.0 {
        cannon_state.alert_cooldown = (cannon_state.alert_cooldown - dt).max(0.0);
    }

    let touch_fire = fire_reqs.read().count() > 0;

    if ui_state.is_modal_open() {
        return;
    }

    let fire_pressed =
        touch_fire || keys.just_pressed(KeyCode::KeyC) || keys.just_pressed(KeyCode::Enter);
    if !fire_pressed || cannon_state.cooldown > 0.0 {
        return;
    }

    let Ok((boat_tf, boat)) = boat_q.single() else {
        return;
    };

    cannon_state.cooldown = economy.cannon_reload();
    sfx.write(SfxEvent::CannonFire);

    let boat_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);
    let fwd = Vec2::new(boat.heading.cos(), boat.heading.sin());
    let right = Vec2::new(-fwd.y, fwd.x);
    let volley = economy.cannon_volley_count();
    let dmg = economy.cannon_damage();

    // Find nearest active pirate within 68 units for smart broadside aim-assist
    let nearest_pirate = pirate_q
        .iter()
        .filter(|(_, p)| matches!(p.state, PirateState::Patrol | PirateState::Chase))
        .map(|(ptf, p)| {
            let pxz = Vec2::new(ptf.translation.x, ptf.translation.z);
            let pvel = Vec2::new(p.heading.cos(), p.heading.sin()) * p.speed;
            (pxz, pvel, pxz.distance(boat_xz))
        })
        .filter(|(_, _, d)| *d < 68.0)
        .min_by(|a, b| a.2.partial_cmp(&b.2).unwrap_or(std::cmp::Ordering::Equal));

    if let Some((target_xz, target_vel, dist)) = nearest_pirate {
        // Predictive ballistic lead!
        let proj_speed = 46.0;
        let flight_time = (dist / proj_speed).clamp(0.25, 1.65);
        let aim_xz = target_xz + target_vel * (flight_time * 0.72);
        let to_aim = aim_xz - boat_xz;
        let horiz_dist = to_aim.length().max(4.0);
        let aim_dir = to_aim / horiz_dist;

        // Pick which side of hull faces target for muzzle offset
        let side_sign = if aim_dir.dot(right) >= 0.0 { 1.0 } else { -1.0 };

        for i in 0..volley {
            let offset_along = if volley == 1 {
                0.0
            } else {
                ((i as f32 / (volley - 1) as f32) - 0.5) * 3.2
            };
            let spread_angle = if volley == 1 {
                0.0
            } else {
                ((i as f32 / (volley - 1) as f32) - 0.5) * 0.075
            };
            let rot_dir = Vec2::new(
                aim_dir.x * spread_angle.cos() - aim_dir.y * spread_angle.sin(),
                aim_dir.x * spread_angle.sin() + aim_dir.y * spread_angle.cos(),
            );
            let spawn_xz = boat_xz + fwd * offset_along + right * (side_sign * 1.85);
            let gravity = 22.0;
            let t_arc = (horiz_dist / proj_speed).clamp(0.25, 1.65);
            let vy = 0.5 * gravity * t_arc - 0.5 / t_arc;

            spawn_cannonball(
                &mut commands,
                &assets,
                Vec3::new(spawn_xz.x, 1.9, spawn_xz.y),
                Vec3::new(rot_dir.x * proj_speed, vy.clamp(4.5, 18.0), rot_dir.y * proj_speed),
                true,
                dmg,
            );
        }
    } else {
        // No pirate nearby — fire a celebratory twin port & starboard broadside!
        for &side in &[-1.0_f32, 1.0_f32] {
            let dir = right * side;
            let spawn_xz = boat_xz + dir * 1.85;
            spawn_cannonball(
                &mut commands,
                &assets,
                Vec3::new(spawn_xz.x, 1.9, spawn_xz.y),
                Vec3::new(dir.x * 38.0, 9.5, dir.y * 38.0),
                true,
                dmg,
            );
        }
    }
}

fn is_in_safe_harbor(pos_xz: Vec2, archipelago: &Archipelago) -> bool {
    archipelago
        .islands
        .iter()
        .any(|isl| pos_xz.distance(isl.harbor_zone_center()) < 34.0)
}

fn update_pirate_ai_and_motion(
    mut commands: Commands,
    time: Res<Time>,
    wind: Res<Wind>,
    archipelago: Res<Archipelago>,
    ui_state: Res<TradeUiState>,
    assets: Res<CombatAssets>,
    mut voyage: ResMut<VoyageState>,
    mut cannon_state: ResMut<PlayerCannonState>,
    mut sfx: MessageWriter<SfxEvent>,
    boat_q: Query<(&Transform, &Boat), Without<PirateShip>>,
    mut pirate_q: Query<(&mut PirateShip, &mut Transform, &mut Visibility, &Children)>,
    mut vis_q: Query<&mut Transform, (With<PirateVisualRoot>, Without<PirateShip>, Without<Boat>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let wdir = wind.dir();

    let Ok((boat_tf, boat)) = boat_q.single() else {
        return;
    };
    let player_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);
    let player_vel = Vec2::new(boat.heading.cos(), boat.heading.sin()) * boat.speed;
    let player_safe = ui_state.is_docked() || is_in_safe_harbor(player_xz, &archipelago);

    for (mut pirate, mut tf, mut vis, children) in &mut pirate_q {
        match pirate.state {
            PirateState::Respawning => {
                *vis = Visibility::Hidden;
                pirate.respawn_timer -= dt;
                if pirate.respawn_timer <= 0.0 {
                    // Respawn back out on patrol loop (away from player!)
                    pirate.hp = pirate.max_hp;
                    pirate.state = PirateState::Patrol;
                    pirate.alert_spoken = false;
                    let ang = pirate.patrol_angle + PI;
                    let spawn_xz =
                        pirate.patrol_center + Vec2::new(ang.cos(), ang.sin()) * pirate.patrol_radius;
                    tf.translation = Vec3::new(spawn_xz.x, 0.0, spawn_xz.y);
                    *vis = Visibility::Visible;
                }
                continue;
            }
            PirateState::Sinking => {
                pirate.sink_timer += dt * 0.55;
                let sink_t = pirate.sink_timer.clamp(0.0, 1.0);
                for child in children.iter() {
                    if let Ok(mut vtf) = vis_q.get_mut(child) {
                        vtf.translation.y = -sink_t * 6.5;
                        vtf.rotation = Quat::from_rotation_x(sink_t * 1.15);
                    }
                }
                if pirate.sink_timer >= 1.0 {
                    pirate.state = PirateState::Respawning;
                    pirate.respawn_timer = 48.0;
                    *vis = Visibility::Hidden;
                }
                continue;
            }
            PirateState::Patrol | PirateState::Chase => {}
        }

        let pos_xz = Vec2::new(tf.translation.x, tf.translation.z);
        let dist_player = pos_xz.distance(player_xz);

        // State transitions (respecting Safe Harbors!)
        if player_safe || dist_player > 95.0 {
            pirate.state = PirateState::Patrol;
            pirate.alert_spoken = false;
        } else if dist_player < 64.0 && pirate.state == PirateState::Patrol {
            pirate.state = PirateState::Chase;
            if !pirate.alert_spoken && cannon_state.alert_cooldown <= 0.0 {
                pirate.alert_spoken = true;
                cannon_state.alert_cooldown = 8.0;
                sfx.write(SfxEvent::PirateAlert);
                voyage.show_toast(
                    format!("Pirates Spotted: {}!", pirate.name),
                    "Press [C] to fire cannons — or flee to a Safe Harbor!",
                    4.2,
                );
            }
        }

        // Steering target
        let desired_point = match pirate.state {
            PirateState::Patrol => {
                pirate.patrol_angle = (pirate.patrol_angle + dt * 0.28) % TAU;
                pirate.patrol_center
                    + Vec2::new(pirate.patrol_angle.cos(), pirate.patrol_angle.sin())
                        * pirate.patrol_radius
            }
            PirateState::Chase => {
                // Orbit/flank around player at ~26 units for cinematic broadside duels!
                let to_pirate = (pos_xz - player_xz).normalize_or_zero();
                let tangent = Vec2::new(-to_pirate.y, to_pirate.x);
                if dist_player > 34.0 {
                    player_xz + tangent * 12.0
                } else if dist_player < 20.0 {
                    player_xz + to_pirate * 28.0 + tangent * 16.0
                } else {
                    player_xz + to_pirate * 26.0 + tangent * 20.0
                }
            }
            _ => pos_xz,
        };

        let to_desired = desired_point - pos_xz;
        let desired_heading = to_desired.y.atan2(to_desired.x);
        let steer_diff = angle_diff(pirate.heading, desired_heading);
        pirate.heading = (pirate.heading + steer_diff.clamp(-1.45, 1.45) * dt) % TAU;

        let target_speed = if pirate.state == PirateState::Chase {
            pirate.max_speed
        } else {
            pirate.max_speed * 0.68
        };
        pirate.speed += (target_speed - pirate.speed) * (dt * 2.5).min(1.0);

        let fwd = Vec2::new(pirate.heading.cos(), pirate.heading.sin());
        let mut next_xz = pos_xz + fwd * pirate.speed * dt;

        // Keep pirates within world bounds and smoothly sliding around islands
        if next_xz.length() > WORLD_HALF_EXTENT - 15.0 {
            next_xz = next_xz.normalize() * (WORLD_HALF_EXTENT - 15.0);
        }
        for island in &archipelago.islands {
            let rel = next_xz - island.position;
            let dist = rel.length();
            if dist < island.land_radius * 1.4 + 4.0 {
                let ang = rel.y.atan2(rel.x);
                let min_r = island.shore_radius_at(ang) + 4.0;
                if dist < min_r {
                    let push = if dist > 0.001 { rel / dist } else { Vec2::X };
                    next_xz = island.position + push * min_r;
                }
            }
        }

        tf.translation.x = next_xz.x;
        tf.translation.z = next_xz.y;
        tf.rotation = Quat::from_rotation_y(-pirate.heading);

        // Wave bobbing on visual sub-root
        let wave_y = ocean_wave_height(next_xz.x, next_xz.y, t, wdir);
        let rock = (t * 2.4 + pirate.id as f32).sin() * 0.09;
        for child in children.iter() {
            if let Ok(mut vtf) = vis_q.get_mut(child) {
                vtf.translation.y = wave_y + 0.14;
                vtf.rotation = Quat::from_euler(EulerRot::ZXY, rock * 0.5, rock, 0.0);
            }
        }

        // Pirate broadside firing when chasing in range!
        if pirate.state == PirateState::Chase {
            pirate.fire_cooldown -= dt;
            if pirate.fire_cooldown <= 0.0 && dist_player < 52.0 && !player_safe {
                pirate.fire_cooldown = 2.45 + (t * 3.7 + pirate.id as f32).sin().abs() * 0.7;
                let proj_speed = 38.0;
                let flight_t = (dist_player / proj_speed).clamp(0.3, 1.7);
                // Slight inaccuracy so player maneuvering & wind-dodging shines!
                let err_ang = (t * 5.3 + pirate.id as f32 * 2.1).sin() * 0.10;
                let raw_aim = (player_xz + player_vel * (flight_t * 0.45)) - next_xz;
                let hdist = raw_aim.length().max(4.0);
                let base_dir = raw_aim / hdist;
                let aim_dir = Vec2::new(
                    base_dir.x * err_ang.cos() - base_dir.y * err_ang.sin(),
                    base_dir.x * err_ang.sin() + base_dir.y * err_ang.cos(),
                );
                let gravity = 22.0;
                let vy = (0.5 * gravity * flight_t - 0.5 / flight_t).clamp(4.5, 17.5);
                let origin = Vec3::new(next_xz.x + aim_dir.x * 2.0, 2.0, next_xz.y + aim_dir.y * 2.0);
                spawn_cannonball(
                    &mut commands,
                    &assets,
                    origin,
                    Vec3::new(aim_dir.x * proj_speed, vy, aim_dir.y * proj_speed),
                    false,
                    14.0 + pirate.id as f32 * 2.0,
                );
                sfx.write(SfxEvent::CannonFire);
            }
        }
    }
}

fn update_cannonballs(
    mut commands: Commands,
    time: Res<Time>,
    wind: Res<Wind>,
    archipelago: Res<Archipelago>,
    assets: Res<CombatAssets>,
    mut economy: ResMut<PlayerEconomy>,
    mut voyage: ResMut<VoyageState>,
    mut ui_state: ResMut<TradeUiState>,
    mut sfx: MessageWriter<SfxEvent>,
    mut ball_q: Query<(Entity, &mut Cannonball, &mut Transform)>,
    mut boat_q: Query<(&mut Transform, &mut Boat), Without<Cannonball>>,
    mut pirate_q: Query<(&Transform, &mut PirateShip), (Without<Cannonball>, Without<Boat>)>,
) {
    let dt = time.delta_secs().min(0.05);
    let t = time.elapsed_secs();
    let wdir = wind.dir();
    let gravity = 22.0;

    let Ok((mut boat_tf, mut boat)) = boat_q.single_mut() else {
        return;
    };
    let player_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);

    for (entity, mut ball, mut tf) in &mut ball_q {
        ball.age += dt;
        ball.vel.y -= gravity * dt;
        tf.translation += ball.vel * dt;

        let b_xz = Vec2::new(tf.translation.x, tf.translation.z);
        let mut hit = false;

        if ball.from_player {
            // Check hit against any active pirate ship
            for (ptf, mut pirate) in &mut pirate_q {
                if !matches!(pirate.state, PirateState::Patrol | PirateState::Chase) {
                    continue;
                }
                let p_xz = Vec2::new(ptf.translation.x, ptf.translation.z);
                if b_xz.distance(p_xz) < 4.6 && tf.translation.y < 6.5 {
                    hit = true;
                    pirate.hp = (pirate.hp - ball.damage).max(0.0);
                    pirate.state = PirateState::Chase;
                    sfx.write(SfxEvent::HullHit);

                    // Fiery impact burst
                    commands.spawn((
                        VfxBurst {
                            age: 0.0,
                            lifetime: 0.35,
                            vel: Vec3::new(0.0, 3.2, 0.0),
                            start_scale: 0.8,
                            end_scale: 2.6,
                        },
                        Mesh3d(assets.smoke_mesh.clone()),
                        MeshMaterial3d(assets.fire_mat.clone()),
                        Transform::from_translation(tf.translation),
                    ));

                    if pirate.hp <= 0.0 {
                        pirate.state = PirateState::Sinking;
                        pirate.sink_timer = 0.0;
                        economy.pirates_sunk += 1;
                        sfx.write(SfxEvent::PirateSunk);

                        let bonus_good = GoodId::ALL[(pirate.id * 2 + economy.pirates_sunk as usize) % GoodId::ALL.len()];
                        let bonus_qty = 1 + (pirate.id as u32 % 2);
                        spawn_loot_chest(
                            &mut commands,
                            &assets,
                            p_xz,
                            pirate.bounty_gold,
                            bonus_good,
                            bonus_qty,
                        );

                        voyage.show_toast(
                            format!("Sunk {}!", pirate.name),
                            format!(
                                "Sail over the golden chest to loot ${} + {}!",
                                pirate.bounty_gold,
                                bonus_good.name()
                            ),
                            5.0,
                        );
                    }
                    break;
                }
            }
        } else {
            // Pirate cannonball checking hit on player boat (protected while docked!)
            if !ui_state.is_docked() && b_xz.distance(player_xz) < 3.8 && tf.translation.y < 5.5 {
                hit = true;
                economy.hull_hp = (economy.hull_hp - ball.damage).max(0.0);
                sfx.write(SfxEvent::HullHit);

                commands.spawn((
                    VfxBurst {
                        age: 0.0,
                        lifetime: 0.32,
                        vel: Vec3::new(0.0, 2.8, 0.0),
                        start_scale: 0.7,
                        end_scale: 2.2,
                    },
                    Mesh3d(assets.smoke_mesh.clone()),
                    MeshMaterial3d(assets.fire_mat.clone()),
                    Transform::from_translation(tf.translation),
                ));

                if economy.hull_hp <= 0.0 {
                    let (gold_lost, cargo_lost) = economy.apply_defeat_penalty();
                    let home = archipelago.islands[0].harbor_zone_center() + Vec2::new(4.0, -2.0);
                    boat_tf.translation.x = home.x;
                    boat_tf.translation.z = home.y;
                    boat.speed = 0.0;
                    boat.sail_level = 0.0;
                    ui_state.dirty = true;
                    sfx.write(SfxEvent::PlayerSunk);
                    voyage.show_toast(
                        "Hull Breached! Rescued to Palm Haven",
                        format!(
                            "Ship repaired! Salvage fee: ${} gold, {} cargo lost",
                            gold_lost, cargo_lost
                        ),
                        6.0,
                    );
                }
            }
        }

        if hit {
            commands.entity(entity).despawn();
            continue;
        }

        // Splash into ocean waves!
        let wy = ocean_wave_height(b_xz.x, b_xz.y, t, wdir);
        if tf.translation.y <= wy || ball.age > 4.0 {
            sfx.write(SfxEvent::WaterSplash);
            commands.spawn((
                VfxBurst {
                    age: 0.0,
                    lifetime: 0.55,
                    vel: Vec3::new(0.0, 4.2, 0.0),
                    start_scale: 0.6,
                    end_scale: 2.3,
                },
                Mesh3d(assets.splash_mesh.clone()),
                MeshMaterial3d(assets.splash_mat.clone()),
                Transform::from_xyz(b_xz.x, wy + 0.3, b_xz.y),
            ));
            commands.entity(entity).despawn();
        }
    }
}

fn spawn_loot_chest(
    commands: &mut Commands,
    assets: &CombatAssets,
    pos_xz: Vec2,
    gold: u32,
    bonus_good: GoodId,
    bonus_qty: u32,
) {
    commands
        .spawn((
            PirateLootChest {
                pos_xz,
                gold,
                bonus_good,
                bonus_qty,
                phase: pos_xz.x * 0.1,
                age: 0.0,
            },
            Transform::from_xyz(pos_xz.x, 0.8, pos_xz.y),
            Visibility::default(),
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(assets.chest_body_mesh.clone()),
                MeshMaterial3d(assets.chest_wood_mat.clone()),
            ));
            c.spawn((
                Mesh3d(assets.chest_trim_mesh.clone()),
                MeshMaterial3d(assets.chest_gold_mat.clone()),
                Transform::from_xyz(0.0, 0.25, 0.0),
            ));
            c.spawn((
                Mesh3d(assets.chest_ring_mesh.clone()),
                MeshMaterial3d(assets.chest_ring_mat.clone()),
                Transform::from_xyz(0.0, -0.45, 0.0),
            ));
        });
}

fn update_loot_chests(
    mut commands: Commands,
    time: Res<Time>,
    wind: Res<Wind>,
    mut economy: ResMut<PlayerEconomy>,
    mut voyage: ResMut<VoyageState>,
    mut ui_state: ResMut<TradeUiState>,
    mut sfx: MessageWriter<SfxEvent>,
    boat_q: Query<&Transform, With<Boat>>,
    mut chest_q: Query<(Entity, &mut PirateLootChest, &mut Transform), Without<Boat>>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let wdir = wind.dir();
    let Ok(boat_tf) = boat_q.single() else {
        return;
    };
    let player_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);

    for (entity, mut chest, mut tf) in &mut chest_q {
        chest.age += dt;
        let wy = ocean_wave_height(chest.pos_xz.x, chest.pos_xz.y, t, wdir);
        tf.translation.y = wy + 0.85 + (t * 2.8 + chest.phase).sin() * 0.22;
        tf.rotate_y(dt * 1.1);

        if player_xz.distance(chest.pos_xz) < 7.8 {
            economy.money += chest.gold;
            let free = economy.cargo_free();
            let added = chest.bonus_qty.min(free);
            if added > 0 {
                let gi = chest.bonus_good.index();
                let old_q = economy.cargo[gi] as f32;
                let new_q = economy.cargo[gi] + added;
                economy.cargo[gi] = new_q;
                // Looted goods have $0 cost basis -> pure profit!
                economy.avg_cost[gi] = (old_q * economy.avg_cost[gi]) / new_q as f32;
            }
            sfx.write(SfxEvent::Coin);
            let cargo_msg = if added > 0 {
                format!(" + {}x {}!", added, chest.bonus_good.name())
            } else {
                " (Hold full — gold claimed!)".to_string()
            };
            voyage.show_toast(
                format!("Pirate Treasure Looted! +${} Gold", chest.gold),
                format!("Plundered from defeated pirates{}", cargo_msg),
                4.5,
            );
            ui_state.dirty = true;
            commands.entity(entity).despawn();
        } else if chest.age > 90.0 {
            commands.entity(entity).despawn();
        }
    }
}

fn update_vfx_bursts(
    mut commands: Commands,
    time: Res<Time>,
    mut q: Query<(Entity, &mut VfxBurst, &mut Transform)>,
) {
    let dt = time.delta_secs().min(0.05);
    for (entity, mut fx, mut tf) in &mut q {
        fx.age += dt;
        if fx.age >= fx.lifetime {
            commands.entity(entity).despawn();
            continue;
        }
        let frac = (fx.age / fx.lifetime).clamp(0.0, 1.0);
        tf.translation += fx.vel * dt;
        fx.vel.y -= 8.0 * dt;
        let sc = fx.start_scale + (fx.end_scale - fx.start_scale) * frac;
        let shrink = if frac > 0.72 {
            1.0 - (frac - 0.72) / 0.28
        } else {
            1.0
        };
        tf.scale = Vec3::splat((sc * shrink).max(0.05));
    }
}

fn update_pirate_hp_bars(
    pirate_q: Query<&PirateShip>,
    mut container_q: Query<(&PirateHpBarContainer, &mut Visibility)>,
    mut fill_q: Query<(&PirateHpBarFill, &mut Transform)>,
) {
    for (cont, mut vis) in &mut container_q {
        if let Some(p) = pirate_q.iter().find(|p| p.id == cont.pirate_id) {
            let show = matches!(p.state, PirateState::Chase)
                || (matches!(p.state, PirateState::Patrol) && p.hp < p.max_hp);
            *vis = if show {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }

    for (fill, mut tf) in &mut fill_q {
        if let Some(p) = pirate_q.iter().find(|p| p.id == fill.pirate_id) {
            let ratio = (p.hp / p.max_hp).clamp(0.0, 1.0);
            tf.scale.x = ratio.max(0.001);
            tf.translation.x = -(1.0 - ratio) * 2.05;
        }
    }
}
