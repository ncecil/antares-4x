//! Replay an earned Council and the branch into final war.
use antares_sim::*;
use std::{error::Error, path::PathBuf};
type Result<T> = std::result::Result<T, Box<dyn Error>>;
fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) -> Result<()> {
    g.apply_command(c, g.player_empire(), cmd)?;
    Ok(())
}
fn step(g: &mut GameState, c: &ContentRegistry) -> Result<()> {
    let cmd = match g.encounter() {
        Some(Encounter::Targets(ts)) => PlayerCommand::DecideBattle {
            target: ts[0],
            engage: true,
        },
        Some(Encounter::Tactical(_)) => PlayerCommand::Tactical(TacticalCommand::Finish),
        Some(Encounter::Result(_)) => PlayerCommand::AcknowledgeBattle,
        Some(Encounter::Orbit(o)) => PlayerCommand::Orbit(if o.result.is_some() {
            OrbitOrder::Continue
        } else {
            OrbitOrder::Refrain
        }),
        None => g
            .pending_frames(g.player_empire())
            .next()
            .map_or(PlayerCommand::EndTurn, |i| PlayerCommand::ResolveFrame {
                incident: i.id,
                frame: false,
            }),
    };
    order(g, c, cmd)
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let dir = PathBuf::from(args.first().map_or("saves/m7", String::as_str));
    let seed = args.get(1).map_or(Ok(2), |s| s.parse::<u64>())?;
    let players = args.get(2).map_or(Ok(3), |s| s.parse::<usize>())?;
    let c = ContentRegistry::load("data/vanilla")?;
    let mut game = GameState::found_empire(
        &c,
        GalaxyConfig {
            seed,
            size_id: "small".into(),
            empire_count: players,
            player_race_id: "human".into(),
        },
        Civilization::Advanced,
        ShipRules::Strategic,
        Difficulty::Average,
        CampaignOptions {
            random_events: false,
            antaran_attacks: false,
        },
        &Founding::historical(),
    )?;
    let human = game.player_empire();
    let human_victory = args.get(3).is_some_and(|arg| arg == "human");
    let mut surrendered = false;
    while game.turn() < 170 && game.ending().is_none() {
        if !human_victory
            && !surrendered
            && game.encounter().is_none()
            && game.council().meeting.is_none()
        {
            let other = game.empires().keys().copied().find(|id| {
                *id != human && game.deal_choices(&c, human, *id).contains(&Deal::Surrender)
            });
            if let Some(other) = other {
                let mut branch = game.clone();
                let before = branch.turn();
                branch.save_to_file(dir.join("surrender-decision.json"))?;
                order(
                    &mut branch,
                    &c,
                    PlayerCommand::OfferDeal {
                        other,
                        deal: Deal::Surrender,
                    },
                )?;
                branch.save_to_file(dir.join("surrender-ordered.json"))?;
                while branch.ending().is_none() && branch.turn() <= before + 2 {
                    step(&mut branch, &c)?;
                }
                println!(
                    "Surrender T{before} to {} -> T{} {:?}, score {:?}",
                    other.0,
                    branch.turn(),
                    branch.ending(),
                    branch.game_score(&c, human)
                );
                branch.save_to_file(dir.join("surrender-ending.json"))?;
                surrendered = true;
            }
        }
        if let Some(m) = game.council().meeting.clone() {
            if human_victory {
                let choice = m.nominees.contains(&human).then_some(human);
                let mut voted = game.clone();
                order(&mut voted, &c, PlayerCommand::CastBallot(choice))?;
                if voted.council().meeting.as_ref().and_then(Meeting::winner) == Some(human) {
                    game.save_to_file(dir.join("human-ballot.json"))?;
                    order(
                        &mut voted,
                        &c,
                        PlayerCommand::CouncilRuling(CouncilDecision::Accept),
                    )?;
                    println!(
                        "Human elected T{} with {:?}, score {:?}",
                        game.turn(),
                        m.ballots,
                        voted.game_score(&c, human)
                    );
                    return Ok(());
                }
                order(
                    &mut voted,
                    &c,
                    PlayerCommand::CouncilRuling(CouncilDecision::Return),
                )?;
                game = voted;
                continue;
            }
            let enemy = m.nominees.iter().copied().find(|id| {
                *id != human
                    && m.tally[m.nominees.iter().position(|e| e == id).unwrap()] + m.human_votes
                        >= m.threshold()
            });
            if let Some(enemy) = enemy {
                game.save_to_file(dir.join("council-decision.json"))?;
                println!(
                    "Seed {seed} T{} treasury {} votes {:?} totals {:?} human {} threshold {} ballots {:?}",
                    game.turn(),
                    game.empires()[&human].treasury,
                    m.nominees,
                    m.tally,
                    m.human_votes,
                    m.threshold(),
                    m.ballots
                );
                let mut abstain = game.clone();
                order(&mut abstain, &c, PlayerCommand::CastBallot(None))?;
                order(
                    &mut abstain,
                    &c,
                    PlayerCommand::CouncilRuling(CouncilDecision::Return),
                )?;
                println!("Returned T{}", abstain.turn());
                order(&mut game, &c, PlayerCommand::CastBallot(Some(enemy)))?;
                game.save_to_file(dir.join("council-ruling.json"))?;
                let mut accept = game.clone();
                order(
                    &mut accept,
                    &c,
                    PlayerCommand::CouncilRuling(CouncilDecision::Accept),
                )?;
                accept.save_to_file(dir.join("council-accepted.json"))?;
                println!(
                    "Accepted {:?} score {:?}",
                    accept.ending(),
                    accept.game_score(&c, human)
                );
                let assets = |g: &GameState, id| {
                    (
                        g.colonies().values().filter(|i| i.owner == id).count(),
                        g.ships().values().filter(|i| i.owner == id).count(),
                        g.empires()[&id].treasury,
                    )
                };
                println!("Opponent {} before {:?}", enemy.0, assets(&game, enemy));
                order(
                    &mut game,
                    &c,
                    PlayerCommand::CouncilRuling(CouncilDecision::Refuse),
                )?;
                println!(
                    "After consolidation {:?}, war {}",
                    assets(&game, enemy),
                    game.at_war(human, enemy)
                );
                game.save_to_file(dir.join("final-war.json"))?;
                let target = game.turn() + 1;
                while game.turn() < target {
                    step(&mut game, &c)?;
                }
                println!(
                    "Contested T{} opponent {:?} human {:?}",
                    game.turn(),
                    assets(&game, enemy),
                    assets(&game, human)
                );
                return Ok(());
            }
            order(&mut game, &c, PlayerCommand::CastBallot(None))?;
            order(
                &mut game,
                &c,
                PlayerCommand::CouncilRuling(CouncilDecision::Return),
            )?;
        } else {
            step(&mut game, &c)?;
        }
    }
    Err("No qualifying foreign ballot in this run".into())
}
