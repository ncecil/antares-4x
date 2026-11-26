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

// The exploratory fleet can meet a rival on the way. Decline an optional fight
// and finish the same strategic turn before issuing another colony order.
fn peaceful_turn(game: &mut GameState, c: &ContentRegistry) -> Vec<TurnEvent> {
    let owner = game.player_empire();
    let mut events = game
        .apply_command(c, owner, PlayerCommand::EndTurn)
        .unwrap();
    while let Some(Encounter::Targets(targets)) = game.encounter() {
        let target = targets[0];
        events.extend(
            game.apply_command(
                c,
                owner,
                PlayerCommand::DecideBattle {
                    target,
                    engage: false,
                },
            )
            .unwrap(),
        );
    }
    events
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
    let reachable = |f, star| {
        star != home_star
            && game
                .selected_course(
                    content,
                    player,
                    f,
                    &game.fleets()[&f].ships.iter().copied().collect(),
                    star,
                )
                .is_ok()
    };
    let colony_star = game
        .stars()
        .values()
        .find(|s| {
            reachable(transport, s.id)
                && game.guarded_by(s.id).is_none()
                && s.planets
                    .iter()
                    .any(|id| game.planets()[id].body == Body::Planet)
                && s.planets
                    .iter()
                    .all(|id| game.planets()[id].colony_id.is_none())
        })
        .unwrap();
    let planet_id = *colony_star
        .planets
        .iter()
        .find(|id| game.planets()[id].body == Body::Planet)
        .unwrap();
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
            tech_id: "reinforced_hull".into(),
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
        let empire = &game.empires()[&player];
        if empire.active_research.is_none()
            && empire.known_techs.contains("reinforced_hull")
            && !empire.known_techs.contains("automated_factories")
        {
            game.apply_command(
                content,
                player,
                PlayerCommand::SelectResearch {
                    tech_id: "automated_factories".into(),
                },
            )
            .unwrap();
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
                    workers: game.colonies()[&home_id].population() - 5,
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
                    game.selected_course(
                        content,
                        player,
                        scout,
                        &game.fleets()[&scout].ships.iter().copied().collect(),
                        s,
                    )
                    .is_ok_and(|turns| turns > 1)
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
        history.extend(peaceful_turn(game, content));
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
    assert!(
        matches!(colony.build_queue.as_slice(),[BuildItem::Reserved(r)] if r.hull=="colony_ship" && r.price==500)
    );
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
        let next = |game: &mut GameState| peaceful_turn(game, &content);
        assert_eq!(next(&mut resumed), next(&mut uninterrupted));
        assert_eq!(resumed, uninterrupted);
    }
    assert_eq!(resumed.turn(), checkpoint_turn + 5);
    assert_eq!(
        resumed.save_to_json().unwrap(),
        uninterrupted.save_to_json().unwrap()
    );
}

#[test]
fn fresh_survey_settlement_and_first_turn_by_species() {
    let c = ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
        .unwrap();
    for (race, seed, star, orbit, demand, industry, limit, people) in [
        ("human", 2, 19, 1, 4, 0, 6, 4),
        ("silicoid", 1, 5, 0, 0, 0, 3, 1),
        ("meklar", 1, 5, 0, 1, 1, 1, 1),
        ("trilarian", 13, 17, 3, 1, 0, 20, 1),
    ] {
        let mut g = GameState::found_empire(
            &c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 4,
                player_race_id: race.into(),
            },
            Civilization::Average,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )
        .unwrap();
        let owner = g.player_empire();
        let dest = StarId(star);
        let fleet = FleetId(1);
        let cmd = |g: &mut GameState, cmd| g.apply_command(&c, owner, cmd).unwrap();
        cmd(
            &mut g,
            PlayerCommand::MoveFleet {
                fleet_id: fleet,
                destination: dest,
            },
        );
        while g.fleets()[&fleet].location != FleetLocation::Orbiting(dest) {
            cmd(&mut g, PlayerCommand::EndTurn);
        }
        assert!(g.empires()[&owner].explored_stars.contains(&dest));
        let planet = g.stars()[&dest].planets[orbit];
        if race == "trilarian" {
            assert_eq!(
                g.species_limit(
                    &c,
                    &g.planets()[&planet],
                    owner,
                    &Species::Stock("human".into())
                )
                .unwrap(),
                5
            );
        }
        let mut resumed = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
        for order in [
            PlayerCommand::ColonizePlanet {
                fleet_id: fleet,
                planet_id: planet,
            },
            PlayerCommand::EndTurn,
        ] {
            assert_eq!(cmd(&mut g, order.clone()), cmd(&mut resumed, order));
            assert_eq!(g.save_to_json().unwrap(), resumed.save_to_json().unwrap());
            let colony = &g.colonies()[&g.planets()[&planet].colony_id.unwrap()];
            let y = g.colony_yields(&c, colony.id).unwrap();
            assert_eq!(
                (
                    y.food_demand,
                    y.industry_demand,
                    y.max_population,
                    colony.population()
                ),
                (demand, industry, limit, people),
                "{race}"
            );
            if race == "human" {
                assert_eq!(colony.farmers(), 4);
                assert_eq!(colony.residents.iter().filter(|r|r.species==Species::Native && r.specialty==Some(Job::Farmer)).count(),3);
                assert_eq!(y.food_produced, 14);
            }
        }
    }
}
