use bevy::picking::events::{PointerClick, PointerOut, PointerOver};
use bevy::prelude::*;

use crate::audio::{AudioSettings, SfxEvent};
use crate::boat::Boat;
use crate::pirates::FireCannonRequest;
use crate::trade::{
    ActiveModal, ArchipelagoMarkets, DockTab, GoodId, PlayerEconomy, PriceTag, ShipTier,
    TradeUiState, town_specialty_hint,
};
use crate::world::{Archipelago, ResponsiveLayout, TimeOfDay, VoyageState};

pub struct TradeUiPlugin;

impl Plugin for TradeUiPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, spawn_trade_ui_shells)
            .add_systems(Update, (update_dock_prompt, rebuild_modal_when_dirty))
            .add_observer(on_ui_action_click)
            .add_observer(on_hover_over)
            .add_observer(on_hover_out);
    }
}

#[derive(Component, Clone, Copy, Debug)]
pub enum UiAction {
    OpenDockNearby,
    OpenLedger,
    CloseModal,
    SwitchTab(DockTab),
    BuyGood {
        island_id: usize,
        good: GoodId,
        qty: u32,
    },
    SellGood {
        island_id: usize,
        good: GoodId,
        qty: u32,
    },
    BuyOrEquipShip(ShipTier),
    RepairHull,
    UpgradeCannons,
    HireQuartermaster,
    ToggleAutopilot,
    ToggleSail,
    FireCannons,
    CycleTimeOfDay,
    ToggleMute,
    SetDestination(usize),
}

#[derive(Component, Clone, Copy)]
pub struct HoverColor {
    pub normal: Color,
    pub hover: Color,
}

#[derive(Component)]
struct DockPromptRoot;

#[derive(Component)]
struct DockPromptLabel;

#[derive(Component)]
struct ModalHostRoot;

fn spawn_trade_ui_shells(mut commands: Commands) {
    // 1. Floating Dock Prompt Pill (responsive width/position updated in update_dock_prompt)
    commands
        .spawn((
            DockPromptRoot,
            Node {
                position_type: PositionType::Absolute,
                bottom: Val::Px(64.0),
                left: Val::Percent(50.0),
                width: Val::Px(470.0),
                margin: UiRect {
                    left: Val::Px(-235.0),
                    ..default()
                },
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::SpaceBetween,
                column_gap: Val::Px(10.0),
                padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                border: UiRect::all(Val::Px(1.8)),
                border_radius: BorderRadius::all(Val::Px(12.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.03, 0.16, 0.27, 0.90)),
            BorderColor::all(Color::srgba(0.28, 0.94, 0.90, 0.85)),
            Visibility::Hidden,
        ))
        .with_children(|pill| {
            pill.spawn((
                DockPromptLabel,
                Text::new("Harbor: Palm Haven"),
                TextFont {
                    font_size: FontSize::Px(13.5),
                    ..default()
                },
                TextColor(Color::srgb(0.96, 0.98, 1.0)),
            ));

            let btn_normal = Color::srgb(0.11, 0.68, 0.66);
            let btn_hover = Color::srgb(0.18, 0.84, 0.80);
            pill.spawn((
                UiAction::OpenDockNearby,
                HoverColor {
                    normal: btn_normal,
                    hover: btn_hover,
                },
                Node {
                    padding: UiRect::axes(Val::Px(14.0), Val::Px(9.0)),
                    border_radius: BorderRadius::all(Val::Px(9.0)),
                    ..default()
                },
                BackgroundColor(btn_normal),
            ))
            .with_children(|b| {
                b.spawn((
                    Text::new("Dock & Trade"),
                    TextFont {
                        font_size: FontSize::Px(13.5),
                        ..default()
                    },
                    TextColor(Color::srgb(0.02, 0.10, 0.14)),
                    Pickable::IGNORE,
                ));
            });
        });

    // 2. Full-screen Modal Backdrop Host
    commands.spawn((
        ModalHostRoot,
        Node {
            position_type: PositionType::Absolute,
            width: Val::Percent(100.0),
            height: Val::Percent(100.0),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.01, 0.06, 0.12, 0.60)),
        GlobalZIndex(20),
        Visibility::Hidden,
    ));
}

fn update_dock_prompt(
    archipelago: Res<Archipelago>,
    ui_state: Res<TradeUiState>,
    layout: Res<ResponsiveLayout>,
    mut root_q: Query<(&mut Visibility, &mut Node), With<DockPromptRoot>>,
    mut label_q: Query<&mut Text, With<DockPromptLabel>>,
) {
    let Ok((mut vis, mut node)) = root_q.single_mut() else {
        return;
    };
    if ui_state.is_modal_open() {
        *vis = Visibility::Hidden;
        return;
    }

    if layout.is_compact {
        node.width = Val::Percent(92.0);
        node.left = Val::Percent(4.0);
        node.margin = UiRect::ZERO;
        node.bottom = Val::Px(144.0);
    } else {
        node.width = Val::Px(470.0);
        node.left = Val::Percent(50.0);
        node.margin = UiRect {
            left: Val::Px(-235.0),
            ..default()
        };
        node.bottom = Val::Px(64.0);
    }

    if let Some(isl_id) = ui_state.nearby_island {
        *vis = Visibility::Visible;
        if let Ok(mut txt) = label_q.single_mut() {
            let isl = &archipelago.islands[isl_id];
            if layout.is_compact {
                **txt = format!("{} Harbor", isl.name);
            } else {
                **txt = format!(
                    "{} Harbor  |  {}",
                    isl.name,
                    town_specialty_hint(&archipelago, isl_id)
                );
            }
        }
    } else {
        *vis = Visibility::Hidden;
    }
}

fn spawn_action_btn(
    parent: &mut ChildSpawnerCommands,
    label: &str,
    action: UiAction,
    bg: Color,
    hover: Color,
    text_col: Color,
    pad_x: f32,
    pad_y: f32,
    font_px: f32,
) {
    parent
        .spawn((
            action,
            HoverColor { normal: bg, hover },
            Node {
                padding: UiRect::axes(Val::Px(pad_x), Val::Px(pad_y)),
                border_radius: BorderRadius::all(Val::Px(7.0)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                ..default()
            },
            BackgroundColor(bg),
        ))
        .with_children(|b| {
            b.spawn((
                Text::new(label),
                TextFont {
                    font_size: FontSize::Px(font_px),
                    ..default()
                },
                TextColor(text_col),
                Pickable::IGNORE,
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn rebuild_modal_when_dirty(
    mut commands: Commands,
    archipelago: Res<Archipelago>,
    markets: Res<ArchipelagoMarkets>,
    economy: Res<PlayerEconomy>,
    voyage: Res<VoyageState>,
    layout: Res<ResponsiveLayout>,
    mut ui_state: ResMut<TradeUiState>,
    mut last_compact: Local<bool>,
    mut host_q: Query<(Entity, &mut Visibility, Option<&Children>), With<ModalHostRoot>>,
) {
    let layout_flipped = *last_compact != layout.is_compact;
    if layout_flipped {
        *last_compact = layout.is_compact;
        if ui_state.is_modal_open() {
            ui_state.dirty = true;
        }
    }

    if !ui_state.dirty {
        return;
    }
    ui_state.dirty = false;

    let Ok((host_entity, mut host_vis, children)) = host_q.single_mut() else {
        return;
    };

    if let Some(children) = children {
        for child in children.iter() {
            commands.entity(child).despawn();
        }
    }

    match ui_state.modal {
        ActiveModal::None => {
            *host_vis = Visibility::Hidden;
        }
        ActiveModal::TownDock { island_id, tab } => {
            *host_vis = Visibility::Visible;
            commands.entity(host_entity).with_children(|host| {
                build_town_dock_card(
                    host,
                    island_id,
                    tab,
                    &archipelago,
                    &markets,
                    &economy,
                    &voyage,
                    &ui_state.status_line,
                    layout.is_compact,
                );
            });
        }
        ActiveModal::WorldLedger => {
            *host_vis = Visibility::Visible;
            commands.entity(host_entity).with_children(|host| {
                build_world_ledger_card(
                    host,
                    &archipelago,
                    &markets,
                    &economy,
                    &voyage,
                    &ui_state.status_line,
                    layout.is_compact,
                );
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn build_town_dock_card(
    host: &mut ChildSpawnerCommands,
    island_id: usize,
    tab: DockTab,
    archipelago: &Archipelago,
    markets: &ArchipelagoMarkets,
    economy: &PlayerEconomy,
    voyage: &VoyageState,
    status_line: &str,
    compact: bool,
) {
    let island = &archipelago.islands[island_id];
    let card_bg = Color::srgba(0.03, 0.13, 0.22, 0.96);
    let card_border = Color::srgba(0.38, 0.88, 0.96, 0.65);
    let gold = Color::srgb(1.0, 0.85, 0.34);
    let aqua = Color::srgb(0.42, 0.96, 0.94);
    let cream = Color::srgb(0.96, 0.98, 1.0);
    let muted = Color::srgb(0.72, 0.86, 0.94);

    host.spawn((
        Node {
            width: if compact {
                Val::Percent(96.0)
            } else {
                Val::Px(910.0)
            },
            max_width: Val::Percent(96.0),
            max_height: Val::Percent(92.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(if compact { 8.0 } else { 12.0 }),
            padding: UiRect::all(Val::Px(if compact { 12.0 } else { 20.0 })),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(14.0)),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(card_bg),
        BorderColor::all(card_border),
    ))
    .with_children(|card| {
        // HEADER ROW
        card.spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|left| {
                left.spawn((
                    Text::new(if compact {
                        island.name.to_string()
                    } else {
                        format!("{} - Harbor Port", island.name)
                    }),
                    TextFont {
                        font_size: FontSize::Px(if compact { 18.0 } else { 22.0 }),
                        ..default()
                    },
                    TextColor(gold),
                ));
                left.spawn((
                    Text::new(if compact {
                        format!(
                            "${}  |  Hold {}/{}  |  {}",
                            economy.money,
                            economy.cargo_used(),
                            economy.cargo_capacity(),
                            economy.current_ship.name()
                        )
                    } else {
                        format!(
                            "{}  |  {}",
                            island.subtitle,
                            town_specialty_hint(archipelago, island_id)
                        )
                    }),
                    TextFont {
                        font_size: FontSize::Px(if compact { 12.0 } else { 13.0 }),
                        ..default()
                    },
                    TextColor(if compact { aqua } else { muted }),
                ));
            });

            hdr.spawn(Node {
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::Center,
                column_gap: Val::Px(12.0),
                ..default()
            })
            .with_children(|right| {
                if !compact {
                    right.spawn((
                        Text::new(format!(
                            "Gold: ${}   |   Cargo: {} / {}   |   {}",
                            economy.money,
                            economy.cargo_used(),
                            economy.cargo_capacity(),
                            economy.current_ship.name()
                        )),
                        TextFont {
                            font_size: FontSize::Px(14.5),
                            ..default()
                        },
                        TextColor(aqua),
                    ));
                }

                spawn_action_btn(
                    right,
                    if compact { "Set Sail" } else { "Set Sail [F / Esc]" },
                    UiAction::CloseModal,
                    Color::srgb(0.84, 0.30, 0.24),
                    Color::srgb(0.96, 0.40, 0.34),
                    cream,
                    if compact { 12.0 } else { 12.0 },
                    if compact { 8.0 } else { 7.0 },
                    13.0,
                );
            });
        });

        // TAB BAR
        card.spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            column_gap: Val::Px(if compact { 6.0 } else { 10.0 }),
            ..default()
        })
        .with_children(|tabs| {
            let tab_specs = if compact {
                [
                    (DockTab::Market, "Market"),
                    (DockTab::Prices, "Routes"),
                    (DockTab::Shipyard, "Shipyard"),
                ]
            } else {
                [
                    (DockTab::Market, "Town Market"),
                    (DockTab::Prices, "All Town Prices & Waypoints"),
                    (DockTab::Shipyard, "Shipyard (Upgrades)"),
                ]
            };

            for (t, label) in tab_specs {
                let active = tab == t;
                let bg = if active {
                    Color::srgb(0.14, 0.66, 0.72)
                } else {
                    Color::srgba(0.08, 0.24, 0.36, 0.90)
                };
                let hover = if active {
                    Color::srgb(0.18, 0.76, 0.82)
                } else {
                    Color::srgba(0.12, 0.34, 0.48, 0.95)
                };
                spawn_action_btn(
                    tabs,
                    label,
                    UiAction::SwitchTab(t),
                    bg,
                    hover,
                    if active {
                        Color::srgb(0.02, 0.09, 0.12)
                    } else {
                        cream
                    },
                    if compact { 14.0 } else { 16.0 },
                    if compact { 8.0 } else { 8.0 },
                    if compact { 13.0 } else { 13.5 },
                );
            }
        });

        // TAB CONTENT BODY
        match tab {
            DockTab::Market => {
                if compact {
                    build_market_cards_compact(card, island_id, archipelago, markets, economy);
                } else {
                    build_market_table(card, island_id, archipelago, markets, economy);
                }
            }
            DockTab::Prices => {
                if compact {
                    build_price_cards_compact(card, Some(island_id), archipelago, markets, voyage);
                } else {
                    build_price_matrix(card, Some(island_id), archipelago, markets, voyage);
                }
            }
            DockTab::Shipyard => {
                build_shipyard_panel(card, economy, compact);
            }
        }

        // STATUS FOOTER
        let footer_msg = if status_line.is_empty() {
            if compact {
                "Buy green bargains, sell at gold ports!"
            } else {
                "Tip: Buy green BARGAIN goods here and sell them where prices are gold HIGH DEMAND!"
            }
        } else {
            status_line
        };
        card.spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(6.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                ..default()
            },
            BackgroundColor(Color::srgba(0.01, 0.08, 0.15, 0.85)),
        ))
        .with_children(|ft| {
            ft.spawn((
                Text::new(footer_msg),
                TextFont {
                    font_size: FontSize::Px(if compact { 12.0 } else { 13.0 }),
                    ..default()
                },
                TextColor(if status_line.is_empty() { muted } else { gold }),
            ));
        });
    });
}

fn build_world_ledger_card(
    host: &mut ChildSpawnerCommands,
    archipelago: &Archipelago,
    markets: &ArchipelagoMarkets,
    economy: &PlayerEconomy,
    voyage: &VoyageState,
    status_line: &str,
    compact: bool,
) {
    let gold = Color::srgb(1.0, 0.85, 0.34);
    let aqua = Color::srgb(0.42, 0.96, 0.94);
    let cream = Color::srgb(0.96, 0.98, 1.0);
    let muted = Color::srgb(0.72, 0.86, 0.94);

    host.spawn((
        Node {
            width: if compact {
                Val::Percent(96.0)
            } else {
                Val::Px(920.0)
            },
            max_width: Val::Percent(96.0),
            max_height: Val::Percent(92.0),
            flex_direction: FlexDirection::Column,
            row_gap: Val::Px(if compact { 8.0 } else { 12.0 }),
            padding: UiRect::all(Val::Px(if compact { 12.0 } else { 20.0 })),
            border: UiRect::all(Val::Px(2.0)),
            border_radius: BorderRadius::all(Val::Px(14.0)),
            overflow: Overflow::scroll_y(),
            ..default()
        },
        BackgroundColor(Color::srgba(0.03, 0.13, 0.22, 0.96)),
        BorderColor::all(Color::srgba(0.38, 0.88, 0.96, 0.65)),
    ))
    .with_children(|card| {
        card.spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn(Node {
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(2.0),
                ..default()
            })
            .with_children(|l| {
                l.spawn((
                    Text::new(if compact {
                        "TOWN PRICES & ROUTES"
                    } else {
                        "ARCHIPELAGO TRADE LEDGER & WAYPOINTS"
                    }),
                    TextFont {
                        font_size: FontSize::Px(if compact { 16.5 } else { 20.0 }),
                        ..default()
                    },
                    TextColor(gold),
                ));
                if !compact {
                    l.spawn((
                        Text::new(
                            "Compare prices across every town (Green = Cheap Buy, Gold = High Sell) & click Set Route to navigate!",
                        ),
                        TextFont {
                            font_size: FontSize::Px(12.5),
                            ..default()
                        },
                        TextColor(muted),
                    ));
                }
            });

            spawn_action_btn(
                hdr,
                if compact { "Close" } else { "Close [M / Esc]" },
                UiAction::CloseModal,
                Color::srgb(0.84, 0.30, 0.24),
                Color::srgb(0.96, 0.40, 0.34),
                cream,
                12.0,
                7.0,
                13.0,
            );
        });

        let mut hold_parts: Vec<String> = Vec::new();
        for g in GoodId::ALL {
            let qty = economy.cargo[g.index()];
            if qty > 0 {
                hold_parts.push(format!(
                    "{} x{}",
                    if compact { g.short_name() } else { g.name() },
                    qty
                ));
            }
        }
        let hold_summary = if hold_parts.is_empty() {
            if compact {
                format!("Hold empty (0/{}) | ${}", economy.cargo_capacity(), economy.money)
            } else {
                "Cargo Hold Empty - Dock at any town [F] to buy bargain tropical goods!".to_string()
            }
        } else {
            format!("Hold: {}", hold_parts.join(", "))
        };

        card.spawn((
            Node {
                width: Val::Percent(100.0),
                padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                border_radius: BorderRadius::all(Val::Px(8.0)),
                justify_content: JustifyContent::SpaceBetween,
                flex_direction: FlexDirection::Row,
                ..default()
            },
            BackgroundColor(Color::srgba(0.02, 0.19, 0.31, 0.90)),
        ))
        .with_children(|bar| {
            bar.spawn((
                Text::new(hold_summary),
                TextFont {
                    font_size: FontSize::Px(if compact { 12.0 } else { 13.0 }),
                    ..default()
                },
                TextColor(aqua),
            ));
            if !compact {
                bar.spawn((
                    Text::new(format!(
                        "Gold: ${}   |   Hold: {} / {}",
                        economy.money,
                        economy.cargo_used(),
                        economy.cargo_capacity()
                    )),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(gold),
                ));
            }
        });

        if compact {
            build_price_cards_compact(card, None, archipelago, markets, voyage);
        } else {
            build_price_matrix(card, None, archipelago, markets, voyage);
        }

        if !status_line.is_empty() {
            card.spawn((
                Text::new(status_line),
                TextFont {
                    font_size: FontSize::Px(12.5),
                    ..default()
                },
                TextColor(gold),
            ));
        }
    });
}

/// Mobile-friendly stacked card layout for Town Market (zero clipping on 375px portrait phones!)
fn build_market_cards_compact(
    card: &mut ChildSpawnerCommands,
    island_id: usize,
    archipelago: &Archipelago,
    markets: &ArchipelagoMarkets,
    economy: &PlayerEconomy,
) {
    let cream = Color::srgb(0.96, 0.98, 1.0);
    let muted = Color::srgb(0.68, 0.82, 0.90);
    let green = Color::srgb(0.32, 0.94, 0.56);
    let gold = Color::srgb(1.0, 0.84, 0.30);

    card.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(6.0),
        ..default()
    })
    .with_children(|list| {
        for (row_i, good) in GoodId::ALL.iter().copied().enumerate() {
            let price = markets.price(island_id, good);
            let tag = markets.tag(island_id, good);
            let owned = economy.cargo[good.index()];
            let avg = economy.avg_cost[good.index()].round() as u32;
            let (best_id, best_p) = markets.best_sell_island(good);
            let best_name = archipelago.islands[best_id].name;

            let (tag_str, tag_col) = match tag {
                PriceTag::Bargain => ("BARGAIN", green),
                PriceTag::HighDemand => ("HOT!", gold),
                PriceTag::Fair => ("", cream),
            };

            let row_bg = if row_i % 2 == 0 {
                Color::srgba(0.05, 0.18, 0.29, 0.86)
            } else {
                Color::srgba(0.04, 0.15, 0.25, 0.86)
            };

            list.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(6.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(9.0)),
                    ..default()
                },
                BackgroundColor(row_bg),
            ))
            .with_children(|item| {
                // Top line: Good name + price + owned count
                item.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|top| {
                    top.spawn((
                        Text::new(format!("{}  ${} {}", good.name(), price, tag_str)),
                        TextFont {
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(tag_col),
                    ));
                    let own_txt = if owned > 0 {
                        let delta = price as i32 - avg as i32;
                        let sign = if delta >= 0 { "+" } else { "" };
                        format!("Own: {} ({}${})", owned, sign, delta)
                    } else {
                        format!("Top: {} ${}", best_name, best_p)
                    };
                    top.spawn((
                        Text::new(own_txt),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(if owned > 0 && price >= avg { green } else { muted }),
                    ));
                });

                // Bottom line: Touch-sized Buy & Sell buttons
                let can_buy = economy.money >= price && economy.cargo_free() > 0;
                let buy_bg = if can_buy {
                    Color::srgb(0.11, 0.56, 0.44)
                } else {
                    Color::srgba(0.16, 0.24, 0.30, 0.55)
                };
                let buy_h = if can_buy {
                    Color::srgb(0.16, 0.72, 0.56)
                } else {
                    buy_bg
                };
                let can_sell = owned > 0;
                let sell_bg = if can_sell {
                    Color::srgb(0.76, 0.54, 0.12)
                } else {
                    Color::srgba(0.16, 0.24, 0.30, 0.55)
                };
                let sell_h = if can_sell {
                    Color::srgb(0.92, 0.68, 0.18)
                } else {
                    sell_bg
                };

                item.spawn(Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|btns| {
                    btns.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|b| {
                        let tc = if can_buy { cream } else { muted };
                        spawn_action_btn(b, "+1", UiAction::BuyGood { island_id, good, qty: 1 }, buy_bg, buy_h, tc, 12.0, 6.0, 12.5);
                        spawn_action_btn(b, "+5", UiAction::BuyGood { island_id, good, qty: 5 }, buy_bg, buy_h, tc, 12.0, 6.0, 12.5);
                        spawn_action_btn(b, "Max", UiAction::BuyGood { island_id, good, qty: 999 }, buy_bg, buy_h, tc, 12.0, 6.0, 12.5);
                    });

                    btns.spawn(Node {
                        flex_direction: FlexDirection::Row,
                        column_gap: Val::Px(6.0),
                        ..default()
                    })
                    .with_children(|s| {
                        let tc = if can_sell { cream } else { muted };
                        spawn_action_btn(s, "-1", UiAction::SellGood { island_id, good, qty: 1 }, sell_bg, sell_h, tc, 12.0, 6.0, 12.5);
                        spawn_action_btn(s, "All", UiAction::SellGood { island_id, good, qty: 999 }, sell_bg, sell_h, tc, 14.0, 6.0, 12.5);
                    });
                });
            });
        }
    });
}

/// Mobile-friendly Town Price Cards: shows each town's best bargains & top sells + big Set Route button!
fn build_price_cards_compact(
    card: &mut ChildSpawnerCommands,
    current_island: Option<usize>,
    archipelago: &Archipelago,
    markets: &ArchipelagoMarkets,
    voyage: &VoyageState,
) {
    let cream = Color::srgb(0.96, 0.98, 1.0);
    let green = Color::srgb(0.32, 0.94, 0.56);
    let gold = Color::srgb(1.0, 0.84, 0.30);

    card.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(6.0),
        ..default()
    })
    .with_children(|list| {
        for island in &archipelago.islands {
            let is_here = current_island == Some(island.id);
            let is_dest = voyage.destination_island == Some(island.id);

            let mut cheap: Vec<String> = Vec::new();
            let mut hot: Vec<String> = Vec::new();
            for g in GoodId::ALL {
                let p = markets.price(island.id, g);
                match markets.tag(island.id, g) {
                    PriceTag::Bargain => cheap.push(format!("{} ${}", g.short_name(), p)),
                    PriceTag::HighDemand => hot.push(format!("{} ${}", g.short_name(), p)),
                    PriceTag::Fair => {}
                }
            }

            let row_bg = if is_here {
                Color::srgba(0.08, 0.30, 0.38, 0.92)
            } else if is_dest {
                Color::srgba(0.24, 0.22, 0.08, 0.90)
            } else {
                Color::srgba(0.05, 0.17, 0.28, 0.86)
            };

            list.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    justify_content: JustifyContent::SpaceBetween,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(8.0)),
                    border_radius: BorderRadius::all(Val::Px(9.0)),
                    ..default()
                },
                BackgroundColor(row_bg),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|info| {
                    let lbl = if is_here {
                        format!("{} (Here)", island.name)
                    } else {
                        island.name.to_string()
                    };
                    info.spawn((
                        Text::new(lbl),
                        TextFont {
                            font_size: FontSize::Px(14.0),
                            ..default()
                        },
                        TextColor(if is_dest { gold } else { cream }),
                    ));
                    if !cheap.is_empty() {
                        info.spawn((
                            Text::new(format!("Buy: {}", cheap.join(", "))),
                            TextFont {
                                font_size: FontSize::Px(11.5),
                                ..default()
                            },
                            TextColor(green),
                        ));
                    }
                    if !hot.is_empty() {
                        info.spawn((
                            Text::new(format!("Sell: {}", hot.join(", "))),
                            TextFont {
                                font_size: FontSize::Px(11.5),
                                ..default()
                            },
                            TextColor(gold),
                        ));
                    }
                });

                if is_dest {
                    spawn_action_btn(
                        row,
                        "ACTIVE",
                        UiAction::SetDestination(island.id),
                        Color::srgb(0.95, 0.76, 0.18),
                        Color::srgb(1.0, 0.84, 0.28),
                        Color::srgb(0.08, 0.06, 0.02),
                        12.0,
                        8.0,
                        12.0,
                    );
                } else {
                    spawn_action_btn(
                        row,
                        "Go Here",
                        UiAction::SetDestination(island.id),
                        Color::srgb(0.11, 0.52, 0.68),
                        Color::srgb(0.16, 0.68, 0.86),
                        cream,
                        12.0,
                        8.0,
                        12.0,
                    );
                }
            });
        }
    });
}

fn build_market_table(
    card: &mut ChildSpawnerCommands,
    island_id: usize,
    archipelago: &Archipelago,
    markets: &ArchipelagoMarkets,
    economy: &PlayerEconomy,
) {
    let cream = Color::srgb(0.96, 0.98, 1.0);
    let muted = Color::srgb(0.68, 0.82, 0.90);
    let green = Color::srgb(0.32, 0.94, 0.56);
    let gold = Color::srgb(1.0, 0.84, 0.30);

    card.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        ..default()
    })
    .with_children(|list| {
        list.spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
            ..default()
        })
        .with_children(|hdr| {
            for (text, width) in [
                ("TROPICAL GOOD", 230.0),
                ("LOCAL PRICE", 145.0),
                ("YOUR HOLD", 155.0),
                ("BUY", 185.0),
                ("SELL", 130.0),
            ] {
                hdr.spawn((
                    Node {
                        width: Val::Px(width),
                        ..default()
                    },
                    Text::new(text),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(muted),
                ));
            }
        });

        for (row_i, good) in GoodId::ALL.iter().copied().enumerate() {
            let price = markets.price(island_id, good);
            let tag = markets.tag(island_id, good);
            let owned = economy.cargo[good.index()];
            let avg = economy.avg_cost[good.index()].round() as u32;
            let (best_sell_id, best_sell_p) = markets.best_sell_island(good);
            let best_sell_name = archipelago.islands[best_sell_id].name;

            let (tag_str, tag_col) = match tag {
                PriceTag::Bargain => ("BARGAIN", green),
                PriceTag::HighDemand => ("HOT SALE!", gold),
                PriceTag::Fair => ("FAIR", muted),
            };

            let row_bg = if row_i % 2 == 0 {
                Color::srgba(0.05, 0.18, 0.29, 0.82)
            } else {
                Color::srgba(0.04, 0.15, 0.25, 0.82)
            };

            list.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(row_bg),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    width: Val::Px(230.0),
                    flex_direction: FlexDirection::Column,
                    ..default()
                })
                .with_children(|c| {
                    c.spawn((
                        Text::new(good.name()),
                        TextFont {
                            font_size: FontSize::Px(14.5),
                            ..default()
                        },
                        TextColor(cream),
                    ));
                    c.spawn((
                        Text::new(format!("Top buyer: {} (${})", best_sell_name, best_sell_p)),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(muted),
                    ));
                });

                row.spawn(Node {
                    width: Val::Px(145.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(8.0),
                    ..default()
                })
                .with_children(|c| {
                    c.spawn((
                        Text::new(format!("${}", price)),
                        TextFont {
                            font_size: FontSize::Px(15.5),
                            ..default()
                        },
                        TextColor(tag_col),
                    ));
                    c.spawn((
                        Text::new(tag_str),
                        TextFont {
                            font_size: FontSize::Px(11.0),
                            ..default()
                        },
                        TextColor(tag_col),
                    ));
                });

                let hold_txt = if owned > 0 {
                    let delta = price as i32 - avg as i32;
                    let sign = if delta >= 0 { "+" } else { "" };
                    format!("{}  (@${}, {}${})", owned, avg, sign, delta)
                } else {
                    "0".to_string()
                };
                let hold_col = if owned == 0 {
                    muted
                } else if price >= avg {
                    green
                } else {
                    Color::srgb(1.0, 0.58, 0.42)
                };
                row.spawn((
                    Node {
                        width: Val::Px(155.0),
                        ..default()
                    },
                    Text::new(hold_txt),
                    TextFont {
                        font_size: FontSize::Px(12.5),
                        ..default()
                    },
                    TextColor(hold_col),
                ));

                let can_buy = economy.money >= price && economy.cargo_free() > 0;
                let buy_bg = if can_buy {
                    Color::srgb(0.11, 0.56, 0.44)
                } else {
                    Color::srgba(0.16, 0.24, 0.30, 0.6)
                };
                let buy_hover = if can_buy {
                    Color::srgb(0.16, 0.72, 0.56)
                } else {
                    buy_bg
                };
                let buy_txt = if can_buy { cream } else { muted };

                row.spawn(Node {
                    width: Val::Px(185.0),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|btns| {
                    spawn_action_btn(btns, "+1", UiAction::BuyGood { island_id, good, qty: 1 }, buy_bg, buy_hover, buy_txt, 10.0, 5.0, 12.5);
                    spawn_action_btn(btns, "+5", UiAction::BuyGood { island_id, good, qty: 5 }, buy_bg, buy_hover, buy_txt, 10.0, 5.0, 12.5);
                    spawn_action_btn(btns, "Max", UiAction::BuyGood { island_id, good, qty: 999 }, buy_bg, buy_hover, buy_txt, 10.0, 5.0, 12.5);
                });

                let can_sell = owned > 0;
                let sell_bg = if can_sell {
                    Color::srgb(0.76, 0.54, 0.12)
                } else {
                    Color::srgba(0.16, 0.24, 0.30, 0.6)
                };
                let sell_hover = if can_sell {
                    Color::srgb(0.92, 0.68, 0.18)
                } else {
                    sell_bg
                };
                let sell_txt = if can_sell { cream } else { muted };

                row.spawn(Node {
                    width: Val::Px(130.0),
                    flex_direction: FlexDirection::Row,
                    column_gap: Val::Px(6.0),
                    ..default()
                })
                .with_children(|btns| {
                    spawn_action_btn(btns, "-1", UiAction::SellGood { island_id, good, qty: 1 }, sell_bg, sell_hover, sell_txt, 11.0, 5.0, 12.5);
                    spawn_action_btn(btns, "All", UiAction::SellGood { island_id, good, qty: 999 }, sell_bg, sell_hover, sell_txt, 12.0, 5.0, 12.5);
                });
            });
        }
    });
}

fn build_price_matrix(
    card: &mut ChildSpawnerCommands,
    current_island: Option<usize>,
    archipelago: &Archipelago,
    markets: &ArchipelagoMarkets,
    voyage: &VoyageState,
) {
    let cream = Color::srgb(0.96, 0.98, 1.0);
    let muted = Color::srgb(0.68, 0.82, 0.90);
    let green = Color::srgb(0.32, 0.94, 0.56);
    let gold = Color::srgb(1.0, 0.84, 0.30);

    card.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(5.0),
        ..default()
    })
    .with_children(|tbl| {
        tbl.spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: FlexDirection::Row,
            align_items: AlignItems::Center,
            padding: UiRect::axes(Val::Px(10.0), Val::Px(4.0)),
            ..default()
        })
        .with_children(|hdr| {
            hdr.spawn((
                Node {
                    width: Val::Px(148.0),
                    ..default()
                },
                Text::new("ISLAND TOWN"),
                TextFont {
                    font_size: FontSize::Px(11.5),
                    ..default()
                },
                TextColor(muted),
            ));
            for g in GoodId::ALL {
                hdr.spawn((
                    Node {
                        width: Val::Px(74.0),
                        ..default()
                    },
                    Text::new(g.short_name()),
                    TextFont {
                        font_size: FontSize::Px(11.5),
                        ..default()
                    },
                    TextColor(muted),
                ));
            }
            hdr.spawn((
                Node {
                    width: Val::Px(115.0),
                    ..default()
                },
                Text::new("NAVIGATION"),
                TextFont {
                    font_size: FontSize::Px(11.5),
                    ..default()
                },
                TextColor(muted),
            ));
        });

        for island in &archipelago.islands {
            let is_here = current_island == Some(island.id);
            let is_dest = voyage.destination_island == Some(island.id);

            let row_bg = if is_here {
                Color::srgba(0.08, 0.30, 0.38, 0.92)
            } else if is_dest {
                Color::srgba(0.24, 0.22, 0.08, 0.88)
            } else if island.id % 2 == 0 {
                Color::srgba(0.05, 0.17, 0.28, 0.82)
            } else {
                Color::srgba(0.04, 0.14, 0.24, 0.82)
            };

            tbl.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    padding: UiRect::axes(Val::Px(10.0), Val::Px(7.0)),
                    border_radius: BorderRadius::all(Val::Px(8.0)),
                    ..default()
                },
                BackgroundColor(row_bg),
            ))
            .with_children(|row| {
                let name_lbl = if is_here {
                    format!("{} (Here)", island.name)
                } else {
                    island.name.to_string()
                };
                row.spawn((
                    Node {
                        width: Val::Px(148.0),
                        ..default()
                    },
                    Text::new(name_lbl),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(if is_dest { gold } else { cream }),
                ));

                for g in GoodId::ALL {
                    let p = markets.price(island.id, g);
                    let col = match markets.tag(island.id, g) {
                        PriceTag::Bargain => green,
                        PriceTag::HighDemand => gold,
                        PriceTag::Fair => Color::srgb(0.82, 0.90, 0.95),
                    };
                    row.spawn((
                        Node {
                            width: Val::Px(74.0),
                            ..default()
                        },
                        Text::new(format!("${}", p)),
                        TextFont {
                            font_size: FontSize::Px(13.5),
                            ..default()
                        },
                        TextColor(col),
                    ));
                }

                row.spawn(Node {
                    width: Val::Px(115.0),
                    ..default()
                })
                .with_children(|nav| {
                    if is_dest {
                        spawn_action_btn(
                            nav,
                            "ACTIVE ROUTE",
                            UiAction::SetDestination(island.id),
                            Color::srgb(0.95, 0.76, 0.18),
                            Color::srgb(1.0, 0.84, 0.28),
                            Color::srgb(0.08, 0.06, 0.02),
                            10.0,
                            5.0,
                            11.5,
                        );
                    } else {
                        spawn_action_btn(
                            nav,
                            "Set Route",
                            UiAction::SetDestination(island.id),
                            Color::srgb(0.11, 0.52, 0.68),
                            Color::srgb(0.16, 0.68, 0.86),
                            cream,
                            12.0,
                            5.0,
                            12.0,
                        );
                    }
                });
            });
        }
    });
}

fn build_shipyard_panel(card: &mut ChildSpawnerCommands, economy: &PlayerEconomy, compact: bool) {
    let cream = Color::srgb(0.96, 0.98, 1.0);
    let muted = Color::srgb(0.72, 0.86, 0.94);
    let gold = Color::srgb(1.0, 0.85, 0.34);
    let aqua = Color::srgb(0.42, 0.96, 0.94);
    let green = Color::srgb(0.32, 0.94, 0.56);

    card.spawn(Node {
        width: Val::Percent(100.0),
        flex_direction: FlexDirection::Column,
        row_gap: Val::Px(if compact { 7.0 } else { 8.0 }),
        ..default()
    })
    .with_children(|list| {
        // TOP UTILITY STRIP: HULL REPAIR + CANNONS + QUARTERMASTER
        list.spawn(Node {
            width: Val::Percent(100.0),
            flex_direction: if compact {
                FlexDirection::Column
            } else {
                FlexDirection::Row
            },
            row_gap: Val::Px(6.0),
            column_gap: Val::Px(8.0),
            ..default()
        })
        .with_children(|top_row| {
            // Hull Repair
            let repair_cost = economy.repair_cost();
            let needs_repair = repair_cost > 0;
            let can_repair = needs_repair && economy.money >= repair_cost;
            top_row
                .spawn((
                    Node {
                        width: if compact {
                            Val::Percent(100.0)
                        } else {
                            Val::Percent(32.5)
                        },
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::all(Val::Px(9.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.20, 0.30, 0.90)),
                    BorderColor::all(if needs_repair {
                        Color::srgb(1.0, 0.62, 0.28)
                    } else {
                        green
                    }),
                ))
                .with_children(|rc| {
                    rc.spawn((
                        Text::new(if needs_repair {
                            format!(
                                "Hull {:.0}/{:.0} HP - Repair (${})",
                                economy.hull_hp,
                                economy.max_hull_hp(),
                                repair_cost
                            )
                        } else {
                            format!(
                                "Hull {:.0}/{:.0} HP - Ship-shape!",
                                economy.hull_hp,
                                economy.max_hull_hp()
                            )
                        }),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(if needs_repair { gold } else { cream }),
                    ));
                    let (lbl, bg, hover, tc) = if !needs_repair {
                        ("Full", Color::srgba(0.16, 0.24, 0.30, 0.7), Color::srgba(0.16, 0.24, 0.30, 0.7), muted)
                    } else if can_repair {
                        ("Repair", Color::srgb(0.14, 0.66, 0.42), Color::srgb(0.20, 0.82, 0.54), cream)
                    } else {
                        ("Gold", Color::srgba(0.18, 0.24, 0.30, 0.7), Color::srgba(0.18, 0.24, 0.30, 0.7), muted)
                    };
                    spawn_action_btn(rc, lbl, UiAction::RepairHull, bg, hover, tc, 12.0, 6.0, 12.0);
                });

            // Cannons
            let next_cannon = economy.next_cannon_info();
            let can_upg_cannon = next_cannon.is_some_and(|(_, c)| economy.money >= c);
            top_row
                .spawn((
                    Node {
                        width: if compact {
                            Val::Percent(100.0)
                        } else {
                            Val::Percent(34.5)
                        },
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::all(Val::Px(9.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.06, 0.16, 0.28, 0.90)),
                    BorderColor::all(Color::srgba(1.0, 0.52, 0.34, 0.75)),
                ))
                .with_children(|cc| {
                    let txt = match next_cannon {
                        Some((_, cost)) => format!(
                            "Cannons Lvl {} -> x{} (${})",
                            economy.cannon_level,
                            economy.cannon_level + 1,
                            cost
                        ),
                        None => "Cannons Lvl 4 (Max 4-gun!)".to_string(),
                    };
                    cc.spawn((
                        Text::new(txt),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(cream),
                    ));
                    let (lbl, bg, hover, tc) = match next_cannon {
                        None => ("MAX", Color::srgb(0.95, 0.78, 0.22), Color::srgb(0.95, 0.78, 0.22), Color::srgb(0.06, 0.05, 0.02)),
                        Some(_) if can_upg_cannon => ("Upgrade", Color::srgb(0.84, 0.36, 0.20), Color::srgb(0.96, 0.46, 0.26), cream),
                        Some(_) => ("Gold", Color::srgba(0.18, 0.24, 0.30, 0.7), Color::srgba(0.18, 0.24, 0.30, 0.7), muted),
                    };
                    spawn_action_btn(cc, lbl, UiAction::UpgradeCannons, bg, hover, tc, 12.0, 6.0, 12.0);
                });

            // Quartermaster Auto-Pilot
            let has_qm = economy.has_quartermaster;
            let can_hire_qm = !has_qm && economy.money >= PlayerEconomy::QUARTERMASTER_COST;
            top_row
                .spawn((
                    Node {
                        width: if compact {
                            Val::Percent(100.0)
                        } else {
                            Val::Percent(33.0)
                        },
                        flex_direction: FlexDirection::Row,
                        align_items: AlignItems::Center,
                        justify_content: JustifyContent::SpaceBetween,
                        padding: UiRect::all(Val::Px(9.0)),
                        border: UiRect::all(Val::Px(1.5)),
                        border_radius: BorderRadius::all(Val::Px(10.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.04, 0.19, 0.28, 0.90)),
                    BorderColor::all(if has_qm { aqua } else { gold }),
                ))
                .with_children(|qm| {
                    qm.spawn((
                        Text::new(if has_qm {
                            "Quartermaster - Auto-Pilot Ready!".to_string()
                        } else {
                            format!("Quartermaster Auto-Pilot (${})", PlayerEconomy::QUARTERMASTER_COST)
                        }),
                        TextFont {
                            font_size: FontSize::Px(12.0),
                            ..default()
                        },
                        TextColor(if has_qm { aqua } else { cream }),
                    ));
                    let (lbl, bg, hover, tc) = if has_qm {
                        ("ABOARD", Color::srgb(0.14, 0.72, 0.68), Color::srgb(0.14, 0.72, 0.68), Color::srgb(0.02, 0.08, 0.10))
                    } else if can_hire_qm {
                        ("Hire", Color::srgb(0.14, 0.64, 0.78), Color::srgb(0.20, 0.78, 0.92), cream)
                    } else {
                        ("Gold", Color::srgba(0.18, 0.24, 0.30, 0.7), Color::srgba(0.18, 0.24, 0.30, 0.7), muted)
                    };
                    spawn_action_btn(qm, lbl, UiAction::HireQuartermaster, bg, hover, tc, 12.0, 6.0, 12.0);
                });
        });

        for tier in ShipTier::ALL {
            let owned = economy.owned_ships[tier.index()];
            let active = economy.current_ship == tier;
            let cost = tier.price();
            let can_afford = economy.money >= cost;

            let border_col = if active {
                gold
            } else if owned {
                aqua
            } else {
                Color::srgba(0.35, 0.72, 0.84, 0.45)
            };

            list.spawn((
                Node {
                    width: Val::Percent(100.0),
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::SpaceBetween,
                    column_gap: Val::Px(8.0),
                    padding: UiRect::axes(Val::Px(if compact { 10.0 } else { 14.0 }), Val::Px(9.0)),
                    border: UiRect::all(Val::Px(1.8)),
                    border_radius: BorderRadius::all(Val::Px(11.0)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.05, 0.18, 0.29, 0.88)),
                BorderColor::all(border_col),
            ))
            .with_children(|row| {
                row.spawn(Node {
                    flex_direction: FlexDirection::Column,
                    row_gap: Val::Px(2.0),
                    flex_shrink: 1.0,
                    ..default()
                })
                .with_children(|info| {
                    info.spawn((
                        Text::new(if !owned && compact {
                            format!("{} (${})", tier.name(), cost)
                        } else {
                            tier.name().to_string()
                        }),
                        TextFont {
                            font_size: FontSize::Px(if compact { 14.5 } else { 16.5 }),
                            ..default()
                        },
                        TextColor(if active { gold } else { cream }),
                    ));
                    if !compact {
                        info.spawn((
                            Text::new(tier.description()),
                            TextFont {
                                font_size: FontSize::Px(12.0),
                                ..default()
                            },
                            TextColor(muted),
                        ));
                    }
                    info.spawn((
                        Text::new(format!(
                            "Hold: {}  |  Hull: {:.0}  |  Spd: {:.0}%",
                            tier.cargo_capacity(),
                            tier.max_hull_hp(),
                            tier.speed_multiplier() * 100.0
                        )),
                        TextFont {
                            font_size: FontSize::Px(if compact { 11.5 } else { 12.5 }),
                            ..default()
                        },
                        TextColor(aqua),
                    ));
                });

                row.spawn(Node {
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::Center,
                    column_gap: Val::Px(10.0),
                    ..default()
                })
                .with_children(|right| {
                    if !owned && !compact {
                        right.spawn((
                            Text::new(format!("${}", cost)),
                            TextFont {
                                font_size: FontSize::Px(16.5),
                                ..default()
                            },
                            TextColor(if can_afford { gold } else { muted }),
                        ));
                    }

                    let (btn_label, bg, hover, txt_c) = if active {
                        ("ACTIVE", Color::srgb(0.95, 0.78, 0.22), Color::srgb(0.95, 0.78, 0.22), Color::srgb(0.06, 0.05, 0.02))
                    } else if owned {
                        ("Equip", Color::srgb(0.12, 0.62, 0.68), Color::srgb(0.18, 0.78, 0.84), cream)
                    } else if can_afford {
                        ("Buy", Color::srgb(0.14, 0.66, 0.42), Color::srgb(0.20, 0.82, 0.54), cream)
                    } else {
                        ("Gold", Color::srgba(0.18, 0.24, 0.30, 0.75), Color::srgba(0.18, 0.24, 0.30, 0.75), muted)
                    };

                    spawn_action_btn(
                        right,
                        btn_label,
                        UiAction::BuyOrEquipShip(tier),
                        bg,
                        hover,
                        txt_c,
                        if compact { 14.0 } else { 16.0 },
                        8.0,
                        12.5,
                    );
                });
            });
        }
    });
}

#[allow(clippy::too_many_arguments)]
fn on_ui_action_click(
    mut click: On<PointerClick>,
    action_q: Query<&UiAction>,
    archipelago: Res<Archipelago>,
    mut markets: ResMut<ArchipelagoMarkets>,
    mut economy: ResMut<PlayerEconomy>,
    mut voyage: ResMut<VoyageState>,
    mut tod: ResMut<TimeOfDay>,
    mut audio: ResMut<AudioSettings>,
    mut ui_state: ResMut<TradeUiState>,
    mut sfx: MessageWriter<SfxEvent>,
    mut fire_req: MessageWriter<FireCannonRequest>,
    mut boat_q: Query<&mut Boat>,
) {
    let Ok(&action) = action_q.get(click.entity) else {
        return;
    };
    click.propagate(false);

    match action {
        UiAction::OpenDockNearby => {
            if let Some(isl_id) = ui_state.nearby_island {
                if let Ok(mut boat) = boat_q.single_mut() {
                    boat.sail_level = 0.0;
                }
                economy.autopilot_engaged = false;
                sfx.write(SfxEvent::HarborBell);
                ui_state.open_dock(isl_id, DockTab::Market);
            }
        }
        UiAction::OpenLedger => {
            if matches!(ui_state.modal, ActiveModal::WorldLedger) {
                ui_state.close_modal();
            } else {
                ui_state.open_ledger();
            }
        }
        UiAction::CloseModal => {
            ui_state.close_modal();
        }
        UiAction::SwitchTab(new_tab) => {
            if let ActiveModal::TownDock { island_id, .. } = ui_state.modal {
                ui_state.modal = ActiveModal::TownDock {
                    island_id,
                    tab: new_tab,
                };
                ui_state.dirty = true;
            }
        }
        UiAction::BuyGood {
            island_id,
            good,
            qty,
        } => {
            let price = markets.price(island_id, good);
            let bought = economy.buy(good, qty, price);
            if bought > 0 {
                markets.react_to_trade(island_id, good, true, bought);
                sfx.write(SfxEvent::Coin);
                ui_state.status_line = format!(
                    "Bought {} {} for ${} (Hold {}/{})",
                    bought,
                    good.name(),
                    bought * price,
                    economy.cargo_used(),
                    economy.cargo_capacity()
                );
            } else if economy.cargo_free() == 0 {
                ui_state.status_line = "Cargo hold full! Sell goods or upgrade ship.".to_string();
            } else {
                ui_state.status_line = format!("Need ${} gold for {}.", price, good.name());
            }
            ui_state.dirty = true;
        }
        UiAction::SellGood {
            island_id,
            good,
            qty,
        } => {
            let price = markets.price(island_id, good);
            let (sold, profit) = economy.sell(good, qty, price);
            if sold > 0 {
                markets.react_to_trade(island_id, good, false, sold);
                sfx.write(SfxEvent::Coin);
                let profit_txt = if profit >= 0 {
                    format!("+${} profit!", profit)
                } else {
                    format!("-${} loss", -profit)
                };
                ui_state.status_line = format!(
                    "Sold {} {} for ${} ({})",
                    sold,
                    good.name(),
                    sold * price,
                    profit_txt
                );
            } else {
                ui_state.status_line = format!("No {} in hold to sell.", good.name());
            }
            ui_state.dirty = true;
        }
        UiAction::BuyOrEquipShip(tier) => match economy.buy_or_equip_ship(tier) {
            Ok(true) => {
                sfx.write(SfxEvent::Upgrade);
                ui_state.status_line = format!(
                    "Now sailing {}! Hold: {} | Hull: {:.0}",
                    tier.name(),
                    tier.cargo_capacity(),
                    tier.max_hull_hp(),
                );
                voyage.show_toast(
                    format!("Ship Upgraded: {}!", tier.name()),
                    format!(
                        "Cargo: {}  |  Hull: {:.0} HP  |  Speed: {:.0}%",
                        tier.cargo_capacity(),
                        tier.max_hull_hp(),
                        tier.speed_multiplier() * 100.0
                    ),
                    4.0,
                );
                ui_state.dirty = true;
            }
            Ok(false) => {}
            Err(msg) => {
                ui_state.status_line = msg.to_string();
                ui_state.dirty = true;
            }
        },
        UiAction::RepairHull => match economy.repair_hull() {
            Ok(cost) => {
                sfx.write(SfxEvent::Upgrade);
                ui_state.status_line = format!("Hull repaired to {:.0} HP for ${}!", economy.max_hull_hp(), cost);
                ui_state.dirty = true;
            }
            Err(msg) => {
                ui_state.status_line = msg.to_string();
                ui_state.dirty = true;
            }
        },
        UiAction::UpgradeCannons => match economy.upgrade_cannons() {
            Ok(name) => {
                sfx.write(SfxEvent::Upgrade);
                ui_state.status_line = format!("Installed {}!", name);
                voyage.show_toast(format!("Cannons Upgraded: {}!", name), "Ready for pirates!", 4.0);
                ui_state.dirty = true;
            }
            Err(msg) => {
                ui_state.status_line = msg.to_string();
                ui_state.dirty = true;
            }
        },
        UiAction::HireQuartermaster => match economy.hire_quartermaster() {
            Ok(()) => {
                sfx.write(SfxEvent::Upgrade);
                ui_state.status_line = "Quartermaster aboard! Tap Auto-Pilot to sail hands-free!".to_string();
                voyage.show_toast(
                    "Quartermaster Aboard!",
                    "Tap Auto-Pilot (or press [P]) to steer automatically!",
                    4.2,
                );
                ui_state.dirty = true;
            }
            Err(msg) => {
                ui_state.status_line = msg.to_string();
                ui_state.dirty = true;
            }
        },
        UiAction::ToggleAutopilot => {
            if ui_state.is_docked() {
                ui_state.close_modal();
            }
            if !economy.has_quartermaster {
                voyage.show_toast(
                    "Auto-Pilot Locked",
                    "Hire a Quartermaster ($350) in any Shipyard!",
                    3.5,
                );
            } else if let Some(dest_id) = voyage.destination_island {
                economy.autopilot_engaged = !economy.autopilot_engaged;
                if economy.autopilot_engaged {
                    let name = archipelago.islands[dest_id].name;
                    voyage.show_toast(format!("Auto-Pilot -> {}", name), "Hands-free sailing!", 2.8);
                } else {
                    voyage.show_toast("Auto-Pilot Off", "Manual helm active", 2.0);
                }
            } else {
                voyage.show_toast("No Destination Set", "Tap any island on the chart!", 3.0);
            }
        }
        UiAction::ToggleSail => {
            if let Ok(mut boat) = boat_q.single_mut() {
                economy.autopilot_engaged = false;
                if boat.sail_level > 0.25 {
                    boat.sail_level = 0.0;
                } else {
                    boat.sail_level = 1.0;
                }
            }
        }
        UiAction::FireCannons => {
            fire_req.write(FireCannonRequest);
        }
        UiAction::CycleTimeOfDay => {
            tod.advance_to_next_phase();
            voyage.show_toast(format!("{}", tod.label()), "Tropical sky shifted", 2.2);
        }
        UiAction::ToggleMute => {
            audio.muted = !audio.muted;
        }
        UiAction::SetDestination(island_id) => {
            voyage.destination_island = Some(island_id);
            let name = archipelago.islands[island_id].name;
            ui_state.status_line = format!("Route set to {}!", name);
            voyage.show_toast(format!("Route -> {}", name), "Follow the golden arrow", 2.8);
            ui_state.dirty = true;
        }
    }
}

fn on_hover_over(over: On<PointerOver>, mut q: Query<(&HoverColor, &mut BackgroundColor)>) {
    if let Ok((hc, mut bg)) = q.get_mut(over.entity) {
        bg.0 = hc.hover;
    }
}

fn on_hover_out(out: On<PointerOut>, mut q: Query<(&HoverColor, &mut BackgroundColor)>) {
    if let Ok((hc, mut bg)) = q.get_mut(out.entity) {
        bg.0 = hc.normal;
    }
}
