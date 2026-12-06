use bevy::prelude::*;
use std::f32::consts::{PI, TAU};

pub const MAX_ISLANDS: usize = 8;
pub const WORLD_HALF_EXTENT: f32 = 340.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IslandStyle {
    BeachHaven,
    LighthouseKey,
    CoralAtoll,
    VolcanoPeak,
    EmeraldCove,
    TikiRidge,
    StarfishShoal,
    SunsetSpire,
}

#[derive(Clone, Debug)]
pub struct IslandDef {
    pub id: usize,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub position: Vec2,
    pub land_radius: f32,
    pub shallow_radius: f32,
    pub max_height: f32,
    pub dock_angle: f32,
    pub style: IslandStyle,
    pub seed: f32,
    pub discovered: bool,
}

impl IslandDef {
    pub fn harbor_zone_center(&self) -> Vec2 {
        let dir = Vec2::new(self.dock_angle.cos(), self.dock_angle.sin());
        self.position + dir * (self.land_radius + 10.5)
    }

    /// Organic coastline radius at a given angle around the island center.
    /// Must stay consistent with terrain generation and shoreline collision!
    pub fn shore_radius_at(&self, angle: f32) -> f32 {
        let n1 = (angle * 2.0 + self.seed * 1.7).sin() * 0.11;
        let n2 = (angle * 3.0 - self.seed * 2.3).cos() * 0.08;
        let n3 = (angle * 5.0 + self.seed * 4.1).sin() * 0.04;
        // Gently smooth out coastline right around the dock cove so the pier meets sand cleanly
        let diff = angle_diff(angle, self.dock_angle).abs();
        let dock_flatten = (1.0 - (diff / 0.55).min(1.0)).powi(2);
        let variation = (n1 + n2 + n3) * (1.0 - dock_flatten * 0.75);
        self.land_radius * (1.0 + variation)
    }
}

#[derive(Resource)]
pub struct Archipelago {
    pub islands: Vec<IslandDef>,
}

impl Default for Archipelago {
    fn default() -> Self {
        let islands = vec![
            IslandDef {
                id: 0,
                name: "Palm Haven",
                subtitle: "Home Harbor of Whispering Fronds",
                position: Vec2::new(0.0, 0.0),
                land_radius: 22.0,
                shallow_radius: 44.0,
                max_height: 8.5,
                dock_angle: 0.45,
                style: IslandStyle::BeachHaven,
                seed: 1.1,
                discovered: true,
            },
            IslandDef {
                id: 1,
                name: "Coral Atoll",
                subtitle: "Crystal Lagoon & Painted Reefs",
                position: Vec2::new(115.0, -52.0),
                land_radius: 24.0,
                shallow_radius: 52.0,
                max_height: 6.5,
                dock_angle: 2.55,
                style: IslandStyle::CoralAtoll,
                seed: 2.7,
                discovered: false,
            },
            IslandDef {
                id: 2,
                name: "Lighthouse Key",
                subtitle: "Beacon of the Azure Channel",
                position: Vec2::new(-108.0, -68.0),
                land_radius: 19.0,
                shallow_radius: 40.0,
                max_height: 11.0,
                dock_angle: 0.65,
                style: IslandStyle::LighthouseKey,
                seed: 3.9,
                discovered: false,
            },
            IslandDef {
                id: 3,
                name: "Emerald Cove",
                subtitle: "Twin Jungle Peaks & Hidden Bay",
                position: Vec2::new(82.0, 112.0),
                land_radius: 26.0,
                shallow_radius: 50.0,
                max_height: 14.5,
                dock_angle: -2.1,
                style: IslandStyle::EmeraldCove,
                seed: 5.4,
                discovered: false,
            },
            IslandDef {
                id: 4,
                name: "Starfish Shoal",
                subtitle: "Sun-Bleached Sandbars",
                position: Vec2::new(-120.0, 96.0),
                land_radius: 20.0,
                shallow_radius: 54.0,
                max_height: 5.2,
                dock_angle: -0.65,
                style: IslandStyle::StarfishShoal,
                seed: 6.8,
                discovered: false,
            },
            IslandDef {
                id: 5,
                name: "Tiki Ridge",
                subtitle: "Carved Totems of the Trade Winds",
                position: Vec2::new(225.0, 52.0),
                land_radius: 23.0,
                shallow_radius: 46.0,
                max_height: 13.0,
                dock_angle: -2.9,
                style: IslandStyle::TikiRidge,
                seed: 8.2,
                discovered: false,
            },
            IslandDef {
                id: 6,
                name: "Volcano Peak",
                subtitle: "Smoldering Crown of the North",
                position: Vec2::new(-12.0, -198.0),
                land_radius: 29.0,
                shallow_radius: 54.0,
                max_height: 24.0,
                dock_angle: 1.55,
                style: IslandStyle::VolcanoPeak,
                seed: 9.6,
                discovered: false,
            },
            IslandDef {
                id: 7,
                name: "Sunset Spire",
                subtitle: "Ancient Monoliths of the South Sea",
                position: Vec2::new(-16.0, 218.0),
                land_radius: 22.0,
                shallow_radius: 48.0,
                max_height: 16.0,
                dock_angle: -1.45,
                style: IslandStyle::SunsetSpire,
                seed: 11.3,
                discovered: false,
            },
        ];

        Self { islands }
    }
}

#[derive(Resource)]
pub struct Wind {
    /// Direction the wind is blowing TOWARD (radians in XZ plane: 0 = +X East, PI/2 = +Z South)
    pub angle: f32,
    pub target_angle: f32,
    /// Wind strength multiplier (0.75..1.25)
    pub strength: f32,
    pub shift_timer: f32,
}

impl Default for Wind {
    fn default() -> Self {
        Self {
            angle: -0.55, // Pleasant tropical trade wind blowing NE/ENE
            target_angle: -0.55,
            strength: 1.0,
            shift_timer: 18.0,
        }
    }
}

impl Wind {
    /// Unit vector in XZ plane pointing in the direction the wind blows TOWARD.
    pub fn dir(&self) -> Vec2 {
        Vec2::new(self.angle.cos(), self.angle.sin())
    }
}

#[derive(Resource)]
pub struct VoyageState {
    /// Player-selected destination island waypoint (can be changed anytime in Ledger/Minimap/Tab)
    pub destination_island: Option<usize>,
    pub discovered_count: usize,
    pub toast_title: String,
    pub toast_subtitle: String,
    pub toast_timer: f32,
    pub show_controls: bool,
    pub all_discovered_announced: bool,
}

impl Default for VoyageState {
    fn default() -> Self {
        Self {
            destination_island: Some(1), // Coral Atoll pre-marked as first scenic destination
            discovered_count: 1,
            toast_title: "Welcome to Palm Haven!".to_string(),
            toast_subtitle: "Press [F] to Dock & Buy Spiced Rum, or [M] to View All Town Prices"
                .to_string(),
            toast_timer: 6.5,
            show_controls: true,
            all_discovered_announced: false,
        }
    }
}

impl VoyageState {
    pub fn show_toast(&mut self, title: impl Into<String>, subtitle: impl Into<String>, duration: f32) {
        self.toast_title = title.into();
        self.toast_subtitle = subtitle.into();
        self.toast_timer = duration;
    }
}

/// Shortest signed angular difference from `a` to `b` in [-PI, PI].
pub fn angle_diff(a: f32, b: f32) -> f32 {
    let mut d = (b - a) % TAU;
    if d > PI {
        d -= TAU;
    } else if d < -PI {
        d += TAU;
    }
    d
}

/// Shared ocean wave height function matching `assets/shaders/tropical_water.wesl`!
/// Keeps boat bobbing, floating buoys, and the rendered water surface tightly in sync.
pub fn ocean_wave_height(x: f32, z: f32, time: f32, wind_dir: Vec2) -> f32 {
    let perp = Vec2::new(-wind_dir.y, wind_dir.x);
    let p = Vec2::new(x, z);

    let w1 = (p.dot(wind_dir) * 0.14 - time * 1.55).sin() * 0.24;
    let w2 = (p.dot((wind_dir * 0.72 + perp * 0.69).normalize()) * 0.23 - time * 2.05 + 1.3).sin() * 0.14;
    let w3 = (p.dot((wind_dir * 0.55 - perp * 0.83).normalize()) * 0.34 - time * 2.6 + 3.1).sin() * 0.08;
    w1 + w2 + w3
}

pub fn update_wind(time: Res<Time>, mut wind: ResMut<Wind>) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();

    wind.shift_timer -= dt;
    if wind.shift_timer <= 0.0 {
        // Gentle, scenic trade-wind shifts every ~22–34 seconds
        let shift = ((t * 1.37).sin() * 0.55 + (t * 0.43).cos() * 0.35).clamp(-0.75, 0.75);
        wind.target_angle = (wind.angle + shift) % TAU;
        wind.shift_timer = 24.0 + (t * 0.7).sin().abs() * 12.0;
    }

    let diff = angle_diff(wind.angle, wind.target_angle);
    wind.angle += diff * (dt * 0.18).min(1.0);
    wind.strength = 1.0 + 0.14 * (t * 0.31).sin() + 0.07 * (t * 0.73).cos();
}
