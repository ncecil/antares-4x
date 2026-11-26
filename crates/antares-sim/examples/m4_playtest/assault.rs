use super::*;
use std::collections::BTreeSet;

fn discover(g: &mut GameState, c: &ContentRegistry, key: &str) -> Result<()> {
    let owner = g.player_empire();
    let field = c.research_field(key).ok_or("Unknown research field")?;
    let mut path = vec![field];
    while let Some(prev) = path.last().and_then(|f| f.previous.as_ref()) {
        path.push(&c.fields()[prev]);
    }
    for f in path.into_iter().rev() {
        let e = &g.empires()[&owner];
        if e.research_fields
            .as_ref()
            .is_some_and(|set| set.contains(&f.id))
        {
            continue;
        }
        let choice = if f.id == field.id {
            key
        } else {
            f.members
                .iter()
                .find(|k| e.can_research(c, &c.techs()[*k]))
                .ok_or("No research option on path")?
        };
        order(
            g,
            c,
            PlayerCommand::SelectResearch {
                tech_id: choice.into(),
            },
        )?;
        for _ in 0..500 {
            order(g, c, PlayerCommand::EndTurn)?;
            if g.empires()[&owner].known_techs.contains(choice) {
                break;
            }
        }
    }
    if !g.empires()[&owner].known_techs.contains(key) {
        return Err(format!("Research unavailable: {key}").into());
    }
    Ok(())
}
fn publish(
    g: &mut GameState,
    c: &ContentRegistry,
    home: ColonyId,
    fit: Blueprint,
) -> Result<BuildItem> {
    let owner = g.player_empire();
    let q = g.empires()[&owner].fit_quote(c, &fit)?;
    if q.free_space() < 0 {
        return Err(format!("{} needs {} space", fit.name, -q.free_space()).into());
    }
    order(
        g,
        c,
        PlayerCommand::PublishDesign {
            colony: home,
            previous: None,
            fit,
            quoted: Box::new(q),
        },
    )?;
    let e = &g.empires()[&owner];
    Ok(BuildItem::Design(e.design_offer(
        c,
        e.library.last_key_value().unwrap().1.current.id,
    )?))
}
fn shipyard(
    g: &mut GameState,
    c: &ContentRegistry,
    home: ColonyId,
    queue: Vec<BuildItem>,
) -> Result<BTreeSet<ShipId>> {
    let num = queue.len();
    order(
        g,
        c,
        PlayerCommand::SetBuildQueue {
            colony_id: home,
            queue,
        },
    )?;
    let mut ids = BTreeSet::new();
    for _ in 0..800 {
        if let Ok((head, price)) = g.buy_quote(c, home)
            && price <= g.empires()[&g.player_empire()].treasury
        {
            order(
                g,
                c,
                PlayerCommand::Buy {
                    colony_id: home,
                    head,
                    price,
                },
            )?;
        }
        for event in order(g, c, PlayerCommand::EndTurn)? {
            if let TurnEvent::ShipBuilt {
                ship_id,
                colony_id: Some(id),
                ..
            } = event
                && id == home
            {
                ids.insert(ship_id);
            }
        }
        if ids.len() == num {
            return Ok(ids);
        }
    }
    Err("Shipyard failed to deliver force".into())
}
pub(super) fn campaign(c: &ContentRegistry, out: &Path) -> Result<()> {
    // The setup, financing, research and every move below use campaign commands.
    let mut orbital_earned = false;
    for seed in 1..=100 {
        let mut g = GameState::found_empire(
            c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "bulrathi".into(),
            },
            Civilization::Advanced,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )?;
        let owner = g.player_empire();
        let home = g.colonies().values().find(|c| c.owner == owner).unwrap().id;
        let Some((fleet, dest)) = g
            .fleets()
            .values()
            .filter(|f| f.owner == owner)
            .find_map(|f| {
                g.fleets()
                    .values()
                    .filter(|x| x.owner != owner)
                    .find_map(|e| match e.location {
                        FleetLocation::Orbiting(to)
                            if g.is_star_in_fuel_range(c, owner, f.id, to) =>
                        {
                            Some((f.id, to))
                        }
                        _ => None,
                    })
            })
        else {
            continue;
        };
        if ["tractor_beam", "assault_shuttles"].iter().any(|key| {
            let e = &g.empires()[&owner];
            !e.known_techs.contains(*key)
                && e.research_fields
                    .as_ref()
                    .unwrap()
                    .contains(&c.research_field(key).unwrap().id)
        }) {
            continue;
        }
        discover(&mut g, c, "tractor_beam")?;
        discover(&mut g, c, "assault_shuttles")?;
        let bank = |name: &str, count| {
            WeaponBank::standard(
                c.equipment.weapons.iter().find(|w| w.id == name).unwrap(),
                count,
            )
        };
        let fit = |name: &str, banks| Blueprint {
            picture_variant: 0,
            name: name.into(),
            hull: "battleship".into(),
            shield: None,
            computer: None,
            banks,
            specials: vec![],
        };
        let boarder = publish(
            &mut g,
            c,
            home,
            fit(
                "Boarding cruiser",
                vec![bank("tractor_beam", 4), bank("assault_shuttles", 2)],
            ),
        )?;
        let artillery = publish(
            &mut g,
            c,
            home,
            fit(
                "Missile escort",
                vec![bank("nuclear_missile", 15), bank("nuclear_bomb", 4)],
            ),
        )?;
        let ships = shipyard(
            &mut g,
            c,
            home,
            vec![
                boarder,
                artillery.clone(),
                artillery,
                BuildItem::Ship("transport".into()),
                BuildItem::Ship("transport".into()),
            ],
        )?;
        let group = g
            .fleet_of(*ships.first().unwrap())
            .ok_or("Force lost before departure")?
            .id;
        if !g.is_star_in_fuel_range(c, owner, group, dest) {
            continue;
        }
        if !orbital_earned {
            orbital_earned = orbital_sortie(g.clone(), c, out, group, dest)?;
        }
        if !orbital_earned {
            continue;
        }
        // The opponent can redeploy during research and construction. Rendezvous with
        // an actual ship, so the boarding branch can produce a physical prize.
        let Some(dest) = g
            .fleets()
            .values()
            .filter(|f| f.owner != owner && f.ships.iter().any(|id| g.ships()[id].fitted.is_some()))
            .filter_map(|f| {
                let FleetLocation::Orbiting(star) = f.location else {
                    return None;
                };
                (g.is_star_in_fuel_range(c, owner, group, star)
                    && g.fleets()[&group].location != f.location)
                    .then_some((f.ships.len(), star))
            })
            .max()
            .map(|(_, star)| star)
        else {
            continue;
        };
        order(
            &mut g,
            c,
            PlayerCommand::MoveFleet {
                fleet_id: group,
                destination: dest,
            },
        )?;
        while g.encounter().is_none() {
            order(&mut g, c, PlayerCommand::EndTurn)?;
        }
        let Some(Encounter::Targets(ts)) = g.encounter() else {
            return Err("Missing attack decision".into());
        };
        let target = ts[0];
        order(
            &mut g,
            c,
            PlayerCommand::DecideBattle {
                target,
                engage: true,
            },
        )?;
        println!(
            "Boarding campaign seed {seed}, home {home:?}, start fleet {fleet:?}, turn {}, yard deliveries {ships:?}, target {target:?}",
            g.turn()
        );
        g.save_to_file(out.join("assault-launch.json"))?;
        let mut linked = false;
        for _ in 0..15000 {
            let Some(Encounter::Tactical(b)) = g.encounter() else {
                break;
            };
            let s = b.active().unwrap();
            let mut action = None;
            if s.owner == owner && s.name.starts_with("Boarding cruiser") {
                let target = b
                    .ships
                    .iter()
                    .filter(|t| t.live() && t.owner != owner && t.ship.ship_id().is_some())
                    .min_by_key(|t| (cell_range(s.position, t.position), t.crew));
                if let Some(t) = target {
                    if b.can_board(s.id, t.id) {
                        g.save_to_file(out.join("boarding.json"))?;
                        if branches(g.clone(), c, out)? {
                            return Ok(());
                        }
                        action = Some(Maneuver::Board {
                            target: t.id,
                            party: s.crew.div_ceil(2),
                            raid: true,
                        });
                    } else if b.inspect_fire(c, s.id, 0, t.id).is_ok() {
                        action = Some(Maneuver::Fire {
                            banks: vec![0],
                            target: t.id,
                        });
                        if !linked {
                            g.save_to_file(out.join("tractor.json"))?;
                        }
                        linked = true;
                    } else if s.movement > 0
                        && let Some(to) = b
                            .destinations(s)
                            .min_by_key(|to| cell_range(*to, t.position))
                    {
                        action = Some(Maneuver::Move(to));
                    }
                }
                if action.is_none() {
                    action = Some(Maneuver::Done)
                }
            }
            let cmd = action.map_or(TacticalCommand::Pilot, |action| TacticalCommand::Order {
                ship: s.id,
                action,
            });
            order(&mut g, c, PlayerCommand::Tactical(cmd))?;
        }
        eprintln!(
            "No boarding opportunity for seed {seed}, held tractor {linked}, result {:?}",
            g.encounter()
        );
    }
    Err("No earned boarding opportunity".into())
}
fn branches(mut g: GameState, c: &ContentRegistry, out: &Path) -> Result<bool> {
    let Some(Encounter::Tactical(b)) = g.encounter() else {
        return Err("Missing battle".into());
    };
    let ship = b.active().unwrap().id;
    let t = b
        .ships
        .iter()
        .filter(|t| b.can_board(ship, t.id) && t.ship.ship_id().is_some())
        .min_by_key(|t| t.crew)
        .unwrap();
    let target = t.id;
    let prize = t.ship.ship_id().unwrap();
    let builder = t.owner;
    let party = b.ships[ship.0].crew.div_ceil(2);
    let mut raid = GameState::load_from_file(out.join("boarding.json"))?;
    for (state, raid) in [(&mut raid, true), (&mut g, false)] {
        order(
            state,
            c,
            PlayerCommand::Tactical(TacticalCommand::Order {
                ship,
                action: Maneuver::Board {
                    target,
                    party,
                    raid,
                },
            }),
        )?;
        if let Some(Encounter::Tactical(b)) = state.encounter() {
            println!("Boarding result {:?}", b.effects.back());
        }
    }
    if matches!(g.encounter(), Some(Encounter::Tactical(_))) {
        order(&mut g, c, PlayerCommand::Tactical(TacticalCommand::Finish))?;
    }
    println!("Assault result {:?}", g.encounter());
    let Some(p) = g.ships().get(&prize) else {
        return Ok(false);
    };
    if p.owner != g.player_empire() || p.builder != Some(builder) {
        return Ok(false);
    }
    assert_eq!(g, GameState::load_from_json(&g.save_to_json()?)?);
    g.save_to_file(out.join("assault-report.json"))?;
    let mut salvage = g.clone();
    order(&mut salvage, c, PlayerCommand::AcknowledgeBattle)?;
    if salvage.encounter().is_none() {
        let quote = salvage.scrap_offer(c, salvage.player_empire(), &BTreeSet::from([prize]))?;
        order(&mut salvage, c, PlayerCommand::ScrapShips { quote })?;
        assert!(!salvage.ships().contains_key(&prize));
    }
    Ok(true)
}

fn orbital_sortie(
    start: GameState,
    c: &ContentRegistry,
    out: &Path,
    fleet: FleetId,
    enemy_home: StarId,
) -> Result<bool> {
    let owner = start.player_empire();
    for col in start.colonies().values().filter(|col| {
        col.owner != owner
            && col.star_id != enemy_home
            && start.is_star_in_fuel_range(c, owner, fleet, col.star_id)
            && c.equipment
                .orbitals
                .iter()
                .any(|o| col.buildings.contains(&o.building))
    }) {
        let mut g = start.clone();
        order(
            &mut g,
            c,
            PlayerCommand::MoveFleet {
                fleet_id: fleet,
                destination: col.star_id,
            },
        )?;
        while g.encounter().is_none() {
            order(&mut g, c, PlayerCommand::EndTurn)?;
        }
        let Some(Encounter::Targets(ts)) = g.encounter() else {
            continue;
        };
        let Some(&target) = ts.iter().find(|t| t.planet == Some(col.planet_id)) else {
            continue;
        };
        order(
            &mut g,
            c,
            PlayerCommand::DecideBattle {
                target,
                engage: true,
            },
        )?;
        let launch = g.clone();
        order(&mut g, c, PlayerCommand::Tactical(TacticalCommand::Finish))?;
        if let Some(Encounter::Result(r)) = g.encounter()
            && r.attacker_won
            && !r.lost_buildings.is_empty()
            && g.fleets().get(&fleet).is_some_and(|f| {
                f.ships
                    .iter()
                    .any(|id| g.ships()[id].hull_id == "transport")
            })
        {
            let mut unescorted = launch.clone();
            while let Some(Encounter::Tactical(b)) = unescorted.encounter() {
                let s = b.active().ok_or("No active combatant")?;
                let cmd = if s.owner == owner {
                    TacticalCommand::Order {
                        ship: s.id,
                        action: Maneuver::SelfDestruct,
                    }
                } else {
                    TacticalCommand::Pilot
                };
                order(&mut unescorted, c, PlayerCommand::Tactical(cmd))?;
            }
            let Some(Encounter::Result(loss)) = unescorted.encounter() else {
                return Err("Missing escort loss report".into());
            };
            let transports: Vec<_> = start.fleets()[&fleet]
                .ships
                .iter()
                .filter(|id| start.ships()[id].hull_id == "transport")
                .collect();
            assert!(transports.iter().all(|id| {
                loss.ships
                    .iter()
                    .any(|s| s.id == **id && s.fate == ShipFate::Destroyed)
            }));
            println!("With every escort scuttled, transports {transports:?} lost");
            launch.save_to_file(out.join("colony-assault.json"))?;
            g.save_to_file(out.join("orbital-report.json"))?;
            println!(
                "Defeated {} at {} on turn {}, destroyed {:?}, {} rounds; surviving transports {:?}",
                col.name,
                col.star_id.0,
                g.turn(),
                r.lost_buildings,
                r.rounds,
                g.fleets()[&fleet]
                    .ships
                    .iter()
                    .filter(|id| g.ships()[id].hull_id == "transport")
                    .collect::<Vec<_>>()
            );
            order(&mut g, c, PlayerCommand::AcknowledgeBattle)?;
            g.save_to_file(out.join("orbital.json"))?;
            occupation_branches(c, out, col.id)?;
            return Ok(true);
        }
    }
    Ok(false)
}

fn occupation_branches(c: &ContentRegistry, out: &Path, id: ColonyId) -> Result<()> {
    let path = out.join("orbital.json");
    for (label, actions) in [
        ("refrain", vec![OrbitOrder::Refrain]),
        (
            "landing",
            vec![OrbitOrder::Bombard, OrbitOrder::Halt, OrbitOrder::Invade],
        ),
        ("destruction", vec![OrbitOrder::DropAll]),
    ] {
        let mut g = GameState::load_from_file(&path)?;
        let mut replay = GameState::load_from_file(&path)?;
        for action in actions {
            order(&mut g, c, PlayerCommand::Orbit(action))?;
            order(&mut replay, c, PlayerCommand::Orbit(action))?;
            assert_eq!(g, replay);
        }
        let Some(Encounter::Orbit(o)) = g.encounter() else {
            return Err("Missing occupation report".into());
        };
        let attacker = o.target.attacker;
        let defender = o.target.defender;
        println!(
            "{label} · {} · people {:?} · structures {:?} · ground {:?}",
            o.summary(&g),
            o.lost_people,
            o.lost_buildings,
            o.landing
        );
        g.save_to_file(out.join(format!("{label}-result.json")))?;
        replay = GameState::load_from_file(out.join(format!("{label}-result.json")))?;
        for state in [&mut g, &mut replay] {
            order(state, c, PlayerCommand::Orbit(OrbitOrder::Continue))?;
        }
        assert_eq!(g, replay);
        let col = g.colonies().get(&id);
        println!(
            "{label} turn {} · colony {:?} · accounts {:?}",
            g.turn(),
            col.map(|col| (
                col.owner,
                col.buildings.clone(),
                col.residents
                    .iter()
                    .map(|r| (r.id, r.job, r.conquered))
                    .collect::<Vec<_>>(),
                col.occupation.marines
            )),
            [attacker, defender].map(|owner| {
                let s = g.empire_summary(c, owner).unwrap();
                (
                    s.treasury,
                    s.net_income,
                    s.command_used,
                    s.research_per_turn,
                )
            })
        );
        match label {
            "refrain" => {
                assert!(col.is_some_and(|col| col.owner == defender && col.blockaded));
            }
            "destruction" => assert!(col.is_none()),
            _ => {
                let col = col.ok_or("Colony lost in limited bombardment")?;
                if col.owner != attacker {
                    return Err("Landing failed in the earned battle".into());
                }
                let resident = col
                    .residents
                    .iter()
                    .find(|r| r.job != Job::Scientist && matches!(r.species, Species::Stock(_)))
                    .ok_or("No assignable resident")?
                    .id;
                for state in [&mut g, &mut replay] {
                    order(
                        state,
                        c,
                        PlayerCommand::AssignResident {
                            colony_id: id,
                            resident_id: resident,
                            job: Job::Scientist,
                        },
                    )?;
                }
                let mut integrated = false;
                for _ in 0..12 {
                    let advance = |g: &mut GameState| -> Result<Vec<TurnEvent>> {
                        let mut events = order(g, c, PlayerCommand::EndTurn)?;
                        while let Some(encounter) = g.encounter() {
                            let cmd = match encounter {
                                Encounter::Targets(ts) => PlayerCommand::DecideBattle {
                                    target: ts[0],
                                    engage: ts[0].attacker != g.player_empire(),
                                },
                                Encounter::Tactical(_) => {
                                    PlayerCommand::Tactical(TacticalCommand::Finish)
                                }
                                Encounter::Result(_) => PlayerCommand::AcknowledgeBattle,
                                Encounter::Orbit(o) => {
                                    PlayerCommand::Orbit(if o.result.is_some() {
                                        OrbitOrder::Continue
                                    } else {
                                        OrbitOrder::Refrain
                                    })
                                }
                            };
                            events.extend(order(g, c, cmd)?);
                        }
                        Ok(events)
                    };
                    let events = advance(&mut g)?;
                    let other = advance(&mut replay)?;
                    assert_eq!(events, other);
                    assert_eq!(g, replay);
                    if events.iter().any(|e|matches!(e,TurnEvent::Occupation{message,..} if message.contains("assimilated"))){
                        println!("Assimilation turn {} · {:?} · reassigned #{}",g.turn(),events.iter().filter(|e|matches!(e,TurnEvent::Occupation{..})).collect::<Vec<_>>(),resident.0);
                        integrated=true;break;
                    }
                }
                assert!(integrated);
                g.save_to_file(out.join("assimilated.json"))?;
            }
        }
    }
    Ok(())
}
