use crate::economy::amount;
use crate::*;

impl GameState {
    pub fn project_cost(
        &self,
        content: &ContentRegistry,
        colony: &Colony,
        item: &BuildItem,
    ) -> Result<i32, CommandError> {
        let (base, _) = item.definition(content)?;
        if let BuildItem::Ship(key) = item {
            let e = &self.empires[&colony.owner];
            return if let Some(entry) = e.stock_design(key) {
                Ok(e.fit_quote(content, &entry.current.fit)?.price)
            } else {
                Ok(e.ship_price(content, base))
            };
        }
        let BuildItem::Building(id) = item else {
            return Ok(base);
        };
        let b = &content.buildings[id];
        let replacement = b
            .replaces
            .iter()
            .filter(|id| colony.buildings.contains(*id) && b.id != "core_waste_dump")
            .map(|id| content.buildings[id].cost)
            .max()
            .unwrap_or(0);
        let improvements = if b.kind == BuildingKind::Terraform {
            self.planets[&colony.planet_id].terraform_count
        } else {
            0
        };
        amount(i64::from(base - replacement) + 250 * i64::from(improvements))
    }
    pub fn check_product(
        &self,
        c: &ContentRegistry,
        col: &Colony,
        item: &BuildItem,
    ) -> Result<(), CommandError> {
        let (_, tech) = item.definition(c)?;
        let e = &self.empires[&col.owner];
        if let Some(tech) = tech
            && !e.known_techs.contains(tech)
        {
            return Err(CommandError::MissingTech(tech.into()));
        }
        let climate = self.effective_climate(col);
        let ok = match item {
            BuildItem::Design(o) => {
                if o.owner != col.owner {
                    return Err(CommandError::NotOwner);
                }
                if e.design_offer(c, o.id)? != *o {
                    return Err(CommandError::StaleDesign);
                }
                if e.ship_rules == ShipRules::Tactical {
                    let free = e.fit_quote(c, &e.library[&o.id].current.fit)?.free_space();
                    if free < 0 {
                        return Err(CommandError::InsufficientSpace(-free));
                    }
                }
                return self.check_product(c, col, &BuildItem::Ship(o.hull.clone()));
            }
            BuildItem::Reserved(r) => {
                if r.colony != col.id || r.owner != col.owner || !col.build_queue.contains(item) {
                    return Err(CommandError::InvalidReservation);
                }
                true
            }
            BuildItem::Ship(id) => {
                if id == "transport" && !col.buildings.contains("marine_barracks") {
                    return Err(CommandError::Order("Troop transports need Marine Barracks"));
                }
                if c.hulls[id].command_points >= 3
                    && !["star_base", "battlestation", "star_fortress"]
                        .iter()
                        .any(|k| col.buildings.contains(*k))
                {
                    return Err(CommandError::Order("This hull needs a Star Base or better"));
                }
                for key in ["nuclear_drive", "standard_fuel_cells"] {
                    if !e.known_techs.contains(key) {
                        return Err(CommandError::MissingTech(key.into()));
                    }
                }
                true
            }

            BuildItem::Project(id) => match c.projects[id].kind {
                ProjectKind::Android(_) => self.population_room(c, col, &Species::Android)?,
                _ => true,
            },
            BuildItem::Site(id, site) => self.planets.get(site).is_some_and(|p| {
                p.star_id == col.star_id
                    && p.colony_id.is_none()
                    && !self.outposts.contains_key(&p.id)
                    && match c.buildings[id].kind {
                        BuildingKind::ColonyBase => p.body == Body::Planet,
                        BuildingKind::Artificial => p.body != Body::Planet,
                        _ => false,
                    }
            }),
            BuildItem::Building(id) => {
                let b = &c.buildings[id];
                if col.buildings.contains(id) {
                    return Err(CommandError::DuplicateBuilding(id.clone()));
                }
                if col.buildings.iter().any(|other| {
                    c.buildings
                        .get(other)
                        .is_some_and(|b| b.replaces.contains(id))
                }) {
                    return Err(CommandError::Order(
                        "A superior installation is already present",
                    ));
                }
                match b.kind {
                    BuildingKind::ColonyBase => self.colony_base_sites(col).next().is_some(),
                    BuildingKind::Installation => match id.as_str() {
                        "capitol" => {
                            e.race(c).government != Government::Unification
                                && !self.colonies.values().any(|world| {
                                    world.owner == col.owner && world.buildings.contains(id)
                                })
                        }
                        "holo_simulator" | "pleasure_dome" => {
                            e.race(c).government != Government::Unification
                        }
                        "dimensional_portal" => {
                            let queued_here = col.build_queue.contains(item);
                            for other in self.colonies.values().filter(|other| {
                                other.owner == col.owner
                                    && other.star_id == col.star_id
                                    && other.id != col.id
                            }) {
                                if other.buildings.contains(id) {
                                    return Err(CommandError::Order(
                                        "This system already has a Dimensional Portal",
                                    ));
                                }
                                // An old save can have competing orders. Keep the lower colony ID.
                                if (!queued_here || other.id < col.id)
                                    && other.build_queue.contains(item)
                                {
                                    return Err(CommandError::Order(
                                        "Another colony in this system has queued a Dimensional Portal",
                                    ));
                                }
                            }
                            true
                        }
                        "artemis_system_net" => !self.colonies.values().any(|world| {
                            world.owner == col.owner
                                && world.star_id == col.star_id
                                && world.buildings.contains(id)
                        }),
                        _ => true,
                    },
                    BuildingKind::Soil => {
                        !self.planets[&col.planet_id].soil_enriched && climate.supports_farming()
                    }
                    BuildingKind::Terraform => matches!(
                        climate,
                        PlanetClimate::Barren
                            | PlanetClimate::Desert
                            | PlanetClimate::Tundra
                            | PlanetClimate::Ocean
                            | PlanetClimate::Swamp
                            | PlanetClimate::Arid
                    ),
                    BuildingKind::Gaia => climate == PlanetClimate::Terran,
                    _ => false,
                }
            }
        };
        if ok {
            Ok(())
        } else {
            Err(CommandError::Order(
                "This project is unavailable at this site",
            ))
        }
    }
    pub fn colony_base_sites(&self, col: &Colony) -> impl Iterator<Item = PlanetId> + '_ {
        self.stars[&col.star_id]
            .planets
            .iter()
            .copied()
            .filter(|id| {
                let p = &self.planets[id];
                p.body == Body::Planet && p.colony_id.is_none() && !self.outposts.contains_key(id)
            })
    }
    pub fn offers(&self, c: &ContentRegistry, col: &Colony) -> Vec<BuildItem> {
        let mut pool = Vec::new();
        for b in c.buildings.values() {
            if b.kind == BuildingKind::Artificial {
                pool.extend(
                    self.stars[&col.star_id]
                        .planets
                        .iter()
                        .map(|id| BuildItem::Site(b.id.clone(), *id)),
                );
            } else {
                pool.push(BuildItem::Building(b.id.clone()));
            }
        }
        pool.extend(c.projects.keys().cloned().map(BuildItem::Project));
        let e = &self.empires[&col.owner];
        pool.extend(
            c.hulls
                .keys()
                .filter(|k| {
                    !c.equipment.templates.iter().any(|t| t.id == ***k)
                        && !c.equipment.classes.iter().any(|h| h.id == ***k)
                })
                .cloned()
                .map(BuildItem::Ship),
        );
        pool.extend(
            e.library
                .keys()
                .filter_map(|id| e.design_offer(c, *id).ok())
                .map(BuildItem::Design),
        );
        pool.retain(|item| self.check_product(c, col, item).is_ok());
        pool
    }
    pub fn buy_quote(
        &self,
        c: &ContentRegistry,
        id: ColonyId,
    ) -> Result<(BuildItem, i32), CommandError> {
        let col = self
            .colonies
            .get(&id)
            .ok_or(CommandError::UnknownColony(id))?;
        if col.blockaded {
            return Err(CommandError::Blockaded);
        }
        let head = col
            .build_queue
            .first()
            .ok_or(CommandError::Order("Choose a finite project"))?;
        self.check_product(c, col, head)?;
        let cost = self.project_cost(c, col, head)?;
        if col.paid_work > 0 || cost <= col.production_stored {
            return Err(CommandError::Order("No remaining work to purchase"));
        }
        let mut stock = col.production_stored;
        let mut price = 0i64;
        for (end, rate) in [(cost / 10, 10), (cost / 2, 5), (cost, 2)] {
            price += i64::from((end - stock).max(0)) * rate;
            stock = stock.max(end);
        }
        Ok((head.clone(), amount(price)?))
    }
    pub fn sale_quote(
        &self,
        c: &ContentRegistry,
        col: &Colony,
        id: &str,
    ) -> Result<i32, CommandError> {
        let b = c.buildings.get(id).ok_or_else(|| missing("building", id))?;
        if !col.buildings.contains(id) || matches!(b.original_product, Some(3 | 9 | 14)) {
            return Err(CommandError::Order("This structure cannot be sold"));
        }
        if col.last_sale == Some(self.turn) {
            return Err(CommandError::Order(
                "This colony already sold a structure this turn",
            ));
        }
        Ok(b.cost / 2)
    }

    pub(crate) fn finish_building(
        &mut self,
        c: &ContentRegistry,
        colony: ColonyId,
        key: &str,
        site: Option<PlanetId>,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let col = &self.colonies[&colony];
        let planet = col.planet_id;
        let star_id = col.star_id;
        let owner = col.owner;
        let climate = self.effective_climate(col);
        let building = &c.buildings[key];
        match building.kind {
            BuildingKind::Installation => {
                let col = self.colonies.get_mut(&colony).unwrap();
                for old in &building.replaces {
                    if col.buildings.remove(old) && key == "core_waste_dump" {
                        let e = self.empires.get_mut(&owner).unwrap();
                        e.treasury =
                            amount(i64::from(e.treasury) + i64::from(c.buildings[old].cost))?;
                    }
                }
                col.buildings.insert(key.into());
            }
            BuildingKind::Soil => self.planets.get_mut(&planet).unwrap().soil_enriched = true,
            BuildingKind::Gaia => {
                self.planets.get_mut(&planet).unwrap().climate = PlanetClimate::Gaia
            }
            BuildingKind::Terraform => {
                use PlanetClimate::*;
                let p = self.planets.get_mut(&planet).unwrap();
                p.climate = match climate {
                    Barren => match p.orbit {
                        0 | 1 => Desert,
                        3.. => Tundra,
                        _ if self.rng.index(2) == 0 => Desert,
                        _ => Tundra,
                    },
                    Desert => Arid,
                    Tundra => Swamp,
                    Ocean | Swamp | Arid => Terran,
                    _ => return Err(CommandError::Order("World already improved")),
                };
                p.terraform_count += 1;
            }
            BuildingKind::ColonyBase => {
                let target = site.or_else(|| {
                    (!self.empires[&owner].is_human)
                        .then(|| self.colony_base_sites(col).next())
                        .flatten()
                });
                if let Some(planet_id) = target {
                    let colony_id = self.found_colony(c, owner, planet_id)?;
                    events.push(TurnEvent::ColonyFounded {
                        colony_id,
                        planet_id,
                        star_id,
                    });
                } else {
                    self.colonies.get_mut(&colony).unwrap().completed_bases = col
                        .completed_bases
                        .checked_add(1)
                        .ok_or(CommandError::LimitReached)?;
                }
            }
            BuildingKind::Artificial => {
                let site = site.ok_or(CommandError::Order("Select an orbit"))?;
                let p = self
                    .planets
                    .get_mut(&site)
                    .ok_or(CommandError::UnknownPlanet(site))?;
                p.size = if p.body == Body::GasGiant {
                    PlanetSize::Huge
                } else {
                    PlanetSize::Large
                };
                p.body = Body::Planet;
                p.climate = PlanetClimate::Barren;
                p.gravity = Gravity::Normal;
                p.richness = MineralRichness::Abundant;
                p.special = Special::None;
                p.soil_enriched = false;
                p.terraform_count = 0;
                p.variant = self.rng.index(3) as u8;
            }
            _ => return Err(CommandError::Order("This product cannot be built")),
        }
        events.push(TurnEvent::BuildingCompleted {
            turn: self.turn,
            colony_id: colony,
            star_id,
            building_id: key.into(),
        });
        Ok(())
    }
    pub(crate) fn next_project(
        &mut self,
        c: &ContentRegistry,
        id: ColonyId,
        completed: Option<BuildItem>,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        let col = &self.colonies[&id];
        let owner = col.owner;
        let mut queue: Vec<_> = col
            .build_queue
            .iter()
            .filter(|i| self.check_product(c, col, i).is_ok())
            .cloned()
            .collect();
        let completed = match completed {
            Some(BuildItem::Reserved(r)) => self.renew_order(c, &r),
            other => other,
        };
        let expired = completed
            .as_ref()
            .is_some_and(|i| col.repeat && self.check_product(c, col, i).is_err());
        let repeat = completed.filter(|i| col.repeat && self.check_product(c, col, i).is_ok());
        if let Some(item) = repeat {
            queue.push(item);
        }
        if queue.is_empty() && col.auto_build {
            let y = self.local_yields(c, id)?;
            let empire = &self.empires[&owner];
            let race = empire.race(c);
            let planet = &self.planets[&col.planet_id];
            let summary = self.empire_summary(c, owner)?;
            let wealth = if empire.treasury >= 1500 {
                ((summary.net_income.max(0) / 64) as u32).isqrt().min(10) as usize
            } else {
                0
            };
            let ordinary_garrison = matches!(
                race.government,
                Government::Dictatorship | Government::Feudal
            );
            let needs = |id: &str, tech: &str| {
                !col.buildings.contains(id) && empire.known_techs.contains(tech)
            };
            let delay = needs("automated_factory", "automated_factories")
                && (planet.richness as u8) < MineralRichness::Rich as u8
                || ordinary_garrison
                    && (needs("marine_barracks", "marine_barracks")
                        || needs("armor_barracks", "armor_barracks"));
            let n = col.population() as usize;
            let capacity = y.max_population as usize;
            let food_base = 2 * self.effective_climate(col).food_per_farmer()
                + 2 * i32::from(planet.soil_enriched);
            let shortage = (-summary.food_net).max(0) as usize;
            let conquered = col.residents.iter().any(|r| r.conquered);
            let mut weighted = Vec::new();
            // The governor only weights buildings and Trade Goods. Quoting the entire
            // design library for each idle colony makes large settled empires expensive.
            let candidates = c
                .buildings
                .values()
                .filter(|b| !matches!(b.kind, BuildingKind::Artificial | BuildingKind::ColonyBase))
                .map(|b| BuildItem::Building(b.id.clone()))
                .chain(
                    c.projects
                        .values()
                        .filter(|p| p.kind == ProjectKind::TradeGoods)
                        .map(|p| BuildItem::Project(p.id.clone())),
                );
            for item in candidates.filter(|item| self.check_product(c, col, item).is_ok()) {
                let weight = match &item {
                    BuildItem::Building(k) => match k.as_str() {
                        "armor_barracks" => {
                            6 * usize::from(
                                ordinary_garrison && !col.buildings.contains("marine_barracks"),
                            ) + usize::from(conquered)
                                + wealth / 2
                        }
                        "marine_barracks" => {
                            12 * usize::from(
                                ordinary_garrison && !col.buildings.contains("armor_barracks"),
                            ) + 3 * usize::from(conquered)
                                + wealth
                        }
                        "artemis_system_net" | "warp_interdictor" if !delay => wealth / 2,
                        "astro_university" => 5,
                        "automated_factory" => n + 13,
                        "deep_core_mine" => n + 12,
                        "robo_miner_plant" => n + 5,
                        "star_base" | "battlestation" | "star_fortress" if !delay => {
                            wealth
                                + (summary.command_used + 1 - summary.command_capacity).max(0)
                                    as usize
                        }
                        "capitol" => 100,
                        "cloning_center" if !delay => wealth / 2,
                        "biospheres" if !delay => 18,
                        "research_lab" if !delay => 5,
                        "supercomputer" if !delay => 8,
                        "autolab" | "galactic_cybernet" if !delay => 11,
                        "atmosphere_renewer" | "pollution_processor" | "core_waste_dump"
                            if y.cleanup >= 11 && (k != "core_waste_dump" || !delay) =>
                        {
                            (y.cleanup as usize).isqrt()
                        }
                        "hydroponic_farm" if y.food_demand > 0 => {
                            (match food_base {
                                0 => 12,
                                1 => 11,
                                2 => 10,
                                _ => 6,
                            }) + shortage
                        }
                        "subterranean_farms" if !delay && y.food_demand > 0 => {
                            (match food_base {
                                0 => 13,
                                1 => 12,
                                2 => 10,
                                _ => 7,
                            }) + shortage
                        }
                        "food_replicators" if y.food_demand > 0 => {
                            if shortage > 0 {
                                8
                            } else {
                                4
                            }
                        }
                        "gaia_transformation" => wealth,
                        "holo_simulator" if n > 2 || wealth > 0 && n > 1 => 10,
                        "pleasure_dome" if n > 2 || wealth > 0 && n > 1 => 16,
                        "radiation_shield" | "flux_shield" | "barrier_shield"
                        | "ground_batteries" | "missile_base" | "stellar_converter"
                        | "fighter_garrison"
                            if !delay =>
                        {
                            wealth
                        }
                        "gravity_generator" => match (planet.gravity, race.gravity) {
                            (Gravity::High, g) if g != Gravity::High => 6,
                            (Gravity::Low, g) if g != Gravity::Low => 3,
                            (Gravity::Normal, Gravity::Low) => 3,
                            _ => 0,
                        },
                        "stock_exchange" if !delay && n >= 5 => (n + capacity) / 3,
                        "spaceport" if !delay && n >= 3 => (n + capacity) / 3,
                        "recyclotron" => (capacity + 2 * n) / 3 + 2 * usize::from(!race.tolerant),
                        "robotic_factory" => 12,
                        "soil_enrichment" if !delay && food_base > 0 && y.food_demand > 0 => {
                            if shortage > 0 {
                                5
                            } else {
                                3
                            }
                        }
                        "weather_controller" if !delay && food_base > 0 && y.food_demand > 0 => {
                            if shortage > 0 {
                                10
                            } else {
                                5
                            }
                        }
                        "space_academy" if !delay && (y.production > 16 || n > 4 || wealth > 0) => {
                            ((y.production - 15) as u32).isqrt() as usize
                        }
                        "terraforming" if !delay => {
                            wealth
                                + match planet.climate {
                                    PlanetClimate::Barren => 2,
                                    PlanetClimate::Swamp if !race.aquatic => 6,
                                    PlanetClimate::Ocean if !race.aquatic => 4,
                                    PlanetClimate::Arid | PlanetClimate::Desert => 1,
                                    PlanetClimate::Tundra if race.aquatic => 1,
                                    _ => 0,
                                }
                        }
                        _ => 0,
                    },
                    BuildItem::Project(k) if c.projects[k].kind == ProjectKind::TradeGoods => 1,
                    _ => 0,
                }
                .min(1000);
                if weight > 0 {
                    weighted.push((item, weight));
                }
            }
            let max = weighted.iter().map(|v| v.1).max().unwrap_or(0);
            weighted.retain(|v| {
                v.1 * if self.empires[&owner].is_human {
                    2
                } else {
                    6 - self.difficulty as usize
                } >= max
            });
            if y.max_population >= 3 * col.population()
                && let Some(p) = c.projects.values().find(|p| p.kind == ProjectKind::Housing)
            {
                weighted.push((
                    BuildItem::Project(p.id.clone()),
                    (3 * (y.max_population - col.population()) as usize).isqrt(),
                ));
            }
            weighted.sort_by_key(|(item, _)| match item {
                BuildItem::Building(key) => c.buildings[key].original_product.unwrap_or(0),
                BuildItem::Project(key) if c.projects[key].kind == ProjectKind::Housing => 49,
                _ => 50,
            });
            let sum = weighted.iter().map(|v| v.1).sum();
            if sum > 0 {
                let mut roll = self.rng.index(sum);
                for (item, w) in weighted {
                    if roll < w {
                        events.push(TurnEvent::ColonyReport {
                            turn: self.turn,
                            owner,
                            colony: id,
                            report: ColonyReport::Construction(format!(
                                "Auto Build selected {}",
                                item.label(c)
                            )),
                        });
                        queue.push(item);
                        break;
                    }
                    roll -= w;
                }
            }
        }
        let lost_head = col.paid_work > 0 && col.build_queue.first() != queue.first();
        let queue = self.reserve_queue(c, id, queue)?;
        let col = self.colonies.get_mut(&id).unwrap();
        if lost_head {
            if matches!(col.build_queue.first(), Some(BuildItem::Building(id)) if id == "dimensional_portal")
            {
                // Preserve purchased production when reconciling competing legacy orders.
                col.production_stored =
                    amount(i64::from(col.production_stored) + i64::from(col.paid_work))?;
            }
            col.paid_work = 0;
        }
        if expired {
            col.repeat = false;
        }
        col.build_queue = queue;
        Ok(())
    }
}
impl BuildItem {
    pub fn label<'a>(&'a self, c: &'a ContentRegistry) -> &'a str {
        match self {
            Self::Site(k, _) | Self::Building(k) => c.buildings.get(k).map(|b| b.name.as_str()),
            Self::Design(o) => Some(o.name.as_str()),
            Self::Reserved(r) => Some(r.name.as_str()),
            Self::Ship(k) => c.hulls.get(k).map(|h| h.name.as_str()),
            Self::Project(k) => c.projects.get(k).map(|p| p.name.as_str()),
        }
        .unwrap_or("Unknown project")
    }
}
