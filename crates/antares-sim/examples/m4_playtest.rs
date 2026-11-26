//! Earn the milestone checkpoints from campaign setup and ordinary map orders.
use antares_sim::*;
#[path = "m4_playtest/assault.rs"]
mod assault;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}

fn strategic(c: &ContentRegistry, out: &Path) -> Result<()> {
    for seed in 1..=200 {
        let mut g = GameState::found_empire(
            c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )?;
        let player = g.player_empire();
        let destination = g
            .fleets()
            .values()
            .find(|f| f.owner != player)
            .and_then(|f| match f.location {
                FleetLocation::Orbiting(id) => Some(id),
                _ => None,
            })
            .unwrap();
        let Some(fleet) = g
            .fleets()
            .values()
            .find(|f| f.owner == player && g.is_star_in_fuel_range(c, player, f.id, destination))
            .map(|f| f.id)
        else {
            continue;
        };
        g.save_to_file(out.join("strategic-launch.json"))?;
        order(
            &mut g,
            c,
            PlayerCommand::MoveFleet {
                fleet_id: fleet,
                destination,
            },
        )?;
        while g.encounter().is_none() {
            order(&mut g, c, PlayerCommand::EndTurn)?;
        }
        let t = match g.encounter() {
            Some(Encounter::Targets(ts)) => ts[0],
            _ => return Err("expected target selection".into()),
        };
        g.save_to_file(out.join("strategic.json"))?;
        let mut peace = g.clone();
        while let Some(Encounter::Targets(ts)) = peace.encounter() {
            let target = ts[0];
            order(
                &mut peace,
                c,
                PlayerCommand::DecideBattle {
                    target,
                    engage: false,
                },
            )?;
        }
        assert!(!peace.at_war(t.attacker, t.defender));
        println!(
            "Strategic · seed {seed}, fleet {fleet:?}, {} · decline turn {}, ships {}",
            g.stars()[&destination].name,
            peace.turn(),
            peace.ships().len()
        );
        let mut loaded = GameState::load_from_file(out.join("strategic.json"))?;
        for cmd in [
            PlayerCommand::DecideBattle {
                target: t,
                engage: true,
            },
            PlayerCommand::AcknowledgeBattle,
            PlayerCommand::EndTurn,
        ] {
            assert_eq!(order(&mut g, c, cmd.clone())?, order(&mut loaded, c, cmd)?);
            assert_eq!(g, loaded);
            if let Some(Encounter::Result(r)) = g.encounter() {
                println!("{r:?}");
                loaded = GameState::load_from_json(&g.save_to_json()?)?;
            }
        }
        println!(
            "Following turn {} · {} ships · command {:?}",
            g.turn(),
            g.ships().len(),
            g.empire_summary(c, player)?.command_used
        );
        return Ok(());
    }
    Err("No reachable rival fleet in the seed set".into())
}
fn tactical(c: &ContentRegistry, out: &Path) -> Result<()> {
    for seed in 1..=100 {
        let mut g = GameState::found_empire(
            c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions::default(),
            &Founding::historical(),
        )?;
        let player = g.player_empire();
        let enemy = g.fleets().values().find(|f| f.owner != player).unwrap();
        let FleetLocation::Orbiting(destination) = enemy.location else {
            continue;
        };
        let home = g
            .colonies()
            .values()
            .find(|col| col.owner == player)
            .unwrap()
            .clone();
        let fleet = g.fleets().values().find(|f| f.owner == player).unwrap().id;
        if !g.is_star_in_fuel_range(c, player, fleet, destination) {
            continue;
        }
        let mut ids = std::collections::BTreeSet::new();
        let products = ["frigate", "destroyer"]
            .into_iter()
            .map(|key| {
                let owner = &g.empires()[&player];
                let d = owner.library.values().find(|e| e.original == key).unwrap();
                owner.design_offer(c, d.current.id).map(BuildItem::Design)
            })
            .collect::<std::result::Result<Vec<_>, _>>()?;
        order(
            &mut g,
            c,
            PlayerCommand::SetBuildQueue {
                colony_id: home.id,
                queue: products,
            },
        )?;
        for _ in 0..120 {
            if let Ok((head, price)) = g.buy_quote(c, home.id)
                && g.empires()[&player].treasury >= price
            {
                order(
                    &mut g,
                    c,
                    PlayerCommand::Buy {
                        colony_id: home.id,
                        head,
                        price,
                    },
                )?;
            }
            let events = order(&mut g, c, PlayerCommand::EndTurn)?;
            for e in events {
                if let TurnEvent::ShipBuilt {
                    ship_id,
                    colony_id: Some(site),
                    ..
                } = e
                    && site == home.id
                {
                    ids.insert(ship_id);
                }
            }
            if ids.len() == 2 {
                break;
            }
        }
        if ids.len() != 2 {
            return Err("Yard did not deliver both battle fits".into());
        }
        let f = g.fleet_of(*ids.first().unwrap()).unwrap().id;
        order(
            &mut g,
            c,
            PlayerCommand::SplitFleet {
                fleet: f,
                ships: ids.clone(),
            },
        )?;
        let f = g.fleet_of(*ids.first().unwrap()).unwrap().id;
        if !g.is_star_in_fuel_range(c, player, f, destination) {
            continue;
        }
        order(
            &mut g,
            c,
            PlayerCommand::MoveFleet {
                fleet_id: f,
                destination,
            },
        )?;
        while g.encounter().is_none() {
            order(&mut g, c, PlayerCommand::EndTurn)?;
        }
        let Some(Encounter::Targets(targets)) = g.encounter() else {
            return Err("Expected an attack decision".into());
        };
        let t = targets[0];
        order(
            &mut g,
            c,
            PlayerCommand::DecideBattle {
                target: t,
                engage: true,
            },
        )?;
        g.save_to_file(out.join("tactical.json"))?;
        let mut fast = g.clone();
        order(
            &mut fast,
            c,
            PlayerCommand::Tactical(TacticalCommand::Finish),
        )?;
        let mut auto = GameState::load_from_file(out.join("tactical.json"))?;
        while matches!(auto.encounter(), Some(Encounter::Tactical(_))) {
            order(
                &mut auto,
                c,
                PlayerCommand::Tactical(TacticalCommand::Pilot),
            )?;
        }
        assert_eq!(fast, auto);
        println!(
            "Tactical · seed {seed}, turn {}, {} -> {}, commissioned {:?}. Auto {:?}",
            g.turn(),
            home.name,
            g.stars()[&destination].name,
            ids,
            auto.encounter()
        );
        let mut flew = false;
        let mut fired = false;
        while let Some(Encounter::Tactical(b)) = g.encounter() {
            let s = b.active().unwrap();
            let ship = s.id;
            let cmd = if s.owner != player {
                TacticalCommand::Pilot
            } else {
                let action = if !flew && s.banks.iter().any(|b| b.fit.weapon == "laser_cannon") {
                    flew = true;
                    Maneuver::Move([s.position[0] + 1, s.position[1]])
                } else if !fired && s.banks.iter().any(|b| b.fit.weapon == "nuclear_missile") {
                    fired = true;
                    Maneuver::Fire {
                        banks: vec![0],
                        target: b
                            .ships
                            .iter()
                            .find(|e| e.owner != player && e.live())
                            .unwrap()
                            .id,
                    }
                } else {
                    Maneuver::Retreat
                };
                TacticalCommand::Order { ship, action }
            };
            order(&mut g, c, PlayerCommand::Tactical(cmd))?;
            if let Some(Encounter::Tactical(b)) = g.encounter()
                && !b.projectiles.is_empty()
            {
                let replay = GameState::load_from_json(&g.save_to_json()?)?;
                assert_eq!(g, replay);
            }
        }
        println!("Manual {:?}", g.encounter());
        assert!(flew && fired);
        order(&mut g, c, PlayerCommand::AcknowledgeBattle)?;
        for _ in 0..20 {
            if ids
                .iter()
                .filter_map(|id| g.fleet_of(*id))
                .any(|f| matches!(f.location, FleetLocation::Orbiting(_)))
            {
                break;
            }
            order(&mut g, c, PlayerCommand::EndTurn)?;
        }
        let homebound: Vec<_> = ids
            .iter()
            .filter_map(|id| {
                g.fleet_of(*id)
                    .map(|f| (*id, f.location, g.ships()[id].armor_damage))
            })
            .collect();
        assert!(
            homebound
                .iter()
                .any(|(_, loc, _)| matches!(loc, FleetLocation::Orbiting(_)))
        );
        println!("Returned on turn {}: {:?}", g.turn(), homebound);
        return Ok(());
    }
    Err("No reachable tactical encounter".into())
}
fn main() -> Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "saves/m4".into());
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    strategic(&c, Path::new(&out))?;
    tactical(&c, Path::new(&out))?;
    assault::campaign(&c, Path::new(&out))
}
