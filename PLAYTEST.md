# Antares — Playtest Guide

This file tracks what is currently playable in Antares and how to launch and test the latest milestone.

## Milestone Status

| Milestone | Status | Playable Summary |
| --- | --- | --- |
| **M1 — Playable Widescreen Core Loop** | In Progress | Workspace scaffold ready; M1 tickets (`COR-1545`, `COR-1546`, `COR-1547`) queued. |
| **M2 — Full Colony Economy & Population** | Planned | Climates, gravity, richness, freighters, morale, pollution, tax, full buildings, colony view. |
| **M3 — Tech Tree, Ship Designer & Refit** | Planned | Full 8-field tech tree, ship designer, custom loadouts, upgrades & refits. |
| **M4 — Tactical Space Combat & Invasion** | Planned | Widescreen tactical grid, weapons/shields/specials, bombardment, ground invasion, auto-resolve. |
| **M5 — AI Opponents & Empire Management** | Planned | Strategic AI opponents + Colonies/Planets/Fleets/Info/Turn Summary screens. |
| **M6 — Diplomacy, Espionage & Leaders** | Planned | Audience screen, treaties, deals, spying/sabotage, ship & colony leaders. |
| **M7 — Events, Antarans, Council & Audio** | Planned | Galactic events, Orion Guardian, Antarans, Galactic Council, victory screens, LBX audio. |
| **M8 — 1.0 Polish, Modding SDK & Playthrough** | Planned | Mod loader + example expansion mod, New Game / Custom Race wizard, 1.0 playthrough sign-off. |

## How to Run

Once Milestone 1 (`COR-1547`) lands:

```bash
# With automatic Steam MOO2 LBX detection
cargo run -p antares-app

# Procedural fallback mode (no MOO2 files needed)
cargo run -p antares-app -- --procedural-only
```

## Current Playtest Checklist (M1 — Pending M1.3)

- [ ] Launch client in widescreen; verify Steam LBX star/planet sprites load (and verify `--procedural-only` fallback).
- [ ] Start a New Game (try Medium and Large galaxy presets).
- [ ] Pan and zoom smoothly across the star map; inspect systems and planets.
- [ ] Send starting Scout to an unexplored star and watch fog-of-war reveal on arrival.
- [ ] Send starting Colony Ship to a habitable planet and establish a second colony.
- [ ] Reallocate colony population (Farmers / Workers / Scientists), queue a building and a ship, and select a research tech.
- [ ] Advance several turns; verify production completes, ships spawn in orbit, and tech unlocks.
- [ ] Save to JSON, reload the save, and verify continued play works cleanly.
