//! Regenerate M6 decisions with public orders from a three-empire opening.
use antares_sim::*;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}
fn turn(g: &mut GameState, c: &ContentRegistry) -> Result<()> {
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
    Ok(())
}
fn main() -> Result<()> {
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    let mut args = std::env::args().skip(1);
    let out = args.next().unwrap_or_else(|| "saves/m6".into());
    let seed = args.next().map(|s| s.parse()).transpose()?.unwrap_or(209);
    let mut g = GameState::new_campaign(
        &c,
        GalaxyConfig {
            size_id: "small".into(),
            seed,
            empire_count: 3,
            player_race_id: "human".into(),
        },
        Civilization::Average,
        ShipRules::Strategic,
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
            return Ok(());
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
