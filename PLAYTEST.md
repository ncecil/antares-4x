# Antares — Playtest Guide

This file tracks what is currently playable in Antares and how to launch and test the latest milestone.

## Milestone Status

| Milestone | Status | Playable Summary |
| --- | --- | --- |
| **M1 — Playable Widescreen Core Loop** | Ready for Playtest | Scout from the galaxy console, inspect fleets and orbits, manage a colony on its surface, queue construction and follow turn reports. |
| **M2 — Full Colony Economy & Population** | Planned | Climates, gravity, richness, freighters, morale, pollution, tax, full buildings, colony view. |
| **M3 — Tech Tree, Ship Designer & Refit** | Planned | Full 8-field tech tree, ship designer, custom loadouts, upgrades & refits. |
| **M4 — Tactical Space Combat & Invasion** | Planned | Widescreen tactical grid, weapons/shields/specials, bombardment, ground invasion, auto-resolve. |
| **M5 — AI Opponents & Empire Management** | Planned | Strategic AI opponents + Colonies/Planets/Fleets/Info/Turn Summary screens. |
| **M6 — Diplomacy, Espionage & Leaders** | Planned | Audience screen, treaties, deals, spying/sabotage, ship & colony leaders. |
| **M7 — Events, Antarans, Council & Audio** | Planned | Galactic events, Orion Guardian, Antarans, Galactic Council, victory screens, LBX audio. |
| **M8 — 1.0 Polish, Modding SDK & Playthrough** | Planned | Mod loader + example expansion mod, New Game / Custom Race wizard, 1.0 playthrough sign-off. |

## Launch

Install Master of Orion II, then launch Antares from the repository root.

```bash
cargo run -p antares-app
```

Antares checks the original LBX archives before opening a window. Use `--data-dir` or `ANTARES_DATA_DIR` for a custom Steam or GOG location. Examples follow.

```bash
cargo run -p antares-app -- --data-dir "$HOME/.local/share/Steam/steamapps/common/Master of Orion 2/data"
cargo run -p antares-app -- --save saves/quicksave.json
```

**Save**, **Load**, and the title screen’s **Load Save** use `saves/quicksave.json` relative to the launch directory. Save your campaign before choosing **New Game**.

## Map controls

| Input | Action |
| --- | --- |
| Left-click a star or fleet marker | Open the orbital window or fleet panel over the map. Click a planet to select it or a ship portrait to inspect it. |
| Right-click a star with a friendly fleet selected | Set course. You can also left-click the destination and choose **Move fleet here**. The dashed fuel boundary extends from your colonies. |
| Middle-drag, WASD or arrow keys | Pan. Right-drag also pans when a friendly fleet is unselected. |
| Wheel, +, −, or the deck’s zoom buttons | Zoom. The wheel keeps the point under the cursor in place. |
| Home or Fit | Fit the galaxy to the viewport. |
| R or Research | Choose research. |
| Space, Enter or Turn | End the turn from the map. |
| Escape | Close the current panel or discard the construction draft. |

## Milestone 1 playtest · about 10 minutes

Start a **new** Small galaxy with **4 empires**, **Human**, and seed **42**. Existing saves keep the star names they were created with.

1. Inspect the nebulae and stars around Sol. Zoom in over a star with the wheel, then use **Fit**. Select the scout marker at Sol, click a portrait, and read the fleet’s range. The scouts sit centered in separate bays. The colony ship fills more of its bay and stays inside the frame. Right-click the nearby blue-white system to the northeast, about 2.1 pc away.
2. End the turn. Open the arrival report to inspect the scouts. Click the destination star to see five orbits. Select orbit 1, a Tiny UltraRich Terran world. Close the window, send the colony ship from Sol to the same star, and advance until it arrives.
3. In the orbital window select orbit 1 and **Colonize planet**. Click the founding report to open the new colony. Use **Change**, select **Marine Barracks**, **Add to build list**, then **OK**. With one farmer the project awaits industry. Press **Workers +** and check that production rises to **8 PP/turn** and the estimate becomes **8 turns** under M1’s gross-industry rule. The original deducts pollution from worker output. With an empty build list, idle turns earn no new PP. Change shows how much prior work is credited to a project.
4. Return to the map. Select the scouts and check the fuel boundary around both colonies. Advance eight turns. Quiet turns leave the map available. Click the barracks completion report to return to the colony and find its new structure.
5. Use **Home colony** to open Sol. Assign another scientist, open **Change**, add a Scout, and **Cancel**. Reopen **Change** and verify the draft was discarded. Add the Scout again and confirm with **OK**. Open **Research** from the map. Check the stored RP after idle turns, then choose **Automated Factories**. The first possible breakthrough and its chance depend on current science output.
6. **Save**, note the stardate and current projects, advance a turn, and **Load**. Verify those values and continue playing. Try a larger new galaxy and resize the window to check framing, zoom, and text readability.

The [six original screen references](.local/references/moo2/strategic-sequence.jpg) show the visual targets for the playthrough.
