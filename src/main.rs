mod atmosphere;
mod audio;
mod boat;
mod hud;
mod islands;
mod pirates;
mod trade;
mod trade_ui;
mod water;
mod world;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use bevy::window::WindowResolution;

#[cfg(not(target_arch = "wasm32"))]
use bevy::app::AppExit;
#[cfg(not(target_arch = "wasm32"))]
use bevy::render::view::screenshot::{Screenshot, save_to_disk};

use atmosphere::AtmospherePlugin;
use audio::GameAudioPlugin;
#[cfg(not(target_arch = "wasm32"))]
use audio::AudioSettings;
use boat::BoatPlugin;
#[cfg(not(target_arch = "wasm32"))]
use boat::{Boat, FollowCamera};
use hud::HudPlugin;
use islands::IslandsPlugin;
use pirates::PiratesPlugin;
use trade::{ArchipelagoMarkets, PlayerEconomy, TradeUiState, update_market_economy};
#[cfg(not(target_arch = "wasm32"))]
use trade::{DockTab, ShipTier};
use trade_ui::TradeUiPlugin;
use water::WaterPlugin;
use world::{
    Archipelago, ResponsiveLayout, TimeOfDay, VoyageState, Wind, update_responsive_layout,
    update_time_of_day, update_wind,
};

fn resolve_asset_path() -> String {
    #[cfg(target_arch = "wasm32")]
    {
        "assets".to_string()
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if std::path::Path::new("assets").exists() {
            return "assets".to_string();
        }
        // When launched from a packaged macOS .app bundle or Windows zip folder, look beside the executable
        if let Ok(exe) = std::env::current_exe()
            && let Some(dir) = exe.parent()
        {
            let beside_exe = dir.join("assets");
            if beside_exe.exists() {
                return beside_exe.to_string_lossy().into_owned();
            }
            // macOS .app/Contents/Resources/assets fallback
            let mac_res = dir.join("../Resources/assets");
            if mac_res.exists() {
                return mac_res.to_string_lossy().into_owned();
            }
        }
        concat!(env!("CARGO_MANIFEST_DIR"), "/assets").to_string()
    }
}

fn main() {
    #[cfg(target_arch = "wasm32")]
    console_error_panic_hook::set_once();

    let mut app = App::new();

    let (win_w, win_h) = {
        #[cfg(not(target_arch = "wasm32"))]
        {
            if std::env::var("CORAL_DRIFT_PORTRAIT_TEST").is_ok() {
                (390, 844)
            } else {
                (1280, 800)
            }
        }
        #[cfg(target_arch = "wasm32")]
        {
            (1280, 800)
        }
    };

    app.insert_resource(ClearColor(Color::srgb(0.56, 0.87, 0.98)))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.76, 0.90, 1.0),
            brightness: 520.0,
            ..default()
        })
        .init_resource::<Archipelago>()
        .init_resource::<Wind>()
        .init_resource::<TimeOfDay>()
        .init_resource::<ResponsiveLayout>()
        .init_resource::<VoyageState>()
        .init_resource::<PlayerEconomy>()
        .init_resource::<ArchipelagoMarkets>()
        .init_resource::<TradeUiState>()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: resolve_asset_path(),
                    meta_check: AssetMetaCheck::Never,
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Coral Drift - 2.5D Tropical Sailing".to_string(),
                        resolution: WindowResolution::new(win_w, win_h),
                        canvas: Some("#coral-drift-canvas".to_string()),
                        fit_canvas_to_parent: true,
                        prevent_default_event_handling: true,
                        ..default()
                    }),
                    ..default()
                }),
        )
        .add_plugins((
            GameAudioPlugin,
            WaterPlugin,
            IslandsPlugin,
            BoatPlugin,
            PiratesPlugin,
            AtmospherePlugin,
            HudPlugin,
            TradeUiPlugin,
        ))
        .add_systems(Startup, setup_tropical_sunlight)
        .add_systems(
            Update,
            (
                update_responsive_layout,
                update_wind,
                update_time_of_day,
                update_market_economy,
            ),
        );

    #[cfg(not(target_arch = "wasm32"))]
    app.init_resource::<ScreenshotShowcase>().add_systems(
        Update,
        (handle_f12_screenshot, run_showcase_screenshot_capture),
    );

    app.run();
}

fn setup_tropical_sunlight(mut commands: Commands) {
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.97, 0.88),
            illuminance: 16_000.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(110.0, 145.0, 85.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Resource)]
struct ScreenshotShowcase {
    enabled: bool,
    out_dir: String,
    step: u32,
    frame_counter: u32,
    f12_counter: u32,
}

#[cfg(not(target_arch = "wasm32"))]
impl Default for ScreenshotShowcase {
    fn default() -> Self {
        let enabled = std::env::var("CORAL_DRIFT_CAPTURE_SHOTS").is_ok();
        let out_dir = std::env::var("CORAL_DRIFT_SHOT_DIR")
            .unwrap_or_else(|_| "docs/screenshots".to_string());
        if enabled {
            let _ = std::fs::create_dir_all(&out_dir);
        }
        Self {
            enabled,
            out_dir,
            step: 0,
            frame_counter: 0,
            f12_counter: 1,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn handle_f12_screenshot(
    mut commands: Commands,
    keys: Res<ButtonInput<KeyCode>>,
    mut showcase: ResMut<ScreenshotShowcase>,
    mut voyage: ResMut<VoyageState>,
) {
    if keys.just_pressed(KeyCode::F12) {
        let path = format!("coral_drift_shot_{}.png", showcase.f12_counter);
        showcase.f12_counter += 1;
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(path.clone()));
        voyage.show_toast(
            format!("Screenshot Saved: {}", path),
            "Captured native frame to project folder",
            2.6,
        );
    }
}

/// Optional automated showcase capture mode (`CORAL_DRIFT_CAPTURE_SHOTS=1`) for README screenshots.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
fn run_showcase_screenshot_capture(
    mut commands: Commands,
    mut showcase: ResMut<ScreenshotShowcase>,
    mut tod: ResMut<TimeOfDay>,
    mut economy: ResMut<PlayerEconomy>,
    mut voyage: ResMut<VoyageState>,
    mut ui_state: ResMut<TradeUiState>,
    mut audio: ResMut<AudioSettings>,
    mut exit: MessageWriter<AppExit>,
    mut boat_q: Query<(&mut Transform, &mut Boat), Without<FollowCamera>>,
    mut cam_q: Query<&mut FollowCamera>,
) {
    if !showcase.enabled {
        return;
    }
    audio.muted = true;
    showcase.frame_counter += 1;

    let Ok((mut boat_tf, mut boat)) = boat_q.single_mut() else {
        return;
    };

    match showcase.step {
        0 => {
            tod.phase = 0.03;
            voyage.toast_timer = 0.0;
            boat_tf.translation.x = 32.0;
            boat_tf.translation.z = 2.0;
            boat.heading = -0.32;
            boat.sail_level = 1.0;
            boat.speed = 16.0;
            if let Ok(mut cam) = cam_q.single_mut() {
                cam.target_zoom = 0.92;
                cam.zoom = 0.92;
                cam.orbit_yaw = -0.32;
            }
            if showcase.frame_counter == 35 {
                let p = format!("{}/tropical-day.png", showcase.out_dir);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(p));
                showcase.step = 1;
                showcase.frame_counter = 0;
            }
        }
        1 => {
            if showcase.frame_counter == 1 {
                tod.phase = 0.30;
                economy.money = 1650;
                economy.has_quartermaster = true;
                economy.autopilot_engaged = true;
                economy.current_ship = ShipTier::TradeWindSchooner;
                economy.owned_ships[ShipTier::TradeWindSchooner.index()] = true;
                economy.hull_hp = ShipTier::TradeWindSchooner.max_hull_hp();
                economy.cannon_level = 3;
                economy.ship_visual_version += 1;
                voyage.destination_island = Some(1);
                voyage.toast_timer = 0.0;
                boat_tf.translation.x = 46.0;
                boat_tf.translation.z = -18.0;
                boat.heading = -0.42;
                boat.sail_level = 1.0;
                boat.speed = 21.0;
                if let Ok(mut cam) = cam_q.single_mut() {
                    cam.target_zoom = 0.96;
                    cam.zoom = 0.96;
                    cam.orbit_yaw = -0.52;
                }
            }
            if showcase.frame_counter == 36 {
                voyage.toast_timer = 0.0;
                let p = format!("{}/golden-sunset.png", showcase.out_dir);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(p));
                showcase.step = 2;
                showcase.frame_counter = 0;
            }
        }
        2 => {
            if showcase.frame_counter == 1 {
                tod.phase = 0.55;
                economy.autopilot_engaged = false;
                voyage.destination_island = Some(2);
                voyage.toast_timer = 0.0;
                boat_tf.translation.x = -82.0;
                boat_tf.translation.z = -38.0;
                boat.heading = -2.45;
                boat.sail_level = 0.90;
                boat.speed = 15.0;
                if let Ok(mut cam) = cam_q.single_mut() {
                    cam.target_zoom = 1.24;
                    cam.zoom = 1.24;
                    cam.orbit_yaw = -0.25;
                }
            }
            if showcase.frame_counter == 38 {
                let p = format!("{}/moonlit-lagoon.png", showcase.out_dir);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(p));
                showcase.step = 3;
                showcase.frame_counter = 0;
            }
        }
        3 => {
            if showcase.frame_counter == 1 {
                tod.phase = 0.04;
                boat_tf.translation.x = 28.0;
                boat_tf.translation.z = 12.0;
                boat.sail_level = 0.0;
                boat.speed = 0.0;
                economy.cargo[1] = 8;
                economy.avg_cost[1] = 26.0;
                economy.cargo[0] = 4;
                economy.avg_cost[0] = 31.0;
                ui_state.open_dock(0, DockTab::Market);
                voyage.toast_timer = 0.0;
            }
            if showcase.frame_counter == 25 {
                let p = format!("{}/town-market.png", showcase.out_dir);
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk(p));
                showcase.step = 4;
                showcase.frame_counter = 0;
            }
        }
        _ => {
            if showcase.frame_counter == 25 {
                exit.write(AppExit::Success);
            }
        }
    }
}
