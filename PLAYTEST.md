# Antares 4X — Playtest Guide

This file tracks what is currently playable in Antares and how to launch and test the latest milestone.

## Remastered command deck and production switches (main)

Run `cargo run -p antares-app` from the repository and load or start a campaign. Hold **Fleets** until the cap is down and its lettering lights. Drag off before releasing, then click it normally. Try right-click help, Tab and Enter, and Space to advance a turn from the galaxy. Resize between compact, widescreen and ultrawide windows. The gaps between the six keys should stay even, and stars beside the lowered sill should respond to the wheel and selection.

Hold Game, drag off, then press it again and release inside to open the menu. Right-click a monitor for its help and left-click Treasury, Freighters or Research to open the corresponding view. Compare the displayed values before and after Turn. Check the date and readouts at the smallest window size.

Click a charted star. Drag the orbital viewer by its title, hover a planet to read its survey card, then right-click it for details. Click an owned world to enter its colony or a fleet in the tray to inspect its ships. Hold Close and drag off to cancel, then release inside to dismiss. Try an uncharted system and resize the window while it is open.

Visit an owned colony and open its production queue. Add an offer, toggle Repeat Build and cancel. Reopen the queue and confirm the draft was discarded. Try again with Accept and verify the queue and latched option persist.

## Tactical combat matches the original

Allow ten minutes for the Scout, mixed fleet and colony. Play with sound and ordinary animation speed. The milestone stays open for the side-by-side playtest. The original comparison clips, exact Scout maneuver and acceptance cases are in the [tactical specification](docs/specs/tactical-experience.md).

From the repository root, prepare a disposable profile and launch Nick’s two Scouts at Bussola. The feedback save is local to this machine. The generator below supplies the other encounters on a fresh checkout.

```bash
repo="$PWD"
battle_dir="$repo/.local/playtests/tactical-fidelity/earned"
export ANTARES_PROFILE_DIR="$repo/.local/playtests/tactical-fidelity/review-profile"
cargo run -p antares-sim --example m4_playtest -- "$battle_dir"
cargo run -p antares-sim --example tactical_comparisons -- "$battle_dir"
if test -f "$repo/saves/m7/portal-tactical.json"; then
    cargo run -p antares-sim --example tactical_comparisons -- "$battle_dir" "$repo/saves/m7"
fi
cargo build -p antares-app
app="$repo/target/debug/antares-app"
"$app" --save "$HOME/.local/share/antares/feedback/session-1795662123697-nsins0/note-019/campaign.json"
```

| Open next | What to try |
| --- | --- |
| **Bussola**, or `"$app" --save "$battle_dir/tactical.json"` for the Human fleet at Wazn | Press O. Turn on Grid and Legal Moves. Move four cells forward and two up with one click, then right-click due east. This costs seven points and then two on an ordinary Scout. W waits, D commits the ship, T ends the side’s turn. Pan on the reduced map. C returns to the actor. Hover an enemy and click to fire the eligible green banks. Compare the [Ecu maneuver](.local/references/tactical-ecu/move.png) and [laser exchange](.local/references/tactical-ecu/ecu-activation.mp4). |
| `"$app" --save "$battle_dir/mixed.json"` | Fly the Bulrathi battleship with two interceptor bays, two nuclear launchers and eight all-around lasers. Click a bank to put it on standby, click again to switch it off. Use S to Scan more than one target. A toggles Auto. Compare [Antares](.local/playtests/tactical-fidelity/mixed.mp4) with [the recompiled original](.local/references/tactical-fidelity/carrier.mp4). |
| `"$app" --save "$battle_dir/defense-warning.json"` | Play the Alkari defending Wazn. Acknowledge the incoming Human attack, locate the battlestation, inspect the planet and follow a volley out to the attacking fleet. Finish or interrupt Auto and inspect the combat report. Compare [Wazn](.local/playtests/tactical-fidelity/defense.mp4) with [Altair IV](.local/references/tactical-fidelity/altair.mp4). |
| `"$app" --save "$battle_dir/orbital.json"` | The Bulrathi have defeated the orbital at Alderamin II. Land eight marines from two transports, inspect the occupation and compare the listed transports with the surviving fleet. Reopen the same save to refrain or bombard. [Landing playback](.local/playtests/tactical-fidelity/armed-landing.mp4) |

To revisit a particular exchange, substitute one of these filenames in `"$app" --save "$battle_dir/FILENAME.json"`.

| Checkpoint | What it isolates |
| --- | --- |
| `scout-exchange`, `scout-in-range`, `scout-return` | The Phantos exchange re-staged at Wazn. Fly Vanguard eight cells right (12 → 4), locate the two Scouts and fire at the nearer one. Its armor stays intact as both lasers miss and Vanguard’s bank goes 2 → 0. Retreat Vanguard and Courier and inspect their return destination. [Laser exchange](.local/playtests/tactical-fidelity/scout-exchange.mp4) |
| `defensive-laser`, `defensive-laser-hit` | A second branch gives the opposing Scout a reserved laser and Vanguard an exposed hull. Right-click directly above Vanguard. The opponent fires during the turn and armor falls from four to two. This authored case uses a fixed roll. [Defensive hit](.local/playtests/tactical-fidelity/defensive-laser.mp4) |
| `carrier`, `carrier-launched`, `carrier-recovered` | A Bulrathi carrier and a durable unarmed cruiser. Spend one bay, follow four craft through four attack passes, then inspect the replenished bay in round seven. Both ships survive. The generator replays every command after loading the in-flight save. [Recovery footage](.local/playtests/tactical-fidelity/carrier-recovery.mp4) |
| `opposed`, `opposed-in-flight`, `opposed-final-shot`, `opposed-return` | Two rival carriers launch wings. The Bulrathi hold their Converter until losses in flight, then destroy the opposing carrier in round three. Try a different firing order from the opening or play the recorded final shot and inspect who comes home. [Final exchange](.local/playtests/tactical-fidelity/opposed.mp4) |
| `penetration` | A Bulrathi mass-driver battleship in range of an exposed capital. Fire, watch the impact, then Scan its condition. The generator checks the loss of internal systems and saves the result as `penetration-hit`. [Firing playback](.local/playtests/tactical-fidelity/penetration.mp4) |
| `paired-beams` | Click the shielded capital once. The lasers and mass drivers fire in fitted order, with the second bank firing while the first impact fades. Repeat after switching one bank off. [Two-bank volley](.local/playtests/tactical-fidelity/paired-beams.mp4) |
| `gyro`, `converter` | Each fit starts opposite a shielded capital at the same range. Click it to fire. Follow the Gyro beam and inspect the target’s changed facing and structure. On the second save watch the Stellar Converter play through contact and destruction. [Gyro](.local/playtests/tactical-fidelity/gyro.mp4) · [Converter](.local/playtests/tactical-fidelity/converter.mp4) |
| `tractor`, `boarding`, `assault-report` | A campaign-earned Bulrathi boarding cruiser and escorts at Fuyue. Engage or release a tractor. From the later boarding save press B, click the nearby frigate, choose a party and try Raid or Capture. Check the prize in the report. [Boarding playback](.local/playtests/tactical-fidelity/boarding.mp4) |
| `colony-assault`, `orbital-report`, `landing-result`, `assimilated` | Campaign-earned attack, orbital loss, landing result and later state of Alderamin II. In the generated bombardment-then-landing branch, one transport is consumed and one returns. Check colony ownership and actual survivors. |
| `guardian`, `antaran-raid`, `antares`, `roaming` | Human expedition to Orion, Silicoid defense against a raid, Silicoid portal expedition and Human encounter with a roaming amoeba. Each has a corresponding `-return` save. For the victorious handoffs, `guardian-wounded` and `antares-wounded` start at the final exchange with disabled enemy weapons and damaged hulls. The `-victory` files resume after acknowledgment. |

The four-ship Phantos exchange, the mixed, carrier recovery, opposed-carrier, penetration, paired-beam, Gyro and Converter fits, the defensive point of view at Wazn and the two wounded-opponent branches are authored comparisons. The remaining M4 checkpoints come from campaign orders. The M7 comparisons reuse historical campaigns with tactical combat selected. On a new checkout, generate the M7 Orion, roaming, raid and portal starting positions using the commands in the M7 sections below. The clips record the installed Antares client on this workstation. Use Shift+F12 on a difference in input, motion, sound or consequences to keep the campaign and pointer position with the note.

## Leave feedback during play

Press **F12** while pointing at anything you want to discuss. Speak when the recording indicator appears, then press **F12** again to save. You can keep playing while speaking. **Shift+F12** opens a typed note over the captured frame. **Ctrl+Enter** saves the text and **Escape** discards the draft.

Each launch groups its notes under `~/.local/share/antares/feedback/session-…/note-…/` (or the active Antares profile). A note contains the window screenshot with a ring at the pointer, screen and selection context, and the ordinary loadable `campaign.json` when a campaign exists. Voice notes keep `voice.wav` and a local `transcript.txt` when transcription succeeds. You can ask for a review of the latest session by name or folder.

Capture is enabled by default. To turn it off, open **Game → Settings → Playtest feedback**, clear the checkbox, choose **Accept**, then **Return**. Recording starts only when you press F12. On Linux, voice uses `parec` on the default microphone and Voxtype with a local Whisper model. The typed route also works when microphone capture is unavailable.

## Replay a generated galaxy

Run `cargo run -p antares-app` and choose **New Game**. Keep four players, Average difficulty and Average tech. Press **F2** on the setup screen, enter the seed and accept. Choose Humans and finish founding the empire. Click Sol to inspect its occupied orbits. **Home** fits the galaxy to the map.

| Size and age | Seed | What to look for |
| --- | ---: | --- |
| Small, Average | 12 | A 20-star map with black holes and no nebulae. Sol has three occupied orbits. |
| Medium, Average | 42 | A 36-star map with one nebula. Sol has two occupied orbits. |
| Large, Old | 77 | A 54-star map with two nebulae. Zoom out to compare their positions with the stars. |

For the headless reference check, run `cargo test -p antares-sim recovered_galaxies_across_sizes_and_ages`.

## Milestone Status

| Milestone | Status | Playable Summary |
| --- | --- | --- |
| **M1 — Playable Widescreen Core Loop** | Ready for Playtest | Scout from the galaxy console, inspect fleets and orbits, manage a colony on its surface, queue construction and follow turn reports. |
| **M2 — Full Colony Economy & Population** | Ready for human playtest | Feed a frontier, transport a resident, fund construction, develop a planet and manage an empire from the Colonies screen. |
| **M3 — Tech Tree, Ship Designer & Refit** | Ready for human playtest | Earn research, fit and refit individual ships, deploy an outpost, and manage fleet upkeep. |
| **M4 — Tactical Space Combat & Invasion** | Independently reviewed at `777692e` | Engage or decline, fly and capture fitted ships, break orbital defenses, invade and govern a colony. |
| **M5 — AI Opponents & Empire Management** | Independently reviewed at `ba626ef` | Race a rival settler, intercept an invasion and inspect the campaign in Info. |
| **M6 — Diplomacy, Espionage & Leaders** | Independently reviewed at `3d8c6cc` | Answer an emissary, finance a freighter through trade, steal a technology, choose whom to implicate and post officers to a colony or ship. |
| **M7 — Events, Antarans, Council & Audio** | Independently reviewed at `2639b3d` | Survive a crisis, defeat the Guardian, defend against a raid, take a fleet through the portal, vote or fight the Council and finish in the local Hall of Fame. |
| **M8 — 1.0 Polish, Modding SDK & Playthrough** | Engineering complete. Ready for Nick’s 1.0 playthrough. | Found a custom empire, activate ordered data packs, play Heliograph and take a fresh campaign to a scored ending. |
| **M9 — Galaxy, System and Fleet presentation** | Independently reviewed. Ready for human playtest. | Inspect Sol, visit its colonies, select ships and send the group shown in the fleet panel. |
| **M10 — Colony surface, construction and accounts** | Independently reviewed. Ready for human playtest. | Reassign a group of residents, inspect and sell structures, edit the build queue and reconcile a purchase or tax change. |
| **M11 — Empire management and information** | Independently reviewed. Ready for human playtest. | Move a resident, direct a settlement ship, manage the fleet roster, find an application and respond to an approach report. |
| **M12 — Title, setup, custom races and Game** | Independently reviewed. Ready for human playtest. | Found a stock or custom empire, choose a banner, name two saves, resume a checkpoint and change session settings. |
| **M13 — Research, design and refit** | Independently reviewed. Ready for human playtest. | Inspect an application, make a mandatory research or Mutation choice, edit a blueprint and follow one veteran through refit and purchase. |
| **M14 — Races, spies and officers** | Independently reviewed. Ready for human playtest. | Negotiate a conditional pact, deploy spies between governments, resolve an accusation and hire or transfer an officer. |
| **M15 — Turn Summary and news** | Independently reviewed. Ready for human playtest. | Visit a completed colony, acknowledge discoveries, watch the GNN studio or read a crisis over the galaxy. |
| **M16 — Tactical battle and occupation** | Independently reviewed. Ready for human playtest. | Aim and inspect at Wazn, follow fire and shield damage, then decide the fate of Alderamin 2 and inspect the surviving fleet. |
| **M17 — Council, ending films, Score and Hall** | Independently reviewed. Ready for human playtest. | Hear each delegate, decide the ruling, play the films and follow a campaign score into the persistent Hall of Fame. |
| **M18 — Save compatibility and secondary controls** | Independently reviewed. Ready for human playtest. | Reopen historical campaigns, repair an ordered pack load, inspect shipyard orders and operate the tactical dialogs. |
| **M19 — Colony founding and surface detail** | Independently reviewed. Ready for human playtest. | Choose an orbit at arrival, name the system, enter the new colony and inspect or sell individual installations on developed terrain. |
| **M20 — Strategic route previews and arrival** | Independently reviewed. Ready for human playtest. | Compare gate and interdictor arrivals, correct a fleet order, redirect a single ship after research and confirm a guarded yard route. |
| **M21 — Discovery, news and transition feedback** | Independently reviewed. Ready for human playtest. | Follow an earned discovery into research, hear the report and film handoffs, and name a colony after touchdown. |

## Launch

Install Master of Orion II, then launch Antares from the repository root.

```bash
cargo run -p antares-app
```

Antares 4X checks the original LBX archives at launch and offers an installation directory field when discovery fails. Use `--data-dir` or `ANTARES_DATA_DIR` for a custom Steam or GOG location. Examples follow.

```bash
cargo run -p antares-app -- --data-dir "$HOME/.local/share/Steam/steamapps/common/Master of Orion 2/data"
cargo run -p antares-app -- --save saves/quicksave.json
```

**Game → Save** and **Load Game** show nine named manual slots and a reserved **Continue** checkpoint in the active profile. For older playtests that refer to `saves/quicksave.json`, select **Quicksave** and then **Save** or **Load**. That path is relative to the working directory. The CLI accepts either kind of save.

At the title, press **I** for the intro, **P** for packs or **A** for audio. Right-click the lower title background to open the same menu. In New Game, press **F2** for Seed and Ship initiative. Pick a race, enter the ruler’s name, select a banner, then enter the home system’s name to start. Right-click **Custom** to recall a saved race.

## Milestone 21 discovery, news and transition feedback

Allow ten minutes. Start in the checkout on this workstation. Each save below opens read-only for the replay. The disposable working directory receives the profile and quicksave. Resize the client to **820×560** for Xami and Sadalsuud, then **1600×900** for the Council, films and Psilon replay.

```bash
repo="$PWD"
cargo build -p antares-app
run=$(mktemp -d)
export ANTARES_PROFILE_DIR="$run/profile"
mkdir -p "$ANTARES_PROFILE_DIR"
app="$repo/target/debug/antares-app"
xami="$repo/saves/m3/modernization.json"
jq '.state.empires["0"].active_research="ion_drive" | .state.empires["0"].research_progress=2000' "$xami" > "$run/human.json"
jq '.state.empires["0"].race_id="meklar"' "$run/human.json" > "$run/meklar.json"
jq '.state.empires["0"].race_id="psilon"' "$run/human.json" > "$run/psilon.json"
cd "$run"
"$app" --save "$run/human.json"
```

1. At Xami press **Space** once. Click the GNN headline, then the expansion story. Watch the Human scientist, the machine above the application and the opening text panel. Space leaves Ion Drive on screen. At compact size, put the pointer at **(272, 86)** and hold **Enter** through the closing cover. Mandatory research stays open on Advanced Damage Control. Release Enter and click the application. Close the Turn Summary. The date is still **3504.6**. With music set to zero under **Alt+F10**, the turn key sounds once and the Summary closes quietly.
2. Relaunch with `"$app" --save "$run/meklar.json"` for the mechanical scientist. Use `"$app" --save "$run/psilon.json"` for a three-application breakthrough. Acknowledge the two GNN cards and advance through **Ion Drive**, **Ion Pulse Cannon** and **Shield Capacitors**. The projection changes in the same room. On the selector, wait about 16 seconds from the start of the discovery music. Galaxy music takes over and continues through the next choice. For the pack portrait, run `"$app" --pack "$repo/mods/heliograph" --save "$repo/.local/playtests/m21/aerial.json"`. Space completes **Solar Film** for Aerial.
3. Launch `"$app" --save "$repo/saves/m7/human-ballot.json"`. With the pointer in the chamber, press Enter four times to reach the ballot. Escape abstains. Acknowledge your abstention, then the **4–4** result. The chamber fades and Draxx’s offer opens with galaxy music. For the films launch `"$app" --save "$repo/saves/m7/portal-victory.json"`. Acknowledge the two news cards. Hold the primary button during film one, then release during film two. Its soundtrack continues until its own skip or end. Press Escape once. The Score total is **1,173**. For natural playback, let `"$app" --save "$repo/saves/m7/surrender-ending.json"` play for about 30 seconds. Its Score total is **78**.
4. Launch `"$app" --save "$repo/.local/playtests/m19/checkpoints/before-arrival.json"`. Press Space, then click the small gray planet immediately left of the sun at **(355, 281)** in the compact window. The confirmation gives **0 base food per farmer** and **1 base PP per worker**, each on its own line. Press **Y**. Listen to descent and touchdown. Hold Enter until the name editor appears, release it, type **Aerie** and press Enter. The system panel reads **Aerie**. On a separate wide replay with Animations off, **Y** opens the name editor directly. Escape keeps **Sadalsuud**.
5. In **Game → Settings**, switch **Animations** and **Galactic News Network** off. Under **Alt+F10** choose **Mute**. Relaunch the Human checkpoint with the same profile. The expansion notice opens over the galaxy, Escape closes it, and Ion Drive stays fully open and still. Choose research and close Summary with sound muted. Restore the settings in this disposable profile for another replay.

[Installed scenes and audio comparisons](docs/presentation-audit.md#m21-report-and-film-transitions)

## Milestone 20 strategic route previews and arrival

Start in the checkout on this machine. These local checkpoints contain the coordinator’s Human opening and controlled variants for gates, research progress, production and foreign ownership. The built interdictor and redirected fleet checkpoints were saved through the installed client. Use a disposable profile for the replay.

```bash
repo="$PWD"
cargo build -p antares-app
app="$repo/target/debug/antares-app"
cases="$repo/.local/playtests/m20"
run=$(mktemp -d)
export ANTARES_PROFILE_DIR="$run/profile"
cd "$run"
replay() { "$app" --save "$cases/$1.json"; }
replay gate
```

1. **Gate or ordinary drive.** Press **Home** to fit the map. Open the fleet marker just above and right of Sol. Choose **All**, hover Monius, click it, then press **Space**. The four ships arrive at **3500.1 (T2)** as quoted. Relaunch with `replay control` and repeat. On T2 the map still shows one turn to go. Use **Game → Save Game**, select an empty row and press **Save**. **Game → Load Game** on that row, then **Space**, reaches Monius on **3500.2 (T3)**. With `replay gate`, choosing Ruba instead takes two turns.
2. **Jump Gate and the selected ship.** Run `replay lane` at **1600×900**. Press **F**. In the Sol group select the first hull, Battleship 9 (#8), then the Altair star on the inset near **(136, 200)**. The quote is three turns. Accept, return to the map and advance. For the final step, `replay lane-in-flight` opens the named T3 save. Space brings just #8 to the encounter at shared Altair. The three other Human ships still orbit Sol.
3. **Correct or redirect.** Run `replay control-departing` at **820×560**. Press **Home** and click the departing fleet on Sol itself. Select only the first hull and click Ruba. Two turns later the summary lists Fleet 4 at Ruba and Fleet 2 at Monius. With `replay control-t2`, the fleet is already in space. Click its marker between Sol and Monius. Fleets → select the first hull → click Sol on the inset gives **Outside communications range**. Dismiss the message, return and advance to the original destination.
4. **Earn communications and return one ship.** Run `replay subspace-research`. Send all four ships from Sol to Monius. Space completes Sub-Space Communications. Acknowledge the scientist and choose the first application in the upper-left research field. The map shows one step left to Monius. Click the moving marker, select only Battleship 9 and hover Sol for **1 turn**. Click Sol, save, reload and advance. The summary reports the three sisters at Monius and #8 back at Sol on T3. To jump to that decision or its saved result, use `replay earned-subspace-flight` or `replay redirected`.
5. **Fly into a protected system.** Run `replay foreign-open` and send all four Sol ships to Alkari Monius. The quote is **2 turns**. Repeat with `replay foreign-protected` for **4 turns**. The encounter lists the same four ships and the same target. **Pass this target** completes the arrival turn, T3 or T5 respectively.
6. **Build the defense with a fleet already approaching.** Run `replay interdictor-research`. Space completes Warp Fields research. Acknowledge, choose the upper-left research application, then read the **Algenib / Fleet 1 / ETA 2** approach report. Close it and press **H → Change**. Click **Warp Interdictor** once. The yard shows **299/300 PP**, **1 turn** and **3 BC/turn**. Accept with **OK**, Escape to the system and advance once. The completion report names Algenib 1. Close the report and any empty yard or system panel. The foreign route now shows **3t**. The same state opens with `replay built-field`.
7. **Guarded relocation.** Launch `"$app" --save "$repo/.local/playtests/m11/guarded.json"`. Pass at Orion, close the summary and press **F → Relocate**. On the 820×560 inset click Zubenelgenubi **(346, 110)**, then Orion **(202, 123)**. **No** retains the source. Dubhe **(116, 116)** gives a survey refusal. Retry Orion and accept. The roster shows **Shipyard route to Orion**. Selecting the source twice in Relocate clears it. For the yard variant run `replay yard-guard`, then **H → Change → Refit → Fleet orders → Destination → Orion → Set relocation**. No leaves completions in local orbit. Yes sends future construction to Orion.

The audit records the movement evidence, including the discrepancy between the installed interdictor description and the recovered radius. [M20 comparisons](docs/presentation-audit.md#m20-gate-travel)

## Milestone 19 colony founding and surface detail

Allow about ten minutes. Start in the checkout. The generator sends the Human colony ship to Sadalsuud through ordinary fleet orders and saves exactly one turn before arrival. The temporary working directory holds every quicksave and profile change made during the replay.

```bash
repo="$PWD"
run=$(mktemp -d)
cargo build -p antares-app
cargo run -q -p antares-sim --example m5_playtest -- "$run/checkpoints" --frontier-only
export ANTARES_PROFILE_DIR="$run/profile"
app="$repo/target/debug/antares-app"
cd "$run"
"$app" --save "$run/checkpoints/before-arrival.json"
```

1. **Choose an orbit, then retain the ship.** At **820×560** press Space once. The arrival selector offers the surveyed worlds at Sadalsuud. Click the small gray planet immediately left of the sun, **Sadalsuud 1**, then **No**. Click **Close**. Close the discovery and Turn Summary if shown. The remembered Human Fleet 1 still has Colony Ship 3 (physical #2). Click **Colonize Planet**, choose the same body and answer **Yes**.
2. **Name and enter the colony.** Let the ship touch down, then press Enter. Type **Aerie** over the suggestion and press Enter again. On the system panel, click the newly flagged first planet. Close its established notice. The surface reads **Aerie 1**, population **1/4**. Click **Change**, inspect the yard, then Escape twice to return to the system. The treasury is **86 BC**. The two Human scouts and Alkari settler #5 survive. For a saved return, use **Game → Save Game → Quicksave → Save** before entering the planet. Relaunch with `"$app" --save "$run/saves/quicksave.json"`, press **C** and click **Aerie 1**. The first-visit notice survives the reload.
3. **Keep the suggested name.** Relaunch the before-arrival save at **1600×900**. This time accept the orbit directly at arrival. In the editor, type a replacement and press Escape. The colony and star retain **Sadalsuud**. Close the discovery and summary as needed to reach the flagged planet. With **Game → Settings → Animations** off before the arrival, Yes opens the name editor immediately. Both Accept and Escape complete settlement.
4. **Compare an assigned outpost ship.** Relaunch with `"$app" --save "$repo/saves/m3/frontier.json"`. Press Space once. Hadar II is already selected. Answer **No** to retain #2 in Fleet 2, or reload and answer **Yes**. Reject the visiting officer and close the summary if shown. The two branches have **949 BC**. Yes consumes only the outpost ship and adds supply at Hadar II. The population stays on the original colony.
5. **Inspect a developed world.** Relaunch with `"$app" --save "$repo/saves/m2/developed.json"`. Accept the existing Evolutionary Mutation traits, choose **Advanced Robotics** in the upper-left research field, then press **H** for Naga 1. Move over the multi-tower **Autolab** near the center foreground and the pale domes of the **Hydroponic Farm** to its upper left. At 820×560 their centers are near **(314, 417)** and **(199, 390)**. Hover outlines the selected plot. Right-click the Farm for help, then Escape. Click each structure for its own sale quote. No on the Farm keeps its **30 BC** quote available.
6. **Sell and check the accounts.** Yes on the Autolab raises the treasury from **92,342 to 92,442 BC**, reduces research to **38 RP** and replaces the installation with housing. Click the former plot again, then the neighboring Farm. The Farm reports this turn’s sale limit. On a fresh developed load, click the Star Base in the sky above the city and accept **200 BC**. Its image and target disappear, cash reaches **92,542 BC** and command capacity falls to **5**. Across the sister worlds, use the surface’s left-hand orbit strip. Large Gaia **Naga 2** has 20 residents. Huge **Naga 5** has nine. Its **Industry** account shows **9 gross PP**, **3 PP consumed as resident food** and **6 PP available for construction**. Return to Naga 1 and repeat at widescreen.

For the local mod stress case, launch `"$app" --pack "$repo/.local/playtests/m19/dense-pack" --save "$repo/.local/playtests/m19/dense-colony.json"`. This controlled Human opening adds 43 named installations to Capella 1. Press **H**, then use the arrow beside **Surface 1 / 2**. On page two the large foreground tower is **Habitat Annex 42**. Hover and click it for its **30 BC** quote. No retains it. Yes raises cash from 50 to 80 BC and keeps the other 42 annexes. [Installed comparisons and disposable saves](.local/playtests/m19/)

## Milestone 18 save compatibility and secondary controls

Allow ten minutes for the main route. Run these commands from the checkout. The temporary directory holds every new checkpoint, named slot, ranking and quicksave. Resize the window to **820×560** and **1600×900** during the replay.

```bash
repo="$PWD"
cargo build -p antares-app
app="$repo/target/debug/antares-app"
m8="$repo/.local/playtests/m8-a431a4d"
run=$(mktemp -d)
export ANTARES_PROFILE_DIR="$run/profile" ANTARES_MOD_DIR="$repo/mods"
mkdir -p "$ANTARES_PROFILE_DIR/saves"
cp "$m8/human-earned/start.json" "$ANTARES_PROFILE_DIR/continue.json"
cp "$m8/aerial-earned/start.json" "$ANTARES_PROFILE_DIR/saves/slot-1.json"
cd "$run"
"$app"
```

1. **Continue and repair a named slot.** Press **C** at the title to open the Human campaign at Sol. Open **Game → Load Game**, select **1 Iris**, then **Load → Change packs**. Try **Apply order** with vanilla alone, then Escape. Iris remains selected. Choose **Change packs → Add heliograph → Apply order**. The campaign opens at Cirrus. The two originals stay in the archive.
2. **Read the two scores.** Close the client. Run each command below separately. Press Space twice, once for each film. The Human ledger reads **443**, the Aerial ledger **321**. The long-name copy also scores 321. **Hall of Fame** uses the disposable profile.

   ```bash
   "$app" --save "$m8/human-earned/ending.json"
   "$app" --pack "$repo/mods/heliograph" --save "$m8/aerial-earned/ending.json"
   "$app" --pack "$repo/mods/heliograph" --save "$repo/.local/playtests/m17/long-aerial.json"
   ```

3. **Check title tools and installation repair.** Launch `"$app" --data-dir "$run/missing"`. Enter the installed MOO2 data directory and press Enter. At the title press **A** for Audio, drag each slider, toggle mute, press Escape and reopen Audio to check the saved values. Under **New Game**, press **F2**, enter **731** for Seed, enable Ship initiative, choose Accept and back out of race selection. Both values remain. To check order editing, create a second empty overlay with the commands below. Launch with both packs, press **P** for Packs, move the second pack **Up**, apply and reopen the panel. Move it back and Cancel to check that the applied order survives.

   ```bash
   mkdir -p "$run/second"
   printf 'schema=1\nid="second"\nversion="1"\n' > "$run/second/pack.toml"
   "$app" --pack "$repo/mods/heliograph" --pack "$run/second"
   ```

4. **Inspect research and a physical refit.** Launch `"$app" --save "$repo/saves/m3/modernization.json"`. Press **R**, right-click **Assault Shuttles**, scroll its description, and Return. Escape to the galaxy. Click Food, choose **Inspect colonies**, scroll to **Xami 3** and click its production. Open **Refit → Fleet orders**, filter for Courier and inspect #16. Return to the yard. Choose **Refit**, click Courier 17 in the first bay, select **Courier II** and accept the 20 PP quote. Open **Fleet orders**, filter for Courier and choose **Remove refit → No**. Return to the yard and click the reserved queue entry twice. Decline to keep the ship, or accept on this disposable replay to see Trade Goods move to the head.
5. **Operate a battle.** Launch `"$app" --save "$repo/saves/m4/tactical.json"`. Click the **Target** field and select Battleship 2. Right-click the laser bank for help. Open **Battle log**, then Return. Press **O**, try a display switch and Fit. Reopen Options, choose **Self destruct** and decline. Turn the frigate once, save from Options, press **W**, then load from Options to recover the same actor and facing. **Z → No** returns to manual play. With `--save "$repo/saves/m4/boarding.json"`, press **B**, adjust Crew and cancel. Repeat, capture with ten crew, then **Z → Yes** to see the battle result.
6. **Check overlapping fleets.** On this workstation run `"$app" --save "$repo/.local/playtests/m18/three-fleets.json"`. This controlled copy places three visible fleets at Sol. Press F2 and Escape to center and close the inspector. Click **+1**, Escape, reopen and select **Human fleet 2**. Right-click its first portrait to inspect **Battleship 9 (#8)**. Return goes to the same fleet. For an ordinary pre-battle decision, open `--save "$repo/saves/m4/strategic.json"`, save, and choose **Pass this target**. Relaunch and choose **Declare war and engage** to reach the Wazn survivors.

[Installed captures and verification logs](.local/playtests/m18/) · [Original screen gallery](.local/references/moo2/index.html) · [Comparison notes](docs/presentation-audit.md#m18-save-compatibility)

## Milestone 17 Council, ending films, Score and Hall

Allow about ten minutes. Use the same disposable profile across launches. Compare the chamber, Score and Hall at **820×560** and **1600×900**. Generate missing checkpoints with the [M7 Council recipe](#milestone-7-council-endings-and-hall-of-fame) and [portal recipe](#milestone-7-antaran-raid-and-portal-expedition).

```bash
export ANTARES_PROFILE_DIR="$(mktemp -d)"
cargo build -p antares-app
target/debug/antares-app --save saves/m7/human-ballot.json
```

1. **Hear the ballots.** Acknowledge the opening, nominations and each speaker with Enter. Watch four Bulrathi votes go to Human and four Alkari votes to Alkari. At your ballot, try Save campaign or Ctrl+S. Press Escape to abstain and acknowledge the 4–4 result. Draxx's officer offer follows.
2. **Elect a ruler.** Relaunch the same checkpoint and choose Human. Eight votes of twelve elect you. Accept and acknowledge the losing nominee, then the remaining member. Play or skip the two films and read the **443** total. On a separate launch with `--save saves/m7/council-ruling.json`, hover Accept and Refuse. Escape returns to play. Choosing Refuse and acknowledging the response declares final war.
3. **Follow a score into the Hall.** Launch `target/debug/antares-app --save saves/m7/portal-victory.json`. Acknowledge the GNN headline and story. Hold the mouse button to skip film one, then release. Film two waits for its own input or finishes naturally. On Score, 740 population, 204 research, −21 time and 250 for Antares total **1,173**. Save campaign keeps the ledger open. Click Hall of Fame to submit. A qualifying score gets a placement notice and a highlighted row. The exact rank depends on the profile.
4. **Reopen the rankings.** Click a rank number to inspect it. Click a ruler's name to return to the title, then press **H**. The same rows appear after restarting the client with this profile. Replay the portal ending and submit again to check there is just one entry. Launch with `--save saves/m7/surrender-ending.json` and skip the loss film. Its **78** falls below a fresh profile's cutoff. Use **Alt+C** only in the disposable profile to restore default rankings.
5. **Inspect the long mod name.** On this workstation the archived Heliograph campaign has a local copy with a long Unicode ruler name. To open the ranked example below, copy its test profile and press **H** at the title. Hover over rank 9 to read the full name, race, difficulty and score. The second command opens its ending and **321**-point ledger.

```bash
cp .local/playtests/m17/profile-wide/hall.json "$ANTARES_PROFILE_DIR/hall.json"
target/debug/antares-app
target/debug/antares-app --pack mods/heliograph --save .local/playtests/m17/long-aerial.json
```

[Original comparisons and installed-client gallery](.local/playtests/m17/index.html) · [Council and film observations](docs/presentation-audit.md#m17-council-and-ending-films-41) · [Score and Hall observations](docs/presentation-audit.md#m17-score-and-hall-of-fame-42)

## Milestone 16 tactical battle and occupation

Allow about ten minutes. From the repository root, launch each checkpoint separately and resize the client to **820×560** and **1600×900**. If the checkpoints are missing, generate them with the [M4 recipe](#milestone-4-agent-playtest).

```bash
export ANTARES_PROFILE_DIR="$(mktemp -d)"
cargo build -p antares-app
target/debug/antares-app --save saves/m4/tactical.json
target/debug/antares-app --save saves/m4/orbital.json
target/debug/antares-app --save saves/m4/landing-result.json
```

1. **Inspect a target at Wazn.** Click Battleship 2, press **S** for Scan and click the ship again. Inspect the hull and its defenses. Right-click a weapon bank for its description. Close the description, then press Enter to return to the same target. Click the reduced map to pan and press **C** to recenter on the frigate.
2. **Fire and follow the next ship.** Move the frigate to the empty cell immediately left of Battleship 1. Click that battleship, read the range of one cell and press **Fire [1]**. The laser misses. Press **D** for Done, select Battleship 2 with Destroyer 8 and fire its three nuclear missiles. Press **W** to wait. Read the incoming volley in Battle log and compare the frigate’s front shield (5 to 0) and armor (4 to 3). **O** opens the five tactical display options. **A** starts Auto and **[** returns to manual orders. On a fresh replay, **Z → Resolve battle** gives the Alkari victory after three rounds.
3. **Decide the fate of Alderamin 2.** Open the orbital checkpoint and select **Inspect fleet** to see both loaded transports. Return, choose **Bombard** once and check the defender’s marine count drops from two to one. **Halt** gives up the remaining eleven hits. Choose **Invade**. Watch eight Bulrathi defeat one marine and one militia, then inspect the transport entries. Ship #13 was expended and #14 returned with four troops. Open **Surviving fleet** and select Battleship 6 (#5) to see its 17 armor damage. Return, then **Continue** to the next campaign report.
4. **Compare the other outcomes.** Reopen the orbital checkpoint and choose **Cancel** to refrain. The Alkari keep five residents, two marines and both buildings. On a separate replay, **Drop All** destroys all five residents, both marines and both buildings. Open the landing-result checkpoint to review an already resolved battle and inspect its fleet without fighting again. The older save identifies the expended transport by ID.

[Original comparisons and installed-client captures](docs/presentation-audit.md#m16-tactical-battle-and-occupation)

## Milestone 15 Turn Summary and news

Allow about ten minutes. From the repository root, use a disposable profile, then replay the same files at **820×560** and **1600×900**.

```bash
export ANTARES_PROFILE_DIR="$(mktemp -d)"
cargo build -p antares-app
test -f saves/m2/frontier.json || cargo run --release -p antares-sim --example m2_playtest -- saves/m2
cargo run -p antares-sim --example m15_reports
target/debug/antares-app --save saves/m15/completion.json
```

1. **Visit the report’s colony.** Press Space once. At 3504.1 the first contact row is informational. Click the Farm completion to visit Caph 4. Escape or Return restores the highlighted row. Close the Summary to reach the newly empty yard. Repeat with **Game → Settings → Serious reports** enabled. The same completion leads directly to the yard. With **Turn Summary** off you can still read reports in **Info → Turn Summary**.
2. **Watch the Polaris warning.** Launch `target/debug/antares-app --save saves/m7/crisis-8.json`. Generate missing files using the [M7 crisis recipe](#milestone-7-crisis-branches). With GNN enabled, Space, Escape and right-click keep the headline open. Hold the primary button, then release to see the star on the studio monitor. Read the **50 RP**, **5 RP/turn**, **10 turns** forecast. Move the pointer over the scene and press Enter. The supplied turn-281 checkpoint returns to Commander Grum’s offer. Reject, read the mixed Summary and close it. The map still reads **3528.0**. Press **I → Turn Summary → Inspect Polaris 1** to visit the scientist. Escape returns to the archive. Generated campaigns can have different dates and officers.
3. **Replay without the studio.** Disable **Galactic News Network** in Game settings and relaunch Polaris with the same profile. The story opens directly in a titled text box over the galaxy. Try its Close field, Escape or right-click on separate replays. **Ctrl+S** during a news card saves to `saves/quicksave.json`. Loading that file replays the pending batch from its first card. For the independent Antaran warning, open `saves/m7/raid-warning.json` from the [M7 raid recipe](#milestone-7-antaran-raid-and-portal-expedition). The historical save shows the Antaran room even with GNN off. Switch **Animations** off to hold the room still. New raids can also play the framed film over the map.
4. **Acknowledge a discovery.** Create the Ion Drive diagnostic with the [M13 commands](#milestone-13-research-design-and-refit). Launch `"$app" --save "$run/breakthrough.json"` and press Space once. Acknowledge any GNN headline and story. Read Ion Drive in the scientist’s projection, try Space, then click or press Enter over it. Mandatory research selection follows. Choose an offered application and finish the remaining reports. A discovery acknowledgment consumes one report and preserves the current turn.

[Original comparisons and installed-client evidence](docs/presentation-audit.md#m15-turn-summary-and-discoveries)

## Milestone 14 diplomacy, espionage and officers

Allow about ten minutes. Compare the same checkpoint at **820×560** and **1600×900** by resizing the game window. Launch each checkpoint separately from the repository root. If the saves are missing, the [M6 checkpoint generator](#milestone-6-agent-playtest) creates all three.

```bash
cargo build -p antares-app
target/debug/antares-app --save saves/m6/emissary.json
target/debug/antares-app --save saves/m6/incident.json
target/debug/antares-app --save saves/m6/command.json
```

1. **Negotiate with Alkari.** In the emissary checkpoint, Reject the visiting officer to leave them available in Leaders. Open Races and click the Alkari portrait. Refuse the incoming pact, then propose non-aggression twice. The second proposal opens the counteroffer for **400 BC**. Agree, read the reply, say Goodbye, and Return to the galaxy. The treasury should show **912 BC**. Relaunch to refuse the counteroffer. Report and Audience each operate on the *next portrait you click*. In the incident checkpoint, compare the Alkari and Bulrathi portraits and reports.
2. **Deploy and recall spies.** In the incident checkpoint, Reject the visiting officer and open Races. Click a Bulrathi spy to pick up that figure and the ones to its right. Drop six on home defense. Move the five remaining agents to Alkari and select **Sabotage**. Right-click a control while holding spies to try Help. Escape closes Help. An outside drop cancels a pickup. The board keeps completed drops private until Return, Report, Audience, a war order or Save. Ignore discards the draft. Click the Bulrathi portrait and choose **Implicate Alkari**. Acknowledge the receipt, Return and inspect Treasury. Advance one turn, acknowledge the news, Reject Captain Jarred’s visit and close the summary. Expect **six at home, four at Alkari and 10 BC of spy upkeep**. Relaunch the incident to try **Leave evidence intact**.
3. **Hire or let an officer wait.** The command checkpoint opens with Director Black Razor over the galaxy. Hire for **380 BC** and **4 BC per turn**, or Reject and open **Leaders**. The second administrator portrait then shows a 30-turn wait. Select it and click Hire to reopen the offer. Reject here returns to the roster with the applicant still waiting. Hire places Black Razor in the officer pool. Dismiss removes the selected applicant or employee after confirmation.
4. **Post an administrator and inspect a captain.** With Black Razor selected, use the destination arrows until **Alcyone** appears. Click the orbital view. Read the five-turn quote and choose No, then reopen it and choose Yes. Return and advance five turns, closing each summary. Open the archived arrival report in Info to see Black Razor at Alcyone with **65 XP** on turn **171**. On the Ship Officers tab, Kher is assigned to **Destroyer 13 (#12)**. Right-click Weaponry to inspect the skill. Pool him, then click his ship to see the immediate same-site assignment. Posting an administrator to an occupied system names the officer who will return to the pool.

[Original comparisons, installed screenshots and remaining gaps](docs/presentation-audit.md#m14-contacts-and-audience)

## Milestone 13 research, design and refit

Allow about ten minutes. Use **820×560** and **1600×900**. From the repository root, launch Xami for the voluntary research and shipyard checks. Relaunch the same file to undo a decision. The profile and the two diagnostic saves below are disposable.

```bash
cargo build -p antares-app
test -f saves/m3/modernization.json || cargo run --release -p antares-sim --example m3_playtest -- saves/m3 1
app="$PWD/target/debug/antares-app"
xami="$PWD/saves/m3/modernization.json"
run=$(mktemp -d)
export ANTARES_PROFILE_DIR="$run/profile"
jq '.state.empires["0"].active_research = "ion_drive" | .state.empires["0"].research_progress = 2000' "$xami" > "$run/breakthrough.json"
jq '.state.empires["0"].known_techs += ["evolutionary_mutation"]' "$xami" > "$run/mutation.json"
"$app" --save "$xami"
```

1. Press **R** immediately after load. Open a discipline header, page through its tree, then **Return**. Right-click an offered application to inspect its description and full cost. Return and select the application with a primary click. Reopen Research to check the project. **Cancel** closes voluntary research.
2. Run `"$app" --save "$run/breakthrough.json"`, advance one turn, acknowledge GNN and read the Ion Drive discovery. Click or press Enter to open the mandatory selector. Try **Escape** there, inspect a sibling, then select **Anti-Matter Bomb**. Run `"$app" --save "$run/mutation.json"`. The Mutation board opens on load. Select **+1 Food** and watch four spare picks become zero. Try **Undo**, select the trait again and **Accept**. The empire still needs a research project. On a separate replay, **Cancel** preserves the unspent Mutation.
3. Relaunch Xami. Open **Colonies** with **C**, scroll down to **Xami 3**, then click its current production in the right column to open the yard. **Design → Courier II** opens the template. Increase and decrease the laser count, try the picture arrows, open its occupied bank and compare the forward and extended arcs. Browse an empty bank, toggle a weapon filter and try a missile magazine. **Cancel** returns from the child. Inspect an occupied special, shield and computer. **Clear → Cancel** discards the whole edit. To publish separately, choose **New design**, name and fit it, then **Build**. Check the selected blueprint in the yard. Selecting its offer adds it to the draft queue.
4. At Xami choose **Refit**, then the ship in the first bay, **Courier 17 (#16)**. The installed laser fit costs **24 PP**. Hover **Courier II** to compare its laser and Stealth Field, **34 PP** replacement and **20 PP** refit. **Go to design screen** opens the veteran's private draft. Edit its bank, then **Cancel**. The template picker still names Courier 17. Click Courier II, decline once and confirm the second time. The purchase screen shows **Buy for 80 BC**. Decline once, then buy. **Return to yard → Accept → Escape** returns to the map. Advance one turn and acknowledge the broadcast. The automatic refit row opens the producing colony. Open **Info → Turn Summary** and select the archived refit to check ship **#16**, its laser, Stealth Field and **8 space free**.
5. On a fresh Xami replay, use the private designer to select **Fwd Ext** and **Heavy Mount** on the installed laser. Accept the weapon, **Build**, then confirm the **8 PP** refit. Buying costs **28 BC**. Its archived next-turn report opens the same veteran with **9 space free**. To check Strategic mode, start a **Strategic** game, visit **Home colony → Change → Design**, inspect a standard design, and use **Return**. Its fit and price stay fixed when clicking the hull, bank or former Clear position.

[Selector and Mutation comparisons](docs/presentation-audit.md#m13-research-and-evolutionary-mutation) · [Designer and refit comparisons](docs/presentation-audit.md#m13-designer-and-physical-refit)

## Milestone 12 title, founding and Game

Allow about ten minutes. From the checkout, build the client once and use a disposable profile and working directory. Keep the same shell for the commands below.

```bash
repo="$PWD"
cargo build -p antares-app
run=$(mktemp -d)
cd "$run"
export ANTARES_PROFILE_DIR="$run/profile"
export ANTARES_MOD_DIR="$repo/mods"
app="$repo/target/debug/antares-app"
"$app"
```

1. At **820×560**, press **I** for Intro, skip with a key, then open **New Game**. Change the difficulty, starting technology and galaxy size. Toggle a switch, cancel, and enter again. Choose **Accept**, hover a species and read its portrait and traits. Choose **Custom**, then **Humans**. Turn on an expensive ability until picks go negative. Check **Accept**, hover the ability, then **Clear** and make a legal choice.
2. Enter the ruler’s name, choose the yellow banner and enter the home system’s name. Before accepting the home name, press **Escape** twice. Check the ruler’s name, reselect the banner and accept the home name to start. At **1600×900**, press **P** at the title, add Heliograph and apply the pack order. In New Game, use the second race page to inspect Aerial’s portrait and traits. Escape backs through setup. Cancelling Galaxy Setup returns to the title or the suspended campaign.
3. On the map open **Game → Save**. Select an empty row, name it and press **Save**. Repeat in a second row. Try replacing the first slot, answer **No**, then cancel out of the selector and return to the map. Load the second slot and reopen Load to see the remembered row. In **Game → New Game**, try **No**, then **Yes** followed by **Cancel**. Check the same map and date on return.
4. In **Game → Settings**, toggle **Serious reports**, visit **Audio output…**, then press **Alt+F10** to return. **Accept** returns to Game with the draft. **Return** applies it. Reopen Settings after a load. Try the music and sound sliders on Game. **Quit → No** keeps Game open. **Quit → Yes** writes Continue and exits. Relaunch in the same directory and use **Continue**. A mod campaign needs its original pack order.
5. To check the automatic checkpoint, open the vanilla frontier at **3500.3** using the first command below. Enable **Auto save** and **Serious reports**, then advance twice. On the **3500.5** map, **Load Game → 10 Continue** should show **3500.4**. An ordinary turn can stay on the map with Serious reports enabled. A food shortage opens the complete turn summary. To try recovery, use the last command and enter the installed MOO2 data directory when prompted. The client should reopen the requested frontier at **3500.3**.

```bash
"$app" --save "$repo/saves/m5/frontier.json"
"$app" --save "$ANTARES_PROFILE_DIR/saves/slot-1.json"  # add --pack "$repo/mods/heliograph" for an Aerial slot
"$app" --data-dir "$run/missing-install" --save "$repo/saves/m5/frontier.json"
```

If the frontier fixture is missing, run `(cd "$repo" && cargo run --release -p antares-sim --example m5_playtest -- saves/m5)`. To try a pack mismatch, select an Aerial slot with only vanilla active. Choose **Change packs**, add Heliograph and **Apply order** to reopen the selected save. [Original controls and installed-client results](docs/presentation-audit.md#m12-title-and-setup)

## Milestone 11 empire management

Allow about ten minutes. Try the following at **820×560** and **1600×900**. From the repository root, launch the checkpoint for the interaction you want to test. Relaunch to reset a decision.

```bash
cargo run -p antares-app -- --save saves/m2/developed.json
cargo run -p antares-app -- --save saves/m2/frontier.json
cargo run -p antares-app -- --save saves/m5/incursion.json
cargo run -p antares-app -- --save .local/playtests/m11/large.json
cargo run -p antares-app -- --save .local/playtests/m11/history.json
```

Generate missing M2 or M5 checkpoints with `cargo run --release -p antares-sim --example m2_playtest -- saves/m2` or `cargo run --release -p antares-sim --example m5_playtest -- saves/m5`. The two larger saves are local diagnostics. For a fresh twelve-empire history, start a Huge, Advanced, Strategic game with the Elerians, seed 1 and twelve empires. Advance five turns, passing any offered encounter.

1. **Colonies, developed.** On load, accept the existing traits on the Evolutionary Mutation board and choose an available project on the mandatory research board. At the galaxy press **C**. Click Naga 2's name to visit its surface, then return and click its project to enter the yard. Try Naga 1's coin and check its already-funded production. In the large save, sort by name, scroll to Survey 19, visit its surface and yard and check which row is selected on return.
2. **Resident transport, frontier.** Press **C**. Shift-click one Pollux 1 farmer, then click Caph 4's industry field. Read the destination job, three-turn journey, five reserved freighters and change in food deliveries. Choose **No**, repeat and choose **Yes**. Try a second passenger. Read the shortage and the freight refusal, then clear the hand. Dropping on the destination name keeps the resident's old job.
3. **Planets, large.** Press **P**. Try Climate, Minerals and Size, the five restrictions, page arrows and the map inset. With Alnilam 3 visible, choose **Send Colony Ship** and its row. Check Colony Ship 3 and the six-turn estimate. Confirm, return to the galaxy and reopen Planets. Click the order icon beside Alnilam 3 to review the assigned ship. Decline Undo once, then accept. The marker clears and the ship returns to Kuda.
4. **Fleet Operations, incursion.** Press **F**. Right-click Battleship 7 for details and its name, then return. Select the ship and press Scrap. Decline, acknowledge and check that the selection survived. Repeat and accept the quote for 225 BC and four released command points. Check the surviving ships, cycle to another group and visit Leaders. For a scrollable 25-ship grid, open `.local/playtests/m11/crowded.json`. For guarded shipyard relocation, open `.local/playtests/m11/guarded.json`, pass the encounter, close its turn summary, and press **F**. Choose Relocate, Zubenelgenubi and Orion. Decline once, try Dubhe, then accept Orion. Choosing the source again clears the route.
5. **Info, incursion.** Press **I**. In Tech Review choose Weapons and point to Fusion Beam to read its description. In Reference open Ship Systems/Crew, turn the page, point to a topic, right-click for help and use Back to reach a How To article. For a longer Tech Review list use `.local/playtests/m11/tech-pages.json`, a diagnostic with the Weapons entries granted. Open Turn Summary and the approach to Fang. Esc returns to the report. Reopen it and choose Fleet 2. On the galaxy press **F** and verify that its three ships are one turn from Fang.
6. **Info, twelve empires.** Open History Graph. Turn off Population, Buildings and Technology, leaving Fleet selected. Read the legend, then turn Fleet off. Return to the galaxy and reopen Info to restore the default metrics. In Race Statistics, use the page arrows twice to see empires nine through twelve.

[Local original and installed-client comparisons](.local/playtests/m11/index.html) · [Control findings and remaining travel question](docs/presentation-audit.md#m11-colony-list-comparison)

## Milestone 10 colony controls

Allow about ten minutes. Try one checkpoint at **820×560**, the other at **1600×900**, then swap sizes. From the repository root, launch either save. If the checkpoints are missing, generate them with `cargo run -p antares-sim --example m2_playtest -- saves/m2`.

```bash
cargo run -p antares-app -- --save saves/m2/developed.json
cargo run -p antares-app -- --save saves/m2/frontier.json
```

1. **Developed, Naga 1.** Accept the existing Mutation traits and choose an available research project to reach the galaxy. Press **C**, then open the surface by clicking Naga 1’s name. The orbit strip shows population and capacity for each colony and conditions for unsettled worlds. Visit Naga 2 and return to Naga 1 through the strip. Open **Industry**. Its 88 gross PP less 33 cleanup leaves 55 PP. Dismiss the account and try Cash, Food and Research. The loaded-save notice sits below the strip.
2. Pick a farmer near the left of its row. The hand shows how many matching residents you picked up. Drop on Worker and check both rows and Industry. Pick up another group and cancel with Esc. Shift-click picks up one resident. Right-click a ground building for its description. Click the **Astro University** and decline the 100 BC sale. Click the orbiting **Star Base** and check its own 200 BC quote and projected command capacity. Decline to preserve the starting position.
3. Return to Galaxy and click **Treasury**. At **10%** tax, Naga 1 converts five PP to cash and retains 50 PP. The empire income changes from +57 to +63 BC per turn. Press Esc, reopen Treasury and check that 10% is still selected. Press **0** to restore the original rate, then **Accept**.
4. **Frontier, Caph 4.** Press **C** and open its **Queue**. The Hydroponic Farm starts at 11/60 PP. Click the Marine Barracks and Star Base offers. Select the Barracks row, then click Housing to insert it there. Select the Farm row and click another slot to move it. Click the same row twice to remove it. With a row selected, the first Cancel clears the selection and the next discards the edits. Reopen, make a change, accept and check it on return. Right-click an offered ship to inspect its design.
5. Relaunch the frontier checkpoint. **Buy** from the list quotes 155 BC for 49 PP. Choose **No**, enter Caph 4 and click the surface **Buy**. Confirm the same quote. The Farm is now paid, the treasury has fallen from 580 to 425 BC, and another Buy cannot charge it again. Enter **Change**, cancel and return through the colony to the list. For the alternate entry, click Caph on the galaxy map and visit its inhabited orbit. Return from the yard to the surface and then to the same system.

[Installed comparisons and original frames](.local/playtests/m10/index.html) · [Control comparison and observed results](docs/presentation-audit.md#m10-colony-surface-comparison)

## Milestone 9 strategic screens

Start in the saved Human seed-7 Advanced opening. Sol has two inhabited worlds and Fleet 2 has four ships. From the repository root, use an isolated working directory so Game → Save writes to a playtest slot.

```bash
repo="$PWD"
cargo build -p antares-app
mkdir -p .local/playtests/m9-human
cd .local/playtests/m9-human
"$repo/target/debug/antares-app" --save "$repo/.local/playtests/m8-a431a4d/human-earned/start.json"
```

On another machine, the [M8 Turn 1 route](#full-routes-from-turn-1) produces the same opening. Spend about ten minutes across **1600×900** and **820×560**. Repeat the launch command above to reset a trial.

1. Open Colonies, Planets, Fleets, Leaders, Races and Info from their illustrated keys. Open Game on the upper bezel and try Save, Load and Audio. Try pressing a key, moving off it and releasing. Use the rail to inspect BC, command points, food, freighters and research. Check that even a long loaded-save notice leaves the deck and Turn visible.
2. Use the wheel over a star, then try the + and − keys. On ultrawide, zoom over the exposed starfield beside the low sill and verify that scrolling over a key holds the view steady. Home fits the galaxy. H visits the home colony. F1/F2 cycle fleets and F5/F6 cycle owned systems. Wheel and middle-drag still zoom and pan.
3. Click Sol. Hover its inhabited and empty worlds, then left-click **Sol 1** to enter. Switch to **Sol 3** using the system strip, open Change and cancel. Return to the map and check the system, last orbit and camera. Repeat from Colonies and check that Return goes to the list. Right-click an orbit for inspection.
4. Hover and open the ship silhouette in Sol's dock. Drag the fleet title out of the way. Left-click a portrait to select it. Right-click it for details, then return. Hover **Steinbok** for the two-turn estimate. Hover a distant star for a refusal. Right-click the map or press Esc to clear the selection. The dock's Close returns to Sol.
5. Select the first battleship and left-click Steinbok. Game → Save records ship **8** en route and **9, 10, 11** at Sol. Advance twice and inspect the arrival at Steinbok. From fresh starts, try the first two ships and then All. Clicking All a second time clears the selection. Save after each order to check the exact ships under `state.fleets` in `saves/quicksave.json`.

The [local comparison gallery](.local/playtests/m9/index.html) pairs the original frames with the two client sizes and includes the saved orders. Its additional launchable cases are disposable copies of the Turn 1 save. Use `--save "$repo/.local/playtests/m9/large.json"` to scroll a 16-ship fleet, `portal.json` to launch through a built portal, and `portal-civilian.json` to see why a civilian fleet cannot launch. In `transport.json`, select the transport, click its landing action and choose Sol 1. Its four marines join the garrison. In `cloak.json`, three of the four foreign ships appear to the observer. [Audit and original evidence](docs/presentation-audit.md#m9-strategic-control-observations)

## Milestone 8 engineering playthrough

The two agent routes below reproduce campaign results on `a431a4d`. Nick flagged the presentation of the custom race editor, Score and reopened Hall on that build. M9–M21 addressed those screens and the wider interface. The presentation audit records the independent replay on the combined build. Nick owns the Turn 1 to victory acceptance playthrough and the 1.0 decision. [Final independent review](docs/presentation-audit.md#final-independent-review)

### Build and isolate the session

From the checkout, use a fresh directory for this run. Keep the same directory when relaunching so **Save** and **Load** refer to the same slot.

```bash
repo="$PWD"
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --release -p antares-app
cargo build --release -p antares-sim --example m8_playtest --example m5_playtest
app="$repo/target/release/antares-app"
replay="$repo/target/release/examples/m8_playtest"
pack="$repo/mods/heliograph"
run=$(mktemp -d)
cd "$run"
export ANTARES_PROFILE_DIR="$run/profile" ANTARES_MOD_DIR="$repo/mods"
"$app" validate
"$app" validate --pack "$pack"
"$app"
```

Use **Packs… → Vanilla only** for the Human route. Choose **New Game**, configure the galaxy, then **Accept → Humans → Choose banner → Review setup → Start campaign**. Use **Game → Save → Quicksave → Save** to write the file for this replay. After closing the window, preserve your Turn 1 save before advancing.

```bash
cp saves/quicksave.json human-turn1.json
"$app" --save "$run/human-turn1.json"
```

### Full routes from Turn 1

Both routes use **Small · Legacy age · 3 empires · Strategic combat**. Disable Random Events and Antaran Attacks. Legacy reproduces the historical seeded map. New campaigns using the same seed receive independent Hall identities.

| Campaign | Choices and turning points | Scored ending |
| --- | --- | --- |
| Vanilla Human, seed **7** | **Advanced civilization, Average difficulty**. Keep the starting colonies, labor and fleets. Advance turns, close reports and vote Human at the first Council on T46. Return to the galaxy. On T71 the Bulrathi give Human four votes and the Alkari vote four for themselves. Vote Human with your four, then **Accept ruling**. | T71, **8 of 12**, **443 points**. The score counts 35 population, 78 research points, 230 time and 100 Council. |
| Heliograph Aerial, seed **24** | Load Heliograph. Choose **Average civilization, Tutor difficulty, Aerial**, optionally name the ruler Iris and home Cirrus. Select Solar Film, send fleet 0 to star 4 and settle home orbit 2 with ship 2. Queue a colony base at the second colony. Choose Furnace Optics on T3. On T7 queue the 24 PP Solar Foundry at the original home. It operates on T11. Use the new industry for colony bases and Colony Ships, scout reachable unexplored stars, and settle surveyed worlds. The first external settlement in this route lands on T54. Open **Races** on T101 for the Alkari contact. Continue expansion and vote for Iris when nominated. | T265, **8 of 12**, **321 points**. The Aerial alone control the eight votes. Population 72, research 27, captives 12, time 36 and Council 100 give 247 before the 130% race modifier. |

The replay prints every fleet, targeting, construction, research and ballot command with its turn. For the exact Aerial sequence, start a fresh pack campaign as above, **Save** on T1, close the window, and run the following. Each continuation uses the campaign identity and state from the specified desktop save.

```bash
cp saves/quicksave.json aerial-turn1.json
"$replay" vanilla human-earned human-turn1.json > human-orders.txt
"$replay" heliograph aerial-earned aerial-turn1.json > aerial-orders.txt
"$app" --pack "$pack" --save "$run/aerial-earned/contact.json"
```

### Two decisions to revisit

1. **Research and industry.** Open the Aerial T7 checkpoint below. Visit **Home → Change → Solar Foundry → Add to build list → OK**. Four turns of colony production complete it. Inspect gross production while keeping the same workforce. The M8.2 comparison at seed 1579 measured 9→14 gross and 7→12 net PP with 3 farmers, 2 workers and 3 scientists. To compare the decision in the seed-24 campaign, reload the same T7 save and spend those turns on a colony base instead.
2. **The final vote.** Open the Human ballot. **Abstain (Esc)** leaves a 4–4 tie. **Return to galaxy** continues the campaign. Reopen the same checkpoint and choose Human to elect your ruler. Accept, watch or skip both films, save the ended campaign, continue to the Hall and return to the main menu. Reopen the Hall. Only scores high enough for the local top ten place on the board. Reopening the same ending preserves its original submission.

```bash
"$app" --pack "$pack" --save "$run/aerial-earned/build-foundry.json"
"$app" --save "$run/human-earned/ballot.json"
"$app" --pack "$pack" --save "$run/aerial-earned/ballot.json"
```

For an immediate replay from two fixed test identities, omit the optional input save. The following checks the complete output states, including RNG. The benchmark times 60 strategic turns per case on this machine and excludes load and save I/O.

```bash
for scenario in vanilla heliograph; do
  "$replay" "$scenario" "one/$scenario" > "one-$scenario.txt"
  "$replay" "$scenario" "two/$scenario" > "two-$scenario.txt"
  diff -qr "one/$scenario" "two/$scenario"
done
"$repo/target/release/examples/m5_playtest" --benchmark "$pack" expanse
```

The installed pass covered 820×560 and 1430×840, a 144-star game with 12 empires and 15 ordered overlays, an invalid installation path, pack repair, music and sound controls, absent audio output and movie skip. Historical M4–M7 saves migrated from versions 7, 9, 11 and 15. The tactical frigate retained its round, the Fang report opened a two-turn invasion, the Autolab incident retained its frame decision and the original Human ballot retained four votes. At Xami, buying the 20 PP refit cost 80 BC. Its report opened Courier 17 with the same ship ID and 8 free spaces.

## Milestone 7 crisis branches

Generate both checkpoints from a Small, Advanced, Strategic New Game. Seed 8 uses a Human empire and both switches enabled. The generator assigns a scientist to starting colonies and plays through the intervening turns. Set a disposable profile for audio preferences.

```bash
export ANTARES_PROFILE_DIR="$(mktemp -d)"
cargo run --release -p antares-sim --example m7_crisis -- saves/m7 8 1
cargo run -p antares-app -- --save saves/m7/crisis-8.json
```

At turn 277, Polaris has 3,833 BC in the empire treasury and needs 50 RP over ten turns. Inspect colony #3. Keep its scientist working for 5 RP per turn, or assign that scientist to industry for zero RP. On turn 288 the funded branch retains Polaris and has 4,002 BC. The diverted branch loses the colony and has 3,992 BC. Before physical monster encounters were introduced, the installed-client branches at commit `936bc18` reached the same warning on turn 281 and finished on turn 292 with 4,060 and 4,050 BC respectively.

```bash
cargo run -p antares-app -- --save saves/m7/anomaly-8.json
```

Mirach I has no output during the turn-136 time anomaly. After advancing to turn 147, acknowledge the recovery broadcast and visit Mirach I from Colonies. The scientist produces 5 RP again. **Alt+F10** opens independent Music and Sound controls, mute, preview and output retry. Loading a pre-M7 save enables both switches and anchors its event clock to the saved turn. Previously generated maps keep their existing sites.

## Milestone 7 Orion and roaming encounters

Generate the independent campaign saves from the repository root.

```bash
export ANTARES_PROFILE_DIR="$(mktemp -d)"
cargo run --release -p antares-sim --example m7_orion -- saves/m7 2
cargo run --release -p antares-sim --example m7_orion -- saves/m7 5 roaming
cargo run -p antares-app -- --save saves/m7/orion-scout.json
```

**Scout and return.** Seed 2 starts a Small, Advanced, Strategic Human campaign with both event switches off. Orion is star #15. At turn 3 choose **Engage**. Fleet 3 loses its single scout, frigate #7, in one round. Passing the target keeps the Guardian in orbit. The return save follows colony development, research and 17 battleship commissions at the capital. The empire knows 78 technologies and has 361 BC. Fleet 0 reaches Orion with 13 battleships.

```bash
cargo run -p antares-app -- --save saves/m7/orion-return.json
cargo run -p antares-app -- --save saves/m7/orion-claim.json
```

Choose **Engage** on turn 688. The seven-round report lists Guardian #8 destroyed. Only battleships #5 and #24 survive. Continue to the news. Loknar commands Avenger #27. He brings Psionics. The victory also yields Death Ray, Particle Beam, Damper Field, Spatial Compressor and 100 score points. Turn 689 opens with 647 BC. An empire already at its captain limit still receives the ship, and previously known technologies are excluded from the draw.

In the claim save, open Orion, select the green fourth orbit, choose **Send settlement ship**, send Colony Ship 29 (#28) and confirm **Yes**. Acknowledge the landing and click the flagged fourth orbit. Close the established notice to manage the thirteenth colony on a Huge, Ultra-Rich Gaia world. Its special grants five additional base RP per scientist. Advance to turn 702. Historical saves retain their original maps.

**Defend Imai.** The separate seed 5 Tactical game enables random events. A roaming Space Amoeba attacks Imai on turn 252.

```bash
cargo run -p antares-app -- --save saves/m7/roaming.json
cargo run -p antares-app -- --save saves/m7/roaming-battle.json
```

Engage the incoming ship or open the deployed battlefield directly. Use individual ship orders or **Z → Resolve battle**. In the agent playthrough the defenders held orbit after six rounds. Colony #0 survived to turn 253. The original battle music played at Music 55%. At Music 0%, recording the finish on an isolated output captured the firing sounds. Its laser-cannon cue matched installed SOUND entry 1 with correlation 0.93. The amoeba constructor includes special bit 39. The recovered evidence establishes its presence and the web weapon, and leaves the bit's independent gameplay effect unresolved.

## Milestone 7 Antaran raid and portal expedition

Generate the two independent seed 2 campaigns and the tactical scout. Use a disposable profile for the installed client.

```bash
export ANTARES_PROFILE_DIR="$(mktemp -d)"
cargo run --release -p antares-sim --example m7_antares -- saves/m7 2 huge silicoid
cargo run --release -p antares-sim --example m7_antares -- saves/m7 2 small silicoid strategic raid
cargo run --release -p antares-sim --example m7_antares -- saves/m7 2 huge silicoid tactical scout
cargo run -p antares-app -- --save saves/m7/raid-warning.json
```

**Save Alfirk 2.** On turn 94 the warning gives five turns to reinforce Alfirk. Antaran Fleet 3 carries destroyer #27. Send Fleet 0 to Alfirk or leave it at home. The two arrival saves reproduce the decision with and without the 15 defending ships.

```bash
cargo run -p antares-app -- --save saves/m7/raid-unreinforced.json
cargo run -p antares-app -- --save saves/m7/raid-reinforced.json
```

Engage, read the ship and battlestation losses and continue. Without help, the battlestation falls in three rounds and the colony is destroyed. On turn 99 the Silicoids have 566 BC and the destroyer returns to the offensive reserve. With Fleet 0, #27 is destroyed in two rounds. Ships #14 and #18 are lost, five colonists and four buildings survive, and the Silicoids have 683 BC. The destroyer reserve is empty.

**Attack Antares.** The Huge campaign assigns Silicoid scientists, researches Multi-Dimensional Physics (4500 RP), and builds a Dimensional Portal (500 PP, 2 BC upkeep) on Diphda 3. The portal opens on turn 37. Multiple shipyards send warships to the system. The capital yard has commissioned 27 ships by turn 182, when the treasury holds 625 BC.

```bash
cargo run -p antares-app -- --save saves/m7/portal-departure.json
cargo run -p antares-app -- --save saves/m7/portal-engage.json
cargo run -p antares-app -- --save saves/m7/portal-loss-engage.json
cargo run -p antares-app -- --save saves/m7/portal-tactical.json
```

From departure, press **Home** to fit the map. Click the fleet-count badge at Diphda, select Fleet 0, then choose **All to Antares**. The engage save opens at the same encounter. Inspect the 137 attacking ships and select **Engage**. Both cruisers (#362 and #363), Titan #364 and fortress #365 fall in four rounds. Only 24 Silicoid ships survive. Continue to claim the Antaran victory. The loss branch sends frigate #31 from the same departure. Antares holds in one round and the empire can continue.

The Tactical scout branches at the earlier turn 39 portal. Engage frigate #31 against Titan #39 and fortress #40. Move or use **Z → Resolve battle**. The planet occupies space and the fortress fights beside it. The ship is lost in round one. Full original DOS play from a constructed portal to victory remains unobserved. These are Antares campaigns verified against recovered ship, reserve, bombardment and home-defense rules.

## Milestone 7 Council, endings and Hall of Fame

Use the repository root and one disposable profile for the entire sequence. Ending films use the installed Smacker movies and the system `ffmpeg` executable on PATH. **Escape**, **Space**, **Enter** and **Skip film** advance one film. Music resumes at the score screen. **Continue to Hall of Fame** publishes the score; **Main menu** returns to setup. The title screen also opens the Hall.

```bash
export ANTARES_PROFILE_DIR="$(mktemp -d)"
cargo run --release -p antares-sim --example m7_endgame -- saves/m7 2 3
cargo run --release -p antares-sim --example m7_endgame -- saves/m7 7 3 human
cargo run -p antares-app -- --save saves/m7/council-decision.json
```

**Foreign ruling, seed 2.** The Humans have 1,432 BC on turn 51. The Bulrathi abstain with three votes, the Alkari cast four for themselves, and you control the last three. Seven of ten elect a ruler.

- **Abstain** and **Return to galaxy** to continue without a winner.
- Relaunch the ballot, choose **Vote for Alkari**, then **Accept ruling**. The defeat film leads to **354 points**. The 26 surviving residents, 26 completed fields and 250 time points give 26 + 78 + 250.
- Relaunch `saves/m7/council-ruling.json` and choose **Refuse and fight**. Four Bulrathi colonies, five ships and 157 BC pass to the Alkari. Their totals rise to nine colonies, ten ships and 828 BC. Press **Turn**. On turn 52 the news reports eight settled Alkari systems. The Alkari hold 875 BC and the Humans still control four colonies, three ships and 1,464 BC.

**Win the election, seed 7.** On turn 71 the Bulrathi have cast four votes for the Humans and the Alkari four for themselves. Choose **Vote for Human** and accept. Eight of twelve votes elect the Humans. Play or skip both victory films. The 35 residents, 78 research points, 230 time points and 100 Council points give **443**.

```bash
cargo run -p antares-app -- --save saves/m7/human-ballot.json
cargo run -p antares-app -- --save saves/m7/surrender-decision.json
```

**Conventional defeat.** From the second command open **Races → Alkari → Audience → Gifts, exchanges and demands → Surrender**. Review the transfer, **Deliver terms**, return to the galaxy and advance. On turn 2, the loss film leads to **78 points** from the 26 completed fields. Population and time both score zero. This branch falls below the initial Hall cutoff.

**Antaran score and persistent ties.** From the portal departure described above, defeat the defenders, acknowledge the broadcast and play or skip the two victory films. The score is **1,173**. The 740 colonists and 68 fields contribute 944, time contributes −21 and Antares contributes 250. To reproduce the equal-score check, generate two complete campaigns with distinct fixed IDs, then open each victory and continue to the Hall.

```bash
cargo run --release -p antares-sim --example m7_antares -- saves/m7/first 2 huge silicoid --campaign-id=1001
cargo run --release -p antares-sim --example m7_antares -- saves/m7/second 2 huge silicoid --campaign-id=1002
cargo run -p antares-app -- --save saves/m7/first/portal-victory.json
cargo run -p antares-app -- --save saves/m7/second/portal-victory.json
cp saves/m7/first/portal-victory.json saves/m7/first/renamed-victory.json
cargo run -p antares-app -- --save saves/m7/first/renamed-victory.json
```

Both campaigns rank. A repeat from the renamed file preserves the table. The Hall holds ten rows, admits a tie at the cutoff, and places a newer equal score first. Each interactive New Game receives its own ID from the first save. All branches of that game share one submission. Saves through v14 derive their ID from original star positions in star-ID order. Independent old runs on identical geometry share one submission in a profile. Their resaves carry the derived ID. Pre-v15 saves have no cumulative capture or credited-elimination history for the score.

The agent reopened the M4 boarding and orbital saves through turns 205 and 202, the M5 frontier and incursion through turns 6 and 86, and the M6 emissary and incident through turns 77 and 235. Replaying from a migrated resave agreed with continuing each original checkpoint. The v14 portal departure and victory produced the same campaign ID and the same 1,173 points.

## Milestone 6 agent playtest

Open the existing checkpoints with the current client. To regenerate the exact M6 decisions from the repository root, use the M6 milestone commit. Its Small, Average, Strategic campaign uses seed **209** and ordinary Human orders against the Alkari and Bulrathi. Replaying those orders from New Game under M7 changes the diplomatic and espionage outcomes, and the campaign ends before the historical Autolab incident. The following commands recreate both M6 decisions for the current client.

```bash
m6_source=$(mktemp -d)
git archive 3d8c6cc | tar -x -C "$m6_source"
cargo run --release --manifest-path "$m6_source/Cargo.toml" -p antares-sim \
  --example m6_playtest -- "$PWD/saves/m6"
```

### Answer the Alkari emissary · about four minutes

```bash
cargo run -p antares-app -- --save saves/m6/emissary.json
```

1. Close the turn summary if it is open. On turn 75, open **Races**, select **Alkari** and **Accept** their non-aggression pact. Advance twice. Check the pact in Races and the Human treasury of **1,356 BC**. Relaunch, choose **Refuse**, and advance twice. There is no pact on this branch. The same two treasuries reach 1,356 and 846 BC.
2. Relaunch, accept the pact, then request **Trade** in the Alkari audience on the same turn. Open the treasury and inspect the agreement. Both partners initially pay **6 BC**. By turn 84 the Humans receive **9 BC** and the Alkari receive **6 BC** per turn.
3. The generator spends **200 BC** on a freighter fleet after recovering startup losses and earning **207 BC** through trade. On the war branch, the account closes and the Alkari plan an invasion. On the peaceful branch, the Humans give Cloning Center for the previously missed Research Laboratory on turn 202. Haedus 1 builds it on turn 203.

### Attribute a theft · about four minutes

```bash
cargo run -p antares-app -- --save saves/m6/incident.json
```

1. The Human colony at Haedus trained twelve spies. At turn 233 the espionage network has stolen **Autolab** from the Bulrathi. Open **Races → Bulrathi**. Choose **Implicate Alkari**. Read the report, then open the construction list at **Haedus 1**, queue the Autolab and buy its remaining work. End the turn and inspect the completed structure.
2. Relaunch and choose **Leave evidence intact**. The Bulrathi now blame the Humans. On the framing branch their report instead links to the Alkari government. The generator plays the victim’s diplomatic response as well. Its stop-spying demand to the Alkari succeeds. On a separate sabotage branch a Human replacement returns the network to twelve agents, and the Bulrathi lose the Space Academy at Miaplacidus 1.

### Check the cost of command · about two minutes

The same generator hires Houri for **40 BC** plus **1 BC per turn** and Kher for **200 BC** plus **2 BC per turn**. Returning Houri from Alcyone to Haedus takes five turns. On turn 165 Haedus 1 has **9 PP** before she arrives, **10 PP** on duty and **9 PP** if recalled. Alcyone's smaller workforce rounds to the same output on either branch.

To inspect the ship comparison, open the generator’s additional `saves/m6/command.json` with the same `--save` option. In **Officers**, select **Kher**, on duty aboard Destroyer 13 (#12). His Weaponry adds **10**. In the two generator battles at Uridim, the identical destroyer defeated Bulrathi Scout 8 (#7) in **three rounds with zero damage** with Kher, or in **six rounds with eight structure damage** after recall. The same checkpoint also has Black Razor’s offer. **Reject**, then **Leaders → Black Razor → Hire** and selecting Alcyone in the orbital view exercise the 30-turn wait, 380 BC fee, 4 BC salary and five-turn transfer. After five turns, click the administrator arrival report in **Info → Turn Summary**. It opens Black Razor on duty at Alcyone with 65 XP and a 4 BC salary.

### Continue historical saves

The saved M4 boarding and orbit decisions (version 7) and M5 frontier and incursion campaigns (version 9) can be launched with their existing commands below. The final simulation took the M4 boarding save from turn 203 to 205 with battleship #0 captured, and the orbit save from 200 to 202 after refraining. The M5 frontier and incursion saves advanced from 4 to 6 and 84 to 86. All four continuations reloaded to identical states. Start a new Advanced game to see starting officer offers. Older saves gain the ordinary visiting roster as play continues.

## Milestone 5 agent playtest

From the repository root, generate the two local saves. The generator plays the opening turns through normal commands, verifies both decisions at Fang and runs a separate ten-empire campaign. Relaunch a save to try its other branch.

```bash
cargo run --release -p antares-sim --example m5_playtest -- saves/m5
cargo run -p antares-app -- --save saves/m5/frontier.json
cargo run -p antares-app -- --save saves/m5/incursion.json
```

### Race the Alkari to Sadalsuud I

Small, Average civilization, Strategic, Human and Alkari, seed 209. From New Game, send Fleet 1 to Sadalsuud (star 21) on turn 1. The save opens on turn 4, stardate 3500.3. Your colony ship #2 is in orbit and an Alkari settler is one turn behind it.

1. Open **Planets**, select **Sadalsuud I** (planet 67), dispatch the local colony ship and answer **Yes**. Acknowledge landing and keep the system name. By turn 6 the Alkari still have colony ship #5 and have redirected it to another eligible orbit.
2. Relaunch the frontier save and advance one turn without deploying. The Alkari found their second colony at Sadalsuud I. Inspect the surveyed planet from **Planets**. By turn 28 their colony employs a worker and has built Marine Barracks. The generator prints the rival’s private account so you can verify how they paid for it. Their treasury holds 349 BC with +18 BC income, one freighter delivering food and four free.

### Defend Fang I or let the invasion land

Small, Advanced civilization, Strategic, Human with Alkari and Bulrathi, seed 10. The generator advances to turn 84, stardate 3508.3, taking defensive encounters and passing optional offensives. The Bulrathi built troop transport #10 on turn 9. Following an earlier defeat, their shipyard built replacement cruiser #16 on turn 83. Both are now in Fleet 16, two turns from Fang. Keep the encounter in Strategic mode for these results.

1. Open **Info → Turn Summary**, then click **Approach to Fang · Fleet 16 · 2 detected · ETA 2 turns**. Inspect Fang and choose **Send fleet 2 from Almaaz**. Its two battleships and frigate take one turn. Close the system window and advance to 3508.4. Fleet 2 arrives. Close the summary and advance again.
2. Choose **Engage**. The Humans hold orbit in one round. All three defenders survive, cruiser #16 is destroyed and transport #10 retreats to Larawag. After **Continue**, return to **Info → History** and enable **Data table**. Compare Bulrathi Fleet at 3508.3 and 3508.4, the last two completed turns. The cruiser loss takes the score from **140 to 60**. Fang I retains its five Human residents.
3. Relaunch the incursion save. Leave Fleet 2 at Almaaz, advance twice and resolve the encounter. The Bulrathi take Fang I. In **History → Data table**, the Human population falls from 36 to 31 as the five residents come under occupation. At Fang I, four Bulrathi marines garrison it, transport #10 is expended and cruiser #16 remains in orbit. The Bulrathi fleet score goes from **140 to 120**. On turn 87 their treasury holds 1,376 BC on this branch and 1,367 BC on the defended branch. Both branches produce a new objective, planet 56.
4. Reopen **Turn Summary** after the battle. The dated approach remains readable. **History** lets you combine any of four series or read their raw values. Clear all four, return to the map and reopen Info to restore them. Old saves start recording at the first turn completed after loading.

### Larger empires, turn times and older saves

The generated Huge game uses seed 1, ten empires, Advanced and Strategic. In 60 turns it reached 74 colonies across 120 stars and seven AI-to-AI changes of ownership. Psilon took Toliman IV on turn 9 and Alfirk I on turn 59. The generator checks three turns against independent save/reload continuations. For a twelve-empire History and Statistics roster, start a Huge Advanced Strategic game with twelve empires, seed 1 and the omniscient Elerians. Advance a turn for the first History sample. Check the legend and scroll the data table at full size and after resizing.

```bash
cargo run --release -p antares-sim --example m5_playtest -- --benchmark
```

The benchmark times 60 turns including strategic encounter decisions and excludes startup and save I/O. On the implementation machine the median / 95th percentile were **0.85 / 1.21 ms** for Small (three empires), **7.31 / 9.44 ms** for Huge (ten) and **9.99 / 13.03 ms** for Huge (twelve).

The original M4 saves below also finished their pending decisions in the M5 client. At Wazn, the captured battleship survived and retreated to Regulus. At Alderamin, bombarding once, halting and landing expended transport #13 and preserved #14 with four troops aboard. The original files are still available for replay.

## Milestone 4 agent playtest

Run these commands from the repository root. The first plays three campaigns through normal orders and writes local JSON saves. The next two open the tactical and orbital decisions separately. Relaunch either command to replay its branches.

```bash
cargo run -p antares-sim --example m4_playtest -- saves/m4
cargo run -p antares-app -- --save saves/m4/boarding.json
cargo run -p antares-app -- --save saves/m4/orbital.json
```

All three journeys use a Small galaxy, Advanced civilization, two empires and seed 6. The first two start as Humans and the assault starts as Bulrathi. All three face the Alkari. The generator prints physical ship IDs, turn reports and both post-occupation budgets. Save names below refer to that output directory. The two primary saves open with a decision pending. Both published M3 saves also reopened in the M4 client. An invalid install directory exits with the accepted path options, `--data-dir` and `ANTARES_DATA_DIR`.

### Wazn in Strategic mode

Launch `cargo run -p antares-app -- --save saves/m4/strategic.json`. Human Fleet 1 is at Wazn (star 13, planet 40) on turn 3. **Pass this target** returns six ships to the campaign at peace on turn 4. Reload and choose **Declare war and engage**. After two rounds the Alkari hold. Human ships #3, #4 and #5 are lost. Alkari #0 is intact and #1 and #2 each have 14 structure damage. Continue and advance to turn 5. The three defenders remain and Human ships use zero command points. To issue the approach yourself, open `strategic-launch.json` and order Fleet 1 to Wazn.

### Manual flight and a prize in Tactical mode

- Open `tactical.json` for the Human campaign on turn 8. The yard delivered Frigate #6 and Destroyer #7. Approach with the frigate, launch a nuclear salvo with the destroyer, then order both to retreat. Both reached Regulus (star 6) on turn 11 with their IDs and hulls intact. From the same save, **Auto** and **Z → Resolve battle** both lost #6 and #7 after three rounds. Alkari Cruiser #2 took seven armor damage. The generator compares the two autonomous paths through final state and RNG.
- Open `boarding.json` for the Bulrathi campaign on turn 203. Boarding cruiser #10 has Battleship 1 (#0) immobilized one cell away. Choose **Board**, leave the party at ten, choose **Capture**, then **Z → Resolve battle**. Three marines occupy the prize. The Alkari hold at round 50. The captured ship retreats toward Regulus with 50 armor and 28 structure damage. Choose **Continue**, open **Fleets**, and inspect #0 for its Alkari builder, crew and fit. Select only that ship to see its scrap quotation. In transit, scrapping the battleship releases four command points and returns zero BC.
- Relaunch `boarding.json` and choose **Board → Raid**. All ten marines return after six system hits and the Alkari retain #0. To operate the tractor yourself, open `tractor.json` in round 2, select only the tractor bank, fire at the selected ship and finish the activation. The link persists across activations. The missile escorts can attack at range but lack the boarding cruiser's tractor.
- Open `colony-assault.json` and choose **Z → Resolve battle** to see how this fleet earned its second checkpoint. At Alderamin 2 the escorts destroy the Battlestation in three rounds. Transports #13 and #14 hold orbit. The generator also scuttles the escorts in a replay. Both transports are then lost.

### Alderamin 2 from orbit

Open `orbital.json`. On turn 200, Bulrathi Fleet 1 holds orbit above Alkari colony #2 (star 0, planet 1). The planet still has five residents, two marines, Hydroponic Farm and Marine Barracks. Two transports carry eight troops. Replay each row from this save.

| Order | Result | Turn 201 colony and accounts |
| --- | --- | --- |
| **Cancel** to refrain, then **Continue** | The Alkari retain the blockaded colony, both facilities and their garrison. Both Bulrathi transports hold orbit. | Four Alkari residents after deprivation. Bulrathi 125 BC (−25/turn), Alkari 3,281 BC (+19/turn). |
| **Bombard** once, **Halt**, **Invade** | The hit kills a marine. Eight invaders defeat the remaining marine and one militia. All eight attackers survive. Four stay aboard #14 and four garrison the world. #13 is expended. | Bulrathi retain Hydroponic Farm. Marine Barracks is removed on capture. Resident #18 is lost to deprivation during turn processing. Bulrathi 138 BC (−13/turn), Alkari 3,276 BC (+18/turn). |
| **Drop all**, then **Continue** | Bombardment destroys both named facilities, both marines and all five residents. Both transports survive. | The planet is uncolonized. Bulrathi 125 BC (−25/turn), Alkari 3,276 BC (+18/turn). |

After landing, continue to the turn report and click the Alderamin 2 entry. Its four Alkari residents are #16 and #17 farming, #19 researching and #52 working. The occupation panel shows 30/240 assimilation and four garrison marines. Select #16, then **Scientist**. Local research changes from 2 to 3 RP. Return to the map and advance seven more turns, closing each report. On turn 208 the report identifies #19 as assimilated. That resident retains Alkari species and origin and now has Bulrathi allegiance.

### Comparisons and verification

- Initiative 15 beats 14 for speed 12/+30 offense versus speed 8/+60. Strategic shields absorb each hit separately, and a surviving defender holds at round 50. The tactical tests resume a waiting ship or ordnance in flight and compare the resulting shield face, next activation and legal orders. Fighter bays can intercept hostile salvos and recover survivors. Anti-missile launchers carry twenty rockets apiece.
- Each vanilla transport carries four marines on delivery from a yard with Marine Barracks. A ground victory reserves one garrison marine, then returns whole transport loads in reverse fleet order and lands the remainder up to the garrison cap. The defended-loss fixture expends the transport when four marines lose to armor.
- At an unshielded planet, ten eight-damage nuclear missiles with two salvos yield 160/100 = 1 conventional hit in Tactical. Three Strategic rounds yield 240/40 = 6. A Barrier Shield absorbs each missile. The ground fixtures also exercise telepathic eligibility, a working versus disabled Stellar Converter, rebellion and final-colony elimination.
- A Bulrathi Dictatorship adds 30 assimilation points per turn. The ordinary 240-point threshold takes eight turns. With an Alien Control Center it takes two. A Democratic colony refuses eradication.
- Run `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo test --workspace`. Regenerating replays the orbital choice and the post-transfer save through subsequent reports, resident IDs and empire accounts.
- The installed-client playtest covered the map, original ship and station art, battlefield controls, orbital choices and occupied surface at 1600×900 and 1000×640. The defense installations have individual targets on the Antares grid. Exact original station weapon mixes, pilot choices and action-by-action damage beyond the worked cases remain unverified. The original native campaign evidence also lacks a complete transported landing at this particular armed world.

## Milestone 3 playtest · about ten minutes

Generate the two checkpoints from the repository root. The generator plays both campaigns through ordinary commands and checks the alternative outcomes. Regenerating resets the two M3 starting positions.

```bash
cargo run -p antares-sim --example m3_playtest -- saves/m3 1
```

### Four minutes at Hadar II

```bash
cargo run -p antares-app -- --save saves/m3/frontier.json
```

Pre-Warp, Tactical, Human, Small, one empire, seed 1. The campaign earned its foundations, fitted Wayfarer 1 with extended tanks, surveyed Hadar and sent Outpost Ship 3 to its second orbit. The save opens on turn 67. Capella is near the middle of the map and Skat is near the lower right. **Save** records the current position in the game's quicksave slot. You can also relaunch the command above to revisit the checkpoint.

1. Select the fleet marker beside **Capella**. Fleet 0 contains **Sentinel 2** (#1). Right-click **Skat**. The ship has 4 pc of range and the order is refused.
2. Advance one turn and close the report if it appears. At **Establish outpost**, choose **No**. Outpost Ship 3 survives at Hadar. Try the same Skat order.
3. Reload the checkpoint. Advance one turn and choose **Yes**. Hadar II now supplies ships. The empire still has one populated colony. Select Capella's fleet marker and right-click Skat again. The panel shows **Skat · 4t** and the ship still has 4 pc range. Advance four turns. The turn-72 state has Sentinel at Skat and the report links to the arrival.

### Six minutes at Xami 3

```bash
cargo run -p antares-app -- --save saves/m3/modernization.json
```

Advanced, Tactical, Human, Medium, two empires, seed 1. On turn 46 the treasury holds **1,935 BC**, with **31 of 29 command** in use. Xami 3 built Courier 17 and Vanguard 18. Vanguard is on duty at Rhombus. After earning Stealth Field the empire published Courier II. Both existing frigates still carry their original laser fit.

1. Open **Colonies**, scroll to Xami 3 and click its production. Choose **Refit → Fleet orders** and type **Courier** in **Find ship**. Click **Courier 17** (#16). The roster selects Xami 3 and Courier II. Compare its **24 PP** installed fit with the **34 PP** replacement. Refit costs **20 PP** and the estimate is **seven turns**. Search for **Vanguard** to inspect the unchanged sister (#17).
2. Select Courier again and choose **Refit this ship…**. Cancel once and verify the ship is still available. Confirm the second time. The order replaces the first Trade Goods entry. The yard holds #16 and the empire uses 30 command.
3. In the same window choose **Buy Refit Courier 17 … for 80 BC**. Cancel, then accept. The treasury falls to **1,855 BC** and Courier remains in the yard. Return to the map. Use **Save**, then **Load**, then advance one turn. Open the refit report. It takes you to **Courier 17, #16**, with its laser, Stealth Field and **8 space free**. Trade Goods follows at Xami. Industry alone returns the same ship on turn 53.
4. To compare a new hull, relaunch the checkpoint. Open **Home colony** (Rhombus 1) → **Change**. Remove Trade Goods from the build list, select **Courier II** in Ships, choose **Add to build list**, then **OK**. Advance two turns. The launch report opens **Courier II 19 (#18)**. Rhombus sends it toward Xami under its saved relocation order. The veteran stays available and command usage rises to **32**.

The same generator plays a separate spending branch. Funding frigates across the empire produced **55 of 29 command**, 30 BC and projected income of −225 BC on turn 48. The first sale retired Vanguard 64 (#63) for 6 BC. Twelve more 6 BC sales followed. Reloading reproduced the payment, selected ships and reports.

## Milestone 2 playtest · about 10 minutes

From the repository root, generate both checkpoints once. This plays two seeded games through normal commands and writes the saves under `saves/m2/`. Run it again to restore the original positions. The checkpoint generator uses the headless system names. Starting the same seeds in the desktop client uses your installed star names.

```bash
cargo run -p antares-sim --example m2_playtest -- saves/m2
```

### Frontier · about six minutes

```bash
cargo run -p antares-app -- --save saves/m2/frontier.json
```

1. Open **Colonies** from the galaxy console. On turn 41, Pollux Prime exports five food to Caph IV using all five freighters. Caph IV has five workers, 11 spendable PP per turn and **11/60 PP** stored toward a Hydroponic Farm. Open **Surface** to inspect gross production and cleanup. Move a worker to science, check the change to the Farm's five-turn estimate, then move the same resident back.
2. In **Colonies**, select Pollux Prime's first scientist, **#7**. On Caph IV click **Send selected resident here**. The trip takes **three turns**. Decline to keep food flowing, then reopen and confirm to try the other outcome. The five freighters now carry the scientist. Caph IV has five unmet food despite the surplus at home. Go to **Galaxy → Save** to preserve this decision in transit.
3. Reopen the list and choose **Buy** at Caph IV. The quote is **155 BC**, with **580 BC** in the treasury. Close the quote, reopen it and confirm. Cash drops to **425 BC** and the Farm shows **49 paid PP**. End the turn and click the Farm completion report. Hover the Farm on its terrain. Its two food cut the next shortage from five to three.
4. Continue to arrival. On this branch the second turn reports the loss of resident #37. On the third turn #7 arrives, three freighters carry food and two are free. Use **Galaxy → Load** to replay the in-transit decision. To try leaving the freighters on food duty, relaunch the original checkpoint. Buying the Farm on that branch reduces deliveries from five to three without the interruption.
5. To develop the region further, queue **Colony Base** at Pollux Prime. Allow production to accumulate or buy the remaining work when affordable. When the base completes, select **Pollux II** in the orbital view, confirm the environmental details and acknowledge the landing. Move the new resident to industry in **Colonies**. The treasury button on the rail opens the tax-rate selector.

### Developed empire · about four minutes

```bash
cargo run -p antares-app -- --save saves/m2/developed.json
```

1. Accept the existing traits on the Evolutionary Mutation board and choose a research project. Open **Colonies** and sort by **Production**. Enter Naga Prime to inspect its orbital Star Base and ten ground buildings. Hover a structure to see its name or click for its sale quote. Naga II is the former desert, now Gaia. Naga V was a gas giant and now supports a settlement with three fixed android specialties.
2. Before advancing, open Naga Prime at your display’s fullscreen resolution. Count **8 farmers, 8 workers and 2 scientists**. Each portrait, including the last in each row, should be fully visible between the metal dividers and centered vertically on its job label. Shift-click the rightmost farmer and click **Worker**. Check for 7 farmers and 9 workers, then drag that resident back to **Farmer**. Resize the window smaller and check the portraits and selection outline again.
3. At Naga Prime the **Galactic Cybernet** has 31 stored and 219 paid PP. End the turn. The reports show the Cybernet completed and Auto Build selected a **Recyclotron**. Follow the report back to Naga Prime. Compare its **91 RP** with the prior **68 RP**.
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
| Wheel, +, or − | Zoom. The wheel keeps the point under the cursor in place. |
| Home or Fit | Fit the galaxy to the viewport. |
| R or Research | Choose research. |
| Space, Enter or Turn | End the turn from the map. |
| F10 | Write the campaign's standalone quicksave from the map. |
| Alt+F10 | Open or close audio output controls. |
| Escape | Close the current panel or discard the construction draft. |

## Milestone 1 playtest · about 10 minutes

Start a **new** Small galaxy with **4 empires**, **Human**, and seed **42**. Existing saves keep the star names they were created with.

1. Inspect the stars around Sol. Zoom over a star with the wheel and use **Fit**. Select the scouts and click a portrait to inspect range. Send them to a nearby system in range.
2. End turns until the arrival report. Inspect the surveyed orbits and choose an unoccupied rocky world. Send the colony ship and advance until it arrives.
3. Choose the orbit at arrival and answer **Yes**. Acknowledge the landing and any first-system name editor. Enter the flagged planet, close its established notice, then click **Change**. Add **Marine Barracks** and confirm with **OK**. Try a worker assignment and read gross PP, cleanup and spendable PP. For example, eight unmodified worker PP on a Tiny world require three cleanup, leaving five PP for construction and a twelve-turn estimate for 60 PP. Actual output depends on the site and its residents. Check the food account before ending the turn.
4. Return to the map and check the scouts' fuel boundary around both colonies. Keep the frontier fed, watch the current ETA and follow the barracks completion report back to its surface.
5. Use **Home colony** to open Sol. Assign a scientist, add a Scout in **Change**, then **Cancel**. Reopen **Change** to verify the draft was discarded. Add the Scout again and confirm with **OK**. Open **Research** on the map. Research **Reinforced Hull** in Advanced Engineering, then choose **Automated Factories** when the next Construction field opens. The chance of breakthrough depends on stored and current research.
6. **Save**, note the stardate and current projects, advance a turn, and **Load**. Verify those values and continue playing. Try a larger new galaxy and resize the window to check framing, zoom, and text readability.

The [six original screen references](.local/references/moo2/strategic-sequence.jpg) show the visual targets for the playthrough.
