use bevy::prelude::*;
use std::f32::consts::FRAC_PI_2;

use crate::audio::AudioSettings;
use crate::boat::{Boat, PointOfSail};
use crate::pirates::{NUM_PIRATES, PirateShip, PirateState, PlayerCannonState};
use crate::trade::PlayerEconomy;
use crate::trade_ui::{HoverColor, UiAction};
use crate::world::{Archipelago, ResponsiveLayout, TimeOfDay, VoyageState, Wind};

pub struct HudPlugin;

impl Plugin for HudPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_hud).add_systems(
            Update,
            (
                apply_responsive_hud_layout,
                update_hud_voyage_and_wind,
                update_hud_combat_and_audio,
                update_hud_touch_buttons,
                update_hud_minimap_and_toasts,
            ),
        );
    }
}

#[derive(Component)]
struct VoyageCardRoot;

#[derive(Component)]
struct DesktopOnlyHud;

#[derive(Component)]
struct CompactOnlyHud;

#[derive(Component)]
struct WindCardRoot;

#[derive(Component)]
struct WindDialCircle;

#[derive(Component)]
struct MinimapCardRoot;

#[derive(Component)]
struct MinimapCircle;

#[derive(Component)]
struct MinimapCrossV;

#[derive(Component)]
struct MinimapCrossH;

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
struct PricesBtnText;

#[derive(Component)]
struct TouchSailBtn;

#[derive(Component)]
struct TouchSailBtnText;

#[derive(Component)]
struct TouchFireBtn;

#[derive(Component)]
struct TouchFireBtnText;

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

const MINIMAP_WORLD_SPAN: f32 = 290.0;

fn world_to_minimap_px(pos: Vec2, map_size: f32, dot_size: f32) -> (f32, f32) {
    let half = map_size * 0.5;
    let margin = (map_size * 0.065).max(7.0);
    let nx = (pos.x / MINIMAP_WORLD_SPAN).clamp(-0.92, 0.92);
    let nz = (pos.y / MINIMAP_WORLD_SPAN).clamp(-0.92, 0.92);
    let left = half + nx * (half - margin) - dot_size * 0.5;
    let top = half + nz * (half - margin) - dot_size * 0.5;
    (left, top)
}

fn spawn_hud(mut commands: Commands, archipelago: Res<Archipelago>) {
    let panel_bg = Color::srgba(0.03, 0.14, 0.24, 0.78);
    let panel_border = Color::srgba(0.38, 0.86, 0.94, 0.42);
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
            // 1. TOP-LEFT VOYAGE & MERCHANT CARD (adapts to sleek pill on portrait phones!)
            root.spawn((
                VoyageCardRoot,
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
                    DesktopOnlyHud,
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
                    Text::new("$250  |  0/10  |  1/8"),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(cream_text),
                ));

                card.spawn((
                    VoyageQuestText,
                    Text::new("-> Coral Atoll (120m)"),
                    TextFont {
                        font_size: FontSize::Px(12.5),
                        ..default()
                    },
                    TextColor(aqua_accent),
                ));

                // Desktop-only Hull/Cannon text row (on compact mobile, the slim HP bar + bottom Fire button keep it super chill!)
                card.spawn((
                    DesktopOnlyHud,
                    Node {
                        width: Val::Percent(100.0),
                        flex_direction: FlexDirection::Row,
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    },
                ))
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
                        Text::new("Cannons x1: READY [C]"),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(gold_accent),
                    ));
                });

                // Hull HP bar (always visible, slim & clean)
                card.spawn((
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(6.0),
                        border_radius: BorderRadius::all(Val::Px(3.0)),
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
                            border_radius: BorderRadius::all(Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.28, 0.88, 0.48)),
                    ));
                });

                // Desktop-only Sail trim label + bar
                card.spawn((
                    DesktopOnlyHud,
                    SailStateText,
                    Text::new("Sail: Anchored (0%)"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(muted_text),
                ));

                card.spawn((
                    DesktopOnlyHud,
                    Node {
                        width: Val::Percent(100.0),
                        height: Val::Px(6.0),
                        border_radius: BorderRadius::all(Val::Px(3.0)),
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
                            border_radius: BorderRadius::all(Val::Px(3.0)),
                            ..default()
                        },
                        BackgroundColor(Color::srgb(0.22, 0.88, 0.85)),
                    ));
                });

                // Action buttons row: Prices & Routes + Auto-Pilot
                card.spawn(Node {
                    width: Val::Percent(100.0),
                    margin: UiRect::top(Val::Px(3.0)),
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
                            width: Val::Percent(52.0),
                            min_height: Val::Px(32.0),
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
                            PricesBtnText,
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
                            width: Val::Percent(48.0),
                            min_height: Val::Px(32.0),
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

            // 2. TOAST NOTIFICATION BANNER (repositioned below top pills on compact portrait!)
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
                    row_gap: Val::Px(3.0),
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                    border: UiRect::all(Val::Px(1.8)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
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
                        font_size: FontSize::Px(15.5),
                        ..default()
                    },
                    TextColor(gold_accent),
                    Pickable::IGNORE,
                ));
                toast.spawn((
                    ToastSubtitleText,
                    Text::new("Touch ocean to steer, or tap Dock & Trade!"),
                    TextFont {
                        font_size: FontSize::Px(12.0),
                        ..default()
                    },
                    TextColor(cream_text),
                    Pickable::IGNORE,
                ));
            });

            // 3. TOP-RIGHT WIND ROSE, SPEED, SUNSET & AUDIO TOGGLES
            root.spawn((
                WindCardRoot,
                Node {
                    position_type: PositionType::Absolute,
                    top: Val::Px(18.0),
                    right: Val::Px(18.0),
                    width: Val::Px(166.0),
                    flex_direction: FlexDirection::Column,
                    align_items: AlignItems::Center,
                    row_gap: Val::Px(4.0),
                    padding: UiRect::all(Val::Px(11.0)),
                    border: UiRect::all(Val::Px(1.5)),
                    border_radius: BorderRadius::all(Val::Px(12.0)),
                    ..default()
                },
                BackgroundColor(panel_bg),
                BorderColor::all(panel_border),
            ))
            .with_children(|wind_box| {
                wind_box.spawn((
                    DesktopOnlyHud,
                    Text::new("TRADE WIND"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(muted_text),
                ));

                wind_box
                    .spawn((
                        WindDialCircle,
                        Node {
                            width: Val::Px(78.0),
                            height: Val::Px(78.0),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(39.0)),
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
                                font_size: FontSize::Px(9.5),
                                ..default()
                            },
                            TextColor(gold_accent),
                        ));
                        dial.spawn((
                            WindArrowNeedle,
                            Node {
                                width: Val::Px(9.0),
                                height: Val::Px(38.0),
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
                                    width: Val::Px(8.0),
                                    height: Val::Px(8.0),
                                    border_radius: BorderRadius::all(Val::Px(4.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.28, 0.96, 0.92)),
                            ));
                            needle.spawn((
                                Node {
                                    width: Val::Px(3.0),
                                    height: Val::Px(24.0),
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
                        font_size: FontSize::Px(14.5),
                        ..default()
                    },
                    TextColor(cream_text),
                ));

                wind_box.spawn((
                    DesktopOnlyHud,
                    PointOfSailText,
                    Text::new("Anchored"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(aqua_accent),
                ));

                // Clickable / tappable Time-of-Day Sunset pill!
                let tod_bg = Color::srgba(0.16, 0.24, 0.34, 0.78);
                wind_box
                    .spawn((
                        UiAction::CycleTimeOfDay,
                        HoverColor {
                            normal: tod_bg,
                            hover: Color::srgba(0.24, 0.36, 0.48, 0.92),
                        },
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(tod_bg),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            TimeOfDayText,
                            Text::new("Tropical Day"),
                            TextFont {
                                font_size: FontSize::Px(11.0),
                                ..default()
                            },
                            TextColor(gold_accent),
                            Pickable::IGNORE,
                        ));
                    });

                // Clickable / tappable Sound Mute pill!
                let sfx_bg = Color::srgba(0.08, 0.18, 0.28, 0.72);
                wind_box
                    .spawn((
                        UiAction::ToggleMute,
                        HoverColor {
                            normal: sfx_bg,
                            hover: Color::srgba(0.16, 0.30, 0.42, 0.90),
                        },
                        Node {
                            width: Val::Percent(100.0),
                            padding: UiRect::axes(Val::Px(6.0), Val::Px(4.0)),
                            border_radius: BorderRadius::all(Val::Px(6.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(sfx_bg),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            AudioStatusText,
                            Text::new("Sound: ON"),
                            TextFont {
                                font_size: FontSize::Px(10.5),
                                ..default()
                            },
                            TextColor(muted_text),
                            Pickable::IGNORE,
                        ));
                    });
            });

            // 4. COMPACT/MOBILE BOTTOM-LEFT CHILL TOUCH CONTROLS (Sail/Anchor + Fire Cannons)
            root.spawn((
                CompactOnlyHud,
                Node {
                    position_type: PositionType::Absolute,
                    bottom: Val::Px(16.0),
                    left: Val::Px(12.0),
                    width: Val::Px(116.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(8.0),
                    ..default()
                },
                Visibility::Hidden,
            ))
            .with_children(|touch_col| {
                // Big 44px touch-friendly Sail / Anchor button
                touch_col
                    .spawn((
                        TouchSailBtn,
                        UiAction::ToggleSail,
                        Node {
                            width: Val::Percent(100.0),
                            min_height: Val::Px(44.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(12.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.08, 0.56, 0.62, 0.88)),
                        BorderColor::all(Color::srgba(0.42, 0.96, 0.94, 0.72)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            TouchSailBtnText,
                            Text::new("Set Sail"),
                            TextFont {
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(cream_text),
                            Pickable::IGNORE,
                        ));
                    });

                // Big 44px touch-friendly Fire Cannons button
                touch_col
                    .spawn((
                        TouchFireBtn,
                        UiAction::FireCannons,
                        Node {
                            width: Val::Percent(100.0),
                            min_height: Val::Px(44.0),
                            border: UiRect::all(Val::Px(1.5)),
                            border_radius: BorderRadius::all(Val::Px(12.0)),
                            align_items: AlignItems::Center,
                            justify_content: JustifyContent::Center,
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.76, 0.24, 0.18, 0.88)),
                        BorderColor::all(Color::srgba(1.0, 0.82, 0.34, 0.75)),
                    ))
                    .with_children(|b| {
                        b.spawn((
                            TouchFireBtnText,
                            Text::new("Fire Guns"),
                            TextFont {
                                font_size: FontSize::Px(14.0),
                                ..default()
                            },
                            TextColor(cream_text),
                            Pickable::IGNORE,
                        ));
                    });
            });

            // 5. BOTTOM-RIGHT CLICKABLE ARCHIPELAGO MINIMAP (compact 108px on portrait phones!)
            root.spawn((
                MinimapCardRoot,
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
                    DesktopOnlyHud,
                    Text::new("ARCHIPELAGO CHART"),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(muted_text),
                ));

                chart_wrap
                    .spawn((
                        MinimapCircle,
                        Node {
                            width: Val::Px(160.0),
                            height: Val::Px(160.0),
                            border: UiRect::all(Val::Px(2.0)),
                            border_radius: BorderRadius::all(Val::Px(80.0)),
                            overflow: Overflow::clip(),
                            ..default()
                        },
                        BackgroundColor(Color::srgba(0.02, 0.24, 0.42, 0.90)),
                        BorderColor::all(Color::srgba(0.45, 0.90, 0.96, 0.55)),
                    ))
                    .with_children(|map| {
                        map.spawn((
                            MinimapCrossV,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(79.5),
                                top: Val::Px(0.0),
                                width: Val::Px(1.0),
                                height: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.6, 0.9, 1.0, 0.12)),
                            Pickable::IGNORE,
                        ));
                        map.spawn((
                            MinimapCrossH,
                            Node {
                                position_type: PositionType::Absolute,
                                top: Val::Px(79.5),
                                left: Val::Px(0.0),
                                height: Val::Px(1.0),
                                width: Val::Percent(100.0),
                                ..default()
                            },
                            BackgroundColor(Color::srgba(0.6, 0.9, 1.0, 0.12)),
                            Pickable::IGNORE,
                        ));

                        for island in &archipelago.islands {
                            let dot_sz = (island.land_radius * 0.48).clamp(11.0, 16.0);
                            let (lx, ty) = world_to_minimap_px(island.position, 160.0, dot_sz);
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

                        for pid in 0..NUM_PIRATES {
                            map.spawn((
                                MinimapPirateDot { pirate_id: pid },
                                Node {
                                    position_type: PositionType::Absolute,
                                    left: Val::Px(0.0),
                                    top: Val::Px(0.0),
                                    width: Val::Px(7.0),
                                    height: Val::Px(7.0),
                                    border: UiRect::all(Val::Px(1.0)),
                                    border_radius: BorderRadius::all(Val::Px(2.0)),
                                    ..default()
                                },
                                BackgroundColor(Color::srgb(0.95, 0.14, 0.16)),
                                BorderColor::all(Color::srgb(0.10, 0.05, 0.05)),
                                Pickable::IGNORE,
                            ));
                        }

                        map.spawn((
                            MinimapBoatMarker,
                            Node {
                                position_type: PositionType::Absolute,
                                left: Val::Px(75.0),
                                top: Val::Px(75.0),
                                width: Val::Px(9.0),
                                height: Val::Px(9.0),
                                border: UiRect::all(Val::Px(1.5)),
                                border_radius: BorderRadius::all(Val::Px(4.5)),
                                ..default()
                            },
                            BackgroundColor(Color::srgb(0.24, 0.96, 0.92)),
                            BorderColor::all(Color::WHITE),
                            Pickable::IGNORE,
                        ));
                    });

                chart_wrap.spawn((
                    DesktopOnlyHud,
                    Text::new("Click island = Route  |  Red = Pirates"),
                    TextFont {
                        font_size: FontSize::Px(10.0),
                        ..default()
                    },
                    TextColor(muted_text),
                ));
            });

            // 6. DESKTOP-ONLY BOTTOM CONTROLS BAR (auto-hidden on mobile portrait for maximum chill!)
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

/// Adapts HUD sizing, spacing, and visibility cleanly whenever screen width/orientation changes!
#[allow(clippy::too_many_arguments)]
fn apply_responsive_hud_layout(
    layout: Res<ResponsiveLayout>,
    archipelago: Res<Archipelago>,
    mut last_state: Local<(bool, f32)>,
    mut voyage_card_q: Query<
        &mut Node,
        (
            With<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCardRoot>,
            Without<MinimapCircle>,
            Without<MinimapCrossV>,
            Without<MinimapCrossH>,
            Without<ToastPanel>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut wind_card_q: Query<
        &mut Node,
        (
            With<WindCardRoot>,
            Without<VoyageCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCardRoot>,
            Without<MinimapCircle>,
            Without<MinimapCrossV>,
            Without<MinimapCrossH>,
            Without<ToastPanel>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut dial_q: Query<
        &mut Node,
        (
            With<WindDialCircle>,
            Without<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<MinimapCardRoot>,
            Without<MinimapCircle>,
            Without<MinimapCrossV>,
            Without<MinimapCrossH>,
            Without<ToastPanel>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut minimap_card_q: Query<
        &mut Node,
        (
            With<MinimapCardRoot>,
            Without<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCircle>,
            Without<MinimapCrossV>,
            Without<MinimapCrossH>,
            Without<ToastPanel>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut minimap_circle_q: Query<
        &mut Node,
        (
            With<MinimapCircle>,
            Without<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCardRoot>,
            Without<MinimapCrossV>,
            Without<MinimapCrossH>,
            Without<ToastPanel>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut cross_v_q: Query<
        &mut Node,
        (
            With<MinimapCrossV>,
            Without<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCardRoot>,
            Without<MinimapCircle>,
            Without<MinimapCrossH>,
            Without<ToastPanel>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut cross_h_q: Query<
        &mut Node,
        (
            With<MinimapCrossH>,
            Without<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCardRoot>,
            Without<MinimapCircle>,
            Without<MinimapCrossV>,
            Without<ToastPanel>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut toast_node_q: Query<
        &mut Node,
        (
            With<ToastPanel>,
            Without<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCardRoot>,
            Without<MinimapCircle>,
            Without<MinimapCrossV>,
            Without<MinimapCrossH>,
            Without<MinimapIslandDot>,
        ),
    >,
    mut island_dots_q: Query<
        (&MinimapIslandDot, &mut Node),
        (
            Without<VoyageCardRoot>,
            Without<WindCardRoot>,
            Without<WindDialCircle>,
            Without<MinimapCardRoot>,
            Without<MinimapCircle>,
            Without<MinimapCrossV>,
            Without<MinimapCrossH>,
            Without<ToastPanel>,
        ),
    >,
    mut desktop_only_q: Query<&mut Node, (With<DesktopOnlyHud>, Without<CompactOnlyHud>, Without<VoyageCardRoot>, Without<WindCardRoot>, Without<WindDialCircle>, Without<MinimapCardRoot>, Without<MinimapCircle>, Without<MinimapCrossV>, Without<MinimapCrossH>, Without<ToastPanel>, Without<MinimapIslandDot>)>,
    mut compact_only_q: Query<&mut Visibility, (With<CompactOnlyHud>, Without<DesktopOnlyHud>)>,
) {
    let cur = (layout.is_compact, layout.minimap_size);
    if *last_state == cur && !layout.is_changed() {
        return;
    }
    *last_state = cur;

    let c = layout.is_compact;
    let ms = layout.minimap_size;

    if let Ok(mut n) = voyage_card_q.single_mut() {
        if c {
            n.top = Val::Px(10.0);
            n.left = Val::Px(10.0);
            n.width = Val::Px((layout.width - 142.0).clamp(185.0, 240.0));
            n.padding = UiRect::all(Val::Px(9.0));
            n.row_gap = Val::Px(4.0);
        } else {
            n.top = Val::Px(18.0);
            n.left = Val::Px(18.0);
            n.width = Val::Px(332.0);
            n.padding = UiRect::all(Val::Px(14.0));
            n.row_gap = Val::Px(5.5);
        }
    }

    if let Ok(mut n) = wind_card_q.single_mut() {
        if c {
            n.top = Val::Px(10.0);
            n.right = Val::Px(10.0);
            n.width = Val::Px(112.0);
            n.padding = UiRect::all(Val::Px(7.0));
            n.row_gap = Val::Px(3.0);
        } else {
            n.top = Val::Px(18.0);
            n.right = Val::Px(18.0);
            n.width = Val::Px(166.0);
            n.padding = UiRect::all(Val::Px(11.0));
            n.row_gap = Val::Px(4.0);
        }
    }

    if let Ok(mut n) = dial_q.single_mut() {
        let sz = if c { 46.0 } else { 78.0 };
        n.width = Val::Px(sz);
        n.height = Val::Px(sz);
        n.border_radius = BorderRadius::all(Val::Px(sz * 0.5));
    }

    if let Ok(mut n) = minimap_card_q.single_mut() {
        if c {
            n.bottom = Val::Px(14.0);
            n.right = Val::Px(10.0);
            n.padding = UiRect::all(Val::Px(6.0));
            n.border_radius = BorderRadius::all(Val::Px(ms * 0.5 + 8.0));
        } else {
            n.bottom = Val::Px(18.0);
            n.right = Val::Px(18.0);
            n.padding = UiRect::all(Val::Px(10.0));
            n.border_radius = BorderRadius::all(Val::Px(16.0));
        }
    }

    if let Ok(mut n) = minimap_circle_q.single_mut() {
        n.width = Val::Px(ms);
        n.height = Val::Px(ms);
        n.border_radius = BorderRadius::all(Val::Px(ms * 0.5));
    }
    if let Ok(mut n) = cross_v_q.single_mut() {
        n.left = Val::Px(ms * 0.5 - 0.5);
    }
    if let Ok(mut n) = cross_h_q.single_mut() {
        n.top = Val::Px(ms * 0.5 - 0.5);
    }

    for (dot, mut n) in &mut island_dots_q {
        let isl = &archipelago.islands[dot.island_id];
        let dot_sz = if c {
            (isl.land_radius * 0.50).clamp(11.0, 15.0)
        } else {
            (isl.land_radius * 0.48).clamp(11.0, 16.0)
        };
        let (lx, ty) = world_to_minimap_px(isl.position, ms, dot_sz);
        n.left = Val::Px(lx);
        n.top = Val::Px(ty);
        n.width = Val::Px(dot_sz);
        n.height = Val::Px(dot_sz);
        n.border_radius = BorderRadius::all(Val::Px(dot_sz * 0.5));
    }

    if let Ok(mut n) = toast_node_q.single_mut() {
        if c {
            n.top = Val::Px(144.0);
            n.left = Val::Percent(4.0);
            n.width = Val::Percent(92.0);
            n.margin = UiRect::ZERO;
        } else {
            n.top = Val::Px(20.0);
            n.left = Val::Percent(50.0);
            n.width = Val::Px(480.0);
            n.margin = UiRect {
                left: Val::Px(-240.0),
                ..default()
            };
        }
    }

    for mut n in &mut desktop_only_q {
        n.display = if c { Display::None } else { Display::Flex };
    }
    for mut vis in &mut compact_only_q {
        *vis = if c {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }
}

#[allow(clippy::too_many_arguments)]
fn update_hud_voyage_and_wind(
    wind: Res<Wind>,
    archipelago: Res<Archipelago>,
    voyage: Res<VoyageState>,
    economy: Res<PlayerEconomy>,
    layout: Res<ResponsiveLayout>,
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
            Without<PricesBtnText>,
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
            Without<PricesBtnText>,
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
            Without<PricesBtnText>,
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
            Without<PricesBtnText>,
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
            Without<PricesBtnText>,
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
            Without<PricesBtnText>,
        ),
    >,
    mut prices_txt_q: Query<
        &mut Text,
        (
            With<PricesBtnText>,
            Without<ShipTitleText>,
            Without<VoyageStatsText>,
            Without<VoyageQuestText>,
            Without<SailStateText>,
            Without<SpeedText>,
            Without<PointOfSailText>,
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
        if layout.is_compact {
            **txt = format!(
                "${}  |  {}/{}  |  {}/{}",
                economy.money,
                economy.cargo_used(),
                economy.cargo_capacity(),
                voyage.discovered_count,
                archipelago.islands.len(),
            );
        } else {
            **txt = format!(
                "Gold: ${}   |   Cargo: {} / {}   |   Islands: {} / {}",
                economy.money,
                economy.cargo_used(),
                economy.cargo_capacity(),
                voyage.discovered_count,
                archipelago.islands.len(),
            );
        }
    }

    if let Ok(mut txt) = quest_q.single_mut() {
        if let Some(dest_id) = voyage.destination_island {
            let target = &archipelago.islands[dest_id];
            let dist_m = boat_xz.distance(target.harbor_zone_center()).round() as i32;
            if layout.is_compact {
                **txt = format!("-> {} ({}m)", target.name, dist_m);
            } else {
                **txt = format!("Destination: {} ({}m)", target.name, dist_m);
            }
        } else {
            **txt = "Tap chart to set route".to_string();
        }
    }

    if let Ok(mut txt) = prices_txt_q.single_mut() {
        **txt = if layout.is_compact {
            "Prices".to_string()
        } else {
            "[M] Prices & Routes".to_string()
        };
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
        if boat.boost_timer > 0.0 && !layout.is_compact {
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

#[allow(clippy::too_many_arguments)]
fn update_hud_combat_and_audio(
    economy: Res<PlayerEconomy>,
    cannon_state: Res<PlayerCannonState>,
    audio: Res<AudioSettings>,
    tod: Res<TimeOfDay>,
    layout: Res<ResponsiveLayout>,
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
    mut hull_bar_q: Query<(&mut Node, &mut BackgroundColor), (With<HullBarFill>, Without<AutopilotBtn>)>,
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
        if layout.is_compact {
            **txt = match tod.label() {
                "Tropical Day" => "Day".to_string(),
                "Golden Sunset" => "Sunset".to_string(),
                "Moonlit Lagoon" => "Night".to_string(),
                _ => "Sunrise".to_string(),
            };
        } else {
            **txt = format!("{} [T]", tod.label());
        }
    }

    if let Ok(mut txt) = audio_txt_q.single_mut() {
        if layout.is_compact {
            **txt = if audio.muted {
                "Sound: OFF".to_string()
            } else {
                "Sound: ON".to_string()
            };
        } else {
            **txt = if audio.muted {
                "Audio: MUTED [V]".to_string()
            } else if audio.music_enabled {
                "Music: ON [N] | [V]".to_string()
            } else {
                "Music: OFF [N] | [V]".to_string()
            };
        }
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
            **txt = if layout.is_compact {
                "Auto: ON".to_string()
            } else {
                "AUTO-PILOT: ON".to_string()
            };
            col.0 = Color::srgb(0.02, 0.10, 0.08);
        } else if economy.has_quartermaster {
            **txt = if layout.is_compact {
                "Auto".to_string()
            } else {
                "[P] Auto-Pilot".to_string()
            };
            col.0 = Color::srgb(0.96, 0.98, 1.0);
        } else {
            **txt = if layout.is_compact {
                "Auto $350".to_string()
            } else {
                "Auto-Pilot ($350)".to_string()
            };
            col.0 = Color::srgb(0.64, 0.78, 0.86);
        }
    }
}

fn update_hud_touch_buttons(
    economy: Res<PlayerEconomy>,
    cannon_state: Res<PlayerCannonState>,
    boat_q: Query<&Boat>,
    mut touch_sail_q: Query<&mut BackgroundColor, (With<TouchSailBtn>, Without<TouchFireBtn>)>,
    mut touch_sail_txt_q: Query<&mut Text, (With<TouchSailBtnText>, Without<TouchFireBtnText>)>,
    mut touch_fire_q: Query<&mut BackgroundColor, (With<TouchFireBtn>, Without<TouchSailBtn>)>,
    mut touch_fire_txt_q: Query<&mut Text, (With<TouchFireBtnText>, Without<TouchSailBtnText>)>,
) {
    if let Ok(boat) = boat_q.single() {
        let sailing = boat.sail_level > 0.25;
        if let Ok(mut bg) = touch_sail_q.single_mut() {
            bg.0 = if sailing {
                Color::srgba(0.10, 0.56, 0.62, 0.88)
            } else {
                Color::srgba(0.12, 0.70, 0.52, 0.92)
            };
        }
        if let Ok(mut txt) = touch_sail_txt_q.single_mut() {
            **txt = if sailing {
                "Anchor".to_string()
            } else {
                "Set Sail".to_string()
            };
        }
    }

    let ready = cannon_state.cooldown <= 0.01;
    if let Ok(mut bg) = touch_fire_q.single_mut() {
        bg.0 = if ready {
            Color::srgba(0.78, 0.24, 0.18, 0.90)
        } else {
            Color::srgba(0.24, 0.16, 0.18, 0.72)
        };
    }
    if let Ok(mut txt) = touch_fire_txt_q.single_mut() {
        **txt = if ready {
            format!("Fire x{}", economy.cannon_volley_count())
        } else {
            format!("{:.1}s", cannon_state.cooldown)
        };
    }
}

#[allow(clippy::too_many_arguments)]
fn update_hud_minimap_and_toasts(
    time: Res<Time>,
    archipelago: Res<Archipelago>,
    voyage: Res<VoyageState>,
    layout: Res<ResponsiveLayout>,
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
        *vis = if voyage.show_controls && !layout.is_compact {
            Visibility::Visible
        } else {
            Visibility::Hidden
        };
    }

    let ms = layout.minimap_size;

    if let Ok(boat_tf) = boat_q.single() {
        let boat_xz = Vec2::new(boat_tf.translation.x, boat_tf.translation.z);
        if let Ok(mut node) = map_boat_q.single_mut() {
            let (lx, ty) = world_to_minimap_px(boat_xz, ms, 9.0);
            node.left = Val::Px(lx);
            node.top = Val::Px(ty);
        }
    }

    for (pdot, mut node, mut vis) in &mut map_pirates_q {
        if let Some((ptf, pirate)) = pirate_q.iter().find(|(_, p)| p.id == pdot.pirate_id) {
            if matches!(pirate.state, PirateState::Patrol | PirateState::Chase) {
                *vis = Visibility::Visible;
                let (lx, ty) =
                    world_to_minimap_px(Vec2::new(ptf.translation.x, ptf.translation.z), ms, 7.0);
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
