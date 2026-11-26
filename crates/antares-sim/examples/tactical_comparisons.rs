//! Build authored comparison battles from the campaign earned by m4_playtest.
use antares_sim::*;
use serde_json::{Value, json};
use std::{env, error::Error, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

fn bank(weapon: &str, count: u16, ammunition: u8) -> Value {
    json!({"weapon":weapon,"count":count,"ammunition":ammunition,"arc":"All","modifications":0})
}

fn admit(c: &ContentRegistry, save: &mut Value, target: BattleTarget) -> Result<GameState> {
    save["state"]["encounters"]["queue"] = json!([target]);
    save["state"]["encounters"]["pending"] = json!({"Targets":[target]});
    let mut game = GameState::load_campaign_json(&save.to_string(), Some(c))?;
    game.apply_command(
        c,
        game.player_empire(),
        PlayerCommand::DecideBattle {
            target,
            engage: true,
        },
    )?;
    Ok(game)
}

fn verify_recovery(mut game: GameState, c: &ContentRegistry, dir: &Path) -> Result<()> {
    let player = game.player_empire();
    let Some(Encounter::Tactical(b)) = game.encounter() else {
        return Err("Missing carrier encounter".into());
    };
    let carrier = b.active().ok_or("Missing carrier")?.id;
    let target = b
        .ships
        .iter()
        .find(|s| s.live() && s.owner != player && s.ship.ship_id().is_some())
        .ok_or("Missing carrier target")?
        .id;
    let order = |ship, action| PlayerCommand::Tactical(TacticalCommand::Order { ship, action });
    game.apply_command(
        c,
        player,
        order(
            carrier,
            Maneuver::Fire {
                banks: vec![0],
                target,
            },
        ),
    )?;
    game.save_to_file(dir.join("carrier-launched.json"))?;
    let mut resumed = GameState::load_campaign_json(&game.save_to_json()?, Some(c))?;
    let mut passes = 0;
    for _ in 0..80 {
        let Some(Encounter::Tactical(b)) = game.encounter() else {
            break;
        };
        if let Some(group) = b
            .projectiles
            .iter()
            .find(|p| p.source == carrier && p.craft)
        {
            passes = passes.max(group.passes);
        } else if b.ships[carrier.0].banks[0].deployed == 0
            && passes == 4
            && b.ships[target.0].live()
        {
            println!(
                "Four interceptor strikes, recovered in round {}, surviving cruiser target, bay available {}",
                b.round,
                b.ships[carrier.0].banks[0].available(WeaponKind::Craft)
            );
            game.save_to_file(dir.join("carrier-recovered.json"))?;
            return Ok(());
        }
        let active = b.active().ok_or("Missing current actor")?;
        let cmd = if active.owner == player {
            order(active.id, Maneuver::Done)
        } else {
            PlayerCommand::Tactical(TacticalCommand::Pilot)
        };
        let a = game.apply_command(c, player, cmd.clone())?;
        let b = resumed.apply_command(c, player, cmd)?;
        if a != b || game != resumed {
            return Err("Carrier recovery diverged after loading".into());
        }
    }
    Err("Wing failed to return with its target still alive".into())
}

/// Start at the last exchanges of the same engagement so its victory handoff is repeatable.
fn wounded_defense(
    c: &ContentRegistry,
    dir: &Path,
    name: &str,
    original: &GameState,
) -> Result<()> {
    let mut save: Value = serde_json::from_str(&original.save_to_json()?)?;
    let owner = original.player_empire();
    let field = &mut save["state"]["encounters"]["pending"]["Tactical"];
    let mut slot = 0;
    for ship in field["ships"].as_array_mut().unwrap() {
        if ship["owner"] == json!(owner) {
            ship["offense"] = json!(150);
        } else {
            ship["position"] = json!([38, 32 + slot * 4]);
            slot += 1;
            ship["structure"] = json!(1);
            ship["armor"] = json!(0);
            ship["absorption"] = json!(0);
            ship["shields"] = json!([0, 0, 0, 0]);
            ship["shield_max"] = json!(0);
            ship["systems"]["internals"]["broken"] = ship["specials"].clone();
            ship["systems"]["cloaked"] = json!(false);
            for bank in ship["banks"].as_array_mut().unwrap() {
                bank["working"] = json!(0);
                bank["ready"] = json!(false);
            }
        }
    }
    let mut game = GameState::load_campaign_json(&save.to_string(), Some(c))?;
    game.save_to_file(dir.join(format!("{name}-wounded.json")))?;
    game.apply_command(c, owner, PlayerCommand::Tactical(TacticalCommand::Finish))?;
    if !matches!(game.encounter(),Some(Encounter::Result(r)) if r.attacker_won) {
        return Err(format!("Failed to defeat the wounded {name} defense").into());
    }
    game.apply_command(c, owner, PlayerCommand::AcknowledgeBattle)?;
    GameState::load_campaign_json(&game.save_to_json()?, Some(c))?
        .save_to_file(dir.join(format!("{name}-victory.json")))?;
    println!("{name}: wounded opponents defeated, victory acknowledged and restored");
    Ok(())
}

fn exceptional(c: &ContentRegistry, dir: &Path, historical: &Path) -> Result<()> {
    for (input, name) in [
        ("orion-return", "guardian"),
        ("raid-reinforced", "antaran-raid"),
        ("portal-tactical", "antares"),
        ("roaming-battle", "roaming"),
    ] {
        let mut save: Value =
            serde_json::from_slice(&fs::read(historical.join(format!("{input}.json")))?)?;
        let owner = save["state"]["player_empire"].to_string();
        save["state"]["empires"][owner]["ship_rules"] = json!("Tactical");
        let mut game = GameState::load_campaign_json(&save.to_string(), Some(c))?;
        let owner = game.player_empire();
        if let Some(Encounter::Targets(targets)) = game.encounter() {
            let target = targets[0];
            game.apply_command(
                c,
                owner,
                PlayerCommand::DecideBattle {
                    target,
                    engage: true,
                },
            )?;
        }
        let Some(Encounter::Tactical(field)) = game.encounter() else {
            return Err(format!("{name} did not enter tactical combat").into());
        };
        println!("{name}: {} combatants", field.ships.len());
        game.save_to_file(dir.join(format!("{name}.json")))?;
        if matches!(name, "guardian" | "antares") {
            wounded_defense(c, dir, name, &game)?;
        }
        game = GameState::load_campaign_json(&game.save_to_json()?, Some(c))?;
        game.apply_command(c, owner, PlayerCommand::Tactical(TacticalCommand::Finish))?;
        let Some(Encounter::Result(report)) = game.encounter() else {
            return Err("Missing exceptional battle report".into());
        };
        println!(
            "{name}: round {}, attacker victory {}",
            report.rounds, report.attacker_won
        );
        game.apply_command(c, owner, PlayerCommand::AcknowledgeBattle)?;
        GameState::load_campaign_json(&game.save_to_json()?, Some(c))?
            .save_to_file(dir.join(format!("{name}-return.json")))?;
    }
    Ok(())
}

fn opposed_carriers(c: &ContentRegistry, dir: &Path, mut game: GameState) -> Result<()> {
    let player = game.player_empire();
    let Some(Encounter::Tactical(field)) = game.encounter() else {
        return Err("Missing carrier battle".into());
    };
    let carrier = field.active().ok_or("Missing carrier")?.id;
    let rival = field
        .ships
        .iter()
        .find(|s| s.live() && s.owner != player && s.ship.ship_id().is_some())
        .ok_or("Missing opposing carrier")?
        .id;
    let hulls = [
        field.ships[carrier.0].ship.ship_id(),
        field.ships[rival.0].ship.ship_id(),
    ];
    game.apply_command(
        c,
        player,
        PlayerCommand::Tactical(TacticalCommand::Order {
            ship: carrier,
            action: Maneuver::Fire {
                banks: vec![0],
                target: rival,
            },
        }),
    )?;
    let mut fleets_launched = std::collections::BTreeSet::new();
    let mut losses = false;
    let mut saved = false;
    for _ in 0..1200 {
        let Some(Encounter::Tactical(field)) = game.encounter() else {
            break;
        };
        fleets_launched.extend(
            field
                .projectiles
                .iter()
                .filter(|p| p.craft)
                .filter_map(|p| p.launched_by),
        );
        losses |= field
            .projectiles
            .iter()
            .any(|p| p.craft && p.count % 4 != 0)
            || field
                .effects
                .iter()
                .any(|e| matches!(e.visual, BattleVisual::Intercept { losses: 1.., .. }));
        if fleets_launched.len() == 2 && !saved {
            game.save_to_file(dir.join("opposed-in-flight.json"))?;
            saved = true;
        }
        let active = field.active().ok_or("Missing carrier activation")?;
        let command = if active.owner != player {
            TacticalCommand::Pilot
        } else if losses && saved && field.inspect_fire(c, carrier, 2, rival).is_ok() {
            game.save_to_file(dir.join("opposed-final-shot.json"))?;
            TacticalCommand::Order {
                ship: carrier,
                action: Maneuver::Fire {
                    banks: vec![2],
                    target: rival,
                },
            }
        } else {
            TacticalCommand::Order {
                ship: active.id,
                action: Maneuver::Done,
            }
        };
        game.apply_command(c, player, PlayerCommand::Tactical(command))?;
    }
    let Some(Encounter::Result(report)) = game.encounter() else {
        return Err("Opposed carriers failed to resolve".into());
    };
    let killed = report
        .ships
        .iter()
        .filter(|s| hulls.contains(&Some(s.id)) && s.fate == ShipFate::Destroyed)
        .count();
    if fleets_launched.len() != 2 || killed != 1 || !losses {
        return Err(format!("Expected both carriers to launch, losses in flight and one surviving carrier; got {} sides, {killed} lost carriers, in-flight losses {losses}", fleets_launched.len()).into());
    }
    println!(
        "Both carriers launched; fighters were lost in flight and one carrier was destroyed in round {}",
        report.rounds
    );
    game.apply_command(c, player, PlayerCommand::AcknowledgeBattle)?;
    game.save_to_file(dir.join("opposed-return.json"))?;
    Ok(())
}

fn defensive_laser(
    c: &ContentRegistry,
    dir: &Path,
    mut save: Value,
    pilot: BattleId,
    defender: BattleId,
) -> Result<()> {
    let field = &mut save["state"]["encounters"]["pending"]["Tactical"];
    let scout = &mut field["ships"][pilot.0];
    scout["position"] = json!([33, 34]);
    scout["facing"] = json!(0);
    scout["shields"] = json!([0, 0, 0, 0]);
    scout["shield_max"] = json!(0);
    scout["absorption"] = json!(0);
    let guard = &mut field["ships"][defender.0];
    guard["position"] = json!([39, 34]);
    guard["facing"] = json!(8);
    guard["reserved"] = json!(true);
    guard["offense"] = json!(100);
    guard["defensive_range"] = json!(24);
    // This controlled roll reproduces the separate recorded two-point armor hit.
    save["state"]["rng"]["state"] = json!(21_235_486_088_u64);
    let start = GameState::load_campaign_json(&save.to_string(), Some(c))?;
    let mut test = start.clone();
    test.apply_command(
        c,
        test.player_empire(),
        PlayerCommand::Tactical(TacticalCommand::Order {
            ship: pilot,
            action: Maneuver::Face([33, 28]),
        }),
    )?;
    if let Some(Encounter::Tactical(after)) = test.encounter()
        && after.ships[pilot.0].armor == 2
        && !after.ships[defender.0].banks[0].ready
    {
        println!("Reserved Scout laser: armor 4 to 2 on a turn");
        start.save_to_file(dir.join("defensive-laser.json"))?;
        test.save_to_file(dir.join("defensive-laser-hit.json"))?;
        return Ok(());
    }
    Err("Reserved Scout laser did not take armor from four to two".into())
}

/// Re-stage the recorded Phantos activation with physical ships from the Wazn campaign.
fn scout_exchange(c: &ContentRegistry, dir: &Path, mut save: Value) -> Result<()> {
    let state = &mut save["state"];
    let original = &state["encounters"]["pending"]["Tactical"];
    let target: BattleTarget = serde_json::from_value(original["target"].clone())?;
    let participants: Vec<_> = original["ships"]
        .as_array()
        .unwrap()
        .iter()
        .take(4)
        .map(|ship| ship["ship"].clone())
        .collect();
    let ships = &mut state["ships"];
    let hull = ships[participants[0].to_string()].clone();
    for (index, id) in participants.iter().enumerate() {
        let ship = &mut ships[id.to_string()];
        ship["fitted"] = hull["fitted"].clone();
        ship["hull_id"] = hull["hull_id"].clone();
        ship["name"] = json!(["Vanguard", "Courier", "Scout", "Scout"][index]);
        if index >= 2 {
            ship["fitted"]["fit"]["banks"][0]["count"] = json!(1);
        }
    }
    let entered = admit(c, &mut save, target)?;
    let mut save: Value = serde_json::from_str(&entered.save_to_json()?)?;
    let field = &mut save["state"]["encounters"]["pending"]["Tactical"];
    let mut roles = Vec::new();
    for (index, ship_id) in participants.iter().enumerate() {
        let unit = field["ships"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|unit| unit["ship"] == *ship_id)
            .ok_or("Missing Phantos combatant")?;
        roles.push(serde_json::from_value::<BattleId>(unit["id"].clone())?);
        unit["position"] = json!([[25, 34], [25, 37], [53, 34], [55, 37]][index]);
        unit["speed"] = json!(12);
        unit["movement"] = json!(if index < 2 { 12 } else { 0 });
    }
    for ship in field["ships"].as_array_mut().unwrap() {
        if !roles.contains(&serde_json::from_value(ship["id"].clone())?) {
            ship["status"] = json!("Escaped");
        }
    }
    field["order"] = json!(&roles[..2]);
    defensive_laser(c, dir, save.clone(), roles[0], roles[2])?;
    let mut game = GameState::load_campaign_json(&save.to_string(), Some(c))?;
    game.save_to_file(dir.join("scout-exchange.json"))?;
    let owner = game.player_empire();
    let order = |ship, action| PlayerCommand::Tactical(TacticalCommand::Order { ship, action });
    game.apply_command(c, owner, order(roles[0], Maneuver::Move([33, 34])))?;
    let Some(Encounter::Tactical(b)) = game.encounter() else {
        return Err("Scout exchange ended on approach".into());
    };
    if b.ships[roles[0].0].movement != 4 {
        return Err("Incorrect approach cost".into());
    }
    game.save_to_file(dir.join("scout-in-range.json"))?;
    game.apply_command(
        c,
        owner,
        order(
            roles[0],
            Maneuver::Fire {
                banks: vec![0],
                target: roles[2],
            },
        ),
    )?;
    let Some(Encounter::Tactical(b)) = game.encounter() else {
        return Err("Scout exchange ended on laser volley".into());
    };
    let bank = &b.ships[roles[0].0].banks[0];
    if bank.ready || bank.working != 2 ||
        !b.effects.iter().any(|e| matches!(&e.visual, BattleVisual::Shot { source, target, count: 2, shield: 0, physical: 0, .. } if *source == roles[0] && *target == roles[2]) && e.hits == Some(0)) {
        return Err(format!("Expected two missed lasers and a spent bank, got {:?}", b.effects.back()).into());
    }
    for ship in &roles[..2] {
        game.apply_command(c, owner, order(*ship, Maneuver::Retreat))?;
    }
    if matches!(game.encounter(), Some(Encounter::Tactical(_))) {
        game.apply_command(c, owner, PlayerCommand::Tactical(TacticalCommand::Finish))?;
    }
    let Some(Encounter::Result(result)) = game.encounter() else {
        return Err("Missing retreat result".into());
    };
    if result
        .ships
        .iter()
        .filter(|s| s.owner == owner && matches!(s.fate, ShipFate::Retreated(_)))
        .count()
        != 2
    {
        return Err("Both human ships should escape".into());
    }
    game.apply_command(c, owner, PlayerCommand::AcknowledgeBattle)?;
    game.save_to_file(dir.join("scout-return.json"))?;
    println!("Scout exchange: 12 to 4 movement, two laser misses, both physical ships retreated");
    Ok(())
}

fn main() -> Result<()> {
    let dir = env::args()
        .nth(1)
        .ok_or("Supply the m4_playtest output directory")?;
    let dir = Path::new(&dir);
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    let read =
        |file: &str| -> Result<Value> { Ok(serde_json::from_slice(&fs::read(dir.join(file))?)?) };
    scout_exchange(&c, dir, read("tactical.json")?)?;
    let mut defense = read("tactical.json")?;
    let state = &mut defense["state"];
    let target: BattleTarget =
        serde_json::from_value(state["encounters"]["pending"]["Tactical"]["target"].clone())?;
    state["player_empire"] = json!(target.defender);
    for (_, e) in state["empires"].as_object_mut().unwrap() {
        e["is_human"] = json!(e["id"] == json!(target.defender));
    }
    state["encounters"]["queue"] = json!([target]);
    state["encounters"]["pending"] = json!({"Targets":[target]});
    let incoming = GameState::load_campaign_json(&defense.to_string(), Some(&c))?;
    incoming.save_to_file(dir.join("defense-warning.json"))?;
    let defense = admit(&c, &mut defense, target)?;
    defense.save_to_file(dir.join("defense.json"))?;

    for name in [
        "carrier",
        "opposed",
        "mixed",
        "penetration",
        "paired-beams",
        "gyro",
        "converter",
    ] {
        let mut save = read("assault-launch.json")?;
        let field = &save["state"]["encounters"]["pending"]["Tactical"];
        let target = serde_json::from_value(field["target"].clone())?;
        let captain = field["ships"][0]["ship"].clone();
        let foe = field["ships"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["owner"] != field["ships"][0]["owner"] && s["ship"].is_number())
            .ok_or("Missing live opponent")?["ship"]
            .clone();
        let ships = &mut save["state"]["ships"];
        if name != "mixed" {
            let template = read("tactical.json")?["state"]["ships"]
                .as_object()
                .unwrap()
                .values()
                .find(|ship| {
                    ship["hull_id"]
                        == if matches!(name, "carrier" | "opposed") {
                            "cruiser"
                        } else {
                            "battleship"
                        }
                })
                .ok_or("Missing reference hull")?
                .clone();
            let vessel = &mut ships[foe.to_string()];
            vessel["hull_id"] = template["hull_id"].clone();
            vessel["fitted"] = template["fitted"].clone();
            vessel["name"] = json!(if name == "carrier" {
                "Test cruiser"
            } else {
                "Test battleship"
            });
            if name == "opposed" {
                vessel["name"] = json!("Opposing carrier");
                vessel["fitted"]["fit"]["banks"] =
                    json!([bank("fighter_bays", 2, 0), bank("laser_cannon", 4, 0)]);
            } else if name == "carrier" {
                vessel["fitted"]["fit"]["banks"] = json!([]);
            }
        }
        let fit = &mut ships[captain.to_string()]["fitted"]["fit"];
        if name == "opposed" {
            fit["specials"] = json!(["warp_dissipater", "lightning_field"]);
        }
        fit["banks"] = match name {
            "mixed" => json!([
                bank("fighter_bays", 2, 0),
                bank("nuclear_missile", 2, 5),
                bank("laser_cannon", 8, 0)
            ]),
            "carrier" => json!([bank("fighter_bays", 1, 0)]),
            "opposed" => {
                let mut point_defense = bank("laser_cannon", 6, 0);
                point_defense["modifications"] = json!(4);
                json!([
                    bank("fighter_bays", 3, 0),
                    point_defense,
                    bank("stellar_converter", 1, 0)
                ])
            }
            "paired-beams" => json!([bank("laser_cannon", 3, 0), bank("mass_driver", 3, 0)]),
            "gyro" => json!([bank("gyro_destabilizer", 1, 0)]),
            "converter" => json!([bank("stellar_converter", 1, 0)]),
            _ => json!([bank("mass_driver", 5, 0)]),
        };
        let game = admit(&c, &mut save, target)?;
        let mut checkpoint: Value = serde_json::from_str(&game.save_to_json()?)?;
        let field = &mut checkpoint["state"]["encounters"]["pending"]["Tactical"];
        let mut actors = vec![];
        for unit in field["ships"].as_array_mut().unwrap() {
            if unit["ship"] == captain {
                actors.push(unit["id"].clone());
                unit["position"] = json!([30, 34]);
                unit["facing"] = json!(0);
                if name == "penetration" {
                    unit["offense"] = json!(150);
                }
            } else if unit["ship"] == foe {
                unit["position"] = json!([if name == "carrier" { 50 } else { 40 }, 34]);
                if name != "mixed" {
                    // A disabled target keeps the carrier in play across all four attack passes.
                    unit["movement"] = json!(0);
                    if name == "carrier" {
                        unit["engines"] = json!(0);
                        unit["armor"] = json!(400);
                        unit["armor_max"] = json!(400);
                        for bank in unit["banks"].as_array_mut().unwrap() {
                            bank["selection"] = json!("Off");
                        }
                    } else if name == "penetration" {
                        unit["armor"] = json!(1);
                        unit["shields"] = json!([0, 0, 0, 0]);
                    }
                }
            } else if unit["ship"].is_number() && name != "mixed" {
                unit["status"] = json!("Escaped");
            } else if name == "mixed" && unit["owner"] == json!(target.attacker) {
                actors.push(unit["id"].clone());
            }
        }
        field["order"] = json!(actors);
        let game = GameState::load_campaign_json(&checkpoint.to_string(), Some(&c))?;
        game.save_to_file(dir.join(format!("{name}.json")))?;
        if name == "penetration" {
            let mut test = game.clone();
            let Some(Encounter::Tactical(field)) = test.encounter() else {
                return Err("Missing exposed capital".into());
            };
            let active = field.active().unwrap().id;
            let target = field
                .ships
                .iter()
                .find(|s| {
                    s.ship.ship_id() == serde_json::from_value(foe.clone()).ok()
                        && s.ship.ship_id().is_some()
                })
                .ok_or("Missing capital")?
                .id;
            let before = field.ships[target.0].internal_condition().0;
            test.apply_command(
                &c,
                test.player_empire(),
                PlayerCommand::Tactical(TacticalCommand::Order {
                    ship: active,
                    action: Maneuver::Fire {
                        banks: vec![0],
                        target,
                    },
                }),
            )?;
            if let Some(Encounter::Tactical(after)) = test.encounter() {
                let residual = after.ships[target.0].internal_condition().0;
                if residual >= before {
                    return Err("No internal damage in capital comparison".into());
                }
                println!("Penetrating shot: internal points {before} to {residual}");
            } else {
                return Err("Exposed capital did not survive comparison".into());
            }
            test.save_to_file(dir.join("penetration-hit.json"))?;
        }
        if name == "carrier" {
            verify_recovery(game, &c, dir)?;
        } else if name == "opposed" {
            opposed_carriers(&c, dir, game)?;
        }
    }
    if let Some(folder) = env::args().nth(2) {
        exceptional(&c, dir, Path::new(&folder))?;
    }
    Ok(())
}
