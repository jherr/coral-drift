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

use bevy::prelude::*;
use bevy::window::WindowResolution;

use atmosphere::AtmospherePlugin;
use audio::GameAudioPlugin;
use boat::BoatPlugin;
use hud::HudPlugin;
use islands::IslandsPlugin;
use pirates::PiratesPlugin;
use trade::{ArchipelagoMarkets, PlayerEconomy, TradeUiState, update_market_economy};
use trade_ui::TradeUiPlugin;
use water::WaterPlugin;
use world::{Archipelago, VoyageState, Wind, update_wind};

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
        .init_resource::<VoyageState>()
        .init_resource::<PlayerEconomy>()
        .init_resource::<ArchipelagoMarkets>()
        .init_resource::<TradeUiState>()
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
        .add_systems(Update, (update_wind, update_market_economy))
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
