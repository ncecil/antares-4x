# Antares — Playtest Guide

This file tracks what is currently playable in Antares and how to launch and test the latest milestone.

## Milestone Status

| Milestone | Status | Playable Summary |
| --- | --- | --- |
| **M1 — Playable Widescreen Core Loop** | Ready for Playtest | Scout from the galaxy console, inspect fleets and orbits, manage a colony on its surface, queue construction and follow turn reports. |
| **M2 — Full Colony Economy & Population** | Ready for human playtest | Feed a frontier, transport a resident, fund construction, develop a planet and manage an empire from the Colonies screen. |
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

## Milestone 2 playtest · about 10 minutes

From the repository root, generate both checkpoints once. This plays two seeded games through normal commands and writes the saves under `saves/m2/`. Run it again to restore the original positions. The checkpoint generator uses the headless system names. Starting the same seeds in the desktop client uses your installed star names.

```bash
cargo run -p antares-sim --example m2_playtest -- saves/m2
```

### Frontier · about six minutes

```bash
cargo run -p antares-app -- --save saves/m2/frontier.json
```

1. Click **2 colonies** on the right rail. On turn 41, Pollux 1 exports five food to Caph 4 using all five freighters. Caph 4 has five workers, 11 spendable PP per turn and **11/60 PP** stored toward a Hydroponic Farm. Open **Surface** to inspect gross production and cleanup. Move a worker to science, check the change to the Farm's five-turn estimate, then move the same resident back.
2. In **Colonies**, select Pollux 1's first scientist, **#7**. On Caph 4 click **Send selected resident here**. The trip takes **three turns**. Decline to keep food flowing, then reopen and confirm to try the other outcome. The five freighters now carry the scientist. Caph 4 has five unmet food despite the surplus at home. Go to **Galaxy → Save** to preserve this decision in transit.
3. Reopen the list and choose **Buy / sell** at Caph 4. The quote is **155 BC**, with **580 BC** in the treasury. Close the quote, reopen it and confirm. Cash drops to **425 BC** and the Farm shows **49 paid PP**. End the turn and click the Farm completion report. Hover the Farm on its terrain. Its two food cut the next shortage from five to three.
4. Continue to arrival. On this branch the second turn reports the loss of resident #37. On the third turn #7 arrives, three freighters carry food and two are free. Use **Galaxy → Load** to replay the in-transit decision. To try leaving the freighters on food duty, relaunch the original checkpoint. Buying the Farm on that branch reduces deliveries from five to three without the interruption.
5. To develop the region further, queue **Colony Base · orbit 2** at Pollux 1. Allow production to accumulate or buy the remaining work when affordable. After it founds **Pollux 2**, move the new resident to industry in **Colonies**. Click the treasury on the rail to reconcile the three colonies' income, building upkeep, food sales and freight charges.

### Developed empire · about four minutes

```bash
cargo run -p antares-app -- --save saves/m2/developed.json
```

1. Open **3 colonies** and sort by **Production**. Enter Naga 1 to inspect its orbital Star Base and ten ground buildings. **Auto Build · Sell…** lists each structure by name. Naga 2 is the former desert, now Gaia. Naga 5 was a gas giant and now supports a settlement with three fixed android specialties.
2. Before advancing, open Naga 1 at your display’s fullscreen resolution. Count **8 farmers, 8 workers and 2 scientists**. Each portrait, including the last in each row, should be fully visible between the metal dividers and centered vertically on its job label. Select the rightmost farmer and click **Worker**. Check for 7 farmers and 9 workers, then drag that resident back to **Farmer**. Resize the window smaller and check the portraits and selection outline again.
3. At Naga 1 the **Galactic Cybernet** has 31 stored and 219 paid PP. End the turn. The reports show the Cybernet completed and Auto Build selected a **Recyclotron**. Follow the report back to Naga 1. Compare its **91 RP** with the prior **68 RP**.
4. Switch off **Auto Build**. In **Change**, remove the Recyclotron, add a **Scout**, and confirm with **OK**. The stock carried forward covers its 40 PP. End the turn and open the launch report to return to the producing world. Resize the window and try the build list again.

### Reproduce from New Game

Launch `cargo run -p antares-app` for a fresh campaign. The frontier recipe uses **Small · 4 empires · Human · seed 4**. Research Hydroponic Farms, build a Freighter Fleet at home, send the initial colony ship to the reachable large Terran world's fourth orbit and put the new settlement on Housing. Keep enough farmers at home to export five food. At five residents put the frontier workforce in industry, queue its Farm and advance once.

The developed recipe uses **Small · 2 empires · Psilon · seed 24**. Settle the desert in the home system. Build a Lab, Factory and freighters, then earn Soil Enrichment, Terraforming and Gaia Transformation through the successive fields. Improve the desert twice, build an Artificial Planet in orbit five, settle it with a Colony Base and manufacture a worker, scientist and farmer there. The [checkpoint generator](crates/antares-sim/examples/m2_playtest.rs) contains the exact research, queue, purchase and labor decisions for both games.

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

1. Inspect the stars around Sol. Zoom over a star with the wheel and use **Fit**. Select the scouts and click a portrait to inspect range. Send them to a nearby system in range.
2. End turns until the arrival report. Inspect the surveyed orbits and choose an unoccupied rocky world. Send the colony ship and advance until it arrives.
3. Select the orbit and choose **Colonize planet**. Open the founding report, then **Change**. Add **Marine Barracks** and confirm with **OK**. Try a worker assignment and read gross PP, cleanup and spendable PP. For example, eight unmodified worker PP on a Tiny world require three cleanup, leaving five PP for construction and a twelve-turn estimate for 60 PP. Actual output depends on the site and its residents. Check the food account before ending the turn.
4. Return to the map and check the scouts' fuel boundary around both colonies. Keep the frontier fed, watch the current ETA and follow the barracks completion report back to its surface.
5. Use **Home colony** to open Sol. Assign a scientist, add a Scout in **Change**, then **Cancel**. Reopen **Change** to verify the draft was discarded. Add the Scout again and confirm with **OK**. Open **Research** on the map. Research **Reinforced Hull** in Advanced Engineering, then choose **Automated Factories** when the next Construction field opens. The chance of breakthrough depends on stored and current research.
6. **Save**, note the stardate and current projects, advance a turn, and **Load**. Verify those values and continue playing. Try a larger new galaxy and resize the window to check framing, zoom, and text readability.

The [six original screen references](.local/references/moo2/strategic-sequence.jpg) show the visual targets for the playthrough.
