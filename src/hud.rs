use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

use crate::audio::AudioSettings;
use crate::boat::{Boat, PointOfSail};
use crate::pirates::{NUM_PIRATES, PirateShip, PirateState, PlayerCannonState};
use crate::trade::PlayerEconomy;
use crate::trade_ui::{HoverColor, UiAction};
use crate::world::{Archipelago, TimeOfDay, VoyageState, Wind};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud).add_systems(
            Update,
            (
                update_hud_voyage_and_wind,
                update_hud_combat_and_audio,
                update_hud_minimap_and_toasts,
            ),
        );
    }
}

#[derive(Component)]
struct ShipTitleText;

#[derive(Component)]
struct VoyageStatsText;

#[derive(Component)]
struct VoyageQuestText;

#[derive(Component)]
struct HullText;

#[derive(Component)]
struct HullBarFill;

#[derive(Component)]
struct CannonStatusText;

#[derive(Component)]
struct SailStateText;

#[derive(Component)]
struct SailBarFill;

#[derive(Component)]
struct WindArrowNeedle;

#[derive(Component)]
struct SpeedText;

#[derive(Component)]
struct PointOfSailText;

#[derive(Component)]
struct AudioStatusText;

#[derive(Component)]
struct TimeOfDayText;

#[derive(Component)]
struct AutopilotBtn;

#[derive(Component)]
struct AutopilotBtnText;

#[derive(Component)]
struct ToastPanel;

#[derive(Component)]
struct ToastTitleText;

#[derive(Component)]
struct ToastSubtitleText;

#[derive(Component)]
struct ControlsBar;

#[derive(Component)]
struct MinimapBoatMarker;

#[derive(Component)]
struct MinimapIslandDot {
    island_id: usize,
}

#[derive(Component)]
struct MinimapPirateDot {
    pirate_id: usize,
}

const MINIMAP_SIZE: f32 = 160.0;
const MINIMAP_WORLD_SPAN: f32 = 290.0;

fn world_to_minimap_px(pos: Vec2, dot_size: f32) -> (f32, f32) {
    let half = MINIMAP_SIZE * 0.5;
    let nx = (pos.x / MINIMAP_WORLD_SPAN).clamp(-0.92, 0.92);
    let nz = (pos.y / MINIMAP_WORLD_SPAN).clamp(-0.92, 0.92);
    let left = half + nx * (half - 10.0) - dot_size * 0.5;
    let top = half + nz * (half - 10.0) - dot_size * 0.5;
    (left, top)
}

fn spawn_hud(mut commands: Commands, archipelago: Res<Archipelago>) {
    let panel_bg = Color::srgba(0.03, 0.14, 0.24, 0.80);
    let panel_border = Color::srgba(0.38, 0.86, 0.94, 0.45);
    let gold_accent = Color::srgb(1.0, 0.85, 0.35);
    let aqua_accent = Color::srgb(0.45, 0.96, 0.95);
    let cream_text = Color::srgb(0.96, 0.97, 0.98);
    let muted_text = Color::srgb(0.74, 0.88, 0.94);

    commands
        .spawn((
            Node {
                width: Val::Percent(100.0),
                height: Val::Percent(100.0),
                position_type: PositionType::Absolute,
                ..default()
            },
            Pickable::IGNORE,
        ))
        .with_children(|root| {
            // 1. TOP-LEFT VOYAGE, COMBAT & MERCHANT CARD
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(18.0),
                    left: Val::Px(18.0),
                    width: Val::Px(332.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(5.5),
                    padding: UiRect::all(Val::Px(14.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(panel_bg),
                BorderColor::all(panel_border),
            ))
            .with_children(|card| {
                card.spawn((
                    ShipTitleText,
                    Text::new("CORAL DRIFT - Coconut Skiff"),
                    TextFont {
                        font_size: FontSize::Px(15.5),
                        ..default()
                    },
                    TextColor(gold_accent),
                ));

                card.spawn((
                    VoyageStatsText,
                    Text::new("Gold: $250  |  Cargo: 0 / 10  |  Islands: 1 / 8"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(cream_text),
                ));

                card.spawn((
                    VoyageQuestText,
                    Text::new("Destination: Coral Atoll (120m)"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(aqua_accent),
                ));

                // Hull Integrity HP bar
                card.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    ..default()
                })
                .with_children(|row| {
                    row.spawn((
                        HullText,
                        Text::new("Hull: 100 / 100 HP"),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.36, 0.94, 0.56)),
                    ));
                    row.spawn((
                        CannonStatusText,
                        Text::new("Cannons: READY [C]"),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(gold_accent),
                    ));
                });

                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(7.0),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.02, 0.08, 0.14, 0.85)),
                ))
                .with_children(|track| {
                    track.spawn((
                        HullBarFill,
                        Node {
                            width: Val::Percent(100.0),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.28, 0.88, 0.48)),
                    ));
                });

                // Sail Trim label + bar
                card.spawn((
                    SailStateText,
                    Text::new("Sail: Anchored (0%)"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(muted_text),
                ));

                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(7.0),
                        border_radius: BorderRadius::all(Val::Px(4.0)),
                        overflow: Overflow::clip(),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.02, 0.08, 0.14, 0.85)),
                ))
                .with_children(|track| {
                    track.spawn((
                        SailBarFill,
                        Node {
                            width: Val::Percent(0.0),
                            height: Val::Percent(100.0),
                            border_radius: BorderRadius::all(Val::Px(4.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.22, 0.88, 0.85)),
                    ));
                });

                // Quick-action button row: [M] Prices & Routes  +  [P] Auto-Pilot
                card.spawn(Node {
                    width: Val::Percent(100.0),
                    margin: UiRect::top(Val::Px(4.0)),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|row| {
                    let btn_bg = Color::srgb(0.09, 0.44, 0.58);
                    let btn_hover = Color::srgb(0.14, 0.60, 0.76);
                    row.spawn((
                        UiAction::OpenLedger,
                        HoverColor {
                            normal: btn_bg,
                            hover: btn_hover,
                        },
                        Node {
                            width: Val::Percent(56.0),
                            padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                            border_radius: BorderRadius::all(Val::Px(7.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(btn_bg),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            Text::new("[M] Prices & Routes"),
                            TextFont {
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(cream_text),
                            Pickable::IGNORE,
                        ));
                    });

                    let ap_bg = Color::srgba(0.14, 0.24, 0.34, 0.85);
                    row.spawn((
                        AutopilotBtn,
                        UiAction::ToggleAutopilot,
                        Node {
                            width: Val::Percent(44.0),
                            padding: UiRect::axes(Val::Px(8.0), Val::Px(6.0)),
                            border_radius: BorderRadius::all(Val::Px(7.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(ap_bg),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            AutopilotBtnText,
                            Text::new("[P] Auto-Pilot"),
                            TextFont {
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(muted_text),
                            Pickable::IGNORE,
                        ));
                    });
                });
            });

            // 2. TOP-CENTER DISCOVERY / COMBAT / NOTIFICATION TOAST BANNER
            root.spawn((
                ToastPanel,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(20.0),
                    left: Val::Percent(50.0),
                    width: Val::Px(480.0),
                    margin: UiRect {
                        left: Val::Px(-240.0),
                        ..default()
                    },
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::axes(Val::Px(18.0), Val::Px(12.0)),
                    border: UiRect::all(Val::Px(2.0)),
                    border_radius: BorderRadius::all(Val::Px(14.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.04, 0.16, 0.27, 0.88)),
                BorderColor::all(Color::srgba(1.0, 0.84, 0.32, 0.85)),
                Pickable::IGNORE,
            ))
            .with_children(|toast| {
                toast.spawn((
                    ToastTitleText,
                    Text::new("Welcome to Palm Haven!"),
                    TextFont {
                        font_size: FontSize::Px(17.5),
                        ..default()
                    },
                    TextColor(gold_accent),
                    Pickable::IGNORE,
                ));
                toast.spawn((
                    ToastSubtitleText,
                    Text::new("Press [F] to Dock & Trade, or [M] to Compare All Town Prices"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(cream_text),
                    Pickable::IGNORE,
                ));
            });

            // 3. TOP-RIGHT WIND ROSE, SPEEDOMETER & AUDIO STATUS
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(18.0),
                    right: Val::Px(18.0),
                    width: Val::Px(166.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(5.0),
                    padding: UiRect::all(Val::Px(12.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(panel_bg),
                BorderColor::all(panel_border),
            ))
            .with_children(|wind_box| {
                wind_box.spawn((
                    Text::new("TRADE WIND"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(muted_text),
                ));

                wind_box
                    .spawn((
                        Node {
                            width: Val::Px(82.0),
                            height: Val::Px(82.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(41.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.11, 0.20, 0.88)),
                        BorderColor::all(Color::srgba(0.42, 0.88, 0.96, 0.55)),
                    ))
                    .with_children(|dial| {
                        dial.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(2.0),
                                ..default()
                            },
                            Text::new("N"),
                            TextFont {
                                font_size: FontSize::Px(10.5),
                                ..default()
                            },
                            TextColor(gold_accent),
                        ));
                        dial.spawn((
                            WindArrowNeedle,
                            Node {
                                width: Val::Px(10.0),
                                height: Val::Px(54.0),
                                flex_direction: FlexDirection::Column,
                                align_items: AlignItems::Center,
                                justify_content: JustifyContent::FlexStart,
                                ..default()
                            },
                            UiTransform::IDENTITY,
                        ))
                        .with_children(|needle| {
                            needle.spawn((
                                Node {
                                    width: Val::Px(10.0),
                                    height: Val::Px(10.0),
                                    border_radius: BorderRadius::all(Val::Px(5.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.28, 0.96, 0.92)),
                            ));
                            needle.spawn((
                                Node {
                                    width: Val::Px(3.5),
                                    height: Val::Px(36.0),
                                    border_radius: BorderRadius::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.75, 0.95, 1.0)),
                            ));
                        });
                    });

                wind_box.spawn((
                    SpeedText,
                    Text::new("0.0 kn"),
                    TextFont {
                        font_size: FontSize::Px(16.5),
                        ..default()
                    },
                    TextColor(cream_text),
                ));

                wind_box.spawn((
                    PointOfSailText,
                    Text::new("Anchored"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(aqua_accent),
                ));

                wind_box.spawn((
                    TimeOfDayText,
                    Text::new("Tropical Day [T]"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(gold_accent),
                ));

                wind_box.spawn((
                    AudioStatusText,
                    Text::new("Music [N]  |  SFX [V]"),
                    TextFont {
                        font_size: FontSize::Px(10.5),
                        ..default()
                    },
                    TextColor(muted_text),
                ));
            });

            // 4. BOTTOM-RIGHT CLICKABLE ARCHIPELAGO MINIMAP (WITH LIVE PIRATES!)
            root.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(18.0),
                    right: Val::Px(18.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::all(Val::Px(10.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(16.0)),
                    ..default()
                },
                BackgroundColor(panel_bg),
                BorderColor::all(panel_border),
            ))
            .with_children(|chart_wrap| {
                chart_wrap.spawn((
                    Text::new("ARCHIPELAGO CHART"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(muted_text),
                ));

                chart_wrap
                    .spawn((
                        Node {
                            width: Val::Px(MINIMAP_SIZE),
                            height: Val::Px(MINIMAP_SIZE),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(MINIMAP_SIZE * 0.5)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.24, 0.42, 0.90)),
                        BorderColor::all(Color::srgba(0.45, 0.90, 0.96, 0.55)),
                    ))
                    .with_children(|map| {
                        map.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(MINIMAP_SIZE * 0.5 - 0.5),
                                top: Val::Px(0.0),
                                width: Val::Px(1.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.6, 0.9, 1.0, 0.12)),
                            Pickable::IGNORE,
                        ));
                        map.spawn((
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(MINIMAP_SIZE * 0.5 - 0.5),
                                left: Val::Px(0.0),
                                height: Val::Px(1.0),
                                width: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.6, 0.9, 1.0, 0.12)),
                            Pickable::IGNORE,
                        ));

                        // Clickable Island Dots
                        for island in &archipelago.islands {
                            let dot_sz = (island.land_radius * 0.48).clamp(11.0, 16.0);
                            let (lx, ty) = world_to_minimap_px(island.position, dot_sz);
                            map.spawn((
                                MinimapIslandDot {
                                    island_id: island.id,
                                },
                                UiAction::SetDestination(island.id),
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(lx),
                                    top: Val::Px(ty),
                                    width: Val::Px(dot_sz),
                                    height: Val::Px(dot_sz),
                                    border: UiRect::all(Val::Px(1.5)),
                                    border_radius: BorderRadius::all(Val::Px(dot_sz * 0.5)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.48, 0.62, 0.70)),
                                BorderColor::all(Color::srgba(1.0, 1.0, 1.0, 0.5)),
                            ));
                        }

                        // Live Pirate markers (flashing dark-crimson dots)
                        for pid in 0..NUM_PIRATES {
                            map.spawn((
                                MinimapPirateDot { pirate_id: pid },
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(8.0),
                                    height: Val::Px(8.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.95, 0.14, 0.16)),
                                BorderColor::all(Color::srgb(0.10, 0.05, 0.05)),
                                Pickable::IGNORE,
                            ));
                        }

                        // Player boat marker
                        map.spawn((
                            MinimapBoatMarker,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(MINIMAP_SIZE * 0.5 - 5.0),
                                top: Val::Px(MINIMAP_SIZE * 0.5 - 5.0),
                                width: Val::Px(10.0),
                                height: Val::Px(10.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(5.0)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.24, 0.96, 0.92)),
                            BorderColor::all(Color::WHITE),
                            Pickable::IGNORE,
                        ));
                    });

                chart_wrap.spawn((
                    Text::new("Click island = Route  |  Red = Pirates"),
                    TextFont {
                        font_size: FontSize::Px(10.0),
                        ..default()
                    },
                    TextColor(muted_text),
                ));
            });

            // 5. BOTTOM-CENTER COMPACT CONTROLS BAR
            root.spawn((
                ControlsBar,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(14.0),
                    left: Val::Percent(50.0),
                    width: Val::Px(680.0),
                    margin: UiRect {
                        left: Val::Px(-340.0),
                        ..default()
                    },
                    justify_content: JustifyContent::Center,
                    padding: UiRect::axes(Val::Px(12.0), Val::Px(7.0)),
                    border: UiRect::all(Val::Px(1.0)),
                    border_radius: BorderRadius::all(Val::Px(10.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.03, 0.13, 0.22, 0.74)),
                BorderColor::all(Color::srgba(0.40, 0.85, 0.94, 0.32)),
                Pickable::IGNORE,
            ))
            .with_children(|bar| {
                bar.spawn((
                    Text::new(
                        "W/S: Sail | A/D: Steer | C: Cannons | F: Dock | M: Prices | P: Auto-Pilot | T: Sunset | N: Music | V: Mute",
                    ),
                    TextFont {
                        font_size: FontSize::Px(10.5),
                        ..default()
                    },
                    TextColor(muted_text),
                    Pickable::IGNORE,
                ));
            });
        });
}

#[allow(clippy::too_many_arguments)]
fn update_hud_voyage_and_wind(
    wind: Res<Wind>,
    archipelago: Res<Archipelago>,
    voyage: Res<VoyageState>,
    economy: Res<PlayerEconomy>,
    boat_q: Query<(&Transform, &Boat)>,
    mut title_q: Query<
        &mut Text,
        (
            With<ShipTitleText>,
            Without<VoyageStatsText>,
            Without<VoyageQuestText>,
            Without<SailStateText>,
            Without<SpeedText>,
            Without<PointOfSailText>,
        ),
    >,
    mut stats_q: Query<
        &mut Text,
        (
            With<VoyageStatsText>,
            Without<ShipTitleText>,
            Without<VoyageQuestText>,
            Without<SailStateText>,
            Without<SpeedText>,
            Without<PointOfSailText>,
        ),
    >,
    mut quest_q: Query<
        &mut Text,
        (
            With<VoyageQuestText>,
            Without<ShipTitleText>,
            Without<VoyageStatsText>,
            Without<SailStateText>,
            Without<SpeedText>,
            Without<PointOfSailText>,
        ),
    >,
    mut sail_txt_q: Query<
        &mut Text,
        (
            With<SailStateText>,
            Without<ShipTitleText>,
            Without<VoyageStatsText>,
            Without<VoyageQuestText>,
            Without<SpeedText>,
            Without<PointOfSailText>,
        ),
    >,
    mut sail_bar_q: Query<&mut Node, With<SailBarFill>>,
    mut wind_needle_q: Query<&mut UiTransform, With<WindArrowNeedle>>,
    mut speed_txt_q: Query<
        &mut Text,
        (
            With<SpeedText>,
            Without<ShipTitleText>,
            Without<VoyageStatsText>,
            Without<VoyageQuestText>,
            Without<SailStateText>,
            Without<PointOfSailText>,
        ),
    >,
    mut pos_txt_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<PointOfSailText>,
            Without<ShipTitleText>,
            Without<VoyageStatsText>,
            Without<VoyageQuestText>,
            Without<SailStateText>,
            Without<SpeedText>,
        ),
    >,
) {
    let Ok((boat_tf, boat)) = boat_q.single() else {
        return;
    };
    let boat_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);

    if let Ok(mut txt) = title_q.single_mut() {
        **txt = format!("CORAL DRIFT - {}", economy.current_ship.name());
    }

    if let Ok(mut txt) = stats_q.single_mut() {
        **txt = format!(
            "Gold: ${}   |   Cargo: {} / {}   |   Islands: {} / {}",
            economy.money,
            economy.cargo_used(),
            economy.cargo_capacity(),
            voyage.discovered_count,
            archipelago.islands.len(),
        );
    }

    if let Ok(mut txt) = quest_q.single_mut() {
        if let Some(dest_id) = voyage.destination_island {
            let target = &archipelago.islands[dest_id];
            let dist_m = boat_xz.distance(target.harbor_zone_center()).round() as i32;
            **txt = format!("Destination: {} ({}m)", target.name, dist_m);
        } else {
            **txt = "Destination: None (Press [M] or click chart)".to_string();
        }
    }

    let sail_pct = (boat.sail_level * 100.0).round() as i32;
    if let Ok(mut txt) = sail_txt_q.single_mut() {
        let state = if sail_pct == 0 {
            "Anchored"
        } else if sail_pct >= 95 {
            "Full Sail"
        } else if sail_pct >= 45 {
            "Half Sail"
        } else {
            "Reefed"
        };
        **txt = format!("Sail: {} ({}%)", state, sail_pct);
    }

    if let Ok(mut node) = sail_bar_q.single_mut() {
        node.width = Val::Percent(boat.sail_level * 100.0);
    }

    if let Ok(mut ui_tf) = wind_needle_q.single_mut() {
        ui_tf.rotation = Rot2::radians(wind.angle + FRAC_PI_2);
    }

    if let Ok(mut txt) = speed_txt_q.single_mut() {
        let knots = (boat.speed.abs() * 0.62).max(0.0);
        if boat.boost_timer > 0.0 {
            **txt = format!("{:.1} kn  GUST!", knots);
        } else {
            **txt = format!("{:.1} kn", knots);
        }
    }

    if let Ok((mut txt, mut col)) = pos_txt_q.single_mut() {
        **txt = boat.point_of_sail.label().to_string();
        col.0 = match boat.point_of_sail {
            PointOfSail::BroadReach | PointOfSail::BeamReach => Color::srgb(0.32, 0.98, 0.84),
            PointOfSail::Running | PointOfSail::CloseHauled => Color::srgb(0.68, 0.92, 1.0),
            PointOfSail::IntoWind => Color::srgb(1.0, 0.78, 0.42),
            PointOfSail::Anchored => Color::srgb(0.65, 0.75, 0.82),
        };
    }
}

fn update_hud_combat_and_audio(
    economy: Res<PlayerEconomy>,
    cannon_state: Res<PlayerCannonState>,
    audio: Res<AudioSettings>,
    tod: Res<TimeOfDay>,
    mut hull_txt_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<HullText>,
            Without<CannonStatusText>,
            Without<AudioStatusText>,
            Without<TimeOfDayText>,
            Without<AutopilotBtnText>,
        ),
    >,
    mut hull_bar_q: Query<
        (&mut Node, &mut BackgroundColor),
        (With<HullBarFill>, Without<AutopilotBtn>),
    >,
    mut cannon_txt_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<CannonStatusText>,
            Without<HullText>,
            Without<AudioStatusText>,
            Without<TimeOfDayText>,
            Without<AutopilotBtnText>,
        ),
    >,
    mut tod_txt_q: Query<
        &mut Text,
        (
            With<TimeOfDayText>,
            Without<HullText>,
            Without<CannonStatusText>,
            Without<AudioStatusText>,
            Without<AutopilotBtnText>,
        ),
    >,
    mut audio_txt_q: Query<
        &mut Text,
        (
            With<AudioStatusText>,
            Without<HullText>,
            Without<CannonStatusText>,
            Without<TimeOfDayText>,
            Without<AutopilotBtnText>,
        ),
    >,
    mut ap_btn_q: Query<&mut BackgroundColor, (With<AutopilotBtn>, Without<HullBarFill>)>,
    mut ap_txt_q: Query<
        (&mut Text, &mut TextColor),
        (
            With<AutopilotBtnText>,
            Without<HullText>,
            Without<CannonStatusText>,
            Without<AudioStatusText>,
            Without<TimeOfDayText>,
        ),
    >,
) {
    let hp_frac = (economy.hull_hp / economy.max_hull_hp()).clamp(0.0, 1.0);
    let hp_col = if hp_frac > 0.6 {
        Color::srgb(0.32, 0.92, 0.54)
    } else if hp_frac > 0.3 {
        Color::srgb(1.0, 0.76, 0.24)
    } else {
        Color::srgb(0.98, 0.28, 0.24)
    };

    if let Ok((mut txt, mut col)) = hull_txt_q.single_mut() {
        **txt = format!(
            "Hull: {:.0} / {:.0} HP",
            economy.hull_hp,
            economy.max_hull_hp()
        );
        col.0 = hp_col;
    }

    if let Ok((mut node, mut bg)) = hull_bar_q.single_mut() {
        node.width = Val::Percent(hp_frac * 100.0);
        bg.0 = hp_col;
    }

    if let Ok((mut txt, mut col)) = cannon_txt_q.single_mut() {
        if cannon_state.cooldown <= 0.01 {
            **txt = format!("Cannons x{}: READY [C]", economy.cannon_volley_count());
            col.0 = Color::srgb(1.0, 0.85, 0.34);
        } else {
            **txt = format!("Reloading {:.1}s...", cannon_state.cooldown);
            col.0 = Color::srgb(0.75, 0.82, 0.88);
        }
    }

    if let Ok(mut txt) = tod_txt_q.single_mut() {
        **txt = format!("{} [T]", tod.label());
    }

    if let Ok(mut txt) = audio_txt_q.single_mut() {
        **txt = if audio.muted {
            "Audio: MUTED [V]".to_string()
        } else if audio.music_enabled {
            "Music: ON [N] | [V]".to_string()
        } else {
            "Music: OFF [N] | [V]".to_string()
        };
    }

    if let Ok(mut bg) = ap_btn_q.single_mut() {
        bg.0 = if economy.autopilot_engaged {
            Color::srgb(0.14, 0.74, 0.48)
        } else if economy.has_quartermaster {
            Color::srgb(0.10, 0.46, 0.56)
        } else {
            Color::srgba(0.12, 0.20, 0.28, 0.78)
        };
    }
    if let Ok((mut txt, mut col)) = ap_txt_q.single_mut() {
        if economy.autopilot_engaged {
            **txt = "AUTO-PILOT: ON".to_string();
            col.0 = Color::srgb(0.02, 0.10, 0.08);
        } else if economy.has_quartermaster {
            **txt = "[P] Auto-Pilot".to_string();
            col.0 = Color::srgb(0.96, 0.98, 1.0);
        } else {
            **txt = "Auto-Pilot ($350)".to_string();
            col.0 = Color::srgb(0.64, 0.78, 0.86);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn update_hud_minimap_and_toasts(
    time: Res<Time>,
    archipelago: Res<Archipelago>,
    voyage: Res<VoyageState>,
    boat_q: Query<&Transform, With<Boat>>,
    pirate_q: Query<(&Transform, &PirateShip), Without<Boat>>,
    mut toast_panel_q: Query<
        &mut Visibility,
        (
            With<ToastPanel>,
            Without<ControlsBar>,
            Without<MinimapPirateDot>,
        ),
    >,
    mut toast_title_q: Query<&mut Text, (With<ToastTitleText>, Without<ToastSubtitleText>)>,
    mut toast_sub_q: Query<&mut Text, (With<ToastSubtitleText>, Without<ToastTitleText>)>,
    mut controls_q: Query<
        &mut Visibility,
        (
            With<ControlsBar>,
            Without<ToastPanel>,
            Without<MinimapPirateDot>,
        ),
    >,
    mut map_boat_q: Query<&mut Node, (With<MinimapBoatMarker>, Without<MinimapPirateDot>)>,
    mut map_islands_q: Query<(&MinimapIslandDot, &mut BackgroundColor, &mut BorderColor)>,
    mut map_pirates_q: Query<
        (&MinimapPirateDot, &mut Node, &mut Visibility),
        (
            Without<MinimapBoatMarker>,
            Without<ToastPanel>,
            Without<ControlsBar>,
        ),
    >,
) {
    if let Ok(mut vis) = toast_panel_q.single_mut() {
        *vis = if voyage.toast_timer > 0.0 {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
    if let Ok(mut t_title) = toast_title_q.single_mut() {
        **t_title = voyage.toast_title.clone();
    }
    if let Ok(mut t_sub) = toast_sub_q.single_mut() {
        **t_sub = voyage.toast_subtitle.clone();
    }

    if let Ok(mut vis) = controls_q.single_mut() {
        *vis = if voyage.show_controls {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    if let Ok(boat_tf) = boat_q.single() {
        let boat_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);
        if let Ok(mut node) = map_boat_q.single_mut() {
            let (lx, ty) = world_to_minimap_px(boat_xz, 10.0);
            node.left = Val::Px(lx);
            node.top = Val::Px(ty);
        }
    }

    // Update live Pirate dots on the minimap
    for (pdot, mut node, mut vis) in &mut map_pirates_q {
        if let Some((ptf, pirate)) = pirate_q.iter().find(|(_, p)| p.id == pdot.pirate_id) {
            if matches!(pirate.state, PirateState::Patrol | PirateState::Chase) {
                *vis = Visibility::Visible;
                let (lx, ty) =
                    world_to_minimap_px(Vec2::new(ptf.translation.x, ptf.translation.z), 8.0);
                node.left = Val::Px(lx);
                node.top = Val::Px(ty);
            } else {
                *vis = Visibility::Hidden;
            }
        }
    }

    let pulse = (time.elapsed_secs() * 5.0).sin() * 0.5 + 0.5;
    for (dot, mut bg, mut border) in &mut map_islands_q {
        let isl = &archipelago.islands[dot.island_id];
        if voyage.destination_island == Some(dot.island_id) {
            bg.0 = Color::srgb(1.0, 0.80 + 0.16 * pulse, 0.18 + 0.20 * pulse);
            *border = BorderColor::all(Color::WHITE);
        } else if isl.discovered {
            bg.0 = Color::srgb(0.28, 0.86, 0.42);
            *border = BorderColor::all(Color::srgba(0.95, 0.98, 0.80, 0.75));
        } else {
            bg.0 = Color::srgb(0.42, 0.56, 0.66);
            *border = BorderColor::all(Color::srgba(0.85, 0.92, 0.98, 0.35));
        }
    }
}
