//! Earn two release-candidate victories from public New Game and player commands.
use antares_sim::*;
use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
};
type ResultOf<T> = Result<T, Box<dyn std::error::Error>>;
fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> ResultOf<()> {
    g.apply_command(c, g.player_empire(), cmd)?;
    Ok(())
}
// Send settlers to surveyed worlds, scout nearby stars, and build bases before new ships.
fn expansion(g: &GameState, c: &ContentRegistry) -> Option<PlayerCommand> {
    let p = g.player_empire();
    for col in g
        .colonies()
        .values()
        .filter(|col| col.owner == p && col.completed_bases > 0)
    {
        if let Some(planet) = g.colony_base_sites(col).next() {
            return Some(PlayerCommand::DeployColonyBase {
                colony: col.id,
                planet,
            });
        }
    }
    for (ship, target) in g.missions() {
        if g.ships()[ship].owner == p
            && g.fleet_of(*ship)
                .is_some_and(|f| f.location == FleetLocation::Orbiting(g.planets()[target].star_id))
        {
            return Some(PlayerCommand::DecideSettlement {
                ship: *ship,
                accept: g.settlement_eligible(p, *target, false),
            });
        }
    }
    for f in g
        .fleets()
        .values()
        .filter(|f| f.owner == p && matches!(f.location, FleetLocation::Orbiting(_)))
    {
        let settler = f
            .ships
            .iter()
            .find(|id| c.hulls()[&g.ships()[id].hull_id].can_colonize);
        if let Some(ship) = settler
            && !g.missions().contains_key(ship)
        {
            let site = g
                .planets()
                .values()
                .filter(|q| {
                    g.settlement_order(c, p, *ship, q.id).is_ok()
                        && !g.missions().values().any(|active| *active == q.id)
                })
                .max_by_key(|q| {
                    (
                        !g.supply_stars(p).contains(&q.star_id),
                        q.size as i32,
                        std::cmp::Reverse(q.id),
                    )
                });
            if let Some(site) = site {
                return Some(PlayerCommand::DispatchSettler {
                    ship: *ship,
                    target: site.id,
                });
            }
        }
        if f.ships.iter().any(|s| g.missions().contains_key(s)) {
            continue;
        }
        let dest = g
            .stars()
            .values()
            .filter(|s| !g.charted(p, s.id) && g.is_star_in_fuel_range(c, p, f.id, s.id))
            .min_by_key(|s| (g.fleet_eta_turns(c, f.id, s.id), s.id));
        if let Some(s) = dest {
            return Some(PlayerCommand::MoveFleet {
                fleet_id: f.id,
                destination: s.id,
            });
        }
    }
    for col in g
        .colonies()
        .values()
        .filter(|col| col.owner == p && !col.outpost && col.build_queue.is_empty())
    {
        if col.id == ColonyId(0) && !col.buildings.contains("solar_foundry") {
            continue;
        }
        if let Some(item) = g.offers(c, col).into_iter().find(|it| {
            matches!(it,BuildItem::Building(key) if key=="colony_base")
                && !g
                    .colonies()
                    .values()
                    .any(|other| other.star_id == col.star_id && other.build_queue.contains(it))
        }) {
            return Some(PlayerCommand::SetBuildQueue {
                colony_id: col.id,
                queue: vec![item],
            });
        }
        if col.id == ColonyId(0)
            && g.ships()
                .values()
                .filter(|s| s.owner == p && c.hulls()[&s.hull_id].can_colonize)
                .count()
                < 2
        {
            return Some(PlayerCommand::SetBuildQueue {
                colony_id: col.id,
                queue: vec![BuildItem::Ship("colony_ship".into())],
            });
        }
    }
    None
}

fn next_order(g: &GameState, c: &ContentRegistry, modded: bool) -> PlayerCommand {
    let human = g.player_empire();
    if let Some(m) = &g.council().meeting {
        return if !m.voted {
            PlayerCommand::CastBallot(m.nominees.contains(&human).then_some(human))
        } else if m.winner() == Some(human) {
            PlayerCommand::CouncilRuling(CouncilDecision::Accept)
        } else {
            PlayerCommand::CouncilRuling(CouncilDecision::Return)
        };
    }
    if let Some(e) = g.encounter() {
        return match e {
            Encounter::Targets(ts) => PlayerCommand::DecideBattle {
                target: ts[0],
                engage: true,
            },
            Encounter::Tactical(_) => PlayerCommand::Tactical(TacticalCommand::Finish),
            Encounter::Result(_) => PlayerCommand::AcknowledgeBattle,
            Encounter::Orbit(o) => PlayerCommand::Orbit(if o.result.is_some() {
                OrbitOrder::Continue
            } else {
                OrbitOrder::Refrain
            }),
        };
    }
    if let Some(i) = g.pending_frames(human).next() {
        return PlayerCommand::ResolveFrame {
            incident: i.id,
            frame: false,
        };
    }
    if modded {
        let home = g
            .colonies()
            .get(&ColonyId(0))
            .filter(|col| col.owner == human);
        let empire = &g.empires()[&human];
        if let Some(home) = home
            && !home.buildings.contains("solar_foundry")
            && empire.known_techs.contains("furnace_optics")
            && home.build_queue.is_empty()
        {
            return PlayerCommand::SetBuildQueue {
                colony_id: home.id,
                queue: vec![BuildItem::Building("solar_foundry".into())],
            };
        }
        if empire.active_research.is_none()
            && let Some(id) = ["solar_film", "furnace_optics"]
                .into_iter()
                .find(|id| empire.can_research(c, &c.techs()[*id]))
        {
            return PlayerCommand::SelectResearch { tech_id: id.into() };
        }
        if let Some(cmd) = expansion(g, c) {
            return cmd;
        }
    }
    PlayerCommand::EndTurn
}
fn play(mut game: GameState, c: &ContentRegistry, modded: bool, out: &Path) -> ResultOf<()> {
    let human = game.player_empire();
    let mut checkpoints = BTreeSet::new();
    let mut save_once = |g: &GameState, name: &str| -> ResultOf<()> {
        if checkpoints.insert(name.to_owned()) {
            println!("T{} {name}", g.turn());
            g.save_to_file(out.join(format!("{name}.json")))?;
        }
        Ok(())
    };
    save_once(&game, "start")?;
    while game.turn() <= 350 && game.ending().is_none() {
        let cmd = next_order(&game, c, modded);
        match &cmd {
            PlayerCommand::CastBallot(Some(id)) if *id == human => {
                let m = game.council().meeting.as_ref().unwrap();
                if let Some(i) = m.nominees.iter().position(|id| *id == human)
                    && m.tally[i] + m.human_votes >= m.threshold()
                {
                    println!(
                        "T{} nominees {:?}, tally {:?}, human {} of {}",
                        game.turn(),
                        m.nominees,
                        m.tally,
                        m.human_votes,
                        m.total
                    );
                    save_once(&game, "ballot")?;
                }
            }
            PlayerCommand::CouncilRuling(CouncilDecision::Accept) => save_once(&game, "ruling")?,
            PlayerCommand::SelectResearch { tech_id } => save_once(&game, tech_id)?,
            PlayerCommand::SetBuildQueue { queue, .. }
                if queue.first() == Some(&BuildItem::Building("solar_foundry".into())) =>
            {
                save_once(&game, "build-foundry")?
            }
            PlayerCommand::DecideSettlement { accept: true, .. } => save_once(&game, "settle")?,
            _ => {}
        }
        if game
            .colonies()
            .get(&ColonyId(0))
            .is_some_and(|col| col.owner == human && col.buildings.contains("solar_foundry"))
        {
            save_once(&game, "foundry-operating")?;
        }
        if game
            .empires()
            .keys()
            .any(|other| *other != human && game.relationship(human, *other).is_some())
        {
            save_once(&game, "contact")?;
        }
        if !matches!(cmd, PlayerCommand::EndTurn) {
            println!("T{} {cmd:?}", game.turn());
        }
        order(&mut game, c, cmd)?;
    }
    if game.ending() != Some(Ending::Council(human)) {
        return Err(format!("Campaign reached T{} with {:?}", game.turn(), game.ending()).into());
    }
    save_once(&game, "ending")?;
    println!(
        "T{} {:?}, score {:?}",
        game.turn(),
        game.ending(),
        game.game_score(c, human)
    );
    Ok(())
}
fn main() -> ResultOf<()> {
    let mut args = std::env::args().skip(1);
    let modded = match args.next().as_deref() {
        Some("vanilla") => false,
        Some("heliograph") => true,
        _ => return Err("Usage: m8_playtest vanilla|heliograph OUTPUT [CAMPAIGN.json]".into()),
    };
    let dir = PathBuf::from(args.next().ok_or("Supply a checkpoint directory")?);
    let example = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../mods/heliograph");
    let packs = if modded { vec![example] } else { vec![] };
    let c = ContentRegistry::load_packs(None, &packs)?;
    let game = if let Some(path) = args.next() {
        GameState::load_campaign_json(&std::fs::read_to_string(path)?, Some(&c))?
    } else {
        GameState::found_empire(
            &c,
            GalaxyConfig {
                seed: if modded { 24 } else { 7 },
                size_id: "small".into(),
                empire_count: 3,
                player_race_id: if modded { "aerial" } else { "human" }.into(),
            },
            if modded {
                Civilization::Average
            } else {
                Civilization::Advanced
            },
            ShipRules::Strategic,
            if modded {
                Difficulty::Tutor
            } else {
                Difficulty::Average
            },
            CampaignOptions {
                random_events: false,
                antaran_attacks: false,
            },
            &Founding::historical(),
        )?
        .with_campaign_id(if modded { 24 } else { 7 })
    };
    play(game, &c, modded, &dir)
}
