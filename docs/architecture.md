# Antares 4X — Architecture

Antares 4X is structured as a small, fast-compiling **Lean Rust** workspace with strict separation between simulation, asset decoding, and interactive UI.

## 1. Crate Boundaries

```text
antares-4x/
├── Cargo.toml                  # Workspace manifest
├── data/vanilla/               # Pack 0 data definitions (TOML, no copyrighted text)
├── docs/                       # Architecture, roadmap, and per-milestone specs
└── crates/
    ├── antares-sim/            # Pure headless simulation + data schema + save/load
    ├── antares-assets/         # Read-only LBX archive/sprite/palette/audio loader
    └── antares-app/            # Widescreen native desktop client (eframe/egui)
```

Dependency direction is strictly acyclic:

```text
antares-app ──▶ antares-sim
            └──▶ antares-assets
```

- `antares-sim` has **zero** dependency on `antares-assets`, windowing, SDL, OpenGL, or OS paths. Every game rule can be tested in milliseconds in headless Rust.
- `antares-assets` has **zero** dependency on `antares-sim` or `eframe`. It decodes LBX files into plain RGBA/PCM buffers.
- `antares-app` owns windowing, input, camera transforms, GPU texture upload, and UI panels. It never mutates `GameState` fields directly — all game actions go through `GameState::apply_command`.

## 2. Typed IDs & Deterministic State (`antares-sim`)

To avoid Rust borrow-checker friction on game-object graphs and keep serialization clean, all entities are addressed by small `Copy` newtype handles:

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct EmpireId(pub u32);
pub struct StarId(pub u32);
pub struct PlanetId(pub u32);
pub struct ColonyId(pub u32);
pub struct FleetId(pub u32);
pub struct ShipId(pub u32);
pub struct DesignId(pub u32);
```

- Entity tables live in `BTreeMap<Id, Entity>` (or dense `Vec` with monotonic `next_*_id: u32` counters) inside `GameState`.
- **Determinism rule:** Never iterate over a `HashMap` or `HashSet` in simulation logic. Always use `BTreeMap`, `BTreeSet`, or sorted `Vec` so turn resolution, AI, and RNG draws are 100% reproducible across runs and platforms.
- **Serializable PRNG:** `GameState` stores an explicit seedable, serializable PRNG (`SimRng`, e.g., `SplitMix64` or `ChaCha8` state serialized directly into JSON saves) so saving, reloading, and continuing produces bit-for-bit identical simulation outcomes to an uninterrupted run.

## 3. Data-Driven Content & Modding Model

All gameplay catalogs are loaded at startup into a `ContentRegistry` from TOML files:

1. **Pack 0 (`data/vanilla/`):** Ships with the repository. Contains structural IDs (`"automated_factory"`, `"colony_ship"`, `"terran"`), numeric stats, costs, effects, and short functional labels. Contains **no** copied MicroProse prose/lore.
2. **User Mods (M8, designed for from M1):** Additional directories layered on top of Pack 0 in load order. Entries with an existing `id` override Pack 0; entries with a new `id` extend the catalog.

Every content reference inside `GameState` uses stable string IDs (e.g., `building_id: String`, `tech_id: String`, `race_id: String`) or validated typed string wrappers (`ContentId`), never fragile raw array indices that break when a mod inserts an item.

## 4. Command & Event Boundary

All state mutations flow through a single entry point:

```rust
pub fn apply_command(
    &mut self,
    content: &ContentRegistry,
    empire: EmpireId,
    cmd: PlayerCommand,
) -> Result<Vec<TurnEvent>, CommandError>
```

- Invalid commands leave `GameState` unchanged and return a descriptive `CommandError`.
- Valid commands mutate state deterministically and return structured `TurnEvent`s (explored star, colony founded, building completed, ship built, tech researched, fleet arrived) that both the UI event log and automated tests inspect.

## 5. Asset Pipeline (`antares-assets`)

- **Discovery order:**
  1. Explicit `--data-dir <path>` CLI argument
  2. `ANTARES_DATA_DIR` environment variable
  3. Standard Steam libraries under `~/.local/share/Steam`, `~/.steam/steam`, or `~/Library/Application Support/Steam`. The Linux install stores its archives in `data/`. The Mac install stores them in the app bundle's Boxer `C.harddisk/` directory.

An explicit path takes precedence over the environment and autodetection. Startup requires the M1 archives and reports the path and failing entry when decoding fails.
- **Read-only guarantee:** Files are opened read-only only; nothing is ever written into the user's installation directory.
- **Format independence:** `antares-assets` exposes decoded `RgbaImage { width: u32, height: u32, pixels: Vec<u8> }` textures keyed by semantic domain enums (`StarVisual`, `PlanetVisual`, `ShipIcon`, `Backdrop`). Future mod packs can supply PNGs through the exact same `AssetAtlas` interface without changing UI code.

## 6. Interactive Client (`antares-app`)

- Built on **`eframe` / `egui`** (native Wayland & X11 support, instant widescreen/4K responsiveness, crisp tables/drawers/modals/tooltips for 4X management).
- **Galaxy Map & Tactical Grid:** Rendered directly onto a full-viewport `egui::Painter` canvas using GPU-uploaded `egui::TextureHandle`s from `AssetAtlas`, with floating-point pan and zoom. The strategic map draws the remastered instrument tower beside its play field and opens overlays for fleet selection, orbital inspection, and turn reports. Colony and production management have dedicated screens. Construction edits stay in a local draft until the player confirms the queue through `apply_command`.
- **Remaster controls on main:** The shared pressure key keeps its egui ID and hit rectangle fixed while a registered series of Blender renders shows cap travel and backlighting. Hover adds a stationary silver reflection to the cap beneath the engraving, fading in over 80 ms and out over 55 ms. Pressing the key depresses the cap and lights the legend amber. Run `python art/command-deck/reflections.py` after changing the source renders to rebuild the reflection atlas. Screens own their layout and dispatch the resulting response. The galaxy deck keeps its six keys at one pitch and extends the outer housing. Its ultrawide variant uses the rendered sill silhouette for map input. The production workstation uses the same interaction with a blank metal switch, live captions, and latched queue options. Its two offer lists absorb extra width while the preview, queue and switch bank keep their proportions.
- **Galaxy turn roller.** The steel shaft indexes between Research, Production, and End Turn. Multiple idle colonies share one production engraving. Rebuild its texture atlas with `python art/command-deck/roller.py` using NumPy and Pillow. The map draws a steady light underneath an orderable player fleet using the simulation’s movement, mission, and communication rules.
- **Interface lettering.** The desktop client bundles Chakra Petch Bold for display headings and Barlow Semi Condensed for readouts and prose. Inline values, editable text and mod-supplied names use the same fallback chain as the measured panel labels. The reusable key painter uses the Antares Engraved capitals, a dark groove at rest and amber illumination under pressure. Close has dedicated optical sizes. Keep a short visible caption separate from the action’s full tooltip and retain pictograms on directional controls. The font notices are in `crates/antares-app/assets/fonts/`. To regenerate the key capitals, run `uv run --with shapely --with fonttools python art/lettering/engraved.py`. Regenerate the Close optical sizes with `uv run --with numpy --with scipy --with pillow python art/lettering/close.py`.
- **Chrome authoring:** Edit `art/command-deck/command-deck.blend` and run `python art/command-deck/export.py` with Pillow installed and Blender on PATH. The export packs both housings, four registered switch positions, into the command-deck atlas and exports the blank switch separately. The embedded atlas contains Antares artwork. For the strategic perimeter, Game key and instrument tower, run `python art/galaxy-console/export.py`. Its Blender master packs five clean paintings. The exporter lights them through the modeled glass and uses the command deck material library for the frame. The client draws live values with egui lettering. The system inspector, exploration report, settlement selector and orbital targeting window share a cast housing rendered with `blender -b --python-exit-code 1 -P art/galaxy-console/orbital.py`. The client draws live legends, orbital tracks and targeting brackets. Orbital worlds use painted surface maps on a shared hemisphere mesh. Each turns once in ten seconds of presentation time, with light directed toward the system sun. Asteroid belts draw seeded orbits from a shared atlas of painted fragments. Each spectral sun plays a ten-second sequence of painted frames. Suns, belts, and planets share a presentation clock that freezes in place when Animations is off. Installed planet silhouettes supply the display sizes, and installed art supplies ownership flags and fleet markers.
- **Future visual upgrades (Post-1.0):** `eframe`'s `wgpu` backend allows inserting custom GPU shader paint callbacks directly into tactical combat viewports without replacing the strategic UI.

## 7. Save Format

- Versioned, human-readable JSON (`SaveFile { save_version: u32, content_pack_ids: Vec<String>, state: GameState }`).
- Stored in a user-writable directory (default `./saves/` during development, or explicit `--save` / file picker path). Never touches DOS `.GAM` files.
