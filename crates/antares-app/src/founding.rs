//! Civilian ships and completed colony bases share selection, confirmation and landing.
use crate::{art::*, audio::Audio, console, inspector, management};
use antares_sim::*;
use eframe::egui::*;

enum Phase {
    Select,
    Confirm(PlanetId),
    Landing(PlanetId),
    Name(PlanetId),
}
#[derive(Clone, Copy)]
pub enum SettlementSource {
    Ship(ShipId, FleetId),
    Base(ColonyId),
}
pub struct Founding {
    pub source: SettlementSource,
    pub settled: Option<ColonyId>,
    pub star: StarId,
    phase: Phase,
    reserved: bool,
    outpost: bool,
    name: String,
    focus_name: bool,
    first: bool,
    landing: Option<Landing>,
}

struct Landing {
    target: PlanetId,
    frames: Vec<(u32, TextureHandle)>,
    frame: usize,
    start: Option<f64>,
    fade: SceneFade,
}
enum SettlementSite<'a> {
    ColonyShip(StarId),
    OutpostShip(StarId),
    Base(&'a Colony),
}
impl SettlementSite<'_> {
    pub fn select(
        self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
    ) -> Option<Option<PlanetId>> {
        let (star, outpost, source) = match self {
            Self::ColonyShip(star) => (star, false, "colony ship"),
            Self::OutpostShip(star) => (star, true, "outpost ship"),
            Self::Base(colony) => (colony.star_id, false, "colony base"),
        };
        let base = matches!(self, Self::Base(_));
        let id = Id::new("founding selector");
        let m = Modal::new(id)
            .area(Modal::default_area(id).order(Order::Middle))
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let scale = (ctx.screen_rect().height() / 480.)
                    .min((ctx.screen_rect().width() - 16.) / 347.);
                let (rect, _) = ui.allocate_exact_size(vec2(347., 273.) * scale, Sense::hover());
                let p = Panel::new(rect, vec2(347., 273.));
                picture(ui, &a.panels[&PanelArt::System], rect);
                let title = format!("Select a world for {} at {}", source, g.stars()[&star].name);
                management::label(
                    ui,
                    a,
                    p.area(10., 8., 327., 25.),
                    title,
                    15. * scale,
                    Color32::LIGHT_BLUE,
                );
                let ring = p.area(29., 59., 288., 154.);
                let mut hover = None;
                let mut selected = None;
                for (body, survey) in inspector::orbital_view(ui, a, g, star, ring, scale) {
                    let hit = ui.interact(body, ui.id().with(survey.planet.id), Sense::click());
                    if hit.hovered()
                        && hit.hover_pos().is_some_and(|pos| {
                            ((pos - body.center()) / (body.size() * 0.5)).length_sq() <= 1.
                        })
                        || hit.has_focus()
                    {
                        let mut lines = inspector::world_lines(g, c, &survey);
                        let legal = match self {
                            Self::Base(col) => {
                                g.colony_base_sites(col).any(|id| id == survey.planet.id)
                            }
                            _ => {
                                g.settlement_eligible(g.player_empire(), survey.planet.id, outpost)
                            }
                        };
                        if legal {
                            fitted(
                                ui,
                                &a.panels[&PanelArt::OrbitSelector],
                                body.expand(4. * scale),
                            );
                            if hit.clicked() {
                                selected = Some(Some(survey.planet.id));
                            }
                        } else {
                            lines.push("Unavailable for settlement".into());
                        }
                        hover = Some((body, lines));
                    }
                }
                if let Some((body, lines)) = hover {
                    inspector::survey_card(
                        ui,
                        a,
                        p.area(12., 44., 323., 182.),
                        body,
                        &lines,
                        scale,
                    );
                }
                // Asteroid belts fill a ring. Give outposts an unambiguous field per belt.
                let mut x = 11.;
                for pid in &g.stars()[&star].planets {
                    let planet = &g.planets()[pid];
                    if planet.body == Body::AsteroidBelt
                        && outpost
                        && g.settlement_eligible(g.player_empire(), *pid, true)
                    {
                        let rect = p.area(x, 236., 72., 24.);
                        let name = format!("Belt {}", planet.orbit + 1);
                        management::label(ui, a, rect, &name, 13. * scale, AMBER);
                        if plate(ui, rect, pid, &name).clicked() {
                            selected = Some(Some(*pid));
                        }
                        x += 75.;
                    }
                }
                let close = p.area(263., 236., 67., 23.);
                if console::face(
                    ui,
                    close,
                    close,
                    &a.system_close,
                    if base {
                        "Choose next turn"
                    } else {
                        "Retain ship and close"
                    },
                )
                .clicked()
                {
                    Some(None)
                } else {
                    selected
                }
            });
        m.inner.or_else(|| m.should_close().then_some(None))
    }
}
impl Founding {
    pub fn new(g: &GameState, ship: ShipId) -> Option<Self> {
        let f = g.fleet_of(ship)?;
        let FleetLocation::Orbiting(star) = f.location else {
            return None;
        };
        let target = g.missions().get(&ship).copied();
        Some(Self {
            source: SettlementSource::Ship(ship, f.id),
            settled: None,
            star,
            outpost: g.ships()[&ship].hull_id == "outpost_ship",
            phase: target.map_or(Phase::Select, Phase::Confirm),
            reserved: target.is_some(),
            name: g.stars()[&star].name.clone(),
            focus_name: true,
            first: false,
            landing: None,
        })
    }
    pub fn base(col: &Colony) -> Self {
        Self {
            source: SettlementSource::Base(col.id),
            settled: None,
            star: col.star_id,
            phase: Phase::Select,
            reserved: false,
            outpost: false,
            name: String::new(),
            focus_name: false,
            first: false,
            landing: None,
        }
    }
    pub fn has_landing(&self) -> bool {
        self.landing.is_some()
    }

    pub fn show(
        &mut self,
        ctx: &Context,
        g: &mut GameState,
        c: &ContentRegistry,
        a: &Art,
        audio: &mut Audio,
        animations: bool,
    ) -> Result<bool, String> {
        let owner = g.player_empire();
        if let Some(scene) = &mut self.landing {
            let target = match self.phase {
                Phase::Landing(p) | Phase::Name(p) => p,
                _ => unreachable!(),
            };
            let play = matches!(self.phase, Phase::Landing(_));
            let done = scene.show(ctx, g, c, a, audio, play);
            if play && done {
                if !self.first {
                    return Ok(true);
                }
                self.phase = Phase::Name(target);
                return Ok(false);
            }
        } else {
            let site = match self.source {
                SettlementSource::Base(id) => SettlementSite::Base(&g.colonies()[&id]),
                SettlementSource::Ship(..) if self.outpost => {
                    SettlementSite::OutpostShip(self.star)
                }
                SettlementSource::Ship(..) => SettlementSite::ColonyShip(self.star),
            };
            let choice = site.select(ctx, g, c, a);
            if matches!(self.phase, Phase::Select) {
                if let Some(target) = choice {
                    if let Some(target) = target {
                        self.phase = Phase::Confirm(target);
                        audio.cue(41);
                    } else {
                        return Ok(true);
                    }
                }
                return Ok(false);
            }
        }
        match self.phase {
            Phase::Confirm(target) => {
                let survey = g
                    .planet_survey(owner, target)
                    .ok_or("No survey for selected world")?;
                let legal = match self.source {
                    SettlementSource::Base(id) => {
                        g.colony_base_sites(&g.colonies()[&id]).any(|p| p == target)
                    }
                    SettlementSource::Ship(_, _) => {
                        g.settlement_eligible(owner, target, self.outpost)
                    }
                };
                let answer = if legal {
                    let planet = &survey.planet;
                    let empire = &g.empires()[&owner];
                    let race = empire.race(c);
                    let name = g.planet_name(planet.id, false);
                    let prompt = if self.outpost {
                        format!("Build an outpost on {name}?")
                    } else {
                        let food = planet
                            .climate
                            .for_species(race.aquatic)
                            .food_per_farmer()
                            .max(i32::from(empire.known_techs.contains("biomorphic_fungi")));
                        let half = if food > 0 {
                            (food * 2 + race.rating(c, 2)).max(1)
                        } else {
                            0
                        };
                        let industry = (planet.richness.production_per_worker()
                            + race.production_bonus
                            + i32::from(empire.known_techs.contains("microlite_construction")))
                        .max(1);
                        let research = 3
                            + race.research_bonus
                            + i32::from(empire.known_techs.contains("heightened_intelligence"))
                            + match planet.special {
                                Special::Artifacts => 2,
                                Special::Orion => 5,
                                _ => 0,
                            };
                        let mut rows = vec![
                            a.officer_labels[209]
                                .replace("%s", &name)
                                .trim_end()
                                .to_owned(),
                        ];
                        let food_id = if half % 2 == 0 { 101 } else { 100 };
                        let food = a.officer_labels[food_id]
                            .replacen("%s", "", 1)
                            .replace("%s", "\t")
                            .replacen("%d", &(half / 2).to_string(), 1)
                            .replace("%d", "5");
                        rows.push(food.trim().to_owned());
                        let capacity = planet.capacity(
                            race.aquatic,
                            race.tolerant,
                            race.subterranean,
                            planet.climate,
                        ) + 5 * u32::from(
                            empire.known_techs.contains("advanced_city_planning"),
                        );
                        let penalty = if planet.gravity == Gravity::High
                            && race.gravity != Gravity::High
                        {
                            -50
                        } else if (planet.gravity == Gravity::Low) != (race.gravity == Gravity::Low)
                        {
                            -25
                        } else {
                            0
                        };
                        for (index, value) in [
                            (107, industry),
                            (115, research),
                            (
                                108,
                                if race.tolerant {
                                    0
                                } else {
                                    planet.climate.building_upkeep(100) as i32 - 100
                                },
                            ),
                            (120, penalty),
                            (110, capacity as i32),
                        ] {
                            rows.push(
                                a.officer_labels[index]
                                    .replacen("%s", "", 1)
                                    .replace("%s", "\t")
                                    .replace("%+d", &format!("{value:+}"))
                                    .replace("%d", &value.to_string())
                                    .replace("%%", "%")
                                    .trim()
                                    .to_owned(),
                            );
                        }
                        rows.join("\n")
                    };
                    management::confirmation(ctx, a, "settlement decision", &prompt)
                } else {
                    let mut lines = inspector::world_lines(g, c, &survey);
                    lines.push("Orbit claimed. Retain vessel.".into());
                    let m = management::utility_dialog(
                        ctx,
                        a,
                        "claimed orbit",
                        if self.outpost {
                            "Establish outpost"
                        } else {
                            "Found colony"
                        },
                        vec2(430., 230.),
                        |ui| {
                            management::reading(ui, a, &lines.join(" · "));
                            management::action_key(ui, a, "Retain vessel", true).clicked()
                        },
                    );
                    (m.inner || m.should_close()).then_some(false)
                };
                if answer.is_some() && legal {
                    audio.cue(41);
                }
                match answer {
                    Some(false)
                        if self.reserved
                            && let SettlementSource::Ship(ship, _) = self.source =>
                    {
                        g.apply_command(
                            c,
                            owner,
                            PlayerCommand::DecideSettlement {
                                ship,
                                accept: false,
                            },
                        )
                        .map_err(|e| e.to_string())?;
                        return Ok(true);
                    }
                    Some(false) => self.phase = Phase::Select,
                    Some(true) => {
                        self.first = !self.outpost
                            && g.stars()[&self.star].planets.iter().all(|id| {
                                g.planets()[id].colony_id.is_none()
                                    && (!g.outposts().contains_key(id)
                                        || animations && *id == target)
                            });
                        if self.first && !animations {
                            self.phase = Phase::Name(target);
                        } else {
                            let landing = if animations && !self.outpost {
                                Some(Landing::load(ctx, a, &g.planets()[&target])?)
                            } else {
                                None
                            };
                            self.land(g, c, target)?;
                            self.landing = landing;
                            if self.landing.is_none() {
                                return Ok(true);
                            }
                            self.phase = Phase::Landing(target);
                        }
                    }
                    None => {}
                }
            }
            Phase::Name(target) => {
                let m = Modal::new("settled system name".into())
                    .frame(Frame::NONE)
                    .show(ctx, |ui| {
                        let scale = (ctx.screen_rect().height() / 480.)
                            .min((ctx.screen_rect().width() - 16.) / 288.);
                        let (rect, _) =
                            ui.allocate_exact_size(vec2(288., 151.) * scale, Sense::hover());
                        let p = Panel::new(rect, vec2(288., 151.));
                        picture(ui, &a.panels[&PanelArt::SystemName], rect);
                        management::label(
                            ui,
                            a,
                            p.area(10., 9., 268., 32.),
                            "Enter star name",
                            19. * scale,
                            Color32::WHITE,
                        );
                        // A held skip key can otherwise repeat into the focused text edit.
                        let waiting = self.focus_name
                            && ui.input(|i| {
                                [Key::Enter, Key::Escape, Key::Space, Key::Y]
                                    .into_iter()
                                    .any(|key| i.key_down(key))
                            });
                        let accept = super::endgame::fresh_key(ui, Key::Enter);
                        let cancel = super::endgame::fresh_key(ui, Key::Escape);
                        let field = ui.put(
                            p.area(27., 52., 234., 29.),
                            TextEdit::singleline(&mut self.name)
                                .font(FontId::proportional(15. * scale)),
                        );
                        if self.focus_name && !waiting {
                            self.focus_name = false;
                            field.request_focus();
                            if let Some(mut state) = TextEdit::load_state(ctx, field.id) {
                                state.cursor.set_char_range(Some(text::CCursorRange::two(
                                    text::CCursor::new(0),
                                    text::CCursor::new(self.name.chars().count()),
                                )));
                                state.store(ctx, field.id);
                            }
                        }
                        let ok = p.area(96., 103., 98., 28.);
                        (
                            console::face(ui, ok, ok, &a.name_key, "Accept system name").clicked()
                                || accept,
                            cancel,
                        )
                    });
                let (accept, escape) = m.inner;
                let cancel = escape || m.backdrop_response.clicked();
                if accept || cancel {
                    if !cancel && self.name.chars().any(char::is_control) {
                        return Err("Enter a single-line name".into());
                    }
                    if self.landing.is_none() {
                        self.land(g, c, target)?;
                    }
                    if !cancel && !self.name.trim().is_empty() {
                        let colony = g.planets()[&target]
                            .colony_id
                            .ok_or("Settlement unavailable")?;
                        g.apply_command(
                            c,
                            owner,
                            PlayerCommand::NameSettledSystem {
                                colony,
                                name: self.name.clone(),
                            },
                        )
                        .map_err(|e| e.to_string())?;
                    }
                    return Ok(true);
                }
            }
            _ => {}
        }
        Ok(false)
    }
    fn land(
        &mut self,
        g: &mut GameState,
        c: &ContentRegistry,
        target: PlanetId,
    ) -> Result<(), String> {
        let cmd = match self.source {
            SettlementSource::Ship(ship, _) => PlayerCommand::LandSettler { ship, target },
            SettlementSource::Base(colony) => PlayerCommand::DeployColonyBase {
                colony,
                planet: target,
            },
        };
        g.apply_command(c, g.player_empire(), cmd)
            .map_err(|e| e.to_string())?;
        self.settled = g.planets()[&target].colony_id;
        Ok(())
    }
}
impl Landing {
    fn load(ctx: &Context, a: &Art, p: &Planet) -> Result<Self, String> {
        let index = p.climate as usize * 3 + usize::from(p.variant) % 3;
        let frames = antares_assets::AssetAtlas::landing_frames(&a.data_dir, index)
            .map_err(|e| e.to_string())?
            .into_iter()
            .enumerate()
            .map(|(i, (top, img))| {
                let colors = ColorImage::from_rgba_unmultiplied(
                    [img.width as usize, img.height as usize],
                    &img.pixels,
                );
                (
                    top,
                    ctx.load_texture(format!("Landing {i}"), colors, TextureOptions::NEAREST),
                )
            })
            .collect();
        Ok(Self {
            frames,
            target: p.id,
            frame: 0,
            start: None,
            fade: Default::default(),
        })
    }
    fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        audio: &mut Audio,
        play: bool,
    ) -> bool {
        let target = self.target;
        let planet = &g.planets()[&target];
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| {
                let p = Panel::scene(ui);
                picture(ui, &a.panels[&PanelArt::ColonySky], p.rect);
                picture(
                    ui,
                    &a.landscapes[planet.climate as usize * 3 + usize::from(planet.variant) % 3],
                    p.rect,
                );
                if play && !self.fade.leaving() {
                    let now = ui.input(|i| i.time);
                    let first_draw = self.start.is_none();
                    let due = (((now - *self.start.get_or_insert(now)) / 0.055) as usize)
                        .min(self.frames.len() - 1);
                    for (slot, frame) in [0, 1, 56, 61].into_iter().enumerate() {
                        if (first_draw || self.frame < frame) && frame <= due {
                            audio.landing_cue(slot);
                        }
                    }
                    self.frame = due;
                    if due + 1 < self.frames.len() {
                        ctx.request_repaint_after(std::time::Duration::from_millis(55));
                    }
                }
                let (top, img) = &self.frames[self.frame];
                picture(ui, img, p.area(0., *top as f32, 640., img.size_vec2().y));
                management::label(
                    ui,
                    a,
                    p.area(12., 6., 616., 26.),
                    format!("Colony established at {}", g.planet_name(planet.id, true)),
                    p.rect.height() / 29.,
                    Color32::LIGHT_BLUE,
                );
                if self.frame >= 70
                    && let Some(s) = g.planet_survey(g.player_empire(), target)
                {
                    for (i, line) in inspector::world_lines(g, c, &s).iter().skip(1).enumerate() {
                        management::label(
                            ui,
                            a,
                            p.area(15., 38. + i as f32 * 18., 610., 18.),
                            line,
                            p.rect.height() / 37.,
                            Color32::WHITE,
                        );
                    }
                }
                if !play {
                    return false;
                }
                let done = ui
                    .interact(p.rect, ui.id().with("ack landing"), Sense::click())
                    .clicked()
                    || [Key::Enter, Key::Space, Key::Escape]
                        .into_iter()
                        .any(|key| super::endgame::fresh_key(ui, key));
                if done && !self.fade.leaving() {
                    audio.finish_landing();
                }
                self.fade.paint(ui, p.rect, done, true)
            })
            .inner
    }
}
