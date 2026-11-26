# Antares

An open-source, data-driven, widescreen remaster engine for **Master of Orion II**, written in Rust.

Antares loads original artwork, palettes, and audio read-only from your legally owned Master of Orion II installation (Steam/GOG) while running on a modern simulation core with native widescreen UI, larger galaxies, improved AI, and first-class modding support. The desktop client requires a readable installation with the original LBX files.

> **Disclaimer:** Antares is an independent open-source engine project and is not affiliated with, endorsed by, or sponsored by Wargaming, MicroProse, or the owners of the Master of Orion trademark. No copyrighted game assets, binaries, or text are included in this repository; a legally owned copy of Master of Orion II is required to play.

## Development branches

`main` is the default branch for the evolving Antares remaster. `faithful` targets the gameplay, presentation, and player-facing behavior of the original Master of Orion II. The `faithful-baseline` tag marks the playable build where the branches split.

Target parity fixes at `faithful` and bring individual fixes to `main` when they fit its design. Develop deliberate departures on `main`.

## Build and play

From your checkout, build the desktop client. Set the checkout path before changing directories. The working directory holds your quicksave at `saves/quicksave.json`.

```bash
repo="$PWD"
cargo build --release -p antares-app
app="$repo/target/release/antares-app"
mkdir -p "$HOME/antares-games"
cd "$HOME/antares-games"
"$app"
```

Antares detects the standard Linux Steam installation. For GOG or another Steam library, enter its directory in the launch window, set `ANTARES_DATA_DIR`, or pass `--data-dir "/path/to/Master of Orion 2/data"`. A successful selection in the window is remembered in your local profile. Ending movies use `ffmpeg` on PATH. F10 opens music and sound controls.

Vanilla rules are embedded in the binary. Start the Heliograph expansion or reopen its campaign with these commands from the same working directory.

```bash
"$app" validate --pack "$repo/mods/heliograph"
"$app" --pack "$repo/mods/heliograph"
"$app" --pack "$repo/mods/heliograph" --save "$PWD/saves/quicksave.json"
```

New Game's **Packs…** picker reads `./mods` or `ANTARES_MOD_DIR` and accepts paths to other pack directories. The profile defaults to `$XDG_DATA_HOME/antares` or `~/.local/share/antares`. Set `ANTARES_PROFILE_DIR` to isolate the Hall, remembered race, installation path and audio settings. The [pack author guide](mods/README.md) covers precedence and save compatibility.

Start with the [whole-game design](docs/game-design.md) for the original campaign rules, player decisions and worked comparisons. See [PLAYTEST.md](PLAYTEST.md) for current playable features and milestone status, [docs/roadmap.md](docs/roadmap.md) for the 1.0 plan, and [docs/architecture.md](docs/architecture.md) for codebase structure.
