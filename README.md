# Antares 4X

An open-source Rust engine and widescreen remaster for *Master of Orion II: Battle at Antares*.

Antares 4X replaces the original engine with a new simulation and native desktop client while reading the original art, audio, and text read-only from your own Steam or GOG copy of *Master of Orion II*.

## Status

The single-player campaign is playable end to end on Linux and still in active development.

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

## Build and run

Requires a current stable Rust toolchain and an installed Steam or GOG copy of *Master of Orion II*.

On macOS, install Apple's Command Line Tools (`xcode-select --install`) and [stable Rust](https://rust-lang.org/tools/install/). For intro and campaign movies, install FFmpeg with `brew install ffmpeg`. Game audio uses Core Audio. The commands below build a native executable on Apple Silicon.

Linux build/runtime dependencies:
- `pkg-config` and ALSA development headers (for `rodio` audio)
- `ffmpeg` on `PATH` (for movie playback)

```bash
repo="$PWD"
cargo build --locked --release -p antares-app
app="$repo/target/release/antares-app"

mkdir -p "$HOME/antares-games"
cd "$HOME/antares-games"
"$app"
```

The client checks the default Linux and macOS Steam libraries automatically. On macOS it reads the LBX files inside Steam's `Master Of Orion 2.app`. For another library, enter the game folder or that app's path in the launch window. For GOG, select the directory containing `FONTS.LBX`. You can also set `ANTARES_DATA_DIR` or pass:

```bash
"$app" --data-dir "/path/to/Master of Orion 2/data"
```

The original game directory is only ever read, never modified. Saves live under `saves/` in your current working directory (`saves/quicksave.json` for quicksave), and preferences/Hall of Fame live in `$XDG_DATA_HOME/antares` (or `~/.local/share/antares`). Override the profile directory with `ANTARES_PROFILE_DIR`. Press **Alt+F10** in-game for audio controls.

The Steam Mac edition has an incomplete Trilarian speech animation. Diplomacy uses the installed still portrait for that speaker. For playtest feedback on macOS, use **Shift+F12** for a typed note (hold **Fn** if your keyboard uses media keys).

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
