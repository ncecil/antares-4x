//! Generate M5 campaign checkpoints through the public strategic command interface.
use antares_sim::*;
use std::path::Path;
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<Vec<TurnEvent>> {
    Ok(g.apply_command(c, g.player_empire(), cmd)?)
}
fn new_game(c: &ContentRegistry, seed: u64, size: &str, count: usize) -> Result<GameState> {
    Ok(GameState::new_campaign(
        c,
        GalaxyConfig {
            seed,
            size_id: size.into(),
            empire_count: count,
            player_race_id: "human".into(),
        },
        Civilization::Average,
        ShipRules::Strategic,
    )?)
}
fn main() -> Result<()> {
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    let out = std::env::args().nth(1).unwrap_or_else(|| "saves/m5".into());
    frontier(&c, Path::new(&out))
}
fn frontier(c: &ContentRegistry, out: &Path) -> Result<()> {
    let mut g = new_game(c, 209, "small", 2)?;
    let fleet = FleetId(1);
    let rival = EmpireId(1);
    let target = PlanetId(67);
    let star = g.planets()[&target].star_id;
    order(
        &mut g,
        c,
        PlayerCommand::MoveFleet {
            fleet_id: fleet,
            destination: star,
        },
    )?;
    while g.fleets()[&fleet].location != FleetLocation::Orbiting(star) {
        order(&mut g, c, PlayerCommand::EndTurn)?;
    }
    let ship = ShipId(5);
    assert_eq!(g.missions().get(&ship), Some(&target));
    g.save_to_file(out.join("frontier.json"))?;
    println!(
        "Small seed 209, turn {}: human colony ship 2 in orbit at {} I; rival ship 5 committed to the same orbit.",
        g.turn(),
        g.stars()[&star].name
    );
    let mut first = g.clone();
    order(
        &mut first,
        c,
        PlayerCommand::ColonizePlanet {
            fleet_id: fleet,
            planet_id: target,
        },
    )?;
    for _ in 0..2 {
        order(&mut first, c, PlayerCommand::EndTurn)?;
    }
    println!(
        "Human settled; Alkari ship 5 next target {:?} on turn {}.",
        first.missions().get(&ship),
        first.turn()
    );
    assert_eq!(first.missions().get(&ship), Some(&PlanetId(21)));
    order(&mut g, c, PlayerCommand::EndTurn)?;
    let id = g.planets()[&target]
        .colony_id
        .ok_or("Rival failed to land")?;
    assert_eq!(g.colonies()[&id].owner, rival);
    println!(
        "Waiting gave the Alkari colony {id:?} on turn {}.",
        g.turn()
    );
    for _ in 0..140 {
        let events = order(&mut g, c, PlayerCommand::EndTurn)?;
        if events
            .iter()
            .any(|e| matches!(e,TurnEvent::BuildingCompleted{colony_id,..} if *colony_id==id))
        {
            let col = &g.colonies()[&id];
            println!(
                "{} turn {} jobs {}/{}/{} buildings {:?}, account {:?}",
                col.name,
                g.turn(),
                col.farmers(),
                col.workers(),
                col.scientists(),
                col.buildings,
                g.empire_summary(c, rival)?
            );
            return Ok(());
        }
    }
    Err("Frontier did not finish its improvement".into())
}
