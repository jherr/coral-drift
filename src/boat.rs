use bevy::asset::RenderAssetUsages;
use bevy::input::mouse::MouseWheel;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

use crate::audio::SfxEvent;
use crate::trade::{ActiveModal, DockTab, PlayerEconomy, ShipTier, TradeUiState};
use crate::world::{
    Archipelago, ResponsiveLayout, VoyageState, WORLD_HALF_EXTENT, Wind, angle_diff,
    ocean_wave_height,
};

pub struct BoatPlugin;

impl Plugin for BoatPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_sailboat_and_camera)
            .add_systems(
                Update,
                (
                    boat_controls_and_physics,
                    sync_ship_visuals,
                    animate_boat_parts,
                    update_destination_pointer,
                    update_camera_follow,
                )
                    .chain(),
            );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointOfSail {
    Anchored,
    IntoWind,
    CloseHauled,
    BeamReach,
    BroadReach,
    Running,
}

impl PointOfSail {
    pub fn label(self) -> &'static str {
        match self {
            PointOfSail::Anchored => "Anchored",
            PointOfSail::IntoWind => "Into Wind (Tacking)",
            PointOfSail::CloseHauled => "Close-Hauled",
            PointOfSail::BeamReach => "Beam Reach (Fast!)",
            PointOfSail::BroadReach => "Broad Reach (Peak!)",
            PointOfSail::Running => "Running Downwind",
        }
    }
}

#[derive(Component)]
pub struct Boat {
    /// Heading angle in XZ plane (0 = +X East, PI/2 = +Z South)
    pub heading: f32,
    pub speed: f32,
    pub angular_vel: f32,
    /// Sail deployment 0.0 (reefed/anchored) .. 1.0 (full sail)
    pub sail_level: f32,
    /// Current heel (roll) angle from wind + turning
    pub heel: f32,
    /// Current boom local yaw angle relative to boat centerline
    pub boom_angle: f32,
    /// Temporary gust boost from collecting floating pearls
    pub boost_timer: f32,
    pub point_of_sail: PointOfSail,
    pub wind_efficiency: f32,
    pub rendered_ship_version: u32,
}

#[derive(Component)]
pub struct BoatVisualRoot;

#[derive(Component)]
pub struct SailBoom;

#[derive(Component)]
pub struct MainSailMesh;

#[derive(Component)]
pub struct JibSailMesh;

#[derive(Component)]
pub struct MastPennant;

#[derive(Component)]
pub struct DestinationPointer;

#[derive(Component)]
pub struct FollowCamera {
    pub zoom: f32,
    pub target_zoom: f32,
    pub orbit_yaw: f32,
    pub look_ahead: Vec3,
}

/// Builds a stylized curved wooden boat hull mesh (length along +X bow, -X stern, +Y up)
/// themed per `ShipTier`!
fn build_hull_mesh(tier: ShipTier) -> Mesh {
    let (length, half_beam, depth) = tier.hull_dimensions();
    let stations: [(f32, f32, f32, f32); 7] = [
        (-0.50, 0.58, -0.35, 0.64),
        (-0.34, 0.85, -0.58, 0.55),
        (-0.12, 1.00, -0.72, 0.48),
        (0.10, 0.94, -0.68, 0.52),
        (0.28, 0.72, -0.50, 0.62),
        (0.42, 0.36, -0.22, 0.76),
        (0.54, 0.03, 0.14, 0.95),
    ];

    let (hull_side, gunwale_col, keel_col, deck_col) = match tier {
        ShipTier::CoconutSkiff => (
            [0.96, 0.93, 0.85, 1.0],
            [0.58, 0.31, 0.16, 1.0],
            [0.68, 0.19, 0.16, 1.0],
            [0.76, 0.54, 0.32, 1.0],
        ),
        ShipTier::LagoonCutter => (
            [0.95, 0.97, 0.96, 1.0],
            [0.09, 0.62, 0.68, 1.0],
            [0.06, 0.38, 0.50, 1.0],
            [0.78, 0.58, 0.36, 1.0],
        ),
        ShipTier::TradeWindSchooner => (
            [0.44, 0.22, 0.12, 1.0],
            [0.92, 0.76, 0.34, 1.0],
            [0.28, 0.12, 0.08, 1.0],
            [0.72, 0.48, 0.26, 1.0],
        ),
        ShipTier::GoldenGalleon => (
            [0.32, 0.16, 0.10, 1.0],
            [1.00, 0.82, 0.24, 1.0],
            [0.58, 0.12, 0.14, 1.0],
            [0.68, 0.44, 0.22, 1.0],
        ),
    };

    let mut positions: Vec<[f32; 3]> = Vec::new();
    let mut normals: Vec<[f32; 3]> = Vec::new();
    let mut uvs: Vec<[f32; 2]> = Vec::new();
    let mut colors: Vec<[f32; 4]> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();

    let ring_size = 5u32;

    for (si, &(xf, wf, ky, sy)) in stations.iter().enumerate() {
        let x = xf * length;
        let w = wf * half_beam;
        let y_keel = ky * depth;
        let y_sheer = sy * depth;
        let y_chine = y_keel * 0.45 + y_sheer * 0.25;
        let w_chine = w * 0.74;
        let u = si as f32 / (stations.len() - 1) as f32;

        let pts = [
            ([x, y_sheer, -w], [0.0, 0.35, -0.94], gunwale_col),
            ([x, y_chine, -w_chine], [0.0, -0.35, -0.94], hull_side),
            ([x, y_keel, 0.0], [0.0, -1.0, 0.0], keel_col),
            ([x, y_chine, w_chine], [0.0, -0.35, 0.94], hull_side),
            ([x, y_sheer, w], [0.0, 0.35, 0.94], gunwale_col),
        ];

        for (pi, (pos, nrm, col)) in pts.iter().enumerate() {
            positions.push(*pos);
            normals.push(*nrm);
            uvs.push([u, pi as f32 / 4.0]);
            colors.push(*col);
        }
    }

    for s in 0..(stations.len() as u32 - 1) {
        let r0 = s * ring_size;
        let r1 = (s + 1) * ring_size;
        for p in 0..(ring_size - 1) {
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
        colors.push(deck_col);

        positions.push([x, y, w]);
        normals.push([0.0, 1.0, 0.0]);
        uvs.push([xf + 0.5, 1.0]);
        colors.push(deck_col);
    }
    for s in 0..(stations.len() as u32 - 1) {
        let i0 = deck_base + s * 2;
        let i1 = i0 + 1;
        let i2 = i0 + 2;
        let i3 = i0 + 3;
        indices.extend_from_slice(&[i0, i1, i2, i1, i3, i2]);
    }

    let t_base = positions.len() as u32;
    let (xf, wf, ky, sy) = stations[0];
    let x = xf * length;
    let w = wf * half_beam;
    let yk = ky * depth;
    let ys = sy * depth;
    let yc = yk * 0.45 + ys * 0.25;
    let wc = w * 0.74;
    for p in [
        [x, ys, -w],
        [x, yc, -wc],
        [x, yk, 0.0],
        [x, yc, wc],
        [x, ys, w],
    ] {
        positions.push(p);
        normals.push([-1.0, 0.0, 0.0]);
        uvs.push([0.0, 0.0]);
        colors.push(gunwale_col);
    }
    indices.extend_from_slice(&[
        t_base,
        t_base + 1,
        t_base + 2,
        t_base,
        t_base + 2,
        t_base + 4,
        t_base + 2,
        t_base + 3,
        t_base + 4,
    ]);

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

fn build_billowing_sail_mesh(foot_len: f32, luff_height: f32, camber: f32) -> Mesh {
    let seg_u = 6u32;
    let seg_v = 8u32;
    let mut positions = Vec::new();
    let mut normals = Vec::new();
    let mut uvs = Vec::new();
    let mut indices = Vec::new();

    for iv in 0..=seg_v {
        let v = iv as f32 / seg_v as f32;
        let row_width = foot_len * (1.0 - v * 0.94);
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

/// Spawns the complete visual assembly for the chosen `ShipTier` as children of `BoatVisualRoot`.
fn spawn_ship_visual_children(
    vis: &mut ChildSpawnerCommands,
    tier: ShipTier,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let (length, half_beam, depth) = tier.hull_dimensions();
    let deck_y = depth * 0.56;

    let hull_mat = materials.add(StandardMaterial {
        base_color: Color::WHITE,
        perceptual_roughness: 0.52,
        metallic: if tier == ShipTier::GoldenGalleon { 0.12 } else { 0.02 },
        ..default()
    });
    let wood_mat = materials.add(StandardMaterial {
        base_color: match tier {
            ShipTier::GoldenGalleon => Color::srgb(0.36, 0.19, 0.09),
            _ => Color::srgb(0.46, 0.25, 0.12),
        },
        perceptual_roughness: 0.72,
        ..default()
    });
    let gold_trim_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.84, 0.28),
        emissive: LinearRgba::rgb(0.28, 0.20, 0.04),
        metallic: 0.65,
        perceptual_roughness: 0.28,
        ..default()
    });
    let cabin_mat = materials.add(StandardMaterial {
        base_color: match tier {
            ShipTier::GoldenGalleon => Color::srgb(0.56, 0.14, 0.16),
            ShipTier::TradeWindSchooner => Color::srgb(0.88, 0.82, 0.68),
            _ => Color::srgb(0.95, 0.89, 0.78),
        },
        perceptual_roughness: 0.62,
        ..default()
    });
    let crate_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.76, 0.54, 0.28),
        perceptual_roughness: 0.85,
        ..default()
    });

    let (main_sail_col, jib_sail_col, pennant_col) = match tier {
        ShipTier::CoconutSkiff => (
            Color::srgb(0.99, 0.97, 0.91),
            Color::srgb(0.96, 0.45, 0.28),
            Color::srgb(0.95, 0.24, 0.22),
        ),
        ShipTier::LagoonCutter => (
            Color::srgb(0.97, 0.99, 1.0),
            Color::srgb(0.14, 0.82, 0.80),
            Color::srgb(1.0, 0.78, 0.22),
        ),
        ShipTier::TradeWindSchooner => (
            Color::srgb(0.99, 0.94, 0.82),
            Color::srgb(0.94, 0.36, 0.24),
            Color::srgb(0.20, 0.88, 0.74),
        ),
        ShipTier::GoldenGalleon => (
            Color::srgb(0.98, 0.90, 0.68),
            Color::srgb(0.84, 0.16, 0.20),
            Color::srgb(1.0, 0.84, 0.24),
        ),
    };

    let sail_mat = materials.add(StandardMaterial {
        base_color: main_sail_col,
        perceptual_roughness: 0.76,
        cull_mode: None,
        ..default()
    });
    let jib_mat = materials.add(StandardMaterial {
        base_color: jib_sail_col,
        perceptual_roughness: 0.74,
        cull_mode: None,
        ..default()
    });
    let pennant_mat = materials.add(StandardMaterial {
        base_color: pennant_col,
        emissive: LinearRgba::rgb(0.22, 0.08, 0.04),
        perceptual_roughness: 0.45,
        cull_mode: None,
        ..default()
    });

    // Sculpted Hull
    vis.spawn((
        Mesh3d(meshes.add(build_hull_mesh(tier))),
        MeshMaterial3d(hull_mat),
    ));

    // Cabin / Quarterdeck scaled to ship tier
    let cabin_len = match tier {
        ShipTier::GoldenGalleon => 2.6,
        ShipTier::TradeWindSchooner => 2.1,
        _ => 1.5,
    };
    let cabin_h = match tier {
        ShipTier::GoldenGalleon => 0.95,
        ShipTier::TradeWindSchooner => 0.62,
        _ => 0.42,
    };
    let cabin_x = -length * 0.26;
    vis.spawn((
        Mesh3d(meshes.add(Cuboid::new(cabin_len, cabin_h, half_beam * 1.15))),
        MeshMaterial3d(cabin_mat),
        Transform::from_xyz(cabin_x, deck_y + cabin_h * 0.5, 0.0),
    ));
    vis.spawn((
        Mesh3d(meshes.add(Cuboid::new(
            cabin_len + 0.14,
            0.12,
            half_beam * 1.24,
        ))),
        MeshMaterial3d(if tier == ShipTier::GoldenGalleon {
            gold_trim_mat.clone()
        } else {
            wood_mat.clone()
        }),
        Transform::from_xyz(cabin_x, deck_y + cabin_h + 0.06, 0.0),
    ));

    // Visible deck cargo crates on bigger merchant ships
    if matches!(
        tier,
        ShipTier::LagoonCutter | ShipTier::TradeWindSchooner | ShipTier::GoldenGalleon
    ) {
        vis.spawn((
            Mesh3d(meshes.add(Cuboid::new(0.85, 0.62, 0.85))),
            MeshMaterial3d(crate_mat.clone()),
            Transform::from_xyz(0.1, deck_y + 0.30, 0.45),
        ));
        if matches!(tier, ShipTier::TradeWindSchooner | ShipTier::GoldenGalleon) {
            vis.spawn((
                Mesh3d(meshes.add(Cuboid::new(0.75, 0.58, 0.75))),
                MeshMaterial3d(crate_mat.clone()),
                Transform::from_xyz(-0.25, deck_y + 0.28, -0.45),
            ));
        }
    }

    // Golden stern lanterns on the Golden Galleon
    if tier == ShipTier::GoldenGalleon {
        for &lz in &[-0.95_f32, 0.95_f32] {
            vis.spawn((
                Mesh3d(meshes.add(Sphere::new(0.24))),
                MeshMaterial3d(gold_trim_mat.clone()),
                Transform::from_xyz(-length * 0.48, deck_y + cabin_h + 0.45, lz),
            ));
        }
    }

    // Bowsprit jutting forward
    let bowsprit_len = 1.65 + (tier.index() as f32) * 0.35;
    vis.spawn((
        Mesh3d(meshes.add(Cylinder::new(0.07, bowsprit_len))),
        MeshMaterial3d(wood_mat.clone()),
        Transform::from_xyz(length * 0.54, deck_y + 0.52, 0.0)
            .with_rotation(Quat::from_rotation_z(-FRAC_PI_2 + 0.18)),
    ));

    // Masts + Swinging Booms + Billowing Mainsails (1 mast on Skiff/Cutter, 2 masts on Schooner/Galleon!)
    let mast_specs: Vec<(f32, f32, f32, f32)> = match tier {
        // (mast_x, mast_height, boom_len, sail_height)
        ShipTier::CoconutSkiff => vec![(0.55, 6.4, 3.15, 5.1)],
        ShipTier::LagoonCutter => vec![(0.65, 7.2, 3.65, 5.8)],
        ShipTier::TradeWindSchooner => vec![
            (1.65, 7.2, 2.75, 5.6),  // Foremast
            (-1.05, 8.2, 3.20, 6.4), // Mainmast
        ],
        ShipTier::GoldenGalleon => vec![
            (1.95, 8.2, 3.20, 6.4),  // Foremast
            (-1.15, 9.4, 3.70, 7.3), // Grand Mainmast
        ],
    };

    for (idx, &(mx, mh, boom_len, sail_h)) in mast_specs.iter().enumerate() {
        let mast_r = if tier == ShipTier::GoldenGalleon { 0.15 } else { 0.11 };
        vis.spawn((
            Mesh3d(meshes.add(Cylinder::new(mast_r, mh))),
            MeshMaterial3d(wood_mat.clone()),
            Transform::from_xyz(mx, deck_y + mh * 0.5 - 0.15, 0.0),
        ));
        // Crosstree spreader
        vis.spawn((
            Mesh3d(meshes.add(Cylinder::new(0.05, 1.35))),
            MeshMaterial3d(wood_mat.clone()),
            Transform::from_xyz(mx, deck_y + mh * 0.68, 0.0)
                .with_rotation(Quat::from_rotation_x(FRAC_PI_2)),
        ));

        let mainsail_mesh = meshes.add(build_billowing_sail_mesh(boom_len, sail_h, 0.56));
        vis.spawn((
            SailBoom,
            Transform::from_xyz(mx, deck_y + 0.72, 0.0),
            Visibility::default(),
        ))
        .with_children(|boom| {
            boom.spawn((
                Mesh3d(meshes.add(Cylinder::new(0.068, boom_len + 0.2))),
                MeshMaterial3d(wood_mat.clone()),
                Transform::from_xyz(-(boom_len + 0.2) * 0.5, 0.0, 0.0)
                    .with_rotation(Quat::from_rotation_z(FRAC_PI_2)),
            ));
            boom.spawn((
                MainSailMesh,
                Mesh3d(mainsail_mesh),
                MeshMaterial3d(sail_mat.clone()),
                Transform::from_xyz(0.0, 0.08, 0.0),
            ));
        });

        // Masthead pennant on the tallest (last) mast
        if idx == mast_specs.len() - 1 {
            vis.spawn((
                MastPennant,
                Transform::from_xyz(mx, deck_y + mh - 0.05, 0.0),
                Visibility::default(),
            ))
            .with_children(|pen| {
                pen.spawn((
                    Mesh3d(meshes.add(Cuboid::new(1.35, 0.28, 0.03))),
                    MeshMaterial3d(pennant_mat.clone()),
                    Transform::from_xyz(0.68, 0.0, 0.0),
                ));
            });
        }
    }

    // Front Jib Sail
    let jib_foot = 1.95 + (tier.index() as f32) * 0.35;
    let jib_h = 4.1 + (tier.index() as f32) * 0.65;
    let jib_mesh = meshes.add(build_billowing_sail_mesh(jib_foot, jib_h, 0.34));
    vis.spawn((
        JibSailMesh,
        Mesh3d(jib_mesh),
        MeshMaterial3d(jib_mat),
        Transform::from_xyz(length * 0.54, deck_y + 0.72, 0.0),
    ));
}

fn spawn_sailboat_and_camera(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    archipelago: Res<Archipelago>,
    economy: Res<PlayerEconomy>,
) {
    // Spawn right in Palm Haven's calm harbor so the player can either press F to dock & stock up
    // on cheap Spiced Rum immediately, or hit Space / W to set sail right away!
    let home = &archipelago.islands[0];
    let start_pos = home.harbor_zone_center() + Vec2::new(4.0, -2.0);
    let start_heading = -0.35;

    let gold_pointer_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(1.0, 0.84, 0.24),
        emissive: LinearRgba::rgb(0.65, 0.48, 0.08),
        perceptual_roughness: 0.3,
        ..default()
    });

    commands
        .spawn((
            Boat {
                heading: start_heading,
                speed: 0.0,
                angular_vel: 0.0,
                sail_level: 0.0,
                heel: 0.0,
                boom_angle: 0.35,
                boost_timer: 0.0,
                point_of_sail: PointOfSail::Anchored,
                wind_efficiency: 1.0,
                rendered_ship_version: economy.ship_visual_version,
            },
            Transform::from_xyz(start_pos.x, 0.0, start_pos.y)
                .with_rotation(Quat::from_rotation_y(-start_heading)),
            Visibility::default(),
        ))
        .with_children(|boat| {
            boat.spawn((
                BoatVisualRoot,
                Transform::default(),
                Visibility::default(),
            ))
            .with_children(|vis| {
                spawn_ship_visual_children(vis, economy.current_ship, &mut meshes, &mut materials);
            });
        });

    // Diegetic golden chevron floating in water around the boat pointing toward player's chosen destination
    commands
        .spawn((
            DestinationPointer,
            Transform::from_xyz(start_pos.x, 0.9, start_pos.y),
            Visibility::default(),
        ))
        .with_children(|ptr| {
            ptr.spawn((
                Mesh3d(meshes.add(Cone::new(0.62, 1.55))),
                MeshMaterial3d(gold_pointer_mat),
                Transform::from_xyz(7.2, 0.0, 0.0)
                    .with_rotation(Quat::from_rotation_z(-FRAC_PI_2)),
            ));
        });

    let initial_cam_pos = Vec3::new(start_pos.x - 18.0, 44.0, start_pos.y + 44.0);
    commands.spawn((
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 35.0_f32.to_radians(),
            near: 0.5,
            far: 900.0,
            ..default()
        }),
        FollowCamera {
            zoom: 1.0,
            target_zoom: 1.0,
            orbit_yaw: -0.34,
            look_ahead: Vec3::ZERO,
        },
        Transform::from_translation(initial_cam_pos)
            .looking_at(Vec3::new(start_pos.x, 1.0, start_pos.y), Vec3::Y),
    ));
}

/// Rebuilds the 3D sailboat mesh assembly whenever the player buys or switches ships!
fn sync_ship_visuals(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    economy: Res<PlayerEconomy>,
    mut boat_q: Query<&mut Boat>,
    vis_q: Query<(Entity, Option<&Children>), With<BoatVisualRoot>>,
) {
    let Ok(mut boat) = boat_q.single_mut() else {
        return;
    };
    if boat.rendered_ship_version == economy.ship_visual_version {
        return;
    }
    let Ok((vis_entity, children)) = vis_q.single() else {
        return;
    };

    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    commands.entity(vis_entity).with_children(|vis| {
        spawn_ship_visual_children(vis, economy.current_ship, &mut meshes, &mut materials);
    });

    boat.rendered_ship_version = economy.ship_visual_version;
}

#[allow(clippy::too_many_arguments)]
fn boat_controls_and_physics(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    touches: Res<Touches>,
    wind: Res<Wind>,
    layout: Res<ResponsiveLayout>,
    mut archipelago: ResMut<Archipelago>,
    mut voyage: ResMut<VoyageState>,
    mut economy: ResMut<PlayerEconomy>,
    mut ui_state: ResMut<TradeUiState>,
    mut sfx: MessageWriter<SfxEvent>,
    cam_q: Query<(&Camera, &GlobalTransform), (With<FollowCamera>, Without<Boat>)>,
    mut boat_q: Query<(&mut Transform, &mut Boat)>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((mut transform, mut boat)) = boat_q.single_mut() else {
        return;
    };

    // Global UI / Navigation hotkeys
    if keys.just_pressed(KeyCode::KeyH) {
        voyage.show_controls = !voyage.show_controls;
    }
    if keys.just_pressed(KeyCode::Escape) && ui_state.is_modal_open() {
        ui_state.close_modal();
    }
    if keys.just_pressed(KeyCode::KeyM) {
        if matches!(ui_state.modal, ActiveModal::WorldLedger) {
            ui_state.close_modal();
        } else {
            ui_state.open_ledger();
        }
    }
    if keys.just_pressed(KeyCode::KeyF) {
        if ui_state.is_docked() {
            ui_state.close_modal();
        } else if let Some(isl_id) = ui_state.nearby_island {
            boat.sail_level = 0.0;
            economy.autopilot_engaged = false;
            sfx.write(SfxEvent::HarborBell);
            ui_state.open_dock(isl_id, DockTab::Market);
        }
    }
    if keys.just_pressed(KeyCode::KeyP) && !ui_state.is_docked() {
        if !economy.has_quartermaster {
            voyage.show_toast(
                "Auto-Pilot Locked",
                "Hire a Quartermaster ($350) in any town's Shipyard tab!",
                3.8,
            );
        } else if voyage.destination_island.is_none() {
            voyage.show_toast(
                "No Destination Set",
                "Click any island on the minimap or press [M] to set a route!",
                3.5,
            );
        } else {
            economy.autopilot_engaged = !economy.autopilot_engaged;
            if economy.autopilot_engaged {
                let name = archipelago.islands[voyage.destination_island.unwrap()].name;
                voyage.show_toast(
                    format!("Quartermaster Auto-Pilot: ON -> {}", name),
                    "Steer manually or press [P] anytime to take back the helm",
                    3.2,
                );
            } else {
                voyage.show_toast(
                    "Auto-Pilot Disengaged",
                    "You have the helm, Captain!",
                    2.2,
                );
            }
        }
    }
    if keys.just_pressed(KeyCode::Tab) {
        let next = match voyage.destination_island {
            Some(cur) => (cur + 1) % archipelago.islands.len(),
            None => 0,
        };
        voyage.destination_island = Some(next);
        let name = archipelago.islands[next].name;
        voyage.show_toast(
            format!("Waypoint Set: {}", name),
            "Follow the golden compass arrow & minimap beacon",
            3.2,
        );
        if ui_state.is_modal_open() {
            ui_state.dirty = true;
        }
    }

    // Sailing inputs are paused while docked in town (or viewing the full-screen ledger)
    let controls_active = !ui_state.is_docked();

    // One-thumb touch-to-steer on the open water (ignores touches in top/bottom HUD zones)
    let mut touch_world_target: Option<Vec2> = None;
    if controls_active && !ui_state.is_modal_open() {
        let top_guard = if layout.is_compact { 132.0 } else { 150.0 };
        let bottom_guard = if layout.is_compact { 138.0 } else { 90.0 };
        if let Some(touch) = touches.iter().next() {
            let pos = touch.position();
            if pos.y > top_guard && pos.y < (layout.height - bottom_guard)
                && let Ok((camera, cam_gt)) = cam_q.single()
                && let Ok(ray) = camera.viewport_to_world(cam_gt, pos)
                && ray.direction.y.abs() > 0.001
            {
                let t_hit = -ray.origin.y / ray.direction.y;
                if t_hit > 0.0 {
                    let hit = ray.origin + *ray.direction * t_hit;
                    touch_world_target = Some(Vec2::new(hit.x, hit.z));
                }
            }
        }
    }

    let manual_input = controls_active
        && (touch_world_target.is_some()
            || keys.pressed(KeyCode::KeyA)
            || keys.pressed(KeyCode::ArrowLeft)
            || keys.pressed(KeyCode::KeyD)
            || keys.pressed(KeyCode::ArrowRight)
            || keys.pressed(KeyCode::KeyW)
            || keys.pressed(KeyCode::ArrowUp)
            || keys.pressed(KeyCode::KeyS)
            || keys.pressed(KeyCode::ArrowDown)
            || keys.just_pressed(KeyCode::Space));

    if manual_input && economy.autopilot_engaged {
        economy.autopilot_engaged = false;
    }

    if controls_active && keys.just_pressed(KeyCode::Space) {
        if boat.sail_level > 0.25 {
            boat.sail_level = 0.0;
        } else {
            boat.sail_level = 1.0;
        }
    }

    let mut steer = 0.0;
    let mut reverse_paddle = false;
    if controls_active {
        if economy.autopilot_engaged && economy.has_quartermaster {
            if let Some(dest_id) = voyage.destination_island {
                let cur_xz = Vec2::new(transform.translation.x, transform.translation.z);
                let target_island = &archipelago.islands[dest_id];
                let harbor_xz = target_island.harbor_zone_center();
                let to_goal = harbor_xz - cur_xz;
                let dist = to_goal.length();

                if dist < 17.5 {
                    // Arrived neatly at destination harbor!
                    boat.sail_level = 0.0;
                    economy.autopilot_engaged = false;
                    sfx.write(SfxEvent::HarborBell);
                    voyage.show_toast(
                        format!("Quartermaster: Arrived at {}!", target_island.name),
                        "Anchors dropped - press [F] to Dock & Trade",
                        4.2,
                    );
                } else {
                    // Desired bearing with smooth island coastline obstacle avoidance!
                    let mut desired_dir = to_goal / dist;
                    for isl in &archipelago.islands {
                        if isl.id == dest_id && dist < 44.0 {
                            continue;
                        }
                        let to_isl = isl.position - cur_xz;
                        let d_isl = to_isl.length();
                        let safe_r = isl.land_radius + 17.0;
                        if d_isl < safe_r + 22.0 && d_isl > 0.1 {
                            let away = -to_isl / d_isl;
                            let forward_dot = desired_dir.dot(to_isl / d_isl);
                            if forward_dot > -0.15 {
                                let strength =
                                    ((safe_r + 22.0 - d_isl) / 26.0).clamp(0.0, 1.8);
                                // Pick tangent direction that keeps momentum toward goal
                                let tangent_l = Vec2::new(-away.y, away.x);
                                let tangent_r = Vec2::new(away.y, -away.x);
                                let tangent = if tangent_l.dot(desired_dir) >= tangent_r.dot(desired_dir) {
                                    tangent_l
                                } else {
                                    tangent_r
                                };
                                desired_dir = (desired_dir + (away * 0.75 + tangent * 1.15) * strength)
                                    .normalize_or_zero();
                            }
                        }
                    }

                    let desired_heading = desired_dir.y.atan2(desired_dir.x);
                    let diff = angle_diff(boat.heading, desired_heading);
                    steer = (diff * 2.1).clamp(-1.0, 1.0);

                    let target_sail = if dist < 30.0 { 0.48 } else { 1.0 };
                    boat.sail_level += (target_sail - boat.sail_level) * (dt * 2.8).min(1.0);
                }
            } else {
                economy.autopilot_engaged = false;
            }
        } else if let Some(target_xz) = touch_world_target {
            // Smoothly steer toward the player's finger on the ocean and unfurl sails!
            let cur_xz = Vec2::new(transform.translation.x, transform.translation.z);
            let to_finger = target_xz - cur_xz;
            if to_finger.length_squared() > 9.0 {
                let desired_heading = to_finger.y.atan2(to_finger.x);
                let diff = angle_diff(boat.heading, desired_heading);
                steer = (diff * 2.1).clamp(-1.0, 1.0);
                boat.sail_level = (boat.sail_level + dt * 1.4).clamp(0.0, 1.0);
            }
        } else {
            if keys.pressed(KeyCode::KeyA) || keys.pressed(KeyCode::ArrowLeft) {
                steer -= 1.0;
            }
            if keys.pressed(KeyCode::KeyD) || keys.pressed(KeyCode::ArrowRight) {
                steer += 1.0;
            }
            if keys.pressed(KeyCode::KeyW) || keys.pressed(KeyCode::ArrowUp) {
                boat.sail_level = (boat.sail_level + dt * 0.95).clamp(0.0, 1.0);
            }
            if keys.pressed(KeyCode::KeyS) || keys.pressed(KeyCode::ArrowDown) {
                if boat.sail_level > 0.01 {
                    boat.sail_level = (boat.sail_level - dt * 1.15).clamp(0.0, 1.0);
                } else {
                    reverse_paddle = true;
                }
            }
        }
    } else {
        boat.sail_level = 0.0;
        economy.autopilot_engaged = false;
    }

    let ship_speed_mult = economy.current_ship.speed_multiplier();
    let ship_turn_mult = economy.current_ship.turn_multiplier();

    let turn_rate = (1.65 + (boat.speed.abs() / 22.0) * 0.45) * ship_turn_mult;
    let target_ang_vel = steer * turn_rate;
    boat.angular_vel += (target_ang_vel - boat.angular_vel) * (dt * 6.5).min(1.0);
    boat.heading = (boat.heading + boat.angular_vel * dt) % TAU;

    let rel_wind = angle_diff(boat.heading, wind.angle);
    let abs_rel = rel_wind.abs();

    let (eff, point_of_sail) = if boat.sail_level < 0.04 {
        (0.0, PointOfSail::Anchored)
    } else if abs_rel < 0.58 {
        (0.92, PointOfSail::Running)
    } else if abs_rel < 1.32 {
        (1.22, PointOfSail::BroadReach)
    } else if abs_rel < 1.98 {
        (1.12, PointOfSail::BeamReach)
    } else if abs_rel < 2.55 {
        (0.80, PointOfSail::CloseHauled)
    } else {
        (0.45, PointOfSail::IntoWind)
    };

    boat.point_of_sail = point_of_sail;
    boat.wind_efficiency = eff;

    if boat.boost_timer > 0.0 {
        boat.boost_timer = (boat.boost_timer - dt).max(0.0);
    }
    let boost_mult = if boat.boost_timer > 0.0 { 1.38 } else { 1.0 };

    let base_max_speed = 21.5 * ship_speed_mult;
    let target_speed = if reverse_paddle {
        -5.5
    } else {
        base_max_speed * boat.sail_level * eff * wind.strength * boost_mult
    };

    let accel = if target_speed > boat.speed { 2.4 } else { 3.2 };
    boat.speed += (target_speed - boat.speed) * (dt * accel).min(1.0);

    let forward = Vec2::new(boat.heading.cos(), boat.heading.sin());
    let mut pos_xz = Vec2::new(transform.translation.x, transform.translation.z)
        + forward * boat.speed * dt;

    let max_dist = WORLD_HALF_EXTENT;
    if pos_xz.length() > max_dist {
        pos_xz = pos_xz.normalize() * max_dist;
        boat.speed *= 0.92;
    }

    // Smooth shoreline sliding collision against all islands
    let boat_clearance = 2.6 + economy.current_ship.index() as f32 * 0.45;
    for island in &archipelago.islands {
        let rel = pos_xz - island.position;
        let dist = rel.length();
        if dist < island.land_radius * 1.4 + boat_clearance {
            let angle = rel.y.atan2(rel.x);
            let min_r = island.shore_radius_at(angle) + boat_clearance;
            if dist < min_r {
                let push_dir = if dist > 0.001 {
                    rel / dist
                } else {
                    Vec2::X
                };
                pos_xz = island.position + push_dir * min_r;
                let inward = (-forward).dot(push_dir);
                if inward > 0.0 && boat.speed > 0.0 {
                    boat.speed *= (1.0 - inward * 0.65).max(0.25);
                }
            }
        }
    }

    transform.translation.x = pos_xz.x;
    transform.translation.z = pos_xz.y;
    transform.rotation = Quat::from_rotation_y(-boat.heading);

    // Heel (roll) from side wind pressure + turning lean
    let cross_wind = rel_wind.sin();
    let wind_heel = cross_wind * boat.sail_level * 0.20 * wind.strength;
    let turn_heel = -boat.angular_vel * 0.09;
    let target_heel = (wind_heel + turn_heel).clamp(-0.32, 0.32);
    boat.heel += (target_heel - boat.heel) * (dt * 4.5).min(1.0);

    // Smooth boom swing onto the leeward side
    let leeward_side = if rel_wind >= 0.0 { 1.0 } else { -1.0 };
    let open_amount = (1.0 - (abs_rel / PI)).clamp(0.12, 0.95);
    let target_boom = -leeward_side * open_amount * 1.15 * (0.25 + 0.75 * boat.sail_level);
    boat.boom_angle += (target_boom - boat.boom_angle) * (dt * 5.0).min(1.0);

    // Detect nearby harbor for docking & island discovery!
    let mut closest_dock: Option<(usize, f32)> = None;
    let mut newly_discovered_idx: Option<usize> = None;

    for island in &mut archipelago.islands {
        let dist_harbor = pos_xz.distance(island.harbor_zone_center());
        let dist_center = pos_xz.distance(island.position);
        let in_harbor = dist_harbor < 26.0 || dist_center < island.land_radius + 17.5;

        if in_harbor {
            if closest_dock.is_none_or(|(_, d)| dist_harbor < d) {
                closest_dock = Some((island.id, dist_harbor));
            }
            if !island.discovered {
                island.discovered = true;
                newly_discovered_idx = Some(island.id);
            }
        }
    }

    ui_state.nearby_island = closest_dock.map(|(id, _)| id);

    if let Some(id) = newly_discovered_idx {
        voyage.discovered_count = archipelago.islands.iter().filter(|i| i.discovered).count();
        economy.money += 100;
        sfx.write(SfxEvent::Upgrade);
        let isl = &archipelago.islands[id];
        if voyage.discovered_count == archipelago.islands.len() && !voyage.all_discovered_announced
        {
            voyage.all_discovered_announced = true;
            economy.money += 250;
            voyage.show_toast(
                "All 8 Islands Charted! Master Navigator! (+$350)",
                format!("Press [F] to Dock at {} & Trade", isl.name),
                6.0,
            );
        } else {
            voyage.show_toast(
                format!("Discovered {}! (+$100 Bonus)", isl.name),
                format!("{} - Press [F] to Dock & Trade", isl.subtitle),
                5.0,
            );
        }
    }

    if voyage.toast_timer > 0.0 {
        voyage.toast_timer = (voyage.toast_timer - dt).max(0.0);
    }
}

fn animate_boat_parts(
    time: Res<Time>,
    wind: Res<Wind>,
    boat_q: Query<(&Transform, &Boat)>,
    mut vis_q: Query<
        &mut Transform,
        (
            With<BoatVisualRoot>,
            Without<Boat>,
            Without<SailBoom>,
            Without<MainSailMesh>,
            Without<JibSailMesh>,
            Without<MastPennant>,
        ),
    >,
    mut boom_q: Query<
        &mut Transform,
        (
            With<SailBoom>,
            Without<Boat>,
            Without<BoatVisualRoot>,
            Without<MainSailMesh>,
            Without<JibSailMesh>,
            Without<MastPennant>,
        ),
    >,
    mut main_sail_q: Query<
        &mut Transform,
        (
            With<MainSailMesh>,
            Without<Boat>,
            Without<BoatVisualRoot>,
            Without<SailBoom>,
            Without<JibSailMesh>,
            Without<MastPennant>,
        ),
    >,
    mut jib_q: Query<
        &mut Transform,
        (
            With<JibSailMesh>,
            Without<Boat>,
            Without<BoatVisualRoot>,
            Without<SailBoom>,
            Without<MainSailMesh>,
            Without<MastPennant>,
        ),
    >,
    mut pennant_q: Query<
        &mut Transform,
        (
            With<MastPennant>,
            Without<Boat>,
            Without<BoatVisualRoot>,
            Without<SailBoom>,
            Without<MainSailMesh>,
            Without<JibSailMesh>,
        ),
    >,
) {
    let Ok((boat_tf, boat)) = boat_q.single() else {
        return;
    };
    let t = time.elapsed_secs();
    let wdir = wind.dir();

    let pos = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);
    let fwd = Vec2::new(boat.heading.cos(), boat.heading.sin());
    let right = Vec2::new(-fwd.y, fwd.x);

    let h_center = ocean_wave_height(pos.x, pos.y, t, wdir);
    let h_bow = ocean_wave_height(pos.x + fwd.x * 2.5, pos.y + fwd.y * 2.5, t, wdir);
    let h_stern = ocean_wave_height(pos.x - fwd.x * 2.5, pos.y - fwd.y * 2.5, t, wdir);
    let h_port = ocean_wave_height(pos.x - right.x * 1.4, pos.y - right.y * 1.4, t, wdir);
    let h_stbd = ocean_wave_height(pos.x + right.x * 1.4, pos.y + right.y * 1.4, t, wdir);

    let speed_lift = (boat.speed / 24.0).clamp(0.0, 1.0) * 0.08;
    let wave_pitch = ((h_bow - h_stern) / 5.0).atan() * 0.7 + speed_lift;
    let wave_roll = ((h_port - h_stbd) / 2.8).atan() * 0.55;

    if let Ok(mut vis_tf) = vis_q.single_mut() {
        vis_tf.translation.y = h_center + 0.14;
        vis_tf.rotation = Quat::from_euler(EulerRot::ZXY, wave_pitch, wave_roll + boat.heel, 0.0);
    }

    for mut boom_tf in &mut boom_q {
        boom_tf.rotation = Quat::from_rotation_y(boat.boom_angle);
    }

    let flutter = (t * 7.5).sin() * 0.05 * (1.0 - boat.wind_efficiency * 0.5);
    let billow_z = if boat.boom_angle >= 0.0 { 1.0 } else { -1.0 }
        * (0.45 + 0.85 * boat.sail_level * boat.wind_efficiency + flutter);

    for mut ms_tf in &mut main_sail_q {
        let deploy = 0.12 + 0.88 * boat.sail_level;
        ms_tf.scale = Vec3::new(1.0, deploy, billow_z);
    }

    for mut jib_tf in &mut jib_q {
        let deploy = 0.08 + 0.92 * boat.sail_level;
        jib_tf.rotation = Quat::from_rotation_y(boat.boom_angle * 0.45);
        jib_tf.scale = Vec3::new(1.0, deploy, billow_z * 0.85);
    }

    for mut pen_tf in &mut pennant_q {
        let local_wind_angle = -angle_diff(boat.heading, wind.angle);
        let wave = (t * 11.0).sin() * 0.16;
        pen_tf.rotation = Quat::from_rotation_y(local_wind_angle + wave);
    }
}

fn update_destination_pointer(
    time: Res<Time>,
    archipelago: Res<Archipelago>,
    voyage: Res<VoyageState>,
    boat_q: Query<&Transform, With<Boat>>,
    mut ptr_q: Query<&mut Transform, (With<DestinationPointer>, Without<Boat>)>,
) {
    let Ok(boat_tf) = boat_q.single() else {
        return;
    };
    let Ok(mut ptr_tf) = ptr_q.single_mut() else {
        return;
    };

    let Some(dest_id) = voyage.destination_island else {
        ptr_tf.scale = Vec3::ZERO;
        return;
    };

    let target_island = &archipelago.islands[dest_id];
    let target_pos = target_island.harbor_zone_center();
    let boat_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);
    let to_target = target_pos - boat_xz;
    let dist = to_target.length();
    let angle = to_target.y.atan2(to_target.x);

    let bob = (time.elapsed_secs() * 3.2).sin() * 0.18;
    ptr_tf.translation = Vec3::new(boat_xz.x, 1.15 + bob, boat_xz.y);
    ptr_tf.rotation = Quat::from_rotation_y(-angle);

    let scale = ((dist - 14.0) / 14.0).clamp(0.0, 1.0);
    ptr_tf.scale = Vec3::splat(scale);
}

fn update_camera_follow(
    time: Res<Time>,
    keys: Res<ButtonInput<KeyCode>>,
    ui_state: Res<TradeUiState>,
    layout: Res<ResponsiveLayout>,
    mut wheel_events: MessageReader<MouseWheel>,
    boat_q: Query<(&Transform, &Boat), Without<FollowCamera>>,
    mut cam_q: Query<(&mut Transform, &mut FollowCamera)>,
) {
    let dt = time.delta_secs().min(0.05);
    let Ok((boat_tf, boat)) = boat_q.single() else {
        return;
    };
    let Ok((mut cam_tf, mut cam)) = cam_q.single_mut() else {
        return;
    };

    if !ui_state.is_modal_open() {
        for ev in wheel_events.read() {
            cam.target_zoom = (cam.target_zoom - ev.y * 0.06).clamp(0.58, 1.85);
        }
        if keys.pressed(KeyCode::Equal) || keys.pressed(KeyCode::NumpadAdd) {
            cam.target_zoom = (cam.target_zoom - dt * 0.85).clamp(0.58, 1.85);
        }
        if keys.pressed(KeyCode::Minus) || keys.pressed(KeyCode::NumpadSubtract) {
            cam.target_zoom = (cam.target_zoom + dt * 0.85).clamp(0.58, 1.85);
        }
        if keys.pressed(KeyCode::KeyQ) {
            cam.orbit_yaw -= dt * 1.15;
        }
        if keys.pressed(KeyCode::KeyE) {
            cam.orbit_yaw += dt * 1.15;
        }
        if keys.just_pressed(KeyCode::KeyR) {
            cam.orbit_yaw = -0.34;
            cam.target_zoom = 1.0;
        }
    } else {
        // Drain wheel events when modal is open so camera doesn't jump later
        for _ in wheel_events.read() {}
    }

    cam.zoom += (cam.target_zoom - cam.zoom) * (dt * 6.0).min(1.0);

    let fwd = Vec3::new(boat.heading.cos(), 0.0, boat.heading.sin());
    let desired_ahead = fwd * (boat.speed * 0.42);
    cam.look_ahead = cam.look_ahead.lerp(desired_ahead, (dt * 2.5).min(1.0));

    let focus = Vec3::new(boat_tf.translation.x, 1.2, boat_tf.translation.z) + cam.look_ahead;

    // Pull camera gently wider on tall portrait phone screens so surrounding islands & dolphins stay framed!
    let aspect = layout.width / layout.height.max(1.0);
    let portrait_scale = if aspect < 0.92 {
        (0.95 / aspect.max(0.45)).clamp(1.0, 1.46)
    } else {
        1.0
    };
    let effective_zoom = cam.zoom * portrait_scale;

    let horiz_dist = 52.0 * effective_zoom;
    let height = 47.0 * effective_zoom;
    let offset = Vec3::new(
        cam.orbit_yaw.sin() * horiz_dist,
        height,
        cam.orbit_yaw.cos() * horiz_dist,
    );

    let desired_pos = focus + offset;
    cam_tf.translation = cam_tf.translation.lerp(desired_pos, (dt * 5.2).min(1.0));
    cam_tf.look_at(focus, Vec3::Y);
}
