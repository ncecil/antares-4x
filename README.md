# Antares

An open-source, data-driven, widescreen remaster engine for **Master of Orion II**, written in Rust.

Antares loads original artwork, palettes, and audio read-only from your legally owned Master of Orion II installation (Steam/GOG) while running on a modern simulation core with native widescreen UI, larger galaxies, improved AI, and first-class modding support. When no original installation is present, Antares falls back cleanly to procedural graphics for development and testing.

> **Disclaimer:** Antares is an independent open-source engine project and is not affiliated with, endorsed by, or sponsored by Wargaming, MicroProse, or the owners of the Master of Orion trademark. No copyrighted game assets, binaries, or text are included in this repository; a legally owned copy of Master of Orion II is required for original artwork and audio.

## Quick Start

```bash
# Run all unit and integration tests (no MOO2 install required)
cargo test --workspace

# Launch the interactive desktop client (auto-detects Steam Linux MOO2 data)
cargo run -p antares-app

# Launch with an explicit MOO2 data directory
cargo run -p antares-app -- --data-dir "/path/to/Master of Orion 2/data"

# Launch using procedural fallback graphics only
cargo run -p antares-app -- --procedural-only
```

See [PLAYTEST.md](PLAYTEST.md) for current playable features and milestone status, [docs/roadmap.md](docs/roadmap.md) for the 1.0 plan, and [docs/architecture.md](docs/architecture.md) for codebase structure.
