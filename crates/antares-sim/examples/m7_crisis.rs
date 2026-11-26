//! Earn the supernova and time-anomaly checkpoints with ordinary New Game and turn orders.
use antares_sim::*;
use std::{error::Error, path::Path};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn turn(g: &mut GameState, c: &ContentRegistry) -> Result<()> {
    let owner = g.player_empire();
    g.apply_command(c, owner, PlayerCommand::EndTurn)?;
    while let Some(encounter) = g.encounter() {
        let command = match encounter {
            Encounter::Targets(ts) => PlayerCommand::DecideBattle {
                target: ts[0],
                engage: true,
            },
            Encounter::Result(_) => PlayerCommand::AcknowledgeBattle,
            _ => return Err("Unexpected encounter in a strategic crisis campaign".into()),
        };
        g.apply_command(c, owner, command)?;
    }
    Ok(())
}
fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let dir = args.next().unwrap_or_else(|| "saves/m7".into());
    let first = args.next().map(|s| s.parse()).transpose()?.unwrap_or(8);
    let count = args.next().map(|s| s.parse()).transpose()?.unwrap_or(1);
    let c =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    std::fs::create_dir_all(&dir)?;
    for seed in first..first + count {
        let mut g = GameState::found_empire(
            &c,
            GalaxyConfig {
                seed,
                size_id: "small".into(),
                empire_count: 1,
                player_race_id: "human".into(),
            },
            Civilization::Advanced,
            ShipRules::Strategic,
            Difficulty::Average,
            CampaignOptions {
                random_events: true,
                antaran_attacks: false,
            },
            &Founding::historical(),
        )?;
        let a = g.player_empire();
        // Fund local research before a warning. All starting colonies remain in normal play.
        let colonies: Vec<_> = g
            .colonies()
            .values()
            .filter(|col| col.owner == a)
            .map(|col| col.id)
            .collect();
        for id in colonies {
            let col = &g.colonies()[&id];
            if col.jobs(Job::Scientist) == 0
                && let Some(r) = col
                    .residents
                    .iter()
                    .find(|r| r.job == Job::Worker && r.specialty.is_none())
            {
                g.apply_command(
                    &c,
                    a,
                    PlayerCommand::AssignResident {
                        colony_id: id,
                        resident_id: r.id,
                        job: Job::Scientist,
                    },
                )?;
            }
        }
        let mut anomaly = false;
        for _ in 0..420 {
            turn(&mut g, &c)?;
            if !anomaly && let Some(e) = g.galactic_events().active.get("time_anomaly") {
                let col = g
                    .colonies()
                    .values()
                    .find(|col| Some(col.star_id) == e.star)
                    .unwrap();
                let id = col.id;
                let y = g.colony_yields(&c, id)?;
                println!(
                    "seed {seed} turn {} anomaly colony {}: {} PP, {} RP",
                    g.turn(),
                    id.0,
                    y.production,
                    y.research
                );
                g.save_to_file(Path::new(&dir).join(format!("anomaly-{seed}.json")))?;
                let mut resumed = GameState::load_from_json(&g.save_to_json()?)?;
                while resumed
                    .galactic_events()
                    .active
                    .contains_key("time_anomaly")
                {
                    turn(&mut resumed, &c)?;
                }
                let y = resumed.colony_yields(&c, id)?;
                println!(
                    "turn {} restored: {} PP, {} RP",
                    resumed.turn(),
                    y.production,
                    y.research
                );
                anomaly = true;
            }
            if let Some(e) = g.galactic_events().active.get("supernova")
                && e.initial > 0
            {
                let star = e.star.unwrap();
                let targets: Vec<_> = g
                    .colonies()
                    .values()
                    .filter(|col| col.star_id == star)
                    .map(|col| col.id)
                    .collect();
                if targets.iter().any(|id| {
                    g.colonies()[id]
                        .residents
                        .iter()
                        .any(|r| r.specialty.is_some())
                }) {
                    break;
                }
                let passive = targets.iter().try_fold(0, |sum, id| {
                    g.colony_yields(&c, *id).map(|y| sum + y.research)
                })?;
                let mut abandon = g.clone();
                for &id in &targets {
                    let col = &abandon.colonies()[&id];
                    let n = col.population();
                    let farmers = col.jobs(Job::Farmer);
                    abandon.apply_command(
                        &c,
                        a,
                        PlayerCommand::SetPopulationJobs {
                            colony_id: id,
                            farmers,
                            workers: n - farmers,
                            scientists: 0,
                        },
                    )?;
                }
                let diverted = targets.iter().try_fold(0, |sum, id| {
                    abandon.colony_yields(&c, *id).map(|y| sum + y.research)
                })?;
                if diverted * e.turns >= e.initial {
                    break;
                }
                println!(
                    "seed {seed}, turn {} star {} {:?}. Budget {} RP / {} turns. Current scientists supply {passive} RP/turn; withdrawing them leaves {diverted}.",
                    g.turn(),
                    g.stars()[&star].name,
                    targets,
                    e.initial,
                    e.turns
                );
                let path = Path::new(&dir).join(format!("crisis-{seed}.json"));
                g.save_to_file(&path)?;
                let mut keep = GameState::load_from_file(&path)?;
                let mut replay = g.clone();
                for _ in 0..=e.turns {
                    turn(&mut keep, &c)?;
                    turn(&mut replay, &c)?;
                    turn(&mut abandon, &c)?;
                }
                assert_eq!(keep, replay);
                let survivors = |game: &GameState| {
                    targets
                        .iter()
                        .filter(|id| game.colonies().contains_key(id))
                        .count()
                };
                println!(
                    "turn {}: maintained research {} surviving colonies, {} BC; reassigned scientists {} surviving colonies, {} BC",
                    keep.turn(),
                    survivors(&keep),
                    keep.empires()[&a].treasury,
                    survivors(&abandon),
                    abandon.empires()[&a].treasury
                );
                if survivors(&keep) == targets.len() && survivors(&abandon) == 0 {
                    return Ok(());
                }
                break;
            }
        }
    }
    Err("No divergent supernova in requested seed range".into())
}
