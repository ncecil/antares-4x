//! Buy the queued frontier Farm through the same quote and command as the client.
use antares_sim::{ContentRegistry, GameState, PlayerCommand};
use std::{error::Error, path::Path};

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "saves/m2/frontier.json".into());
    let catalog =
        ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))?;
    let mut game = GameState::load_campaign_json(&std::fs::read_to_string(path)?, Some(&catalog))?;
    let owner = game.player_empire();
    let colony_id = game
        .colonies()
        .values()
        .find(|col| col.owner == owner && col.name == "Caph 4")
        .ok_or("expected Caph 4 in the M2 frontier checkpoint")?
        .id;
    let (head, price) = game.buy_quote(&catalog, colony_id)?;
    game.apply_command(
        &catalog,
        owner,
        PlayerCommand::Buy {
            colony_id,
            head,
            price,
        },
    )?;
    std::fs::create_dir_all("saves/m15")?;
    game.save_to_file("saves/m15/completion.json")?;
    Ok(())
}
