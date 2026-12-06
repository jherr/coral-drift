use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::audio::SfxEvent;
use crate::boat::Boat;
use crate::trade::PlayerEconomy;
use crate::world::{Archipelago, IslandDef, IslandStyle, VoyageState, Wind, ocean_wave_height};

pub struct IslandsPlugin;

impl Plugin for IslandsPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_archipelago)
            .add_systems(
                Update,
                (
                    animate_palms_and_landmarks,
                    update_island_flags_and_beacons,
                    update_floating_pearls,
                ),
            );
    }
}

#[derive(Component)]
pub struct PalmCrown {
    pub phase: f32,
    pub base_rot: Quat,
}

#[derive(Component)]
pub struct LighthouseBeam;

#[derive(Component)]
pub struct IslandFlag {
    pub island_id: usize,
    pub raised_t: f32,
    pub colored_discovered: bool,
}

#[derive(Component)]
pub struct TargetHarborRing {
    pub island_id: usize,
}

#[derive(Component)]
pub struct FloatingPearl {
    pub home_xz: Vec2,
    pub phase: f32,
    pub collected: bool,
    pub respawn_timer: f32,
}

/// Evaluates stylized island height at normalized radial distance `r_norm` (0 = center, 1 = shoreline)
/// and angle `angle`.
fn island_height_at(island: &IslandDef, r_norm: f32, angle: f32) -> f32 {
    if r_norm >= 1.0 {
        // Gentle submerged sandy shelf tapering beneath the turquoise water
        let t = ((r_norm - 1.0) / 0.55).clamp(0.0, 1.0);
        return -t * t * 3.2;
    }

    let inv = 1.0 - r_norm;
    let detail = (angle * 3.0 + island.seed * 2.1).sin() * 0.14
        + (angle * 5.0 - island.seed * 1.4).cos() * 0.08;

    let base_hill = match island.style {
        IslandStyle::CoralAtoll => {
            // Ring-shaped tropical atoll with a shallow lagoon basin in the center
            let ring = (r_norm * PI).sin().powf(1.4);
            let inner_dip = if r_norm < 0.36 {
                -0.8 * (1.0 - r_norm / 0.36)
            } else {
                0.0
            };
            ring * island.max_height * (0.85 + detail) + inner_dip
        }
        IslandStyle::VolcanoPeak => {
            // Dramatic cone with a sunken caldera crater at the peak
            let cone = inv.powf(1.35) * island.max_height * (0.95 + detail * 0.5);
            let crater = if r_norm < 0.24 {
                let c = 1.0 - r_norm / 0.24;
                c * c * 5.2
            } else {
                0.0
            };
            cone - crater
        }
        IslandStyle::EmeraldCove => {
            // Lush twin peaks
            let ridge = (angle * 2.0 + island.seed).cos() * 0.35 + 0.65;
            inv.powf(1.15) * island.max_height * (0.68 + 0.42 * ridge + detail * 0.4)
        }
        IslandStyle::StarfishShoal => {
            // Low breezy sandy cay
            inv.powf(0.85) * island.max_height * (0.88 + detail * 0.45)
        }
        _ => {
            // Smooth stepped tropical hill with inviting beach apron
            let beach_shelf = smoothstep(0.0, 0.25, inv) * 1.15;
            let main_hill = smoothstep(0.18, 0.96, inv).powf(1.25)
                * (island.max_height - 1.15)
                * (0.9 + detail);
            beach_shelf + main_hill
        }
    };

    // Soft coastal bevel right near r_norm = 1.0 so beach meets water gracefully
    let coastal_blend = smoothstep(0.0, 0.12, inv);
    base_hill * coastal_blend
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn terrain_vertex_color(island: &IslandDef, height: f32, r_norm: f32) -> [f32; 4] {
    // Colors in linear RGB for Bevy StandardMaterial vertex colors
    let wet_sand = Vec3::new(0.76, 0.66, 0.40);
    let warm_sand = Vec3::new(0.95, 0.84, 0.52);
    let palm_grass = Vec3::new(0.16, 0.58, 0.14);
    let lush_emerald = Vec3::new(0.07, 0.36, 0.11);
    let coastal_rock = Vec3::new(0.36, 0.34, 0.30);
    let basalt_rock = Vec3::new(0.12, 0.11, 0.12);
    let lava_glow = Vec3::new(0.95, 0.28, 0.04);

    let col = if height < 0.25 {
        wet_sand
    } else if height < 1.55 {
        let t = smoothstep(0.25, 1.55, height);
        wet_sand.lerp(warm_sand, t)
    } else if height < 2.65 {
        let t = smoothstep(1.55, 2.65, height);
        warm_sand.lerp(palm_grass, t)
    } else if island.style == IslandStyle::VolcanoPeak {
        if r_norm < 0.16 && height > 12.0 {
            lava_glow
        } else if height < 8.5 {
            let t = smoothstep(2.65, 8.5, height);
            palm_grass.lerp(lush_emerald, t)
        } else {
            let t = smoothstep(8.5, 15.0, height);
            lush_emerald.lerp(basalt_rock, t)
        }
    } else if height < 8.0 {
        let t = smoothstep(2.65, 8.0, height);
        palm_grass.lerp(lush_emerald, t)
    } else {
        let t = smoothstep(8.0, 14.5, height);
        lush_emerald.lerp(coastal_rock, t)
    };

    [col.x, col.y, col.z, 1.0]
}

fn build_island_mesh(island: &IslandDef) -> Mesh {
    let rings: u32 = 24;
    let segments: u32 = 48;

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    // Center vertex
    let h0 = island_height_at(island, 0.0, 0.0);
    positions.push([0.0, h0, 0.0]);
    normals.push([0.0, 1.0, 0.0]);
    uvs.push([0.5, 0.5]);
    colors.push(terrain_vertex_color(island, h0, 0.0));

    // Concentric rings from r_norm = 0.06 out to 1.48 (submerged shelf)
    for ir in 1..=rings {
        let r_norm = (ir as f32 / rings as f32) * 1.48;
        for is in 0..segments {
            let angle = (is as f32 / segments as f32) * TAU;
            let shore_r = island.shore_radius_at(angle);
            let r = shore_r * r_norm;
            let x = angle.cos() * r;
            let z = angle.sin() * r;
            let y = island_height_at(island, r_norm, angle);

            positions.push([x, y, z]);
            normals.push([0.0, 1.0, 0.0]);
            uvs.push([0.5 + angle.cos() * r_norm * 0.5, 0.5 + angle.sin() * r_norm * 0.5]);
            colors.push(terrain_vertex_color(island, y, r_norm));
        }
    }

    // Center fan triangles
    for is in 0..segments {
        let next = (is + 1) % segments;
        indices.push(0);
        indices.push(1 + next);
        indices.push(1 + is);
    }

    // Ring quads
    for ir in 1..rings {
        let ring0 = 1 + (ir - 1) * segments;
        let ring1 = 1 + ir * segments;
        for is in 0..segments {
            let next = (is + 1) % segments;
            let a = ring0 + is;
            let b = ring0 + next;
            let c = ring1 + is;
            let d = ring1 + next;

            indices.extend_from_slice(&[a, b, c, b, d, c]);
        }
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
    mesh.compute_smooth_normals();
    mesh
}

fn spawn_palm_tree(
    parent: &mut ChildSpawnerCommands,
    pos: Vec3,
    lean_angle: f32,
    height_scale: f32,
    phase: f32,
    trunk_mesh: &Handle<Mesh>,
    frond_mesh: &Handle<Mesh>,
    coconut_mesh: &Handle<Mesh>,
    trunk_mat: &Handle<StandardMaterial>,
    frond_mat: &Handle<StandardMaterial>,
    coconut_mat: &Handle<StandardMaterial>,
) {
    // Curved segmented trunk leaning cheerfully toward the sea
    let segs = 4;
    let lean_dir = Vec3::new(lean_angle.cos(), 0.0, lean_angle.sin());
    let mut cursor = pos;

    for s in 0..segs {
        let frac = s as f32 / segs as f32;
        let seg_h = 1.45 * height_scale;
        let tilt = (0.14 + frac * 0.24) * height_scale.min(1.2);
        let step_vec = Vec3::new(
            lean_dir.x * tilt.sin() * seg_h,
            tilt.cos() * seg_h,
            lean_dir.z * tilt.sin() * seg_h,
        );
        let mid = cursor + step_vec * 0.5;
        let radius_scale = (1.0 - frac * 0.35) * height_scale.sqrt();

        let rot = Quat::from_rotation_arc(Vec3::Y, step_vec.normalize());
        parent.spawn((
            Mesh3d(trunk_mesh.clone()),
            MeshMaterial3d(trunk_mat.clone()),
            Transform::from_translation(mid)
                .with_rotation(rot)
                .with_scale(Vec3::new(radius_scale, seg_h / 1.45, radius_scale)),
        ));
        cursor += step_vec;
    }

    // Swaying crown with coconuts & radiating arched palm fronds
    let base_rot = Quat::from_rotation_y(lean_angle);
    parent
        .spawn((
            PalmCrown { phase, base_rot },
            Transform::from_translation(cursor).with_rotation(base_rot),
            Visibility::default(),
        ))
        .with_children(|crown| {
            // 3 little coconuts under the fronds
            for c in 0..3 {
                let ca = c as f32 * TAU / 3.0;
                crown.spawn((
                    Mesh3d(coconut_mesh.clone()),
                    MeshMaterial3d(coconut_mat.clone()),
                    Transform::from_xyz(ca.cos() * 0.32, -0.22, ca.sin() * 0.32),
                ));
            }
            // 7 arched palm fronds radiating outward
            let frond_count = 7;
            for f in 0..frond_count {
                let fa = (f as f32 / frond_count as f32) * TAU + (f % 2) as f32 * 0.15;
                let droop = 0.45 + (f % 2) as f32 * 0.22;
                let f_scale = (0.85 + (f % 3) as f32 * 0.14) * height_scale;
                let rot = Quat::from_rotation_y(fa) * Quat::from_rotation_z(-droop);
                let dir = rot * Vec3::X;
                crown.spawn((
                    Mesh3d(frond_mesh.clone()),
                    MeshMaterial3d(frond_mat.clone()),
                    Transform::from_translation(dir * (1.55 * f_scale))
                        .with_rotation(rot)
                        .with_scale(Vec3::new(f_scale, f_scale, f_scale)),
                ));
            }
        });
}

fn spawn_archipelago(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    archipelago: Res<Archipelago>,
) {
    // Shared materials
    let terrain_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.88,
        metallic: 0.0,
        ..default()
    });
    let trunk_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.56, 0.38, 0.22),
        perceptual_roughness: 0.9,
        ..default()
    });
    let frond_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.18, 0.66, 0.22),
        perceptual_roughness: 0.72,
        ..default()
    });
    let coconut_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.36, 0.22, 0.10),
        perceptual_roughness: 0.85,
        ..default()
    });
    let dock_wood_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.54, 0.36, 0.20),
        perceptual_roughness: 0.85,
        ..default()
    });
    let rock_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.56, 0.54, 0.49),
        perceptual_roughness: 0.92,
        ..default()
    });
    let lantern_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.90, 0.48),
        emissive: LinearRgba::rgb(2.2, 1.5, 0.35),
        perceptual_roughness: 0.2,
        ..default()
    });
    let white_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.95, 0.92),
        perceptual_roughness: 0.7,
        ..default()
    });
    let red_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.86, 0.22, 0.20),
        perceptual_roughness: 0.65,
        ..default()
    });
    let thatch_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.84, 0.70, 0.38),
        perceptual_roughness: 0.95,
        ..default()
    });
    let coral_pink_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.96, 0.44, 0.52),
        perceptual_roughness: 0.7,
        ..default()
    });
    let lava_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.35, 0.05),
        emissive: LinearRgba::rgb(3.5, 0.95, 0.12),
        perceptual_roughness: 0.4,
        ..default()
    });
    let ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(1.0, 0.86, 0.25, 0.72),
        emissive: LinearRgba::rgb(0.9, 0.72, 0.15),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    // Shared prop meshes
    let trunk_mesh = meshes.add(Cylinder::new(0.28, 1.52));
    let frond_mesh = meshes.add(Cuboid::new(3.2, 0.09, 0.78));
    let coconut_mesh = meshes.add(Sphere::new(0.24));
    let rock_mesh = meshes.add(Sphere::new(1.0).mesh().ico(1).unwrap());
    let dock_piling_mesh = meshes.add(Cylinder::new(0.24, 3.6));
    let dock_deck_mesh = meshes.add(Cuboid::new(9.2, 0.28, 3.2));
    let pole_mesh = meshes.add(Cylinder::new(0.11, 7.0));
    let flag_mesh = meshes.add(Cuboid::new(2.2, 1.15, 0.06));
    let harbor_ring_mesh = meshes.add(Torus::new(6.5, 7.25));

    for island in &archipelago.islands {
        let terrain_mesh = meshes.add(build_island_mesh(island));
        let flag_mat = materials.add(StandardMaterial {
            base_color: if island.discovered {
                Color::srgb(0.98, 0.45, 0.24)
            } else {
                Color::srgb(0.76, 0.78, 0.80)
            },
            emissive: if island.discovered {
                LinearRgba::rgb(0.35, 0.12, 0.04)
            } else {
                LinearRgba::BLACK
            },
            perceptual_roughness: 0.6,
            ..default()
        });

        let dock_dir = Vec2::new(island.dock_angle.cos(), island.dock_angle.sin());
        let dock_shore_r = island.shore_radius_at(island.dock_angle);

        commands
            .spawn((
                Transform::from_xyz(island.position.x, 0.0, island.position.y),
                Visibility::default(),
            ))
            .with_children(|isl| {
                // Organic sculpted island terrain
                isl.spawn((
                    Mesh3d(terrain_mesh),
                    MeshMaterial3d(terrain_mat.clone()),
                ));

                // Wooden Pier / Dock jutting into the cove
                let dock_center_r = dock_shore_r + 3.0;
                let dock_pos = Vec3::new(dock_dir.x * dock_center_r, 0.85, dock_dir.y * dock_center_r);
                let dock_rot = Quat::from_rotation_y(-island.dock_angle);

                isl.spawn((
                    Transform::from_translation(dock_pos).with_rotation(dock_rot),
                    Visibility::default(),
                ))
                .with_children(|dock| {
                    // Main timber deck
                    dock.spawn((
                        Mesh3d(dock_deck_mesh.clone()),
                        MeshMaterial3d(dock_wood_mat.clone()),
                    ));
                    // 6 dock pilings
                    for px in [-3.6, 0.0, 3.6] {
                        for pz in [-1.35, 1.35] {
                            dock.spawn((
                                Mesh3d(dock_piling_mesh.clone()),
                                MeshMaterial3d(dock_wood_mat.clone()),
                                Transform::from_xyz(px, -0.9, pz),
                            ));
                        }
                    }
                    // Harbor Lantern post at pier end
                    dock.spawn((
                        Mesh3d(meshes.add(Cylinder::new(0.10, 2.8))),
                        MeshMaterial3d(dock_wood_mat.clone()),
                        Transform::from_xyz(4.1, 1.4, -1.25),
                    ));
                    dock.spawn((
                        Mesh3d(meshes.add(Sphere::new(0.36))),
                        MeshMaterial3d(lantern_mat.clone()),
                        Transform::from_xyz(4.1, 2.85, -1.25),
                    ));
                });

                // Discovery Flagpole on the beach near the dock
                let flag_ang = island.dock_angle + 0.28;
                let flag_r = island.shore_radius_at(flag_ang) * 0.78;
                let flag_h = island_height_at(island, 0.78, flag_ang);
                let flag_base = Vec3::new(flag_ang.cos() * flag_r, flag_h, flag_ang.sin() * flag_r);
                isl.spawn((
                    Mesh3d(pole_mesh.clone()),
                    MeshMaterial3d(white_mat.clone()),
                    Transform::from_translation(flag_base + Vec3::Y * 3.5),
                ));
                let init_flag_y = if island.discovered { 6.2 } else { 2.2 };
                isl.spawn((
                    IslandFlag {
                        island_id: island.id,
                        raised_t: if island.discovered { 1.0 } else { 0.0 },
                        colored_discovered: island.discovered,
                    },
                    Mesh3d(flag_mesh.clone()),
                    MeshMaterial3d(flag_mat),
                    Transform::from_translation(flag_base + Vec3::new(1.1, init_flag_y, 0.0)),
                ));

                // Target Harbor Beacon Ring floating just outside the dock (shown only when this island is the active target)
                let harbor_rel = dock_dir * (island.land_radius + 10.5);
                isl.spawn((
                    TargetHarborRing {
                        island_id: island.id,
                    },
                    Mesh3d(harbor_ring_mesh.clone()),
                    MeshMaterial3d(ring_mat.clone()),
                    Transform::from_xyz(harbor_rel.x, 0.55, harbor_rel.y),
                ));

                // Lush Palm Trees distributed organically around the island
                let palm_count = match island.style {
                    IslandStyle::VolcanoPeak => 8,
                    IslandStyle::StarfishShoal => 7,
                    _ => 11,
                };
                for p in 0..palm_count {
                    let frac = p as f32 / palm_count as f32;
                    let ang = frac * TAU + island.seed * 0.73;
                    // Leave space right by the dock
                    let d_ang = (ang - island.dock_angle).sin().abs()
                        + (1.0 - (ang - island.dock_angle).cos()) * 0.5;
                    if d_ang < 0.36 {
                        continue;
                    }
                    let r_norm = match island.style {
                        IslandStyle::CoralAtoll => 0.46 + (p % 3) as f32 * 0.12,
                        IslandStyle::VolcanoPeak => 0.58 + (p % 3) as f32 * 0.11,
                        _ => 0.34 + (p % 4) as f32 * 0.14,
                    };
                    let shore_r = island.shore_radius_at(ang);
                    let r = shore_r * r_norm;
                    let h = island_height_at(island, r_norm, ang);
                    if h < 0.65 {
                        continue;
                    }
                    let scale = 0.85 + ((island.seed * 7.0 + p as f32 * 1.9).sin() * 0.5 + 0.5) * 0.48;
                    spawn_palm_tree(
                        isl,
                        Vec3::new(ang.cos() * r, h - 0.15, ang.sin() * r),
                        ang + ((p as f32 * 2.3).sin() * 0.35),
                        scale,
                        island.seed + p as f32 * 1.1,
                        &trunk_mesh,
                        &frond_mesh,
                        &coconut_mesh,
                        &trunk_mat,
                        &frond_mat,
                        &coconut_mat,
                    );
                }

                // Coastal boulders & rocks
                for k in 0..7 {
                    let ang = (k as f32 / 7.0) * TAU + island.seed * 1.9;
                    let r_norm = 0.74 + (k % 3) as f32 * 0.11;
                    let r = island.shore_radius_at(ang) * r_norm;
                    let h = island_height_at(island, r_norm, ang);
                    let sc = 0.9 + (k % 3) as f32 * 0.65;
                    isl.spawn((
                        Mesh3d(rock_mesh.clone()),
                        MeshMaterial3d(rock_mat.clone()),
                        Transform::from_xyz(ang.cos() * r, h + sc * 0.15, ang.sin() * r)
                            .with_rotation(Quat::from_euler(
                                EulerRot::XYZ,
                                k as f32,
                                island.seed + k as f32,
                                0.3,
                            ))
                            .with_scale(Vec3::new(sc * 1.25, sc * 0.78, sc)),
                    ));
                }

                // Unique Landmark per Island Archetype
                let center_h = island_height_at(island, 0.0, 0.0);
                match island.style {
                    IslandStyle::BeachHaven => {
                        // Cozy thatched beach hut
                        let hut_pos = Vec3::new(-3.5, island_height_at(island, 0.25, 2.5), 2.5);
                        isl.spawn((
                            Mesh3d(meshes.add(Cylinder::new(2.2, 2.5))),
                            MeshMaterial3d(white_mat.clone()),
                            Transform::from_translation(hut_pos + Vec3::Y * 1.2),
                        ));
                        isl.spawn((
                            Mesh3d(meshes.add(Cone::new(3.4, 2.4))),
                            MeshMaterial3d(thatch_mat.clone()),
                            Transform::from_translation(hut_pos + Vec3::Y * 3.5),
                        ));
                    }
                    IslandStyle::LighthouseKey => {
                        // Iconic red & white striped lighthouse with rotating golden beacon!
                        let base_y = center_h - 0.5;
                        for tier in 0..5 {
                            let r_tier = 2.4 - tier as f32 * 0.24;
                            let mat = if tier % 2 == 0 {
                                white_mat.clone()
                            } else {
                                red_mat.clone()
                            };
                            isl.spawn((
                                Mesh3d(meshes.add(Cylinder::new(r_tier, 2.6))),
                                MeshMaterial3d(mat),
                                Transform::from_xyz(0.0, base_y + 1.3 + tier as f32 * 2.55, 0.0),
                            ));
                        }
                        let lantern_y = base_y + 14.3;
                        isl.spawn((
                            Mesh3d(meshes.add(Cylinder::new(1.55, 1.8))),
                            MeshMaterial3d(lantern_mat.clone()),
                            Transform::from_xyz(0.0, lantern_y, 0.0),
                        ));
                        isl.spawn((
                            Mesh3d(meshes.add(Cone::new(1.9, 1.8))),
                            MeshMaterial3d(red_mat.clone()),
                            Transform::from_xyz(0.0, lantern_y + 1.75, 0.0),
                        ));
                        // Rotating lighthouse beacon beam
                        isl.spawn((
                            LighthouseBeam,
                            Transform::from_xyz(0.0, lantern_y, 0.0),
                            Visibility::default(),
                        ))
                        .with_children(|beam| {
                            let beam_mesh = meshes.add(Cone::new(2.2, 18.0));
                            let beam_mat = materials.add(StandardMaterial {
                                base_color: Color::srgba(1.0, 0.94, 0.55, 0.24),
                                emissive: LinearRgba::rgb(1.4, 1.2, 0.4),
                                alpha_mode: AlphaMode::Blend,
                                unlit: true,
                                ..default()
                            });
                            beam.spawn((
                                Mesh3d(beam_mesh),
                                MeshMaterial3d(beam_mat),
                                Transform::from_xyz(9.0, 0.0, 0.0)
                                    .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
                            ));
                        });
                    }
                    IslandStyle::VolcanoPeak => {
                        // Glowing molten magma pool inside the caldera!
                        isl.spawn((
                            Mesh3d(meshes.add(Cylinder::new(4.8, 0.8))),
                            MeshMaterial3d(lava_mat.clone()),
                            Transform::from_xyz(0.0, center_h + 1.1, 0.0),
                        ));
                    }
                    IslandStyle::CoralAtoll => {
                        // Vibrant pink coral pillars around the inner turquoise lagoon
                        for c in 0..6 {
                            let ca = c as f32 * TAU / 6.0;
                            let cr = 6.2;
                            isl.spawn((
                                Mesh3d(meshes.add(Capsule3d::new(0.75, 2.2))),
                                MeshMaterial3d(coral_pink_mat.clone()),
                                Transform::from_xyz(ca.cos() * cr, 1.2, ca.sin() * cr)
                                    .with_rotation(Quat::from_rotation_z(0.22 * (c as f32).sin())),
                            ));
                        }
                    }
                    IslandStyle::TikiRidge => {
                        // Trio of stylized carved wooden tiki totems on the ridge
                        for t_idx in 0..3 {
                            let tx = (t_idx as f32 - 1.0) * 4.2;
                            let ty = center_h - 0.5;
                            isl.spawn((
                                Mesh3d(meshes.add(Cylinder::new(1.05, 6.2))),
                                MeshMaterial3d(trunk_mat.clone()),
                                Transform::from_xyz(tx, ty + 3.0, 0.0),
                            ));
                            // Glowing tiki eyes
                            for ex in [-0.36, 0.36] {
                                isl.spawn((
                                    Mesh3d(meshes.add(Sphere::new(0.22))),
                                    MeshMaterial3d(lantern_mat.clone()),
                                    Transform::from_xyz(tx + ex, ty + 4.4, 0.98),
                                ));
                            }
                        }
                    }
                    IslandStyle::StarfishShoal => {
                        // Cheerful beach umbrellas on the golden sandbar
                        for &(ux, uz, use_red) in &[(-4.0, 2.5, true), (3.5, -3.0, false)] {
                            let h = 2.6;
                            isl.spawn((
                                Mesh3d(meshes.add(Cylinder::new(0.09, 3.0))),
                                MeshMaterial3d(white_mat.clone()),
                                Transform::from_xyz(ux, h + 1.4, uz),
                            ));
                            isl.spawn((
                                Mesh3d(meshes.add(Cone::new(2.6, 1.0))),
                                MeshMaterial3d(if use_red {
                                    red_mat.clone()
                                } else {
                                    coral_pink_mat.clone()
                                }),
                                Transform::from_xyz(ux, h + 2.9, uz),
                            ));
                        }
                    }
                    IslandStyle::SunsetSpire => {
                        // Dramatic ancient stone monolith spire at the peak
                        isl.spawn((
                            Mesh3d(meshes.add(Cone::new(3.4, 14.5))),
                            MeshMaterial3d(rock_mat.clone()),
                            Transform::from_xyz(0.0, center_h + 6.2, 0.0),
                        ));
                        isl.spawn((
                            Mesh3d(meshes.add(Sphere::new(1.0))),
                            MeshMaterial3d(lantern_mat.clone()),
                            Transform::from_xyz(0.0, center_h + 13.8, 0.0),
                        ));
                    }
                    IslandStyle::EmeraldCove => {
                        // Twin stone cairn shrines atop the emerald ridges
                        for &(cx, cz) in &[(-5.0, -3.5), (5.5, 3.5)] {
                            isl.spawn((
                                Mesh3d(meshes.add(Cylinder::new(1.6, 3.2))),
                                MeshMaterial3d(rock_mat.clone()),
                                Transform::from_xyz(cx, center_h * 0.78, cz),
                            ));
                            isl.spawn((
                                Mesh3d(meshes.add(Cone::new(2.2, 1.8))),
                                MeshMaterial3d(thatch_mat.clone()),
                                Transform::from_xyz(cx, center_h * 0.78 + 2.4, cz),
                            ));
                        }
                    }
                }
            });
    }

    // Spawn 14 floating golden Pearl Buoys scattered across the scenic sea routes between islands!
    let pearl_positions = [
        Vec2::new(56.0, -24.0),
        Vec2::new(-54.0, -35.0),
        Vec2::new(42.0, 58.0),
        Vec2::new(-62.0, 48.0),
        Vec2::new(168.0, -2.0),
        Vec2::new(152.0, 86.0),
        Vec2::new(52.0, -125.0),
        Vec2::new(-62.0, -138.0),
        Vec2::new(35.0, 165.0),
        Vec2::new(-68.0, 160.0),
        Vec2::new(112.0, -142.0),
        Vec2::new(-165.0, 14.0),
        Vec2::new(165.0, -108.0),
        Vec2::new(-12.0, -102.0),
    ];

    let pearl_mesh = meshes.add(Sphere::new(1.15));
    let pearl_ring_mesh = meshes.add(Torus::new(1.95, 2.45));
    let pearl_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.94, 0.70),
        emissive: LinearRgba::rgb(1.3, 1.05, 0.35),
        metallic: 0.35,
        perceptual_roughness: 0.18,
        ..default()
    });
    let pearl_ring_mat = materials.add(StandardMaterial {
        base_color: Color::srgba(0.45, 0.96, 1.0, 0.65),
        emissive: LinearRgba::rgb(0.25, 0.85, 1.0),
        alpha_mode: AlphaMode::Blend,
        unlit: true,
        ..default()
    });

    for (idx, pos) in pearl_positions.iter().enumerate() {
        commands
            .spawn((
                FloatingPearl {
                    home_xz: *pos,
                    phase: idx as f32 * 0.9,
                    collected: false,
                    respawn_timer: 0.0,
                },
                Transform::from_xyz(pos.x, 1.1, pos.y),
                Visibility::default(),
            ))
            .with_children(|p| {
                p.spawn((Mesh3d(pearl_mesh.clone()), MeshMaterial3d(pearl_mat.clone())));
                p.spawn((
                    Mesh3d(pearl_ring_mesh.clone()),
                    MeshMaterial3d(pearl_ring_mat.clone()),
                    Transform::from_xyz(0.0, -0.55, 0.0),
                ));
            });
    }
}

fn animate_palms_and_landmarks(
    time: Res<Time>,
    wind: Res<Wind>,
    mut palm_q: Query<(&PalmCrown, &mut Transform), Without<LighthouseBeam>>,
    mut beam_q: Query<&mut Transform, With<LighthouseBeam>>,
) {
    let t = time.elapsed_secs();
    let sway_strength = 0.075 * wind.strength;

    for (palm, mut tf) in &mut palm_q {
        let sway_x = (t * 1.9 + palm.phase).sin() * sway_strength;
        let sway_z = (t * 1.45 + palm.phase * 1.3).cos() * sway_strength;
        tf.rotation = palm.base_rot * Quat::from_euler(EulerRot::XYZ, sway_x, 0.0, sway_z);
    }

    for mut tf in &mut beam_q {
        tf.rotate_y(time.delta_secs() * 0.85);
    }
}

fn update_island_flags_and_beacons(
    time: Res<Time>,
    archipelago: Res<Archipelago>,
    voyage: Res<VoyageState>,
    wind: Res<Wind>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut flag_q: Query<(&mut IslandFlag, &mut Transform, &MeshMaterial3d<StandardMaterial>)>,
    mut ring_q: Query<(&TargetHarborRing, &mut Transform, &mut Visibility), Without<IslandFlag>>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();

    for (mut flag, mut tf, mat_handle) in &mut flag_q {
        let is_disc = archipelago.islands[flag.island_id].discovered;
        if is_disc {
            let target_t = 1.0;
            let prev_t = flag.raised_t;
            flag.raised_t = (flag.raised_t + dt * 1.3).min(target_t);
            let dy = (flag.raised_t - prev_t) * 4.0;
            tf.translation.y += dy;

            if !flag.colored_discovered {
                flag.colored_discovered = true;
                if let Some(mut mat) = materials.get_mut(&mat_handle.0) {
                    mat.base_color = Color::srgb(0.98, 0.45, 0.24);
                    mat.emissive = LinearRgba::rgb(0.35, 0.12, 0.04);
                }
            }
        }
        // Flutter gently in the wind
        let flutter = (t * 7.0 + flag.island_id as f32).sin() * 0.14;
        tf.rotation = Quat::from_rotation_y(-wind.angle + flutter);
    }

    for (ring, mut tf, mut vis) in &mut ring_q {
        if voyage.destination_island == Some(ring.island_id) {
            *vis = Visibility::Visible;
            let pulse = 1.0 + (t * 3.0).sin() * 0.12;
            tf.scale = Vec3::new(pulse, 1.0, pulse);
            tf.translation.y = 0.55 + (t * 2.2).sin() * 0.16;
        } else {
            *vis = Visibility::Hidden;
        }
    }
}

fn update_floating_pearls(
    time: Res<Time>,
    wind: Res<Wind>,
    mut voyage: ResMut<VoyageState>,
    mut economy: ResMut<PlayerEconomy>,
    mut sfx: MessageWriter<SfxEvent>,
    mut boat_q: Query<(&Transform, &mut Boat), Without<FloatingPearl>>,
    mut pearl_q: Query<(&mut FloatingPearl, &mut Transform, &mut Visibility)>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    let wdir = wind.dir();

    let Ok((boat_tf, mut boat)) = boat_q.single_mut() else {
        return;
    };
    let boat_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);

    for (mut pearl, mut tf, mut vis) in &mut pearl_q {
        if pearl.collected {
            pearl.respawn_timer -= dt;
            if pearl.respawn_timer <= 0.0 {
                pearl.collected = false;
                *vis = Visibility::Visible;
            }
            continue;
        }

        let wave_y = ocean_wave_height(pearl.home_xz.x, pearl.home_xz.y, t, wdir);
        tf.translation.y = wave_y + 1.15 + (t * 2.6 + pearl.phase).sin() * 0.28;
        tf.rotate_y(dt * 1.4);

        if boat_xz.distance(pearl.home_xz) < 6.8 {
            pearl.collected = true;
            pearl.respawn_timer = 45.0;
            *vis = Visibility::Hidden;

            economy.money += 45;
            boat.boost_timer = 3.5;
            sfx.write(SfxEvent::Pearl);
            voyage.show_toast(
                "Sea Pearl Salvaged! (+$45 Gold)",
                "Tropical Gust Boost!",
                2.4,
            );
        }
    }
}
