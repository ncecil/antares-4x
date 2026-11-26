//! Generate M5 campaign checkpoints through the public strategic command interface.
use antares_sim::*;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}
fn new_game(c: &ContentRegistry, seed: u64, size: &str, count: usize) -> Result<GameState> {
    Ok(GameState::found_empire(
        c,
        GalaxyConfig {
            seed,
            size_id: size.into(),
            empire_count: count,
            player_race_id: "human".into(),
        },
        Civilization::Average,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )?)
}
fn main() -> Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "saves/m5".into());
    if out == "--benchmark" {
        let pack = std::env::args().nth(2);
        let content = ContentRegistry::load_packs(
            None,
            &pack
                .iter()
                .map(std::path::PathBuf::from)
                .collect::<Vec<_>>(),
        )?;
        return benchmark(&content, std::env::args().nth(3));
    }
    let c = ContentRegistry::load_packs(None, &[])?;
    frontier(&c, Path::new(&out))?;
    if std::env::args().nth(2).as_deref() == Some("--frontier-only") {
        return Ok(());
    }
    incursion(&c, Path::new(&out))?;
    huge(&c)
}
fn frontier(c: &ContentRegistry, out: &Path) -> Result<()> {
    let mut g = new_game(c, 209, "small", 2)?;
    let fleet = FleetId(1);
    let rival = EmpireId(1);
    let target = PlanetId(67);
    let star = g.planets()[&target].star_id;
    order(
        &mut g,
        c,
        PlayerCommand::MoveFleet {
            fleet_id: fleet,
            destination: star,
        },
    )?;
    while g.fleets()[&fleet].location != FleetLocation::Orbiting(star) {
        let before = g.clone();
        order(&mut g, c, PlayerCommand::EndTurn)?;
        if g.fleets()[&fleet].location == FleetLocation::Orbiting(star) {
            before.save_to_file(out.join("before-arrival.json"))?;
        }
    }
    let ship = ShipId(5);
    assert_eq!(g.missions().get(&ship), Some(&target));
    g.save_to_file(out.join("frontier.json"))?;
    println!(
        "Small seed 209, turn {}: human colony ship 2 in orbit at {} I; rival ship 5 committed to the same orbit.",
        g.turn(),
        g.stars()[&star].name
    );
    let mut first = g.clone();
    order(
        &mut first,
        c,
        PlayerCommand::ColonizePlanet {
            fleet_id: fleet,
            planet_id: target,
        },
    )?;
    for _ in 0..2 {
        order(&mut first, c, PlayerCommand::EndTurn)?;
    }
    println!(
        "Human settled; Alkari ship 5 next target {:?} on turn {}.",
        first.missions().get(&ship),
        first.turn()
    );
    let fallback = *first
        .missions()
        .get(&ship)
        .ok_or("Rival lost its ship order")?;
    assert_ne!(fallback, target);
    assert!(first.settlement_eligible(rival, fallback, false));
    order(&mut g, c, PlayerCommand::EndTurn)?;
    let id = g.planets()[&target]
        .colony_id
        .ok_or("Rival failed to land")?;
    assert_eq!(g.colonies()[&id].owner, rival);
    println!(
        "Waiting gave the Alkari colony {id:?} on turn {}.",
        g.turn()
    );
    for _ in 0..140 {
        let events = order(&mut g, c, PlayerCommand::EndTurn)?;
        if events
            .iter()
            .any(|e| matches!(e,TurnEvent::BuildingCompleted{colony_id,..} if *colony_id==id))
        {
            let col = &g.colonies()[&id];
            println!(
                "{} turn {} jobs {}/{}/{} buildings {:?}, account {:?}",
                col.name,
                g.turn(),
                col.farmers(),
                col.workers(),
                col.scientists(),
                col.buildings,
                g.empire_summary(c, rival)?
            );
            return Ok(());
        }
    }
    Err("Frontier did not finish its improvement".into())
}

fn advanced(c: &ContentRegistry, seed: u64, size: &str, count: usize) -> Result<GameState> {
    Ok(GameState::found_empire(
        c,
        GalaxyConfig {
            seed,
            size_id: size.into(),
            empire_count: count,
            player_race_id: "human".into(),
        },
        Civilization::Advanced,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )?)
}
fn strategic_turn(g: &mut GameState, c: &ContentRegistry) -> Result<Vec<TurnEvent>> {
    let mut events = order(g, c, PlayerCommand::EndTurn)?;
    while let Some(e) = g.encounter() {
        let cmd = match e {
            Encounter::Targets(ts) => PlayerCommand::DecideBattle {
                target: ts[0],
                engage: ts[0].defender == g.player_empire(),
            },
            Encounter::Result(_) => PlayerCommand::AcknowledgeBattle,
            Encounter::Orbit(o) if o.result.is_some() => PlayerCommand::Orbit(OrbitOrder::Continue),
            Encounter::Orbit(_) => PlayerCommand::Orbit(OrbitOrder::Refrain),
            Encounter::Tactical(_) => return Err("Expected Strategic mode".into()),
        };
        events.extend(order(g, c, cmd)?);
    }
    // Stay in the historical military/diplomatic campaign when a Council intervenes.
    if g.council().meeting.is_some() {
        order(g, c, PlayerCommand::CastBallot(None))?;
        order(g, c, PlayerCommand::CouncilRuling(CouncilDecision::Return))?;
    }
    Ok(events)
}
fn incursion(c: &ContentRegistry, out: &Path) -> Result<()> {
    // M6 replaces the M5 provisional war decision. Resume the original v9
    // checkpoint to test its two live branches across the migration.
    let g = GameState::load_from_json(include_str!("../tests/fixtures/m5-incursion.json"))?;
    let target = PlanetId(44);
    let star = g.planets()[&target].star_id;
    let human = g.player_empire();
    let rival = EmpireId(2);
    let fleet = g.invasions()[&rival]
        .fleet
        .ok_or("No incursion in flight")?;
    assert_eq!(g.invasions()[&rival].target, target);
    let seen = g.detected_ships(c, human, &g.fleets()[&fleet]);
    assert_eq!(seen, [ShipId(10), ShipId(16)]);
    let warning = Destination::Approach(fleet, star);
    assert!(
        g.empires()[&human]
            .intel
            .reports
            .iter()
            .any(|r| r.target == warning)
    );
    assert!(g.actionable(c, human, warning));
    println!(
        "T{} Fang incursion fleet {fleet:?}, physical {:?}, visible {:?}, ETA {:?}, Bulrathi budget {:?}",
        g.turn(),
        g.fleets()[&fleet].ships,
        seen,
        g.fleet_eta_turns(c, fleet, star),
        g.empire_summary(c, rival)?
    );
    g.save_to_file(out.join("incursion.json"))?;
    for reinforce in [false, true] {
        let mut branch = GameState::load_from_file(out.join("incursion.json"))?;
        if reinforce {
            order(
                &mut branch,
                c,
                PlayerCommand::MoveFleet {
                    fleet_id: FleetId(2),
                    destination: star,
                },
            )?;
        }
        for _ in 0..3 {
            let mut copy = GameState::load_from_json(&branch.save_to_json()?)?;
            let events = strategic_turn(&mut branch, c)?;
            assert_eq!(events, strategic_turn(&mut copy, c)?);
            assert_eq!(branch, copy);
            if branch.turn() == 86 {
                assert!(!branch.actionable(c, human, warning));
                let history = &branch.empires()[&rival].intel.history;
                let current = history.back().unwrap();
                let previous = &history[history.len() - 2];
                assert_eq!(previous.values[2], 140);
                assert_eq!(current.values[2], if reinforce { 60 } else { 120 });
                println!(
                    "Defense {reinforce} completed turn {}: Bulrathi fleet score {} to {}",
                    current.turn, previous.values[2], current.values[2]
                );
            }
            for e in events {
                match e {
                    TurnEvent::Battle(r) => println!(
                        "Defense {reinforce} T{} battle at {:?}, attacker won {}, {:?}",
                        branch.turn(),
                        r.target.star,
                        r.attacker_won,
                        r.ships.iter().map(|s| (s.id, &s.fate)).collect::<Vec<_>>()
                    ),
                    TurnEvent::Occupation { message, .. } => println!("{message}"),
                    _ => (),
                }
            }
        }
        let colony = branch.planets()[&target].colony_id.ok_or("Colony lost")?;
        assert_eq!(
            branch.colonies()[&colony].owner,
            if reinforce { human } else { rival }
        );
        println!(
            "Defense {reinforce} T{} Fang owner {:?}, population {}, Bulrathi {} BC, next orders {:?}",
            branch.turn(),
            branch.colonies()[&colony].owner,
            branch.colonies()[&colony].population(),
            branch.empires()[&rival].treasury,
            branch.invasions().get(&rival)
        );
    }
    Ok(())
}
fn huge(c: &ContentRegistry) -> Result<()> {
    let mut g = advanced(c, 1, "huge", 10)?;
    let mut changes = 0;
    let start = std::time::Instant::now();
    while g.turn() < 61 {
        let before: std::collections::BTreeMap<_, _> =
            g.colonies().values().map(|v| (v.id, v.owner)).collect();
        let mut copy = if matches!(g.turn(), 8 | 28 | 52) {
            Some(GameState::load_from_json(&g.save_to_json()?)?)
        } else {
            None
        };
        let events = strategic_turn(&mut g, c)?;
        if let Some(ref mut copy) = copy {
            assert_eq!(events, strategic_turn(copy, c)?);
            assert_eq!(&g, copy);
        }
        for col in g
            .colonies()
            .values()
            .filter(|v| before.get(&v.id).is_some_and(|owner| *owner != v.owner))
        {
            let old = before[&col.id];
            if old != g.player_empire() && col.owner != g.player_empire() {
                changes += 1;
                if !g.observes_system(g.player_empire(), col.star_id) {
                    assert!(!events.iter().any(|ev|matches!(ev,TurnEvent::Battle(r) if r.target.planet==Some(col.planet_id))));
                }
                println!(
                    "Huge T{} {} transferred from {} to {}. New treasury {}, population {}.",
                    g.turn(),
                    col.name,
                    g.empires()[&old].name,
                    g.empires()[&col.owner].name,
                    g.empires()[&col.owner].treasury,
                    col.population()
                );
            }
        }
    }
    assert!(changes > 0);
    println!(
        "Huge seed 1, 10 empires, {} stars, {} colonies, {} autonomous transfers, {:.1} ms/turn including three replay checks",
        g.stars().len(),
        g.colonies().len(),
        changes,
        start.elapsed().as_secs_f64() * 1000. / 60.
    );
    Ok(())
}

fn benchmark(c: &ContentRegistry, extra: Option<String>) -> Result<()> {
    let mut cases = vec![
        ("small", 10, 3, "human"),
        ("huge", 1, 10, "human"),
        ("huge", 1, 12, "elerian"),
    ];
    if let Some(id) = &extra {
        let preset = c.sizes().get(id).ok_or("Unknown benchmark preset")?;
        cases.push((id, 1, preset.default_empires, "human"));
    }
    for (size, seed, count, race) in cases {
        let mut game = GameState::found_empire(
            c,
            GalaxyConfig {
                seed,
                size_id: size.into(),
                empire_count: count,
                player_race_id: race.into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )?;
        let mut timings = Vec::new();
        while game.turn() < 61 {
            let start = std::time::Instant::now();
            strategic_turn(&mut game, c)?;
            timings.push(start.elapsed().as_micros());
        }
        timings.sort_unstable();
        println!(
            "{size} seed {seed}, {race}, {count} empires, {} stars, {} colonies: median {} µs, p95 {} µs, max {} µs",
            game.stars().len(),
            game.colonies().len(),
            (timings[29] + timings[30]) / 2,
            timings[56],
            timings[59]
        );
    }
    Ok(())
}

#[test]
fn earned_invasion_and_private_conquest_resume() {
    let c = ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
        .unwrap();
    let out = tempfile::tempdir().unwrap();
    incursion(&c, out.path()).unwrap();
    huge(&c).unwrap();
}
