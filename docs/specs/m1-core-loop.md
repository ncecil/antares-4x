# Milestone 1 Spec — Playable Widescreen Core Loop

**Tickets:** `COR-1545` (M1.1 `antares-sim`), `COR-1546` (M1.2 `antares-assets`), `COR-1547` (M1.3 `antares-app`).

**Goal:** Deliver the first end-to-end playable widescreen Antares build: generate a galaxy, pan/zoom the star map with real Steam MOO2 LBX star/planet art (or procedural fallbacks), scout unexplored stars, colonize a second planet, allocate colony workers, build buildings and ships, research starter techs, advance turns, and Save/Load cleanly to JSON.

---

## Section 1 — Starter Data Pack Schema (`data/vanilla/`)

All files live in `data/vanilla/` and are loaded into `ContentRegistry` via `serde` + `toml`. No MicroProse narrative lore; use clean IDs, numeric stats, and concise functional names.

### 1.1 `data/vanilla/galaxy.toml`
Defines galaxy size presets (removing the 1996 72-star / 8-player limits):
- `small`: `width = 1200.0`, `height = 800.0`, `star_count = 24`, `min_star_spacing = 110.0`, `default_empires = 4`, `max_empires = 6`
- `medium`: `width = 1800.0`, `height = 1200.0`, `star_count = 48`, `min_star_spacing = 110.0`, `default_empires = 6`, `max_empires = 8`
- `large`: `width = 2400.0`, `height = 1600.0`, `star_count = 72`, `min_star_spacing = 110.0`, `default_empires = 8`, `max_empires = 12`
- `huge`: `width = 3400.0`, `height = 2200.0`, `star_count = 120`, `min_star_spacing = 110.0`, `default_empires = 8`, `max_empires = 16`

Also defines `star_names: Vec<String>` (at least 140 clean astronomical/original star names so even Huge galaxies have unique names; fall back to `"Sector-{n}"` if exceeded).

### 1.2 `data/vanilla/races.toml`
Defines starter empire templates (at least 4 distinct presets for M1, e.g., `human`, `psilon`, `klackon`, `sakkra`):
- `id: String`
- `name: String`
- `color_rgb: [u8; 3]`
- `food_bonus: i32` (per farmer modifier, e.g. 0 or +1)
- `production_bonus: i32` (per worker modifier, e.g. 0 or +1)
- `research_bonus: i32` (per scientist modifier, e.g. 0 or +1)
- `growth_bonus_pct: i32` (e.g. 0, +50)
- `starting_treasury: i32` (default `50`)

### 1.3 `data/vanilla/buildings.toml`
Starter M1 building catalog (full catalog comes in M2):
| `id` | `name` | `cost` | `maintenance` | `requires_tech` | `effects` |
| --- | --- | --- | --- | --- | --- |
| `marine_barracks` | Marine Barracks | 60 | 1 | `None` | `morale_bonus = 0` (starter defense placeholder) |
| `automated_factory` | Automated Factory | 60 | 1 | `Some("automated_factories")` | `flat_production = 5, per_worker_production = 1` |
| `research_lab` | Research Lab | 60 | 1 | `Some("research_laboratory")` | `flat_research = 5, per_scientist_research = 1` |
| `hydroponic_farm` | Hydroponic Farm | 60 | 2 | `Some("hydroponic_farms")` | `flat_food = 2` |
| `biospheres` | Biospheres | 60 | 1 | `Some("biospheres")` | `max_population_bonus = 2` |
| `star_base` | Star Base | 400 | 2 | `None` | `command_points = 5` |

### 1.4 `data/vanilla/techs.toml`
Starter M1 tech list (full 8-field tree comes in M3):
| `id` | `name` | `field` | `cost` | `requires` | `effects` |
| --- | --- | --- | --- | --- | --- |
| `automated_factories` | Automated Factories | Construction | 80 | `[]` | Unlocks `automated_factory` |
| `research_laboratory` | Research Laboratory | Computers | 80 | `[]` | Unlocks `research_lab` |
| `hydroponic_farms` | Hydroponic Farms | Biology | 80 | `[]` | Unlocks `hydroponic_farm` |
| `biospheres` | Biospheres | Biology | 80 | `[]` | Unlocks `biospheres` |
| `deuterium_fuel_cells` | Deuterium Fuel Cells | Chemistry | 100 | `[]` | `fuel_range_bonus = 2.0` (in parsecs) |
| `fusion_drives` | Fusion Drives | Propulsion | 120 | `[]` | `fleet_speed_bonus = 1.0` (in parsecs/turn) |

### 1.5 `data/vanilla/hulls.toml`
Starter ship designs/hulls for M1 (custom Ship Designer comes in M3):
| `id` | `name` | `cost` | `speed` (pc/turn) | `fuel_range` (pc) | `can_colonize` | `hull_class` |
| --- | --- | --- | --- | --- | --- | --- |
| `scout` | Scout | 40 | 3.0 | 8.0 | `false` | `Frigate` |
| `colony_ship` | Colony Ship | 250 | 2.0 | 6.0 | `true` | `Colony` |
| `frigate` | Frigate | 75 | 2.0 | 6.0 | `false` | `Frigate` |
| `destroyer` | Destroyer | 140 | 2.0 | 6.0 | `false` | `Destroyer` |

Coordinate scale convention: **`1 parsec = 60.0` galaxy world units** (so `fuel_range = 6.0` pc = `360.0` world units, `speed = 2.0` pc/turn = `120.0` world units/turn). Keep `PARSECS_TO_WORLD: f32 = 60.0` as a clear constant.

---

## Section 2 — Simulation Core (`crates/antares-sim`, Ticket `COR-1545`)

### 2.1 Core Types & IDs
- Newtype IDs: `EmpireId(u32)`, `StarId(u32)`, `PlanetId(u32)`, `ColonyId(u32)`, `FleetId(u32)`, `ShipId(u32)`.
- `SimRng`: Serializable deterministic PRNG (e.g., `SplitMix64 { state: u64 }` with helper methods `next_u64`, `gen_range_usize`, `gen_f32`).
- `StarClass`: `Blue`, `White`, `Yellow`, `Orange`, `Red`, `Brown` (maps cleanly to LBX indices `0..=5`).
- `PlanetClimate`: `Toxic`, `Radiated`, `Barren`, `Desert`, `Tundra`, `Ocean`, `Swamp`, `Arid`, `Terran`, `Gaia` (maps cleanly to MOO2 climate table).
- `PlanetSize`: `Tiny`, `Small`, `Medium`, `Large`, `Huge`.
- `MineralRichness`: `UltraPoor`, `Poor`, `Abundant`, `Rich`, `UltraRich`.
- `Planet`: `id`, `star_id`, `orbit: u8` (`0..=4`), `climate`, `size`, `richness`, `variant: u8` (`0..=2`), `colony_id: Option<ColonyId>`.
  - Base max population by size (M1 simple formula, expanded in M2): Tiny=3, Small=5, Medium=8, Large=12, Huge=16 (modified by climate habitability: Toxic/Radiated/Barren = `0.4x` rounded down min 1; Desert/Tundra/Swamp/Arid = `0.75x`; Ocean/Terran = `1.0x`; Gaia = `1.25x`).
  - Base food per farmer by climate: Toxic/Radiated/Barren=0, Desert/Tundra=1, Arid/Swamp/Ocean/Terran=2, Gaia=3.
  - Base production per worker by richness: UltraPoor=1, Poor=2, Abundant=3, Rich=5, UltraRich=8.
  - Base research per scientist: `3`.
- `Colony`:
  - `id`, `planet_id`, `star_id`, `owner: EmpireId`, `name: String`
  - `population: u32` (whole units, e.g. starts at `8` on homeworld, `1` on new colony)
  - `growth_progress: i32` (reaches `1000` -> `+1` population and subtract `1000`; M1 simple growth per turn = `50 + 15 * population` scaled by `100 + race.growth_bonus_pct` if food surplus >= 0, clamped so population cannot exceed `max_population`)
  - `farmers: u32`, `workers: u32`, `scientists: u32` (invariant: `farmers + workers + scientists == population`)
  - `buildings: BTreeSet<String>` (building IDs)
  - `build_queue: Vec<BuildItem>` where `BuildItem` is `Building(String)` or `Ship(String)` (hull ID)
  - `production_stored: i32`
- `Ship`: `id`, `owner: EmpireId`, `hull_id: String`, `name: String`.
- `Fleet`:
  - `id`, `owner: EmpireId`
  - `ships: Vec<ShipId>`
  - `position: [f32; 2]`
  - `location: FleetLocation` (`Orbiting(StarId)` or `InTransit { origin: StarId, destination: StarId }`)
- `Empire`:
  - `id`, `name: String`, `race_id: String`, `color_rgb: [u8; 3]`, `is_human: bool`
  - `treasury: i32`
  - `known_techs: BTreeSet<String>`
  - `active_research: Option<String>`
  - `research_progress: i32`
  - `explored_stars: BTreeSet<StarId>`
- `GameState`:
  - `turn: u32` (starts at `1`; display stardate `3500.0 + (turn - 1) as f32 * 0.1`)
  - `galaxy_width: f32`, `galaxy_height: f32`
  - `rng: SimRng`
  - `player_empire: EmpireId`
  - `empires: BTreeMap<EmpireId, Empire>`
  - `stars: BTreeMap<StarId, Star>`
  - `planets: BTreeMap<PlanetId, Planet>`
  - `colonies: BTreeMap<ColonyId, Colony>`
  - `fleets: BTreeMap<FleetId, Fleet>`
  - `ships: BTreeMap<ShipId, Ship>`
  - `next_*_id: u32` counters
  - `event_log: Vec<TurnEvent>` (events from the most recent turn, plus cleared/appended cleanly)

### 2.2 Galaxy Generation (`GameState::new_game`)
Input: `GalaxyConfig { seed: u64, size_id: String, empire_count: usize, player_race_id: String }`.
1. Validate `size_id` exists in `ContentRegistry` and `1 <= empire_count <= preset.max_empires`.
2. Place `preset.star_count` stars inside `[margin, width - margin] x [margin, height - margin]` (margin = `80.0`) using rejection sampling with `min_star_spacing` (gracefully relaxing spacing slightly only after many attempts so generation never hangs).
3. Assign each star a unique name from `galaxy.toml`, a `StarClass`, and `1..=5` orbiting planets.
4. Select `empire_count` well-separated homeworld stars (farthest-point sampling from initial random star so empires start evenly spaced).
5. Ensure each homeworld star has at least one `Terran`, `Medium`, `Abundant` planet, and found each empire's starting colony there:
   - `population = 8` (`farmers = 4, workers = 3, scientists = 1`)
   - Starting building: `marine_barracks`
   - Starting fleet orbiting homeworld: `2` Scouts + `1` Colony Ship (or 2 separate fleets / 1 fleet that can be split or moved; **for M1, spawn 2 starting fleets at homeworld: Fleet A = 2 Scouts, Fleet B = 1 Colony Ship** so the player can immediately send scouts in one direction and the colony ship in another without needing a full fleet-split dialog yet!).
   - Mark the homeworld star (and stars within initial sensor range `2.5` parsecs, optional) as explored for that empire; definitely mark the homeworld explored.

### 2.3 Commands & Turn Resolution
`PlayerCommand` enum:
- `MoveFleet { fleet_id: FleetId, destination: StarId }`
  - Validates ownership, fleet non-empty, destination exists, and destination is within `effective_fuel_range` of the nearest star owned by `empire` (note: in MOO2, fuel range is measured from your **nearest owned colony/outpost**, not just the fleet's current location! Implement that exact rule: `min_dist_to_owned_star(destination) <= fleet_fuel_range * PARSECS_TO_WORLD`).
  - Sets `location = InTransit { origin, destination }`.
- `ColonizePlanet { fleet_id: FleetId, planet_id: PlanetId }`
  - Validates fleet belongs to empire, is `Orbiting(planet.star_id)`, contains at least one ship with `can_colonize == true`, and `planet.colony_id.is_none()`.
  - Consumes one colony ship (removes empty fleet if that was its last ship), creates `Colony` (`population = 1`, `farmers = 1` if planet food > 0 else `workers = 1`), marks star explored, emits `TurnEvent::ColonyFounded`.
- `SetPopulationJobs { colony_id: ColonyId, farmers: u32, workers: u32, scientists: u32 }`
  - Validates ownership and `farmers + workers + scientists == colony.population`.
- `SetBuildQueue { colony_id: ColonyId, queue: Vec<BuildItem> }`
  - Validates ownership, every item exists in `ContentRegistry`, tech prerequisites are satisfied, and no duplicate already-built building is queued.
- `SelectResearch { tech_id: String }`
  - Validates tech exists, is not already known, and prerequisites are met.
- `EndTurn`
  - Advances all fleets in transit along normalized vector toward `destination.position` by `fleet_speed * PARSECS_TO_WORLD`. If remaining distance `<= step`, arrives at `destination`, sets `Orbiting(destination)`, marks `destination` explored for owner (emitting `TurnEvent::StarExplored` if newly explored), emits `TurnEvent::FleetArrived`.
  - Resolves all colonies in deterministic `ColonyId` order:
    - Computes `food_produced`, `food_consumed = population`, `production`, `research`, `maintenance_cost`.
    - Updates `growth_progress` & increments `population` (assigning new pop to Farmer if colony food net < 0, else Worker).
    - Adds `production` to `production_stored`. While `build_queue` is non-empty and `production_stored >= cost`: pop front item, deduct cost, apply completion (insert building into `colony.buildings` or spawn ship into an orbiting fleet at `colony.star_id`), emit `TurnEvent::BuildingCompleted` or `TurnEvent::ShipBuilt`.
  - Resolves empire treasury (`+ 1 BC per population` base tax minus building maintenance) and empire research (`research_progress += total_empire_research`; if `active_research` cost reached, unlock tech, deduct cost, clear `active_research`, emit `TurnEvent::TechResearched`).
  - Increments `turn += 1`.

### 2.4 Helpers for UI & Tests
Expose clean read-only query helpers on `GameState`:
- `colony_yields(&self, content, colony_id) -> ColonyYields` (`food_produced`, `food_net`, `production`, `research`, `maintenance`, `max_population`, `turns_to_build_front: Option<u32>`)
- `empire_summary(&self, content, empire_id) -> EmpireSummary` (`treasury`, `net_income`, `food_net`, `research_per_turn`, `active_research_turns: Option<u32>`, `effective_fuel_range_pc`, `effective_speed_bonus_pc`)
- `fleet_eta_turns(&self, content, fleet_id, destination: StarId) -> Option<u32>`
- `is_star_in_fuel_range(&self, content, empire_id, fleet_id, destination: StarId) -> bool`

### 2.5 Save / Load
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveFile {
    pub save_version: u32, // = 1
    pub state: GameState,
}
```
Provide `save_to_json(&self) -> Result<String, SaveError>`, `load_from_json(json: &str) -> Result<GameState, SaveError>`, and file path wrappers. Reject unknown `save_version` cleanly.

---

## Section 3 — LBX Asset Loader & Procedural Fallbacks (`crates/antares-assets`, Ticket `COR-1546`)

### 3.1 Binary Formats (Verified Reference)

**LBX Archive (`.LBX`):**
- Little-endian.
- Bytes `0..2`: `entry_count: u16`
- Bytes `2..6`: `magic: u32` — must equal `0x0000_fead`
- Bytes `6..8`: `reserved: u16` (often `0`)
- Bytes `8 .. 8 + 4 * (entry_count + 1)`: array of `u32` offsets (`offsets[0..=entry_count]`).
- Entry `i` (`0 <= i < entry_count`) is `file_bytes[offsets[i]..offsets[i+1]]`. Validate `offsets[i] <= offsets[i+1] <= file_len`.

**VGA Palette (`FONTS.LBX` entry `1`):**
- Entry `1` of `FONTS.LBX` starts with `256 * 4 = 1024` bytes.
- Each color `i` (`0..256`) is 4 bytes: `[marker, r6, g6, b6]` where `r6, g6, b6` are 6-bit VGA values (`0..=63`).
- Convert 6-bit to 8-bit: `c8 = (c6 << 2) | (c6 >> 4)`. Alpha is `255` (except transparent pixels during sprite composition).

**LBX Image / Animation Entry:**
- Minimum 20 bytes.
- Offset `0`: `width: u16`
- Offset `2`: `height: u16`
- Offset `4`: `u16` (unused/0)
- Offset `6`: `frame_count: u8`
- Offset `7`: `u8` (0)
- Offset `8`: `delay: u16`
- Offset `10`: `flags: u16`
  - `FLAG_RAW = 0x0100`: uncompressed raw row-major `width * height` indexed bytes (pixel value `0` is transparent when blitted as sprite).
  - `FLAG_EMBEDDED_PALETTE = 0x1000`: entry contains a local palette override immediately after the frame offset table!
    - Frame offset table is at offset `12`: `(frame_count + 1)` little-endian `u32` values (`table_end = 12 + 4 * (frame_count + 1)`).
    - If `flags & 0x1000 != 0`, at `table_end`: `pal_start: u16`, `pal_count: u16`, followed by `pal_count` 4-byte `[marker, r6, g6, b6]` entries overriding palette indices `pal_start .. pal_start + pal_count`.
  - `FLAG_NO_CLEAR = 0x0400` / `FLAG_JUNCTION = 0x0800`: handle gracefully (for M1 we primarily decode frame 0).
- **RLE Frame decoding (when `flags & 0x0100 == 0`):**
  - Slice frame bytes `entry[frame_offsets[f] .. frame_offsets[f+1]]`.
  - First 4 bytes: `marker: u16` (expected `1`), `start_y: u16`.
  - Initialize `x = 0`, `y = start_y`. Clear canvas to transparent (`alpha = 0`).
  - Loop while cursor has at least 4 bytes:
    - Read `run_len: u16`, `skip: u16`.
    - If `run_len == 0 && skip == 1000`: end of frame!
    - Else if `run_len == 0`: `y += skip`, `x = 0`.
    - Else:
      - `x += skip`
      - Copy `run_len` indexed bytes to `(x + k, y)` (marking covered pixels opaque, using current palette).
      - Advance `x += run_len`.
      - **Word alignment:** if `run_len % 2 == 1`, skip 1 padding byte in stream!
- Output: `RgbaImage { pub width: u32, pub height: u32, pub pixels: Vec<u8> }` (`width * height * 4` RGBA8 bytes).

### 3.2 Key M1 LBX Entries
When a valid MOO2 data directory is found (resolve filenames case-insensitively):
- **Galaxy Palette:** `FONTS.LBX`, entry `1`.
- **Galaxy star sprites:** The main map uses `BUFFER0.LBX` entry `148 + 6 * class + size_tier`. Use frame 0 of the largest tier (0) for continuous widescreen scaling.
- **System Sun Sprites (6 spectral classes `Blue..Brown`):** `BUFFER0.LBX`, entries `83..=88` (frame 0).
- **Starfield and console:** Composite the three parallax layers from `STARBG.LBX` entries 0–2. Adapt the map bezel, resource icons and Turn control from `BUFFER0.LBX` entry 0 to the widescreen layout.
- **System planet discs:** `BUFFER0.LBX` entry `92 + 5 * climate_index + size_index` supplies the orbital inspector image.
- **Planet surface art:** `PLANETS.LBX`, entry `climate_index * 3 + (variant % 3)` (frame 0, where `climate_index` is `0..=9`; fall back cleanly if an entry index is out of range).
- **Fleet markers:** `BUFFER0.LBX` entry `205 + 4 * empire_color + zoom_tier`. Use hull icons from `SHIPS.LBX` or procedural silhouettes as fallbacks.

### 3.3 Discovery & Fallback Contract
```rust
pub enum AssetSource {
    Lbx(PathBuf),
    ProceduralFallback,
}

pub struct AssetAtlas { /* ... */ }
impl AssetAtlas {
    pub fn load(explicit_dir: Option<&Path>, procedural_only: bool) -> Self;
    pub fn source(&self) -> &AssetSource;
    pub fn galaxy_star(&self, class_idx: usize) -> &RgbaImage;    // 0..6
    pub fn system_sun(&self, class_idx: usize) -> &RgbaImage;     // 0..6
    pub fn planet_thumb(&self, climate_idx: usize, variant: usize) -> &RgbaImage; // 0..10, 0..3
    pub fn ship_icon(&self, hull_kind: ShipIconKind) -> &RgbaImage;
    pub fn starfield_backdrop(&self) -> Option<&RgbaImage>;
}
```
- If `load` fails to find an install OR fails to decode any individual LBX entry, it falls back cleanly to the procedural image for that sprite without panicking!
- **Procedural fallback aesthetics:** Generate clean, crisp RGBA sprites (e.g., 32x32 soft radial-glow stars tinted by spectral class, 48x48 shaded spheres with atmospheric rim lighting per climate, 32x20 sleek ship silhouettes per hull class) so `--procedural-only` looks sharp and readable.

---

## Section 4 — Widescreen Client (`crates/antares-app`, Ticket `COR-1547`)

### 4.1 Stack & CLI
- `eframe` + `egui` (default OpenGL/glow backend, Wayland & X11 compatible).
- CLI args via `clap` (or simple arg parser):
  - `--data-dir <PATH>`
  - `--save <PATH>` (load directly into game on startup)
  - `--procedural-only`
- Window title: `"Antares"`, default inner size `1600x900`, freely resizable.

### 4.2 Screens & Layout

1. **Title / New Game Screen** (shown on cold launch unless `--save` passed):
   - Centered dark sci-fi card over subtle starfield.
   - Controls: Galaxy Size dropdown (`Small`, `Medium`, `Large`, `Huge`), Empire Count slider (bounded by preset max), Race dropdown, optional Seed input (random if blank).
   - Buttons: **New Game**, **Load Save** (loads default `saves/quicksave.json` or path field), and a small status indicator showing whether Steam LBX assets or Procedural Fallback are active.

2. **Main Galaxy View (Widescreen Full-Viewport Canvas + Floating/Docked HUD):**
   - **Top Bar:**
     - Turn & Stardate (`Turn 1 | 3500.0`)
     - Treasury (`50 BC (+8/turn)`)
     - Empire Food Surplus (`+4 Food`)
     - Research button showing active tech + progress (`Automated Factories: 12/80 RP (4t)` or `"Select Research!"` highlighted in amber when none selected)
     - Right side: **Save** (`saves/quicksave.json` + status toast), **Load**, **New Game**, asset badge (`LBX` / `Procedural`), and prominent **End Turn** button (`Space` / `Enter` shortcut when not typing in a text field).
   - **Center Viewport (Interactive 2D Star Map):**
     - Pan: middle-drag, right-drag (when no fleet move targeted), or `WASD` / arrow keys.
     - Zoom: mouse wheel centered on cursor (`0.35x .. 3.0x`), plus `+` / `-` and `Home` (fit galaxy / center homeworld).
     - Renders:
       - Tiled/stretched subtle deep-space starfield backdrop.
       - A dashed outline of the combined fuel range from owned systems. Fleet selection sets the radius and highlights reachable destinations. Exploration alone does not establish a fuel base.
       - Fleet transit lines (dashed lines from fleet position to destination star with ETA turn badge).
       - Star sprites (`AssetAtlas::galaxy_star`), colored ownership rings around colonized stars, crisp star name labels below stars, dimmed/unexplored marker for unexplored stars.
       - Orbiting and in-transit fleet markers colored by empire.
     - Interactions:
       - Left-click star -> select star (opens System/Colony Inspector on the right).
       - Left-click fleet marker -> select fleet (opens Fleet bar/panel).
       - With a friendly fleet selected: right-click any star (or click "Move to Selected Star") -> dispatch `PlayerCommand::MoveFleet`. Show inline toast if out of fuel range!
   - **Right Side Drawer (Context Inspector, ~360px wide):**
     - **When a Star is selected:**
       - Star header (name, spectral class, LBX system sun sprite, explored/unexplored status).
       - Orbiting fleets list (click to select fleet; shows ships inside).
       - Planets list (for explored stars): LBX/procedural planet thumbnail, climate, size, richness, max pop.
         - If uncolonized and a friendly fleet with a Colony Ship is orbiting -> **Colonize** button!
         - If owned colony -> inline **Colony Controls**:
           - Population readout (`8 / 8 Pop`) + growth progress bar.
           - Farmer / Worker / Scientist `-` / `+` buttons (transfers from another job cleanly so sum stays `== population`).
           - Net yields row: Food, Production, Research, Maintenance.
           - Built buildings tags.
           - Current Build Queue (with progress bar, turns remaining, remove button) + "Add to Queue" list of unlocked buildings and ships.
   - **Research Modal / Drawer:**
     - Opens when clicking the Research button in the top bar (or pressing `R`).
     - Lists Known Techs (green check) and Available Techs with field, RP cost, turns remaining, and unlocks summary. Clicking an available tech dispatches `PlayerCommand::SelectResearch`.
   - **Bottom-Left Compact Turn Event Feed (collapsible):**
     - Shows recent `TurnEvent`s (colony founded, star explored, building/ship completed, tech unlocked). Clicking an event with a `StarId` smoothly centers the camera on that star.

### 4.3 Verification & `PLAYTEST.md`
- Verify `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo fmt --check`.
- Smoke-test launching the binary in both LBX mode and `--procedural-only` mode.
- Update `PLAYTEST.md` to mark Milestone 1 Ready for Playtest with exact launch instructions and keybindings.
