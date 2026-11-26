# Antares 4X — 1.0 Roadmap

[View the illustrated community roadmap](art/antares-road-to-1-0.png)

Antares 4X targets **1.0 spiritual and functional parity** with Master of Orion II (single-player, widescreen, original Steam/GOG LBX art/audio, moddable TOML data packs, no 1996 DOS limits).

**Current status after M21.** All 33 tickets across the 13 presentation milestones are Done. M9–M17 covered the screen inventory. M18–M21 addressed findings from independent review, including historical save compatibility, secondary controls, colony founding and scenery, travel estimates, discovery animation and scene audio. The combined client is ready for Nick’s release playthrough. [Final independent review](presentation-audit.md#final-independent-review) · [Human acceptance](https://linear.app/corvyd/issue/COR-1581)

The [presentation and release audit](presentation-audit.md) tracks individual controls and gameplay gaps, including command lettering, the galaxy deck, direct colony entry and which ships a fleet order moves. Presentation work is grouped by screen, starting with the Galaxy screen and its System and Fleet popups. Screens can be reviewed directly from a menu or saved state.

The [whole-game design](game-design.md) describes the original campaign and its evidence. The M1–M8 subsystem specs are linked below. For presentation milestones, the screen inventory and original references supply the brief. The implementing agent fills in control-level acceptance checks while working on the assigned screens.

## Tactical combat matches the original

This milestone covers manual and automatic fleet battles, carriers and boarding, defended colonies, special equipment, monsters and Antarans, through the return to the campaign. Completion requires the full encounter comparisons and Nick's judgment that the running battles feel faithful to MOO2. The specification includes original-game recordings, worked rules and the human playtest. [Tactical combat specification](specs/tactical-experience.md)

---

## M1 — Playable Widescreen Core Loop
**Spec:** [`docs/specs/m1-core-loop.md`](specs/m1-core-loop.md)  
**Tickets:** `COR-1545`, `COR-1546`, `COR-1547`  
**What you can play:** Launch a native widescreen client backed by Steam MOO2 LBX star/planet sprites, generate Small–Huge galaxies, pan/zoom the star map, scout unexplored stars, colonize new planets, manage colony jobs and build queues, research starter techs, advance turns, and Save/Load to versioned JSON.

## M2 — Full Colony Economy & Population
**Spec:** [Full colony economy and population](specs/m2-colony-economy.md)

**Tickets:** `COR-1548`, `COR-1549`, `COR-1550`, `COR-1551`.

**What you can play:** Full MOO2 planet & colony mechanics — all climates, gravity penalties, mineral richness, multi-species colonists, drag/assign Farmers/Workers/Scientists, freighter fleets & colony food sharing, starvation, morale, pollution, housing, trade goods, empire tax rate & buyouts, full vanilla building catalog, and an illustrated Colony Screen using LBX planet backdrops and building art.

**Campaign scope:** Run several specialized worlds from the Colonies screen, use Auto Build, earn colony improvements through research, and pay fleet command upkeep. M2 brings these parts of M3 and M5 forward so the colony campaign is playable from New Game through a developed empire.

## M3 — Tech Tree, Ship Designer & Refit
**Spec:** [Research, ship design and refit](specs/m3-tech-and-ships.md)

**Execution order.** [COR-1553](https://linear.app/corvyd/issue/COR-1553) → [COR-1554](https://linear.app/corvyd/issue/COR-1554) → [COR-1555](https://linear.app/corvyd/issue/COR-1555) → [COR-1552](https://linear.app/corvyd/issue/COR-1552).

**What you can play.** Start Pre-Warp and earn the first ship that can leave home, or start Advanced and modernize a fleet spread across several worlds. Research across eight disciplines through hyper-advanced tiers, choose between competing applications, design and build ships in Tactical mode, or use standard designs in Strategic mode. Send a survey expedition, discover technology at an artifact site and deploy an outpost that puts new systems within reach. Use two shipyards to compare a refit with a replacement and see the cost in turns, money and command points.

## M4 — Tactical Space Combat & Invasion
**Spec.** [Fight for a colony and keep it](specs/m4-tactical-combat.md)

**Execution order.** [COR-1557](https://linear.app/corvyd/issue/COR-1557) → [COR-1558](https://linear.app/corvyd/issue/COR-1558) → [COR-1559](https://linear.app/corvyd/issue/COR-1559) → [COR-1560](https://linear.app/corvyd/issue/COR-1560).

**What you can play:** Widescreen turn-based tactical combat grid with initiative, ship facing/movement, beams, missiles, torpedoes, fighters, ship specials, directional shields/armor/internal damage, star bases & missile bases, orbital bombardment, ground troop invasion & assimilation, tactical combat AI, and instant Auto-resolve.

## M5 — AI Opponents & Empire Management
**Spec.** [Compete with empires that can run a campaign](specs/m5-ai-and-empire.md)

**Execution order.** [COR-1561](https://linear.app/corvyd/issue/COR-1561) → [COR-1562](https://linear.app/corvyd/issue/COR-1562) → [COR-1563](https://linear.app/corvyd/issue/COR-1563) → [COR-1564](https://linear.app/corvyd/issue/COR-1564).

**What you can play:** Real multi-empire campaigns against strategic AI opponents (scouting, expansion, colony management, ship design, offensive/defensive fleet staging, difficulty levels) plus empire overview screens: Colonies list, Info/Graphs and Turn Summary, with rival activity visible in the Planets and Fleets views introduced in M3.

## M6 — Diplomacy, Espionage & Leaders
**Spec.** [Govern a galaxy of rivals, agents and officers](specs/m6-diplomacy-espionage-leaders.md)

**Execution order.** [COR-1569](https://linear.app/corvyd/issue/COR-1569) → [COR-1570](https://linear.app/corvyd/issue/COR-1570) → [COR-1571](https://linear.app/corvyd/issue/COR-1571) → [COR-1572](https://linear.app/corvyd/issue/COR-1572).

**What you can play:** First contact, Audience screen, diplomatic relations & treaties (Trade, Research, NAP, Alliance, Peace, War), trading techs/systems/tribute, spying (Hide/Espionage/Sabotage/Framing), and hiring/assigning/leveling Ship and Colony Leaders.

## M7 — Events, Antarans, Council & Audio
**Spec.** [Decide the fate of the galaxy](specs/m7-events-endgame-audio.md)

**Execution order.** [COR-1574](https://linear.app/corvyd/issue/COR-1574) → [COR-1575](https://linear.app/corvyd/issue/COR-1575) → [COR-1576](https://linear.app/corvyd/issue/COR-1576) → [COR-1577](https://linear.app/corvyd/issue/COR-1577).

**What you can play:** Random galactic events (plague, comet, supernova, pirates, space monsters, wormholes), Orion Guardian battle & rewards, Antaran raids and Antares portal victory, Galactic Council elections, conquest/defeat/score/Hall of Fame screens, and original LBX sound effects + music playback.

## M8 — 1.0 Polish, Modding SDK & Playthrough
**Spec.** [Make a game of your own and finish it](specs/m8-modding-and-polish.md)

**Engineering.** [COR-1578](https://linear.app/corvyd/issue/COR-1578) → [COR-1579](https://linear.app/corvyd/issue/COR-1579) → [COR-1580](https://linear.app/corvyd/issue/COR-1580). **Human acceptance.** [COR-1581](https://linear.app/corvyd/issue/COR-1581).

**What you can play:** Full New Game & Custom Race wizard, mod pack loader (`mods/`) with schema validation CLI and a playable example expansion mod (new race, tech branch, and oversized galaxy preset), widescreen UX polish/hotkeys/tooltips, and a complete start-to-finish human campaign playthrough from Turn 1 to Victory.

---

## Post-1.0 Horizon (Explicitly Deferred Until After M8)
- Revamped high-res / shader-powered tactical combat visuals (`wgpu` custom render pass)
- Modern tactical/strategic AI upgrades and optional quality-of-life automation
- Steam Workshop / community mod packaging and richer scripting hooks
- Optional multiplayer / hotseat / PBEM
