use super::*;
use std::path::Path;
fn scene() -> (GameState, ContentRegistry, TacticalBattle) {
    let c = ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
        .unwrap();
    let mut g = GameState::found_empire(
        &c,
        GalaxyConfig {
            seed: 6,
            size_id: "small".into(),
            player_race_id: "human".into(),
            empire_count: 2,
        },
        Civilization::Advanced,
        ShipRules::Tactical,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let f = FleetId(1);
    let star = StarId(13);
    g.apply_command(
        &c,
        g.player_empire,
        PlayerCommand::MoveFleet {
            fleet_id: f,
            destination: star,
        },
    )
    .unwrap();
    while g.encounter().is_none() {
        g.apply_command(&c, g.player_empire, PlayerCommand::EndTurn)
            .unwrap();
    }
    let Some(Encounter::Targets(targets)) = g.encounter() else {
        panic!()
    };
    let t = targets[0];
    g.apply_command(
        &c,
        g.player_empire,
        PlayerCommand::DecideBattle {
            target: t,
            engage: true,
        },
    )
    .unwrap();
    let Some(Encounter::Tactical(b)) = g.encounter() else {
        panic!()
    };
    let battle = (**b).clone();
    (g, c, battle)
}
#[test]
fn planet_fights_with_its_installed_banks_and_returns_only_its_losses() {
    let (mut game, content, original) = scene();
    let target = original.target;
    let colony = game.planets[&target.planet.unwrap()].colony_id.unwrap();
    let buildings = &mut game.colonies.get_mut(&colony).unwrap().buildings;
    buildings.extend(["missile_base", "ground_batteries", "fighter_garrison"].map(str::to_owned));
    let mut battle = TacticalBattle::deploy(&game, &content, target, false).unwrap();
    let id = battle.ships.iter().find(|s| s.ship.surface()).unwrap().id;
    let planet = battle.ships[id.0].systems.planet.as_ref().unwrap();
    assert!(planet.batteries.len() >= 3);
    assert!(
        planet
            .batteries
            .iter()
            .all(|battery| !battery.banks.is_empty()
                && battery.banks.end <= battle.ships[id.0].banks.len())
    );
    let durable = planet.durability;
    battle.hit_planet(
        &mut SimRng::new(7),
        id,
        durable + battle.ships[id.0].absorption + 1,
        0,
    );
    let defenses = battle.ships[id.0].systems.planet.as_ref().unwrap();
    let lost = defenses
        .batteries
        .iter()
        .filter(|b| b.lost)
        .collect::<Vec<_>>();
    assert_eq!(lost.len(), 1);
    assert!(
        battle.ships[id.0].banks[lost[0].banks.clone()]
            .iter()
            .all(|b| b.working == 0)
    );
    let report = game
        .tactical_return(&content, &battle, TacticalOutcome::Victory(target.defender))
        .unwrap();
    assert_eq!(report.lost_buildings, [lost[0].building.clone()]);
    assert!(
        defenses
            .batteries
            .iter()
            .all(|b| game.colonies[&colony].buildings.contains(&b.building) != b.lost)
    );
}
#[test]
fn a_mutual_elimination_does_not_grant_a_victor() {
    let (mut game, content, mut battle) = scene();
    for ship in &mut battle.ships {
        ship.status = TacticalStatus::Destroyed;
    }
    assert_eq!(battle.winner(), Some(TacticalOutcome::MutualElimination));
    let report = game
        .tactical_return(&content, &battle, battle.winner().unwrap())
        .unwrap();
    assert!(report.mutual_elimination && !report.attacker_won);
    assert!(
        report
            .ships
            .iter()
            .all(|ship| ship.fate != ShipFate::Holding)
    );
}
#[test]
fn scout_activation_and_weapon_geometry_follow_the_reference() {
    let (_, c, mut battle) = scene();
    let id = battle.active().unwrap().id;
    let s = &mut battle.ships[id.0];
    s.hull = 0;
    s.facing = 0;
    s.position = [25, 34];
    s.speed = 10;
    s.movement = 10;
    s.engines = s.engines_max;
    s.specials.clear();
    let mut rng = SimRng::new(17);
    assert_eq!(battle.move_cost(&battle.ships[id.0], [29, 32]), Some(7));
    battle
        .act(&c, &mut rng, id, Maneuver::Move([29, 32]))
        .unwrap();
    assert_eq!(
        (battle.ships[id.0].facing, battle.ships[id.0].movement),
        (15, 3)
    );
    battle
        .act(&c, &mut rng, id, Maneuver::Face([35, 32]))
        .unwrap();
    assert_eq!(
        (battle.ships[id.0].facing, battle.ships[id.0].movement),
        (0, 1)
    );
    let mut target = battle.ships[id.0].clone();
    target.position = [53, 32];
    assert_eq!(battle.ships[id.0].weapon_range(&target), 8);
    target.position[0] += 1;
    assert_eq!(battle.ships[id.0].weapon_range(&target), 9);
    target.hull = 3;
    target.position = [25, 29];
    assert!(target.occupies([27, 31]));
    assert_eq!(target.weapon_range(&battle.ships[id.0]), 1);
    let scout = &battle.ships[id.0];
    assert_eq!(scout.face_hit([129, 132]), 0);
    assert_eq!(scout.face_hit([126, 132]), 1);
    let blocked = BattleId(if id.0 == 0 { 1 } else { 0 });
    battle.ships[blocked.0].hull = 3;
    battle.ships[blocked.0].position = [40, 20];
    let mut large = battle.ships[id.0].clone();
    large.hull = 3;
    assert!(!battle.fits(&large, [38, 19]));
    assert!(battle.fits(&large, [37, 19]));
}

#[test]
fn an_unspent_friendly_can_be_reselected_before_the_enemy_pass() {
    let (_, c, mut b) = scene();
    let first = b.active().unwrap().id;
    let owner = b.ships[first.0].owner;
    let second = *b.order.get(1).unwrap();
    assert_eq!(b.ships[second.0].owner, owner);
    let points = b.ships[first.0].movement;
    let mut rng = SimRng::new(59);
    b.act(&c, &mut rng, first, Maneuver::Wait).unwrap();
    assert_eq!(b.active().unwrap().id, second);
    b.act(&c, &mut rng, second, Maneuver::Select(first))
        .unwrap();
    b.act(&c, &mut rng, first, Maneuver::CycleBank(0)).unwrap();
    b.act(&c, &mut rng, first, Maneuver::CycleBank(0)).unwrap();
    assert_eq!(b.ships[first.0].banks[0].selection, BankSelection::Off);
    assert_eq!(b.ships[first.0].movement, points);
    let mut loaded: TacticalBattle =
        serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    let mut replay = rng;
    b.act(&c, &mut rng, first, Maneuver::EndTurn).unwrap();
    loaded
        .act(&c, &mut replay, first, Maneuver::EndTurn)
        .unwrap();
    assert_eq!(rng, replay);
    assert_eq!(b, loaded);
    assert_ne!(b.active().unwrap().owner, owner);
    b.begin_pass(false);
    assert_eq!(b.ships[first.0].banks[0].selection, BankSelection::Off);
}
#[test]
fn extended_arcs_cover_both_flanks_and_preserve_the_blind_side() {
    let (_, c, mut battle) = scene();
    let source = BattleId(0);
    let target = BattleId(1);
    battle.ships[1].owner = battle.target.defender;
    battle.ships[0].facing = 0;
    battle.ships[0].position = [5, 5];
    battle.ships[0].banks = vec![TacticalBank {
        fit: WeaponBank::standard(weapon(&c, "laser_cannon").unwrap(), 1),
        working: 1,
        selection: BankSelection::Ready,
        ready: true,
        ammunition: 0,
        deployed: 0,
        repeated: false,
        recharge: 0,
    }];
    for (arc, expected) in [
        (
            FiringArc::ForwardExtended,
            [true, true, true, false, false, false, true, true],
        ),
        (
            FiringArc::AftExtended,
            [false, false, true, true, true, true, true, false],
        ),
    ] {
        battle.ships[0].banks[0].fit.arc = arc;
        for ([dx, dy], inside) in DIRECTIONS.into_iter().zip(expected) {
            battle.ships[1].position = [5 + dx, 5 + dy];
            assert_eq!(
                battle.inspect_fire(&c, source, 0, target).is_ok(),
                inside,
                "{arc:?} at ({dx}, {dy})"
            );
        }
    }
}
#[test]
fn initiative_wait_time_warp_and_damage_to_one_shield_face() {
    let (_, c, mut b) = scene();
    b.ships.truncate(2);
    b.ships[1].owner = b.target.defender;
    b.ships[0].speed = 12;
    b.ships[0].offense = 30;
    b.ships[1].speed = 8;
    b.ships[1].offense = 60;
    b.ships[0].specials.push("time_warp_facilitator".into());
    assert_eq!((b.ships[0].initiative(), b.ships[1].initiative()), (15, 14));
    b.initiative = true;
    b.begin_pass(false);
    let mut rng = SimRng::new(100);
    b.act(&c, &mut rng, BattleId(0), Maneuver::Wait).unwrap();
    assert_eq!(b.active().unwrap().id, BattleId(1));
    b.act(&c, &mut rng, BattleId(1), Maneuver::Done).unwrap();
    b.act(&c, &mut rng, BattleId(0), Maneuver::Done).unwrap();
    assert!(b.extra);
    assert_eq!(b.order, [BattleId(0)]);
    let s = &mut b.ships[1];
    s.position = [5, 6];
    s.facing = 0;
    s.shields = [4; 4];
    s.absorption = 1;
    b.strike(&mut rng, BattleId(1), [8, 6], 3, 0, 0);
    assert_eq!(b.ships[1].shields, [2, 4, 4, 4]);
    b.ships[1].facing = 4;
    b.strike(&mut rng, BattleId(1), [8, 6], 3, 0, 0);
    assert_eq!(b.ships[1].shields, [2, 4, 4, 2]);
}
#[test]
fn invalid_orders_are_atomic_and_saved_ordnance_reaches_the_same_target() {
    let (mut g, c, b) = scene();
    let id = b.active().unwrap().id;
    let initial = g.clone();
    assert!(
        g.apply_command(
            &c,
            g.player_empire,
            PlayerCommand::Tactical(TacticalCommand::Order {
                ship: id,
                action: Maneuver::Fire {
                    banks: vec![0],
                    target: id
                }
            })
        )
        .is_err()
    );
    assert_eq!(g, initial);
    let mut b = b;
    let enemy = b
        .ships
        .iter()
        .position(|s| s.owner != b.target.attacker)
        .unwrap();
    let enemy = BattleId(enemy);
    let w = weapon(&c, "nuclear_missile").unwrap();
    b.ships[0].banks = vec![TacticalBank {
        fit: WeaponBank::standard(w, 2),
        working: 2,
        ammunition: 2,
        selection: BankSelection::Ready,
        ready: true,
        deployed: 0,
        repeated: false,
        recharge: 0,
    }];
    let from = b.ships[0].position;
    b.ships[enemy.0].position = [from[0] + 3, from[1]];
    b.ships[enemy.0].facing = 8;
    b.ships[enemy.0].ecm = 0;
    b.ships[enemy.0].absorption = 1;
    b.ships[enemy.0].shields = [20; 4];
    let mut rng = SimRng::new(42);
    b.act(
        &c,
        &mut rng,
        id,
        Maneuver::Fire {
            banks: vec![0],
            target: enemy,
        },
    )
    .unwrap();
    assert_eq!(b.projectiles.len(), 1);
    assert_eq!(b.ships[0].banks[0].ammunition, 1);
    let mut loaded: TacticalBattle =
        serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    let mut replay_rng = rng;
    b.fly_projectiles(&c, &mut rng).unwrap();
    loaded.fly_projectiles(&c, &mut replay_rng).unwrap();
    assert_eq!(b, loaded);
    assert_eq!(rng, replay_rng);
    assert_eq!(b.ships[enemy.0].shields, [6, 20, 20, 20]);
    let impact = b.effects.back().unwrap();
    assert!(impact.hits.is_some_and(|hits| hits > 0));
    assert!(impact.text.contains("front shield 20 → 6"));
    assert!(b.projectiles.is_empty());
    assert_eq!(b.pilot(&c), loaded.pilot(&c));
    assert_eq!(b.active(), loaded.active());
}
#[test]
fn a_reserved_bank_reacts_once_and_a_torpedo_skips_one_round() {
    let (_, c, mut b) = scene();
    b.ships.truncate(2);
    b.ships[1].owner = b.target.defender;
    b.ships[0].position = [2, 2];
    b.ships[1].position = [6, 2];
    b.ships[1].facing = 8;
    let bank = |key| TacticalBank {
        fit: WeaponBank::standard(weapon(&c, key).unwrap(), 1),
        working: 1,
        ammunition: 1,
        selection: BankSelection::Ready,
        ready: true,
        deployed: 0,
        repeated: false,
        recharge: 0,
    };
    b.ships[0].banks = vec![bank("laser_cannon")];
    b.ships[1].banks = vec![bank("anti_matter_torpedoes")];
    b.begin_pass(false);
    let mut rng = SimRng::new(19);
    let a = BattleId(0);
    let d = BattleId(1);
    b.act(&c, &mut rng, a, Maneuver::Done).unwrap();
    b.act(&c, &mut rng, d, Maneuver::Move([5, 2])).unwrap();
    assert!(b.ships[0].reserved);
    assert!(!b.ships[0].banks[0].ready);
    b.act(
        &c,
        &mut rng,
        d,
        Maneuver::Fire {
            banks: vec![0],
            target: a,
        },
    )
    .unwrap();
    assert_eq!(b.ships[1].banks[0].recharge, 2);
    b.act(&c, &mut rng, d, Maneuver::Done).unwrap();
    assert_eq!(b.ships[1].banks[0].recharge, 1);
    assert!(!b.ships[1].banks[0].ready);
    b.act(&c, &mut rng, a, Maneuver::Done).unwrap();
    b.act(&c, &mut rng, d, Maneuver::Done).unwrap();
    b.act(&c, &mut rng, a, Maneuver::Done).unwrap();
    assert!(b.ships[1].banks[0].ready);
}
#[test]
fn concurrent_tractors_release_on_range_death_and_capture() {
    let (_, c, mut b) = scene();
    let target = BattleId(3);
    for i in [0, 1] {
        b.ships[i].position = [12, 3 + i as i32];
        let mut bank = b.ships[i].banks[0].clone();
        bank.fit = WeaponBank::standard(weapon(&c, "tractor_beam").unwrap(), 2);
        bank.working = 2;
        b.ships[i].banks = vec![bank];
        b.ships[i].systems.tractor = Some(target);
    }
    b.ships[3].position = [15, 3];
    let speed = b.ships[3].current_speed();
    b.refresh_links();
    assert_eq!(b.ships[3].current_speed(), 0);
    b.ships[1].position = [0, 0];
    b.refresh_links();
    assert_eq!(b.ships[3].current_speed(), speed - speed * 2 / 4);
    b.ships[0].status = TacticalStatus::Destroyed;
    b.refresh_links();
    assert_eq!(b.ships[3].current_speed(), speed);
    assert!(b.ships.iter().all(|s| s.systems.tractor.is_none()));
    b.ships[0].status = TacticalStatus::Flying;
    b.ships[0].systems.tractor = Some(target);
    b.ships[3].crew = 0;
    b.capture_party(&mut SimRng::new(13), BattleId(0), target, 4);
    assert_eq!(b.ships[3].owner, b.target.attacker);
    assert_eq!(b.ships[3].crew, 4);
    assert!(!b.can_board(BattleId(4), target));
    assert!(b.ships[0].systems.tractor.is_none());
}
#[test]
fn web_and_gravity_persist_and_stasis_pauses_their_clock() {
    let (_, c, mut b) = scene();
    let (s, t) = (BattleId(0), BattleId(3));
    let mut rng = SimRng::new(235);
    b.ships[3].armor = 5000;
    b.ships[3].absorption = 0;
    b.ships[3].shields = [0; 4];
    b.device_attack(&mut rng, weapon(&c, "plasma_web").unwrap(), s, t, 1);
    let web = b.ships[3].systems.web;
    assert!((5..=25).contains(&web));
    b.device_attack(
        &mut rng,
        weapon(&c, "black_hole_generator").unwrap(),
        s,
        t,
        1,
    );
    b.ships[1].systems.stasis = Some(t);
    b.sustained_damage(&mut rng);
    assert_eq!(b.ships[3].systems.gravity_turns, 1);
    assert_eq!(b.ships[3].armor, 5000);
    b.ships[1].systems.stasis = None;
    b.sustained_damage(&mut rng);
    assert_eq!(b.ships[3].armor, 5000 - 4 * web);
    assert_eq!(b.ships[3].systems.web, web - 5);
    b.sustained_damage(&mut rng);
    assert!(!b.ships[3].live());
}
#[test]
fn amoeba_web_expires_and_reloads_with_the_same_damage() {
    let (_, c, mut b) = scene();
    let target = BattleId(3);
    let mut rng = SimRng::new(109);
    b.ships[3].armor = 10000;
    b.ships[3].absorption = 0;
    b.ships[3].shields = [0; 4];
    b.device_attack(
        &mut rng,
        weapon(&c, "npc_weapon_45").unwrap(),
        BattleId(0),
        target,
        1,
    );
    assert!(b.ships[3].systems.web > 0);
    let mut resumed: TacticalBattle =
        serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    let mut saved_rng = rng;
    for _ in 0..40 {
        b.sustained_damage(&mut rng);
        resumed.sustained_damage(&mut saved_rng);
        assert_eq!(b, resumed);
        if b.ships[3].systems.web == 0 {
            break;
        }
    }
    assert_eq!(b.ships[3].systems.web, 0);
    let remaining = b.ships[3].armor;
    b.sustained_damage(&mut rng);
    assert_eq!(remaining, b.ships[3].armor);
}
#[test]
fn interceptor_flight_replays_and_rocket_launchers_exhaust_their_ammunition() {
    let (_, c, mut b) = scene();
    let (carrier, attacker) = (BattleId(0), BattleId(3));
    b.ships[0].position = [2, 2];
    b.ships[3].position = [7, 2];
    let bank = |key, count, ammo| TacticalBank {
        fit: WeaponBank::standard(weapon(&c, key).unwrap(), count),
        working: count,
        ammunition: ammo,
        selection: BankSelection::Ready,
        ready: true,
        deployed: 0,
        repeated: false,
        recharge: 0,
    };
    b.ships[0].banks = vec![
        bank("fighter_bays", 1, 0),
        bank("anti_missile_rockets", 8, 2),
    ];
    b.ships[3].banks = vec![bank("nuclear_missile", 8, 1)];
    let mut rng = SimRng::new(64);
    b.fire(&c, &mut rng, attacker, 0, carrier).unwrap();
    let key = b.projectiles[0].id;
    let mut torpedo = b.projectiles[0].clone();
    torpedo.weapon = "anti_matter_torpedoes".into();
    assert!(!b.can_intercept(&c, carrier, 0, &torpedo));
    assert!(!b.can_intercept(&c, carrier, 1, &torpedo));
    b.intercept(&c, &mut rng, carrier, 1, key).unwrap();
    assert_eq!(b.ships[0].banks[1].ammunition, 0);
    b.ships[0].ready();
    assert!(!b.can_intercept(&c, carrier, 1, &b.projectiles[0]));
    b.intercept(&c, &mut rng, carrier, 0, key).unwrap();
    assert_eq!(b.ships[0].banks[0].deployed, 4);
    assert_eq!(b.projectiles[1].intercepting, Some(key));
    let mut restored: TacticalBattle =
        serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
    let mut replay_rng = rng;
    for _ in 0..4 {
        b.fly_projectiles(&c, &mut rng).unwrap();
        restored.fly_projectiles(&c, &mut replay_rng).unwrap();
    }
    assert_eq!(b, restored);
    assert_eq!(rng, replay_rng);
    assert_eq!(b.ships[0].banks[0].deployed, 0);
    assert!(b.projectiles.is_empty());
}
#[test]
fn a_surviving_fighter_returns_to_the_matching_bay_and_relaunches() {
    let (_, c, mut b) = scene();
    let (s, t) = (BattleId(0), BattleId(3));
    b.ships[0].position = [2, 2];
    b.ships[3].position = [5, 2];
    b.ships[3].armor = 10000;
    b.ships[3].shields = [10000; 4];
    let slot = &mut b.ships[0].banks[0];
    slot.fit = WeaponBank::standard(weapon(&c, "fighter_bays").unwrap(), 1);
    slot.working = 1;
    let mut rng = SimRng::new(83);
    b.fire(&c, &mut rng, s, 0, t).unwrap();
    assert_eq!(b.projectiles[0].count, 4);
    b.projectiles[0].count = 3;
    for _ in 0..4 {
        b.fly_projectiles(&c, &mut rng).unwrap();
    }
    assert!(b.projectiles[0].returning);
    b.fly_projectiles(&c, &mut rng).unwrap();
    assert_eq!(b.ships[0].banks[0].deployed, 1);
    b.ships[0].ready();
    b.fire(&c, &mut rng, s, 0, t).unwrap();
    assert_eq!(b.projectiles[0].count, 3);
    b.ships[3].status = TacticalStatus::Destroyed;
    b.refresh_links();
    assert_ne!(b.projectiles[0].target, t);
}
#[test]
fn nebula_disables_ordinary_shields_but_hard_shields_work() {
    let (mut g, c, base) = scene();
    let t = base.target;
    let center = g.nebulae()[0].0;
    g.stars.get_mut(&t.star).unwrap().position = center;
    let id = g.fleets[&t.fleet].ships[0];
    let fit = g.ships.get_mut(&id).unwrap().fitted.as_mut().unwrap();
    fit.quote.absorption = 3;
    assert_eq!(
        TacticalBattle::deploy(&g, &c, t, false).unwrap().ships[0].shield_max,
        0
    );
    g.ships
        .get_mut(&id)
        .unwrap()
        .fitted
        .as_mut()
        .unwrap()
        .fit
        .specials
        .push("hard_shields".into());
    assert_eq!(
        TacticalBattle::deploy(&g, &c, t, false).unwrap().ships[0].shield_max,
        60
    );
}

#[test]
fn installed_offensive_banks_dispatch_from_a_fitted_ship() {
    let (_, content, scene) = scene();
    let source = scene.active().unwrap().id;
    let enemy = scene
        .ships
        .iter()
        .find(|s| s.owner != scene.target.attacker && s.ship.ship_id().is_some())
        .unwrap()
        .id;
    let world = scene.ships.iter().find(|s| s.ship.surface()).unwrap().id;
    for weapon in &content.equipment.weapons {
        if matches!(weapon.id.as_str(), "none" | "anti_missile_rockets") {
            continue;
        }
        let mut battle = scene.clone();
        let target = if weapon.kind == WeaponKind::Bomb {
            world
        } else {
            enemy
        };
        battle.ships[source.0].position = [32, 28];
        battle.ships[source.0].facing = 0;
        battle.ships[target.0].position = [34, 28];
        let mut bank = battle.ships[source.0].banks[0].clone();
        bank.fit = WeaponBank::standard(weapon, 1);
        bank.ammunition = 10;
        bank.working = 1;
        battle.ships[source.0].banks = vec![bank];
        let mut rng = SimRng::new(17);
        battle
            .fire(&content, &mut rng, source, 0, target)
            .unwrap_or_else(|e| panic!("{}: {e}", weapon.id));
        assert!(!battle.ships[source.0].banks[0].ready, "{}", weapon.id);
        assert!(
            battle
                .effects
                .iter()
                .any(|e| !matches!(e.visual, BattleVisual::Motion { .. })),
            "{}",
            weapon.id
        );
        match weapon.kind {
            WeaponKind::Missile | WeaponKind::Craft => {
                assert_eq!(battle.projectiles[0].weapon, weapon.id)
            }
            WeaponKind::Torpedo => assert_eq!(battle.ships[source.0].banks[0].recharge, 2),
            WeaponKind::Bomb => assert_eq!(battle.ships[source.0].banks[0].ammunition, 9),
            _ => {}
        }
    }
}
