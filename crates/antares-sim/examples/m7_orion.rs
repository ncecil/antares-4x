//! Earn both Guardian encounters from the same campaign using normal research and yard orders.
use antares_sim::*;
use std::{error::Error, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn act(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}

fn arrive(
    g: &mut GameState,
    c: &ContentRegistry,
    f: FleetId,
    star: StarId,
) -> Result<BattleTarget> {
    act(
        g,
        c,
        PlayerCommand::MoveFleet {
            fleet_id: f,
            destination: star,
        },
    )?;
    for _ in 0..50 {
        act(g, c, PlayerCommand::EndTurn)?;
        if let Some(Encounter::Targets(ts)) = g.encounter() {
            return Ok(ts[0]);
        }
    }
    Err("No encounter on arrival".into())
}

fn resolve(g: &mut GameState, c: &ContentRegistry, target: BattleTarget) -> Result<bool> {
    act(
        g,
        c,
        PlayerCommand::DecideBattle {
            target,
            engage: true,
        },
    )?;
    let Some(Encounter::Result(report)) = g.encounter() else {
        return Err("No strategic result".into());
    };
    let won = report.attacker_won;
    println!(
        "Turn {} outcome {won}, {} rounds, ships {:?}",
        g.turn(),
        report.rounds,
        report
            .ships
            .iter()
            .map(|s| (s.id, &s.fate))
            .collect::<Vec<_>>()
    );
    act(g, c, PlayerCommand::AcknowledgeBattle)?;
    Ok(won)
}
fn roaming(c: &ContentRegistry, out: &Path, first: u64) -> Result<()> {
    for seed in first..first + 100 {
        let mut g = GameState::found_empire(
            c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 1,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions {
                random_events: true,
                antaran_attacks: false,
            },
            &Founding::historical(),
        )?;
        for _ in 0..1600 {
            act(&mut g, c, PlayerCommand::EndTurn)?;
            if let Some(Encounter::Targets(targets)) = g.encounter() {
                let t = targets[0];
                let Some(force) = g.monsters().forces.get(&t.attacker) else {
                    break;
                };
                println!(
                    "Seed {seed} turn {}, {} arrived at {} with ships {:?}",
                    g.turn(),
                    force.name,
                    g.stars()[&t.star].name,
                    force.fleet.ships
                );
                let name = force.name.clone();
                while g.pending_news().is_some() {
                    act(&mut g, c, PlayerCommand::AcknowledgeNews)?;
                }
                let mut branch = GameState::load_from_json(&g.save_to_json()?)?;
                act(
                    &mut branch,
                    c,
                    PlayerCommand::DecideBattle {
                        target: t,
                        engage: true,
                    },
                )?;
                if matches!(branch.encounter(), Some(Encounter::Tactical(_))) {
                    g.save_to_file(out.join("roaming.json"))?;
                    branch.save_to_file(out.join("roaming-battle.json"))?;
                    act(
                        &mut branch,
                        c,
                        PlayerCommand::Tactical(TacticalCommand::Finish),
                    )?;
                    let Some(Encounter::Result(r)) = branch.encounter() else {
                        return Err("Missing battle result".into());
                    };
                    println!(
                        "{name} won {}, rounds {}, colony before {:?}",
                        r.attacker_won,
                        r.rounds,
                        t.planet.and_then(|p| g.planets()[&p].colony_id)
                    );
                    act(&mut branch, c, PlayerCommand::AcknowledgeBattle)?;
                    println!(
                        "Aftermath at turn {}: colony {:?}, next destination {:?} / ETA {}",
                        branch.turn(),
                        t.planet.and_then(|p| branch.planets()[&p].colony_id),
                        branch.monsters().forces[&t.attacker].star,
                        branch.monsters().forces[&t.attacker].eta
                    );
                    return Ok(());
                }
                break;
            }
            if g.empires()[&g.player_empire()].eliminated {
                break;
            }
        }
    }
    Err("No roaming battlefield in the seed range".into())
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map_or("saves/m7", String::as_str));
    std::fs::create_dir_all(out)?;
    let first: u64 = args.get(1).map_or(Ok(2), |s| s.parse())?;
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    if args.get(2).is_some_and(|mode| mode == "roaming") {
        return roaming(&c, out, first);
    }
    for seed in first..first + 100 {
        let mut g = GameState::found_empire(
            &c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 1,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
            Difficulty::Average,
            CampaignOptions {
                random_events: false,
                antaran_attacks: false,
            },
            &Founding::historical(),
        )?;
        let a = g.player_empire();
        let orion = g.monsters().orion.ok_or("Missing Orion")?;
        let Some(scout) = g
            .fleets()
            .values()
            .find(|f| {
                f.owner == a
                    && g.is_star_in_fuel_range(&c, a, f.id, orion)
                    && f.ships.iter().any(|id| g.ships()[id].fitted.is_some())
            })
            .map(|f| f.id)
        else {
            continue;
        };
        let scout = if g.fleets()[&scout].ships.len() > 1 {
            let ship = *g.fleets()[&scout]
                .ships
                .iter()
                .min_by_key(|id| g.ships()[id].recorded_price)
                .unwrap();
            act(
                &mut g,
                &c,
                PlayerCommand::SplitFleet {
                    fleet: scout,
                    ships: std::collections::BTreeSet::from([ship]),
                },
            )?;
            g.fleet_of(ship).unwrap().id
        } else {
            scout
        };
        println!("Seed {seed}, Orion {orion:?}, scout {scout:?}");
        let target = arrive(&mut g, &c, scout, orion)?;
        g.save_to_file(out.join("orion-scout.json"))?;
        if resolve(&mut g, &c, target)? {
            return Err("Scout defeated the Guardian".into());
        }
        let home = g
            .colonies()
            .values()
            .max_by_key(|p| g.colony_yields(&c, p.id).map(|y| y.production).unwrap_or(0))
            .unwrap()
            .id;
        let yard = g.colonies()[&home].star_id;
        // Research also updates the standard designs that the next commission uses.
        let mut built = 0;
        let colonies: Vec<_> = g.colonies().keys().copied().collect();
        for step in 0..3200 {
            if g.empires()[&a].active_research.is_none() {
                let e = &g.empires()[&a];
                if let Some(t) = c
                    .techs()
                    .values()
                    .filter(|t| e.can_research(&c, t))
                    .min_by_key(|t| {
                        (
                            t.cost
                                / if matches!(
                                    t.id.as_str(),
                                    "zortrium_armor"
                                        | "phasor"
                                        | "class_v_shield"
                                        | "reinforced_hull"
                                        | "pulson_missile"
                                        | "iridium_fuel_cells"
                                        | "automated_factory"
                                        | "supercomputer"
                                ) {
                                    10
                                } else {
                                    1
                                },
                            t.application,
                        )
                    })
                {
                    act(
                        &mut g,
                        &c,
                        PlayerCommand::SelectResearch {
                            tech_id: t.id.clone(),
                        },
                    )?;
                }
            }
            for &site in &colonies {
                if !g.colonies()[&site].build_queue.is_empty() {
                    continue;
                }
                let building = [
                    "automated_factory",
                    "stock_exchange",
                    "research_lab",
                    "spaceport",
                    "supercomputer",
                    "deep_core_mine",
                ]
                .iter()
                .map(|k| BuildItem::Building((*k).into()))
                .find(|i| g.check_product(&c, &g.colonies()[&site], i).is_ok());
                if let Some(b) = building {
                    act(
                        &mut g,
                        &c,
                        PlayerCommand::SetBuildQueue {
                            colony_id: site,
                            queue: vec![b],
                        },
                    )?;
                    if let Ok((head, price)) = g.buy_quote(&c, site)
                        && g.empires()[&a].treasury >= price + 500
                    {
                        act(
                            &mut g,
                            &c,
                            PlayerCommand::Buy {
                                colony_id: site,
                                head,
                                price,
                            },
                        )?;
                    }
                }
            }
            if step % 200 == 0 {
                println!(
                    "turn {} techs {} funds {} net {} RP {}",
                    g.turn(),
                    g.empires()[&a].known_techs.len(),
                    g.empires()[&a].treasury,
                    g.empire_summary(&c, a)?.net_income,
                    g.empire_summary(&c, a)?.research_per_turn
                );
            }
            if step > 400 && g.colonies()[&home].build_queue.is_empty() {
                let item = BuildItem::Ship("battleship".into());
                act(
                    &mut g,
                    &c,
                    PlayerCommand::SetBuildQueue {
                        colony_id: home,
                        queue: vec![item],
                    },
                )?;
            }
            if let Ok((head, price)) = g.buy_quote(&c, home)
                && g.empires()[&a].treasury >= price + 150
            {
                act(
                    &mut g,
                    &c,
                    PlayerCommand::Buy {
                        colony_id: home,
                        head,
                        price,
                    },
                )?;
            }
            let ev = act(&mut g, &c, PlayerCommand::EndTurn)?;
            if !ev
                .iter()
                .any(|e| matches!(e,TurnEvent::ShipBuilt{colony_id:Some(s),..} if *s==home))
            {
                continue;
            }
            built += 1;
            let Some(f) = g
                .fleets()
                .values()
                .filter(|f| {
                    f.owner == a
                        && f.location == FleetLocation::Orbiting(yard)
                        && g.is_star_in_fuel_range(&c, a, f.id, orion)
                })
                .max_by_key(|f| f.ships.len())
                .map(|f| f.id)
            else {
                continue;
            };
            let mut sortie = g.clone();
            let t = arrive(&mut sortie, &c, f, orion)?;
            let mut branch = GameState::load_from_json(&sortie.save_to_json()?)?;
            if !resolve(&mut branch, &c, t)? {
                continue;
            }
            println!(
                "{built} commissioned, yard {home:?}, treasury {} BC, Guardian victor {:?}",
                sortie.empires()[&a].treasury,
                branch.monsters().victor
            );
            sortie.save_to_file(out.join("orion-return.json"))?;
            branch.save_to_file(out.join("orion-victory.json"))?;
            let p = branch.stars()[&orion]
                .planets
                .iter()
                .copied()
                .find(|id| branch.settlement_eligible(a, *id, false))
                .ok_or("No colonizable Orion")?;
            act(
                &mut branch,
                &c,
                PlayerCommand::SetBuildQueue {
                    colony_id: home,
                    queue: vec![BuildItem::Ship("colony_ship".into())],
                },
            )?;
            for _ in 0..450 {
                let events = act(&mut branch, &c, PlayerCommand::EndTurn)?;
                if let Some(fleet) = events.iter().find_map(|e| {
                    if let TurnEvent::ShipBuilt {
                        colony_id: Some(site),
                        fleet_id,
                        ..
                    } = e
                        && *site == home
                    {
                        Some(*fleet_id)
                    } else {
                        None
                    }
                }) {
                    act(
                        &mut branch,
                        &c,
                        PlayerCommand::MoveFleet {
                            fleet_id: fleet,
                            destination: orion,
                        },
                    )?;
                    while branch.fleets()[&fleet].location != FleetLocation::Orbiting(orion) {
                        act(&mut branch, &c, PlayerCommand::EndTurn)?;
                    }
                    branch.save_to_file(out.join("orion-claim.json"))?;
                    act(
                        &mut branch,
                        &c,
                        PlayerCommand::ColonizePlanet {
                            fleet_id: fleet,
                            planet_id: p,
                        },
                    )?;
                    act(&mut branch, &c, PlayerCommand::EndTurn)?;
                    println!(
                        "Turn {} Orion {:?} colony {:?}",
                        branch.turn(),
                        p,
                        branch.planets()[&p].colony_id
                    );
                    return Ok(());
                }
            }
            return Err("The yard did not deliver the colony ship".into());
        }
        return Err("The yard could not field a winning fleet within 3200 turns".into());
    }
    Err("No reachable Guardian".into())
}
