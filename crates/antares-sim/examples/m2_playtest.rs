//! Reproduce both M2 checkpoints and play their continuations using player commands.
use antares_sim::*;
use std::path::Path;
struct Campaign<'a> {
    g: GameState,
    c: &'a ContentRegistry,
}
impl Campaign<'_> {
    fn order(&mut self, cmd: PlayerCommand) {
        self.g
            .apply_command(self.c, self.g.player_empire(), cmd)
            .unwrap();
    }
    fn end(&mut self) {
        self.order(PlayerCommand::EndTurn);
    }
    fn research(&mut self, key: &str) {
        let owner = self.g.player_empire();
        // Visit unfinished prerequisites in order, choosing a legal application in
        // each field. The developed campaign is Creative and receives its siblings.
        while !self.g.empires()[&owner].known_techs.contains(key) {
            let empire = &self.g.empires()[&owner];
            let completed = empire.research_fields.as_ref().unwrap();
            let mut field = self.c.research_field(key).unwrap();
            while let Some(prior) = field.previous.as_ref().filter(|p| !completed.contains(*p)) {
                field = &self.c.fields()[prior];
            }
            let selection = if field.members.iter().any(|m| m == key) {
                key.to_owned()
            } else {
                field
                    .members
                    .iter()
                    .find(|id| empire.can_research(self.c, &self.c.techs()[*id]))
                    .unwrap()
                    .clone()
            };
            self.order(PlayerCommand::SelectResearch {
                tech_id: selection.clone(),
            });
            for _ in 0..5000 {
                self.end();
                if self.g.empires()[&owner].known_techs.contains(&selection) {
                    break;
                }
            }
            assert!(
                self.g.empires()[&owner].known_techs.contains(&selection),
                "stalled research {selection}"
            );
        }
    }
    fn queue(&mut self, id: ColonyId, item: BuildItem) {
        self.order(PlayerCommand::SetBuildQueue {
            colony_id: id,
            queue: vec![item],
        });
    }
    fn finish(&mut self, id: ColonyId, item: BuildItem) {
        self.queue(id, item.clone());
        for _ in 0..3000 {
            if let Ok((head, price)) = self.g.buy_quote(self.c, id)
                && self.g.empires()[&self.g.player_empire()].treasury >= price
            {
                self.order(PlayerCommand::Buy {
                    colony_id: id,
                    head,
                    price,
                });
            }
            self.end();
            if self.g.colonies()[&id].build_queue.first() != Some(&item) {
                return;
            }
        }
        panic!("stalled construction {item:?}");
    }
    fn building(&mut self, id: ColonyId, key: &str) {
        let t = self.c.buildings()[key].requires_tech.clone().unwrap();
        self.research(&t);
        self.finish(id, BuildItem::Building(key.into()));
    }
}
fn developed(c: &ContentRegistry, out: &Path) {
    let mut a = Campaign {
        c,
        g: GameState::found_empire(
            c,
            GalaxyConfig {
                seed: 24,
                size_id: "small".into(),
                empire_count: 2,
                player_race_id: "psilon".into(),
            },
            Civilization::Average,
            ShipRules::Tactical,
            Difficulty::Average,
            CampaignOptions {
                random_events: false,
                antaran_attacks: false,
            },
            &Founding::historical(),
        )
        .unwrap(),
    };
    let home = ColonyId(0);
    let star = a.g.colonies()[&home].star_id;
    let site = |g: &GameState, filter: fn(&Planet) -> bool| {
        g.planets()
            .values()
            .find(|p| p.star_id == star && filter(p))
            .unwrap()
            .id
    };
    let desert = site(&a.g, |p| {
        p.climate == PlanetClimate::Desert && p.body == Body::Planet
    });
    let gas = site(&a.g, |p| p.body == Body::GasGiant);
    a.order(PlayerCommand::ColonizePlanet {
        fleet_id: FleetId(1),
        planet_id: desert,
    });
    let frontier = a.g.planets()[&desert].colony_id.unwrap();
    a.building(home, "research_lab");
    a.building(home, "automated_factory");
    a.finish(home, BuildItem::Project("freighter_fleet".into()));
    a.building(frontier, "soil_enrichment");
    assert!(a.g.planets()[&desert].soil_enriched);
    let desert_limit = a.g.colony_yields(c, frontier).unwrap().max_population;
    assert!(
        !a.g.offers(c, &a.g.colonies()[&frontier])
            .contains(&BuildItem::Building("soil_enrichment".into()))
    );
    a.building(frontier, "terraforming");
    assert_eq!(a.g.planets()[&desert].climate, PlanetClimate::Arid);
    let arid_limit = a.g.colony_yields(c, frontier).unwrap().max_population;
    assert!(arid_limit > desert_limit);
    assert_eq!(
        a.g.project_cost(
            c,
            &a.g.colonies()[&frontier],
            &BuildItem::Building("terraforming".into())
        )
        .unwrap(),
        500
    );
    a.building(frontier, "terraforming");
    assert_eq!(a.g.planets()[&desert].climate, PlanetClimate::Terran);
    let terran_limit = a.g.colony_yields(c, frontier).unwrap().max_population;
    assert!(terran_limit > arid_limit);
    assert!(
        !a.g.offers(c, &a.g.colonies()[&frontier])
            .contains(&BuildItem::Building("terraforming".into()))
    );
    a.building(frontier, "gaia_transformation");
    assert!(a.g.colony_yields(c, frontier).unwrap().max_population > terran_limit);
    a.research("planet_construction");
    a.finish(home, BuildItem::Site("artificial_planet".into(), gas));
    assert_eq!(a.g.planets()[&gas].body, Body::Planet);
    a.finish(home, BuildItem::Building("colony_base".into()));
    a.order(PlayerCommand::DeployColonyBase {
        colony: home,
        planet: gas,
    });
    let made = a.g.planets()[&gas].colony_id.unwrap();
    assert_eq!(a.g.colonies()[&made].population(), 1);
    for (key, job) in [
        ("android_worker", Job::Worker),
        ("android_scientist", Job::Scientist),
        ("android_farmer", Job::Farmer),
    ] {
        a.research(&format!("{key}s"));
        let upkeep = a.g.colony_yields(c, made).unwrap().industry_demand;
        a.finish(made, BuildItem::Project(key.into()));
        assert_eq!(
            a.g.colony_yields(c, made).unwrap().industry_demand,
            upkeep + 1
        );
        assert!(
            a.g.colonies()[&made]
                .residents
                .iter()
                .any(|r| r.species == Species::Android && r.specialty == Some(job))
        );
    }
    for key in [
        "hydroponic_farm",
        "biospheres",
        "autolab",
        "supercomputer",
        "astro_university",
        "robo_miner_plant",
    ] {
        a.building(home, key);
    }
    assert_eq!(a.g.planets()[&desert].climate, PlanetClimate::Gaia);
    a.research("galactic_cybernet");
    let item = BuildItem::Building("galactic_cybernet".into());
    a.queue(home, item);
    let (head, price) = a.g.buy_quote(c, home).unwrap();
    a.order(PlayerCommand::Buy {
        colony_id: home,
        head,
        price,
    });
    a.order(PlayerCommand::Policy {
        colony_id: home,
        auto_build: true,
        repeat: false,
    });
    a.g.save_to_file(out.join("developed.json")).unwrap();
    let mut copy = GameState::load_from_file(out.join("developed.json")).unwrap();
    let owner = a.g.player_empire();
    let e = a.g.apply_command(c, owner, PlayerCommand::EndTurn).unwrap();
    assert_eq!(
        e,
        copy.apply_command(c, owner, PlayerCommand::EndTurn)
            .unwrap()
    );
    assert_eq!(a.g, copy);
    println!(
        "turn {} home {} developed {} third {} next {:?}; {:?}",
        a.g.turn() - 1,
        a.g.colonies()[&home].name,
        a.g.colonies()[&frontier].name,
        a.g.colonies()[&made].name,
        a.g.colonies()[&home].build_queue,
        e
    );
    assert!(
        a.g.colonies()[&home]
            .buildings
            .contains("galactic_cybernet")
    );
    assert!(!a.g.colonies()[&home].build_queue.is_empty());
    a.order(PlayerCommand::Policy {
        colony_id: home,
        auto_build: false,
        repeat: false,
    });
    let idle_science = a.g.colony_yields(c, home).unwrap().research;
    a.queue(home, BuildItem::Project("housing".into()));
    let housing = a.g.empire_summary(c, owner).unwrap();
    a.queue(home, BuildItem::Project("trade_goods".into()));
    let trade = a.g.empire_summary(c, owner).unwrap();
    assert!(trade.net_income > housing.net_income);
    let old = a.g.empires()[&owner].freight;
    a.finish(home, BuildItem::Project("freighter_fleet".into()));
    assert_eq!(a.g.empires()[&owner].freight, old + 5);
    assert!(a.g.colonies()[&home].build_queue.is_empty());
    assert_eq!(a.g.colony_yields(c, home).unwrap().research, idle_science);
    // Research every economic prerequisite remaining in this Creative campaign.
    for tech in c
        .buildings()
        .values()
        .filter_map(|b| b.requires_tech.as_deref())
        .chain(
            c.projects()
                .values()
                .filter_map(|p| p.requires_tech.as_deref()),
        )
    {
        a.research(tech);
    }
    // Branch from the same earned technology position so replacements do not
    // hide their predecessors when checking the individual installation offers.
    for building in c
        .buildings()
        .values()
        .filter(|b| b.kind == BuildingKind::Installation)
    {
        let item = BuildItem::Building(building.id.clone());
        if a.g.colonies()[&home].buildings.contains(&building.id) {
            continue;
        }
        let mut branch = Campaign { c, g: a.g.clone() };
        assert!(
            branch
                .g
                .offers(c, &branch.g.colonies()[&home])
                .contains(&item),
            "missing earned offer {}",
            building.id
        );
        branch.finish(home, item);
        assert!(branch.g.colonies()[&home].buildings.contains(&building.id));
        let next = branch.g.colony_yields(c, home).unwrap();
        assert!(next.maintenance >= 0);
    }
}

fn frontier(c: &ContentRegistry, out: &Path) {
    let seed = 4;

    let mut g = GameState::found_empire(
        c,
        GalaxyConfig {
            seed,
            size_id: "small".into(),
            empire_count: 4,
            player_race_id: "human".into(),
        },
        Civilization::Average,
        ShipRules::Tactical,
        Difficulty::Average,
        CampaignOptions::default(),
        &Founding::historical(),
    )
    .unwrap();
    let home = g.colonies()[&ColonyId(0)].star_id;
    let owner = g.player_empire();
    let p = g
        .planets()
        .values()
        .find(|p| {
            p.star_id != home
                && p.colony_id.is_none()
                && p.body == Body::Planet
                && p.special == Special::None
                && p.climate.supports_farming()
                && g.species_limit(c, p, owner, &Species::Stock("human".into()))
                    .unwrap()
                    >= 7
                && g.fleet_eta_turns(c, FleetId(1), p.star_id)
                    .is_some_and(|eta| eta >= 2)
                && g.is_star_in_fuel_range(c, owner, FleetId(1), p.star_id)
        })
        .cloned()
        .expect("reachable frontier");
    let cmd = |g: &mut GameState, cmd| g.apply_command(c, owner, cmd).unwrap();
    let end = |g: &mut GameState| cmd(g, PlayerCommand::EndTurn);
    let jobs = |g: &mut GameState, id: ColonyId, f: u32, w: u32| {
        let n = g.colonies()[&id].population();
        cmd(
            g,
            PlayerCommand::SetPopulationJobs {
                colony_id: id,
                farmers: f,
                workers: w,
                scientists: n - f - w,
            },
        );
    };
    let queue = |g: &mut GameState, id, it| {
        cmd(
            g,
            PlayerCommand::SetBuildQueue {
                colony_id: id,
                queue: vec![it],
            },
        )
    };
    cmd(
        &mut g,
        PlayerCommand::MoveFleet {
            fleet_id: FleetId(1),
            destination: p.star_id,
        },
    );
    cmd(
        &mut g,
        PlayerCommand::SelectResearch {
            tech_id: "hydroponic_farms".into(),
        },
    );
    queue(
        &mut g,
        ColonyId(0),
        BuildItem::Project("freighter_fleet".into()),
    );
    while g.fleets()[&FleetId(1)].location != FleetLocation::Orbiting(p.star_id) {
        end(&mut g);
    }
    cmd(
        &mut g,
        PlayerCommand::ColonizePlanet {
            fleet_id: FleetId(1),
            planet_id: p.id,
        },
    );
    let dest = g.planets()[&p.id].colony_id.unwrap();
    queue(&mut g, dest, BuildItem::Project("housing".into()));
    for _ in 0..500 {
        let n = g.colonies()[&ColonyId(0)].population();
        if g.empires()[&owner].freight >= 5 {
            jobs(&mut g, ColonyId(0), (n + 5).div_ceil(2), 0);
            let n = g.colonies()[&dest].population();
            jobs(&mut g, dest, 0, n);
            if n >= 5 && g.empires()[&owner].known_techs.contains("hydroponic_farms") {
                queue(&mut g, dest, BuildItem::Building("hydroponic_farm".into()));
                end(&mut g);
                println!(
                    "seed {seed} turn {} source {} destination {} orbit {} stock {} treasury {} freight {}",
                    g.turn(),
                    home.0,
                    p.star_id.0,
                    p.orbit,
                    g.colonies()[&dest].production_stored,
                    g.empires()[&owner].treasury,
                    g.forecast(c, owner).unwrap().shipped
                );
                g.save_to_file(out.join("frontier.json")).unwrap();
                verify_frontier(c, g, dest);
                return;
            }
        }
        end(&mut g);
    }
    panic!("frontier failed to develop");
}
fn verify_frontier(c: &ContentRegistry, mut game: GameState, destination: ColonyId) {
    let owner = game.player_empire();
    let source = ColonyId(0);
    let resident = game.colonies()[&source]
        .residents
        .iter()
        .find(|r| r.job != Job::Farmer)
        .unwrap()
        .id;
    let before = game.save_to_json().unwrap();
    let terms = game
        .transfer_terms(c, owner, source, resident, destination)
        .unwrap();
    assert_eq!(terms.eta, 3);
    let (head, price) = game.buy_quote(c, destination).unwrap();
    assert_eq!(price, 155);
    assert_eq!(game.save_to_json().unwrap(), before);
    let purchase = PlayerCommand::Buy {
        colony_id: destination,
        head,
        price,
    };
    let mut leave_food = game.clone();
    leave_food
        .apply_command(c, owner, purchase.clone())
        .unwrap();
    leave_food
        .apply_command(c, owner, PlayerCommand::EndTurn)
        .unwrap();
    assert_eq!(
        leave_food.forecast(c, owner).unwrap().colonies[&destination].imports,
        3
    );

    game.apply_command(
        c,
        owner,
        PlayerCommand::Transfer {
            source,
            resident,
            destination,
            accept_loss: false,
        },
    )
    .unwrap();
    let f = game.forecast(c, owner).unwrap();
    assert_eq!(
        (f.reserved, f.shipped, f.colonies[&destination].food_net),
        (5, 0, -5)
    );
    let mut reload = GameState::load_from_json(&game.save_to_json().unwrap()).unwrap();
    let mut arrivals = 0;
    for command in std::iter::once(purchase).chain(std::iter::repeat_n(
        PlayerCommand::EndTurn,
        terms.eta as usize,
    )) {
        let events = game.apply_command(c, owner, command.clone()).unwrap();
        assert_eq!(events, reload.apply_command(c, owner, command).unwrap());
        assert_eq!(game.save_to_json().unwrap(), reload.save_to_json().unwrap());
        arrivals+=events.iter().filter(|e| matches!(e,TurnEvent::ColonyReport{report:ColonyReport::Arrival(r),..} if *r==resident)).count();
    }
    assert_eq!(arrivals, 1);
    assert!(
        game.colonies()[&destination]
            .buildings
            .contains("hydroponic_farm")
    );
    assert_eq!(game.reserved_freight(owner), 0);
    let mut campaign = Campaign { c, g: game };
    campaign.finish(source, BuildItem::Building("colony_base".into()));
    let site = campaign
        .g
        .colony_base_sites(&campaign.g.colonies()[&source])
        .next()
        .unwrap();
    campaign.order(PlayerCommand::DeployColonyBase {
        colony: source,
        planet: site,
    });
    let third = campaign.g.planets()[&site].colony_id.unwrap();
    let r = campaign.g.colonies()[&third].residents[0].id;
    campaign.order(PlayerCommand::AssignResident {
        colony_id: third,
        resident_id: r,
        job: Job::Worker,
    });
    let f = campaign.g.forecast(c, owner).unwrap();
    assert_eq!(f.colonies.len(), 3);
    let summary = campaign.g.empire_summary(c, owner).unwrap();
    let local = f
        .colonies
        .values()
        .map(|y| y.gross_income - y.maintenance)
        .sum::<i32>();
    assert_eq!(
        local + summary.food_sale - summary.command_cost - f.upkeep,
        summary.net_income
    );
    assert_eq!(
        f.colonies.values().map(|y| y.imports).sum::<i32>(),
        f.shipped as i32
    );
    assert_eq!(
        f.colonies.values().map(|y| y.exports).sum::<i32>(),
        f.shipped as i32
    );
    println!(
        "Passenger #{} arrived after {} turns. Third colony {}. Regional accounts: {} BC per turn, {} food delivered.",
        resident.0,
        terms.eta,
        campaign.g.colonies()[&third].name,
        summary.net_income,
        f.shipped
    );
}

fn main() {
    let out = std::env::args_os()
        .nth(1)
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| "saves/m2".into());
    std::fs::create_dir_all(&out).unwrap();
    let c = ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
        .unwrap();
    frontier(&c, &out);
    developed(&c, &out);
}

#[test]
fn earned_checkpoints_and_their_continuations() {
    let c = ContentRegistry::load(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla"))
        .unwrap();
    let out = tempfile::tempdir().unwrap();
    frontier(&c, out.path());
    developed(&c, out.path());
}
