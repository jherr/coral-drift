use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::boat::Boat;
use crate::world::{Archipelago, MAX_ISLANDS, TimeOfDay, Wind};

pub struct WaterPlugin;

impl Plugin for WaterPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(MaterialPlugin::<TropicalWaterMaterial>::default())
            .add_systems(Startup, spawn_tropical_ocean)
            .add_systems(Update, update_water_uniforms);
    }
}

#[derive(ShaderType, Clone, Debug)]
pub struct WaterUniform {
    pub time_wind: Vec4,
    pub boat_info: Vec4,
    pub sun_dir: Vec4,
    pub sun_color: Vec4,
    pub sky_color: Vec4,
    pub islands: [Vec4; MAX_ISLANDS],
    pub island_meta: [Vec4; MAX_ISLANDS],
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct TropicalWaterMaterial {
    #[uniform(0)]
    pub uniform: WaterUniform,
}

impl Material for TropicalWaterMaterial {
    fn vertex_shader() -> ShaderRef {
        "shaders/tropical_water.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "shaders/tropical_water.wesl".into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Opaque
    }
}

#[derive(Component)]
pub struct OceanSurface;

/// Builds a generously subdivided flat ocean grid centered at the origin.
fn build_ocean_mesh(size: f32, subdivisions: u32) -> Mesh {
    let n = subdivisions + 1;
    let half = size * 0.5;
    let step = size / subdivisions as f32;

    let mut positions = Vec::with_capacity((n * n) as usize);
    let mut normals = Vec::with_capacity((n * n) as usize);
    let mut uvs = Vec::with_capacity((n * n) as usize);
    let mut indices = Vec::with_capacity((subdivisions * subdivisions * 6) as usize);

    for iz in 0..n {
        let z = -half + iz as f32 * step;
        let v = iz as f32 / subdivisions as f32;
        for ix in 0..n {
            let x = -half + ix as f32 * step;
            let u = ix as f32 / subdivisions as f32;
            positions.push([x, 0.0, z]);
            normals.push([0.0, 1.0, 0.0]);
            uvs.push([u, v]);
        }
    }

    for iz in 0..subdivisions {
        for ix in 0..subdivisions {
            let i0 = iz * n + ix;
            let i1 = i0 + 1;
            let i2 = i0 + n;
            let i3 = i2 + 1;

            indices.push(i0);
            indices.push(i2);
            indices.push(i1);

            indices.push(i1);
            indices.push(i2);
            indices.push(i3);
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
    mesh
}

fn spawn_tropical_ocean(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<TropicalWaterMaterial>>,
    archipelago: Res<Archipelago>,
    wind: Res<Wind>,
) {
    let mut islands_arr = [Vec4::new(9999.0, 9999.0, 1.0, 2.0); MAX_ISLANDS];
    let mut meta_arr = [Vec4::ZERO; MAX_ISLANDS];

    for (i, isl) in archipelago.islands.iter().take(MAX_ISLANDS).enumerate() {
        islands_arr[i] = Vec4::new(
            isl.position.x,
            isl.position.y,
            isl.land_radius,
            isl.shallow_radius,
        );
        meta_arr[i] = Vec4::new(isl.seed, isl.dock_angle, 0.0, 0.0);
    }

    let sky_linear = LinearRgba::from(Color::srgb(0.56, 0.87, 0.98));
    let sun_dir = Vec3::new(0.55, 0.72, 0.42).normalize();
    let wdir = wind.dir();

    let mat = materials.add(TropicalWaterMaterial {
        uniform: WaterUniform {
            time_wind: Vec4::new(0.0, wdir.x, wdir.y, wind.strength),
            boat_info: Vec4::new(0.0, 0.0, 0.0, 0.0),
            sun_dir: Vec4::new(sun_dir.x, sun_dir.y, sun_dir.z, 1.0),
            sun_color: Vec4::new(1.0, 0.95, 0.80, 0.0),
            sky_color: Vec4::new(sky_linear.red, sky_linear.green, sky_linear.blue, 1.0),
            islands: islands_arr,
            island_meta: meta_arr,
        },
    });

    // 1100 x 1100 tropical sea with 240x240 wave vertices (~4.5u spacing, ultra-smooth waves)
    let mesh = meshes.add(build_ocean_mesh(1100.0, 240));

    commands.spawn((
        OceanSurface,
        Mesh3d(mesh),
        MeshMaterial3d(mat),
        Transform::from_xyz(0.0, 0.0, 0.0),
    ));
}

fn update_water_uniforms(
    time: Res<Time>,
    wind: Res<Wind>,
    tod: Res<TimeOfDay>,
    boat_q: Query<(&Transform, &Boat)>,
    mut materials: ResMut<Assets<TropicalWaterMaterial>>,
    ocean_q: Query<&MeshMaterial3d<TropicalWaterMaterial>, With<OceanSurface>>,
) {
    let Ok(mat_handle) = ocean_q.single() else {
        return;
    };
    let Some(mut mat) = materials.get_mut(&mat_handle.0) else {
        return;
    };

    let wdir = wind.dir();
    mat.uniform.time_wind = Vec4::new(time.elapsed_secs(), wdir.x, wdir.y, wind.strength);

    let (light_dir, sun_col, _illum, sky_col, _amb, _ab, daylight) = tod.lighting_palette();
    let sun_lin = LinearRgba::from(sun_col);
    let sky_lin = LinearRgba::from(sky_col);
    let p = tod.phase.rem_euclid(1.0);
    // Warm golden glow peaks around sunset (0.28..0.34) and softly around sunrise (0.78..0.86)
    let sunset_glow = (1.0 - ((p - 0.30).abs() / 0.14).min(1.0)).powi(2)
        + (1.0 - ((p - 0.81).abs() / 0.11).min(1.0)).powi(2) * 0.65;

    mat.uniform.sun_dir = Vec4::new(light_dir.x, light_dir.y, light_dir.z, daylight);
    mat.uniform.sun_color = Vec4::new(
        sun_lin.red,
        sun_lin.green,
        sun_lin.blue,
        sunset_glow.clamp(0.0, 1.0),
    );
    mat.uniform.sky_color = Vec4::new(sky_lin.red, sky_lin.green, sky_lin.blue, 1.0);

    if let Ok((transform, boat)) = boat_q.single() {
        mat.uniform.boat_info = Vec4::new(
            transform.translation.x,
            transform.translation.z,
            boat.heading,
            boat.speed,
        );
    }
}
