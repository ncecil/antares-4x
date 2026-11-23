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
    for _ in 0..180 {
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
        if let Some(o) = g.incoming_offers(a).next().cloned()
            && o.terms == Terms::NonAggression
        {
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
                println!(
                    "{} turn {} offers {:?}; accept {accept} -> T{} {:?}, treasury {}, {} military plans",
                    g.empires()[&o.from].name,
                    g.turn(),
                    o.terms,
                    branch.turn(),
                    branch.relationship(a, o.from),
                    branch.empires()[&a].treasury,
                    branch.invasions().len()
                );
            }
            return Ok(());
        }
    }
    Err("No incoming non-aggression offer in this campaign".into())
}
