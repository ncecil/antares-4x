# Antares — Playtest Guide

This file tracks what is currently playable in Antares and how to launch and test the latest milestone.

## Milestone Status

| Milestone | Status | Playable Summary |
| --- | --- | --- |
| **M1 — Playable Widescreen Core Loop** | Ready for Playtest | Scout, colonize, manage jobs and production, research, and save or reload on the widescreen galaxy map. |
| **M2 — Full Colony Economy & Population** | Planned | Climates, gravity, richness, freighters, morale, pollution, tax, full buildings, colony view. |
| **M3 — Tech Tree, Ship Designer & Refit** | Planned | Full 8-field tech tree, ship designer, custom loadouts, upgrades & refits. |
| **M4 — Tactical Space Combat & Invasion** | Planned | Widescreen tactical grid, weapons/shields/specials, bombardment, ground invasion, auto-resolve. |
| **M5 — AI Opponents & Empire Management** | Planned | Strategic AI opponents + Colonies/Planets/Fleets/Info/Turn Summary screens. |
| **M6 — Diplomacy, Espionage & Leaders** | Planned | Audience screen, treaties, deals, spying/sabotage, ship & colony leaders. |
| **M7 — Events, Antarans, Council & Audio** | Planned | Galactic events, Orion Guardian, Antarans, Galactic Council, victory screens, LBX audio. |
| **M8 — 1.0 Polish, Modding SDK & Playthrough** | Planned | Mod loader + example expansion mod, New Game / Custom Race wizard, 1.0 playthrough sign-off. |

## Launch

From the repository root, run either mode:

```bash
cargo run -p antares-app
cargo run -p antares-app -- --procedural-only
```

The title card and in-game HUD show **LBX** when the installed palette is active. Missing individual images use generated art. To choose an install or open a saved campaign directly, run:

```bash
cargo run -p antares-app -- --data-dir "$HOME/.local/share/Steam/steamapps/common/Master of Orion 2/data"
cargo run -p antares-app -- --save saves/quicksave.json
```

**Save**, **Load**, and the title screen’s **Load Save** use `saves/quicksave.json` relative to the launch directory. Save your campaign before choosing **New Game**.

## Map controls

| Input | Action |
| --- | --- |
| Left-click a star or fleet marker | Inspect the system or fleet. The inspector also lists orbiting fleets by ship name. |
| Right-click a star with a friendly fleet selected | Set course. Alternatively, select the star and use the fleet’s **Move to** button. |
| Middle-drag, WASD, or arrow keys | Pan. Right-drag also pans when a friendly fleet is unselected. |
| Wheel, +, − | Zoom. The wheel keeps the point under the cursor in place. |
| Home | Fit the galaxy to the viewport. |
| R | Open research. Escape closes the picker. |
| Space or Enter | End the turn. |
| Click a linked turn report | Inspect and center its system. |

## Milestone 1 playtest · about 10 minutes

- [ ] Launch with Steam detection. Choose **Small**, **4 empires**, **Human**, and seed **42** for this route. Start a game and inspect the home colony at **Sable Reach**.
- [ ] Pan, zoom over a star near the edge, and press **Home**. Select the two-scout fleet. Try **Hazel Crown** outside the dashed fuel range, then order the fleet to nearby **Jasper Cross**. Advance a turn and inspect the newly revealed planets.
- [ ] Select the colony ship at Sable Reach, send it to Jasper Cross, and advance until it arrives. Colonize the **Gaia planet in orbit 4**. Check that the ship is consumed and click the founding report to center the new colony. Select the scouts again and check the expanded fuel boundary. It follows the two colony systems as the scouts move.
- [ ] At Sable Reach, increase Scientists by one. Verify the allocation changes from **4 / 3 / 1** to **4 / 2 / 2**, with **6 RP/turn**. Queue a Scout, open research with **R**, and choose **Automated Factories**.
- [ ] Advance until the scout launches and the tech completes. Add the newly available **Automated Factory** at Sable Reach. Advance until it appears under Buildings and production increases.
- [ ] **Save** and note the turn, treasury, and colonies. Advance twice, **Load**, compare those values, then advance again.
- [ ] At a newly settled Terran world with a single farmer, queue Marine Barracks. Check the growth estimate, then press **Workers +** to trade local food for industry, or wait for growth to supply a worker.
- [ ] Relaunch with **--procedural-only** and start a Medium or Large galaxy. Check the stars, planet thumbnails, and fleet markers, then resize the window and try the map controls.
