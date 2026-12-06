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

use bevy::app::AppExit;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::WindowResolution;

use atmosphere::AtmospherePlugin;
use audio::{AudioSettings, GameAudioPlugin};
use boat::{Boat, BoatPlugin, FollowCamera};
use hud::HudPlugin;
use islands::IslandsPlugin;
use pirates::PiratesPlugin;
use trade::{
    ArchipelagoMarkets, DockTab, PlayerEconomy, ShipTier, TradeUiState, update_market_economy,
};
use trade_ui::TradeUiPlugin;
use water::WaterPlugin;
use world::{Archipelago, TimeOfDay, VoyageState, Wind, update_time_of_day, update_wind};

fn main() {
    App::new()
        .insert_resource(ClearColor(Color::srgb(0.56, 0.87, 0.98)))
        .insert_resource(GlobalAmbientLight {
            color: Color::srgb(0.76, 0.90, 1.0),
            brightness: 520.0,
            ..default()
        })
        .init_resource::<Archipelago>()
        .init_resource::<Wind>()
        .init_resource::<TimeOfDay>()
        .init_resource::<VoyageState>()
        .init_resource::<PlayerEconomy>()
        .init_resource::<ArchipelagoMarkets>()
        .init_resource::<TradeUiState>()
        .init_resource::<ScreenshotShowcase>()
        .add_plugins(
            DefaultPlugins
                .set(AssetPlugin {
                    file_path: if std::path::Path::new("assets").exists() {
                        "assets".to_string()
                    } else {
                        concat!(env!("CARGO_MANIFEST_DIR"), "/assets").to_string()
                    },
                    ..default()
                })
                .set(WindowPlugin {
                    primary_window: Some(Window {
                        title: "Coral Drift — 2.5D Tropical Sailing".to_string(),
                        resolution: WindowResolution::new(1280, 800),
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
                update_wind,
                update_time_of_day,
                update_market_economy,
                handle_f12_screenshot,
                run_showcase_screenshot_capture,
            ),
        )
        .run();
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

#[derive(Resource)]
struct ScreenshotShowcase {
    enabled: bool,
    step: u32,
    frame_counter: u32,
    f12_counter: u32,
}

impl Default for ScreenshotShowcase {
    fn default() -> Self {
        let enabled = std::env::var("CORAL_DRIFT_CAPTURE_SHOTS").is_ok();
        if enabled {
            let _ = std::fs::create_dir_all("docs/screenshots");
        }
        Self {
            enabled,
            step: 0,
            frame_counter: 0,
            f12_counter: 1,
        }
    }
}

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
        // Shot 1: Tropical Day sailing right past Palm Haven & leaping dolphin pod!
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
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("docs/screenshots/tropical-day.png"));
                showcase.step = 1;
                showcase.frame_counter = 0;
            }
        }
        // Shot 2: Golden Sunset with upgraded twin-masted Trade Wind Schooner under FULL SAIL!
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
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("docs/screenshots/golden-sunset.png"));
                showcase.step = 2;
                showcase.frame_counter = 0;
            }
        }
        // Shot 3: Moonlit Lagoon Night approaching Lighthouse Key with rotating golden beacon & bioluminescent reefs!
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
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("docs/screenshots/moonlit-lagoon.png"));
                showcase.step = 3;
                showcase.frame_counter = 0;
            }
        }
        // Shot 4: Town Market Trading UI over sunlit Palm Haven Harbor!
        3 => {
            if showcase.frame_counter == 1 {
                tod.phase = 0.04;
                boat_tf.translation.x = 28.0;
                boat_tf.translation.z = 12.0;
                boat.sail_level = 0.0;
                boat.speed = 0.0;
                economy.cargo[1] = 8; // Spiced Rum in hold
                economy.avg_cost[1] = 26.0;
                economy.cargo[0] = 4; // Ukuleles in hold
                economy.avg_cost[0] = 31.0;
                ui_state.open_dock(0, DockTab::Market);
                voyage.toast_timer = 0.0;
            }
            if showcase.frame_counter == 25 {
                commands
                    .spawn(Screenshot::primary_window())
                    .observe(save_to_disk("docs/screenshots/town-market.png"));
                showcase.step = 4;
                showcase.frame_counter = 0;
            }
        }
        // Wait 20 frames for PNG disk write to finish cleanly, then exit
        _ => {
            if showcase.frame_counter == 25 {
                exit.write(AppExit::Success);
            }
        }
    }
}
