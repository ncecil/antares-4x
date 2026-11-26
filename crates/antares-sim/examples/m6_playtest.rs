#[path = "m6_playtest/officers.rs"]
mod officers;
// Regenerate M6 decisions with public orders from a three-empire opening.
use antares_sim::*;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}
fn turn(g: &mut GameState, c: &ContentRegistry) -> Result<()> {
    while let Some(incident) = pending_frame(g, g.player_empire()) {
        order(
            g,
            c,
            PlayerCommand::ResolveFrame {
                incident: incident.id,
                frame: true,
            },
        )?;
    }
    order(g, c, PlayerCommand::EndTurn)?;
    while let Some(encounter) = g.encounter() {
        let cmd = match encounter {
            Encounter::Targets(targets) => PlayerCommand::DecideBattle {
                target: targets[0],
                engage: targets[0].defender == g.player_empire(),
            },
            Encounter::Result(_) => PlayerCommand::AcknowledgeBattle,
            Encounter::Orbit(o) => PlayerCommand::Orbit(if o.result.is_some() {
                OrbitOrder::Continue
            } else {
                OrbitOrder::Refrain
            }),
            Encounter::Tactical(_) => return Err("Expected strategic combat".into()),
        };
        order(g, c, cmd)?;
    }
    // Stay in the historical military/diplomatic campaign when a Council intervenes.
    if g.council().meeting.is_some() {
        order(g, c, PlayerCommand::CastBallot(None))?;
        order(g, c, PlayerCommand::CouncilRuling(CouncilDecision::Return))?;
    }
    Ok(())
}
fn main() -> Result<()> {
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "saves/m6".into());
    let seed = args.next().map(|s| s.parse()).transpose()?.unwrap_or(209);
    let mut g = GameState::found_empire(
        &c,
        GalaxyConfig {
            size_id: "small".into(),
            seed,
            empire_count: 3,
            player_race_id: "human".into(),
        },
        Civilization::Average,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )?;
    let a = g.player_empire();
    // Survey the nearest unvisited system reachable by a mobile scout.
    let route = g.fleets().values().filter(|f| f.owner == a).find_map(|f| {
        g.stars()
            .values()
            .filter(|s| !g.charted(a, s.id) && g.is_star_in_fuel_range(&c, a, f.id, s.id))
            .min_by_key(|s| (g.fleet_eta_turns(&c, f.id, s.id), s.id))
            .map(|s| (f.id, s.id))
    });
    if let Some((fleet_id, destination)) = route {
        order(
            &mut g,
            &c,
            PlayerCommand::MoveFleet {
                fleet_id,
                destination,
            },
        )?;
    }
    println!(
        "Seed {seed}, scout route {route:?}, opening contacts {:?}",
        g.empires()[&a].visible_empires
    );
    for _ in 0..240 {
        // Establish a frontier relay from a surveyed and reachable orbit.
        if let Some(f) = g.fleets().values().find(|f| {
            f.owner == a
                && matches!(f.location, FleetLocation::Orbiting(_))
                && f.ships.iter().any(|id| {
                    g.ships()[id].hull_id == "colony_ship" && !g.missions().contains_key(id)
                })
        }) {
            let ship = *f
                .ships
                .iter()
                .find(|id| g.ships()[id].hull_id == "colony_ship")
                .unwrap();
            if let Some(planet) = g
                .planets()
                .values()
                .filter(|p| {
                    !g.supply_stars(a).contains(&p.star_id)
                        && g.settlement_order(&c, a, ship, p.id).is_ok()
                })
                .max_by_key(|p| (p.size as u8, p.id))
            {
                let target = planet.id;
                order(&mut g, &c, PlayerCommand::DispatchSettler { ship, target })?;
            }
        }
        if let Some((&ship, _)) = g.missions().iter().find(|(s, p)| {
            g.ships()[s].owner == a
                && g.fleet_of(**s)
                    .is_some_and(|f| f.location == FleetLocation::Orbiting(g.planets()[p].star_id))
        }) {
            order(
                &mut g,
                &c,
                PlayerCommand::DecideSettlement { ship, accept: true },
            )?;
        }
        turn(&mut g, &c)?;
        let offers: Vec<_> = g.incoming_offers(a).cloned().collect();
        for o in offers {
            if matches!(o.terms, Terms::Trade | Terms::NonAggression) {
                std::fs::create_dir_all(&out)?;
                g.save_to_file(Path::new(&out).join("emissary.json"))?;
                for accept in [false, true] {
                    let mut branch = GameState::load_from_json(&g.save_to_json()?)?;
                    order(
                        &mut branch,
                        &c,
                        PlayerCommand::Answer {
                            offer: o.id,
                            accept,
                        },
                    )?;
                    for _ in 0..2 {
                        turn(&mut branch, &c)?;
                    }
                    let r = branch.relationship(a, o.from).unwrap();
                    println!(
                        "{} T{} {:?}, accept {accept} -> T{} {:?}, trade {:?}, {} / {} BC",
                        g.empires()[&o.from].name,
                        g.turn(),
                        o.terms,
                        branch.turn(),
                        r.pact,
                        r.trade,
                        branch.empires()[&a].treasury,
                        branch.empires()[&o.from].treasury
                    );
                }
                order(
                    &mut g,
                    &c,
                    PlayerCommand::Answer {
                        offer: o.id,
                        accept: true,
                    },
                )?;
                if let Some(r) = g.relationship(a, o.from)
                    && r.trade.is_none()
                {
                    order(
                        &mut g,
                        &c,
                        PlayerCommand::Negotiate {
                            other: o.from,
                            terms: Terms::Trade,
                        },
                    )?;
                }
                if g.relationship(a, o.from).is_some_and(|r| r.trade.is_some()) {
                    officers::journey(g.clone(), &c, Path::new(&out))?;
                    return profitable_peace(g, &c, o.from, Path::new(&out));
                }
            } else {
                order(
                    &mut g,
                    &c,
                    PlayerCommand::Answer {
                        offer: o.id,
                        accept: false,
                    },
                )?;
            }
        }
    }
    Err("No economic agreement in this campaign".into())
}
fn profitable_peace(mut g: GameState, c: &ContentRegistry, b: EmpireId, out: &Path) -> Result<()> {
    let a = g.player_empire();
    let mut profit = 0;
    let mut saw_profit = false;
    for _ in 0..60 {
        let Some(account) = g.relationship(a, b).and_then(|r| r.trade) else {
            return Err("Lost agreement before profit".into());
        };
        let reverse = g.relationship(b, a).unwrap().trade.unwrap();
        println!(
            "T{} trade {:+}/{:+}, treasury {}/{}, RP {}/{}",
            g.turn(),
            account.current,
            reverse.current,
            g.empires()[&a].treasury,
            g.empires()[&b].treasury,
            g.empire_summary(c, a)?.research_per_turn,
            g.empire_summary(c, b)?.research_per_turn
        );
        if account.current > 0 && !saw_profit {
            saw_profit = true;
            g.save_to_file(out.join("trade-profit.json"))?;
        }
        profit += account.current;
        turn(&mut g, c)?;
        if profit > 0 {
            let col = g.colonies().values().find(|col| col.owner == a).unwrap();
            let id = col.id;
            let item = BuildItem::Project("freighter_fleet".into());
            let queue = PlayerCommand::SetBuildQueue {
                colony_id: id,
                queue: vec![item],
            };
            let mut preview = g.clone();
            order(&mut preview, c, queue.clone())?;
            let (head, price) = preview.buy_quote(c, id)?;
            if price > profit || price > g.empires()[&a].treasury {
                continue;
            }
            order(&mut g, c, queue)?;
            let before = g.empires()[&a].freight;
            order(
                &mut g,
                c,
                PlayerCommand::Buy {
                    colony_id: id,
                    head,
                    price,
                },
            )?;
            turn(&mut g, c)?;
            println!(
                "Bought freight for {price} BC after {profit} BC of trade income after startup costs; fleet {before} -> {}",
                g.empires()[&a].freight
            );
            let mut war = g.clone();
            order(
                &mut war,
                c,
                PlayerCommand::Negotiate {
                    other: b,
                    terms: Terms::War,
                },
            )?;
            turn(&mut war, c)?;
            assert!(war.relationship(a, b).unwrap().trade.is_none());
            println!(
                "War T{} · treasury {}/{}; rival expedition {:?}",
                war.turn(),
                war.empires()[&a].treasury,
                war.empires()[&b].treasury,
                war.invasions().get(&b)
            );
            return exchange_journey(g, c, b, out);
        }
    }
    Err("Agreement never reached profit".into())
}
fn exchange_journey(mut g: GameState, c: &ContentRegistry, b: EmpireId, out: &Path) -> Result<()> {
    let a = g.player_empire();
    for _ in 0..175 {
        let ruler = &g.empires()[&a];
        let choices = g.deal_choices(c, a, b);
        if let Some((d, building)) = choices.iter().find_map(|d| {
            let Deal::Exchange { receive, .. } = d else {
                return None;
            };
            let f = c.research_field(receive)?;
            if !ruler.research_fields.as_ref()?.contains(&f.id) {
                return None;
            }
            let building = c
                .buildings()
                .values()
                .find(|bl| bl.requires_tech.as_ref() == Some(receive))?;
            Some((d.clone(), building.id.clone()))
        }) {
            let col = g
                .colonies()
                .values()
                .filter(|col| col.owner == a)
                .find(|col| !col.buildings.contains(&building))
                .unwrap()
                .id;
            let project = BuildItem::Building(building.clone());
            g.save_to_file(out.join("exchange.json"))?;
            let cmd = PlayerCommand::SetBuildQueue {
                colony_id: col,
                queue: vec![project.clone()],
            };
            let mut left = g.clone();
            assert!(order(&mut left, c, cmd.clone()).is_err());
            turn(&mut left, c)?;
            println!(
                "T{} exchange · {}. Leaving it on the table keeps {building} unavailable.",
                g.turn(),
                d.describe(&g, c, a, b)
            );
            order(&mut g, c, PlayerCommand::OfferDeal { other: b, deal: d })?;
            order(&mut g, c, cmd)?;
            let (head, price) = g.buy_quote(c, col)?;
            order(
                &mut g,
                c,
                PlayerCommand::Buy {
                    colony_id: col,
                    head,
                    price,
                },
            )?;
            turn(&mut g, c)?;
            assert!(g.colonies()[&col].buildings.contains(&building));
            println!(
                "T{} completed {} for {} BC at {}",
                g.turn(),
                building,
                price,
                g.colonies()[&col].name
            );
            return spy_journey(g, c, out);
        }
        if ruler.active_research.is_none() {
            let next = [
                "biospheres",
                "optronic_computer",
                "reinforced_hull",
                "heavy_armor",
                "cloning_center",
                "class_i_shield",
                "fusion_rifle",
            ]
            .into_iter()
            .filter_map(|id| c.techs().get(id))
            .find(|t| ruler.can_research(c, t))
            .or_else(|| {
                c.techs()
                    .values()
                    .filter(|t| ruler.can_research(c, t))
                    .min_by_key(|t| (ruler.research_cost(c, t), t.application))
            });
            if let Some(t) = next {
                order(
                    &mut g,
                    c,
                    PlayerCommand::SelectResearch {
                        tech_id: t.id.clone(),
                    },
                )?;
            }
        }
        turn(&mut g, c)?;
    }
    Err("Could not obtain a closed building technology by exchange".into())
}

fn train_spy(g: &mut GameState, c: &ContentRegistry, yard: ColonyId) -> Result<()> {
    order(
        g,
        c,
        PlayerCommand::SetBuildQueue {
            colony_id: yard,
            queue: vec![BuildItem::Project("spy".into())],
        },
    )?;
    let home = g.home_agents(g.player_empire());
    for _ in 0..120 {
        if let Ok((head, price)) = g.buy_quote(c, yard)
            && g.empires()[&g.player_empire()].treasury >= price
        {
            order(
                g,
                c,
                PlayerCommand::Buy {
                    colony_id: yard,
                    head,
                    price,
                },
            )?;
        }
        turn(g, c)?;
        if g.home_agents(g.player_empire()) > home {
            return Ok(());
        }
    }
    Err("Colony failed to train a spy".into())
}
fn pending_frame(g: &GameState, a: EmpireId) -> Option<SpyIncident> {
    g.pending_frames(a).next().cloned()
}
fn spy_journey(mut g: GameState, c: &ContentRegistry, out: &Path) -> Result<()> {
    let a = g.player_empire();
    let yard = g.colonies().values().find(|col| col.owner == a).unwrap().id;
    let partners: Vec<_> = g.empires()[&a].visible_empires.iter().copied().collect();
    if partners.len() != 2 {
        return Err("Intelligence journey requires three communicating empires".into());
    }
    let target = *partners
        .iter()
        .max_by_key(|id| {
            let other = partners.iter().find(|p| *p != *id).unwrap();
            g.empires()[id]
                .known_techs
                .iter()
                .filter(|k| {
                    !g.empires()[&a].known_techs.contains(*k)
                        && !g.empires()[other].known_techs.contains(*k)
                })
                .count()
        })
        .unwrap();
    for _ in 0..12 {
        train_spy(&mut g, c, yard)?;
    }
    let trained = g.home_agents(a);
    println!(
        "T{} trained {trained} spies at {}, upkeep {} BC; target {}",
        g.turn(),
        g.colonies()[&yard].name,
        g.empire_summary(c, a)?.spy_upkeep,
        g.empires()[&target].name
    );
    g.save_to_file(out.join("trained.json"))?;
    let mut sabotage = g.clone();
    order(
        &mut sabotage,
        c,
        PlayerCommand::AssignSpies {
            target,
            count: trained,
            mission: SpyMission::Sabotage,
        },
    )?;
    let mut saw_loss = false;
    let mut saw_damage = false;
    for _ in 0..350 {
        let buildings: Vec<_> = sabotage
            .colonies()
            .values()
            .filter(|col| col.owner == target)
            .map(|col| (col.id, col.buildings.clone()))
            .collect();
        let before = sabotage.network(a, target).count;
        turn(&mut sabotage, c)?;
        let incident = sabotage.pending_frames(a).next().cloned();
        if let Some(i) = incident {
            order(
                &mut sabotage,
                c,
                PlayerCommand::ResolveFrame {
                    incident: i.id,
                    frame: true,
                },
            )?;
        }
        let report = sabotage.empires()[&a]
            .intel
            .reports
            .iter()
            .rev()
            .find(|r| r.turn + 1 >= sabotage.turn() && r.message.contains("destroyed at"));
        if !saw_damage && let Some(report) = report {
            for (id, old) in &buildings {
                if let Some(col) = sabotage.colonies().get(id)
                    && let Some(bl) = old.difference(&col.buildings).next()
                {
                    println!(
                        "T{} · {} · {} lost {bl}",
                        sabotage.turn(),
                        report.message,
                        col.name
                    );
                    saw_damage = true;
                    break;
                }
            }
        }
        let after = sabotage.network(a, target).count;
        if after < before && !saw_loss {
            let home = sabotage.home_agents(a);
            train_spy(&mut sabotage, c, yard)?;

            let n = sabotage.network(a, target).count;
            order(
                &mut sabotage,
                c,
                PlayerCommand::AssignSpies {
                    target,
                    count: n + 1,
                    mission: SpyMission::Sabotage,
                },
            )?;
            println!(
                "T{} loss {before} -> {after}; trained replacement at {}, home {home}, deployed {}",
                sabotage.turn(),
                sabotage.colonies()[&yard].name,
                sabotage.network(a, target).count
            );
            saw_loss = true;
        }
        if saw_loss && saw_damage {
            break;
        }
        if sabotage.network(a, target).count == 0 {
            return Err("Sabotage network exhausted".into());
        }
    }
    if !saw_loss || !saw_damage {
        return Err("Unobserved sabotage or replacement".into());
    }
    order(
        &mut g,
        c,
        PlayerCommand::AssignSpies {
            target,
            count: trained,
            mission: SpyMission::Espionage,
        },
    )?;
    let mut framed = false;
    let mut used = false;
    for _ in 0..450 {
        let previous = g.clone();
        let old = g.empires()[&a].known_techs.clone();
        turn(&mut g, c)?;
        if let Some(i) = pending_frame(&g, a) {
            if !framed {
                g.save_to_file(out.join("incident.json"))?;
                let mut direct = GameState::load_from_json(&g.save_to_json()?)?;
                order(
                    &mut direct,
                    c,
                    PlayerCommand::ResolveFrame {
                        incident: i.id,
                        frame: false,
                    },
                )?;
                assert_eq!(
                    direct.relationship(target, a).unwrap().last_incident,
                    Some(a)
                );
                let events = order(
                    &mut g,
                    c,
                    PlayerCommand::ResolveFrame {
                        incident: i.id,
                        frame: true,
                    },
                )?;
                assert_eq!(
                    g.relationship(target, i.candidate).unwrap().last_incident,
                    Some(i.candidate)
                );
                for observer in [a, target] {
                    for ev in &events {
                        if let Some(r) = Report::from_event(&g, c, observer, ev) {
                            println!(
                                "T{} {} sees {} -> {:?}",
                                g.turn(),
                                g.empires()[&observer].name,
                                r.message,
                                r.target
                            );
                        }
                    }
                }
                if g.deal_choices(c, target, i.candidate)
                    .contains(&Deal::StopSpying)
                {
                    let ev = g.apply_command(
                        c,
                        target,
                        PlayerCommand::OfferDeal {
                            other: i.candidate,
                            deal: Deal::StopSpying,
                        },
                    )?;
                    for e in &ev {
                        if let Some(r) = Report::from_event(&g, c, target, e) {
                            println!("Victim's demand: {}", r.message);
                        }
                    }
                }
                turn(&mut direct, c)?;
                framed = true;
            } else {
                order(
                    &mut g,
                    c,
                    PlayerCommand::ResolveFrame {
                        incident: i.id,
                        frame: true,
                    },
                )?;
            }
        }
        if !used {
            let gained: Vec<_> = g.empires()[&a]
                .known_techs
                .difference(&old)
                .cloned()
                .collect();
            for key in &gained {
                println!("T{} acquired {key}", g.turn());
                if c.equipment.armor.iter().any(|row| row.tech == *key) {
                    let entry = g.empires()[&a]
                        .library
                        .values()
                        .find(|e| !e.retired && e.original == "frigate")
                        .ok_or("Missing frigate design")?;
                    let fit = &entry.current.fit;
                    let old = previous.empires()[&a].fit_quote(c, fit)?;
                    let new = g.empires()[&a].fit_quote(c, fit)?;
                    if new.armor == *key && new.plating > old.plating {
                        let product =
                            BuildItem::Design(g.empires()[&a].design_offer(c, entry.current.id)?);
                        order(
                            &mut g,
                            c,
                            PlayerCommand::SetBuildQueue {
                                colony_id: yard,
                                queue: vec![product],
                            },
                        )?;
                        let (head, price) = g.buy_quote(c, yard)?;
                        order(
                            &mut g,
                            c,
                            PlayerCommand::Buy {
                                colony_id: yard,
                                head,
                                price,
                            },
                        )?;
                        turn(&mut g, c)?;
                        let ship = g
                            .ships()
                            .values()
                            .find(|s| {
                                s.owner == a
                                    && s.fitted.as_ref().is_some_and(|f| f.quote.armor == *key)
                            })
                            .ok_or("Armored frigate was not commissioned")?;
                        println!(
                            "T{} commissioned {} #{} with stolen {key}, plating {} -> {}",
                            g.turn(),
                            ship.name,
                            ship.id.0,
                            old.plating,
                            new.plating
                        );
                        used = true;
                        break;
                    }
                }
                if c.techs()[key].effects.fuel_range_bonus > 0.0 {
                    let route = g
                        .fleets()
                        .values()
                        .filter(|f| {
                            f.owner == a && matches!(f.location, FleetLocation::Orbiting(_))
                        })
                        .find_map(|f| {
                            g.stars()
                                .keys()
                                .find(|&&s| {
                                    g.is_star_in_fuel_range(c, a, f.id, s)
                                        && !previous.is_star_in_fuel_range(c, a, f.id, s)
                                })
                                .map(|&s| (f.id, s))
                        });
                    if let Some((fleet_id, destination)) = route {
                        order(
                            &mut g,
                            c,
                            PlayerCommand::MoveFleet {
                                fleet_id,
                                destination,
                            },
                        )?;
                        println!(
                            "T{} {key} opened a course for fleet {} to {}",
                            g.turn(),
                            fleet_id.0,
                            g.stars()[&destination].name
                        );
                        used = true;
                        break;
                    }
                }
                let project = g
                    .colonies()
                    .values()
                    .filter(|col| col.owner == a)
                    .find_map(|col| {
                        c.buildings()
                            .values()
                            .find(|bl| {
                                bl.requires_tech.as_ref() == Some(key)
                                    && g.check_product(c, col, &BuildItem::Building(bl.id.clone()))
                                        .is_ok()
                            })
                            .map(|bl| (col.id, bl))
                    });
                if let Some((yard, bl)) = project {
                    let original_planet = g.planets()[&g.colonies()[&yard].planet_id].clone();
                    order(
                        &mut g,
                        c,
                        PlayerCommand::SetBuildQueue {
                            colony_id: yard,
                            queue: vec![BuildItem::Building(bl.id.clone())],
                        },
                    )?;
                    for _ in 0..120 {
                        if let Ok((head, price)) = g.buy_quote(c, yard)
                            && g.empires()[&a].treasury >= price
                        {
                            order(
                                &mut g,
                                c,
                                PlayerCommand::Buy {
                                    colony_id: yard,
                                    head,
                                    price,
                                },
                            )?;
                        }
                        turn(&mut g, c)?;
                        if g.colonies()[&yard].buildings.contains(&bl.id)
                            || g.planets()[&original_planet.id] != original_planet
                        {
                            break;
                        }
                    }
                    assert!(
                        g.colonies()[&yard].buildings.contains(&bl.id)
                            || g.planets()[&original_planet.id] != original_planet
                    );
                    println!(
                        "T{} put stolen {key} to use at {}",
                        g.turn(),
                        g.colonies()[&yard].name
                    );
                    used = true;
                    break;
                }
            }
        }
        if framed && used {
            g.save_to_file(out.join("after-incident.json"))?;
            return Ok(());
        }
        if g.network(a, target).count < trained.saturating_sub(3) && g.empires()[&a].treasury > 500
        {
            while let Some(i) = pending_frame(&g, a) {
                order(
                    &mut g,
                    c,
                    PlayerCommand::ResolveFrame {
                        incident: i.id,
                        frame: true,
                    },
                )?;
            }
            train_spy(&mut g, c, yard)?;
            let n = g.network(a, target).count;
            order(
                &mut g,
                c,
                PlayerCommand::AssignSpies {
                    target,
                    count: n + 1,
                    mission: SpyMission::Espionage,
                },
            )?;
        }
    }
    Err(format!("Missing intelligence outcome: framed {framed}, used {used}").into())
}
