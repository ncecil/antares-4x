//! Earn the M3 checkpoint through player commands and replay its decision branches.
use antares_sim::*;
use std::{collections::BTreeSet, env, error::Error, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}
fn until(
    g: &mut GameState,
    c: &ContentRegistry,
    predicate: impl Fn(&GameState) -> bool,
) -> Result<()> {
    let start = g.turn();
    while !predicate(g) {
        if g.turn() - start > 3500 {
            return Err("Campaign did not reach the expected decision".into());
        }
        order(g, c, PlayerCommand::EndTurn)?;
    }
    Ok(())
}
fn research(g: &mut GameState, c: &ContentRegistry, key: &str) -> Result<()> {
    order(
        g,
        c,
        PlayerCommand::SelectResearch {
            tech_id: key.into(),
        },
    )?;
    until(g, c, |g| {
        g.empires()[&g.player_empire()].known_techs.contains(key)
    })
}
fn replay_turn(g: &mut GameState, c: &ContentRegistry) -> Result<()> {
    let mut other = GameState::load_from_json(&g.save_to_json()?)?;
    assert_eq!(
        order(g, c, PlayerCommand::EndTurn)?,
        order(&mut other, c, PlayerCommand::EndTurn)?
    );
    assert_eq!(g, &other);
    Ok(())
}
fn publish(
    g: &mut GameState,
    c: &ContentRegistry,
    fit: Blueprint,
    previous: Option<(DesignId, u32)>,
) -> Result<DesignOffer> {
    let e = &g.empires()[&g.player_empire()];
    let quoted = e.fit_quote(c, &fit)?;
    let name = fit.name.clone();
    order(
        g,
        c,
        PlayerCommand::PublishDesign {
            colony: ColonyId(0),
            previous,
            fit,
            quoted: Box::new(quoted),
        },
    )?;
    let e = &g.empires()[&g.player_empire()];
    let id = e
        .library
        .values()
        .find(|d| d.current.fit.name == name)
        .ok_or("Missing published design")?
        .current
        .id;
    Ok(e.design_offer(c, id)?)
}
fn launch(g: &mut GameState, c: &ContentRegistry, ship: ShipId, dest: StarId) -> Result<FleetId> {
    let fleet = g.fleet_of(ship).ok_or("Vessel unavailable")?.id;
    order(
        g,
        c,
        PlayerCommand::SplitFleet {
            fleet,
            ships: BTreeSet::from([ship]),
        },
    )?;
    let fleet = g.fleet_of(ship).unwrap().id;
    order(
        g,
        c,
        PlayerCommand::MoveFleet {
            fleet_id: fleet,
            destination: dest,
        },
    )?;
    Ok(fleet)
}
fn frontier(c: &ContentRegistry, out: &Path, seed: u64) -> Result<()> {
    let config = GalaxyConfig {
        seed,
        size_id: "small".into(),
        player_race_id: "human".into(),
        empire_count: 1,
    };
    let mut g = GameState::new_campaign(c, config, Civilization::PreWarp, ShipRules::Tactical)?;
    let home = g.colonies()[&ColonyId(0)].star_id;
    let pc = |a: StarId, b: StarId| {
        let [x, y] = g.stars()[&a].position;
        let [u, v] = g.stars()[&b].position;
        (x - u).hypot(y - v) / PARSECS_TO_WORLD
    };
    let (frontier, orbit, beyond) = g
        .stars()
        .values()
        .filter(|s| pc(s.id, home) > 4. && pc(s.id, home) <= 6.)
        .find_map(|s| {
            let orbit = s
                .planets
                .iter()
                .find(|id| g.planets()[id].body != Body::Planet)?;
            let beyond = g
                .stars()
                .keys()
                .find(|t| pc(home, **t) > 6. && pc(s.id, **t) <= 4.)?;
            Some((s.id, *orbit, *beyond))
        })
        .ok_or("No frontier in seed")?;
    for k in [
        "standard_fuel_cells",
        "nuclear_drive",
        "laser_cannon",
        "outpost_ship",
    ] {
        research(&mut g, c, k)?;
    }
    let weapon = c
        .equipment
        .weapons
        .iter()
        .find(|w| w.id == "laser_cannon")
        .unwrap();
    let mut scout = Blueprint::empty("frigate", "Wayfarer");
    scout.banks.push(WeaponBank::standard(weapon, 1));
    scout.specials.push("extended_fuel_tanks".into());
    let survey = publish(&mut g, c, scout, None)?;
    let mut escort = Blueprint::empty("frigate", "Sentinel");
    escort.banks.push(WeaponBank::standard(weapon, 2));
    let escort = publish(&mut g, c, escort, None)?;
    order(
        &mut g,
        c,
        PlayerCommand::SetBuildQueue {
            colony_id: ColonyId(0),
            queue: vec![
                BuildItem::Design(survey),
                BuildItem::Design(escort),
                BuildItem::Ship("outpost_ship".into()),
            ],
        },
    )?;
    let ids: Vec<_> = g.colonies()[&ColonyId(0)]
        .build_queue
        .iter()
        .filter_map(|i| match i {
            BuildItem::Reserved(r) => Some(r.ship),
            _ => None,
        })
        .collect();
    until(&mut g, c, |g| ids.iter().all(|s| g.ships().contains_key(s)))?;
    let mixed = g.fleet_of(ids[0]).unwrap().id;
    assert!(!g.is_star_in_fuel_range(c, g.player_empire(), mixed, frontier));
    let survey_fleet = launch(&mut g, c, ids[0], frontier)?;
    until(&mut g, c, |g| {
        g.fleets()[&survey_fleet].location == FleetLocation::Orbiting(frontier)
    })?;
    order(
        &mut g,
        c,
        PlayerCommand::DispatchSettler {
            ship: ids[2],
            target: orbit,
        },
    )?;
    let waiting = g.fleet_of(ids[1]).unwrap().id;
    let travel = PlayerCommand::MoveFleet {
        fleet_id: waiting,
        destination: beyond,
    };
    assert_eq!(
        g.apply_command(c, g.player_empire(), travel.clone()),
        Err(CommandError::OutOfRange)
    );
    let expedition = g.fleet_of(ids[2]).unwrap().id;
    until(&mut g, c, |g| {
        g.fleet_eta_turns(c, expedition, frontier) == Some(1)
    })?;
    g.save_to_file(out.join("frontier.json"))?;
    replay_turn(&mut g, c)?;
    let baseline = g.clone();
    order(
        &mut g,
        c,
        PlayerCommand::DecideSettlement {
            ship: ids[2],
            accept: false,
        },
    )?;
    assert!(g.ships().contains_key(&ids[2]));
    assert_eq!(
        g.apply_command(c, g.player_empire(), travel.clone()),
        Err(CommandError::OutOfRange)
    );
    let mut g = baseline;
    order(
        &mut g,
        c,
        PlayerCommand::DecideSettlement {
            ship: ids[2],
            accept: true,
        },
    )?;
    assert!(!g.ships().contains_key(&ids[2]));
    let arrival = g.turn();
    order(&mut g, c, travel)?;
    until(&mut g, c, |g| {
        g.fleets()[&waiting].location == FleetLocation::Orbiting(beyond)
    })?;
    println!(
        "Frontier seed {seed}: {} {} ({}), turn {arrival}; {} → {} on turn {}, ships {:?}, fleet {}. Range {} pc.",
        g.stars()[&frontier].name,
        g.planets()[&orbit].orbit + 1,
        orbit.0,
        g.ships()[&ids[1]].name,
        g.stars()[&beyond].name,
        g.turn(),
        ids,
        waiting.0,
        g.ship_movement(c, ids[1])?.1
    );
    Ok(())
}
fn main() -> Result<()> {
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    let dir = env::args().nth(1).unwrap_or_else(|| "saves/m3".into());
    let seed = env::args()
        .nth(2)
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(1);
    frontier(&c, Path::new(&dir), seed)
}
