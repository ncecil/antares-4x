//! Earn the milestone checkpoints from campaign setup and ordinary map orders.
use antares_sim::*;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}

fn strategic(c: &ContentRegistry, out: &Path) -> Result<()> {
    for seed in 1..=200 {
        let mut g = GameState::new_campaign(
            c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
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
fn main() -> Result<()> {
    let out = std::env::args().nth(1).unwrap_or_else(|| "saves/m4".into());
    strategic(
        &ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?,
        Path::new(&out),
    )
}
