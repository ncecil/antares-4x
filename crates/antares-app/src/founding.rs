//! One stationary civilian ship owns the selector, its confirmation and landing.
use crate::{art::*, audio::Audio, console, inspector, management};
use antares_sim::*;
use eframe::egui::*;

enum Phase {
    Select,
    Confirm(PlanetId),
    Landing(PlanetId),
    Name(PlanetId),
}
pub struct Founding {
    ship: ShipId,
    pub fleet: FleetId,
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
impl Founding {
    pub fn new(g: &GameState, ship: ShipId) -> Option<Self> {
        let f = g.fleet_of(ship)?;
        let FleetLocation::Orbiting(star) = f.location else {
            return None;
        };
        let target = g.missions().get(&ship).copied();
        Some(Self {
            ship,
            fleet: f.id,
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
    pub fn has_landing(&self) -> bool {
        self.landing.is_some()
    }

    fn selector(
        &self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
    ) -> Option<Option<PlanetId>> {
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
                let title = format!(
                    "Select a world for {} at {}",
                    if self.outpost {
                        "outpost ship"
                    } else {
                        "colony ship"
                    },
                    g.stars()[&self.star].name
                );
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
                for (body, survey) in inspector::orbital_view(ui, a, g, self.star, ring, scale) {
                    let hit = ui.interact(body, ui.id().with(survey.planet.id), Sense::click());
                    if hit.hovered()
                        && hit.hover_pos().is_some_and(|pos| {
                            ((pos - body.center()) / (body.size() * 0.5)).length_sq() <= 1.
                        })
                        || hit.has_focus()
                    {
                        let mut lines = inspector::world_lines(g, c, &survey);
                        let legal = g.settlement_eligible(
                            g.player_empire(),
                            survey.planet.id,
                            self.outpost,
                        );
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
                for pid in &g.stars()[&self.star].planets {
                    let planet = &g.planets()[pid];
                    if planet.body == Body::AsteroidBelt
                        && self.outpost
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
                if console::face(ui, close, close, &a.system_close, "Retain ship and close")
                    .clicked()
                {
                    Some(None)
                } else {
                    selected
                }
            });
        m.inner
            .or_else(|| (matches!(self.phase, Phase::Select) && m.should_close()).then_some(None))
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
            let choice = self.selector(ctx, g, c, a);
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
                let legal = g.settlement_eligible(owner, target, self.outpost);
                let title = if self.outpost {
                    "Establish outpost"
                } else {
                    "Found colony"
                };
                let mut lines = inspector::world_lines(g, c, &survey);
                lines.push(if legal {
                    format!("Deploy {}?", g.ships()[&self.ship].name)
                } else {
                    "Orbit claimed. Retain vessel.".into()
                });
                let answer = if legal {
                    let m = management::frame_dialog(
                        ctx,
                        a,
                        "settlement decision",
                        vec2(352., 238.),
                        |ui, p| {
                            let heading = format!(
                                "{title} · {} {}",
                                g.stars()[&self.star].name,
                                survey.planet.orbit + 1
                            );
                            let scale = p.rect.height() / 227.;
                            management::label(
                                ui,
                                a,
                                p.area(24., 20., 265., 28.),
                                heading,
                                18. * scale,
                                AMBER,
                            );
                            let mut stats = vec![format!("Use {}", g.ships()[&self.ship].name)];
                            if !self.outpost {
                                stats.extend([
                                    format!(
                                        "Base food / farmer   {}",
                                        survey.planet.climate.food_per_farmer()
                                    ),
                                    format!(
                                        "Base PP / worker   {}",
                                        survey.planet.richness.production_per_worker()
                                    ),
                                ]);
                            }
                            stats.extend_from_slice(&lines[1..lines.len() - 1]);
                            let mut child = ui
                                .new_child(UiBuilder::new().max_rect(p.area(28., 54., 257., 121.)));
                            ScrollArea::vertical().show(&mut child, |ui| {
                                for line in stats {
                                    management::reading(ui, a, &line);
                                }
                            });
                            for (i, (x, key, label)) in [(65., Key::Y, "Yes"), (192., Key::N, "No")]
                                .into_iter()
                                .enumerate()
                            {
                                let r = p.area(x, 184., 55., 25.);
                                if console::face(ui, r, r, &a.answer_keys[i], label).clicked()
                                    || ui.input_mut(|v| v.consume_key(Modifiers::NONE, key))
                                {
                                    return Some(i == 0);
                                }
                            }
                            None
                        },
                    );
                    m.inner.or_else(|| m.should_close().then_some(false))
                } else {
                    let m = management::utility_dialog(
                        ctx,
                        a,
                        "claimed orbit",
                        title,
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
                    Some(false) if self.reserved => {
                        g.apply_command(
                            c,
                            owner,
                            PlayerCommand::DecideSettlement {
                                ship: self.ship,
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
    fn land(&self, g: &mut GameState, c: &ContentRegistry, target: PlanetId) -> Result<(), String> {
        g.apply_command(
            c,
            g.player_empire(),
            PlayerCommand::LandSettler {
                ship: self.ship,
                target,
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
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
                    format!(
                        "Colony established at {} {}",
                        g.stars()[&planet.star_id].name,
                        planet.orbit + 1
                    ),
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
