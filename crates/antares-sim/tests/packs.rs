use antares_sim::*;
use std::{fs, path::PathBuf};

fn example() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../mods/heliograph")
}
fn open(paths: &[PathBuf]) -> ContentRegistry {
    ContentRegistry::load_packs(None, paths).unwrap()
}
fn campaign(c: &ContentRegistry, race: &str) -> GameState {
    GameState::new_game(
        c,
        GalaxyConfig {
            seed: 1579,
            size_id: "small".into(),
            empire_count: 2,
            player_race_id: race.into(),
        },
    )
    .unwrap()
    .with_campaign_id(1579)
}
fn order(g: &mut GameState, c: &ContentRegistry, cmd: PlayerCommand) {
    g.apply_command(c, g.player_empire(), cmd).unwrap();
}
#[test]
fn ordered_overrides_quote_real_orders_and_identify_saves() {
    let second = tempfile::tempdir().unwrap();
    fs::write(
        second.path().join("pack.toml"),
        "schema=1\nid='freight'\nversion='1'",
    )
    .unwrap();
    let hull = fs::read_to_string(example().join("hulls.toml")).unwrap();
    fs::write(second.path().join("hulls.toml"), hull.replace("400", "320")).unwrap();
    let first = [example(), second.path().into()];
    let other = [second.path().into(), example()];
    let c = open(&first);
    let d = open(&other);
    let vanilla = open(&[]);
    for (pack, expected) in [(&c, 320), (&d, 400), (&vanilla, 500)] {
        let g = campaign(pack, "human");
        let home = &g.colonies()[&ColonyId(0)];
        assert_eq!(
            g.project_cost(pack, home, &BuildItem::Ship("colony_ship".into()))
                .unwrap(),
            expected
        );
        if expected != 500 {
            assert!(g.empires().values().any(|e| e.race_id == "aerial"));
        }
    }
    let c2 = open(&first);
    let mut a = campaign(&c, "aerial");
    let mut b = campaign(&c2, "aerial");
    for _ in 0..3 {
        order(&mut a, &c, PlayerCommand::EndTurn);
        order(&mut b, &c2, PlayerCommand::EndTurn);
    }
    let save = a.save_to_json().unwrap();
    assert_eq!(save, b.save_to_json().unwrap());
    assert_eq!(a, GameState::load_campaign_json(&save, Some(&c2)).unwrap());
    for pack in [&d, &vanilla] {
        let err = GameState::load_campaign_json(&save, Some(pack))
            .unwrap_err()
            .to_string();
        assert!(err.contains(&c.packs.to_string()) && err.contains(&pack.packs.to_string()));
    }
    fs::write(second.path().join("hulls.toml"), hull.replace("400", "321")).unwrap();
    assert!(GameState::load_campaign_json(&save, Some(&open(&first))).is_err());
}
#[test]
fn example_research_unlocks_profitable_construction() {
    let c = open(&[example()]);
    let mut g = campaign(&c, "aerial");
    let home = ColonyId(0);
    let item = BuildItem::Building("solar_foundry".into());
    assert!(g.check_product(&c, &g.colonies()[&home], &item).is_err());
    for key in ["solar_film", "furnace_optics"] {
        assert!(!g.empires()[&g.player_empire()].known_techs.contains(key));
        order(
            &mut g,
            &c,
            PlayerCommand::SelectResearch {
                tech_id: key.into(),
            },
        );
        while !g.empires()[&g.player_empire()].known_techs.contains(key) {
            assert!(g.turn() < 30);
            order(&mut g, &c, PlayerCommand::EndTurn);
        }
    }
    order(
        &mut g,
        &c,
        PlayerCommand::SetBuildQueue {
            colony_id: home,
            queue: vec![item],
        },
    );
    let mut counterfactual = g.clone();
    order(
        &mut counterfactual,
        &c,
        PlayerCommand::SetBuildQueue {
            colony_id: home,
            queue: vec![],
        },
    );
    while !g.colonies()[&home].buildings.contains("solar_foundry") {
        assert!(g.turn() < 50);
        order(&mut g, &c, PlayerCommand::EndTurn);
        order(&mut counterfactual, &c, PlayerCommand::EndTurn);
    }
    assert_eq!(
        g.colony_yields(&c, home).unwrap().gross_production
            - counterfactual
                .colony_yields(&c, home)
                .unwrap()
                .gross_production,
        5
    );
}
#[test]
fn invalid_overlays_name_their_source() {
    let dir = tempfile::tempdir().unwrap();
    let manifest = dir.path().join("pack.toml");
    fs::write(&manifest, "schema=1\nid='broken'\nversion='1'").unwrap();
    let field = "[[fields]]\nid='extension'\nname='Extension'\ndiscipline='Test'\nrank=1\ncost=16\nmembers=['solar_film']\n";
    let path = dir.path().join("fields.toml");
    for (text, expected) in [
        (format!("{field}previous='absent'"), "absent"),
        (format!("{field}{field}"), "duplicate"),
        (format!("{field}previous='extension'"), "Cyclic"),
    ] {
        fs::write(&path, text).unwrap();
        let err = ContentRegistry::load_packs(None, &[example(), dir.path().into()])
            .unwrap_err()
            .to_string();
        assert!(
            ["broken", "fields.toml", "extension", expected]
                .iter()
                .all(|s| err.contains(s)),
            "{err}"
        );
    }
    fs::remove_file(path).unwrap();
    fs::write(&manifest, "schema=2\nid='broken'\nversion='1'").unwrap();
    assert!(
        ContentRegistry::load_packs(None, &[dir.path().into()])
            .unwrap_err()
            .to_string()
            .contains("schema 2")
    );
}
