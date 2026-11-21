//! Interactive widescreen desktop client for Antares.

use clap::Parser;
use std::path::PathBuf;

#[derive(Debug, Parser)]
#[command(
    name = "antares",
    about = "Antares — Widescreen Master of Orion II Engine"
)]
struct Cli {
    /// Explicit path to a Master of Orion II data directory (read-only).
    #[arg(long)]
    data_dir: Option<PathBuf>,

    /// Load a JSON save file directly on startup.
    #[arg(long)]
    save: Option<PathBuf>,

    /// Ignore any installed MOO2 LBX assets and use procedural fallback sprites.
    #[arg(long)]
    procedural_only: bool,
}

fn main() {
    let _cli = Cli::parse();
    let _ = antares_sim::SAVE_VERSION;
    let _ = antares_assets::RgbaImage::filled(1, 1, [0, 0, 0, 255]);
    println!(
        "Antares workspace scaffold ready. Implement COR-1545, COR-1546, and COR-1547 for M1."
    );
}
