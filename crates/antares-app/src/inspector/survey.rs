use super::*;
use crate::hints::HoverHint;

/// Both the orbital card and the pinned details use the observer's survey.
struct WorldFacts<'a> {
    title: String,
    planet: &'a Planet,
    climate: PlanetClimate,
    population: Option<String>,
    installations: Vec<&'a Building>,
}

impl<'a> WorldFacts<'a> {
    fn new(g: &GameState, c: &'a ContentRegistry, survey: &'a Survey) -> Self {
        let p = &survey.planet;
        let viewer = g.player_empire();
        let mut title = g.planet_name(p.id, false);
        if let Some(owner) = survey.owner {
            title.push_str(&format!(" ({})", g.combatant_name(owner)));
        }
        if survey.outpost {
            title.push_str(" Outpost");
        }
        let colony = surveyed_colony(g, c, survey);
        let climate = colony.map_or(p.climate, |col| g.effective_climate(col));
        let population = if p.body != Body::Planet {
            None
        } else if let Some(col) = colony {
            g.colony_yields(c, col.id)
                .ok()
                .map(|y| format!("{}/{} pop", col.population(), y.max_population))
        } else if survey.owner.is_none() || survey.outpost {
            let empire = &g.empires()[&viewer];
            let race = empire.race(c);
            let max = p.capacity(race.aquatic, race.tolerant, race.subterranean, climate)
                + 5 * u32::from(empire.known_techs.contains("advanced_city_planning"));
            Some(format!("{max} Max Population"))
        } else {
            None
        };
        let mut installations = Vec::new();
        if let Some(col) = colony {
            for product in [41, 40, 8, 26, 27, 42, 47] {
                if let Some(building) = col
                    .buildings
                    .iter()
                    .filter_map(|key| c.buildings().get(key))
                    .find(|b| b.original_product == Some(product))
                {
                    installations.push(building);
                }
            }
        }
        Self {
            title,
            planet: p,
            climate,
            population,
            installations,
        }
    }
}

fn nonplanet(body: Body) -> Option<&'static str> {
    match body {
        Body::GasGiant => Some("Gas giant"),
        Body::AsteroidBelt => Some("Asteroid belt"),
        Body::Planet => None,
    }
}

fn special_description(special: Special) -> Option<&'static str> {
    match special {
        Special::Gold => Some("A colony here earns an extra 5 BC per turn from gold deposits."),
        Special::Gems => Some("A colony here earns an extra 10 BC per turn from gem deposits."),
        Special::Natives => Some(
            "When you colonize this world, three native farmers join the colony. Each produces 2 extra food before modifiers.",
        ),
        Special::Artifacts => Some(
            "Ancient artifacts add 2 research points per scientist each turn before modifiers.",
        ),
        Special::Orion | Special::None => None,
    }
}

pub fn world_lines(g: &GameState, c: &ContentRegistry, survey: &Survey) -> Vec<String> {
    let p = &survey.planet;
    if let Some(name) = nonplanet(p.body) {
        return vec![name.into()];
    }
    let facts = WorldFacts::new(g, c, survey);
    let mut lines = vec![facts.title, format!("{:?}, {:?}", p.size, facts.climate)];
    lines.extend(facts.population);
    let minerals = mineral_label(p.richness);
    lines.push(if p.gravity == Gravity::Normal {
        minerals.into()
    } else {
        format!("{minerals}, {:?} G", p.gravity)
    });
    lines.extend(facts.installations.iter().map(|b| b.name.clone()));
    if special_description(p.special).is_some() {
        lines.push(format!("{:?}", p.special));
    }
    lines
}

fn fact(ui: &mut Ui, category: &str, value: &str, effect: impl FnOnce() -> String) {
    let label = ui.label(category);
    label
        .union(ui.label(value))
        .hint(|| format!("{value}\n{}", effect()));
    ui.end_row();
}

fn survey_terms(ui: &mut Ui, c: &ContentRegistry, a: &Art, facts: &WorldFacts<'_>) {
    let p = facts.planet;
    if let Some(name) = nonplanet(p.body) {
        fact(ui, "Body", name, || {
            "Colony ships cannot settle here. An outpost ship can establish a base for refueling."
                .into()
        });
        return;
    }
    fact(ui, "Size", &format!("{:?}", p.size), || {
        format!(
            "With this size and climate, the world supports {} million residents before species, technologies and buildings modify capacity.",
            p.capacity(false, false, false, facts.climate)
        )
    });
    fact(ui, "Climate", &format!("{:?}", facts.climate), || {
        let food = facts.climate.food_per_farmer();
        if food == 0 {
            "Farmers need Biomorphic Fungi to grow food in this climate. Climate also affects population capacity.".into()
        } else {
            format!(
                "Each farmer produces {food} base food per turn before species and colony modifiers. Climate also affects population capacity."
            )
        }
    });
    if let Some(population) = &facts.population {
        fact(ui, "Population", population, || {
            "Population is counted in millions. The maximum is how many residents the colony can support.".into()
        });
    }
    fact(ui, "Minerals", mineral_label(p.richness), || {
        format!(
            "Each worker produces {} base industry per turn from this world's minerals, before bonuses and pollution.",
            p.richness.production_per_worker()
        )
    });
    fact(ui, "Gravity", &format!("{:?} G", p.gravity), || {
        let effect = match p.gravity {
            Gravity::Low => {
                "Normal- and high-gravity species take a 25% penalty to farming, industry and research here."
            }
            Gravity::Normal => {
                "Low-gravity species take a 25% penalty to farming, industry and research here."
            }
            Gravity::High => {
                "Low- and normal-gravity species take a 50% penalty to farming, industry and research here."
            }
        };
        format!("{effect} A Gravity Generator removes the penalty.")
    });
    for building in &facts.installations {
        fact(ui, "Installation", &building.name, || {
            building
                .requires_tech
                .as_ref()
                .and_then(|id| c.techs().get(id))
                .map(|t| crate::research::help::description(c, &a.help_topics, t).into_owned())
                .unwrap_or_else(|| {
                    format!(
                        "Colony installation with a base upkeep of {} BC per turn.",
                        building.maintenance
                    )
                })
        });
    }
    if let Some(description) = special_description(p.special) {
        fact(ui, "Special", &format!("{:?}", p.special), || {
            description.into()
        });
    }
}

pub fn planet_details(
    ctx: &Context,
    g: &GameState,
    c: &ContentRegistry,
    a: &Art,
    survey: &Survey,
) -> bool {
    let facts = WorldFacts::new(g, c, survey);
    let dialog = crate::management::utility_dialog(
        ctx,
        a,
        "planet details",
        &facts.title,
        vec2(475., 300.),
        |ui| {
            ScrollArea::vertical()
                .max_height(ui.available_height() - 40.)
                .show(ui, |ui| {
                    Grid::new("planet survey terms")
                        .spacing(vec2(18., 5.))
                        .show(ui, |ui| {
                            survey_terms(ui, c, a, &facts);
                        });
                });
            crate::management::action_key(ui, a, "Return", true).clicked()
        },
    );
    dialog.inner || dialog.should_close()
}
