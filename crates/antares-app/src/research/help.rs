use super::*;
use std::borrow::Cow;

/// Vanilla explanations are read from the player's installation. A pack can
/// replace the prose or describe a new application entirely through its rules.
pub(crate) fn description<'a>(
    c: &ContentRegistry,
    topics: &'a [String],
    tech: &'a Tech,
) -> Cow<'a, str> {
    let installed = || {
        let index = usize::from(tech.application?);
        topics.get(index).map(String::as_str)
    };
    if let Some(body) = tech
        .description
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .or_else(|| installed().map(str::trim).filter(|s| !s.is_empty()))
    {
        return Cow::Borrowed(body);
    }

    let mut effects = Vec::new();
    let bonuses = &tech.effects;
    if bonuses.unlimited_fuel {
        effects.push("Gives ships unlimited fuel range.".into());
    } else if bonuses.fuel_range_bonus > 0. {
        effects.push(format!(
            "Fuel range bonus of {} parsecs.",
            bonuses.fuel_range_bonus
        ));
    }
    if bonuses.fleet_speed_bonus > 0. {
        effects.push(format!(
            "Fleet speed bonus of {} parsecs per turn.",
            bonuses.fleet_speed_bonus
        ));
    }
    let requires = Some(tech.id.as_str());
    let products: Vec<_> = c
        .buildings()
        .values()
        .filter(|b| b.requires_tech.as_deref() == requires)
        .map(|b| b.name.as_str())
        .chain(
            c.hulls()
                .values()
                .filter(|h| h.requires_tech.as_deref() == requires)
                .map(|h| h.name.as_str()),
        )
        .chain(
            c.projects()
                .values()
                .filter(|p| p.requires_tech.as_deref() == requires)
                .map(|p| p.name.as_str()),
        )
        .collect();
    if !products.is_empty() {
        effects.push(format!("Enables construction of {}.", products.join(", ")));
    }
    let next: Vec<_> = c
        .techs()
        .values()
        .filter(|t| t.requires.contains(&tech.id))
        .map(|t| t.name.as_str())
        .collect();
    if !next.is_empty() {
        effects.push(format!("Required for {} research.", next.join(", ")));
    }
    if effects.is_empty() {
        effects.push(format!("Advances research in {}.", tech.field));
    }
    Cow::Owned(effects.join(" "))
}

pub(crate) fn card(ui: &mut Ui, title: &str, body: &str, footer: &str) {
    let width = 380_f32.min(ui.ctx().screen_rect().width() - 20.);
    ui.set_max_width(width);
    ui.spacing_mut().item_spacing.y = 4.;
    ui.label(RichText::new(title).size(17.).strong().color(AMBER));
    // Keep even a long mod description inside a compact window. The details
    // view presents the complete text with scrolling.
    let mut job = text::LayoutJob::simple(
        body.to_owned(),
        FontId::proportional(16.),
        ui.visuals().strong_text_color(),
        width,
    );
    job.wrap.max_rows = 8;
    ui.label(job);
    ui.label(RichText::new(footer).size(14.).color(Color32::LIGHT_BLUE));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn technology_help_prefers_pack_prose_then_installed_help_then_rules() {
        let c = ContentRegistry::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"))
            .unwrap();
        let mut tech: Tech = serde_json::from_value(serde_json::json!({
            "id": "research_laboratory", "name": "Test lab", "field": "Test field",
            "application": 1, "cost": 10, "requires": [], "effects": {"fuel_range_bonus": 2.0}
        }))
        .unwrap();
        let topics = vec![String::new(), "Installed explanation.".into()];
        assert_eq!(description(&c, &topics, &tech), "Installed explanation.");
        tech.description = Some("Pack explanation.".into());
        assert_eq!(description(&c, &topics, &tech), "Pack explanation.");
        tech.description = Some("  ".into());
        assert_eq!(description(&c, &topics, &tech), "Installed explanation.");
        let derived = description(&c, &[], &tech);
        assert!(derived.contains("2 parsecs"));
        assert!(derived.contains("Enables construction of Research Lab"));
    }
}
