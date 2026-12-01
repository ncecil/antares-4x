# Antares 4X

An open-source Rust engine and widescreen remaster for *Master of Orion II: Battle at Antares*.

Antares 4X replaces the original engine with a new simulation and native desktop client while reading the original art, audio, and text read-only from your own Steam or GOG copy of *Master of Orion II*.

## Remaster WIP Comparisons

Each comparison shows the original *Master of Orion II* on the left and the Antares `main` branch on the right.

**Galaxy command deck.** The full galaxy maps give way to a close-up as the pointer hovers over Fleets and presses the button.

![Full galaxy maps followed by a close-up of the Fleets button being pressed in both games](https://github.com/ncecil/antares-4x/releases/download/remaster-ui-gallery/galaxy-command-deck.gif)

**Opening a star system.** Watch the system window open on both sides, then watch the planet information appear as the pointer moves over a world.

![Both games open a system and reveal a planet’s information on hover](https://github.com/ncecil/antares-4x/releases/download/remaster-ui-gallery/orbital-open-hover.gif)

**Orbital view detail.** A still of Dilfim in the original sits alongside a recording of Mentar in Antares.

![Original Dilfim system window beside the animated Antares orbital view of Mentar](https://github.com/ncecil/antares-4x/releases/download/remaster-ui-gallery/orbital-view.gif)

## Status

The single-player campaign is playable end to end on Linux and macOS and still in active development.

Implemented systems include:
- Galaxy generation, star map navigation, exploration, and colonization
- Full colony economy: climates, gravity, minerals, multi-species population, freighters, morale, pollution, tax, buyouts, and buildings
- Eight-discipline tech tree, ship designer, and fleet refit
- Turn-based tactical space combat, star bases, orbital bombardment, boarding, and ground invasion
- AI empires, empire overview screens, diplomacy, treaties, espionage, and ship/colony leaders
- Random events, space monsters, the Orion Guardian, Antaran raids, Galactic Council elections, and victory/score screens
- Original LBX sprite, palette, audio, and movie playback, deterministic versioned JSON saves, and TOML data packs

## Branches

| Branch | Purpose |
| --- | --- |
| [`main`](https://github.com/ncecil/antares-4x/tree/main) | Default branch for the evolving remaster: widescreen layout, remastered console and celestial art, larger galaxies, and deliberate UI or balance changes. |
| [`faithful`](https://github.com/ncecil/antares-4x/tree/faithful) | Tracks the original *Master of Orion II* rules, controls, timing, and presentation as closely as possible. |

Both branches split from [`faithful-baseline`](https://github.com/ncecil/antares-4x/tree/faithful-baseline). Fidelity fixes land on `faithful` and get cherry-picked to `main` where they fit. When opening an issue about behavior, note which branch you ran.

[Watch the original and `faithful` open a star system and inspect a planet side by side.](https://github.com/ncecil/antares-4x/tree/faithful#opening-a-star-system)

## Build and run

Requires a current [stable Rust](https://rust-lang.org/tools/install/) toolchain and an installed Steam or GOG copy of *Master of Orion II* (read-only; never modified).

### Prerequisites

- **Linux:** `pkg-config` and ALSA development headers (for `rodio` audio); `ffmpeg` on `PATH` for intro and campaign movies.
- **macOS:** Apple Command Line Tools (`xcode-select --install`); `brew install ffmpeg` for movies. Audio uses Core Audio and builds natively on Apple Silicon.

### Build

```bash
repo="$PWD"
cargo build --locked --release -p antares-app
app="$repo/target/release/antares-app"

mkdir -p "$HOME/antares-games"
cd "$HOME/antares-games"
"$app"
```

If you package the client as a macOS `.app`, copy [Antares4X.icns](crates/antares-app/assets/Antares4X.icns) into `Contents/Resources` and set `CFBundleIconFile` to `Antares4X.icns` in `Contents/Info.plist` before signing. Finder and pinned Dock items then show the game icon even when the client is closed.

### Game data

- **Steam (automatic):** Checks the default Linux and macOS Steam libraries automatically, including Steam's `Master Of Orion 2.app` bundle on macOS.
- **Custom Steam library or GOG:** Pick the game folder, `Master Of Orion 2.app`, or the directory containing `FONTS.LBX` in the launch window—or set `ANTARES_DATA_DIR` / pass `--data-dir`:

```bash
"$app" --data-dir "/path/to/Master of Orion 2/data"
```

### Saves, controls & platform notes

- **Saves:** Stored under `saves/` in the current working directory (`saves/quicksave.json` for quicksave).
- **Profile & Hall of Fame:** Stored in `$XDG_DATA_HOME/antares` (default `~/.local/share/antares`); override with `ANTARES_PROFILE_DIR`.
- **Shortcuts:** Press **Alt+F10** (**Option+F10** on macOS) for audio controls. Press **Shift+F12** to save a typed playtest note (hold **Fn** on macOS keyboards using media keys).
- **Steam Mac edition:** Ships an incomplete Trilarian speech animation, so diplomacy automatically falls back to the installed still portrait for Trilarian speakers.

## Modding

Vanilla game tables live in [`data/vanilla/`](data/vanilla/) as TOML and are embedded at build time. Mods are directories containing a `pack.toml` and any catalog overrides or additions.

The repo includes an example pack, [`mods/heliograph`](mods/heliograph/), which adds a playable species, a new research branch, a building, and a 144-star / 18-empire galaxy preset:

```bash
"$app" validate --pack "$repo/mods/heliograph"
"$app" --pack "$repo/mods/heliograph"
"$app" --pack "$repo/mods/heliograph" --save "$PWD/saves/quicksave.json"
```

You can also enable packs from **Packs…** on the New Game screen (scans `./mods` or `ANTARES_MOD_DIR`). See [`mods/README.md`](mods/README.md) for the pack format and load-order rules.

## Project layout

- `crates/antares-sim` — headless, deterministic simulation, content schema, and JSON save/load (no graphics or install dependencies)
- `crates/antares-assets` — read-only LBX archive, sprite, palette, font, and audio decoders
- `crates/antares-app` — native desktop client (`eframe`/`egui`)
- `data/vanilla` — embedded Pack 0 rules and numeric tables (no copied game prose or lore)
- `art/` — Blender source files and export scripts for remastered UI and celestial assets

Further reading:
- [Playtest guide](PLAYTEST.md) — controls, test scenarios, and known gaps
- [Architecture](docs/architecture.md) — crate boundaries, determinism, and command model
- [Game design](docs/game-design.md) — campaign rules and worked comparisons
- [Roadmap](docs/roadmap.md) — milestone status through 1.0

## Licensing

- **Code, tools, and rule/pack definitions:** dual-licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your option.
- **Project-authored documentation and artwork** (including `docs/`, `art/`, `crates/antares-app/art/`, `crates/antares-app/assets/`, and `mods/heliograph/aerial.png`): licensed under [CC BY 4.0](LICENSE-CC-BY-4.0).
- **Bundled third-party fonts:**
  - Barlow Semi Condensed — SIL Open Font License 1.1 ([license](crates/antares-app/assets/fonts/barlowsemicondensed-OFL.txt))
  - Chakra Petch — SIL Open Font License 1.1 ([license](crates/antares-app/assets/fonts/chakrapetch-OFL.txt))
  - Liberation / Arimo / Tinos / Cousine (used in Blender command-deck source files) — SIL Open Font License 1.1 ([license](art/command-deck/FONT-LICENSE.txt))
- **Rust crate dependencies:** governed by their respective licenses (see `Cargo.lock`).

Antares 4X is an independent, unofficial fan project and is not affiliated with or endorsed by the creators or rights holders of *Master of Orion II*. No original game assets, executables, or copyrighted text are distributed in this repository; all original *Master of Orion II* art, text, and audio loaded at runtime remain the property of their respective rights holders.
