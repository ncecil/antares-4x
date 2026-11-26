use super::*;

fn campaign(c: &ContentRegistry, age: Civilization, size: &str, empires: usize) -> GameState {
    GameState::new_campaign(
        c,
        GalaxyConfig {
            seed: 209,
            size_id: size.into(),
            empire_count: empires,
            player_race_id: "human".into(),
        },
        age,
        ShipRules::Strategic,
    )
    .unwrap()
}
fn status(g: &mut GameState, n: u32, a: EmpireId, service: Service) {
    let officer = g.officers.people.get_mut(&LeaderId(n)).unwrap();
    officer.owner = Some(a);
    officer.service = service;
    g.officers.employees.take();
}
fn command(
    g: &mut GameState,
    c: &ContentRegistry,
    a: EmpireId,
    n: u32,
    order: OfficerOrder,
) -> Result<Vec<TurnEvent>, CommandError> {
    g.apply_command(
        c,
        a,
        PlayerCommand::Officer {
            id: LeaderId(n),
            order,
        },
    )
}
#[test]
fn payroll_limits_and_ai_reserve() {
    let c = ContentRegistry::vanilla().unwrap();
    let mut g = campaign(&c, Civilization::Average, "small", 3);
    let [a, b] = [EmpireId(0), EmpireId(1)];
    status(&mut g, 0, b, Service::Visiting);
    let (fee, salary) = g.officer_terms(&c, b, LeaderId(0)).unwrap();
    for (reserve, hired) in [(50, false), (51, true)] {
        let mut ai = g.clone();
        ai.empires.get_mut(&b).unwrap().treasury = fee + reserve;
        ai.ai_officers(&c, b).unwrap();
        assert_eq!(ai.officers()[&LeaderId(0)].service.hired(), hired);
        assert_eq!(
            ai.empires[&b].treasury,
            if hired { reserve } else { fee + reserve }
        );
        assert_eq!(ai.officer_pay(&c, b), if hired { salary } else { 0 });
    }
    status(&mut g, 0, a, Service::Visiting);
    g.empires.get_mut(&a).unwrap().treasury = fee - 1;
    let poor = g.clone();
    assert!(command(&mut g, &c, a, 0, OfficerOrder::Hire).is_err());
    assert_eq!(poor, g);
    g.empires.get_mut(&a).unwrap().treasury = fee;
    for n in [2, 3, 5, 7] {
        status(&mut g, n, a, Service::Reserve);
    }
    let full = g.clone();
    assert!(command(&mut g, &c, a, 0, OfficerOrder::Hire).is_err());
    assert_eq!(full, g);
    command(&mut g, &c, a, 7, OfficerOrder::Dismiss).unwrap();
    command(&mut g, &c, a, 0, OfficerOrder::Hire).unwrap();
    assert_eq!(g.empires[&a].treasury, 0);
    let signed = g.clone();
    assert!(command(&mut g, &c, a, 0, OfficerOrder::Hire).is_err());
    assert_eq!(signed, g);
}
#[test]
fn waiting_replay_promotion_and_private_reports() {
    let c = ContentRegistry::vanilla().unwrap();
    let mut g = campaign(&c, Civilization::Average, "small", 3);
    let a = g.player_empire();
    status(&mut g, 0, a, Service::Visiting);
    command(&mut g, &c, a, 0, OfficerOrder::Defer).unwrap();
    status(&mut g, 10, a, Service::Reserve);
    g.officers.people.get_mut(&LeaderId(10)).unwrap().xp = 59;
    let mut restored = GameState::load_from_json(&g.save_to_json().unwrap()).unwrap();
    for age in 1..=30 {
        let mut events = vec![];
        g.advance_officers(&c, &mut events).unwrap();
        let mut replay = vec![];
        restored.advance_officers(&c, &mut replay).unwrap();
        assert_eq!(g, restored);
        assert_eq!(events, replay);
        if age == 1 {
            let promotion = events
                .iter()
                .find(|e| {
                    matches!(
                        e,
                        TurnEvent::Officer {
                            id: LeaderId(10),
                            ..
                        }
                    )
                })
                .unwrap();
            assert!(Report::from_event(&g, &c, a, promotion).is_some());
            assert!(Report::from_event(&g, &c, EmpireId(1), promotion).is_none());
            assert_eq!(g.officer_rank(&c, &g.officers()[&LeaderId(10)]), 2);
        }
        let o = &g.officers()[&LeaderId(0)];
        if age == 30 {
            assert_eq!((o.owner, o.service, o.xp), (None, Service::Free, 60));
        } else {
            assert_eq!(o.service, Service::Waiting(age));
        }
    }
}
#[test]
fn general_skills_and_lost_posts() {
    let c = ContentRegistry::vanilla().unwrap();
    let mut g = campaign(&c, Civilization::Average, "small", 3);
    let a = g.player_empire();
    for n in [12, 18] {
        status(&mut g, n, a, Service::Reserve);
    }
    assert_eq!(g.empire_skill(&c, a, 6, false), 60);
    assert_eq!(g.officer_wealth(a), 20);
    let site = g.officer_sites(a, Profession::Administrator)[0];
    command(&mut g, &c, a, 12, OfficerOrder::Post(site)).unwrap();
    assert_eq!(
        g.officers()[&LeaderId(12)].service,
        Service::Posted { post: site, eta: 0 }
    );
    let OfficerPost::System(star) = site else {
        unreachable!()
    };
    g.vacate_system(a, star);
    assert_eq!(g.officers()[&LeaderId(12)].service, Service::Reserve);
    let ship = g.officer_sites(a, Profession::Captain)[0];
    let OfficerPost::Ship(id) = ship else {
        unreachable!()
    };
    status(&mut g, 0, a, Service::Posted { post: ship, eta: 0 });
    assert_eq!(g.ship_officer_bonus(&c, id).0, 5);
    g.ships.remove(&id);
    let mut traveling = g.clone();
    status(&mut traveling, 0, a, Service::Posted { post: ship, eta: 1 });
    for (game, expected) in [(&mut g, Service::Lost), (&mut traveling, Service::Reserve)] {
        game.reconcile_officers();
        assert_eq!(game.officers()[&LeaderId(0)].service, expected);
        assert_eq!(game.ship_officer_bonus(&c, id), (0, 0));
    }
}
#[test]
fn advanced_offers_scale_with_the_number_of_empires() {
    let c = ContentRegistry::vanilla().unwrap();
    let g = campaign(&c, Civilization::Advanced, "huge", 16);
    for e in g.empires.values() {
        let count = g
            .officers()
            .values()
            .filter(|o| o.owner == Some(e.id) && o.service == Service::Waiting(0))
            .count();
        assert_eq!(
            count,
            if e.race(&c).trait_levels[19] > 0 {
                1
            } else {
                2
            }
        );
    }
    assert!(
        g.officers()
            .values()
            .filter(|o| o.owner.is_some())
            .all(|o| c.officers.template(o.id).unwrap().visit)
    );
    let saved = g.save_to_json().unwrap();
    assert_eq!(g, GameState::load_from_json(&saved).unwrap());
}

#[test]
fn hire_grants_ordered_applications_government_and_instant_surveys() {
    let c = ContentRegistry::vanilla().unwrap();
    let mut g = campaign(&c, Civilization::Average, "small", 3);
    let a = g.player_empire();
    g.empires.get_mut(&a).unwrap().treasury = 10000;
    let app = |n| {
        c.techs
            .values()
            .find(|t| t.application == Some(n))
            .unwrap()
            .id
            .clone()
    };
    let gifts = [app(155), app(21)];
    status(&mut g, 43, a, Service::Visiting);
    command(&mut g, &c, a, 43, OfficerOrder::Hire).unwrap();
    for gift in gifts {
        assert!(g.empires[&a].known_techs.contains(&gift));
    }
    status(&mut g, 47, a, Service::Visiting);
    command(&mut g, &c, a, 47, OfficerOrder::Hire).unwrap();
    assert!(g.empires[&a].known_techs.contains("federation"));
    let lore = g
        .officers()
        .values()
        .find(|o| o.profession == Profession::Captain && grade(o.specialty, 4).is_some())
        .unwrap()
        .id;
    assert!(g.stars.keys().any(|s| !g.charted(a, *s)));
    status(&mut g, lore.0, a, Service::Visiting);
    command(&mut g, &c, a, lore.0, OfficerOrder::Hire).unwrap();
    assert!(g.planets.keys().all(|p| g.planet_survey(a, *p).is_some()));
}

#[test]
fn captain_retreat_capture_and_survival_pods() {
    let c = ContentRegistry::vanilla().unwrap();
    let mut g = campaign(&c, Civilization::Average, "small", 3);
    let a = g.player_empire();
    let sites = g.officer_sites(a, Profession::Captain);
    let (OfficerPost::Ship(first), OfficerPost::Ship(second)) = (sites[0], sites[1]) else {
        unreachable!()
    };
    let fleet = g.fleet_of(first).unwrap();
    let FleetLocation::Orbiting(star) = fleet.location else {
        unreachable!()
    };
    let target = BattleTarget {
        fleet: fleet.id,
        attacker: a,
        defender: EmpireId(1),
        star,
        planet: None,
    };
    status(
        &mut g,
        0,
        a,
        Service::Posted {
            post: sites[0],
            eta: 0,
        },
    );
    g.empires
        .get_mut(&a)
        .unwrap()
        .known_techs
        .insert("survival_pods".into());
    let outcome = |id, fate| ShipOutcome {
        hull_id: None,
        id,
        name: String::new(),
        owner: a,
        fate,
        captured_from: None,
        armor_damage: 0,
        structure_damage: 0,
    };
    let mut report = BattleReport {
        mutual_elimination: false,
        surface_losses: Default::default(),
        target,
        attacker_won: false,
        rounds: 2,
        ships: vec![
            outcome(first, ShipFate::Retreated(star)),
            outcome(second, ShipFate::Retreated(star)),
        ],
        lost_buildings: vec![],
    };
    g.battle_officers(&c, &report, Some(3));
    assert_eq!(
        g.officers()[&LeaderId(0)].service,
        Service::Posted {
            post: sites[0],
            eta: 0
        }
    );
    let mut captured = g.clone();
    report.ships[0].captured_from = Some(a);
    report.ships[0].owner = target.defender;
    captured.battle_officers(&c, &report, Some(3));
    assert_eq!(captured.officers()[&LeaderId(0)].service, Service::Lost);
    report.ships[0] = outcome(first, ShipFate::Destroyed);
    g.take_ship(first);
    g.battle_officers(&c, &report, Some(3));
    assert_eq!(
        g.officers()[&LeaderId(0)].service,
        Service::Posted {
            post: sites[1],
            eta: 0
        }
    );
}

#[test]
fn replacement_validates_the_incumbent_before_either_officer_moves() {
    let c = ContentRegistry::vanilla().unwrap();
    let mut g = campaign(&c, Civilization::Average, "small", 3);
    let a = g.player_empire();
    let post = g.officer_sites(a, Profession::Administrator)[0];
    status(&mut g, 1, a, Service::Posted { post, eta: 0 });
    status(&mut g, 4, a, Service::Reserve);
    assert_eq!(
        g.posting_quote(a, LeaderId(4), post).unwrap(),
        (0, Some(LeaderId(1)))
    );
    let before = g.clone();
    assert!(
        command(
            &mut g,
            &c,
            a,
            4,
            OfficerOrder::Replace {
                post,
                incumbent: LeaderId(6)
            }
        )
        .is_err()
    );
    assert_eq!(g, before);
    command(
        &mut g,
        &c,
        a,
        4,
        OfficerOrder::Replace {
            post,
            incumbent: LeaderId(1),
        },
    )
    .unwrap();
    assert_eq!(g.officers()[&LeaderId(1)].service, Service::Reserve);
    assert_eq!(
        g.officers()[&LeaderId(4)].service,
        Service::Posted { post, eta: 0 }
    );
    assert_eq!(
        g,
        GameState::load_from_json(&g.save_to_json().unwrap()).unwrap()
    );
}

#[test]
fn original_offer_checks_preserve_candidate_and_random_state() {
    // Recovered two-player offers-1, offers-2 and offers-3. At date 35005
    // the gate is 6% and the candidate pool contains physical IDs 0 through 12.
    let c = ContentRegistry::vanilla().unwrap();
    let mut base = campaign(&c, Civilization::Average, "small", 2);
    for e in base.empires.values_mut() {
        e.race_id = "alkari".into();
    }
    for (turn, seed, expected, end) in [
        (5, 0, None, 0),
        (6, 0, Some(LeaderId(10)), 0xa70427df),
        (6, 1, None, 0x967eb0e7),
    ] {
        let mut g = base.clone();
        g.turn = turn;
        let mut rng = OfficerRandom::Classic(crate::galaxy::MapRandom(seed));
        for e in [EmpireId(0), EmpireId(1)] {
            g.offer_visit(&c, e, &mut rng, &mut Vec::new());
        }
        assert_eq!(
            g.officers
                .people
                .values()
                .find(|o| o.service == Service::Visiting)
                .map(|o| o.id),
            expected
        );
        assert_eq!(rng, OfficerRandom::Classic(crate::galaxy::MapRandom(end)));
    }
}
