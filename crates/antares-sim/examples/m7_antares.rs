//! Generate an earned raid warning and the departure of a portal expedition.
use antares_sim::*;
use std::{error::Error, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}
fn finish(g: &mut GameState, c: &ContentRegistry) -> Result<Vec<BattleReport>> {
    let mut reports = Vec::new();
    loop {
        let cmd = match g.encounter() {
            Some(Encounter::Targets(ts)) => PlayerCommand::DecideBattle {
                target: ts[0],
                engage: true,
            },
            Some(Encounter::Tactical(_)) => PlayerCommand::Tactical(TacticalCommand::Finish),
            Some(Encounter::Result(r)) => {
                reports.push(r.clone());
                PlayerCommand::AcknowledgeBattle
            }
            Some(Encounter::Orbit(_)) => return Err("Unexpected government occupation".into()),
            None => return Ok(reports),
        };
        order(g, c, cmd)?;
    }
}
fn expedition(
    g: &mut GameState,
    c: &ContentRegistry,
    fleet: FleetId,
    include_local_warships: bool,
) -> Result<BattleReport> {
    order(
        g,
        c,
        PlayerCommand::LaunchPortal {
            fleet,
            include_local_warships,
        },
    )?;
    finish(g, c)?.pop().ok_or("No expedition report".into())
}
fn raid_branches(
    g: &GameState,
    c: &ContentRegistry,
    out: &Path,
    raider: EmpireId,
    repel: bool,
) -> Result<bool> {
    let f = &g.monsters().forces[&raider];
    let star = f.star;
    let a = g.player_empire();
    let Some(reinforcement) = g
        .fleets()
        .values()
        .filter(|v| {
            v.owner == a
                && matches!(v.location,FleetLocation::Orbiting(s) if s!=star)
                && g.is_star_in_fuel_range(c, a, v.id, star)
                && g.fleet_eta_turns(c, v.id, star)
                    .is_some_and(|eta| eta <= f.eta)
        })
        .max_by_key(|v| v.ships.len())
        .map(|f| f.id)
    else {
        return Ok(false);
    };
    let mut results = Vec::new();
    for (defend, file) in [(false, "raid-unreinforced"), (true, "raid-reinforced")] {
        let mut branch = GameState::load_from_json(&g.save_to_json()?)?;
        if defend {
            order(
                &mut branch,
                c,
                PlayerCommand::MoveFleet {
                    fleet_id: reinforcement,
                    destination: star,
                },
            )?;
        }
        for _ in 0..=f.eta {
            order(&mut branch, c, PlayerCommand::EndTurn)?;
            let relevant = matches!(branch.encounter(),Some(Encounter::Targets(ts)) if ts.iter().any(|t|t.attacker==raider));
            if relevant {
                branch.save_to_file(out.join(format!("{file}.json")))?;
            }
            let reports = finish(&mut branch, c)?;
            if let Some(r) = reports.iter().find(|r| r.target.attacker == raider) {
                let target = r
                    .target
                    .planet
                    .and_then(|p| g.planets()[&p].colony_id)
                    .ok_or("Raid aimed at an empty orbit")?;
                let after = branch
                    .colonies()
                    .get(&target)
                    .map(|col| (col.population(), col.buildings.len()));
                println!(
                    "{file}: T{} fleet {} to {}, raider holds {}, orbital rounds {}, colony {:?}, offensive reserve {:?}, {} BC",
                    branch.turn(),
                    reinforcement.0,
                    g.stars()[&star].name,
                    r.attacker_won,
                    r.rounds,
                    after,
                    branch.antarans().offense,
                    branch.empires()[&a].treasury
                );
                results.push((r.attacker_won, after, branch.antarans().offense));
                break;
            }
        }
    }
    Ok(results.len() == 2 && results[0] != results[1] && (!repel || results[0].0 && !results[1].0))
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let out = Path::new(args.first().map_or("saves/m7", String::as_str));
    std::fs::create_dir_all(out)?;
    let raid_only = args.iter().any(|arg| arg == "raid");
    let seed = args.get(1).map_or(Ok(2), |s| s.parse())?;
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    let mut g = GameState::found_empire(
        &c,
        GalaxyConfig {
            seed,
            size_id: args.get(2).cloned().unwrap_or_else(|| "huge".into()),
            empire_count: 1,
            player_race_id: args.get(3).cloned().unwrap_or_else(|| "silicoid".into()),
        },
        Civilization::Advanced,
        if args.get(4).is_some_and(|mode| mode == "tactical") {
            ShipRules::Tactical
        } else {
            ShipRules::Strategic
        },
        Difficulty::Average,
        CampaignOptions {
            random_events: false,
            antaran_attacks: true,
        },
        &Founding::historical(),
    )?;
    if let Some(id) = args
        .iter()
        .find_map(|arg| arg.strip_prefix("--campaign-id="))
    {
        g = g.with_campaign_id(id.parse()?);
    }
    let a = g.player_empire();
    let home = g
        .colonies()
        .values()
        .max_by_key(|col| g.colony_yields(&c, col.id).map_or(0, |y| y.production))
        .unwrap()
        .id;
    let yard = g.colonies()[&home].star_id;
    order(&mut g, &c, PlayerCommand::SetTax { percent: 20 })?;
    if g.empires()[&a].race_id == "silicoid" {
        for col in g.colonies().values().cloned().collect::<Vec<_>>() {
            let n = col.population();
            let workers = if col.id == home { n } else { u32::from(n >= 4) };
            order(
                &mut g,
                &c,
                PlayerCommand::SetPopulationJobs {
                    colony_id: col.id,
                    farmers: 0,
                    workers,
                    scientists: n - workers,
                },
            )?;
        }
    }
    let mut last_trial = None;
    let mut warning = false;
    let mut portal = false;
    let mut commissions = 0;
    for _ in 0..2300 {
        if g.empires()[&a].active_research.is_none() {
            let e = &g.empires()[&a];
            if let Some(t) = c
                .techs()
                .values()
                .filter(|t| e.can_research(&c, t))
                .min_by_key(|t| {
                    let field = c.research_field(&t.id);
                    let preferred = field.is_some_and(|f| {
                        f.discipline == c.research_field("dimensional_portal").unwrap().discipline
                    }) && !e.known_techs.contains("dimensional_portal");
                    (
                        if t.id == "dimensional_portal" {
                            0
                        } else if preferred {
                            1
                        } else {
                            2
                        },
                        t.cost,
                        t.application,
                    )
                })
            {
                order(
                    &mut g,
                    &c,
                    PlayerCommand::SelectResearch {
                        tech_id: t.id.clone(),
                    },
                )?;
            }
        }
        let worlds: Vec<_> = g
            .colonies()
            .values()
            .filter(|col| col.owner == a && col.build_queue.is_empty())
            .map(|col| col.id)
            .collect();
        for site in worlds {
            let products = [
                "dimensional_portal",
                "research_lab",
                "automated_factory",
                "robo_miner_plant",
                "supercomputer",
                "stock_exchange",
                "spaceport",
                "star_base",
            ];
            let item = products
                .into_iter()
                .filter(|&id| id != "dimensional_portal" || site == home)
                .map(|s| BuildItem::Building(s.into()))
                .find(|i| g.check_product(&c, &g.colonies()[&site], i).is_ok())
                .or_else(|| {
                    let ship = BuildItem::Ship("battleship".into());
                    g.check_product(&c, &g.colonies()[&site], &ship)
                        .is_ok()
                        .then_some(ship)
                });
            if let Some(item) = item {
                order(
                    &mut g,
                    &c,
                    PlayerCommand::SetBuildQueue {
                        colony_id: site,
                        queue: vec![item],
                    },
                )?;
            }
        }
        if g.colonies().contains_key(&home)
            && let Ok((head, price)) = g.buy_quote(&c, home)
            && g.empires()[&a].treasury >= price + 350
        {
            order(
                &mut g,
                &c,
                PlayerCommand::Buy {
                    colony_id: home,
                    head,
                    price,
                },
            )?;
        }
        let transfers: Vec<_> = g
            .fleets()
            .values()
            .filter(|f| {
                f.owner == a
                    && matches!(f.location,FleetLocation::Orbiting(s) if s!=yard)
                    && g.is_star_in_fuel_range(&c, a, f.id, yard)
            })
            .map(|f| f.id)
            .collect();
        for id in transfers {
            order(
                &mut g,
                &c,
                PlayerCommand::MoveFleet {
                    fleet_id: id,
                    destination: yard,
                },
            )?;
        }
        let events = order(&mut g, &c, PlayerCommand::EndTurn)?;
        commissions += events
            .iter()
            .filter(|e| matches!(e,TurnEvent::ShipBuilt{colony_id:Some(id),..} if *id==home))
            .count();
        finish(&mut g, &c)?;
        if !g.colonies().contains_key(&home) {
            return Err(format!("Seed {seed} lost its shipyard on turn {}", g.turn()).into());
        }
        if !warning && let Some((&raider, raid)) = g.antarans().raids.iter().next() {
            let f = &g.monsters().forces[&raider];
            if raid.victim == a && f.eta > 0 && raid_branches(&g, &c, out, raider, raid_only)? {
                println!(
                    "Seed {seed} raid turn {} at {} fleet {:?} ETA {} ships {:?} offense {:?} defense {:?}",
                    g.turn(),
                    g.stars()[&f.star].name,
                    f.fleet.id,
                    f.eta,
                    raid.ships,
                    g.antarans().offense,
                    g.antarans().defense
                );
                g.save_to_file(out.join("raid-warning.json"))?;
                warning = true;
                if raid_only {
                    return Ok(());
                }
            }
        }
        if raid_only {
            continue;
        }
        if !g.colonies()[&home].buildings.contains("dimensional_portal") {
            continue;
        }
        if !portal {
            println!(
                "Portal complete T{} at {} (#{}), {} BC, {:?} known applications",
                g.turn(),
                g.stars()[&yard].name,
                home.0,
                g.empires()[&a].treasury,
                g.empires()[&a].known_techs.len()
            );
            portal = true;
        }
        let Some(f) = g
            .fleets()
            .values()
            .filter(|f| f.owner == a && f.location == FleetLocation::Orbiting(yard))
            .max_by_key(|f| f.ships.len())
        else {
            continue;
        };
        let fleet = f.id;
        if args.iter().any(|arg| arg == "scout") {
            let weak = *f
                .ships
                .iter()
                .min_by_key(|s| g.ships()[s].recorded_price)
                .ok_or("Empty expedition")?;
            if f.ships.len() > 1 {
                order(
                    &mut g,
                    &c,
                    PlayerCommand::SplitFleet {
                        fleet,
                        ships: [weak].into(),
                    },
                )?;
            }
            let solo = g.fleets().values().find(|f| f.ships == [weak]).unwrap().id;
            order(
                &mut g,
                &c,
                PlayerCommand::LaunchPortal {
                    fleet: solo,
                    include_local_warships: false,
                },
            )?;
            g.save_to_file(out.join("portal-tactical.json"))?;
            let r = finish(&mut g, &c)?.pop().ok_or("Missing tactical report")?;
            println!(
                "Tactical expedition T{} ship #{} fleet {} outcome {}, {} rounds",
                g.turn(),
                weak.0,
                solo.0,
                r.attacker_won,
                r.rounds
            );
            return Ok(());
        }
        let n: usize = g
            .fleets()
            .values()
            .filter(|f| f.owner == a && f.location == FleetLocation::Orbiting(yard))
            .map(|f| {
                f.ships
                    .iter()
                    .filter(|id| g.ships()[id].fitted.is_some())
                    .count()
            })
            .sum();
        if n < 2 || last_trial == Some(n) {
            continue;
        }
        last_trial = Some(n);
        let mut trial = GameState::load_from_json(&g.save_to_json()?)?;
        let report = expedition(&mut trial, &c, fleet, true)?;
        println!(
            "T{} Fleet {} has {n} ships. Antares won by attacker {} after {} rounds.",
            g.turn(),
            fleet.0,
            report.attacker_won,
            report.rounds
        );
        if !report.attacker_won || commissions == 0 {
            continue;
        }
        let weak = *g.fleets()[&fleet]
            .ships
            .iter()
            .min_by_key(|id| g.ships()[id].recorded_price)
            .unwrap();
        let mut branch = g.clone();
        order(
            &mut branch,
            &c,
            PlayerCommand::SplitFleet {
                fleet,
                ships: [weak].into(),
            },
        )?;
        let scout = branch
            .fleets()
            .values()
            .find(|f| f.ships == [weak])
            .unwrap()
            .id;
        let mut loss = branch.clone();
        let lost = expedition(&mut loss, &c, scout, false)?;
        if lost.attacker_won {
            continue;
        }
        branch.save_to_file(out.join("portal-loss.json"))?;
        order(
            &mut branch,
            &c,
            PlayerCommand::LaunchPortal {
                fleet: scout,
                include_local_warships: false,
            },
        )?;
        branch.save_to_file(out.join("portal-loss-engage.json"))?;
        let mut arrival = g.clone();
        order(
            &mut arrival,
            &c,
            PlayerCommand::LaunchPortal {
                fleet,
                include_local_warships: true,
            },
        )?;
        arrival.save_to_file(out.join("portal-engage.json"))?;
        g.save_to_file(out.join("portal-departure.json"))?;
        trial.save_to_file(out.join("portal-victory.json"))?;
        println!(
            "Victory T{} after {commissions} capital commissions; {} BC. Fleet {} outcomes {:?}. Single ship {} lost in {} rounds. {}",
            g.turn(),
            g.empires()[&a].treasury,
            fleet.0,
            report
                .ships
                .iter()
                .map(|s| (s.id, s.fate.clone()))
                .collect::<Vec<_>>(),
            weak.0,
            lost.rounds,
            if warning {
                "Raid saved."
            } else {
                "No warning yet."
            }
        );
        return Ok(());
    }
    Err("The empire could not earn a winning expedition within 2300 turns".into())
}
