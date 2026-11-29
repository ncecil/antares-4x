# Antares 4X — Agent Operating Guide

Antares 4X is an open-source, data-driven, widescreen remaster engine for **Master of Orion II** written in Rust.

**Mission:** Reach **1.0 spiritual and functional parity** with Master of Orion II — using the player's own Steam/GOG install read-only for original LBX art and audio — on a clean architecture that removes 1996 DOS limits (640x480, 8 empires, 72 stars, hardcoded tables) so widescreen, huge galaxies, stronger AI, revamped tactical visuals, and fan mods work naturally.

We are **not** building a byte-exact DOS emulator or matching x86 register/stack state or 1996 `.GAM` binary layouts.

### Which branch to target

- **`main`** is the default for remaster development. Put deliberate changes to the original rules, balance, or presentation here.
- **`faithful`** is the long-lived target for matching the original MOO2 player experience. Land parity fixes here using the reference evidence in section 3. Cherry-pick individual fixes onto `main` when they fit the remaster’s design.
- **`faithful-baseline`** is the fixed tag for the playable build where the branches split. Use it to compare either branch with that build.

---

## 1. Architecture & Code Invariants

- **Lean Rust workspace — no Bevy, no Godot.** Keep incremental compiles and tests fast (~1–3s).
  - `crates/antares-sim`: Pure headless simulation + data schema. Zero graphics, windowing, or OS-install dependencies. Must run deterministically from a seed and serialize cleanly to versioned JSON.
  - `crates/antares-assets`: Read-only MOO2 install discovery and LBX archive/sprite/palette/audio decoding. The desktop client requires original LBX assets. Headless simulation and synthetic decoder tests run without an installation.
  - `crates/antares-app`: Widescreen native desktop client (`eframe`/`egui` + custom 2D/GPU canvas). Thin over `antares-sim`: translates UI actions into explicit `PlayerCommand` calls and renders `GameState` + `AssetAtlas`.
- **Typed ID handles, never pointer graphs.** Use small copyable IDs (`EmpireId`, `StarId`, `PlanetId`, `ColonyId`, `FleetId`, `ShipId`, `DesignId`, `LeaderId`) indexing into `Vec` or `BTreeMap` inside `GameState`. Use `BTreeMap` (not `HashMap`) anywhere iteration order can affect simulation outcomes, RNG draws, or serialization.
- **Data-driven from day one.** Races, traits, techs, buildings, hulls, weapons, specials, galaxy sizes, and events live in `data/vanilla/*.toml` (Pack 0) loaded via `serde`, designed to be overridden or extended by mods. Never hardcode vanilla item lists or 1996 array caps (`MAX_STARS = 72`, `MAX_PLAYERS = 8`) in simulation structs.
- **Explicit command boundary.** All player and AI mutations pass through `GameState::apply_command(...) -> Result<Vec<TurnEvent>, CommandError>`. No silent failures, no UI-side state mutation, no hidden globals.
- **No deny-by-default crash guards.** Handle invalid player inputs cleanly with typed `CommandError`s and surface them in the UI. Do not panic or abort on unimplemented edge cases; log or return structured errors.

---

## 2. How We Use Linear

Linear (`Corvyd` team, project `Antares`) is the source of truth for roadmap status, milestones, and active work. Git (`docs/`) is the source of truth for architecture and technical specs.

- **Explicit bounded run — up to one milestone per session.** Work through the explicitly requested ticket or ordered list of tickets within the current milestone (e.g., `COR-1546`, then `COR-1547`), reading `AGENTS.md`, `docs/architecture.md`, and the exact spec sections linked in each ticket. Make **one clean commit per ticket**, update Linear after each ticket, and **stop** when the requested list is complete (always stopping at the milestone playtest gate) or immediately if you hit a blocker.
- **Ticket lifecycle (for each ticket in the run):**
  1. Move the ticket to **In Progress** when starting.
  2. Reference the ticket ID in your commit message (e.g., `COR-1545: implement M1 headless simulation and TOML content loader`).
  3. When every acceptance criterion passes, commit, move the ticket to **Done**, and post a short summary comment (what changed, commands run, any follow-up notes) before moving to the next ticket in the list.
  4. If the original behavior cannot resolve a missing spec decision, or work is blocked on a failing check you cannot resolve cleanly or an architectural contradiction, leave the ticket **In Progress**, post the blocker in a Linear comment, and **stop immediately** — do not continue to downstream tickets or invent ad-hoc workarounds.
- **No self-spawning ticket factories.** Implementation agents must **not** create sub-tickets, spin up autonomous 24/7 loops, or start the next milestone on their own. Scope changes, new tickets, and milestone transitions happen deliberately at milestone boundaries with Nick.
- **Right-sized commits, milestone-sized check-ins:** Keep each ticket sized for a focused, reviewable commit (~2–4 vertical tickets per milestone), bundling schema, logic, tests, and wiring together so every commit leaves the workspace compiling and tested. Human review and playtesting happen at the milestone boundary rather than between every individual ticket.

---

## 3. Specs & Using the `open-moo-2` Reference

- Implement against `docs/architecture.md` and the current milestone spec in `docs/specs/`.
- `../open-moo-2` (a local sibling checkout, when present) is a **read-only reference library** (original LBX formats, audio formats, MOO2 gameplay formulas, and captured screens). For presentation work, the [local screenshot gallery](.local/references/moo2/index.html) links each frame to its source in an `open-moo-2` worktree. The saved-play notes in that project’s `docs/` explain how the screens were reached.
- **Never** modify anything in `../open-moo-2`, and **never** do open-ended reverse engineering of `Orion2.exe` during an implementation ticket. When the written spec or design is ambiguous, missing a rule, or conflicts with evidence of original behavior, trace the relevant tables, routines, and recorded actions in this reference. Use the recovered original behavior, continue the ticket autonomously, and note the decision and source in the final summary. On `main`, preserve deliberate, explicit Antares departures.
- For a parity claim, ground the expected result in a reference rule table, turn routine, or recorded game action. A milestone spec can authorize an approximation. Keep the difference visible there. When a rule bug surfaces, check neighboring decisions that share the assumption (for example, idle accrual, rollover, and the UI forecast).
- Specs are written **just-in-time** before each milestone begins, keeping `docs/` small (~10–15 living docs for all of 1.0). Do not create per-ticket receipt markdown files or sprawling session logs in Git.

---

## 4. Verification Philosophy

Verify **gameplay correctness, determinism, and playable UX** — not DOS memory parity.

- **Required checks before marking any ticket Done:**
  1. `cargo fmt --check`
  2. `cargo clippy --workspace --all-targets -- -D warnings`
  3. `cargo test --workspace`
- **Simulation testing (`antares-sim`):** Write focused unit tests for rules/edge cases **plus** multi-turn headless integration tests that exercise real player workflows (colonize, build, research, move, combat, save, reload, continue) and verify seed determinism (saving and reloading mid-run must produce identical state to an uninterrupted run).
- **Asset testing (`antares-assets`):** Unit tests must construct synthetic in-memory LBX fixtures so CI and asset-free machines run the full test suite. Local Steam-install tests must skip gracefully when no MOO2 installation is found.
- **Client testing (`antares-app`):** Verify startup with installed LBX assets and an actionable error when required assets are missing or invalid. Before handing off a player-facing change, play the affected interaction in the running client and inspect its artwork and controls at full window resolution.
- **Mute agent playtests before launch.** Every agent-run game client, including screenshot and feedback replays, must start with music and sound effects muted. Point `ANTARES_PROFILE_DIR` at a disposable QA profile and set `"muted": true` in its `audio.json` before starting the process. For a fresh QA profile, use `{"music":60,"sound":80,"muted":true}`. For an existing QA profile, preserve the other settings. Keep Nick’s player profile and desktop output settings intact. Use a private capture device when verifying audio itself.
- **What we do NOT build:** No DOSBox automation, no x86 register comparators, no shadow C/Rust lockstep harnesses, no memory-byte parity tests.
- **Human playtest gate:** Every milestone ends with Nick playtesting the running binary for ~10 minutes using `PLAYTEST.md`. Always update `PLAYTEST.md` on the final UI/integration ticket of a milestone with exact launch commands and what to try.

### Working from Nick’s playtest feedback

Nick can press **F12** to leave a voice note or **Shift+F12** to type one. Each game launch that captures feedback creates a session in the active player profile. [Player controls and settings](PLAYTEST.md#leave-feedback-during-play)

- **Find the notes.** Use the session Nick names. For “my latest feedback,” use the most recent session with saved notes in `$ANTARES_PROFILE_DIR/feedback/`. When the override is unset, the root is `${XDG_DATA_HOME:-$HOME/.local/share}/antares/feedback/`. Session folders are named `session-<unix-ms>-<suffix>`. Read the numbered `note-*` folders in order. Agent QA profiles under `.local/playtests/` contain separate test captures.
- **Read each note in context.** Read `note.txt` for typed feedback or `transcript.txt` for voice. Listen to the local `voice.wav` if the transcript is missing or ambiguous. Open `screen.png` at its captured size. The ring marks the pointer when recording began. Use `context.json` for the screen, open dialogs, hovered control, selected objects, window dimensions and active packs. A phrase like “these buttons” can refer to the whole row around the pointer.
- **Reproduce and verify.** When present, `campaign.json` is a loadable save. Launch the client with `--save /absolute/path/to/note-001/campaign.json` and the recorded `--base-pack` and ordered `--pack` arguments when applicable. Reopen the depicted panel and match the window size for the comparison. Title and setup feedback can be reached directly from launch. Use a disposable profile and working directory for replays so Nick’s saves and preferences stay intact.
- **Report back by screen.** When Nick asks for fixes, group related notes by screen, implement the requested changes, and exercise the affected interactions in the running client. Cite the session and note numbers alongside what changed, what you verified, and anything still open. Keep the original captures, recordings, transcripts and saves local and out of Git.

---

## 5. Copyright, Assets & Repository Hygiene

- For progress posts and side-by-side gameplay captures, use the [media workflow](media/AGENTS.md).
- **Read-only installation access:** Never write to, patch, or copy files into the user's Steam/GOG Master of Orion II directory.
- **Zero proprietary content in Git:** Never commit original executables, `.LBX` archives, extracted sprites/palettes/audio, decompiled C/assembly, or copied MicroProse narrative text/lore/descriptions.
- **Data packs (`data/vanilla/*.toml`):** Contain only clean structural IDs, numeric stats, rule tags, and brief functional fallback labels. Vanilla display strings/artwork/audio come from the player's own installation at runtime; user mods provide their own assets and text.
- **Keep dependencies minimal:** Prefer small, mature crates (`serde`, `toml`, `serde_json`, `eframe`/`egui`, `thiserror`, `clap`, `rodio` later). Avoid heavy frameworks or speculative abstractions before a milestone needs them.
