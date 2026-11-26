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
    let mut g = GameState::found_empire(
        c,
        config,
        Civilization::PreWarp,
        ShipRules::Tactical,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )?;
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
fn queue(
    g: &mut GameState,
    c: &ContentRegistry,
    colony_id: ColonyId,
    queue: Vec<BuildItem>,
) -> Result<()> {
    order(g, c, PlayerCommand::SetBuildQueue { colony_id, queue })?;
    Ok(())
}
fn modernization(c: &ContentRegistry, out: &Path) -> Result<()> {
    // Select an Advanced opening where an actual research choice improves a frigate.
    let mut start = None;
    for seed in 1..=96 {
        let g = GameState::found_empire(
            c,
            GalaxyConfig {
                seed,
                size_id: "medium".into(),
                player_race_id: "human".into(),
                empire_count: 2,
            },
            Civilization::Advanced,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )?;
        let e = &g.empires()[&g.player_empire()];
        let yards: Vec<_> = g
            .colonies()
            .values()
            .filter(|w| w.owner == e.id)
            .map(|w| w.id)
            .collect();
        if yards.len() < 2 || !e.known_techs.contains("laser_cannon") {
            continue;
        }
        for key in [
            "battle_pods",
            "stealth_field",
            "battle_scanner",
            "augmented_engines",
            "inertial_stabilizer",
            "reinforced_hull",
            "heavy_armor",
            "ecm_jammer",
        ] {
            if e.can_research(c, &c.techs()[key]) && !e.known_techs.contains(key) {
                start = Some((g, seed, yards, key));
                break;
            }
        }
        if start.is_some() {
            break;
        }
    }
    let (mut g, seed, yards, upgrade) = start.ok_or("No suitable Advanced opening")?;
    let owner = g.player_empire();
    let first = yards[0];
    let second = *yards
        .iter()
        .find(|id| g.colonies()[id].star_id != g.colonies()[&first].star_id)
        .ok_or("No second system")?;
    let (first, second) = (second, first);
    let trade = BuildItem::Project("trade_goods".into());
    let mut fit = Blueprint::empty("frigate", "Courier");
    fit.shield = Some("none".into());
    let laser = c
        .equipment
        .weapons
        .iter()
        .find(|w| w.id == "laser_cannon")
        .unwrap();
    fit.banks.push(WeaponBank::standard(laser, 1));
    let courier = publish(&mut g, c, fit.clone(), None)?;
    fit.name = "Vanguard".into();
    let sister = publish(&mut g, c, fit.clone(), None)?;
    queue(
        &mut g,
        c,
        first,
        vec![
            BuildItem::Design(courier.clone()),
            BuildItem::Design(sister),
            trade.clone(),
        ],
    )?;
    let ids: Vec<_> = g.colonies()[&first]
        .build_queue
        .iter()
        .filter_map(|i| match i {
            BuildItem::Reserved(r) => Some(r.ship),
            _ => None,
        })
        .collect();
    until(&mut g, c, |g| {
        ids.iter().all(|id| g.ships().contains_key(id))
    })?;
    let frontier = g.colonies()[&second].star_id;
    let scout = launch(&mut g, c, ids[1], frontier)?;
    research(&mut g, c, upgrade)?;
    until(&mut g, c, |g| {
        g.fleets()[&scout].location == FleetLocation::Orbiting(frontier)
    })?;
    fit.name = "Courier II".into();
    fit.specials.push(upgrade.into());
    let replacement = publish(&mut g, c, fit, Some((courier.id, courier.revision)))?;
    let focus = ids[0];
    let veteran = g.ships()[&focus].clone();
    let sister = g.ships()[&ids[1]].clone();
    queue(&mut g, c, first, vec![trade.clone(), trade.clone()])?;
    queue(&mut g, c, second, vec![trade.clone()])?;
    let home = g.colonies()[&first].star_id;
    order(
        &mut g,
        c,
        PlayerCommand::Relocate {
            colony: second,
            target: Some(home),
        },
    )?;
    let quote = g.refit_offer(c, owner, first, focus, replacement.id)?;
    until(&mut g, c, |g| {
        g.empires()[&owner].treasury >= 5 * quote.price
    })?;
    g.save_to_file(out.join("modernization.json"))?;
    let start = g.turn();
    let balance = g.empires()[&owner].treasury;
    let before = g.empire_summary(c, owner)?.command_used;
    let mut build_only = g.clone();
    queue(
        &mut build_only,
        c,
        second,
        vec![BuildItem::Design(replacement.clone()), trade.clone()],
    )?;
    let BuildItem::Reserved(build) = &build_only.colonies()[&second].build_queue[0] else {
        return Err("Unreserved build".into());
    };
    let built = build.ship;
    until(&mut build_only, c, |game| game.ships().contains_key(&built))?;
    assert_eq!(build_only.ships()[&focus], veteran);
    assert_eq!(
        build_only.empire_summary(c, owner)?.command_used,
        before + 1
    );
    println!(
        "Build-only branch retained {} and launched #{} on turn {} with {} BC and {} command.",
        veteran.name,
        built.0,
        build_only.turn(),
        build_only.empires()[&owner].treasury,
        before + 1
    );
    let mut industry = g.clone();
    order(
        &mut industry,
        c,
        PlayerCommand::BeginRefit {
            quote: Box::new(quote.clone()),
        },
    )?;
    until(&mut industry, c, |game| game.ships().contains_key(&focus))?;
    println!(
        "Industry-only refit returned {} on turn {} with {} BC and {} command.",
        veteran.name,
        industry.turn(),
        industry.empires()[&owner].treasury,
        industry.empire_summary(c, owner)?.command_used
    );
    let mut retained = g.clone();
    replay_turn(&mut retained, c)?;
    assert_eq!(retained.ships()[&focus], veteran);
    let offer = g.refit_offer(c, owner, first, focus, replacement.id)?;
    order(
        &mut g,
        c,
        PlayerCommand::BeginRefit {
            quote: Box::new(offer),
        },
    )?;
    queue(
        &mut g,
        c,
        second,
        vec![BuildItem::Design(replacement.clone()), trade],
    )?;
    let BuildItem::Reserved(r) = &g.colonies()[&second].build_queue[0] else {
        return Err("Missing replacement".into());
    };
    let new = r.ship;
    let (head, price) = g.buy_quote(c, first)?;
    order(
        &mut g,
        c,
        PlayerCommand::Buy {
            colony_id: first,
            head,
            price,
        },
    )?;
    let paid = g.empires()[&owner].treasury;
    replay_turn(&mut g, c)?;
    let finished = g.turn();
    if let Ok(dir) = env::var("ANTARES_QA_SAVES") {
        g.save_to_file(Path::new(&dir).join("second-yard.json"))?;
    }
    assert_eq!(g.ships()[&focus].name, veteran.name);
    assert_eq!(g.ships()[&focus].recorded_price, replacement.price);
    until(&mut g, c, |g| g.ships().contains_key(&new))?;
    assert_eq!(g.ships()[&ids[1]], sister);
    println!(
        "Modernization seed {seed}, {upgrade}, turn {start}, {} and {}; {} #{} ({} PP) -> {} PP, refit {} PP, Buy {} BC ({} -> {}), returned turn {}. {} #{} at {}; replacement #{} launched {} for {}. Command {} -> {}.",
        g.colonies()[&first].name,
        g.colonies()[&second].name,
        veteran.name,
        focus.0,
        veteran.recorded_price,
        replacement.price,
        quote.price,
        price,
        balance,
        paid,
        finished,
        sister.name,
        ids[1].0,
        g.stars()[&frontier].name,
        new.0,
        g.turn(),
        g.stars()[&g.colonies()[&first].star_id].name,
        before,
        g.empire_summary(c, owner)?.command_used
    );
    Ok(())
}
fn spending(c: &ContentRegistry, out: &Path) -> Result<()> {
    let mut g = GameState::load_from_file(out.join("modernization.json"))?;
    let owner = g.player_empire();
    let yards: Vec<_> = g
        .colonies()
        .values()
        .filter(|w| w.owner == owner)
        .map(|w| w.id)
        .collect();
    let offer = g.empires()[&owner]
        .library
        .values()
        .find(|d| d.current.fit.name == "Vanguard")
        .ok_or("Missing frontier design")?
        .current
        .id;
    let start = g.turn();
    for id in &yards {
        let build = g.empires()[&owner].design_offer(c, offer)?;
        queue(&mut g, c, *id, vec![BuildItem::Design(build); 4])?;
    }
    for _ in 0..150 {
        for id in &yards {
            if let Ok((head, price)) = g.buy_quote(c, *id)
                && g.empires()[&owner].treasury >= price
                && matches!(head, BuildItem::Reserved(_))
            {
                order(
                    &mut g,
                    c,
                    PlayerCommand::Buy {
                        colony_id: *id,
                        head,
                        price,
                    },
                )?;
            }
        }
        let mut replay = GameState::load_from_json(&g.save_to_json()?)?;
        let account = g.empire_summary(c, owner)?;
        let before = g.turn();
        let events = order(&mut g, c, PlayerCommand::EndTurn)?;
        let sales: Vec<_> = events
            .iter()
            .filter_map(|ev| match ev {
                TurnEvent::ColonyReport {
                    owner: e,
                    report:
                        ColonyReport::Disposal {
                            ship: Some(id),
                            asset,
                            refund,
                        },
                    ..
                } if *e == owner => Some((id, asset, refund)),
                _ => None,
            })
            .collect();
        if !sales.is_empty() {
            assert!(account.command_used > account.command_capacity);
            if let Ok(dir) = env::var("ANTARES_QA_SAVES") {
                replay.save_to_file(Path::new(&dir).join("insolvency.json"))?;
            }
            assert_eq!(events, order(&mut replay, c, PlayerCommand::EndTurn)?);
            assert_eq!(g, replay);
            replay_turn(&mut g, c)?;
            println!(
                "Advanced spending branch from turn {start}: turn {before}, {} BC, projected income {}, command {}/{}, forced sales {:?}; reloaded payment reproduced.",
                account.treasury,
                account.net_income,
                account.command_used,
                account.command_capacity,
                sales
            );
            return Ok(());
        }
    }
    Err("Spending branch never forced a ship sale".into())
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
    frontier(&c, Path::new(&dir), seed)?;
    modernization(&c, Path::new(&dir))?;
    spending(&c, Path::new(&dir))
}
