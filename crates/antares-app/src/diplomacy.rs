use super::art::{ACCENT, AMBER, Art};
use antares_sim::*;
use eframe::egui::*;
pub enum Action {
    Close,
    Save,
    Order(PlayerCommand),
}
#[derive(Default)]
pub struct Races {
    selected: Option<EmpireId>,
    audience: bool,
    agents: bool,
    report: bool,
    confirm: Option<Terms>,
    deal: Option<Deal>,
    dealing: bool,
    pub reply: String,
}
impl Races {
    pub fn at(id: EmpireId) -> Self {
        Self {
            selected: Some(id),
            ..Default::default()
        }
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        art: &Art,
    ) -> Option<Action> {
        let owner = g.player_empire();
        let contacts: Vec<_> = g
            .empires()
            .values()
            .filter(|e| g.relationship(owner, e.id).is_some() && !e.eliminated)
            .collect();
        if self.selected.is_none() {
            self.selected = g
                .pending_frames(owner)
                .next()
                .map(|i| i.victim)
                .or_else(|| g.incoming_offers(owner).next().map(|o| o.from))
                .or_else(|| g.incoming_deals(owner).next().map(|o| o.from))
                .or_else(|| contacts.first().map(|e| e.id));
        }
        let mut action = None;
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape))
            && self.deal.take().is_none()
            && self.confirm.take().is_none()
        {
            if self.agents {
                self.agents = false;
            } else if self.dealing {
                self.dealing = false;
            } else if self.audience || self.report {
                self.audience = false;
                self.report = false;
                self.reply.clear()
            } else {
                return Some(Action::Close);
            }
        }
        TopBottomPanel::top("diplomatic navigation").show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("Return").clicked() {
                    action = Some(Action::Close)
                }
                ui.heading("Races");
                ui.separator();
                ui.label(format!("Stardate {:.1}", g.stardate()));
                if ui.button("Save").clicked() {
                    action = Some(Action::Save);
                }
            });
        });
        SidePanel::left("known governments")
            .resizable(false)
            .exact_width((ctx.screen_rect().width() * 0.21).clamp(145., 250.))
            .show(ctx, |ui| {
                ui.heading("Governments");
                ui.label(format!("{} agents on home defense", g.home_agents(owner)));
                ScrollArea::vertical().show(ui, |ui| {
                    for e in &contacts {
                        let pending = g.incoming_offers(owner).any(|o| o.from == e.id)
                            || g.incoming_deals(owner).any(|o| o.from == e.id);
                        let label = if pending {
                            format!("{} · Emissary", e.name)
                        } else {
                            e.name.clone()
                        };
                        if ui
                            .selectable_label(self.selected == Some(e.id), label)
                            .clicked()
                        {
                            *self = Self::at(e.id);
                        }
                    }
                });
            });
        CentralPanel::default().show(ctx, |ui| {
            ScrollArea::vertical().show(ui, |ui| {
                let Some(other) = self
                    .selected
                    .and_then(|id| contacts.iter().find(|e| e.id == id))
                    .copied()
                else {
                    ui.label("Explore or expand into communication range to meet another ruler.");
                    return;
                };
                let b = other.id;
                let r = g.relationship(owner, b).unwrap();
                ui.heading(&other.name);
                ui.colored_label(
                    ACCENT,
                    if g.at_war(owner, b) {
                        "At war"
                    } else {
                        match r.pact {
                            Pact::None => "No political pact",
                            Pact::NonAggression => "Non-aggression pact",
                            Pact::Alliance => "Alliance · shared fuel range",
                        }
                    },
                );
                for (name, account) in [("Trade", r.trade), ("Research", r.research)] {
                    if let Some(account) = account {
                        let rev = g
                            .relationship(b, owner)
                            .and_then(|r| if name == "Trade" { r.trade } else { r.research });
                        let unit = |v| {
                            if name == "Research" && v > 0 {
                                "RP"
                            } else {
                                "BC"
                            }
                        };
                        ui.label(format!(
                            "{name} · you {:+} {} (target +{}) · {} {:+} {}",
                            account.current,
                            unit(account.current),
                            account.target,
                            other.name,
                            rev.map_or(0, |a| a.current),
                            unit(rev.map_or(0, |a| a.current))
                        ));
                    }
                }
                ui.separator();
                let width = (ui.available_width() * 0.4).min(390.);
                ui.horizontal_top(|ui| {
                    if let Some(tex) = c.races()[&other.race_id]
                        .original_index
                        .and_then(|i| art.ambassadors.get(i))
                    {
                        ui.image((tex.id(), tex.size_vec2() * (width / tex.size_vec2().x)));
                    }
                    ui.vertical(|ui| {
                        if !self.reply.is_empty() {
                            ui.colored_label(AMBER, &self.reply);
                            ui.separator();
                        }
                        for incident in g.pending_frames(owner).filter(|i|i.victim==b) {
                            ui.heading("Intelligence decision");ui.label(&incident.outcome);
                            for (frame,label) in [(true,format!("Implicate {}",g.empires()[&incident.candidate].name)),(false,"Leave evidence intact".into())]{
                                if ui.button(label).clicked(){action=Some(Action::Order(PlayerCommand::ResolveFrame{incident:incident.id,frame}));}
                            }ui.separator();
                        }
                        let offer = g
                            .incoming_offers(owner)
                            .find(|o| o.from == b)
                            .map(|o| {
                                (
                                    o.id,
                                    format!("{} proposes a {}.", other.name, o.terms.label()),
                                )
                            })
                            .or_else(|| {
                                g.incoming_deals(owner)
                                    .find(|o| o.from == b)
                                    .map(|o| (o.id, o.deal.describe(g, c, b, owner)))
                            });
                        if let Some((id, description)) = offer {
                            ui.heading("Incoming emissary");
                            ui.label(description);
                            ui.horizontal_wrapped(|ui| {
                                for (label, accept) in [("Accept", true), ("Refuse", false)] {
                                    if ui.button(label).clicked() {
                                        action = Some(Action::Order(PlayerCommand::Answer {
                                            offer: id,
                                            accept,
                                        }));
                                    }
                                }
                            });
                            ui.separator();
                        }
                        let actions = g.political_actions(c, owner, b);
                        if self.agents{
                            ui.heading("Intelligence network");
                            let net=g.network(owner,b);let home=g.home_agents(owner);let suspension=g.spy_suspension(owner,b);
                            ui.label(format!("{home} home · {} assigned to {} · 1 BC per agent each turn",net.count,other.name));
                            if suspension>0 {ui.label(format!("Spying suspended for {suspension} turns"));}
                            ui.horizontal_wrapped(|ui|{
                                if ui.add_enabled(home>0 && suspension==0,Button::new("Assign one")).clicked(){action=Some(Action::Order(PlayerCommand::AssignSpies{target:b,count:net.count+1,mission:net.mission}));}
                                if ui.add_enabled(net.count>0,Button::new("Recall one")).clicked(){action=Some(Action::Order(PlayerCommand::AssignSpies{target:b,count:net.count-1,mission:net.mission}));}
                            });
                            ui.horizontal_wrapped(|ui|{for m in [SpyMission::Hide,SpyMission::Espionage,SpyMission::Sabotage]{if ui.add_enabled(net.count>0,Button::new(format!("{m:?}")).selected(net.mission==m)).clicked(){action=Some(Action::Order(PlayerCommand::AssignSpies{target:b,count:net.count,mission:m}));}}});
                            ui.label("Train spies in colony construction. New agents begin on home defense.");
                            if ui.button("Back to Races").clicked(){self.agents=false;}
                        }else if let Some(deal) = self.deal.clone() {
                            ui.heading("Review terms");
                            ui.label(deal.describe(g, c, owner, b));
                            if ui.button("Deliver terms").clicked() {
                                action = Some(Action::Order(PlayerCommand::OfferDeal {
                                    other: b,
                                    deal,
                                }));
                                self.deal = None;
                                self.dealing = false;
                            }
                            if ui.button("Cancel").clicked() {
                                self.deal = None;
                            }
                        } else if self.dealing {
                            ui.heading("Gifts, exchanges and demands");
                            let choices = g.deal_choices(c, owner, b);
                            for group in ["Exchange technology", "Gifts", "Demands", "Surrender"] {
                                ui.collapsing(group, |ui| {
                                    for d in &choices {
                                        let kind = match d {
                                            Deal::Exchange { .. } => "Exchange technology",
                                            Deal::Surrender => "Surrender",
                                            Deal::GiftTech(_)
                                            | Deal::GiftCash(_)
                                            | Deal::GiveSystem(_)
                                            | Deal::PayTribute(_) => "Gifts",
                                            _ => "Demands",
                                        };
                                        if kind == group
                                            && ui.button(d.describe(g, c, owner, b)).clicked()
                                        {
                                            self.deal = Some(d.clone());
                                        }
                                    }
                                });
                            }
                            if ui.button("Back to audience").clicked() {
                                self.dealing = false;
                            }
                        } else if let Some(terms) = self.confirm {
                            ui.label(format!("{} with {}?", terms.label(), other.name));
                            if ui.button("Confirm").clicked() {
                                action = Some(Action::Order(PlayerCommand::Negotiate {
                                    other: b,
                                    terms,
                                }));
                                self.confirm = None;
                            }
                            if ui.button("Cancel").clicked() {
                                self.confirm = None;
                            }
                        } else if self.report {
                            ui.heading("Diplomatic report");
                            ui.label(format!(
                                "Last reported relationship · {}",
                                r.reported.label()
                            ));
                            ui.label(format!("Ceasefire remaining · {} turns", r.ceasefire));
                            for notice in g.empires()[&owner]
                                .intel
                                .reports
                                .iter()
                                .rev()
                                .filter(|n| n.target == Destination::Government(b))
                                .take(12)
                            {
                                ui.label(&notice.message);
                            }
                            if ui.button("Return to Races").clicked() {
                                self.report = false;
                            }
                        } else if self.audience {
                            ui.heading("Audience");
                            let line = &art.greetings[2 + usize::from(r.disposition < -12)];
                            ui.label(
                                line.replace(['\u{80}', '\u{81}'], &g.empires()[&owner].name)
                                    .replace(['\u{82}', '\u{83}'], &other.name),
                            );
                            for terms in actions
                                .iter()
                                .copied()
                                .filter(|x| !matches!(x, Terms::Recall | Terms::SendAmbassador))
                            {
                                let label = match terms {
                                    Terms::Trade => &art.treaty_labels[0],
                                    Terms::Research => &art.treaty_labels[1],
                                    Terms::Peace => &art.treaty_labels[2],
                                    Terms::NonAggression => &art.treaty_labels[3],
                                    Terms::Alliance => &art.treaty_labels[4],
                                    Terms::BreakPact => {
                                        &art.treaty_labels
                                            [if r.pact == Pact::Alliance { 6 } else { 5 }]
                                    }
                                    _ => terms.label(),
                                };
                                if ui.button(label).clicked() {
                                    if matches!(
                                        terms,
                                        Terms::War
                                            | Terms::BreakPact
                                            | Terms::EndTrade
                                            | Terms::EndResearch
                                            | Terms::EndTribute
                                    ) {
                                        self.confirm = Some(terms)
                                    } else {
                                        action = Some(Action::Order(PlayerCommand::Negotiate {
                                            other: b,
                                            terms,
                                        }));
                                    }
                                }
                            }
                            if ui.button("Gifts, exchanges and demands").clicked() {
                                self.dealing = true;
                            }
                            if ui.button("Goodbye").clicked() {
                                self.audience = false;
                                self.reply.clear();
                            }
                        } else {
                            if ui.button("Report").clicked() {
                                self.report = true;
                            }
                            if ui.button("Intelligence network").clicked(){self.agents=true;self.reply.clear();}
                            let admission = g.audience(owner, b);
                            if ui
                                .add_enabled(admission.is_ok(), Button::new("Audience"))
                                .clicked()
                            {
                                self.audience = true;
                                self.reply.clear();
                            }
                            if let Err(e) = admission {
                                ui.label(e.to_string());
                            }
                            for terms in actions.iter().copied().filter(|x| {
                                matches!(x, Terms::Recall | Terms::SendAmbassador | Terms::War)
                            }) {
                                if ui.button(terms.label()).clicked() {
                                    self.confirm = Some(terms);
                                }
                            }
                        }
                    });
                });
            });
        });
        action
    }
}
