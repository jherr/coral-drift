# Coral Drift

A **2.5D tropical sailing, island trading, and pirate combat game** built with **Rust** and **Bevy 0.20**.

Sail across crystal-blue tropical waters between 8 handcrafted procedural islands, trade exotic goods for profit, upgrade your ship and cannon batteries, and battle patrolling black-sailed pirate vessels to loot their treasure chests.

---

## Quick Start

### Prerequisites
- [Rust & Cargo](https://rustup.rs/) (Rust 1.85+ / Edition 2024)

### Run the Game
```bash
git clone git@github.com:jherr/coral-drift.git
cd coral-drift
cargo run
```

For maximum framerate / optimized builds:
```bash
cargo run --release
```

> **Note:** The first build compiles Bevy and its dependencies (usually ~1–2 minutes). Subsequent runs start in under a second. All shaders, meshes, and WAV sound effects are bundled/procedurally generated — no external asset downloads required!

---

## Controls

| Key / Input | Action |
|---|---|
| `W` / `S` or `↑` / `↓` | Raise / reef sails (hold `S` while anchored to gently paddle in reverse) |
| `A` / `D` or `←` / `→` | Steer rudder |
| `Space` | Toggle Full Sail / Drop Anchor |
| `F` | Dock & trade when near any island harbor (or undock) |
| `M` | Open / close the **All-Town Price Ledger & Route Planner** |
| `C` or `Enter` | Fire broadside cannons |
| `Tab` | Cycle destination waypoint to the next island |
| Click island on minimap | Set that island as your active destination waypoint |
| `Mouse Wheel` or `+` / `-` | Zoom camera in / out |
| `Q` / `E` (`R` to reset) | Orbit camera around your ship |
| `V` | Mute / unmute procedural ocean ambience & sound effects |
| `H` | Toggle the bottom controls bar |
| `Esc` | Close any open Market, Ledger, or Shipyard window |

---

## Features

- **Crystal-Blue Tropical Water Shader** (`assets/shaders/tropical_water.wesl`): Custom Bevy 0.20 WESL ocean shader with rolling vertex waves, depth-based turquoise shoals around every island, animated dual-layer caustics, sun specular glints, and lapping white shoreline surf foam.
- **8 Named Tropical Islands**: *Palm Haven*, *Coral Atoll*, *Lighthouse Key*, *Emerald Cove*, *Starfish Shoal*, *Tiki Ridge*, *Volcano Peak*, and *Sunset Spire* — each with procedural terrain, swaying palms, wooden piers, discovery flagpoles, and unique landmarks.
- **Tropical Trading Economy**: Start with **$250 Gold** and trade 8 tropical goods (*Ukuleles*, *Spiced Rum*, *Straw Hats*, *Bikinis*, *Coconut Oil*, *Tiki Masks*, *Volcanic Coffee*, and *Pearl Necklaces*) with town-specific supply/demand and a full archipelago price ledger.
- **4 Upgradeable Ships & Cannon Batteries**: Upgrade from the starter *Coconut Skiff* to the *Lagoon Cutter*, twin-masted *Trade Wind Schooner*, and *Golden Galleon* — with live 3D visual upgrades right on the water — plus 4 tiers of cannons and hull repairs at any town Shipyard.
- **Pirate Fleet & Naval Combat**: 4 patrolling black-sailed pirate ships roam the open-water shipping channels (while respecting island Safe Harbors). Sink them with broadside volleys to loot bobbing golden treasure chests for gold and bonus cargo.
- **Procedural Tropical Soundscape & SFX**: 100% pure-Rust synthesized WAV audio including a seamless ocean surf loop, cannon booms, hull impacts, water splashes, pirate warning horns, coin clinks, harbor bells, and upgrade fanfares.

---

## Project Layout

```text
├── assets/shaders/
│   └── tropical_water.wesl   # Custom Bevy 0.20 WESL ocean shader
└── src/
    ├── main.rs               # App setup, lighting, and plugin registration
    ├── world.rs              # Archipelago island layout, trade wind, shared wave math
    ├── water.rs              # Ocean mesh & custom TropicalWaterMaterial uniforms
    ├── islands.rs            # Procedural 3D islands, palms, docks, landmarks, Sea Pearls
    ├── boat.rs               # 4-tier 3D sailboat builder, sailing physics, 2.5D camera
    ├── pirates.rs            # Pirate AI, broadside cannons, VFX bursts, treasure chests
    ├── trade.rs              # Tropical goods, dynamic town markets, economy & upgrades
    ├── trade_ui.rs           # Interactive Town Market, Price Ledger, and Shipyard UI
    ├── hud.rs                # Voyage HUD, wind rose, hull bar, and clickable minimap
    └── audio.rs              # Pure-Rust procedural WAV ocean ambience & SFX synthesizer
```

---

## License

See [LICENSE](LICENSE).
