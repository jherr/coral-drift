use bevy::prelude::*;

use crate::world::{Archipelago, MAX_ISLANDS};

pub const NUM_GOODS: usize = 8;
pub const NUM_SHIPS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum GoodId {
    Ukuleles = 0,
    SpicedRum = 1,
    StrawHats = 2,
    Bikinis = 3,
    CoconutOil = 4,
    TikiMasks = 5,
    VolcanicCoffee = 6,
    PearlNecklaces = 7,
}

impl GoodId {
    pub const ALL: [GoodId; NUM_GOODS] = [
        GoodId::Ukuleles,
        GoodId::SpicedRum,
        GoodId::StrawHats,
        GoodId::Bikinis,
        GoodId::CoconutOil,
        GoodId::TikiMasks,
        GoodId::VolcanicCoffee,
        GoodId::PearlNecklaces,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            GoodId::Ukuleles => "Ukuleles",
            GoodId::SpicedRum => "Spiced Rum",
            GoodId::StrawHats => "Straw Hats",
            GoodId::Bikinis => "Bikinis",
            GoodId::CoconutOil => "Coconut Oil",
            GoodId::TikiMasks => "Tiki Masks",
            GoodId::VolcanicCoffee => "Volcanic Coffee",
            GoodId::PearlNecklaces => "Pearl Necklaces",
        }
    }

    pub fn short_name(self) -> &'static str {
        match self {
            GoodId::Ukuleles => "Uke",
            GoodId::SpicedRum => "Rum",
            GoodId::StrawHats => "Hats",
            GoodId::Bikinis => "Bikini",
            GoodId::CoconutOil => "Oil",
            GoodId::TikiMasks => "Tiki",
            GoodId::VolcanicCoffee => "Coffee",
            GoodId::PearlNecklaces => "Pearls",
        }
    }

    pub fn base_price(self) -> u32 {
        match self {
            GoodId::StrawHats => 18,
            GoodId::CoconutOil => 24,
            GoodId::Bikinis => 32,
            GoodId::SpicedRum => 42,
            GoodId::Ukuleles => 55,
            GoodId::VolcanicCoffee => 68,
            GoodId::TikiMasks => 86,
            GoodId::PearlNecklaces => 125,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceTag {
    Bargain,
    Fair,
    HighDemand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShipTier {
    CoconutSkiff = 0,
    LagoonCutter = 1,
    TradeWindSchooner = 2,
    GoldenGalleon = 3,
}

impl ShipTier {
    pub const ALL: [ShipTier; NUM_SHIPS] = [
        ShipTier::CoconutSkiff,
        ShipTier::LagoonCutter,
        ShipTier::TradeWindSchooner,
        ShipTier::GoldenGalleon,
    ];

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            ShipTier::CoconutSkiff => "Coconut Skiff",
            ShipTier::LagoonCutter => "Lagoon Cutter",
            ShipTier::TradeWindSchooner => "Trade Wind Schooner",
            ShipTier::GoldenGalleon => "Golden Galleon",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            ShipTier::CoconutSkiff => "Nimble starter sloop — light, breezy, and easy to handle.",
            ShipTier::LagoonCutter => "Sleek reef runner with wider cargo bay and faster sails.",
            ShipTier::TradeWindSchooner => "Twin-masted mahogany trader built for serious island hauls.",
            ShipTier::GoldenGalleon => "Grand twin-masted flagship with massive hold & golden trim.",
        }
    }

    pub fn price(self) -> u32 {
        match self {
            ShipTier::CoconutSkiff => 0,
            ShipTier::LagoonCutter => 450,
            ShipTier::TradeWindSchooner => 1200,
            ShipTier::GoldenGalleon => 2800,
        }
    }

    pub fn cargo_capacity(self) -> u32 {
        match self {
            ShipTier::CoconutSkiff => 10,
            ShipTier::LagoonCutter => 22,
            ShipTier::TradeWindSchooner => 40,
            ShipTier::GoldenGalleon => 75,
        }
    }

    pub fn max_hull_hp(self) -> f32 {
        match self {
            ShipTier::CoconutSkiff => 100.0,
            ShipTier::LagoonCutter => 150.0,
            ShipTier::TradeWindSchooner => 220.0,
            ShipTier::GoldenGalleon => 320.0,
        }
    }

    pub fn speed_multiplier(self) -> f32 {
        match self {
            ShipTier::CoconutSkiff => 1.0,
            ShipTier::LagoonCutter => 1.18,
            ShipTier::TradeWindSchooner => 1.34,
            ShipTier::GoldenGalleon => 1.50,
        }
    }

    pub fn turn_multiplier(self) -> f32 {
        match self {
            ShipTier::CoconutSkiff => 1.0,
            ShipTier::LagoonCutter => 1.10,
            ShipTier::TradeWindSchooner => 1.06,
            ShipTier::GoldenGalleon => 1.02,
        }
    }

    pub fn hull_dimensions(self) -> (f32, f32, f32) {
        // (length, half_beam, depth)
        match self {
            ShipTier::CoconutSkiff => (5.8, 1.38, 1.15),
            ShipTier::LagoonCutter => (6.6, 1.52, 1.24),
            ShipTier::TradeWindSchooner => (7.9, 1.76, 1.40),
            ShipTier::GoldenGalleon => (9.0, 2.05, 1.62),
        }
    }
}

#[derive(Resource)]
pub struct PlayerEconomy {
    pub money: u32,
    pub cargo: [u32; NUM_GOODS],
    /// Weighted average buy price per unit currently held
    pub avg_cost: [f32; NUM_GOODS],
    pub current_ship: ShipTier,
    pub owned_ships: [bool; NUM_SHIPS],
    pub hull_hp: f32,
    /// Cannon battery tier: 1..=4
    pub cannon_level: u32,
    /// Quartermaster Auto-Pilot crew upgrade ($350 at any Shipyard)
    pub has_quartermaster: bool,
    pub autopilot_engaged: bool,
    pub pirates_sunk: u32,
    pub trades_completed: u32,
    pub total_profit: i32,
    /// Incremented whenever the player switches/upgrades ship so 3D visuals rebuild immediately
    pub ship_visual_version: u32,
}

impl Default for PlayerEconomy {
    fn default() -> Self {
        Self {
            money: 250,
            cargo: [0; NUM_GOODS],
            avg_cost: [0.0; NUM_GOODS],
            current_ship: ShipTier::CoconutSkiff,
            owned_ships: [true, false, false, false],
            hull_hp: ShipTier::CoconutSkiff.max_hull_hp(),
            cannon_level: 1,
            has_quartermaster: false,
            autopilot_engaged: false,
            pirates_sunk: 0,
            trades_completed: 0,
            total_profit: 0,
            ship_visual_version: 0,
        }
    }
}

impl PlayerEconomy {
    pub fn max_hull_hp(&self) -> f32 {
        self.current_ship.max_hull_hp()
    }

    pub fn repair_cost(&self) -> u32 {
        let missing = (self.max_hull_hp() - self.hull_hp).max(0.0);
        if missing < 1.0 {
            0
        } else {
            (missing * 0.45).ceil().max(5.0) as u32
        }
    }

    pub fn repair_hull(&mut self) -> Result<u32, &'static str> {
        let cost = self.repair_cost();
        if cost == 0 {
            return Err("Your hull is already in ship-shape condition!");
        }
        if self.money < cost {
            return Err("Not enough gold for a full repair!");
        }
        self.money -= cost;
        self.hull_hp = self.max_hull_hp();
        Ok(cost)
    }

    pub fn next_cannon_info(&self) -> Option<(&'static str, u32)> {
        match self.cannon_level {
            1 => Some(("Bronze Broadsides (2-gun volley)", 300)),
            2 => Some(("Iron Culverins (3-gun volley)", 750)),
            3 => Some(("Royal Gold Cannons (4-gun volley)", 1500)),
            _ => None,
        }
    }

    pub fn cannon_volley_count(&self) -> usize {
        self.cannon_level.clamp(1, 4) as usize
    }

    pub fn cannon_damage(&self) -> f32 {
        match self.cannon_level {
            1 => 26.0,
            2 => 28.0,
            3 => 32.0,
            _ => 36.0,
        }
    }

    pub fn cannon_reload(&self) -> f32 {
        match self.cannon_level {
            1 => 1.50,
            2 => 1.35,
            3 => 1.20,
            _ => 1.05,
        }
    }

    pub const QUARTERMASTER_COST: u32 = 350;

    pub fn hire_quartermaster(&mut self) -> Result<(), &'static str> {
        if self.has_quartermaster {
            return Err("Your Quartermaster is already aboard! Press [P] at sea for Auto-Pilot.");
        }
        if self.money < Self::QUARTERMASTER_COST {
            return Err("Not enough gold to hire a Quartermaster ($350)!");
        }
        self.money -= Self::QUARTERMASTER_COST;
        self.has_quartermaster = true;
        Ok(())
    }

    pub fn upgrade_cannons(&mut self) -> Result<&'static str, &'static str> {
        let Some((name, cost)) = self.next_cannon_info() else {
            return Err("Your cannons are already maxed out!");
        };
        if self.money < cost {
            return Err("Not enough gold to upgrade cannons!");
        }
        self.money -= cost;
        self.cannon_level += 1;
        Ok(name)
    }

    pub fn apply_defeat_penalty(&mut self) -> (u32, u32) {
        let gold_lost = (self.money as f32 * 0.20).floor() as u32;
        self.money = self.money.saturating_sub(gold_lost);
        let mut cargo_lost = 0u32;
        for qty in &mut self.cargo {
            let take = *qty / 2;
            *qty -= take;
            cargo_lost += take;
        }
        self.hull_hp = self.max_hull_hp();
        (gold_lost, cargo_lost)
    }

    pub fn cargo_used(&self) -> u32 {
        self.cargo.iter().sum()
    }

    pub fn cargo_capacity(&self) -> u32 {
        self.current_ship.cargo_capacity()
    }

    pub fn cargo_free(&self) -> u32 {
        self.cargo_capacity().saturating_sub(self.cargo_used())
    }

    pub fn buy(&mut self, good: GoodId, requested_qty: u32, unit_price: u32) -> u32 {
        if unit_price == 0 || requested_qty == 0 {
            return 0;
        }
        let max_afford = self.money / unit_price;
        let qty = requested_qty.min(max_afford).min(self.cargo_free());
        if qty == 0 {
            return 0;
        }

        let idx = good.index();
        let old_qty = self.cargo[idx] as f32;
        let old_total = old_qty * self.avg_cost[idx];
        let new_total = old_total + (qty * unit_price) as f32;
        let new_qty = self.cargo[idx] + qty;

        self.money -= qty * unit_price;
        self.cargo[idx] = new_qty;
        self.avg_cost[idx] = new_total / new_qty as f32;
        self.trades_completed += 1;
        qty
    }

    pub fn sell(&mut self, good: GoodId, requested_qty: u32, unit_price: u32) -> (u32, i32) {
        let idx = good.index();
        let qty = requested_qty.min(self.cargo[idx]);
        if qty == 0 {
            return (0, 0);
        }

        let revenue = qty * unit_price;
        let cost_basis = (self.avg_cost[idx] * qty as f32).round() as i32;
        let profit = revenue as i32 - cost_basis;

        self.money += revenue;
        self.cargo[idx] -= qty;
        if self.cargo[idx] == 0 {
            self.avg_cost[idx] = 0.0;
        }
        self.trades_completed += 1;
        self.total_profit += profit;
        (qty, profit)
    }

    pub fn buy_or_equip_ship(&mut self, tier: ShipTier) -> Result<bool, &'static str> {
        let idx = tier.index();
        if self.current_ship == tier {
            return Ok(false);
        }
        if self.owned_ships[idx] {
            if self.cargo_used() > tier.cargo_capacity() {
                return Err("Unload extra cargo before switching to a smaller ship!");
            }
            self.current_ship = tier;
            self.hull_hp = self.hull_hp.min(tier.max_hull_hp());
            self.ship_visual_version += 1;
            return Ok(true);
        }
        let cost = tier.price();
        if self.money < cost {
            return Err("Not enough gold to buy this ship yet!");
        }
        self.money -= cost;
        self.owned_ships[idx] = true;
        self.current_ship = tier;
        self.hull_hp = tier.max_hull_hp();
        self.ship_visual_version += 1;
        Ok(true)
    }
}

#[derive(Resource)]
pub struct ArchipelagoMarkets {
    /// Current price per unit: prices[island_id][good_id]
    pub prices: [[u32; NUM_GOODS]; MAX_ISLANDS],
    /// Base multiplier per island & good so each town has a clear economic identity
    pub base_mults: [[f32; NUM_GOODS]; MAX_ISLANDS],
    pub market_timer: f32,
}

impl Default for ArchipelagoMarkets {
    fn default() -> Self {
        // Islands:
        // 0: Palm Haven     -> Cheap Spiced Rum & Coconut Oil; High demand for Ukuleles, Bikinis, Volcanic Coffee
        // 1: Coral Atoll    -> Cheap Bikinis & Straw Hats; High demand for Coconut Oil, Volcanic Coffee, Pearl Necklaces
        // 2: Lighthouse Key -> Cheap Coconut Oil & Straw Hats; High demand for Spiced Rum, Tiki Masks, Ukuleles
        // 3: Emerald Cove   -> Cheap Coconut Oil & Volcanic Coffee; High demand for Straw Hats, Tiki Masks, Bikinis
        // 4: Starfish Shoal -> Cheap Straw Hats & Bikinis; High demand for Spiced Rum, Ukuleles, Pearl Necklaces
        // 5: Tiki Ridge     -> Cheap Ukuleles & Tiki Masks; High demand for Pearl Necklaces, Spiced Rum, Bikinis
        // 6: Volcano Peak   -> Cheap Volcanic Coffee & Spiced Rum; High demand for Pearl Necklaces, Straw Hats, Coconut Oil
        // 7: Sunset Spire   -> Cheap Pearl Necklaces & Tiki Masks; High demand for Ukuleles, Coconut Oil, Volcanic Coffee
        // Columns: [Uke, Rum, Hats, Bikini, Oil, Tiki, Coffee, Pearls]
        let base_mults: [[f32; NUM_GOODS]; MAX_ISLANDS] = [
            // 0: Palm Haven
            [1.46, 0.62, 0.96, 1.48, 0.72, 1.15, 1.44, 1.12],
            // 1: Coral Atoll
            [1.10, 1.24, 0.68, 0.58, 1.42, 1.05, 1.40, 1.32],
            // 2: Lighthouse Key
            [1.38, 1.54, 0.74, 1.12, 0.70, 1.46, 1.06, 1.18],
            // 3: Emerald Cove
            [0.95, 1.12, 1.52, 1.38, 0.58, 1.44, 0.68, 1.10],
            // 4: Starfish Shoal
            [1.42, 1.38, 0.56, 0.66, 1.14, 1.02, 1.18, 1.45],
            // 5: Tiki Ridge
            [0.56, 1.42, 1.10, 1.34, 1.08, 0.58, 1.16, 1.52],
            // 6: Volcano Peak
            [1.12, 0.68, 1.46, 1.06, 1.45, 1.22, 0.56, 1.54],
            // 7: Sunset Spire
            [1.52, 1.18, 1.14, 1.08, 1.48, 0.66, 1.38, 0.58],
        ];

        let mut prices = [[10u32; NUM_GOODS]; MAX_ISLANDS];
        for isl in 0..MAX_ISLANDS {
            for g in GoodId::ALL {
                let gi = g.index();
                prices[isl][gi] = ((g.base_price() as f32) * base_mults[isl][gi]).round() as u32;
            }
        }

        Self {
            prices,
            base_mults,
            market_timer: 40.0,
        }
    }
}

impl ArchipelagoMarkets {
    pub fn price(&self, island_id: usize, good: GoodId) -> u32 {
        self.prices[island_id.min(MAX_ISLANDS - 1)][good.index()]
    }

    pub fn tag(&self, island_id: usize, good: GoodId) -> PriceTag {
        let p = self.price(island_id, good) as f32;
        let base = good.base_price() as f32;
        let ratio = p / base;
        if ratio <= 0.80 {
            PriceTag::Bargain
        } else if ratio >= 1.28 {
            PriceTag::HighDemand
        } else {
            PriceTag::Fair
        }
    }

    /// Subtle local supply/demand reaction when a player buys or sells in bulk.
    pub fn react_to_trade(&mut self, island_id: usize, good: GoodId, bought: bool, qty: u32) {
        let gi = good.index();
        let base = good.base_price() as f32;
        let cur = self.prices[island_id][gi] as f32;
        let delta = (qty as f32 * 0.015).min(0.14);
        let next = if bought {
            cur * (1.0 + delta)
        } else {
            cur * (1.0 - delta)
        };
        let min_p = (base * 0.50).max(5.0);
        let max_p = base * 1.75;
        self.prices[island_id][gi] = next.clamp(min_p, max_p).round() as u32;
    }

    /// Gentle periodic market drift back toward each town's natural supply/demand with small waves.
    pub fn tick_prices(&mut self, elapsed: f32) {
        for isl in 0..MAX_ISLANDS {
            for g in GoodId::ALL {
                let gi = g.index();
                let wave = ((elapsed * 0.13 + isl as f32 * 1.7 + gi as f32 * 2.3).sin()) * 0.08;
                let target = (g.base_price() as f32) * (self.base_mults[isl][gi] + wave);
                let cur = self.prices[isl][gi] as f32;
                let blended = cur + (target - cur) * 0.35;
                self.prices[isl][gi] = blended.max(6.0).round() as u32;
            }
        }
    }

    pub fn best_sell_island(&self, good: GoodId) -> (usize, u32) {
        let mut best_id = 0;
        let mut best_p = 0;
        for isl in 0..MAX_ISLANDS {
            let p = self.price(isl, good);
            if p > best_p {
                best_p = p;
                best_id = isl;
            }
        }
        (best_id, best_p)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DockTab {
    Market,
    Prices,
    Shipyard,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActiveModal {
    None,
    TownDock { island_id: usize, tab: DockTab },
    WorldLedger,
}

#[derive(Resource)]
pub struct TradeUiState {
    pub nearby_island: Option<usize>,
    pub modal: ActiveModal,
    pub dirty: bool,
    pub status_line: String,
}

impl Default for TradeUiState {
    fn default() -> Self {
        Self {
            nearby_island: Some(0),
            modal: ActiveModal::None,
            dirty: true,
            status_line: String::new(),
        }
    }
}

impl TradeUiState {
    pub fn is_docked(&self) -> bool {
        matches!(self.modal, ActiveModal::TownDock { .. })
    }

    pub fn is_modal_open(&self) -> bool {
        !matches!(self.modal, ActiveModal::None)
    }

    pub fn open_dock(&mut self, island_id: usize, tab: DockTab) {
        self.modal = ActiveModal::TownDock { island_id, tab };
        self.status_line.clear();
        self.dirty = true;
    }

    pub fn open_ledger(&mut self) {
        self.modal = ActiveModal::WorldLedger;
        self.status_line.clear();
        self.dirty = true;
    }

    pub fn close_modal(&mut self) {
        if self.is_modal_open() {
            self.modal = ActiveModal::None;
            self.status_line.clear();
            self.dirty = true;
        }
    }
}

pub fn update_market_economy(
    time: Res<Time>,
    mut markets: ResMut<ArchipelagoMarkets>,
    mut ui_state: ResMut<TradeUiState>,
) {
    markets.market_timer -= time.delta_secs();
    if markets.market_timer <= 0.0 {
        markets.market_timer = 45.0;
        markets.tick_prices(time.elapsed_secs());
        if ui_state.is_modal_open() {
            ui_state.dirty = true;
        }
    }
}

pub fn town_specialty_hint(archipelago: &Archipelago, island_id: usize) -> &'static str {
    let _ = archipelago;
    match island_id {
        0 => "Exports Rum & Coconut Oil",
        1 => "Exports Bikinis & Straw Hats",
        2 => "Exports Coconut Oil & Hats",
        3 => "Exports Coconut Oil & Coffee",
        4 => "Exports Straw Hats & Bikinis",
        5 => "Exports Ukuleles & Tiki Masks",
        6 => "Exports Volcanic Coffee & Rum",
        7 => "Exports Pearl Necklaces & Tiki",
        _ => "Tropical Port",
    }
}
