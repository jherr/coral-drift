# Coral Drift

A **2.5D tropical sailing, island trading, and pirate combat game** built with **Rust** and **Bevy 0.20**.

Sail across crystal-blue tropical waters between 8 handcrafted procedural islands, trade exotic goods for profit, hire a Quartermaster for hands-free Auto-Pilot, upgrade your ship and cannon batteries, and battle patrolling black-sailed pirate vessels under a dynamic golden sunset day-night cycle.

![Coral Drift — Golden Sunset Sailing with Trade Wind Schooner & Leaping Dolphins](docs/screenshots/golden-sunset.png)

---

## Play Now or Download

### Play in Your Browser (WebAssembly)
**[Play Coral Drift on GitHub Pages →](https://jherr.github.io/coral-drift/)**

*(Runs directly in Chrome, Firefox, Edge, or Safari via WebAssembly + WebGL2 — no install required!)*

### Download Desktop Builds (macOS & Windows)
Grab the latest native build from **[GitHub Releases](https://github.com/jherr/coral-drift/releases/latest)**:
- **macOS (Apple Silicon M1–M4)**: `coral-drift-macos-apple-silicon.zip` — unzip and open `Coral Drift.app` *(right-click → Open on first launch if macOS Gatekeeper prompts for an unsigned app)*
- **macOS (Intel)**: `coral-drift-macos-intel.zip` — unzip and open `Coral Drift.app`
- **Windows (x64)**: `coral-drift-windows-x64.zip` — unzip and run `CoralDrift.exe`

---

## Run From Source

### Prerequisites
- [Rust & Cargo](https://rustup.rs/) (Rust 1.85+ / Edition 2024)

### Build & Run
```bash
git clone git@github.com:jherr/coral-drift.git
cd coral-drift
cargo run
```

For maximum framerate / optimized builds:
```bash
cargo run --release
```

> **Note:** The first build compiles Bevy and its dependencies (~1–2 minutes). Subsequent launches start in under a second. All shaders, 3D meshes, tropical music, and WAV sound effects are bundled/procedurally generated — zero external asset downloads required!

---

## Screenshots

### Crystal-Blue Tropical Day & Leaping Dolphins
![Tropical Day Sailing beside Palm Haven](docs/screenshots/tropical-day.png)

### Bioluminescent Moonlit Lagoon
![Moonlit Lagoon Night near Lighthouse Key](docs/screenshots/moonlit-lagoon.png)

### Harbor Port Market, Price Ledger & Shipyard
![Palm Haven Tropical Town Market UI](docs/screenshots/town-market.png)

---

## Controls

| Key / Input | Action |
|---|---|
| `W` / `S` or `↑` / `↓` | Raise / reef sails (hold `S` while anchored to gently paddle in reverse) |
| `A` / `D` or `←` / `→` | Steer rudder |
| `Space` | Toggle Full Sail / Drop Anchor |
| `F` | Dock & trade when near any island harbor (or undock) |
| `M` | Open / close the **All-Town Price Ledger & Route Planner** |
| `P` | Toggle **Quartermaster Auto-Pilot** (after hiring at any Shipyard for `$350`) |
| `C` or `Enter` | Fire broadside cannons |
| `T` | Cycle Time of Day (**Tropical Day → Golden Sunset → Moonlit Lagoon → Coral Sunrise**) |
| `Tab` | Cycle destination waypoint to the next island |
| Click island on minimap | Set that island as your active destination waypoint |
| `Mouse Wheel` or `+` / `-` | Zoom camera in / out |
| `Q` / `E` (`R` to reset) | Orbit camera around your ship |
| `N` | Toggle tropical steel-drum & marimba music on / off |
| `V` | Mute / unmute all audio |
| `F12` | Save a native PNG screenshot |
| `H` | Toggle the bottom controls bar |
| `Esc` | Close any open Market, Ledger, or Shipyard window |

---

## Features

- **Crystal-Blue Tropical Water & Golden Sunset Day-Night Cycle** (`assets/shaders/tropical_water.wesl`): Custom Bevy 0.20 WESL ocean shader with rolling vertex waves, depth-based turquoise shoals around every island, animated dual-layer caustics, molten-gold sunset glints, bioluminescent aquamarine reefs at night, and lapping white shoreline surf foam.
- **8 Named Tropical Islands**: *Palm Haven*, *Coral Atoll*, *Lighthouse Key*, *Emerald Cove*, *Starfish Shoal*, *Tiki Ridge*, *Volcano Peak*, and *Sunset Spire* — each with organic procedural terrain, swaying palms, wooden piers, discovery flagpoles, and unique landmarks.
- **Leaping Tropical Dolphins & Living Sea**: Playful dolphin pods arc out of the turquoise water with surface splash rings alongside circling seagulls, drifting wind ribbons, floating Sea Pearls, and tropical clouds.
- **Tropical Trading Economy**: Start with **$250 Gold** and trade 8 tropical goods (*Ukuleles*, *Spiced Rum*, *Straw Hats*, *Bikinis*, *Coconut Oil*, *Tiki Masks*, *Volcanic Coffee*, and *Pearl Necklaces*) with town-specific supply/demand and a full 8-town price ledger.
- **4 Upgradeable Ships, Cannons & Quartermaster Auto-Pilot**: Upgrade from the starter *Coconut Skiff* to the *Lagoon Cutter*, twin-masted *Trade Wind Schooner*, and *Golden Galleon* — with live 3D visual upgrades right on the water — plus 4 tiers of cannons, hull repairs, and an obstacle-avoiding **Quartermaster Auto-Pilot** crew upgrade.
- **Pirate Fleet & Naval Combat**: 4 patrolling black-sailed pirate ships roam the open-water shipping channels (while respecting island Safe Harbors). Sink them with broadside volleys to loot bobbing golden treasure chests for gold and bonus cargo.
- **Procedural Tropical Music & SFX**: 100% pure-Rust synthesized WAV audio including a seamless **tropical steel-drum & marimba calypso groove**, looping ocean surf ambience, cannon booms, hull impacts, water splashes, pirate warning horns, coin clinks, harbor bells, and upgrade fanfares.

---

## Project Layout

```text
├── assets/shaders/
│   └── tropical_water.wesl   # Custom Bevy 0.20 WESL ocean & sunset shader
├── docs/screenshots/         # In-game Metal screenshots
└── src/
    ├── main.rs               # App setup, lighting, F12 screenshots, plugin wiring
    ├── world.rs              # Archipelago layout, trade wind, day-night cycle, wave math
    ├── water.rs              # Ocean mesh & custom TropicalWaterMaterial uniforms
    ├── islands.rs            # Procedural 3D islands, palms, docks, landmarks, Sea Pearls
    ├── boat.rs               # 4-tier 3D sailboat builder, sailing physics, Auto-Pilot, camera
    ├── pirates.rs            # Pirate AI, broadside cannons, VFX bursts, treasure chests
    ├── atmosphere.rs         # Leaping dolphins, wake trails, wind streaks, seagulls, clouds
    ├── trade.rs              # Tropical goods, dynamic town markets, economy & upgrades
    ├── trade_ui.rs           # Interactive Town Market, Price Ledger, and Shipyard UI
    ├── hud.rs                # Voyage HUD, wind rose, hull bar, and clickable minimap
    └── audio.rs              # Pure-Rust procedural steel-drum music, ocean surf & SFX
```

---

## License

See [LICENSE](LICENSE).
