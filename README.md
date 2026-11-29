# Antares 4X

Antares 4X is an independent Rust engine for *Master of Orion II: Battle at Antares*. The `faithful` branch recreates the original game, and `main` develops the evolving remaster.

To play, bring a Steam or GOG copy of the original game. The desktop client reads its art, text, and audio from your installation and runs the campaign on a new simulation.

## Why rebuild Master of Orion II?

Move one colonist from research to industry and a ship can leave port a turn earlier. Whether that was a good trade might only become clear when a rival fleet arrives. Those connections between colony management, ship design, and tactical combat are what we want to preserve. Rebuilding the rules in Rust lets us replay a decision from a save, compare the outcome with the original, and fix a discrepancy where it starts.

We also want room to experiment. What happens to scouting and diplomacy when a galaxy holds more than eight empires? What could a ship designer do with a widescreen display? Keeping two playable branches lets us explore those questions while players and contributors can still choose the original experience as their target.

## Which branch should I use?

| Branch | What belongs there |
| --- | --- |
| [`faithful`](https://github.com/ncecil/antares-4x/tree/faithful) | The goal is a 1:1 match for what a player sees, hears, and can do in the original. Use this branch to report or fix differences in rules, controls, timing, and presentation. |
| [`main`](https://github.com/ncecil/antares-4x/tree/main) | The default branch for the evolving remaster. This is where we can deliberately change the interface, game balance, or rules and try new ideas. |

Both branches are playable and still under development. The [`faithful-baseline` tag](https://github.com/ncecil/antares-4x/tree/faithful-baseline) marks their shared starting build. Fidelity work continues on `faithful`, and individual fixes can carry over to `main`. When reporting a difference, include the branch you played, what you did, and what happened.

## Build and play on Linux

From the repository root, use a current stable Rust toolchain to build the client. On Linux, the audio backend needs `pkg-config` and the ALSA development files at build time. The client uses `ffmpeg` for movie playback.

```bash
repo="$PWD"
cargo build --locked --release -p antares-app
app="$repo/target/release/antares-app"
mkdir -p "$HOME/antares-games"
cd "$HOME/antares-games"
"$app"
```

Antares 4X detects the standard Linux Steam installation. For GOG or a different Steam library, choose the data directory in the launch window, set `ANTARES_DATA_DIR`, or pass `--data-dir "/path/to/Master of Orion 2/data"`. Antares 4X reads the installation without modifying it. Your quicksave lives in `saves/quicksave.json` under the directory you launched from. **Alt+F10** opens the audio controls.

## Try a mod

The vanilla rules are built into the client. The included Heliograph pack adds a playable species, a research path, and a 144-star galaxy preset. From the same shell, validate the pack, start a game with it, or reopen a quicksave made with it.

```bash
"$app" validate --pack "$repo/mods/heliograph"
"$app" --pack "$repo/mods/heliograph"
"$app" --pack "$repo/mods/heliograph" --save "$PWD/saves/quicksave.json"
```

The **Packs…** picker in New Game reads `./mods` or `ANTARES_MOD_DIR` and also accepts a pack directory directly. Set `ANTARES_PROFILE_DIR` to use a separate profile for playtesting. By default, preferences and the Hall of Fame live in `$XDG_DATA_HOME/antares` or `~/.local/share/antares`. [Pack author guide](mods/README.md)

## Explore the project

- [Progress media](media/README.md) for making side-by-side screenshots and GIFs of Antares and the original game.
- [Playtest guide](PLAYTEST.md) for controls, playable features, and known gaps.
- [Game design](docs/game-design.md) for the campaign rules and worked comparisons with the original.
- [Architecture](docs/architecture.md) for the simulation, asset reader, and desktop client.
- [Roadmap](docs/roadmap.md) for the work toward 1.0.

## Licensing

- **Code and rules.** You may use the project’s source code, tools, and project-authored rule and pack definitions under either the MIT License or the Apache License, Version 2.0. [MIT](LICENSE-MIT) · [Apache 2.0](LICENSE-APACHE)
- **Documentation and artwork.** The project licenses the rights it holds in its documentation and artwork under Creative Commons Attribution 4.0 International. When reusing these materials, credit the Antares 4X contributors, link to the project and license, retain any supplied credits, and indicate any changes. [CC BY 4.0](LICENSE-CC-BY-4.0)
- **Third-party materials.** Individual notices govern third-party components such as dependencies and bundled fonts. The original *Master of Orion II* game, including the art, text, and audio loaded from your installation, remains the property of its respective rights holders.

Antares 4X is an unofficial fan project developed independently of the creators and rights holders of *Master of Orion II*.
