use super::art::{ACCENT, AMBER, Art};
use antares_sim::*;
use eframe::egui::*;
#[derive(Default)]
pub struct Personnel {
    pub selected: Option<LeaderId>,
}
pub enum Action {
    Close,
    Save,
    Order(PlayerCommand),
}
fn post_name(g: &GameState, p: OfficerPost) -> String {
    match p {
        OfficerPost::System(s) => g.stars()[&s].name.clone(),
        OfficerPost::Ship(s) => g.ships().get(&s).map_or_else(
            || format!("Refit #{}", s.0),
            |ship| format!("{} #{}", ship.name, s.0),
        ),
    }
}
impl Personnel {
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        art: &Art,
    ) -> Option<Action> {
        let a = g.player_empire();
        let mut action = None;
        let staff: Vec<_> = g
            .officers()
            .values()
            .filter(|o| o.owner == Some(a))
            .collect();
        if !staff.iter().any(|o| Some(o.id) == self.selected) {
            self.selected = staff
                .iter()
                .find(|o| o.service == Service::Visiting)
                .or_else(|| staff.first())
                .map(|o| o.id);
        }
        let name = |o: &Officer| {
            art.officer_names
                .get(o.id.0 as usize)
                .map_or_else(|| format!("Officer #{}", o.id.0), |p| p.0.clone())
        };
        TopBottomPanel::top("officer header").show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.heading("Officers");
                ui.separator();
                ui.label(format!("Treasury  {} BC", g.empires()[&a].treasury));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button("Galaxy").clicked() {
                        action = Some(Action::Close)
                    }
                    if ui.button("Save").clicked() {
                        action = Some(Action::Save)
                    }
                });
            });
        });
        SidePanel::left("officer roster")
            .resizable(false)
            .default_width(230.)
            .show(ctx, |ui| {
                ScrollArea::vertical().show(ui, |ui| {
                    for role in [Profession::Captain, Profession::Administrator] {
                        ui.add_space(12.);
                        let owned = staff
                            .iter()
                            .filter(|o| o.profession == role && o.service.hired())
                            .count();
                        ui.colored_label(
                            ACCENT,
                            format!("{role:?}s   {owned} / {}", c.officers.slots[role as usize]),
                        );
                        ui.separator();
                        for o in staff.iter().filter(|o| o.profession == role) {
                            let status = match o.service {
                                Service::Visiting => "Offer",
                                Service::Waiting(_) => "Waiting",
                                Service::Reserve => "Reserve",
                                Service::Posted { eta: 0, .. } => "On duty",
                                _ => "In transit",
                            };
                            if ui
                                .selectable_label(
                                    self.selected == Some(o.id),
                                    format!("{}  ·  {status}", name(o)),
                                )
                                .clicked()
                            {
                                self.selected = Some(o.id)
                            }
                        }
                    }
                });
            });
        CentralPanel::default().show(ctx, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                let Some(o) = self.selected.and_then(|id| g.officers().get(&id)) else {
                    ui.heading("No officers in service");
                    ui.label("Visiting captains and administrators will appear here.");
                    return;
                };
                let id = o.id;
                let Some(t) = c.officers.template(id) else {
                    return;
                };
                let rank = g.officer_rank(c, o);
                ui.add_space(12.);
                ui.horizontal(|ui| {
                    if let Some(img) = art.officer_portraits.get(t.portrait) {
                        ui.image((img.id(), vec2(109.5, 132.)));
                    }
                    ui.vertical(|ui| {
                        ui.heading(name(o));
                        if let Some((_, title)) = art.officer_names.get(id.0 as usize) {
                            ui.colored_label(AMBER, title);
                        }
                        ui.label(format!(
                            "{:?}   ·   Rank {rank}   ·   {} XP",
                            o.profession, o.xp
                        ));
                        if let Some((fee, pay)) = g.officer_terms(c, a, id) {
                            if !o.service.hired() {
                                ui.label(format!("Hire for {fee} BC"));
                            }
                            ui.label(format!("Salary   {pay} BC per turn"));
                        }
                    });
                });
                ui.separator();
                for (rule, grade) in o.skills(c) {
                    let label = art
                        .officer_labels
                        .get(rule.labels[grade])
                        .map_or("Skill", String::as_str);
                    let bonus = g.officer_skill_value(c, o, rule, grade);
                    if (rule.kind, rule.bit) == (1, 4) {
                        ui.label(format!("{label}   ·   Galactic survey on hire"));
                    } else {
                        ui.label(format!("{label}   +{bonus}"));
                    }
                }
                for gift in &o.gifts {
                    if let Some(t) = c
                        .techs()
                        .values()
                        .find(|t| t.application == Some(u16::from(*gift)))
                    {
                        ui.label(format!("Technology   {}", t.name));
                    }
                }
                if t.government_gift {
                    ui.label("Offers the next form of your government");
                }
                ui.separator();
                let mut send =
                    |order| action = Some(Action::Order(PlayerCommand::Officer { id, order }));
                match o.service {
                    Service::Visiting | Service::Waiting(_) => {
                        if let Service::Waiting(age) = o.service {
                            ui.label(format!("Available for {} more turns", 30 - age));
                        }
                        ui.horizontal(|ui| {
                            if ui
                                .add_enabled(
                                    g.officer_terms(c, a, id)
                                        .is_some_and(|(fee, _)| fee <= g.empires()[&a].treasury),
                                    Button::new("Hire"),
                                )
                                .clicked()
                            {
                                send(OfficerOrder::Hire)
                            }
                            if o.service == Service::Visiting {
                                if ui.button("Decline for now").clicked() {
                                    send(OfficerOrder::Defer)
                                }
                            } else if ui.button("Dismiss applicant").clicked() {
                                send(OfficerOrder::Dismiss)
                            }
                        });
                    }
                    Service::Reserve | Service::Posted { .. } => {
                        if let Service::Posted { post, eta } = o.service {
                            ui.heading(post_name(g, post));
                            if eta > 0 {
                                ui.colored_label(AMBER, format!("Arrival in {eta} turns"));
                            } else {
                                ui.colored_label(ACCENT, "On duty");
                            }
                            if ui.button("Return to reserve").clicked() {
                                send(OfficerOrder::Recall)
                            }
                        } else {
                            ui.heading("In reserve");
                        }
                        ui.add_space(8.);
                        ui.strong("Available posts");
                        for post in g.officer_sites(a, o.profession) {
                            if let Ok(eta) = g.transfer_eta(a, id, post) {
                                let when = if eta == 0 {
                                    "immediate".into()
                                } else {
                                    format!("{eta} turns")
                                };
                                if ui
                                    .button(format!(
                                        "Assign to {}   ·   {when}",
                                        post_name(g, post)
                                    ))
                                    .clicked()
                                {
                                    send(OfficerOrder::Post(post));
                                }
                            }
                        }
                        ui.add_space(12.);
                        if ui.button("Dismiss from service").clicked() {
                            send(OfficerOrder::Dismiss)
                        }
                    }
                    _ => {}
                }
            });
        });
        action
    }
}
