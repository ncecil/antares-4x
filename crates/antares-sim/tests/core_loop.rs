//! Exercise exactly the API available to an asset-free client.
use antares_sim::*;
use std::path::Path;

fn start(content: &ContentRegistry) -> GameState {
    GameState::new_game(
        content,
        GalaxyConfig {
            seed: 1545,
            size_id: "small".into(),
            empire_count: 4,
            player_race_id: "human".into(),
        },
    )
    .unwrap()
}

fn play_to_checkpoint(content: &ContentRegistry, game: &mut GameState) {
    let player = game.player_empire();
    let home = game
        .colonies()
        .values()
        .find(|c| c.owner == player)
        .unwrap();
    let (home_id, home_star) = (home.id, home.star_id);
    let starting_fleets = game.fleets().values().filter(|f| f.owner == player);
    let scout = starting_fleets
        .clone()
        .find(|f| f.ships.len() == 2)
        .unwrap()
        .id;
    let transport = starting_fleets
        .clone()
        .find(|f| f.ships.len() == 1)
        .unwrap()
        .id;
    let reachable =
        |f, star| star != home_star && game.is_star_in_fuel_range(content, player, f, star);
    let colony_star = game
        .stars()
        .values()
        .find(|s| {
            reachable(transport, s.id)
                && s.planets
                    .iter()
                    .all(|id| game.planets()[id].colony_id.is_none())
        })
        .unwrap();
    let planet_id = colony_star.planets[0];
    let colony_dest = colony_star.id;
    let scout_dest = *game
        .stars()
        .keys()
        .find(|&&id| id != colony_dest && reachable(scout, id))
        .unwrap();
    for cmd in [
        PlayerCommand::MoveFleet {
            fleet_id: scout,
            destination: scout_dest,
        },
        PlayerCommand::MoveFleet {
            fleet_id: transport,
            destination: colony_dest,
        },
        PlayerCommand::SetPopulationJobs {
            colony_id: home_id,
            farmers: 4,
            workers: 0,
            scientists: 4,
        },
        PlayerCommand::SelectResearch {
            tech_id: "automated_factories".into(),
        },
    ] {
        game.apply_command(content, player, cmd).unwrap();
    }

    let mut history = vec![];
    let mut started_construction = false;
    for _ in 0..60 {
        if game
            .fleets()
            .get(&transport)
            .is_some_and(|f| f.location == FleetLocation::Orbiting(colony_dest))
        {
            history.extend(
                game.apply_command(
                    content,
                    player,
                    PlayerCommand::ColonizePlanet {
                        fleet_id: transport,
                        planet_id,
                    },
                )
                .unwrap(),
            );
        }
        if !started_construction
            && game.empires()[&player]
                .known_techs
                .contains("automated_factories")
        {
            started_construction = true;
            for cmd in [
                PlayerCommand::SetBuildQueue {
                    colony_id: home_id,
                    queue: vec![
                        BuildItem::Building("automated_factory".into()),
                        BuildItem::Ship("scout".into()),
                    ],
                },
                PlayerCommand::SetPopulationJobs {
                    colony_id: home_id,
                    farmers: 4,
                    workers: 3,
                    scientists: 1,
                },
                PlayerCommand::SelectResearch {
                    tech_id: "fusion_drives".into(),
                },
            ] {
                game.apply_command(content, player, cmd).unwrap();
            }
        }
        let ready = started_construction && game.colonies()[&home_id].build_queue.is_empty();
        if ready {
            // Leave a fleet between stars and a ship partially funded at the checkpoint.
            let dest = *game
                .stars()
                .keys()
                .find(|&&s| {
                    game.is_star_in_fuel_range(content, player, scout, s)
                        && game.fleet_eta_turns(content, scout, s).unwrap() > 1
                })
                .unwrap();
            game.apply_command(
                content,
                player,
                PlayerCommand::MoveFleet {
                    fleet_id: scout,
                    destination: dest,
                },
            )
            .unwrap();
            game.apply_command(
                content,
                player,
                PlayerCommand::SetBuildQueue {
                    colony_id: home_id,
                    queue: vec![BuildItem::Ship("colony_ship".into())],
                },
            )
            .unwrap();
        }
        history.extend(
            game.apply_command(content, player, PlayerCommand::EndTurn)
                .unwrap(),
        );
        if ready {
            break;
        }
    }
    assert_eq!(
        game.colonies()
            .values()
            .filter(|c| c.owner == player)
            .count(),
        2
    );
    assert!(history.contains(&TurnEvent::StarExplored {
        empire: player,
        star_id: scout_dest
    }));
    assert!(
        history.iter().any(
            |e| matches!(e, TurnEvent::ColonyFounded { star_id, .. } if *star_id == colony_dest)
        )
    );
    assert!(history.iter().any(|e| matches!(e, TurnEvent::TechResearched { empire, tech_id } if *empire == player && tech_id == "automated_factories")));
    assert!(
        game.colonies()[&home_id]
            .buildings
            .contains("automated_factory")
    );
    assert!(history.iter().any(|e| matches!(e, TurnEvent::ShipBuilt { star_id, hull_id, .. } if *star_id == home_star && hull_id == "scout")));
    assert!(matches!(
        game.fleets()[&scout].location,
        FleetLocation::InTransit { .. }
    ));
    let colony = &game.colonies()[&home_id];
    assert_eq!(colony.build_queue, [BuildItem::Ship("colony_ship".into())]);
    assert!(colony.production_stored > 0);
}

#[test]
fn deterministic_campaign_save_load_after_research_and_construction() {
    let content =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
            .unwrap();
    let mut uninterrupted = start(&content);
    let mut checkpoint = start(&content);
    play_to_checkpoint(&content, &mut uninterrupted);
    play_to_checkpoint(&content, &mut checkpoint);
    let checkpoint_turn = checkpoint.turn();
    let mut resumed = GameState::load_from_json(&checkpoint.save_to_json().unwrap()).unwrap();
    assert_eq!(resumed, uninterrupted);
    for _ in 0..5 {
        let next = |game: &mut GameState| {
            game.apply_command(&content, game.player_empire(), PlayerCommand::EndTurn)
                .unwrap()
        };
        assert_eq!(next(&mut resumed), next(&mut uninterrupted));
        assert_eq!(resumed, uninterrupted);
    }
    assert_eq!(resumed.turn(), checkpoint_turn + 5);
    assert_eq!(
        resumed.save_to_json().unwrap(),
        uninterrupted.save_to_json().unwrap()
    );
}
