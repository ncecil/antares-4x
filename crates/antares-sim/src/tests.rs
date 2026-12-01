use crate::*;
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::OnceLock,
};

fn pack_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla")
}
fn pack() -> &'static ContentRegistry {
    static PACK: OnceLock<ContentRegistry> = OnceLock::new();
    PACK.get_or_init(|| ContentRegistry::load(pack_path()).unwrap())
}
fn config(size: &str, count: usize, seed: u64) -> GalaxyConfig {
    GalaxyConfig {
        seed,
        size_id: size.into(),
        empire_count: count,
        player_race_id: "human".into(),
    }
}
fn game() -> GameState {
    GameState::found_empire(
        pack(),
        config("small", 1, 42),
        Civilization::Average,
        ShipRules::Tactical,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap()
}
fn run(g: &mut GameState, cmd: PlayerCommand) -> Vec<TurnEvent> {
    g.apply_command(pack(), g.player_empire, cmd).unwrap()
}
fn rejected(g: &mut GameState, actor: EmpireId, cmd: PlayerCommand, err: CommandError) {
    let before = g.clone();
    assert_eq!(g.apply_command(pack(), actor, cmd), Err(err));
    assert_eq!(*g, before);
}

#[test]
fn pack_loads_and_reports_source_of_bad_data() {
    let content = pack();
    assert_eq!(content.sizes.len(), 5);
    assert!(content.races.len() >= 4 && content.star_names.len() >= 140);
    assert_eq!(
        content.techs["fusion_drives"].effects.fleet_speed_bonus,
        1.0
    );
    assert_eq!(content.buildings["star_base"].effects.command_points, 1);
    let dir = tempfile::tempdir().unwrap();
    let load_error = || ContentRegistry::load(dir.path()).unwrap_err().to_string();
    assert!(load_error().contains("galaxy.toml"));
    for entry in fs::read_dir(pack_path()).unwrap() {
        let entry = entry.unwrap();
        fs::copy(entry.path(), dir.path().join(entry.file_name())).unwrap();
    }
    let file = dir.path().join("hulls.toml");
    let original = fs::read_to_string(&file).unwrap();
    // Modded catalogs can introduce designs or change production costs.
    fs::write(&file, original.replace("cost = 40\n", "cost = 37\n")).unwrap();
    assert_eq!(
        ContentRegistry::load(dir.path()).unwrap().hulls["scout"].cost,
        37
    );
    for (changes, fragment) in [
        (
            original.replace("id = \"destroyer\"", "id = \"scout\""),
            "duplicate ID",
        ),
        (
            original.replace("cost = 40\n", "cost = 0\n"),
            "invalid cost",
        ),
        (
            original.replace("speed = 3.0", "requires_tech = \"absent\"\nspeed = 3.0"),
            "absent",
        ),
        (original.replace("fuel_range", "fuel_ragne"), "hulls.toml"),
    ] {
        fs::write(&file, changes).unwrap();
        assert!(load_error().contains(fragment));
    }
    fs::write(&file, original).unwrap();
    let file = dir.path().join("techs.toml");
    let original = fs::read_to_string(&file).unwrap();
    fs::write(
        file,
        original.replacen("requires = []", "requires = [\"automated_factories\"]", 1),
    )
    .unwrap();
    assert!(load_error().contains("cyclic prerequisites"));
}

#[test]
fn presets_produce_spaced_galaxies_and_farthest_point_homes() {
    let p = pack();
    for size in p.sizes.values() {
        let opts = config(&size.id, size.max_empires, 1545);
        let g = GameState::found_empire(
            p,
            opts.clone(),
            Civilization::Average,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )
        .unwrap();
        assert_eq!(
            GameState::found_empire(
                p,
                opts,
                Civilization::Average,
                ShipRules::Tactical,
                Difficulty::Average,
                CampaignOptions::default(),
                &Founding::historical()
            )
            .unwrap(),
            g
        );
        assert_eq!(g.stars.len(), size.star_count as usize);
        assert_eq!(g.empires.len(), size.max_empires);
        assert_eq!(g.fleets.len(), 2 * size.max_empires);
        assert_eq!(g.ships.len(), 3 * size.max_empires);
        assert_eq!(
            g.stars
                .values()
                .map(|s| &s.name)
                .collect::<BTreeSet<_>>()
                .len(),
            g.stars.len()
        );
        for star in g.stars.values() {
            assert!((80.0..=size.width - 80.0).contains(&star.position[0]));
            assert!((80.0..=size.height - 80.0).contains(&star.position[1]));
            assert!((1..=5).contains(&star.planets.len()));
            for other in g.stars.values().take_while(|s| s.id < star.id) {
                assert!(distance(star.position, other.position) >= size.min_star_spacing);
            }
        }
        let mut previous = Vec::<[f32; 2]>::new();
        for c in g.colonies.values() {
            let planet = &g.planets[&c.planet_id];
            let race = &p.races[&g.empires[&c.owner].race_id];
            assert_eq!(planet.gravity, race.gravity);
            assert_eq!(
                planet.climate,
                if race.aquatic {
                    PlanetClimate::Ocean
                } else {
                    PlanetClimate::Terran
                }
            );
            assert_eq!(
                planet.size,
                if race.large_home {
                    PlanetSize::Large
                } else {
                    PlanetSize::Medium
                }
            );
            assert_eq!(
                planet.richness,
                if race.rich_home {
                    MineralRichness::Rich
                } else {
                    MineralRichness::Abundant
                }
            );
            assert_eq!(c.population(), 8);
            assert_eq!(c.buildings, p.starting_buildings);
            assert!(g.empires[&c.owner].explored_stars.contains(&c.star_id));
            let fleets: Vec<_> = g.fleets.values().filter(|f| f.owner == c.owner).collect();
            assert!(
                fleets
                    .iter()
                    .all(|f| f.location == FleetLocation::Orbiting(c.star_id))
            );
            assert_eq!(
                fleets[0]
                    .ships
                    .iter()
                    .map(|id| &*g.ships[id].hull_id)
                    .collect::<Vec<_>>(),
                ["scout", "scout"]
            );
            assert_eq!(g.ships[&fleets[1].ships[0]].hull_id, "colony_ship");
            let home = g.stars[&c.star_id].position;
            if !previous.is_empty() {
                let nearest = |pos| {
                    previous
                        .iter()
                        .map(|p| distance(pos, *p))
                        .fold(f32::INFINITY, f32::min)
                };
                assert!(
                    g.stars
                        .values()
                        .all(|s| nearest(s.position) <= nearest(home))
                );
            }
            previous.push(home);
        }
    }
}

#[test]
fn generation_rejects_bad_settings_and_uses_unique_fallback_names() {
    let p = pack();
    for count in [0, 9] {
        assert!(matches!(
            GameState::new_game(p, config("small", count, 42)),
            Err(GalaxyError::EmpireCount { .. })
        ));
    }
    assert!(matches!(
        GameState::new_game(p, config("absent", 1, 42)),
        Err(GalaxyError::UnknownSize(_))
    ));
    let mut c = config("small", 1, 42);
    c.player_race_id = "absent".into();
    assert!(matches!(
        GameState::new_game(p, c),
        Err(GalaxyError::UnknownRace(_))
    ));
    let mut custom = ContentRegistry::load(pack_path()).unwrap();
    custom.star_names = vec!["Sector-1".into()];
    let g = GameState::new_game(&custom, config("small", 1, 21)).unwrap();
    assert_eq!(
        g.stars
            .values()
            .map(|s| &s.name)
            .collect::<BTreeSet<_>>()
            .len(),
        20
    );
    assert_ne!(
        g.stars[&StarId(0)].position,
        game().stars[&StarId(0)].position
    );
    custom.sizes.get_mut("small").unwrap().classic_layout = None;
    custom.sizes.get_mut("small").unwrap().min_star_spacing = 1_000_000.0;
    assert!(matches!(
        GameState::new_game(&custom, config("small", 1, 42)),
        Err(GalaxyError::TooCrowded(_))
    ));
}

fn navigation_fixture() -> (GameState, StarId, StarId, StarId) {
    let mut g = game();
    let home = g.colonies[&ColonyId(0)].star_id;
    let others: Vec<_> = g
        .stars
        .keys()
        .copied()
        .filter(|id| *id != home)
        .take(2)
        .collect();
    for id in &others {
        let pid = g.stars[id].planets[0];
        let p = g.planets.get_mut(&pid).unwrap();
        p.body = Body::Planet;
        p.special = Special::None;
    }
    for (id, x) in [(home, 100.0), (others[0], 460.0), (others[1], 700.0)] {
        g.stars.get_mut(&id).unwrap().position = [x, 200.0];
    }
    for fleet in g.fleets.values_mut() {
        fleet.position = [100.0, 200.0];
    }
    (g, home, others[0], others[1])
}

#[test]
fn fleet_arrives_once_and_needs_a_colony_to_extend_range() {
    let (mut g, home, waypoint, dest) = navigation_fixture();
    let player = g.player_empire;
    let scout = FleetId(0);
    let transport = FleetId(1);
    let fly = |fleet_id, destination| PlayerCommand::MoveFleet {
        fleet_id,
        destination,
    };
    assert_eq!(g.fleet_eta_turns(pack(), scout, waypoint), Some(3));
    run(&mut g, fly(scout, waypoint));
    run(&mut g, fly(transport, waypoint));
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.fleets[&scout].position, [220.0, 200.0]);
    assert_eq!(g.fleets[&transport].position, [220.0, 200.0]);
    assert!(!g.empires[&player].explored_stars.contains(&waypoint));
    rejected(&mut g, player, fly(scout, home), CommandError::OutOfContact);
    assert!(run(&mut g, PlayerCommand::EndTurn).is_empty());
    let events = run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(
        events,
        [
            TurnEvent::StarExplored {
                empire: player,
                star_id: waypoint
            },
            TurnEvent::FleetArrived {
                fleet_id: scout,
                star_id: waypoint
            },
            TurnEvent::FleetArrived {
                fleet_id: transport,
                star_id: waypoint
            }
        ]
    );
    rejected(&mut g, player, fly(scout, dest), CommandError::OutOfRange);
    let pid = g.stars[&waypoint].planets[0];
    rejected(
        &mut g,
        player,
        PlayerCommand::ColonizePlanet {
            fleet_id: scout,
            planet_id: pid,
        },
        CommandError::NoColonyShip,
    );
    g.planets.get_mut(&pid).unwrap().climate = PlanetClimate::Barren;
    let ship = g.fleets[&transport].ships[0];
    let events = run(
        &mut g,
        PlayerCommand::ColonizePlanet {
            fleet_id: transport,
            planet_id: pid,
        },
    );
    let cid = g.planets[&pid].colony_id.unwrap();
    assert_eq!(
        events,
        [TurnEvent::ColonyFounded {
            colony_id: cid,
            planet_id: pid,
            star_id: waypoint
        }]
    );
    assert_eq!(g.event_log().len(), 4);
    assert_eq!(
        (g.colonies[&cid].population(), g.colonies[&cid].workers()),
        (1, 1)
    );
    assert!(!g.fleets.contains_key(&transport) && !g.ships.contains_key(&ship));
    run(&mut g, fly(scout, home));
    for _ in 0..3 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    // Destination is 600 from both scout and home, but only 240 from the new colony.
    assert!(g.is_star_in_fuel_range(pack(), player, scout, dest));
    run(&mut g, fly(scout, dest));
}

#[test]
fn mixed_fleets_use_limiting_ship_and_engine_and_range_research() {
    let (mut g, _, waypoint, dest) = navigation_fixture();
    let player = g.player_empire;
    let scout = FleetId(0);
    let other = g.fleets.remove(&FleetId(1)).unwrap();
    g.fleets.get_mut(&scout).unwrap().ships.extend(other.ships);
    g.stars.get_mut(&dest).unwrap().position = [520.0, 200.0];
    assert_eq!(g.fleet_eta_turns(pack(), scout, waypoint), Some(3));
    assert!(!g.is_star_in_fuel_range(pack(), player, scout, dest));
    g.empires
        .get_mut(&player)
        .unwrap()
        .known_techs
        .extend(["fusion_drives".into(), "deuterium_fuel_cells".into()]);
    assert_eq!(g.fleet_eta_turns(pack(), scout, waypoint), Some(2));
    assert!(g.is_star_in_fuel_range(pack(), player, scout, dest));
    let summary = g.empire_summary(pack(), player).unwrap();
    assert_eq!(
        (
            summary.effective_fuel_range_pc,
            summary.effective_speed_bonus_pc
        ),
        (9.0, 1.0)
    );
    run(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: scout,
            destination: waypoint,
        },
    );
    for _ in 0..2 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let planet = g.stars[&waypoint].planets[0];
    g.planets.get_mut(&planet).unwrap().climate = PlanetClimate::Terran;
    run(
        &mut g,
        PlayerCommand::ColonizePlanet {
            fleet_id: scout,
            planet_id: planet,
        },
    );
    assert_eq!(g.fleets[&scout].ships.len(), 2);
    assert_eq!(
        g.colonies[&g.planets[&planet].colony_id.unwrap()].farmers(),
        1
    );
}

#[test]
fn invalid_player_orders_preserve_the_entire_state() {
    let mut g = GameState::new_game(pack(), config("small", 2, 42)).unwrap();
    let player = g.player_empire;
    let c = ColonyId(0);
    let jobs = |farmers, workers, scientists| PlayerCommand::SetPopulationJobs {
        colony_id: c,
        farmers,
        workers,
        scientists,
    };
    rejected(&mut g, EmpireId(1), jobs(8, 0, 0), CommandError::NotOwner);
    rejected(
        &mut g,
        EmpireId(77),
        PlayerCommand::EndTurn,
        CommandError::UnknownEmpire(EmpireId(77)),
    );
    rejected(
        &mut g,
        player,
        jobs(u32::MAX, 5, 4),
        CommandError::InvalidJobs(8),
    );
    let queue = |id: &str| PlayerCommand::SetBuildQueue {
        colony_id: c,
        queue: vec![
            BuildItem::Ship("scout".into()),
            BuildItem::Building(id.into()),
        ],
    };
    rejected(
        &mut g,
        player,
        queue("research_lab"),
        CommandError::MissingTech("research_laboratory".into()),
    );
    rejected(
        &mut g,
        player,
        queue("star_base"),
        CommandError::DuplicateBuilding("star_base".into()),
    );
    rejected(
        &mut g,
        player,
        queue("unknown"),
        missing("building", "unknown"),
    );
    let planet = g.colonies[&c].planet_id;
    rejected(
        &mut g,
        player,
        PlayerCommand::ColonizePlanet {
            fleet_id: FleetId(1),
            planet_id: planet,
        },
        CommandError::AlreadyColonized,
    );
    let home = g.colonies[&c].star_id;
    rejected(
        &mut g,
        player,
        PlayerCommand::MoveFleet {
            fleet_id: FleetId(2),
            destination: home,
        },
        CommandError::NotOwner,
    );
    let mut custom = ContentRegistry::load(pack_path()).unwrap();
    custom
        .techs
        .get_mut("fusion_drives")
        .unwrap()
        .requires
        .push("deuterium_fuel_cells".into());
    let before = g.clone();
    assert_eq!(
        g.apply_command(
            &custom,
            player,
            PlayerCommand::SelectResearch {
                tech_id: "fusion_drives".into()
            }
        ),
        Err(CommandError::MissingTech("deuterium_fuel_cells".into()))
    );
    assert_eq!(g, before);
}

#[test]
fn research_unlocks_building_and_production_completes_queue_in_order() {
    let mut g = game();
    let player = g.player_empire;
    let id = ColonyId(0);
    let home = g.colonies[&id].star_id;
    let research = PlayerCommand::SelectResearch {
        tech_id: "automated_factories".into(),
    };
    let factory = BuildItem::Building("automated_factory".into());
    let queue = |items| PlayerCommand::SetBuildQueue {
        colony_id: id,
        queue: items,
    };
    rejected(
        &mut g,
        player,
        queue(vec![factory.clone()]),
        CommandError::MissingTech("automated_factories".into()),
    );
    // Hold population at capacity to isolate the research and shipyard clocks.
    let planet = g.colonies[&id].planet_id;
    g.planets.get_mut(&planet).unwrap().size = PlanetSize::Small;
    run(
        &mut g,
        PlayerCommand::SetPopulationJobs {
            colony_id: id,
            farmers: 4,
            workers: 3,
            scientists: 1,
        },
    );
    run(
        &mut g,
        PlayerCommand::SelectResearch {
            tech_id: "reinforced_hull".into(),
        },
    );
    while !g.empires[&player].known_techs.contains("reinforced_hull") {
        run(&mut g, PlayerCommand::EndTurn);
    }
    run(&mut g, research.clone());
    assert_eq!(
        g.empire_summary(pack(), player)
            .unwrap()
            .active_research_turns,
        Some(31)
    );
    for _ in 0..30 {
        assert!(run(&mut g, PlayerCommand::EndTurn).is_empty());
    }
    assert_eq!(g.empires[&player].research_progress, 150);
    let mut discovered = false;
    for _ in 0..50 {
        let events = run(&mut g, PlayerCommand::EndTurn);
        if events
            == [TurnEvent::TechResearched {
                empire: player,
                tech_id: "automated_factories".into(),
            }]
        {
            discovered = true;
            break;
        }
    }
    assert!(discovered, "discovery is certain by twice the field cost");
    assert_eq!(g.empires[&player].research_progress, 0);
    assert!(g.empires[&player].active_research.is_none());
    rejected(
        &mut g,
        player,
        research,
        CommandError::AlreadyKnown("automated_factories".into()),
    );
    rejected(
        &mut g,
        player,
        queue(vec![factory.clone(), factory.clone()]),
        CommandError::DuplicateBuilding("automated_factory".into()),
    );
    // The ship needs its own new orbiting fleet while the two original fleets are away.
    let dest = *g
        .stars
        .keys()
        .find(|&&s| s != home && g.is_star_in_fuel_range(pack(), player, FleetId(1), s))
        .unwrap();
    for fleet_id in [FleetId(0), FleetId(1)] {
        run(
            &mut g,
            PlayerCommand::MoveFleet {
                fleet_id,
                destination: dest,
            },
        );
    }
    run(
        &mut g,
        queue(vec![
            factory,
            BuildItem::Ship("scout".into()),
            BuildItem::Ship("colony_ship".into()),
        ]),
    );
    assert_eq!(g.colonies[&id].production_stored, 0);
    // 9 worker PP, threshold 4, 3 cleanup = 6 for the queue.
    assert_eq!(
        g.colony_yields(pack(), id).unwrap().turns_to_build_front,
        Some(10)
    );
    let old_ships = g.ships.len();
    for _ in 0..9 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    assert_eq!(g.colonies[&id].production_stored, 54);
    let events = run(&mut g, PlayerCommand::EndTurn);
    assert!(events.iter().any(|e|matches!(e,TurnEvent::BuildingCompleted{building_id,..} if building_id=="automated_factory")));
    assert_eq!(g.colonies[&id].production_stored, 0);
    // The factory starts producing and costing maintenance the following turn.
    assert_eq!(
        g.empires[&player].treasury,
        50 + (g.turn() as i32 - 11) * 12 + 10 * 9
    );
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!(
        (y.food_net, y.maintenance, y.production, y.research),
        (0, 4, 13, 5)
    );
    assert_eq!(y.turns_to_build_front, Some(3));
    for _ in 0..3 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    assert_eq!(g.ships.len(), old_ships + 1);
    let new_ship = g.ships.keys().next_back().unwrap();
    let fleet = g
        .fleets
        .values()
        .find(|f| f.ships.contains(new_ship))
        .unwrap();
    assert_eq!(fleet.location, FleetLocation::Orbiting(home));
    assert_eq!(fleet.ships, vec![*new_ship]);
    assert_eq!(g.colonies[&id].production_stored, 4);
    let summary = g.empire_summary(pack(), player).unwrap();
    assert_eq!((summary.net_income, summary.research_per_turn), (8, 5));
    assert_eq!(g.colonies[&id].population(), 8);
}

#[test]
fn idle_turns_preserve_earned_credit_and_funded_ships_launch_one_per_turn() {
    let mut g = game();
    let id = ColonyId(0);
    let scout = BuildItem::Ship("scout".into());
    let queue = |queue| PlayerCommand::SetBuildQueue {
        colony_id: id,
        queue,
    };
    run(&mut g, queue(vec![BuildItem::Ship("colony_ship".into())]));
    for _ in 0..10 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    run(&mut g, queue(vec![]));
    for _ in 0..5 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    assert_eq!(g.colonies[&id].production_stored, 60);
    g = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    run(&mut g, queue(vec![scout.clone(), scout]));
    assert_eq!(construction_turns([35, 35], 60, 6), Some(2));
    for (remaining, credit) in [(1, 31), (0, 2)] {
        let events = run(&mut g, PlayerCommand::EndTurn);
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, TurnEvent::ShipBuilt { .. }))
                .count(),
            1
        );
        assert_eq!(g.colonies[&id].build_queue.len(), remaining);
        assert_eq!(g.colonies[&id].production_stored, credit);
    }
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.colonies[&id].production_stored, 2);
    assert_eq!(construction_turns([60], 0, 8), Some(8));
    assert_eq!(construction_turns([60], 52, 8), Some(1));
    assert_eq!(construction_turns([60], 52, 0), None);
}

#[test]
fn population_capacity_yields_growth_and_starvation() {
    let mut g = game();
    let id = ColonyId(0);
    let planet_id = g.colonies[&id].planet_id;
    let planet = g.planets.get_mut(&planet_id).unwrap();
    for (size, climate, max_pop, food) in [
        (PlanetSize::Tiny, PlanetClimate::Toxic, 1, 0),
        (PlanetSize::Small, PlanetClimate::Desert, 3, 1),
        (PlanetSize::Large, PlanetClimate::Swamp, 8, 2),
        (PlanetSize::Huge, PlanetClimate::Gaia, 25, 3),
        (PlanetSize::Medium, PlanetClimate::Terran, 12, 2),
    ] {
        planet.size = size;
        planet.climate = climate;
        assert_eq!(planet.base_max_population(), max_pop);
        assert_eq!(planet.climate.food_per_farmer(), food);
    }
    let colony = g.colonies.get_mut(&id).unwrap();
    colony.buildings.extend([
        "biospheres".into(),
        "research_lab".into(),
        "hydroponic_farm".into(),
    ]);
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!((y.food_produced, y.max_population), (10, 14));
    let growth = y.growth["human"];
    assert_eq!(growth, 82); // sqrt(2000 * 6 * 8 / 14)
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.colonies[&id].growth["human"], growth);
}

#[test]
fn failed_turn_rolls_back_fleet_and_colony_changes() {
    let (mut g, _, dest, _) = navigation_fixture();
    run(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: FleetId(0),
            destination: dest,
        },
    );
    let player = g.player_empire;
    g.empires.get_mut(&player).unwrap().treasury = i32::MAX;
    rejected(
        &mut g,
        player,
        PlayerCommand::EndTurn,
        CommandError::LimitReached,
    );
}

#[test]
fn save_roundtrips_files_rng_and_reports_unknown_versions_or_broken_links() {
    let mut g = game();
    g.rng.next_u64();
    let json = g.save_to_json().unwrap();
    let mut loaded = GameState::load_from_json(&json).unwrap();
    assert_eq!(g, loaded);
    assert_eq!(g.rng.next_u64(), loaded.rng.next_u64());
    assert!(matches!(
        GameState::load_from_json(r#"{"save_version":99,"state":"future format"}"#),
        Err(SaveError::UnsupportedVersion(99))
    ));
    assert!(matches!(
        GameState::load_from_json("{"),
        Err(SaveError::Json(_))
    ));
    let mut bad: serde_json::Value = serde_json::from_str(&json).unwrap();
    bad["state"]["fleets"]["0"]["ships"][0] = 999.into();
    assert!(matches!(
        GameState::load_from_json(&bad.to_string()),
        Err(SaveError::InvalidState(_))
    ));
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("saves/turn.json");
    g.save_to_file(&path).unwrap();
    run(&mut g, PlayerCommand::EndTurn);
    g.save_to_file(&path).unwrap();
    assert_eq!(GameState::load_from_file(&path).unwrap(), g);
}

#[test]
fn fresh_terran_colony_grows_a_worker_then_builds_barracks() {
    let (mut g, _, waypoint, _) = navigation_fixture();
    run(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: FleetId(1),
            destination: waypoint,
        },
    );
    for _ in 0..3 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let target = g.stars[&waypoint].planets[0];
    let planet = g.planets.get_mut(&target).unwrap();
    planet.climate = PlanetClimate::Terran;
    planet.size = PlanetSize::Large;
    planet.richness = MineralRichness::UltraRich;
    run(
        &mut g,
        PlayerCommand::ColonizePlanet {
            fleet_id: FleetId(1),
            planet_id: target,
        },
    );
    let id = g.planets[&target].colony_id.unwrap();
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![BuildItem::Building("marine_barracks".into())],
        },
    );
    for _ in 0..13 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!(
        (y.production, y.food_net, y.turns_to_growth),
        (0, 1, Some(11))
    );
    for _ in 0..11 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!((y.production, y.turns_to_build_front), (8, Some(8)));
    for _ in 0..8 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    assert!(g.colonies[&id].buildings.contains("marine_barracks"));
}

#[test]
fn installed_names_precede_overflow_and_leave_the_galaxy_and_rng_intact() {
    let mut c = ContentRegistry::load(pack_path()).unwrap();
    let config = config("small", 6, 42);
    let plain = GameState::new_game(&c, config.clone()).unwrap();
    let homes = (0..13).map(|i| format!("Home {i}")).collect::<Vec<_>>();
    let systems = (0..30).map(|i| format!("System {i}")).collect::<Vec<_>>();
    c.set_system_names(homes.clone(), systems);
    let named = GameState::new_game(&c, config.clone()).unwrap();
    assert_eq!(named.rng, plain.rng);
    assert_eq!(named.planets, plain.planets);
    assert_eq!(named.fleets, plain.fleets);
    for (id, star) in &plain.stars {
        assert_eq!(named.stars[id].position, star.position);
        assert_eq!(named.stars[id].class, star.class);
    }
    let player_home = named.colonies[&ColonyId(0)].star_id;
    assert_eq!(named.stars[&player_home].name, "Home 5");
    assert_eq!(
        named
            .stars
            .values()
            .filter(|s| s.name.starts_with("Home "))
            .count(),
        6
    );
    assert!(
        named
            .stars
            .values()
            .all(|s| Some(s.id) == named.monsters().orion
                || s.name.starts_with("Home ")
                || s.name.starts_with("System "))
    );
    c.set_system_names(
        homes,
        vec!["Unique".into(), "unique".into(), "Home 5".into()],
    );
    let overflow = GameState::new_game(&c, config.clone()).unwrap();
    assert!(overflow.stars.values().any(|s| s.name == "Unique"));
    assert!(
        overflow
            .stars
            .values()
            .any(|s| c.star_names.contains(&s.name))
    );
    assert_eq!(
        overflow.stars.len(),
        overflow
            .stars
            .values()
            .map(|s| s.name.to_lowercase())
            .collect::<BTreeSet<_>>()
            .len()
    );
    assert_eq!(overflow, GameState::new_game(&c, config).unwrap());
    assert_eq!(
        named,
        GameState::load_from_json(&named.save_to_json().unwrap()).unwrap()
    );
}

#[test]
fn installed_economy_tables_drive_colony_output_and_upkeep() {
    #[derive(serde::Deserialize)]
    struct Reference {
        food_by_climate: [i32; 10],
        climate_maintenance: [i32; 10],
        minerals: [i32; 5],
    }
    let reference: Reference = toml::from_str(include_str!("../tests/reference/m1.toml")).unwrap();
    let mut g = game();
    let id = ColonyId(0);
    let planet_id = g.colonies[&id].planet_id;
    let base_upkeep = 3; // Marine Barracks (1) and Star Base (2).
    for (i, &climate) in PlanetClimate::ALL.iter().enumerate() {
        g.planets.get_mut(&planet_id).unwrap().climate = climate;
        let y = g.colony_yields(pack(), id).unwrap();
        assert_eq!(
            y.food_produced,
            4 * reference.food_by_climate[i],
            "{climate:?}"
        );
        let expected = (base_upkeep * (100 + reference.climate_maintenance[i]) + 50) / 100;
        assert_eq!(y.maintenance, expected, "{climate:?}");
        assert_eq!(
            g.empire_summary(pack(), g.player_empire)
                .unwrap()
                .net_income,
            12 + 3 + y.local_net.max(0) / 2 - expected
        );
    }
    for (i, &richness) in MineralRichness::ALL.iter().enumerate() {
        g.planets.get_mut(&planet_id).unwrap().richness = richness;
        assert_eq!(
            g.colony_yields(pack(), id).unwrap().gross_production,
            2 * reference.minerals[i]
        );
    }

    // Woo II in retained-local-food-and-factory.md: a Toxic Hydroponic Farm
    // supplies two food and costs three BC, with no farm worker or farmland.
    g.planets.get_mut(&planet_id).unwrap().climate = PlanetClimate::Toxic;
    g.colonies.get_mut(&id).unwrap().buildings = ["hydroponic_farm".into()].into();
    let jobs = |farmers, workers| PlayerCommand::SetPopulationJobs {
        colony_id: id,
        farmers,
        workers,
        scientists: 0,
    };
    run(&mut g, jobs(0, 8));
    let player = g.player_empire;
    g.empires.get_mut(&player).unwrap().race_id = "sakkra".into();
    rejected(&mut g, player, jobs(1, 7), CommandError::NoFarmland);
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!((y.food_produced, y.maintenance), (2, 3));
    assert_eq!(
        y.added_upkeep(PlanetClimate::Toxic, &pack().buildings()["marine_barracks"]),
        2
    );
}

#[test]
fn active_research_rolls_after_output_and_keeps_progress_when_switching() {
    // colony-food-research.md: switching to Hydroponic Farm at 110 stored RP,
    // then producing 20 RP, can leave 130 stored and the 80-RP field unearned.
    assert_eq!(breakthrough_chance(80, 110, 20), 62);
    assert_eq!(breakthrough_chance(80, 60, 20), 0);
    assert_eq!(breakthrough_chance(150, 150, 1), 1);
    let mut g = game();
    let player = g.player_empire;
    let research = |id: &str| PlayerCommand::SelectResearch { tech_id: id.into() };
    let initial_rng = g.rng;
    let opening = g.empire_summary(pack(), player).unwrap().research_per_turn;
    assert!(opening > 0);
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.rng, initial_rng);
    assert_eq!(g.empires[&player].research_progress, opening);
    let mut g = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.empires[&player].research_progress, opening);
    // Four unmodified scientists under Democracy produce 18 RP. A retained
    // 110-RP balance therefore advances to 128 if the roll misses.
    run(
        &mut g,
        PlayerCommand::SetPopulationJobs {
            colony_id: ColonyId(0),
            farmers: 4,
            workers: 0,
            scientists: 4,
        },
    );
    run(&mut g, research("biospheres"));
    assert_eq!(g.empires[&player].research_progress, opening);
    g.empires.get_mut(&player).unwrap().research_progress = 110;
    run(&mut g, research("hydroponic_farms"));
    assert_eq!(g.empires[&player].research_progress, 110);
    g.rng = SimRng::new(0); // This campaign's first percentile roll is 89.
    let mut resumed = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    for game in [&mut g, &mut resumed] {
        run(game, PlayerCommand::EndTurn);
        assert_eq!(game.empires[&player].research_progress, 128);
        assert!(
            !game.empires[&player]
                .known_techs
                .contains("hydroponic_farms")
        );
        for _ in 0..2 {
            run(game, PlayerCommand::EndTurn);
        }
        assert!(
            game.empires[&player]
                .known_techs
                .contains("hydroponic_farms")
        );
        assert_eq!(game.empires[&player].research_progress, 0);
    }
    assert_eq!(g, resumed);
}

#[test]
fn ordinary_and_extended_tanks_apply_to_the_current_fuel_cell_range() {
    let mut g = game();
    let player = g.player_empire;
    let fleet = FleetId(0);
    let scout = g.fleets[&fleet].ships[0];
    let hull = |id: &str| &pack().hulls()[id];
    for (researched, normal, extended) in [(false, 4., 6.), (true, 6., 9.)] {
        if researched {
            g.empires
                .get_mut(&player)
                .unwrap()
                .known_techs
                .insert("deuterium_fuel_cells".into());
        }
        g.ships
            .get_mut(&scout)
            .unwrap()
            .fitted
            .as_mut()
            .unwrap()
            .fit
            .specials = vec!["extended_fuel_tanks".into()];
        assert_eq!(g.fleet_fuel_range_pc(pack(), fleet), Ok(extended));
        assert_eq!(
            g.hull_movement(pack(), player, hull("colony_ship"))
                .unwrap()
                .1,
            extended
        );
        g.ships
            .get_mut(&scout)
            .unwrap()
            .fitted
            .as_mut()
            .unwrap()
            .fit
            .specials
            .clear();
        assert_eq!(g.fleet_fuel_range_pc(pack(), fleet), Ok(normal));
        assert_eq!(
            g.hull_movement(pack(), player, hull("frigate")).unwrap().1,
            normal
        );
    }
}

#[test]
fn recorded_factory_construction_finishes_with_six_points_carried() {
    // Authored production-equivalent inputs. retained-local-food-and-factory.md: Home begins with 2 PP, contributes
    // 16 for four turns, and carries 6. Only those production inputs are
    // reproduced here; the captured world had 18 worker PP and 2 cleanup.
    let mut g = game();
    let id = ColonyId(0);
    let planet = g.colonies[&id].planet_id;
    // Four Rich workers produce 20 PP. Nano Disassemblers raise the Medium
    // threshold to 12. Four cleanup leaves the recorded contribution of 16.
    g.planets.get_mut(&planet).unwrap().richness = MineralRichness::Rich;
    g.empires
        .get_mut(&g.player_empire)
        .unwrap()
        .known_techs
        .insert("nano_disassemblers".into());
    g.colonies.get_mut(&id).unwrap().production_stored = 2;
    g.empires
        .get_mut(&g.player_empire)
        .unwrap()
        .known_techs
        .insert("automated_factories".into());
    run(
        &mut g,
        PlayerCommand::SetPopulationJobs {
            colony_id: id,
            farmers: 4,
            workers: 4,
            scientists: 0,
        },
    );
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![BuildItem::Building("automated_factory".into())],
        },
    );
    assert_eq!(
        g.colony_yields(pack(), id).unwrap().turns_to_build_front,
        Some(4)
    );
    for stock in [18, 34, 50] {
        run(&mut g, PlayerCommand::EndTurn);
        assert_eq!(g.colonies[&id].production_stored, stock);
        assert!(!g.colonies[&id].buildings.contains("automated_factory"));
    }
    run(&mut g, PlayerCommand::EndTurn);
    assert!(g.colonies[&id].buildings.contains("automated_factory"));
    assert_eq!(g.colonies[&id].production_stored, 6);
}

#[test]
fn stock_openings_match_independent_homeworld_accounts() {
    // The initial allocation meets industrial then food upkeep, balances the
    // two remaining job totals, then gives the marginal worker back to science.
    let cases = [
        ("alkari", [4, 2, 2, 8, 6, 10, 12]),
        ("bulrathi", [4, 1, 3, 8, 3, 9, 12]),
        ("darlok", [4, 1, 3, 8, 3, 9, 12]),
        ("elerian", [4, 1, 3, 8, 3, 5, 12]),
        ("gnolam", [4, 1, 3, 8, 3, 9, 12]),
        ("human", [4, 2, 2, 8, 6, 9, 12]),
        ("klackon", [2, 2, 4, 9, 10, 12, 16]),
        ("meklar", [2, 2, 4, 4, 4, 12, 12]),
        ("mrrshan", [4, 1, 3, 8, 5, 9, 12]),
        ("psilon", [4, 2, 2, 8, 6, 10, 16]),
        ("sakkra", [3, 1, 4, 9, 3, 6, 24]),
        ("silicoid", [0, 3, 5, 0, 9, 15, 15]),
        ("trilarian", [3, 2, 3, 9, 6, 9, 15]),
    ];
    assert_eq!(cases.len(), pack().races.len());
    for (race, expected) in cases {
        let mut opts = config("small", 4, 1548);
        opts.player_race_id = race.into();
        let game = GameState::new_game(pack(), opts).unwrap();
        let c = &game.colonies[&ColonyId(0)];
        let before = game.save_to_json().unwrap();
        let y = game.colony_yields(pack(), c.id).unwrap();
        assert_eq!(
            [
                c.farmers() as i32,
                c.workers() as i32,
                c.scientists() as i32,
                y.food_produced,
                y.production,
                y.research,
                y.max_population as i32
            ],
            expected,
            "{race}"
        );
        assert_eq!(game.save_to_json().unwrap(), before);
    }
}

#[test]
fn resident_limits_cleanup_and_refusals() {
    let mut g = game();
    let id = ColonyId(0);
    let actor = g.player_empire;
    let p = g.colonies[&id].planet_id;
    g.planets.get_mut(&p).unwrap().climate = PlanetClimate::Ocean;
    let c = g.colonies.get_mut(&id).unwrap();
    c.residents.truncate(5);
    c.residents[4].species = Species::Stock("trilarian".into());
    let c = &g.colonies[&id];
    for (s, limit, room) in [("human", 4, false), ("trilarian", 15, true)] {
        let species = Species::Stock(s.into());
        assert_eq!(
            g.species_limit(pack(), &g.planets[&p], actor, &species)
                .unwrap(),
            limit
        );
        assert_eq!(g.population_room(pack(), c, &species).unwrap(), room);
    }
    // Two Klackon workers under a Human government. No mixed-race penalty.
    let c = g.colonies.get_mut(&id).unwrap();
    c.residents.truncate(2);
    for r in &mut c.residents {
        r.species = Species::Stock("klackon".into());
        r.job = Job::Worker;
    }
    c.residents[1].job = Job::Scientist;
    let selected = c.residents[1].id;
    c.build_queue = vec![BuildItem::Ship("scout".into())];
    let planet = g.planets.get_mut(&p).unwrap();
    planet.size = PlanetSize::Tiny;
    planet.climate = PlanetClimate::Barren;
    let cmd = |job| PlayerCommand::AssignResident {
        colony_id: id,
        resident_id: selected,
        job,
    };
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!(
        (
            y.gross_production,
            y.cleanup,
            y.production,
            y.turns_to_build_front
        ),
        (4, 1, 3, Some(12))
    );
    run(&mut g, cmd(Job::Worker));
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!(
        (
            y.gross_production,
            y.cleanup,
            y.production,
            y.turns_to_build_front
        ),
        (8, 3, 5, Some(7))
    );
    rejected(&mut g, actor, cmd(Job::Farmer), CommandError::NoFarmland);
    g.colonies
        .get_mut(&id)
        .unwrap()
        .buildings
        .insert("pollution_processor".into());
    let y = g.colony_yields(pack(), id).unwrap();
    assert_eq!(
        (y.cleanup, y.production, y.turns_to_build_front),
        (1, 7, Some(5))
    );
    // Keep the selected worker alive through this deliberately unfed turn.
    g.colonies
        .get_mut(&id)
        .unwrap()
        .growth
        .insert("klackon".into(), 500);
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.colonies[&id].production_stored, 7);
    let r = &mut g.colonies.get_mut(&id).unwrap().residents[1];
    r.species = Species::Android;
    r.specialty = Some(Job::Worker);
    rejected(
        &mut g,
        actor,
        cmd(Job::Scientist),
        CommandError::FixedSpecialty,
    );
}

#[test]
fn old_reports_reopen_with_fleet_names_and_quiet_population_growth() {
    let mut g = game();
    let owner = g.player_empire;
    let home = g.colonies[&ColonyId(0)].star_id;
    let reports = &mut g.empires.get_mut(&owner).unwrap().intel.reports;
    reports.clear();
    for (target, message) in [
        (
            Destination::Colony(ColonyId(0)),
            "Turn 1 · Home · resident #5 born",
        ),
        (
            Destination::Fleet(FleetId(0), home),
            "Fleet 0 arrived at Home.",
        ),
        (
            Destination::Colony(ColonyId(0)),
            "Turn 1 · Home · completed 5 freight units",
        ),
    ] {
        reports.push_back(Report {
            target,
            message: message.into(),
            turn: 1,
            scene: None,
            incursion: false,
        });
    }
    let mut old: serde_json::Value = serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
    old["save_version"] = 17.into();
    let restored = GameState::load_from_json(&old.to_string()).unwrap();
    let messages: Vec<_> = restored.empires[&owner]
        .intel
        .reports
        .iter()
        .map(|r| r.message.as_str())
        .collect();
    assert_eq!(
        messages,
        [
            "Your fleet has arrived at Home.",
            "Turn 1 · Home · completed 5 freight units"
        ]
    );
}

#[test]
fn migrate_v1_with_partial_project_and_continue() {
    let mut g = game();
    let id = ColonyId(0);
    let p = g.colonies[&id].planet_id;
    let mut legacy: serde_json::Value = serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
    legacy["save_version"] = 1.into();
    let row = &mut legacy["state"]["colonies"]["0"];
    for key in ["residents", "growth", "blockaded", "paid_work"] {
        row.as_object_mut().unwrap().remove(key);
    }
    row["population"] = 8.into();
    row["farmers"] = 4.into();
    row["workers"] = 3.into();
    row["scientists"] = 1.into();
    row["growth_progress"] = 421.into();
    row["production_stored"] = 32.into();
    row["build_queue"] = serde_json::json!([{"Ship":"scout"},{"Ship":"frigate"}]);
    for row in legacy["state"]["planets"]
        .as_object_mut()
        .unwrap()
        .values_mut()
    {
        for key in ["gravity", "body", "special", "soil_enriched"] {
            row.as_object_mut().unwrap().remove(key);
        }
    }
    legacy["state"]["planets"][p.0.to_string()]["climate"] = "Ocean".into();
    let empire = &mut legacy["state"]["empires"]["0"];
    empire.as_object_mut().unwrap().remove("research_fields");
    empire.as_object_mut().unwrap().remove("research_seed");
    empire["known_techs"] = serde_json::json!(["automated_factories"]);
    empire["research_progress"] = 71.into();
    for active in [None, Some("fusion_drives")] {
        legacy["state"]["empires"]["0"]["active_research"] = serde_json::json!(active);
        let migrated = GameState::load_from_json(&legacy.to_string()).unwrap();
        let e = &migrated.empires[&migrated.player_empire];
        assert_eq!(e.active_research.as_deref(), active);
        assert_eq!(e.research_progress, 71);
        assert!(e.known_techs.contains("automated_factories"));
        assert!(!e.can_research(pack(), &pack().techs["reinforced_hull"]));
        assert!(e.can_research(pack(), &pack().techs["fusion_drives"]));
        assert!(
            migrated
                .offers(pack(), &migrated.colonies[&id])
                .contains(&BuildItem::Building("automated_factory".into()))
        );
        assert_eq!(migrated.rng, g.rng);
    }
    let json = legacy.to_string();
    g = GameState::load_from_json(&json).unwrap();
    let mut other = GameState::load_from_json(&json).unwrap();
    let c = &g.colonies[&id];
    assert_eq!(
        (c.population(), c.growth["human"], c.production_stored),
        (8, 421, 32)
    );
    assert_eq!(g.colony_yields(pack(), id).unwrap().max_population, 4);
    assert_eq!(Job::ALL.map(|j| c.jobs(j)), [4, 3, 1]);
    for (n, r) in c.residents.iter().enumerate() {
        assert_eq!(r.id.0, n as u32);
    }
    for cmd in [
        PlayerCommand::AssignResident {
            colony_id: id,
            resident_id: ResidentId(7),
            job: Job::Worker,
        },
        PlayerCommand::EndTurn,
        PlayerCommand::EndTurn,
    ] {
        assert_eq!(run(&mut g, cmd.clone()), run(&mut other, cmd));
        assert_eq!(g.save_to_json().unwrap(), other.save_to_json().unwrap());
    }
    assert!(
        matches!(g.colonies[&id].build_queue.as_slice(),[BuildItem::Reserved(r)] if r.hull=="frigate" && r.price==75)
    );
}

// Authored logistics boundary: one breadbasket supplies five nonfarmers;
// the source, destination, totals, and pending resident use real commands.
fn two_colony_freight() -> (GameState, ColonyId, ColonyId, ResidentId) {
    let (mut g, _, dest, _) = navigation_fixture();
    let source = ColonyId(0);
    let actor = g.player_empire;
    let pid = g.stars[&dest].planets[0];
    let p = g.planets.get_mut(&pid).unwrap();
    p.climate = PlanetClimate::Terran;
    p.size = PlanetSize::Medium;
    p.gravity = Gravity::Normal;
    let target = g.found_colony(pack(), actor, pid).unwrap();
    let c = g.colonies.get_mut(&target).unwrap();
    c.residents[0].job = Job::Worker;
    for _ in 1..5 {
        c.residents.push(
            crate::galaxy::make_resident(
                &mut g.next_resident_id,
                actor,
                Species::Stock("human".into()),
                Job::Worker,
            )
            .unwrap(),
        );
    }
    run(
        &mut g,
        PlayerCommand::SetPopulationJobs {
            colony_id: source,
            farmers: 7,
            workers: 1,
            scientists: 0,
        },
    );
    g.empires.get_mut(&actor).unwrap().freight = 5;
    let mover = g.colonies[&source]
        .residents
        .iter()
        .find(|r| r.job == Job::Worker)
        .unwrap()
        .id;
    (g, source, target, mover)
}

#[test]
fn food_routes_displaced_by_passenger_and_restored_once_after_reload() {
    let (mut g, source, target, resident) = two_colony_freight();
    let owner = g.player_empire;
    let before = g.save_to_json().unwrap();
    let f = g.forecast(pack(), owner).unwrap();
    assert_eq!((f.shipped, f.reserved, f.free, f.upkeep), (5, 0, 0, 2));
    assert_eq!(
        (f.colonies[&source].exports, f.colonies[&target].imports),
        (5, 5)
    );
    let terms = g
        .transfer_terms(pack(), owner, source, resident, target)
        .unwrap();
    assert_eq!((terms.eta, terms.at_risk), (3, false));
    assert_eq!(g.save_to_json().unwrap(), before);
    let transfer = PlayerCommand::Transfer {
        source,
        resident,
        destination: target,
        accept_loss: false,
    };
    let mut preview = g.clone();
    run(&mut preview, transfer.clone());
    assert_eq!(g.forecast(pack(), owner).unwrap(), f);
    run(&mut g, transfer);
    assert_eq!(g, preview);
    let f = g.forecast(pack(), owner).unwrap();
    assert_eq!(
        (f.shipped, f.reserved, f.colonies[&target].food_net),
        (0, 5, -5)
    );
    let next = g.colonies[&source].residents[0].id;
    rejected(
        &mut g,
        owner,
        PlayerCommand::Transfer {
            source,
            resident: next,
            destination: target,
            accept_loss: false,
        },
        CommandError::InsufficientFreight,
    );
    rejected(
        &mut g,
        owner,
        PlayerCommand::ScrapFreight { units: 1 },
        CommandError::InsufficientFreight,
    );
    let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    let mut arrivals = 0;
    for i in 0..4 {
        let events = run(&mut g, PlayerCommand::EndTurn);
        assert_eq!(events, run(&mut loaded, PlayerCommand::EndTurn));
        if i == 0 {
            assert!(events.iter().any(|e|matches!(e,TurnEvent::ColonyReport{colony,report:ColonyReport::Loss(_),..} if *colony==target)));
        }
        arrivals+=events.iter().filter(|e|matches!(e,TurnEvent::ColonyReport{report:ColonyReport::Arrival(id),..} if *id==resident)).count();
        assert_eq!(g.save_to_json().unwrap(), loaded.save_to_json().unwrap());
    }
    assert_eq!(arrivals, 1);
    assert_eq!(g.reserved_freight(owner), 0);
    assert!(
        g.colonies[&target]
            .residents
            .iter()
            .any(|r| r.id == resident)
    );
    assert!(g.forecast(pack(), owner).unwrap().shipped > 0);
}

#[test]
fn local_settlement_blockade_and_accepted_capacity_loss() {
    let (mut g, source, target, resident) = two_colony_freight();
    let owner = g.player_empire;
    let dest = g.colonies[&target].planet_id;
    g.planets.get_mut(&dest).unwrap().size = PlanetSize::Tiny;
    let cmd = PlayerCommand::Transfer {
        source,
        resident,
        destination: target,
        accept_loss: false,
    };
    rejected(&mut g, owner, cmd.clone(), CommandError::ArrivalRisk);
    g.colonies.get_mut(&source).unwrap().blockaded = true;
    rejected(&mut g, owner, cmd.clone(), CommandError::Blockaded);
    g.colonies.get_mut(&source).unwrap().blockaded = false;
    let mut blocked = g.clone();
    g.colonies
        .get_mut(&target)
        .unwrap()
        .growth
        .insert("human".into(), 950);
    run(
        &mut g,
        PlayerCommand::Transfer {
            source,
            resident,
            destination: target,
            accept_loss: true,
        },
    );
    for _ in 0..2 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    assert!(run(&mut g,PlayerCommand::EndTurn).iter().any(|e|matches!(e,TurnEvent::ColonyReport{report:ColonyReport::TransitLoss(r),..} if *r==resident)));
    blocked.planets.get_mut(&dest).unwrap().size = PlanetSize::Medium;
    run(&mut blocked, cmd.clone());
    blocked.colonies.get_mut(&target).unwrap().blockaded = true;
    for _ in 0..2 {
        run(&mut blocked, PlayerCommand::EndTurn);
    }
    assert!(run(&mut blocked,PlayerCommand::EndTurn).iter().any(|e|matches!(e,TurnEvent::ColonyReport{report:ColonyReport::TransitLoss(r),..} if *r==resident)));
    let (mut g, source, _, resident) = two_colony_freight();
    let home = g.colonies[&source].star_id;
    let pid = PlanetId(g.next_planet_id);
    g.next_planet_id += 1;
    let mut orbit = g.planets[&g.colonies[&source].planet_id].clone();
    orbit.id = pid;
    orbit.orbit = 1;
    orbit.colony_id = None;
    g.planets.insert(pid, orbit);
    g.stars.get_mut(&home).unwrap().planets.push(pid);
    let p = g.planets.get_mut(&pid).unwrap();
    p.body = Body::Planet;
    p.size = PlanetSize::Large;
    p.climate = PlanetClimate::Terran;
    p.special = Special::None;
    let local = g.found_colony(pack(), owner, pid).unwrap();
    assert_eq!(
        g.transfer_terms(pack(), owner, source, resident, local)
            .unwrap()
            .eta,
        0
    );
    run(
        &mut g,
        PlayerCommand::Transfer {
            source,
            resident,
            destination: local,
            accept_loss: false,
        },
    );
    assert!(g.settlers.is_empty());
    assert!(
        g.colonies[&local]
            .residents
            .iter()
            .any(|r| r.id == resident)
    );
}

#[test]
fn freight_charge_scrapping_housing_and_protected_resident() {
    let (mut g, source, target, _) = two_colony_freight();
    let owner = g.player_empire;
    let c = g.colonies.get_mut(&target).unwrap();
    c.residents.push(
        crate::galaxy::make_resident(
            &mut g.next_resident_id,
            owner,
            Species::Stock("human".into()),
            Job::Worker,
        )
        .unwrap(),
    );
    g.empires.get_mut(&owner).unwrap().freight = 8;
    let f = g.forecast(pack(), owner).unwrap();
    assert_eq!((f.free, f.upkeep), (2, 3));
    run(&mut g, PlayerCommand::ScrapFreight { units: 4 });
    assert_eq!(g.colony_yields(pack(), target).unwrap().imports, 4);
    let c = g.colonies.get_mut(&target).unwrap();
    c.residents.truncate(1);
    c.residents[0].job = Job::Farmer;
    assert_eq!(g.colony_yields(pack(), target).unwrap().growth["human"], 42);
    let c = g.colonies.get_mut(&target).unwrap();
    c.residents[0].job = Job::Worker;
    c.blockaded = true;
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.colonies[&target].population(), 1);
    assert_eq!(g.colonies[&target].growth["human"], 0);
    let mover = g.colonies[&target].residents[0].id;
    g.colonies.get_mut(&target).unwrap().blockaded = false;
    rejected(
        &mut g,
        owner,
        PlayerCommand::Transfer {
            source: target,
            resident: mover,
            destination: source,
            accept_loss: false,
        },
        CommandError::LastResident,
    );
    let base = g.colony_yields(pack(), source).unwrap().growth["human"];
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: source,
            queue: vec![BuildItem::Project("housing".into())],
        },
    );
    let y = g.colony_yields(pack(), source).unwrap();
    assert!(y.growth["human"] > base);
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.colonies[&source].production_stored, 0);
}

#[test]
fn purchase_bands_and_paid_project_survive_reload_and_resolve_once() {
    let mut g = game();
    let actor = g.player_empire;
    let id = ColonyId(0);
    let farm = BuildItem::Building("hydroponic_farm".into());
    let next = BuildItem::Ship("scout".into());
    g.empires
        .get_mut(&actor)
        .unwrap()
        .known_techs
        .insert("hydroponic_farms".into());
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![farm.clone(), next.clone()],
        },
    );
    assert_eq!(g.buy_quote(pack(), id).unwrap().1, 240);
    g.colonies.get_mut(&id).unwrap().production_stored = 2;
    let before = g.clone();
    let (head, price) = g.buy_quote(pack(), id).unwrap();
    assert_eq!(price, 220);
    assert_eq!(before, g);
    let order = PlayerCommand::Buy {
        colony_id: id,
        head,
        price,
    };
    rejected(
        &mut g,
        actor,
        order.clone(),
        CommandError::Order("Insufficient treasury"),
    );
    g.empires.get_mut(&actor).unwrap().treasury = 300;
    g.colonies.get_mut(&id).unwrap().blockaded = true;
    rejected(&mut g, actor, order.clone(), CommandError::Blockaded);
    g.colonies.get_mut(&id).unwrap().blockaded = false;
    run(&mut g, order.clone());
    assert_eq!(
        (g.empires[&actor].treasury, g.colonies[&id].paid_work),
        (80, 58)
    );
    rejected(
        &mut g,
        actor,
        order,
        CommandError::Order("No remaining work to purchase"),
    );
    rejected(
        &mut g,
        actor,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![next.clone()],
        },
        CommandError::Order("The paid project must stay at the head"),
    );
    let food = g.colony_yields(pack(), id).unwrap().food_produced;
    let mut reload = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    assert_eq!(
        run(&mut g, PlayerCommand::EndTurn),
        run(&mut reload, PlayerCommand::EndTurn)
    );
    assert_eq!(reload, g);
    assert_eq!(
        (
            g.colony_yields(pack(), id).unwrap().food_produced,
            g.colonies[&id].paid_work
        ),
        (food + 2, 0)
    );
    assert!(
        matches!(g.colonies[&id].build_queue.as_slice(),[BuildItem::Reserved(r)] if r.hull=="scout")
    );
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![BuildItem::Project("trade_goods".into())],
        },
    );
    assert!(g.buy_quote(pack(), id).is_err());
}

#[test]
fn tax_sale_command_charges_and_compulsory_ship_selection() {
    let mut g = GameState::new_game(pack(), config("small", 2, 42)).unwrap();
    let owner = g.player_empire;
    let id = ColonyId(0);
    let other = EmpireId(1);
    let other_account = g.empire_summary(pack(), other).unwrap();
    for (rate, tax) in [(0, 0), (10, 0), (20, 1), (30, 1), (40, 2), (50, 3)] {
        run(&mut g, PlayerCommand::SetTax { percent: rate });
        let y = g.colony_yields(pack(), id).unwrap();
        assert_eq!((y.tax, y.production), (tax, 6 - tax));
        assert_eq!(g.empire_summary(pack(), other).unwrap(), other_account);
    }
    run(&mut g, PlayerCommand::SetTax { percent: 0 });
    for _ in 0..5 {
        g.add_ship(FleetId(0), &pack().hulls["frigate"]).unwrap();
    }
    let newest_frigate = *g.fleets[&FleetId(0)].ships.last().unwrap();
    let s = g.empire_summary(pack(), owner).unwrap();
    assert_eq!(
        (s.command_used, s.command_capacity, s.command_cost),
        (8, 6, 20)
    );
    let before = g.clone();
    assert_eq!(
        g.sale_quote(pack(), &g.colonies[&id], "star_base").unwrap(),
        200
    );
    assert_eq!(g, before);
    run(
        &mut g,
        PlayerCommand::Sell {
            colony_id: id,
            building: "star_base".into(),
        },
    );
    let after = g.empire_summary(pack(), owner).unwrap();
    assert_eq!(
        (after.treasury, after.command_capacity, after.command_cost),
        (250, 5, 30)
    );
    assert_eq!(after.net_income, s.net_income + 2 - 10);
    rejected(
        &mut g,
        owner,
        PlayerCommand::Sell {
            colony_id: id,
            building: "marine_barracks".into(),
        },
        CommandError::Order("This colony already sold a structure this turn"),
    );
    g.empires.get_mut(&owner).unwrap().treasury = 0;
    let mut load = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    let events = run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(run(&mut load, PlayerCommand::EndTurn), events);
    assert_eq!(g, load);
    assert!(events.iter().any(|e| matches!(
        e,
        TurnEvent::ColonyReport {
            report: ColonyReport::Disposal {
                refund: 18,
                ship: Some(ship),
                ..
            },
            ..
        }
        if *ship == newest_frigate
    )));
    assert!(!g.ships.contains_key(&newest_frigate));
    assert!(g.ships.contains_key(&ShipId(1)));
    assert!(g.ships.contains_key(&ShipId(0)));
    assert!(g.empires[&owner].treasury >= 0);
}

#[test]
fn policy_respects_tail_and_manual_takeover() {
    let mut g = game();
    let id = ColonyId(0);
    let owner = g.player_empire;
    g.empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("research_laboratory".into());
    let lab = BuildItem::Building("research_lab".into());
    let fleet = BuildItem::Project("freighter_fleet".into());
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![lab, fleet.clone()],
        },
    );
    run(
        &mut g,
        PlayerCommand::Policy {
            colony_id: id,
            auto_build: true,
            repeat: false,
        },
    );
    g.colonies.get_mut(&id).unwrap().production_stored = 110;
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.colonies[&id].build_queue, std::slice::from_ref(&fleet));
    let mut reload = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    assert_eq!(
        run(&mut g, PlayerCommand::EndTurn),
        run(&mut reload, PlayerCommand::EndTurn)
    );
    assert_eq!(reload, g);
    assert_eq!(g.empires[&owner].freight, 5);
    assert_eq!(
        g.colonies[&id].build_queue,
        [BuildItem::Project("trade_goods".into())]
    );
    run(
        &mut g,
        PlayerCommand::Policy {
            colony_id: id,
            auto_build: false,
            repeat: false,
        },
    );
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![fleet],
        },
    );
    for _ in 0..20 {
        run(&mut g, PlayerCommand::EndTurn);
    }
    assert!(g.colonies[&id].build_queue.is_empty());
    assert_eq!(g.empires[&owner].freight, 10);
}

#[test]
fn indexed_products_have_the_reference_price_consumer_and_completion() {
    let c = pack();
    let baseline = game();
    let owner = baseline.player_empire;
    let home = ColonyId(0);
    let mut checked = BTreeSet::new();
    for line in include_str!("../tests/reference/products.txt")
        .lines()
        .skip(1)
    {
        let v: Vec<_> = line.split_whitespace().collect();
        let key = v[5];
        let b = &c.buildings[key];
        assert!(checked.insert(b.original_product.unwrap()));
        assert_eq!(
            (b.original_product.unwrap(), b.cost, b.maintenance),
            (
                v[0].parse().unwrap(),
                v[2].parse().unwrap(),
                v[3].parse().unwrap()
            )
        );
        assert_eq!(
            b.requires_tech
                .as_ref()
                .map_or(0, |k| c.techs[k].application.unwrap()),
            v[1].parse::<u16>().unwrap()
        );
        let mut g = baseline.clone();
        let col = &g.colonies[&home];
        let pid = col.planet_id;
        let star = col.star_id;
        let p = g.planets.get_mut(&pid).unwrap();
        p.climate = if b.kind == BuildingKind::Terraform {
            PlanetClimate::Desert
        } else {
            PlanetClimate::Terran
        };
        let item = match b.kind {
            BuildingKind::Sentinel | BuildingKind::EmpireGrant => {
                let col = &g.colonies[&home];
                assert!(!g.offers(c, col).contains(&BuildItem::Building(key.into())));
                if b.kind == BuildingKind::EmpireGrant {
                    assert_eq!(v[4], "income_grant");
                    let income = g.empire_summary(c, owner).unwrap().net_income;
                    g.empires
                        .get_mut(&owner)
                        .unwrap()
                        .known_techs
                        .insert(b.requires_tech.clone().unwrap());
                    assert_eq!(g.empire_summary(c, owner).unwrap().net_income, income + 4);
                } else {
                    assert_eq!(v[4], "sentinel");
                }
                continue;
            }
            BuildingKind::ColonyBase | BuildingKind::Artificial => {
                let mut target = g.planets[&pid].clone();
                let site = PlanetId(g.next_planet_id);
                g.next_planet_id += 1;
                target.id = site;
                target.colony_id = None;
                target.body = if b.kind == BuildingKind::Artificial {
                    Body::GasGiant
                } else {
                    Body::Planet
                };
                target.orbit = 4;
                g.planets.insert(site, target);
                g.stars.get_mut(&star).unwrap().planets.push(site);
                if b.kind == BuildingKind::ColonyBase {
                    BuildItem::Building(key.into())
                } else {
                    BuildItem::Site(key.into(), site)
                }
            }
            _ => BuildItem::Building(key.into()),
        };
        g.colonies.get_mut(&home).unwrap().buildings.remove(key);
        if let Some(t) = &b.requires_tech {
            g.empires
                .get_mut(&owner)
                .unwrap()
                .known_techs
                .insert(t.clone());
        }
        assert!(g.offers(c, &g.colonies[&home]).contains(&item), "{key}");
        let cost = g.project_cost(c, &g.colonies[&home], &item).unwrap();
        g.colonies.get_mut(&home).unwrap().production_stored = cost;
        run(
            &mut g,
            PlayerCommand::SetBuildQueue {
                colony_id: home,
                queue: vec![item.clone()],
            },
        );
        run(&mut g, PlayerCommand::EndTurn);
        let world = &g.planets[&pid];
        match v[4] {
            "installation" => assert!(g.colonies[&home].buildings.contains(key)),
            "soil" => assert!(world.soil_enriched),
            "gaia" => assert_eq!(world.climate, PlanetClimate::Gaia),
            "terraform" => {
                assert_eq!(world.climate, PlanetClimate::Arid);
                assert_eq!(
                    g.project_cost(c, &g.colonies[&home], &item).unwrap(),
                    cost + 250
                );
            }
            "settlement" => {
                assert_eq!(g.colonies[&home].completed_bases, 1);
                let site = *g.stars[&star].planets.last().unwrap();
                assert!(g.planets[&site].colony_id.is_none());
                run(
                    &mut g,
                    PlayerCommand::DeployColonyBase {
                        colony: home,
                        planet: site,
                    },
                );
                assert!(g.planets[&site].colony_id.is_some());
                assert_eq!(g.colonies[&home].completed_bases, 0);
            }
            "create_orbit" => {
                let BuildItem::Site(_, site) = item else {
                    unreachable!()
                };
                assert_eq!(g.planets[&site].body, Body::Planet);
                assert_eq!(g.planets[&site].colony_id.is_some(), v[4] == "settlement");
            }
            other => panic!("{other}"),
        }
        g.forecast(c, owner).unwrap();
    }
    assert_eq!(checked.len(), 49);
}

#[test]
fn field_choices_and_foundations_persist_for_each_creativity_trait() {
    let c = pack();
    for (race, offered, granted) in [("human", 2, 1), ("psilon", 2, 2), ("klackon", 1, 1)] {
        let mut settings = config("small", 1, 17);
        settings.player_race_id = race.into();
        let mut g = GameState::new_game(c, settings).unwrap();
        let owner = g.player_empire;
        for field in c.fields.values().filter(|f| f.starting) {
            assert!(
                field
                    .members
                    .iter()
                    .all(|key| g.empires[&owner].known_techs.contains(key))
            );
        }
        let choices = |g: &GameState| {
            c.fields["astro_biology"]
                .members
                .iter()
                .filter(|id| g.empires[&owner].can_research(c, &c.techs[*id]))
                .cloned()
                .collect::<Vec<_>>()
        };
        let available = choices(&g);
        assert_eq!(available.len(), offered);
        assert_eq!(
            available,
            choices(&GameState::load_from_json(&g.save_to_json().unwrap()).unwrap())
        );
        run(
            &mut g,
            PlayerCommand::SelectResearch {
                tech_id: available[0].clone(),
            },
        );
        while g.empires[&owner].active_research.is_some() {
            run(&mut g, PlayerCommand::EndTurn);
        }
        assert_eq!(
            c.fields["astro_biology"]
                .members
                .iter()
                .filter(|id| g.empires[&owner].known_techs.contains(*id))
                .count(),
            granted
        );
        assert!(choices(&g).is_empty());
        assert!(
            c.fields["advanced_biology"]
                .members
                .iter()
                .any(|id| g.empires[&owner].can_research(c, &c.techs[id]))
        );
    }
}

#[test]
fn huge_accounts_and_passengers_are_isolated_by_owner() {
    let c = pack();
    let mut g = GameState::new_game(c, config("huge", 16, 1551)).unwrap();
    let owner = g.player_empire;
    let sites: Vec<_> = g
        .planets
        .values()
        .filter(|p| p.body == Body::Planet && p.colony_id.is_none())
        .step_by(7)
        .take(20)
        .map(|p| p.id)
        .collect();
    for id in sites {
        let p = g.planets.get_mut(&id).unwrap();
        p.climate = PlanetClimate::Terran;
        p.size = PlanetSize::Large;
        p.special = Special::None;
        let col = g.found_colony(c, owner, id).unwrap();
        g.colonies.get_mut(&col).unwrap().residents[0].job = Job::Worker;
    }
    let source = *g.colonies.keys().next_back().unwrap();
    let person = crate::galaxy::make_resident(
        &mut g.next_resident_id,
        owner,
        Species::Stock("human".into()),
        Job::Scientist,
    )
    .unwrap();
    let resident = person.id;
    g.colonies.get_mut(&source).unwrap().residents.push(person);
    g.empires.get_mut(&owner).unwrap().freight = 8;
    let other_accounts = |g: &GameState| {
        g.empires
            .keys()
            .filter(|&&id| id != owner)
            .map(|&id| {
                (
                    g.empire_summary(c, id).unwrap(),
                    g.forecast(c, id).unwrap(),
                    g.colonies
                        .values()
                        .filter(|w| w.owner == id)
                        .cloned()
                        .collect::<Vec<_>>(),
                )
            })
            .collect::<Vec<_>>()
    };
    let before = other_accounts(&g);
    assert_eq!(before.len(), 15);
    run(
        &mut g,
        PlayerCommand::Transfer {
            source,
            resident,
            destination: ColonyId(0),
            accept_loss: false,
        },
    );
    assert_eq!(before, other_accounts(&g));
    let f = g.forecast(c, owner).unwrap();
    assert_eq!((f.colonies.len(), f.reserved), (21, 5));
    let e = g.empire_summary(c, owner).unwrap();
    assert_eq!(
        e.net_income,
        f.colonies
            .values()
            .map(|y| y.gross_income - y.maintenance)
            .sum::<i32>()
            + e.food_sale
            - e.command_cost
            - f.upkeep
    );
    let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    assert_eq!(
        run(&mut g, PlayerCommand::EndTurn),
        run(&mut loaded, PlayerCommand::EndTurn)
    );
    assert_eq!(g, loaded);
}

#[test]
fn prewarp_foundations_open_the_yard_and_survive_reload() {
    let c = pack();
    let mut g = GameState::new_campaign(
        c,
        config("small", 2, 1),
        Civilization::PreWarp,
        ShipRules::Tactical,
    )
    .unwrap();
    assert_eq!(c.fields.len(), 83);
    assert_eq!(
        c.techs
            .values()
            .filter_map(|t| t.application)
            .collect::<BTreeSet<_>>(),
        (0..212).collect()
    );
    let player = g.player_empire;
    assert!(g.fleets.is_empty());
    let id = ColonyId(0);
    let scout = BuildItem::Ship("scout".into());
    assert!(
        g.offers(c, &g.colonies[&id])
            .iter()
            .all(|i| !matches!(i, BuildItem::Design(_)))
    );
    let scientists: Vec<_> = g.colonies[&id]
        .residents
        .iter()
        .filter(|r| r.job == Job::Worker)
        .map(|r| r.id)
        .collect();
    for resident_id in scientists {
        run(
            &mut g,
            PlayerCommand::AssignResident {
                colony_id: id,
                resident_id,
                job: Job::Scientist,
            },
        );
    }
    let rival = g.empires[&EmpireId(1)].known_techs.clone();
    for (chosen, count) in [
        ("standard_fuel_cells", 4),
        ("nuclear_drive", 3),
        ("laser_cannon", 3),
    ] {
        run(
            &mut g,
            PlayerCommand::SelectResearch {
                tech_id: chosen.into(),
            },
        );
        while g.empires[&player].active_research.is_some() {
            let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
            let ev = run(&mut g, PlayerCommand::EndTurn);
            assert_eq!(run(&mut loaded, PlayerCommand::EndTurn), ev);
            assert_eq!(g, loaded);
            if g.empires[&player].active_research.is_none() {
                assert_eq!(ev.iter().filter(|e|matches!(e,TurnEvent::TechResearched{empire,..} if *empire == player)).count(),count);
            }
            assert!(g.turn < 100);
        }
    }
    assert!(g.empires[&EmpireId(1)].known_techs.is_superset(&rival));
    assert!(g.empires[&EmpireId(1)].known_techs.len() > rival.len());
    assert!(
        g.offers(c, &g.colonies[&id])
            .iter()
            .any(|i| matches!(i,BuildItem::Design(o) if o.id==DesignId(0)))
    );
    assert!(
        !g.offers(c, &g.colonies[&id])
            .contains(&BuildItem::Ship("colony_ship".into()))
    );
    let workers: Vec<_> = g.colonies[&id]
        .residents
        .iter()
        .filter(|r| r.job == Job::Scientist)
        .map(|r| r.id)
        .collect();
    for resident_id in workers {
        run(
            &mut g,
            PlayerCommand::AssignResident {
                colony_id: id,
                resident_id,
                job: Job::Worker,
            },
        );
    }
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![scout],
        },
    );
    let fleet = loop {
        let events = run(&mut g, PlayerCommand::EndTurn);
        if let Some(fleet) = events.iter().find_map(|e| match e {
            TurnEvent::ShipBuilt { fleet_id, .. } => Some(*fleet_id),
            _ => None,
        }) {
            break fleet;
        }
        assert!(g.turn < 200);
    };
    let home = g.colonies[&id].star_id;
    let destination = g
        .stars
        .keys()
        .copied()
        .find(|s| *s != home && g.is_star_in_fuel_range(c, player, fleet, *s))
        .unwrap();
    run(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: fleet,
            destination,
        },
    );
}

#[test]
fn survey_claim_grants_an_application_only_once() {
    let c = pack();
    let seed = 70;
    let mut g = GameState::found_empire(
        c,
        config("small", 1, seed),
        Civilization::Average,
        ShipRules::Tactical,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let owner = g.player_empire;
    let fleet = FleetId(0);
    let target = g.stars.keys().copied().find(|id| {
        !g.empires[&owner].explored_stars.contains(id)
            && g.stars[id]
                .planets
                .iter()
                .any(|p| g.planets[p].special == Special::Artifacts)
            && g.is_star_in_fuel_range(c, owner, fleet, *id)
    });
    let destination = target.unwrap();
    let home = g.colonies[&ColonyId(0)].star_id;
    let fly = |g: &mut GameState, destination| {
        run(
            g,
            PlayerCommand::MoveFleet {
                fleet_id: fleet,
                destination,
            },
        );
        let mut result = Vec::new();
        while matches!(g.fleets[&fleet].location, FleetLocation::InTransit { .. }) {
            let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
            let events = run(g, PlayerCommand::EndTurn);
            assert_eq!(events, run(&mut loaded, PlayerCommand::EndTurn));
            assert_eq!(*g, loaded);
            result.extend(events);
        }
        result
    };
    let before = g.empires[&owner].known_techs.clone();
    let events = fly(&mut g, destination);
    let grants = events
        .iter()
        .find_map(|e| match e {
            TurnEvent::ArtifactDiscovery { grants, .. } => Some(grants),
            _ => None,
        })
        .unwrap();
    assert!((1..=2).contains(&grants.len()));
    assert!(
        grants
            .iter()
            .all(|id| !before.contains(id) && g.empires[&owner].known_techs.contains(id))
    );
    let building = grants
        .iter()
        .flat_map(|key| &c.techs[key].effects.unlocks)
        .find(|key| {
            g.check_product(
                c,
                &g.colonies[&ColonyId(0)],
                &BuildItem::Building((*key).clone()),
            )
            .is_ok()
        })
        .unwrap();
    assert_eq!(grants, &["biospheres"]);
    let project = BuildItem::Building(building.clone());
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: ColonyId(0),
            queue: vec![project.clone()],
        },
    );
    eprintln!(
        "Seed {seed}, turn {}, fleet 0 at {}, acquired {grants:?}, queued {project:?}",
        g.turn, g.stars[&destination].name
    );
    fly(&mut g, home);
    assert!(
        !fly(&mut g, destination)
            .iter()
            .any(|e| matches!(e, TurnEvent::ArtifactDiscovery { .. }))
    );
}

#[test]
fn six_civilization_openings_and_advanced_huge_continue_after_reload() {
    let c = pack();
    for (size, count) in [("small", 4), ("huge", 14)] {
        for level in [
            Civilization::PreWarp,
            Civilization::Average,
            Civilization::Advanced,
        ] {
            for rules in [ShipRules::Tactical, ShipRules::Strategic] {
                let mut g =
                    GameState::new_campaign(c, config(size, count, 7), level, rules).unwrap();
                for (&owner, e) in &g.empires {
                    assert_eq!(e.ship_rules, rules);
                    let n = g.colonies.values().filter(|col| col.owner == owner).count();
                    let ships = g.ships.values().filter(|s| s.owner == owner).count();
                    let account = g.empire_summary(c, owner).unwrap();
                    assert!(account.research_per_turn >= 0);
                    if level == Civilization::Advanced {
                        assert!(
                            n >= 2 && e.freight >= 10 && ships > 0,
                            "{size} {rules:?} {owner:?}: {n} colonies, {ships} ships"
                        );
                        assert!(e.research_fields.as_ref().unwrap().len() >= 26);
                    } else {
                        assert_eq!(n, 1);
                        assert_eq!(ships, if level == Civilization::Average { 3 } else { 0 });
                    }
                    if level != Civilization::PreWarp {
                        assert_eq!(
                            e.known_techs.contains("extended_fuel_tanks"),
                            rules == ShipRules::Tactical
                        );
                    }
                }
                if level == Civilization::Advanced && size == "small" {
                    let e = &g.empires[&g.player_empire];
                    eprintln!(
                        "{rules:?}: {} yards, {} ships, {} BC, {} freight, {} RP/turn",
                        g.colonies.values().filter(|col| col.owner == e.id).count(),
                        g.ships.values().filter(|s| s.owner == e.id).count(),
                        e.treasury,
                        e.freight,
                        g.empire_summary(c, e.id).unwrap().research_per_turn
                    );
                }
                let key = c
                    .techs
                    .values()
                    .find(|t| g.empires[&g.player_empire].can_research(c, t))
                    .unwrap()
                    .id
                    .clone();
                run(&mut g, PlayerCommand::SelectResearch { tech_id: key });
                let mut copy = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
                assert_eq!(
                    run(&mut copy, PlayerCommand::EndTurn),
                    run(&mut g, PlayerCommand::EndTurn)
                );
                assert_eq!(copy, g);
            }
        }
    }
}

#[test]
fn an_outside_application_changes_only_its_receivers_project() {
    let c = pack();
    let mut g = game();
    let owner = g.player_empire;
    for (race, active, grant, after) in [
        (
            "human",
            "deuterium_fuel_cells",
            "tritanium_armor",
            Some("deuterium_fuel_cells"),
        ),
        (
            "human",
            "deuterium_fuel_cells",
            "deuterium_fuel_cells",
            None,
        ),
        (
            "psilon",
            "deuterium_fuel_cells",
            "deuterium_fuel_cells",
            Some("tritanium_armor"),
        ),
    ] {
        let e = g.empires.get_mut(&owner).unwrap();
        e.race_id = race.into();
        e.known_techs.remove("tritanium_armor");
        e.known_techs.remove("deuterium_fuel_cells");
        e.research_progress = 63;
        run(
            &mut g,
            PlayerCommand::SelectResearch {
                tech_id: active.into(),
            },
        );
        g.empires
            .get_mut(&owner)
            .unwrap()
            .grant_outside(c, &c.techs[grant]);
        assert_eq!(g.empires[&owner].active_research.as_deref(), after);
        assert_eq!(
            g.empires[&owner].research_progress,
            if after.is_some() { 63 } else { 0 }
        );
    }
}

#[test]
fn advanced_campaign_earns_hyper_level_and_mutation() {
    let c = pack();
    let mut setup = config("small", 2, 1);
    setup.player_race_id = "psilon".into();
    let mut g = GameState::new_campaign_with_options(
        c,
        setup,
        Civilization::Advanced,
        ShipRules::Tactical,
        Difficulty::Average,
        CampaignOptions {
            random_events: false,
            antaran_attacks: false,
        },
    )
    .unwrap();
    let owner = g.player_empire;
    let mut previous_fit = None;
    for key in ["evolutionary_mutation", "hyper_biology"] {
        if key == "hyper_biology" {
            let e = &g.empires[&owner];
            let mut fit = Blueprint::empty("frigate", "Survey reserve");
            fit.shield = Some("none".into());
            fit.computer = Some("none".into());
            let weapon = c
                .equipment
                .weapons
                .iter()
                .find(|w| w.id == "bio_terminator")
                .unwrap();
            fit.banks.push(WeaponBank::standard(weapon, 1));
            let old = e.fit_quote(c, &fit).unwrap();
            run(
                &mut g,
                PlayerCommand::PublishDesign {
                    colony: ColonyId(0),
                    previous: None,
                    fit: fit.clone(),
                    quoted: Box::new(old.clone()),
                },
            );
            let id = *g.empires[&owner].library.keys().next_back().unwrap();
            let offer = g.empires[&owner].design_offer(c, id).unwrap();
            run(
                &mut g,
                PlayerCommand::SetBuildQueue {
                    colony_id: ColonyId(0),
                    queue: vec![BuildItem::Design(offer)],
                },
            );
            let BuildItem::Reserved(r) = &g.colonies[&ColonyId(0)].build_queue[0] else {
                panic!("missing reservation")
            };
            let ship = r.ship;
            while !g.ships.contains_key(&ship) {
                run(&mut g, PlayerCommand::EndTurn);
                assert!(g.turn < 5999);
            }
            g = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
            previous_fit = Some((id, ship, old));
        }
        let mut fields = vec![c.research_field(key).unwrap()];
        while let Some(prev) = fields.last().unwrap().previous.as_ref() {
            fields.push(&c.fields[prev]);
        }
        for f in fields.into_iter().rev() {
            if g.empires[&owner]
                .research_fields
                .as_ref()
                .unwrap()
                .contains(&f.id)
            {
                continue;
            }
            let tech = f
                .members
                .iter()
                .find(|k| g.empires[&owner].can_research(c, &c.techs[*k]))
                .unwrap();
            run(
                &mut g,
                PlayerCommand::SelectResearch {
                    tech_id: tech.clone(),
                },
            );
            while g.empires[&owner].active_research.is_some() {
                run(&mut g, PlayerCommand::EndTurn);
                assert!(g.turn < 6000);
            }
        }
        if key == "evolutionary_mutation" {
            let before = g.empire_summary(c, owner).unwrap();
            let sister = g.empires[&EmpireId(1)].clone();
            let choice = TraitChoice::Rating { group: 1, level: 2 };
            let mut draft = EvolutionDraft::begin(&g.empires[&owner], c).unwrap();
            assert_eq!(draft.picks, 4);
            draft.edit(c, choice).unwrap();
            assert_eq!(draft.picks, 0);
            run(
                &mut g,
                PlayerCommand::Evolve {
                    choices: vec![choice],
                },
            );
            let after = g.empire_summary(c, owner).unwrap();
            assert!(after.food_net > before.food_net);
            assert_eq!(g.empires[&EmpireId(1)], sister);
            eprintln!(
                "Mutation at turn {}, food {} → {}",
                g.turn, before.food_net, after.food_net
            );
        }
    }
    let (id, ship, old) = previous_fit.unwrap();
    let updated = g.empires[&owner]
        .fit_quote(c, &g.empires[&owner].library[&id].current.fit)
        .unwrap();
    // An 8 PP, 7-space bank moves from stage one (6 PP, 6 space)
    // to stage two (4 PP, 5 space). Other components in this fit are fixed.
    assert_eq!((old.price - updated.price, old.used - updated.used), (2, 1));
    assert_eq!(g.ships[&ship].fitted.as_ref().unwrap().quote, old);
    eprintln!(
        "Hyper Biology turn {}: published quote {}→{} PP, {}→{} free; ship #{} retained {} PP.",
        g.turn,
        old.price,
        updated.price,
        old.free_space(),
        updated.free_space(),
        ship.0,
        old.price
    );
    assert_eq!(g.empires[&owner].hyper_levels["hyper_biology"], 1);
    assert_eq!(
        g.empires[&owner].research_cost(c, &c.techs["hyper_biology"]),
        25000
    );
    run(
        &mut g,
        PlayerCommand::SelectResearch {
            tech_id: "hyper_biology".into(),
        },
    );
    let mut copy = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    assert_eq!(
        run(&mut copy, PlayerCommand::EndTurn),
        run(&mut g, PlayerCommand::EndTurn)
    );
    assert_eq!(copy, g);
    eprintln!(
        "Hyper Biology I complete, next project selected, turn {}",
        g.turn
    );
}

#[test]
fn advanced_metallurgy_choices_and_a_six_parsec_order() {
    let c = pack();
    for (race, n) in [("human", 1), ("psilon", 2), ("klackon", 1)] {
        let mut setup = config("small", 1, 42);
        setup.player_race_id = race.into();
        let mut g = GameState::new_game(c, setup).unwrap();
        let owner = g.player_empire;
        let home = g.colonies[&ColonyId(0)].star_id;
        let ordinary = BuildItem::Ship("frigate".into());
        run(
            &mut g,
            PlayerCommand::SetBuildQueue {
                colony_id: ColonyId(0),
                queue: vec![ordinary],
            },
        );
        let fleet = loop {
            let events = run(&mut g, PlayerCommand::EndTurn);
            if let Some(id) = events.iter().find_map(|e| match e {
                TurnEvent::ShipBuilt { fleet_id, .. } => Some(*fleet_id),
                _ => None,
            }) {
                break id;
            }
            assert!(g.turn < 130);
        };
        let destination = g
            .stars
            .values()
            .find(|s| {
                let pc = distance(s.position, g.stars[&home].position) / PARSECS_TO_WORLD;
                pc > 5.0 && pc <= 6.0
            })
            .unwrap()
            .id;
        assert!(!g.is_star_in_fuel_range(c, owner, fleet, destination));
        let choices = |g: &GameState| {
            c.fields["advanced_metallurgy"]
                .members
                .iter()
                .filter(|k| g.empires[&owner].can_research(c, &c.techs[*k]))
                .cloned()
                .collect::<Vec<_>>()
        };
        let offers = choices(&g);
        assert_eq!(
            offers,
            choices(&GameState::load_from_json(&g.save_to_json().unwrap()).unwrap())
        );
        assert_eq!(offers.len(), if race == "klackon" { 1 } else { 2 });
        let key = offers[0].clone();
        run(
            &mut g,
            PlayerCommand::SelectResearch {
                tech_id: key.clone(),
            },
        );
        while g.empires[&owner].active_research.is_some() {
            run(&mut g, PlayerCommand::EndTurn);
            assert!(g.turn < 350);
        }
        assert_eq!(
            c.fields["advanced_metallurgy"]
                .members
                .iter()
                .filter(|k| g.empires[&owner].known_techs.contains(*k))
                .count(),
            n
        );
        assert!(choices(&g).is_empty());
        let deuterium = g.empires[&owner]
            .known_techs
            .contains("deuterium_fuel_cells");
        assert_eq!(
            g.is_star_in_fuel_range(c, owner, fleet, destination),
            deuterium
        );
        if deuterium {
            run(
                &mut g,
                PlayerCommand::MoveFleet {
                    fleet_id: fleet,
                    destination,
                },
            );
            let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
            assert_eq!(
                run(&mut loaded, PlayerCommand::EndTurn),
                run(&mut g, PlayerCommand::EndTurn)
            );
            assert_eq!(loaded, g);
        }
        eprintln!(
            "{race}: {key} from {offers:?}, turn {}, granted {n}, order to {} legal {deuterium}",
            g.turn, g.stars[&destination].name
        );
    }
}

#[test]
fn legacy_sites_spend_only_explored_artifacts_without_advancing_rng() {
    let c = pack();
    let mut config = config("huge", 14, 70);
    config.player_race_id = "alkari".into();
    let mut g = GameState::new_game(c, config).unwrap();
    let targets: Vec<_> = g
        .stars
        .values()
        .filter(|s| {
            !s.planets.is_empty()
                && g.empires
                    .values()
                    .all(|e| !e.explored_stars.contains(&s.id))
        })
        .take(2)
        .map(|s| s.id)
        .collect();
    assert_eq!(targets.len(), 2);
    for star in &targets {
        let id = g.stars[star].planets[0];
        g.planets.get_mut(&id).unwrap().special = Special::Artifacts;
    }
    g.empires
        .get_mut(&EmpireId(1))
        .unwrap()
        .explored_stars
        .insert(targets[0]);
    let mut json: serde_json::Value = serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
    json["save_version"] = 2.into();
    json["state"]
        .as_object_mut()
        .unwrap()
        .remove("claimed_artifacts");
    let migrated = GameState::load_from_json(&json.to_string()).unwrap();
    assert_eq!(g.rng, migrated.rng);
    assert_eq!(g.empires, migrated.empires);
    assert!(migrated.claimed_artifacts.contains(&targets[0]));
    assert!(!migrated.claimed_artifacts.contains(&targets[1]));
    assert!(g.claimed_artifacts.is_subset(&migrated.claimed_artifacts));
}

#[test]
fn yard_reservations_freeze_each_revision_independently() {
    let (mut g, first, second, _) = two_colony_freight();
    let owner = g.player_empire;
    let e = &g.empires[&owner];
    let design = e.stock_design("frigate").unwrap().current.clone();
    let offer = e.design_offer(pack(), design.id).unwrap();
    let set = |colony_id, item| PlayerCommand::SetBuildQueue {
        colony_id,
        queue: vec![item],
    };
    for id in [first, second] {
        run(&mut g, set(id, BuildItem::Design(offer.clone())));
    }
    let a = g.colonies[&first].build_queue[0].clone();
    let b = g.colonies[&second].build_queue[0].clone();
    assert_ne!(a, b);
    rejected(
        &mut g,
        owner,
        set(first, b.clone()),
        CommandError::InvalidReservation,
    );
    rejected(
        &mut g,
        owner,
        PlayerCommand::SetBuildQueue {
            colony_id: first,
            queue: vec![a.clone(), a.clone()],
        },
        CommandError::InvalidReservation,
    );
    let mut fit = design.fit;
    fit.name = "Second generation".into();
    let quote = g.empires[&owner].fit_quote(pack(), &fit).unwrap();
    run(
        &mut g,
        PlayerCommand::PublishDesign {
            colony: first,
            previous: Some((design.id, design.revision)),
            fit,
            quoted: Box::new(quote),
        },
    );
    rejected(
        &mut g,
        owner,
        set(first, BuildItem::Design(offer)),
        CommandError::StaleDesign,
    );
    run(
        &mut g,
        PlayerCommand::RetireDesign {
            colony: first,
            id: design.id,
            revision: 2,
        },
    );
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: first,
            queue: vec![],
        },
    );
    assert_eq!(g.colonies[&second].build_queue, vec![b]);
    assert_eq!(
        GameState::load_from_json(&g.save_to_json().unwrap()).unwrap(),
        g
    );
}

#[test]
fn v2_paid_or_partly_funded_ship_keeps_its_contract() {
    let g = game();
    let id = ColonyId(0);
    let old = g.ships.len();
    for paid in [0, 38] {
        let mut file: serde_json::Value = serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
        file["save_version"] = 2.into();
        let c = &mut file["state"]["colonies"]["0"];
        c["build_queue"] = serde_json::json!([{"Ship":"scout"}]);
        c["production_stored"] = 2.into();
        c["paid_work"] = paid.into();
        let mut loaded = GameState::load_from_json(&file.to_string()).unwrap();
        let col = &loaded.colonies[&id];
        let BuildItem::Reserved(r) = &col.build_queue[0] else {
            panic!("missing migrated reservation")
        };
        assert_eq!(r.price, 40);
        assert_eq!((col.paid_work, col.production_stored), (paid, 2));
        run(&mut loaded, PlayerCommand::EndTurn);
        assert_eq!(loaded.ships.len(), old + usize::from(paid > 0));
    }
}

#[test]
fn drive_grant_changes_yard_and_fleet_course_but_preserves_installed_tactical_drive() {
    let mut g = game();
    let e = g.player_empire;
    let ship = g.ships.values().find(|s| s.hull_id == "scout").unwrap().id;
    let installed = g.ships[&ship].clone();
    let col = ColonyId(0);
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: col,
            queue: vec![BuildItem::Ship("scout".into())],
        },
    );
    let before = g.colonies[&col].build_queue[0].clone();
    g.empires
        .get_mut(&e)
        .unwrap()
        .known_techs
        .insert("fusion_drives".into());
    g.refresh_equipment(pack(), e).unwrap();
    assert_eq!(g.ships[&ship], installed);
    assert_eq!(g.ship_movement(pack(), ship).unwrap(), (3., 6.));
    let (BuildItem::Reserved(after), BuildItem::Reserved(before)) =
        (&g.colonies[&col].build_queue[0], before)
    else {
        panic!("missing hull")
    };
    assert_eq!(after.price, before.price);
    let fit = &after.fitted.as_ref().unwrap().quote;
    assert_eq!(fit.drive, "fusion_drives");
    assert_eq!(
        fit.combat_speed,
        before.fitted.unwrap().quote.combat_speed + 2
    );
}

#[test]
fn strategic_standard_regeneration_preserves_the_operational_ship() {
    let mut g = GameState::new_campaign(
        pack(),
        config("small", 1, 1),
        Civilization::Average,
        ShipRules::Strategic,
    )
    .unwrap();
    let owner = g.player_empire;
    let entry = g.empires[&owner]
        .stock_design("frigate")
        .unwrap()
        .current
        .clone();
    let old = g.ships.clone();
    g.empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("phasor".into());
    g.refresh_equipment(pack(), owner).unwrap();
    let upgraded = &g.empires[&owner].library[&entry.id].current;
    assert!(upgraded.revision > entry.revision);
    assert!(upgraded.fit.banks.iter().any(|w| w.weapon == "phasor"));
    assert_eq!(g.ships, old);
    let offer = g.empires[&owner].design_offer(pack(), entry.id).unwrap();
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: ColonyId(0),
            queue: vec![BuildItem::Design(offer)],
        },
    );
    let BuildItem::Reserved(order) = &g.colonies[&ColonyId(0)].build_queue[0] else {
        panic!("unreserved standard")
    };
    let id = order.ship;
    for _ in 0..80 {
        if g.ships.contains_key(&id) {
            break;
        }
        run(&mut g, PlayerCommand::EndTurn);
    }
    assert!(
        g.ships[&id]
            .fitted
            .as_ref()
            .unwrap()
            .fit
            .banks
            .iter()
            .any(|w| w.weapon == "phasor")
    );
}

#[test]
fn courier_manual_refit_replays_the_paid_padus_order() {
    let mut g = game();
    let owner = g.player_empire;
    let yard = ColonyId(0);
    let e = g.empires.get_mut(&owner).unwrap();
    for key in ["battle_pods", "ecm_jammer", "electronic_computer"] {
        e.known_techs.insert(key.into());
    }
    e.research_fields
        .as_mut()
        .unwrap()
        .extend(["fusion_physics".into(), "optronics".into()]);
    let mut fit = Blueprint::empty("frigate", "Courier");
    fit.shield = Some("none".into());
    fit.computer = Some("electronic_computer".into());
    fit.banks.push(WeaponBank::standard(
        pack()
            .equipment
            .weapons
            .iter()
            .find(|w| w.id == "laser_cannon")
            .unwrap(),
        2,
    ));
    let mut old = e.fit_quote(pack(), &fit).unwrap();
    // The earlier physical purchase predates miniaturization.
    old.price = 35;
    let id = *g.ships.keys().next().unwrap();
    let s = g.ships.get_mut(&id).unwrap();
    s.name = "Courier".into();
    s.hull_id = "frigate".into();
    s.crew_experience = 94;
    s.recorded_price = 35;
    s.fitted = Some(FittedShip {
        origin: None,
        fit: fit.clone(),
        quote: old,
        original_price: 35,
    });
    let untouched = g.ships.values().find(|s| s.id != id).unwrap().clone();
    fit.specials = vec!["battle_pods".into(), "ecm_jammer".into()];
    let quote = g.empires[&owner].fit_quote(pack(), &fit).unwrap();
    assert_eq!((quote.price, quote.free_space()), (55, 11));
    run(
        &mut g,
        PlayerCommand::PublishDesign {
            colony: yard,
            previous: None,
            fit,
            quoted: Box::new(quote),
        },
    );
    let design = *g.empires[&owner].library.keys().next_back().unwrap();
    let trade = BuildItem::Project("trade_goods".into());
    run(
        &mut g,
        PlayerCommand::SetBuildQueue {
            colony_id: yard,
            queue: vec![trade.clone(), trade.clone()],
        },
    );
    let before = g.clone();
    let q = g.refit_offer(pack(), owner, yard, id, design).unwrap();
    assert_eq!((q.price, q.displaced.clone()), (40, Some(trade.clone())));
    assert_eq!(g, before);
    run(&mut g, PlayerCommand::BeginRefit { quote: Box::new(q) });
    assert!(g.fleet_of(id).is_none());
    rejected(
        &mut g,
        owner,
        PlayerCommand::SetBuildQueue {
            colony_id: yard,
            queue: vec![trade.clone()],
        },
        CommandError::Order("Confirm destruction of the ship in refit"),
    );
    let mut removed = g.clone();
    run(
        &mut removed,
        PlayerCommand::RemoveRefit {
            ship: id,
            colony: yard,
        },
    );
    assert_eq!(removed.colonies[&yard].build_queue, vec![trade.clone()]);
    assert!(!removed.ships.contains_key(&id));
    g.colonies.get_mut(&yard).unwrap().production_stored = 2;
    g.empires.get_mut(&owner).unwrap().treasury = 204;
    let (head, price) = g.buy_quote(pack(), yard).unwrap();
    assert_eq!(price, 140);
    run(
        &mut g,
        PlayerCommand::Buy {
            colony_id: yard,
            head,
            price,
        },
    );
    assert_eq!(g.empires[&owner].treasury, 64);
    let mut other = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    let events = run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(events, run(&mut other, PlayerCommand::EndTurn));
    assert_eq!(g, other);
    assert!(
        events
            .iter()
            .any(|ev| matches!(ev,TurnEvent::ShipRefitted{ship,..} if *ship==id))
    );
    let ship = &g.ships[&id];
    assert_eq!(
        (
            ship.recorded_price,
            ship.name.as_str(),
            ship.crew_experience
        ),
        (55, "Courier", 94)
    );
    assert_eq!(
        ship.fitted.as_ref().unwrap().fit.specials,
        ["battle_pods", "ecm_jammer"]
    );
    let mut on_duty = untouched;
    on_duty.crew_experience += 1;
    assert_eq!(g.ships[&on_duty.id], on_duty);
    assert_eq!(g.colonies[&yard].build_queue.first(), Some(&trade));
}

#[test]
fn voluntary_scrap_checks_the_group_and_salvages_foreign_equipment() {
    let mut g = GameState::new_game(pack(), config("small", 2, 1)).unwrap();
    let owner = g.player_empire;
    let ship = *g.ships.keys().next().unwrap();
    let remaining = *g.ships.keys().nth(1).unwrap();
    let s = g.ships.get_mut(&ship).unwrap();
    s.recorded_price = 35;
    s.builder = Some(EmpireId(1));
    s.fitted.as_mut().unwrap().fit.specials = vec!["battle_pods".into()];
    let before = g.clone();
    let quote = g
        .scrap_offer(pack(), owner, &BTreeSet::from([ship]))
        .unwrap();
    assert_eq!((quote.refund, quote.command), (8, 1));
    assert_eq!(g, before);
    let group = g
        .scrap_offer(pack(), owner, &BTreeSet::from([ship, remaining]))
        .unwrap();
    run(&mut g, PlayerCommand::ScrapShips { quote });
    assert_eq!(
        g.empires[&owner].treasury,
        before.empires[&owner].treasury + 8
    );
    assert!(g.empires[&owner].known_techs.contains("battle_pods"));
    rejected(
        &mut g,
        owner,
        PlayerCommand::ScrapShips { quote: group },
        CommandError::Order("One of the selected ships is unavailable"),
    );
    assert!(g.ships.contains_key(&remaining));
}

#[test]
fn scrapping_a_prize_can_recover_its_installed_shield() {
    let mut g = GameState::new_game(pack(), config("small", 2, 1)).unwrap();
    let owner = g.player_empire;
    let ship = *g.ships.keys().next().unwrap();
    let prize = g.ships.get_mut(&ship).unwrap();
    prize.builder = Some(EmpireId(1));
    let fitted = prize.fitted.as_mut().unwrap();
    fitted.quote.shield = "class_v_shield".into();
    assert!(!g.empires[&owner].known_techs.contains("class_v_shield"));
    let quote = g
        .scrap_offer(pack(), owner, &BTreeSet::from([ship]))
        .unwrap();
    run(&mut g, PlayerCommand::ScrapShips { quote });
    assert!(g.empires[&owner].known_techs.contains("class_v_shield"));
}

#[test]
fn strategic_veteran_refits_to_the_regenerated_standard_for_the_hull_floor() {
    let mut g = GameState::new_campaign(
        pack(),
        config("small", 1, 1),
        Civilization::Average,
        ShipRules::Strategic,
    )
    .unwrap();
    let owner = g.player_empire;
    let id = *g.ships.iter().find(|(_, s)| s.fitted.is_some()).unwrap().0;
    let veteran = g.ships[&id].clone();
    g.empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("phasor".into());
    g.refresh_equipment(pack(), owner).unwrap();
    let design = veteran.fitted.as_ref().unwrap().origin.unwrap().0;
    let q = g
        .refit_offer(pack(), owner, ColonyId(0), id, design)
        .unwrap();
    assert_eq!((q.design.price, q.price), (30, 5));
    run(&mut g, PlayerCommand::BeginRefit { quote: Box::new(q) });
    for _ in 0..16 {
        run(&mut g, PlayerCommand::EndTurn);
        if g.ships.contains_key(&id) {
            break;
        }
    }
    let ship = &g.ships[&id];
    assert_eq!(ship.name, veteran.name);
    assert!(
        ship.fitted
            .as_ref()
            .unwrap()
            .fit
            .banks
            .iter()
            .any(|b| b.weapon == "phasor")
    );
}

#[test]
fn opponent_fallback_prefers_contacts_then_surviving_humans() {
    let mut g = GameState::new_game(pack(), config("medium", 4, 4)).unwrap();
    let owner = g.player_empire;
    g.empires.get_mut(&owner).unwrap().visible_empires.clear();
    let ids = |g: &GameState| {
        g.valuation_opponents(owner)
            .iter()
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&g), [EmpireId(1), EmpireId(2), EmpireId(3)]);
    g.empires.get_mut(&EmpireId(2)).unwrap().is_human = true;
    assert_eq!(ids(&g), [EmpireId(2)]);
    g.empires
        .get_mut(&owner)
        .unwrap()
        .visible_empires
        .insert(EmpireId(3));
    assert_eq!(ids(&g), [EmpireId(3)]);
    g.empires.get_mut(&owner).unwrap().visible_empires.clear();
    for e in g.empires.values_mut().filter(|e| e.id != owner) {
        e.eliminated = true;
    }
    assert!(ids(&g).is_empty());
    assert!(g.ship_worths(pack(), owner).values().all(|v| *v == 0));
}

#[test]
fn refitting_reverses_the_sale_and_retains_the_pre_retirement_payment() {
    let c = pack();
    let mut g = GameState::new_game(c, config("small", 2, 42)).unwrap();
    let owner = g.player_empire;
    let yard = ColonyId(0);
    let fleet = FleetId(0);
    let missile = c
        .equipment
        .weapons
        .iter()
        .find(|w| w.id == "nuclear_missile")
        .unwrap();
    // Leave other units committed. Two extra command points put this empire
    // above the early ship-disposal threshold without removing its star base.
    for _ in 0..2 {
        g.add_ship(fleet, &c.hulls["frigate"]).unwrap();
    }
    for s in g.ships.values_mut().filter(|s| s.owner == owner) {
        s.ai_mission = 2;
    }
    let make = |g: &mut GameState, hull: &str, count: u16, name: &str| {
        let mut fit = Blueprint::empty(hull, name);
        if count > 0 {
            fit.banks.push(WeaponBank::standard(missile, count));
        }
        let quote = g.empires[&owner].fit_quote(c, &fit).unwrap();
        let id = g.add_ship(fleet, &c.hulls[hull]).unwrap();
        let s = g.ships.get_mut(&id).unwrap();
        s.name = name.into();
        s.recorded_price = quote.price;
        s.fitted = Some(FittedShip {
            origin: None,
            fit,
            original_price: quote.price,
            quote,
        });
        id
    };
    let cheap = make(&mut g, "frigate", 2, "Picket");
    let dear = make(&mut g, "battleship", 0, "Bulwark");
    let mut upgraded = g.clone();
    let mut fit = Blueprint::empty("battleship", "Missile battery");
    fit.banks = vec![WeaponBank::standard(missile, 8)];
    let quoted = upgraded.empires[&owner].fit_quote(c, &fit).unwrap();
    run(
        &mut upgraded,
        PlayerCommand::PublishDesign {
            colony: yard,
            previous: None,
            fit,
            quoted: Box::new(quoted),
        },
    );
    let design = *upgraded.empires[&owner].library.keys().next_back().unwrap();
    let q = upgraded.refit_offer(c, owner, yard, dear, design).unwrap();
    upgraded.empires.get_mut(&owner).unwrap().treasury = 5000;
    run(
        &mut upgraded,
        PlayerCommand::BeginRefit { quote: Box::new(q) },
    );
    let (head, price) = upgraded.buy_quote(c, yard).unwrap();
    run(
        &mut upgraded,
        PlayerCommand::Buy {
            colony_id: yard,
            head,
            price,
        },
    );
    run(&mut upgraded, PlayerCommand::EndTurn);
    for (mut branch, expected, score, command_released) in
        [(g, dear, 0, 4), (upgraded, cheap, 12, 1)]
    {
        // Two short magazines: 2 × 8 × 3/4 = 12, scaled by 17% hull hits = 2.
        // Eight magazines on the new battleship yield 48 × 100% / 4 = 12.
        let worth = branch.ship_worths(c, owner);
        assert_eq!((worth[&cheap], worth[&dear]), (2, score));
        assert!(branch.ships[&cheap].recorded_price < branch.ships[&dear].recorded_price);
        let before = branch.empire_summary(c, owner).unwrap();
        assert!(before.net_income < 0 && before.command_used > before.command_capacity * 4 / 3);
        let cash = -before.net_income - 1;
        let refund = branch.ships[&expected].recorded_price / 4;
        branch.empires.get_mut(&owner).unwrap().treasury = cash;
        let mut replay = GameState::load_from_json(&branch.save_to_json().unwrap()).unwrap();
        let events = run(&mut branch, PlayerCommand::EndTurn);
        let losses: Vec<_> = events
            .iter()
            .filter_map(|e| match e {
                TurnEvent::ColonyReport {
                    owner: e,
                    report: ColonyReport::Disposal { ship, refund, .. },
                    ..
                } if *e == owner => Some((*ship, *refund)),
                _ => None,
            })
            .collect();
        assert_eq!(losses, [(Some(expected), refund)]);
        assert_eq!(events, run(&mut replay, PlayerCommand::EndTurn));
        assert_eq!(replay, branch);
        assert_eq!(
            branch.empires[&owner].treasury,
            cash + refund + before.net_income
        );
        let after = branch.empire_summary(c, owner).unwrap();
        assert_eq!(after.command_used, before.command_used - command_released);
        assert_eq!(
            after.command_cost,
            (before.command_used - command_released - before.command_capacity).max(0) * 10
        );
        assert_eq!(
            run(&mut branch, PlayerCommand::EndTurn),
            run(&mut replay, PlayerCommand::EndTurn)
        );
        assert_eq!(replay, branch);
    }
}

#[test]
fn published_m2_positions_replay_their_next_orders_when_present() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../saves/m2");
    for name in ["frontier", "developed"] {
        let path = root.join(format!("{name}.json"));
        if !path.exists() {
            continue;
        }
        let source = fs::read_to_string(path).unwrap();
        let mut g = GameState::load_campaign_json(&source, Some(pack())).unwrap();
        let mut replay = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        let colony = g
            .colonies
            .values()
            .find(|c| c.owner == g.player_empire)
            .unwrap()
            .id;
        for _ in 0..2 {
            assert_eq!(
                g.offers(pack(), &g.colonies[&colony]),
                replay.offers(pack(), &replay.colonies[&colony])
            );
            assert_eq!(
                run(&mut g, PlayerCommand::EndTurn),
                run(&mut replay, PlayerCommand::EndTurn)
            );
            assert_eq!(g, replay);
        }
        eprintln!(
            "Continued {name} to turn {}, including RNG, offers and events.",
            g.turn
        );
    }
}

#[test]
fn strategic_empire_earns_and_commissions_a_better_standard() {
    let c = pack();
    let mut g = GameState::new_campaign(
        c,
        config("small", 1, 7),
        Civilization::Average,
        ShipRules::Strategic,
    )
    .unwrap();
    let owner = g.player_empire;
    let old = g.empires[&owner]
        .stock_design("frigate")
        .unwrap()
        .current
        .clone();
    run(
        &mut g,
        PlayerCommand::SelectResearch {
            tech_id: "fusion_beam".into(),
        },
    );
    while !g.empires[&owner].known_techs.contains("fusion_beam") {
        run(&mut g, PlayerCommand::EndTurn);
        assert!(g.turn < 500);
    }
    let e = &g.empires[&owner];
    let design = e.design_offer(c, old.id).unwrap();
    assert!(design.revision > old.revision);
    let saved = g.save_to_json().unwrap();
    let mut reloaded = GameState::load_from_json(&saved).unwrap();
    let build = PlayerCommand::SetBuildQueue {
        colony_id: ColonyId(0),
        queue: vec![BuildItem::Design(design)],
    };
    run(&mut g, build.clone());
    run(&mut reloaded, build);
    let BuildItem::Reserved(r) = &g.colonies[&ColonyId(0)].build_queue[0] else {
        panic!("standard not reserved")
    };
    let ship = r.ship;
    while !g.ships.contains_key(&ship) {
        assert_eq!(
            run(&mut g, PlayerCommand::EndTurn),
            run(&mut reloaded, PlayerCommand::EndTurn)
        );
        assert!(g.turn < 600);
    }
    assert_eq!(g, reloaded);
    assert!(
        g.ships[&ship]
            .fitted
            .as_ref()
            .unwrap()
            .fit
            .banks
            .iter()
            .any(|w| w.weapon == "fusion_beam")
    );
    eprintln!(
        "Strategic seed 7: commissioned Fusion Beam frigate #{} on turn {}.",
        ship.0, g.turn
    );
}

#[test]
fn small_yards_late_hulls_and_unlimited_fuel_keep_separate_requirements() {
    let (mut g, _, yard, _) = two_colony_freight();
    let c = pack();
    let owner = g.player_empire;
    g.colonies.get_mut(&yard).unwrap().buildings.clear();
    let available = |g: &GameState, key: &str| {
        g.check_product(c, &g.colonies[&yard], &BuildItem::Ship(key.into()))
    };
    assert!(available(&g, "frigate").is_ok());
    assert!(available(&g, "cruiser").is_err());
    assert!(available(&g, "transport").is_err());
    g.colonies
        .get_mut(&yard)
        .unwrap()
        .buildings
        .insert("star_base".into());
    assert!(available(&g, "cruiser").is_ok());
    for hull in ["titan", "doom_star"] {
        let tech = c.hulls[hull].requires_tech.clone().unwrap();
        assert_eq!(
            available(&g, hull),
            Err(CommandError::MissingTech(tech.clone()))
        );
        g.empires.get_mut(&owner).unwrap().known_techs.insert(tech);
        assert!(available(&g, hull).is_ok());
    }
    g.empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("thorium_fuel_cells".into());
    let id = g.ships.values().find(|s| s.hull_id == "scout").unwrap().id;
    assert!(g.ship_movement(c, id).unwrap().1.is_infinite());
    let e = &g.empires[&owner];
    assert_eq!(
        e.fit_quote(c, &e.stock_design("frigate").unwrap().current.fit)
            .unwrap()
            .range,
        FuelRange::Unlimited
    );
}

#[test]
fn liquidation_group_order_distinguishes_away_idle_and_home_committed_ships() {
    let c = pack();
    let mut g = GameState::new_game(c, config("small", 2, 42)).unwrap();
    let e = g.player_empire;
    let home = g.colonies[&ColonyId(0)].star_id;
    let away = *g.stars.keys().find(|s| **s != home).unwrap();
    for _ in 0..6 {
        g.add_ship(FleetId(0), &c.hulls["frigate"]).unwrap();
    }
    for s in g.ships.values_mut().filter(|s| s.owner == e) {
        s.ai_mission = 2;
    }
    let fleet = g.orbiting_fleet(e, away).unwrap();
    let idle = g.add_ship(fleet, &c.hulls["frigate"]).unwrap();
    let account = g.empire_summary(c, e).unwrap();
    assert!(account.command_used > account.command_capacity * 4 / 3);
    g.empires.get_mut(&e).unwrap().treasury = -account.net_income - 1;
    let events = run(&mut g, PlayerCommand::EndTurn);
    let first = events
        .iter()
        .find_map(|event| match event {
            TurnEvent::ColonyReport {
                owner,
                report: ColonyReport::Disposal { ship, refund, .. },
                ..
            } if *owner == e => Some((*ship, *refund)),
            _ => None,
        })
        .unwrap();
    assert_eq!(first, (Some(idle), 0));
    let mut modest = game();
    let owner = modest.player_empire;
    let bill = modest.empire_summary(c, owner).unwrap();
    assert!(bill.command_used <= bill.command_capacity * 4 / 3);
    modest.empires.get_mut(&owner).unwrap().treasury = -bill.net_income - 1;
    let mut old_ships = modest.ships.clone();
    for s in old_ships.values_mut() {
        s.crew_experience += 1;
    }
    let events = run(&mut modest, PlayerCommand::EndTurn);
    assert!(events.iter().any(|ev| matches!(
        ev,
        TurnEvent::ColonyReport {
            report: ColonyReport::Disposal { ship: None, .. },
            ..
        }
    )));
    assert_eq!(modest.ships, old_ships);
}

#[test]
fn strategic_escorts_retreat_with_civilians_or_are_stranded() {
    let c = pack();
    let mut base = GameState::new_campaign(
        c,
        config("small", 2, 6),
        Civilization::Advanced,
        ShipRules::Strategic,
    )
    .unwrap();
    let attacker = base.player_empire;
    let fleet = base
        .fleets
        .values()
        .find(|f| f.owner == attacker)
        .unwrap()
        .id;
    let defender = base
        .fleets
        .values()
        .find(|f| f.owner != attacker)
        .unwrap()
        .clone();
    let FleetLocation::Orbiting(star) = defender.location else {
        unreachable!()
    };
    let passenger = base.add_ship(fleet, &c.hulls["transport"]).unwrap();
    let target = base.fleets.get_mut(&fleet).unwrap();
    target.location = FleetLocation::Orbiting(star);
    target.position = defender.position;
    for stranded in [false, true] {
        let mut g = base.clone();
        if stranded {
            // All potential refuges have fallen to the defender.
            for col in g.colonies.values_mut().filter(|col| col.owner == attacker) {
                col.owner = defender.owner;
            }
        }
        run(&mut g, PlayerCommand::InspectTargets { fleet });
        let Some(Encounter::Targets(ts)) = g.encounter() else {
            panic!()
        };
        let target = ts[0];
        let dest = g.retreat_destination(attacker, star);
        run(
            &mut g,
            PlayerCommand::DecideBattle {
                target,
                engage: true,
            },
        );
        let Some(Encounter::Result(r)) = g.encounter() else {
            panic!()
        };
        let tr = r.ships.iter().find(|s| s.id == passenger).unwrap();
        assert_eq!(
            tr.fate,
            dest.map_or(ShipFate::Stranded, ShipFate::Retreated)
        );
        assert_eq!(g.ships.contains_key(&passenger), !stranded);
        if let Some(destination) = dest {
            assert_eq!(
                g.fleet_of(passenger).unwrap().location,
                FleetLocation::InTransit {
                    origin: star,
                    destination
                }
            );
        }
    }
}

#[test]
fn earned_strategic_encounter_saves_each_pause_and_commits_one_turn() {
    let c = pack();
    let mut g = GameState::found_empire(
        c,
        config("small", 2, 6),
        Civilization::Advanced,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let fleet = FleetId(1);
    run(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: fleet,
            destination: StarId(13),
        },
    );
    while g.encounter().is_none() {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let turn = g.turn();
    let mut peace = g.clone();
    while let Some(Encounter::Targets(ts)) = peace.encounter() {
        let target = ts[0];
        run(
            &mut peace,
            PlayerCommand::DecideBattle {
                target,
                engage: false,
            },
        );
    }
    assert_eq!(peace.turn(), turn + 1);
    assert!(g.ships.keys().all(|id| peace.ships.contains_key(id)));
    let Some(Encounter::Targets(ts)) = g.encounter() else {
        panic!()
    };
    let target = ts[0];
    let mut stale = target;
    stale.planet = Some(PlanetId(u32::MAX));
    let snapshot = g.clone();
    for cmd in [
        PlayerCommand::EndTurn,
        PlayerCommand::DecideBattle {
            target: stale,
            engage: true,
        },
    ] {
        assert!(g.apply_command(c, g.player_empire, cmd).is_err());
        assert_eq!(g, snapshot);
    }
    for cmd in [
        PlayerCommand::DecideBattle {
            target,
            engage: true,
        },
        PlayerCommand::AcknowledgeBattle,
        PlayerCommand::EndTurn,
    ] {
        let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        assert_eq!(run(&mut g, cmd.clone()), run(&mut loaded, cmd));
        assert_eq!(g, loaded);
    }
    assert_eq!(g.turn(), turn + 2);
    assert!(peace.ships.keys().any(|id| !g.ships.contains_key(id)));
    assert!(g.ships[&ShipId(1)].structure_damage > 0);
    assert_eq!(g.command_account(c, g.player_empire).unwrap().1, 0);
}

#[test]
fn another_attacker_can_engage_after_a_decline_and_an_ai_fight_stays_private() {
    let c = pack();
    let mut g = GameState::found_empire(
        c,
        config("small", 3, 6),
        Civilization::Advanced,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let place = g
        .stars
        .keys()
        .find(|s| g.colonies.values().all(|col| col.star_id != **s))
        .copied()
        .unwrap();
    let pos = g.stars[&place].position;
    let hostile_fleets: Vec<_> = g
        .fleets
        .values()
        .filter(|f| f.owner != g.player_empire)
        .map(|f| f.id)
        .collect();
    // M6 requires a political war before either AI may initiate combat.
    g.declare_war(EmpireId(1), EmpireId(2));
    for id in hostile_fleets {
        let f = g.fleets.get_mut(&id).unwrap();
        let FleetLocation::Orbiting(origin) = f.location else {
            panic!()
        };
        f.location = FleetLocation::InTransit {
            origin,
            destination: place,
        };
        f.position = pos;
    }
    let events = run(&mut g, PlayerCommand::EndTurn);
    assert!(g.encounter().is_none());
    assert!(g.at_war(EmpireId(1), EmpireId(2)));
    assert!(!events.iter().any(|e| matches!(e, TurnEvent::Battle(_))));
    let mut g = GameState::found_empire(
        c,
        config("small", 2, 6),
        Civilization::Advanced,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let first = FleetId(1);
    let detached = g
        .detach(g.player_empire, first, &BTreeSet::from([ShipId(5)]))
        .unwrap();
    for fleet_id in [first, detached] {
        run(
            &mut g,
            PlayerCommand::MoveFleet {
                fleet_id,
                destination: StarId(13),
            },
        );
    }
    while g.encounter().is_none() {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let Some(Encounter::Targets(ts)) = g.encounter() else {
        panic!()
    };
    let first_target = ts[0];
    let mut later = g.clone();
    run(
        &mut g,
        PlayerCommand::DecideBattle {
            target: first_target,
            engage: false,
        },
    );
    assert!(matches!(g.encounter(),Some(Encounter::Targets(ts)) if ts[0].fleet==detached));
    // A stale target for a previously destroyed fleet must never become a new decision.
    run(
        &mut later,
        PlayerCommand::DecideBattle {
            target: first_target,
            engage: true,
        },
    );
    run(&mut later, PlayerCommand::AcknowledgeBattle);
    assert!(matches!(later.encounter(),Some(Encounter::Targets(ts)) if ts[0].fleet==detached));
}

#[test]
fn battle_target_choice_keeps_individual_planets_and_peaceful_legacy_saves() {
    let c = pack();
    let mut g = GameState::found_empire(
        c,
        config("small", 2, 6),
        Civilization::Advanced,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let star = StarId(13);
    let empty = g.stars[&star]
        .planets
        .iter()
        .find(|p| g.planets[p].colony_id.is_none())
        .copied()
        .unwrap();
    g.outposts.insert(empty, EmpireId(1));
    run(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: FleetId(1),
            destination: star,
        },
    );
    while g.encounter().is_none() {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let Some(Encounter::Targets(ts)) = g.encounter() else {
        panic!()
    };
    assert!(ts.len() >= 2);
    let skipped = ts[0];
    run(
        &mut g,
        PlayerCommand::DecideBattle {
            target: skipped,
            engage: false,
        },
    );
    let Some(Encounter::Targets(ts)) = g.encounter() else {
        panic!()
    };
    assert!(ts.iter().all(|t| t.planet != skipped.planet));
    for name in ["modernization", "frontier"] {
        let path = pack_path().join(format!("../../saves/m3/{name}.json"));
        if path.exists() {
            let mut old = GameState::load_from_file(path).unwrap();
            assert!(old.encounter().is_none());
            let mut copy = old.clone();
            assert_eq!(
                run(&mut old, PlayerCommand::EndTurn),
                run(&mut copy, PlayerCommand::EndTurn)
            );
            assert_eq!(old, copy);
        }
    }
}

#[test]
fn rival_governments_pay_for_development_and_keep_private_orders_scoped() {
    let c = pack();
    let mut g = GameState::new_campaign(
        c,
        config("small", 3, 6),
        Civilization::PreWarp,
        ShipRules::Tactical,
    )
    .unwrap();
    let owner = EmpireId(1);
    let id = ColonyId(1);
    let initial = g.empires[&owner].known_techs.clone();
    let mut paid = false;
    let mut built = false;
    for _ in 0..200 {
        let before = &g.colonies[&id];
        let old_jobs = Job::ALL.map(|j| before.jobs(j));
        let old = g.empire_summary(c, owner).unwrap();
        let old_head = before.build_queue.first().map(|i| i.label(c).to_owned());
        let events = run(&mut g, PlayerCommand::EndTurn);
        let col = &g.colonies[&id];
        let e = &g.empires[&owner];
        let jobs = Job::ALL.map(|j| col.jobs(j));
        let account = g.empire_summary(c, owner).unwrap();
        let payment = old.treasury - e.treasury + e.last_income;
        let grants: Vec<_> = events
            .iter()
            .filter_map(|ev| {
                if let TurnEvent::TechResearched { empire, tech_id } = ev
                    && *empire == owner
                {
                    Some(tech_id.as_str())
                } else {
                    None
                }
            })
            .collect();
        let head = col.build_queue.first().map(|i| i.label(c).to_owned());
        if g.turn < 4 || old_jobs != jobs || payment > 0 || !grants.is_empty() || head != old_head {
            println!(
                "turn {} {} jobs {old_jobs:?}->{jobs:?} food {}->{} income {} treasury {} buy {payment} RP {} selected {:?} grants {grants:?} head {head:?} stored {}",
                g.turn,
                e.name,
                old.food_net,
                account.food_net,
                account.net_income,
                e.treasury,
                account.research_per_turn,
                e.active_research,
                col.production_stored
            );
        }
        paid |= payment > 0;
        built |= events
            .iter()
            .any(|ev| matches!(ev,TurnEvent::ShipBuilt{colony_id:Some(at),..} if *at==id));
        if paid && built && e.known_techs.len() > initial.len() {
            break;
        }
    }
    assert!(paid && built);
    assert!(g.empires[&owner].known_techs.contains("nuclear_drive"));
    assert!(g.empires[&g.player_empire].active_research.is_none());
    rejected(
        &mut g,
        owner,
        PlayerCommand::SetPopulationJobs {
            colony_id: ColonyId(0),
            farmers: 0,
            workers: 0,
            scientists: 0,
        },
        CommandError::NotOwner,
    );
}

#[test]
fn rival_difficulty_adds_before_rounding_and_blockade_reassigns_free_people() {
    let c = pack();
    let mut g = GameState::new_game(c, config("small", 3, 6)).unwrap();
    let id = ColonyId(1);
    let owner = g.colonies[&id].owner;
    let n = g.colonies[&id].population();
    g.apply_command(
        c,
        owner,
        PlayerCommand::SetPopulationJobs {
            colony_id: id,
            farmers: 0,
            workers: n - 2,
            scientists: 2,
        },
    )
    .unwrap();
    g.difficulty = Difficulty::Easy;
    let easy = g.local_yields(c, id).unwrap();
    let human = g.local_yields(c, ColonyId(0)).unwrap();
    g.difficulty = Difficulty::Hard;
    let hard = g.local_yields(c, id).unwrap();
    assert_eq!(
        hard.gross_production - easy.gross_production,
        (n - 2) as i32
    );
    assert_eq!(hard.research - easy.research, 2);
    assert_eq!(g.local_yields(c, ColonyId(0)).unwrap(), human);
    let mut supply = g.clone();
    g.colonies.get_mut(&id).unwrap().blockaded = true;
    let isolated = g.forecast(c, owner).unwrap().colonies[&id].clone();
    g.plan_governments(c).unwrap();
    supply.plan_governments(c).unwrap();
    let y = &g.forecast(c, owner).unwrap().colonies[&id];
    let s = &supply.forecast(c, owner).unwrap().colonies[&id];
    println!("blockade: {isolated:?} -> {y:?}; open {s:?}");
    assert!(y.food_net > isolated.food_net);
    assert!(g.colonies[&id].farmers() > supply.colonies[&id].farmers());
    assert!(y.production < s.production);
    assert_eq!(y.imports, 0);
}

#[test]
fn rival_settlers_replay_departure_arrival_and_the_losing_order() {
    let c = pack();
    for seed in [6, 209] {
        let mut g = GameState::found_empire(
            c,
            config("small", 2, seed),
            Civilization::Average,
            ShipRules::Strategic,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )
        .unwrap();
        let rival = EmpireId(1);
        let mut seen = false;
        let mut landed = false;
        if seed == 209 {
            run(
                &mut g,
                PlayerCommand::MoveFleet {
                    fleet_id: FleetId(1),
                    destination: StarId(21),
                },
            );
        }
        for _ in 0..20 {
            let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
            assert_eq!(
                run(&mut g, PlayerCommand::EndTurn),
                run(&mut loaded, PlayerCommand::EndTurn)
            );
            assert_eq!(g, loaded);
            seen |= g.missions.iter().any(|(s, _)| g.ships[s].owner == rival);
            if seed == 209 && g.turn == 4 {
                let target = PlanetId(67);
                assert_eq!(g.missions[&ShipId(5)], target);
                let mut departed = g.clone();
                run(
                    &mut departed,
                    PlayerCommand::MoveFleet {
                        fleet_id: FleetId(1),
                        destination: StarId(22),
                    },
                );
                run(&mut departed, PlayerCommand::EndTurn);
                let old = departed.planet_survey(EmpireId(0), target).unwrap();
                assert_eq!((old.turn, old.owner), (4, None));
                assert!(departed.planets[&target].colony_id.is_some());
                let mut first = g.clone();
                run(
                    &mut first,
                    PlayerCommand::ColonizePlanet {
                        fleet_id: FleetId(1),
                        planet_id: target,
                    },
                );
                for _ in 0..2 {
                    let mut copy =
                        GameState::load_from_json(&first.save_to_json().unwrap()).unwrap();
                    assert_eq!(
                        run(&mut first, PlayerCommand::EndTurn),
                        run(&mut copy, PlayerCommand::EndTurn)
                    );
                    assert_eq!(first, copy);
                }
                assert_eq!(
                    first.colonies[&first.planets[&target].colony_id.unwrap()].owner,
                    g.player_empire()
                );
                // The losing settler must reserve another eligible world. M7 discoveries
                // and wormhole supply can change the preferred fallback for this seed.
                let fallback = first.missions[&ShipId(5)];
                assert_ne!(fallback, target);
                assert!(first.settlement_eligible(rival, fallback, false));
            }
            if let Some(col) = g
                .colonies
                .values()
                .find(|col| col.owner == rival && col.id != ColonyId(1))
            {
                println!("seed {seed} settled {} on turn {}", col.name, g.turn);
                landed = true;
                break;
            }
        }
        assert!(seen && landed, "seed {seed}");
    }
}

#[test]
fn portal_construction_reserves_one_friendly_yard_per_system() {
    let c = pack();
    let mut g = game();
    let owner = g.player_empire;
    let star = g
        .stars
        .values()
        .find(|star| {
            star.planets
                .iter()
                .filter(|id| {
                    g.planets[id].body == Body::Planet && g.planets[id].colony_id.is_none()
                })
                .count()
                >= 2
        })
        .unwrap();
    let planets: Vec<_> = star
        .planets
        .iter()
        .copied()
        .filter(|id| g.planets[id].body == Body::Planet && g.planets[id].colony_id.is_none())
        .take(2)
        .collect();
    let first = g.found_colony(c, owner, planets[0]).unwrap();
    let second = g.found_colony(c, owner, planets[1]).unwrap();
    g.empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("dimensional_portal".into());
    let portal = BuildItem::Building("dimensional_portal".into());
    let order = |colony_id, queue| PlayerCommand::SetBuildQueue { colony_id, queue };
    run(&mut g, order(second, vec![portal.clone()]));
    assert!(!g.offers(c, &g.colonies[&first]).contains(&portal));
    assert!(
        g.apply_command(c, owner, order(first, vec![portal.clone()]))
            .is_err()
    );
    run(&mut g, order(second, vec![]));
    run(&mut g, order(first, vec![portal.clone()]));
    let cost = c.buildings["dimensional_portal"].cost;
    g.colonies.get_mut(&first).unwrap().production_stored = cost;
    // Before this rule both yards could have a fully paid order in the same turn.
    let legacy = g.colonies.get_mut(&second).unwrap();
    legacy.build_queue = vec![portal.clone()];
    legacy.paid_work = cost;
    let mut replay = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    for state in [&mut g, &mut replay] {
        run(state, PlayerCommand::EndTurn);
        assert!(
            state.colonies[&first]
                .buildings
                .contains("dimensional_portal")
        );
        assert!(
            !state.colonies[&second]
                .buildings
                .contains("dimensional_portal")
        );
        assert!(state.colonies[&second].build_queue.is_empty());
        assert_eq!(state.colonies[&second].production_stored, cost);
        assert!(!state.offers(c, &state.colonies[&second]).contains(&portal));
    }
    assert_eq!(g, replay);
}

#[test]
fn competing_local_yards_cannot_overwrite_a_new_colony() {
    let c = pack();
    let mut g = GameState::found_empire(
        c,
        config("small", 2, 209),
        Civilization::Average,
        ShipRules::Tactical,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let star = StarId(21);
    let ids = g.stars[&star]
        .planets
        .iter()
        .copied()
        .filter(|p| g.planets[p].body == Body::Planet)
        .collect::<Vec<_>>();
    let target = ids[0];
    let mut yards = vec![];
    for (owner, p) in [(EmpireId(0), ids[1]), (EmpireId(1), ids[2])] {
        let id = g.found_colony(c, owner, p).unwrap();
        let head = BuildItem::Site("colony_base".into(), target);
        g.apply_command(
            c,
            owner,
            PlayerCommand::SetBuildQueue {
                colony_id: id,
                queue: vec![head.clone(), BuildItem::Project("trade_goods".into())],
            },
        )
        .unwrap();
        g.colonies.get_mut(&id).unwrap().production_stored = c.buildings["colony_base"].cost;
        yards.push(id);
    }
    let count = g.colonies.len();
    run(&mut g, PlayerCommand::EndTurn);
    assert_eq!(g.colonies.len(), count + 1);
    assert_eq!(
        g.colonies[&g.planets[&target].colony_id.unwrap()].owner,
        EmpireId(0)
    );
    assert_eq!(
        g.colonies[&yards[1]].build_queue,
        vec![BuildItem::Project("trade_goods".into())]
    );
    assert_eq!(
        g,
        GameState::load_from_json(&g.save_to_json().unwrap()).unwrap()
    );
}

#[test]
fn selected_course_moves_exactly_the_quoted_group_and_resumes() {
    let c = pack();
    let base = GameState::found_empire(
        c,
        config("small", 3, 7),
        Civilization::Advanced,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let owner = base.player_empire();
    let fleet = base
        .fleets
        .values()
        .find(|f| f.owner == owner && f.ships.len() >= 4)
        .unwrap();
    let id = fleet.id;
    let FleetLocation::Orbiting(origin) = fleet.location else {
        unreachable!()
    };
    let all = fleet.ships.iter().copied().collect::<BTreeSet<_>>();
    let destination = base
        .stars
        .keys()
        .copied()
        .find(|at| {
            base.selected_course(c, owner, id, &all, *at)
                .is_ok_and(|eta| eta > 0)
        })
        .unwrap();
    for n in [1, 2, all.len()] {
        let mut g = base.clone();
        let ships = all.iter().copied().take(n).collect::<BTreeSet<_>>();
        let eta = g
            .selected_course(c, owner, id, &ships, destination)
            .unwrap();
        let range = ships
            .iter()
            .map(|s| g.ship_movement(c, *s).unwrap().1)
            .fold(f32::INFINITY, f32::min);
        assert_eq!(g.selected_fuel_range(c, owner, id, &ships).unwrap(), range);
        let events = run(
            &mut g,
            PlayerCommand::MoveShips {
                fleet: id,
                ships: ships.clone(),
                destination,
            },
        );
        let moving = g.fleet_of(*ships.first().unwrap()).unwrap();
        assert_eq!(moving.ships.iter().copied().collect::<BTreeSet<_>>(), ships);
        assert_eq!(
            moving.location,
            FleetLocation::InTransit {
                origin,
                destination
            }
        );
        assert_eq!(Some(eta), g.fleet_eta_turns(c, moving.id, destination));
        assert_eq!(
            events
                .iter()
                .any(|e| matches!(e, TurnEvent::FleetDetached { .. })),
            n != all.len()
        );
        let moving = moving.id;
        if n < all.len() {
            assert_eq!(g.fleets[&id].location, FleetLocation::Orbiting(origin));
            assert_eq!(
                g.fleets[&id].ships.iter().copied().collect::<BTreeSet<_>>(),
                &all - &ships
            );
        } else {
            assert_eq!(moving, id);
        }
        let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        for turn in 1..=eta {
            g.advance_fleets(c, &mut Vec::new()).unwrap();
            loaded.advance_fleets(c, &mut Vec::new()).unwrap();
            assert_eq!(g, loaded);
            assert_eq!(
                g.fleets[&moving].location == FleetLocation::Orbiting(destination),
                turn == eta
            );
        }
    }
}

#[test]
fn losing_the_orion_scout_preserves_the_survey_and_reveals_the_guardian() {
    let mut g = game();
    let c = pack();
    let viewer = g.player_empire;
    let orion = g.monsters.orion.unwrap();
    let scout = g.fleets.values().find(|f| f.owner == viewer).unwrap().id;
    let guardian = g.guarded_by(orion).unwrap().fleet.clone();
    // Inside scanner coverage, before any explorer has visited.
    g.fleets.get_mut(&scout).unwrap().position = g.stars[&orion].position;
    assert!(g.detected_ships(c, viewer, &guardian).is_empty());
    let mut events = vec![];
    g.arrive(c, scout, orion, &mut events).unwrap();
    let ids = g.stars[&orion].planets.clone();
    let seen: Vec<_> = ids
        .iter()
        .map(|id| g.planet_survey(viewer, *id).unwrap())
        .collect();
    let lost = g.fleets.remove(&scout).unwrap();
    for ship in lost.ships {
        g.ships.remove(&ship);
    }
    assert!(!g.observes_system(viewer, orion));
    assert_eq!(g.detected_ships(c, viewer, &guardian), guardian.ships);
    for (id, expected) in ids.iter().zip(&seen) {
        assert_eq!(g.planet_survey(viewer, *id).as_ref(), Some(expected));
    }
    let mut legacy: serde_json::Value = serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
    legacy["save_version"] = 19.into();
    let surveys = legacy["state"]["empires"][viewer.0.to_string()]["surveys"]
        .as_object_mut()
        .unwrap();
    for id in &ids {
        surveys.remove(&id.0.to_string());
    }
    let loaded = GameState::load_from_json(&legacy.to_string()).unwrap();
    assert_eq!(loaded, g);
}

#[test]
fn selected_course_refusals_preserve_the_source_fleet() {
    let c = pack();
    let mut g = game();
    let owner = g.player_empire();
    let fleet = g.fleets.values().find(|f| f.owner == owner).unwrap().id;
    let scout = g.add_ship(fleet, &c.hulls["scout"]).unwrap();
    let warship = g.add_ship(fleet, &c.hulls["destroyer"]).unwrap();
    let extended = BTreeSet::from([scout]);
    let mixed = BTreeSet::from([scout, warship]);
    let short = g.selected_fuel_range(c, owner, fleet, &mixed).unwrap();
    assert!(g.selected_fuel_range(c, owner, fleet, &extended).unwrap() > short);
    let FleetLocation::Orbiting(origin) = g.fleets[&fleet].location else {
        unreachable!()
    };
    let at = *g.stars.keys().find(|at| **at != origin).unwrap();
    let position = g.stars[&origin].position;
    g.stars.get_mut(&at).unwrap().position =
        [position[0] + (short + 0.25) * PARSECS_TO_WORLD, position[1]];
    assert!(g.selected_course(c, owner, fleet, &extended, at).is_ok());
    let before = g.clone();
    assert_eq!(g.selected_course(c, owner, fleet, &extended, origin), Ok(0));
    assert!(
        run(
            &mut g,
            PlayerCommand::MoveShips {
                fleet,
                ships: extended.clone(),
                destination: origin,
            }
        )
        .is_empty()
    );
    assert_eq!(g, before);
    for (actor, ships, destination) in [
        (owner, mixed, at),
        (owner, BTreeSet::new(), at),
        (owner, BTreeSet::from([ShipId(u32::MAX)]), at),
        (EmpireId(999), extended.clone(), at),
    ] {
        let before = g.clone();
        assert!(
            g.selected_course(c, actor, fleet, &ships, destination)
                .is_err()
        );
        assert!(
            g.apply_command(
                c,
                actor,
                PlayerCommand::MoveShips {
                    fleet,
                    ships,
                    destination
                }
            )
            .is_err()
        );
        assert_eq!(g, before);
    }
    g.missions.insert(scout, g.stars[&origin].planets[0]);
    let error = g
        .selected_course(c, owner, fleet, &extended, at)
        .unwrap_err();
    rejected(
        &mut g,
        owner,
        PlayerCommand::MoveShips {
            fleet,
            ships: extended,
            destination: at,
        },
        error,
    );
}

#[test]
fn fleet_ready_light_tracks_available_ships_and_departure_restrictions() {
    let (mut g, home, _, _) = navigation_fixture();
    let id = FleetId(0);
    let ready = |game: &GameState| game.fleet_ready_for_course(pack(), &game.fleets[&id]);
    let target = g.stars[&home].planets[0];
    for ship in &g.fleets[&id].ships {
        g.missions.insert(*ship, target);
    }
    assert!(!ready(&g));
    g.add_ship(id, &pack().hulls["scout"]).unwrap();
    assert!(ready(&g));
    g.fleets.get_mut(&id).unwrap().returning = true;
    assert!(!ready(&g));
    g.fleets.get_mut(&id).unwrap().returning = false;
    let flux = Crisis {
        id: "hyperspace_flux".into(),
        owner: None,
        star: None,
        colony: None,
        remaining: 3,
        initial: 3,
        turns: 3,
        age: 0,
    };
    g.galaxy_events.active.insert(flux.id.clone(), flux);
    assert!(!ready(&g));
}

#[test]
fn selected_transports_land_in_order_until_the_garrison_is_full() {
    let c = pack();
    let mut g = game();
    let owner = g.player_empire();
    let col = g.colonies.values().find(|col| col.owner == owner).unwrap();
    let (id, planet, star) = (col.id, col.planet_id, col.star_id);
    let cap = g.garrison_cap(c, id);
    g.colonies.get_mut(&id).unwrap().occupation.marines = cap - 1;
    let f = g.orbiting_fleet(owner, star).unwrap();
    let a = g.add_ship(f, &c.hulls["transport"]).unwrap();
    let b = g.add_ship(f, &c.hulls["transport"]).unwrap();
    let escort = g.add_ship(f, &c.hulls["scout"]).unwrap();
    let order = |ships| PlayerCommand::UnloadTransports {
        fleet: f,
        ships,
        target: planet,
    };
    rejected(
        &mut g,
        owner,
        order(BTreeSet::from([a, escort])),
        CommandError::Order("Choose troop transports"),
    );
    run(&mut g, order(BTreeSet::from([a, b])));
    assert_eq!(g.fleets[&f].ships, vec![b, escort]);
    assert_eq!(
        g.colonies[&id].occupation.marines,
        cap - 1 + u32::from(c.hulls["transport"].landing_troops)
    );
    rejected(
        &mut g,
        owner,
        order(BTreeSet::from([b])),
        CommandError::Order("The garrison is full"),
    );
    assert_eq!(
        GameState::load_from_json(&g.save_to_json().unwrap()).unwrap(),
        g
    );
}

#[test]
fn group_assignment_changes_only_the_validated_residents() {
    let mut g = game();
    let actor = g.player_empire;
    let colony_id = ColonyId(0);
    let residents = &mut g.colonies.get_mut(&colony_id).unwrap().residents;
    let ids = [residents[0].id, residents[2].id];
    let untouched = residents[1].clone();
    residents[2].specialty = Some(Job::Worker);
    let order = |job| PlayerCommand::AssignResidents {
        colony_id,
        residents: ids.to_vec(),
        job,
    };
    rejected(
        &mut g,
        actor,
        order(Job::Scientist),
        CommandError::FixedSpecialty,
    );
    run(&mut g, order(Job::Worker));
    let assigned = &g.colonies[&colony_id].residents;
    assert_eq!(
        (assigned[0].job, assigned[2].job),
        (Job::Worker, Job::Worker)
    );
    assert_eq!(assigned[1], untouched);
}

#[test]
fn expedition_marker_refers_to_the_named_ship_and_persisted_course() {
    let c = pack();
    let mut g = GameState::new_game(c, config("small", 2, 42)).unwrap();
    let actor = g.player_empire;
    let ship = g
        .ships
        .values()
        .find(|s| s.owner == actor && c.hulls[&s.hull_id].can_colonize)
        .unwrap()
        .id;
    let fleet = g.fleet_of(ship).unwrap().id;
    let from = g.fleets[&fleet].location;
    let planet = g
        .planets
        .values()
        .find(|p| {
            p.body == Body::Planet
                && p.colony_id.is_none()
                && FleetLocation::Orbiting(p.star_id) != from
                && g.guarded_by(p.star_id).is_none()
                && g.is_star_in_fuel_range(c, actor, fleet, p.star_id)
        })
        .unwrap()
        .clone();
    let target = planet.id;
    g.empires.get_mut(&actor).unwrap().surveys.insert(
        target,
        Survey {
            turn: g.turn,
            planet,
            owner: None,
            outpost: false,
        },
    );
    run(
        &mut g,
        PlayerCommand::RenameShip {
            ship,
            name: " Courier Ω ".into(),
        },
    );
    run(&mut g, PlayerCommand::DispatchSettler { ship, target });
    let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    let recall = PlayerCommand::CancelSettlementOrder { ship, target };
    rejected(&mut g, EmpireId(1), recall.clone(), CommandError::NotOwner);
    rejected(
        &mut g,
        actor,
        PlayerCommand::CancelSettlementOrder {
            ship,
            target: PlanetId(u32::MAX),
        },
        CommandError::Order("This settlement order has changed"),
    );
    for game in [&mut g, &mut loaded] {
        run(game, recall.clone());
        assert_eq!(game.fleet_of(ship).unwrap().location, from);
        assert_eq!(game.ships[&ship].name, "Courier Ω");
        assert!(!game.missions.contains_key(&ship));
        run(game, PlayerCommand::EndTurn);
    }
    assert_eq!(g, loaded);
}

#[test]
fn private_refit_validates_the_offer_and_keeps_the_library_and_sister() {
    let mut g = game();
    let owner = g.player_empire;
    let yard = ColonyId(0);
    let ship = g
        .ships
        .values()
        .find(|s| s.owner == owner && s.fitted.is_some())
        .unwrap()
        .clone();
    let mut fit = ship.fitted.as_ref().unwrap().fit.clone();
    fit.picture_variant = 7;
    let templates = g.empires[&owner].library.clone();
    let quote = g
        .custom_refit_offer(pack(), owner, yard, ship.id, &fit)
        .unwrap();
    let mut stale = quote.clone();
    stale.price += 1;
    rejected(
        &mut g,
        owner,
        PlayerCommand::BeginCustomRefit {
            quote: Box::new(stale),
        },
        CommandError::StaleDesign,
    );
    run(
        &mut g,
        PlayerCommand::BeginCustomRefit {
            quote: Box::new(quote),
        },
    );
    let (head, price) = g.buy_quote(pack(), yard).unwrap();
    run(
        &mut g,
        PlayerCommand::Buy {
            colony_id: yard,
            head,
            price,
        },
    );
    let mut resumed = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    assert_eq!(
        run(&mut resumed, PlayerCommand::EndTurn),
        run(&mut g, PlayerCommand::EndTurn)
    );
    assert_eq!(resumed, g);
    let completed = &g.ships[&ship.id];
    assert_eq!(completed.name, ship.name);
    assert_eq!(completed.fitted.as_ref().unwrap().fit, fit);
    assert_eq!(completed.fitted.as_ref().unwrap().origin, None);
    assert_eq!(g.empires[&owner].library, templates);
    assert!(
        g.ships
            .values()
            .filter(|s| s.id != ship.id)
            .filter_map(|s| s.fitted.as_ref())
            .all(|f| f.fit.picture_variant != 7)
    );
}

#[test]
fn named_landing_preserves_the_other_ships_and_the_first_visit_on_reload() {
    let mut g = GameState::found_empire(
        pack(),
        config("small", 2, 209),
        Civilization::Average,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let star = StarId(21);
    run(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: FleetId(1),
            destination: star,
        },
    );
    while g.fleets[&FleetId(1)].location != FleetLocation::Orbiting(star) {
        run(&mut g, PlayerCommand::EndTurn);
    }
    let cash = g.empires[&g.player_empire].treasury;
    let ship = ShipId(2);
    let target = PlanetId(67);
    let mut ships = g.ships.clone();
    ships.remove(&ship);
    run(&mut g, PlayerCommand::LandSettler { ship, target });
    let colony = g.planets[&target].colony_id.unwrap();
    run(
        &mut g,
        PlayerCommand::NameSettledSystem {
            colony,
            name: "  Étoile 星  ".into(),
        },
    );
    let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    assert_eq!(g, loaded);
    assert_eq!(g.ships, ships);
    assert_eq!(g.empires[&g.player_empire].treasury, cash);
    assert_eq!(g.stars[&star].name, "Étoile 星");
    assert_eq!(g.colonies[&colony].name, "Étoile 星 Prime");
    assert!(g.colonies[&colony].establishment_notice);
    for state in [&mut g, &mut loaded] {
        run(state, PlayerCommand::AcknowledgeSettlement { colony });
        run(state, PlayerCommand::EndTurn);
    }
    assert_eq!(g, loaded);
    assert!(!g.colonies[&colony].establishment_notice);
    assert_ne!(g.missions.get(&ShipId(5)), Some(&target));
}

#[test]
fn owned_gate_endpoints_and_departed_jump_lane_use_the_selected_trip() {
    let c = pack();
    let mut g = GameState::new_campaign(
        c,
        config("small", 3, 7),
        Civilization::Advanced,
        ShipRules::Strategic,
    )
    .unwrap();
    let owner = g.player_empire();
    let fleet = g
        .fleets
        .values()
        .find(|f| f.owner == owner)
        .unwrap()
        .clone();
    let (speed, _) = g.fleet_stats(c, &fleet).unwrap();
    let target = g
        .stars
        .values()
        .filter(|s| {
            s.planets.len() >= 2
                && s.planets.iter().all(|p| g.planets[p].colony_id.is_none())
                && distance(fleet.position, s.position) > (speed + 3.) * PARSECS_TO_WORLD
                && !g.galaxy_events.wormholes.contains_key(&s.id)
        })
        .max_by(|a, b| {
            distance(a.position, fleet.position).total_cmp(&distance(b.position, fleet.position))
        })
        .unwrap()
        .clone();
    let pc = distance(fleet.position, target.position) / PARSECS_TO_WORLD;
    let ordinary = (pc / speed).ceil() as u32;
    let lane = (pc / (speed + 3.)).ceil() as u32;
    g.empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("jump_gate".into());
    let other = *g.empires.keys().find(|id| **id != owner).unwrap();
    g.outposts.insert(target.planets[0], other);
    assert_eq!(g.fleet_eta_turns(c, fleet.id, target.id), Some(ordinary));
    g.outposts.insert(target.planets[1], owner);
    let ship = fleet.ships[0];
    let subset = BTreeSet::from([ship]);
    assert_eq!(
        g.selected_course(c, owner, fleet.id, &subset, target.id),
        Ok(lane)
    );
    assert!(lane > 1 && lane < ordinary);
    let mut gates = g.clone();
    gates
        .empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("star_gate".into());
    assert_eq!(
        gates.selected_course(c, owner, fleet.id, &subset, target.id),
        Ok(1)
    );
    run(
        &mut gates,
        PlayerCommand::MoveFleet {
            fleet_id: fleet.id,
            destination: target.id,
        },
    );
    gates.advance_fleets(c, &mut vec![]).unwrap();
    assert_eq!(
        gates.fleets[&fleet.id].location,
        FleetLocation::Orbiting(target.id)
    );
    run(
        &mut g,
        PlayerCommand::MoveShips {
            fleet: fleet.id,
            ships: subset,
            destination: target.id,
        },
    );
    let moving = g.fleet_of(ship).unwrap().id;
    g.advance_fleets(c, &mut vec![]).unwrap();
    g.outposts.remove(&target.planets[1]);
    let mut loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    for remaining in (1..lane).rev() {
        assert_eq!(g.fleet_eta_turns(c, moving, target.id), Some(remaining));
        for game in [&mut g, &mut loaded] {
            game.advance_fleets(c, &mut vec![]).unwrap();
        }
        assert_eq!(loaded, g);
    }
    assert_eq!(
        g.fleets[&moving].location,
        FleetLocation::Orbiting(target.id)
    );
    assert!(!g.fleets[&moving].jump_lane);
    assert_eq!(g.fleets[&fleet.id].location, fleet.location);
}

#[test]
fn communications_cover_the_ship_position_and_preserve_sister_orders() {
    let (mut g, home, waypoint, _) = navigation_fixture();
    let owner = g.player_empire;
    let id = FleetId(0);
    let ship = g.fleets[&id].ships[0];
    let selected = BTreeSet::from([ship]);
    let send = |destination| PlayerCommand::MoveFleet {
        fleet_id: id,
        destination,
    };
    run(&mut g, send(waypoint));
    assert!(g.fleet_ready_for_course(pack(), &g.fleets[&id]));
    assert_eq!(g.selected_course(pack(), owner, id, &selected, home), Ok(0));
    run(&mut g, send(home));
    assert_eq!(g.fleets[&id].location, FleetLocation::Orbiting(home));
    run(&mut g, send(waypoint));
    run(&mut g, PlayerCommand::EndTurn);
    let next = PlayerCommand::MoveShips {
        fleet: id,
        ships: selected.clone(),
        destination: home,
    };
    rejected(&mut g, owner, next.clone(), CommandError::OutOfContact);
    assert!(!g.fleet_ready_for_course(pack(), &g.fleets[&id]));
    let start = g.stars[&home].position;
    for (tech, range) in [
        ("tachyon_communications", 2.),
        ("sub_space_communications", 5.),
    ] {
        g.empires
            .get_mut(&owner)
            .unwrap()
            .known_techs
            .insert(tech.into());
        g.fleets.get_mut(&id).unwrap().position =
            [start[0] + range * PARSECS_TO_WORLD + 1., start[1]];
        rejected(&mut g, owner, next.clone(), CommandError::OutOfContact);
        g.fleets.get_mut(&id).unwrap().position[0] -= 1.;
        for base in ["star_base", "battlestation", "star_fortress"] {
            g.colonies
                .get_mut(&ColonyId(0))
                .unwrap()
                .buildings
                .insert(base.into());
            assert!(
                g.selected_course(pack(), owner, id, &selected, home)
                    .is_ok()
            );
            g.colonies
                .get_mut(&ColonyId(0))
                .unwrap()
                .buildings
                .remove(base);
            rejected(&mut g, owner, next.clone(), CommandError::OutOfContact);
        }
    }
    g.empires
        .get_mut(&owner)
        .unwrap()
        .known_techs
        .insert("hyperspace_communications".into());
    assert!(g.fleet_ready_for_course(pack(), &g.fleets[&id]));
    assert_eq!(g.selected_course(pack(), owner, id, &selected, home), Ok(3));
    run(&mut g, next);
    let moved = g.fleet_of(ship).unwrap().id;
    assert_ne!(moved, id);
    assert_eq!(g.fleets[&id].position, g.fleets[&moved].position);
    assert_eq!(
        g.fleets[&id].location,
        FleetLocation::InTransit {
            origin: home,
            destination: waypoint
        }
    );
    let mut twin = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    for _ in 0..3 {
        assert_eq!(
            run(&mut g, PlayerCommand::EndTurn),
            run(&mut twin, PlayerCommand::EndTurn)
        );
    }
    assert_eq!(g, twin);
    assert_eq!(g.fleets[&moved].location, FleetLocation::Orbiting(home));
    assert_eq!(g.fleets[&id].location, FleetLocation::Orbiting(waypoint));
}

#[test]
fn completing_and_selling_an_interdictor_changes_a_foreign_approach() {
    let c = pack();
    let mut g = GameState::new_game(c, config("small", 2, 42)).unwrap();
    let owner = g.player_empire;
    let yard = g
        .colonies
        .values()
        .find(|col| col.owner == owner)
        .unwrap()
        .id;
    let target = g.colonies[&yard].star_id;
    let building = "warp_interdictor";
    let queue = PlayerCommand::SetBuildQueue {
        colony_id: yard,
        queue: vec![BuildItem::Building(building.into())],
    };
    rejected(
        &mut g,
        owner,
        queue.clone(),
        CommandError::MissingTech(building.into()),
    );
    let e = g.empires.get_mut(&owner).unwrap();
    e.research_fields
        .as_mut()
        .unwrap()
        .insert("electromagnetic_refraction".into());
    e.research_progress = 4000;
    run(
        &mut g,
        PlayerCommand::SelectResearch {
            tech_id: building.into(),
        },
    );
    run(&mut g, PlayerCommand::EndTurn);
    assert!(g.empires[&owner].known_techs.contains(building));
    g.colonies.get_mut(&yard).unwrap().production_stored = 300;
    run(&mut g, queue);
    let foreign = g.fleets.values().find(|f| f.owner != owner).unwrap().id;
    let fleet = g.fleets.get_mut(&foreign).unwrap();
    let origin = match fleet.location {
        FleetLocation::Orbiting(s) => s,
        FleetLocation::InTransit { origin, .. } => origin,
    };
    let pos = g.stars[&target].position;
    let sign = if pos[0] > 180. { -1. } else { 1. };
    fleet.position = [pos[0] + 180. * sign, pos[1]];
    fleet.location = FleetLocation::InTransit {
        origin,
        destination: target,
    };
    let before = g.fleets[&foreign].clone();
    assert_eq!(g.fleet_eta_turns(c, foreign, target), Some(2));
    g.resolve_economy(c, &mut vec![]).unwrap();
    assert!(g.colonies[&yard].buildings.contains(building));
    assert_eq!(g.fleets[&foreign], before);
    assert_eq!(g.fleet_eta_turns(c, foreign, target), Some(3));
    let mut open = g.clone();
    run(
        &mut open,
        PlayerCommand::Sell {
            colony_id: yard,
            building: building.into(),
        },
    );
    assert_eq!(open.fleet_eta_turns(c, foreign, target), Some(2));
    let mut own = before.clone();
    own.owner = owner;
    assert_eq!(g.travel_turns(&own, &g.stars[&target], 2.), 2);
    for remaining in (1..=3).rev() {
        assert_eq!(g.fleet_eta_turns(c, foreign, target), Some(remaining));
        g.advance_fleets(c, &mut vec![]).unwrap();
    }
    assert_eq!(g.fleets[&foreign].location, FleetLocation::Orbiting(target));
}

#[test]
fn a_remote_survey_does_not_supply_a_wormhole_route_or_make_contact() {
    let c = pack();
    let mut g = GameState::new_game(c, config("small", 2, 42)).unwrap();
    let human = g.player_empire();
    let rival = g.empires.keys().copied().find(|e| *e != human).unwrap();
    let home = *g.supply_stars(human).first().unwrap();
    let far = *g.supply_stars(rival).first().unwrap();
    let exit = g
        .stars
        .values()
        .find(|s| {
            s.id != home
                && s.id != far
                && !s.planets.is_empty()
                && !g.colonies.values().any(|col| col.star_id == s.id)
        })
        .unwrap()
        .id;
    // Distinct settlement ranges, with one end of the wormhole near the human home.
    for star in g.stars.values_mut() {
        star.position = [4000. + star.id.0 as f32 * 1000., 4000.];
    }
    g.stars.get_mut(&home).unwrap().position = [0., 0.];
    g.stars.get_mut(&exit).unwrap().position = [60., 0.];
    g.stars.get_mut(&far).unwrap().position = [900., 0.];
    g.galaxy_events.wormholes.clear();
    g.galaxy_events.wormholes.insert(exit, far);
    g.galaxy_events.wormholes.insert(far, exit);
    let planet = g.stars[&exit].planets[0];
    let survey = Survey {
        planet: g.planets[&planet].clone(),
        owner: None,
        outpost: false,
        turn: g.turn,
    };
    let e = g.empires.get_mut(&human).unwrap();
    e.surveys.insert(planet, survey);
    e.explored_stars.remove(&exit);
    g.empires
        .get_mut(&rival)
        .unwrap()
        .explored_stars
        .remove(&exit);
    assert!(g.charted(human, exit));
    assert!(!g.in_range(human, far, 6.));
    g.refresh_contacts(c);
    assert!(!g.empires[&human].visible_empires.contains(&rival));
    g.empires
        .get_mut(&human)
        .unwrap()
        .explored_stars
        .insert(exit);
    assert!(g.in_range(human, far, 6.));
    g.refresh_contacts(c);
    assert!(g.empires[&human].visible_empires.contains(&rival));
}

#[test]
fn galaxy_sky_round_trips_and_older_saves_get_a_stable_default() {
    let mut g = game();
    for sky in [
        GalaxySky::DustLane,
        GalaxySky::BrokenShell,
        GalaxySky::GlacialShoals,
        GalaxySky::TidalVeil,
        GalaxySky::CinderRift,
    ] {
        g.galaxy_sky = sky;
        let loaded = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        assert_eq!(loaded.galaxy_sky(), sky);
    }
    let mut old: serde_json::Value = serde_json::from_str(&g.save_to_json().unwrap()).unwrap();
    old["state"].as_object_mut().unwrap().remove("galaxy_sky");
    let loaded = GameState::load_from_json(&old.to_string()).unwrap();
    assert_eq!(loaded.galaxy_sky(), GalaxySky::DustLane);
}
