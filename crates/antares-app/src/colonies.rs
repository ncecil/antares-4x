use super::art::*;
use antares_sim::*;
use eframe::egui::*;

#[derive(Default, PartialEq, Eq, Clone, Copy)]
enum Sort {
    #[default]
    World,
    Shortage,
    Production,
}
#[derive(Default)]
pub struct Colonies {
    sort: Sort,
    pub selected: Option<ColonyId>,
    person: Option<(ColonyId, ResidentId)>,
    focus_shortage: bool,
    pub dialog: Option<FreightDialog>,
    scrap: u32,
}
pub enum FreightDialog {
    Transfer {
        source: ColonyId,
        resident: ResidentId,
        destination: Option<ColonyId>,
    },
    Scrap(u32),
}
pub enum Action {
    Back,
    Surface(ColonyId),
    Queue(ColonyId),
    Accounts(ColonyId),
}
impl Colonies {
    pub fn focus_food(&mut self) {
        self.sort = Sort::Shortage;
        self.focus_shortage = true;
    }
    pub fn transport(
        &mut self,
        source: ColonyId,
        resident: ResidentId,
        destination: Option<ColonyId>,
    ) {
        self.dialog = Some(FreightDialog::Transfer {
            source,
            resident,
            destination,
        });
    }
    fn rows(&self, g: &GameState, f: &EmpireForecast) -> Vec<ColonyId> {
        let mut rows: Vec<_> = f.colonies.keys().copied().collect();
        rows.sort_by(|a, b| {
            match self.sort {
                Sort::World => g.colonies()[a].name.cmp(&g.colonies()[b].name),
                Sort::Shortage => f.colonies[a].food_net.cmp(&f.colonies[b].food_net),
                Sort::Production => f.colonies[b].production.cmp(&f.colonies[a].production),
            }
            .then(a.cmp(b))
        });
        rows
    }
    fn send_selected(&mut self, destination: ColonyId) {
        if let Some((source, resident)) = self.person {
            self.transport(source, resident, Some(destination));
        }
    }
    pub fn show(
        &mut self,
        ui: &mut Ui,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        command: &mut Option<PlayerCommand>,
    ) -> Option<Action> {
        let owner = g.player_empire();
        let Ok(f) = g.forecast(c, owner) else {
            ui.label("Colony accounts unavailable");
            return None;
        };
        let mut action = None;

        ui.horizontal(|ui| {
            ui.heading("Colonies");
            ui.separator();
            if ui.button("Galaxy").clicked() {
                action = Some(Action::Back);
            }
            if ui.button("End Turn").clicked() {
                *command = Some(PlayerCommand::EndTurn);
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("{} freighters", g.empires()[&owner].freight));
            ui.label(format!(
                "{} delivering food   ·   {} carrying settlers   ·   {} free   ·   {} BC upkeep",
                f.shipped, f.reserved, f.free, f.upkeep
            ));
            let available = g.empires()[&owner].freight - f.reserved;
            if available > 0 {
                self.scrap = self.scrap.clamp(1, available);
                ui.add(DragValue::new(&mut self.scrap).range(1..=available));
                if ui.button("Scrap freight…").clicked() {
                    self.dialog = Some(FreightDialog::Scrap(self.scrap));
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Sort by");
            for (mode, title) in [
                (Sort::World, "World"),
                (Sort::Shortage, "Shortage"),
                (Sort::Production, "Production"),
            ] {
                ui.selectable_value(&mut self.sort, mode, title);
            }
        });
        let rows = self.rows(g, &f);
        if self.focus_shortage {
            self.selected = rows.first().copied();
        }
        self.person = self
            .person
            .filter(|(id, r)| g.colonies()[id].residents.iter().any(|p| p.id == *r));
        if let Some((id, r)) = self.person {
            let col = &g.colonies()[&id];
            let resident = col.residents.iter().find(|p| p.id == r).unwrap();
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("{} · {} #{}", col.name, who(resident), r.0));
                for job in Job::ALL {
                    let legal = g.check_assignment(c, col, resident, job);
                    let response = ui.add_enabled(legal.is_ok(), Button::new(format!("{job:?}")));
                    if let Err(e) = legal {
                        response.on_disabled_hover_text(e.to_string());
                    } else if response.clicked() {
                        *command = Some(PlayerCommand::AssignResident {
                            colony_id: id,
                            resident_id: r,
                            job,
                        });
                    }
                }
                if ui.button("Transport…").clicked() {
                    self.transport(id, r, None);
                }
                if ui.button("Clear").clicked() {
                    self.person = None;
                }
            });
        }
        ui.separator();
        ScrollArea::vertical()
            .id_salt("owned colony list")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for id in rows {
                    let col = &g.colonies()[&id];
                    let y = &f.colonies[&id];
                    ui.push_id(id, |ui| {
                        let selected = self.selected == Some(id);
                        let frame = Frame::new().inner_margin(8.).fill(if selected {
                            Color32::from_rgb(35, 45, 69)
                        } else {
                            Color32::from_rgb(22, 27, 40)
                        });
                        let response = frame
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal_wrapped(|ui| {
                                    if ui
                                        .selectable_label(
                                            selected,
                                            RichText::new(&col.name).strong().size(18.),
                                        )
                                        .clicked()
                                    {
                                        self.selected = Some(id);
                                    }
                                    if let Some(eta) =
                                        g.incoming_eta(c, g.player_empire(), col.star_id)
                                    {
                                        ui.colored_label(AMBER, format!("Incoming fleet · {eta}t"));
                                    }
                                    ui.label(format!(
                                        "{} / {} M   ·   growth {:+}k",
                                        col.population(),
                                        y.max_population,
                                        y.growth.values().sum::<i32>()
                                    ));
                                    ui.colored_label(
                                        if y.food_net < 0 {
                                            Color32::LIGHT_RED
                                        } else {
                                            Color32::WHITE
                                        },
                                        format!(
                                            "Food {:+} local   +{} in   −{} out   = {:+}",
                                            y.local_net, y.imports, y.exports, y.food_net
                                        ),
                                    );
                                    ui.label(format!(
                                        "{} PP   ·   {} RP",
                                        y.production, y.research
                                    ));
                                });
                                ui.horizontal_wrapped(|ui| {
                                    for (i, job) in Job::ALL.into_iter().enumerate() {
                                        ui.label(format!("{job:?} {}", col.jobs(job)));
                                        for r in col.residents.iter().filter(|r| r.job == job) {
                                            let selected = self.person == Some((id, r.id));
                                            let hit = if let Some(tex) = Art::citizen(
                                                &a.citizens,
                                                &a.mod_portraits,
                                                c,
                                                &r.species,
                                                i,
                                            ) {
                                                ui.add(
                                                    ImageButton::new(Image::new((
                                                        tex.id(),
                                                        vec2(22., 24.),
                                                    )))
                                                    .selected(selected),
                                                )
                                            } else {
                                                ui.selectable_label(selected, who(r))
                                            }
                                            .on_hover_text(format!(
                                                "{} #{} · {job:?}",
                                                who(r),
                                                r.id.0
                                            ));
                                            if hit.clicked() {
                                                self.person = Some((id, r.id));
                                                self.selected = Some(id);
                                            }
                                        }
                                    }
                                });
                                ui.horizontal_wrapped(|ui| {
                                    if ui.button("Surface").clicked() {
                                        self.selected = Some(id);
                                        action = Some(Action::Surface(id));
                                    }
                                    let head =
                                        col.build_queue.first().map_or("Idle", |i| i.label(c));
                                    let eta = y
                                        .turns_to_build_front
                                        .map_or(String::new(), |t| format!(" · {t}t"));
                                    if ui
                                        .button(format!(
                                            "Queue · {}{head}{eta}",
                                            if col.paid_work > 0 { "Paid · " } else { "" }
                                        ))
                                        .clicked()
                                    {
                                        self.selected = Some(id);
                                        action = Some(Action::Queue(id));
                                    }
                                    if ui.button("Buy…").clicked() {
                                        self.selected = Some(id);
                                        action = Some(Action::Accounts(id));
                                    }
                                    if self.person.is_some_and(|(source, _)| source != id)
                                        && ui.button("Send selected resident here…").clicked()
                                    {
                                        self.send_selected(id);
                                    }
                                });
                            })
                            .response;
                        if self.focus_shortage && selected {
                            response.scroll_to_me(Some(Align::TOP));
                        }
                    });
                    ui.add_space(3.);
                }
            });
        self.focus_shortage = false;
        action
    }
    pub fn confirm(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        command: &mut Option<PlayerCommand>,
    ) {
        let Some(dialog) = &mut self.dialog else {
            return;
        };
        let mut close = false;
        let owner = g.player_empire();
        let modal=Modal::new("freight order".into()).show(ctx,|ui|{
            ui.set_max_width(480.);
            let order=match dialog{
                FreightDialog::Scrap(units)=>{ui.heading("Scrap freight");ui.label(format!("Remove {units} freight units from this empire."));Some(PlayerCommand::ScrapFreight{units:*units})}
                FreightDialog::Transfer{source,resident,destination}=>{
                    let from=&g.colonies()[source];ui.heading("Transport resident");
                    let Some(r)=from.residents.iter().find(|r|r.id==*resident) else{ui.label("This resident has left the source colony.");if ui.button("Close").clicked(){close=true;}return;};
                    ui.label(format!("{} #{} · {:?} at {}",who(r),r.id.0,r.job,from.name));
                    ComboBox::from_label("Destination").selected_text(destination.map_or("Choose a colony",|id|g.colonies()[&id].name.as_str())).show_ui(ui,|ui|{
                        for d in g.colonies().values().filter(|d|d.owner==owner && !d.outpost && d.id!=*source && !d.residents.is_empty()){ui.selectable_value(destination,Some(d.id),&d.name);}
                    });
                    destination.and_then(|target|{
                        match g.transfer_terms(c,owner,*source,*resident,target){
                            Ok(terms)=>{
                                ui.label(if terms.eta==0 {"Same system · immediate employment".into()}else{format!("{} turns in transit · 5 freight reserved",terms.eta)});
                                if terms.over_capacity{ui.colored_label(AMBER,"The destination is at capacity. The settler may be lost.");}
                                if terms.time_anomaly{ui.colored_label(AMBER,"The time anomaly must clear before the settler can land.");}
                                if terms.blockaded{ui.colored_label(AMBER,"A blockade could prevent arrival.");}
                                Some(PlayerCommand::Transfer{source:*source,resident:*resident,destination:target,accept_loss:terms.at_risk})
                            }Err(e)=>{ui.colored_label(AMBER,e.to_string());None}
                        }
                    })
                }
            };
            if let Some(cmd)=&order{
                let before=g.forecast(c,owner);let mut after=g.clone();
                let after=after.apply_command(c,owner,cmd.clone()).and_then(|_|after.forecast(c,owner));
                match (before,after){(Ok(before),Ok(after))=>{
                    ui.separator();ui.label(format!("Food deliveries {} to {}    ·    available freight {} to {}",before.shipped,after.shipped,before.free,after.free));
                    ScrollArea::vertical().max_height(170.).show(ui,|ui|{
                        for (id,y) in &after.colonies{let old=&before.colonies[id];
                            if y.imports!=old.imports || y.food_net!=old.food_net ||y.production!=old.production ||y.research!=old.research{
                                ui.label(format!("{}   ·   imports {} to {}   ·   unmet food {}   ·   {} PP   ·   {} RP   ·   growth {:+}k",g.colonies()[id].name,old.imports,y.imports,(-y.food_net).max(0),y.production,y.research,y.growth.values().sum::<i32>()));
                            }
                        }
                    });
                } (_,Err(e))|(Err(e),_)=>{ui.colored_label(AMBER,e.to_string());}}
            }
            ui.horizontal(|ui|{
                if ui.button("No · cancel").clicked(){close=true;}
                if ui.add_enabled(order.is_some(),Button::new("Yes · confirm")).clicked(){*command=order;close=true;}
            });
        });
        if close || modal.should_close() {
            self.dialog = None;
        }
    }
}
fn who(r: &Resident) -> &str {
    match &r.species {
        Species::Stock(id) => id,
        Species::Native => "Native",
        Species::Android => "Android",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sorting_after_pick_keeps_resident_and_destination() {
        let content =
            ContentRegistry::load(concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"))
                .unwrap();
        let mut g = GameState::new_game(
            &content,
            GalaxyConfig {
                seed: 4,
                size_id: "small".into(),
                empire_count: 4,
                player_race_id: "human".into(),
            },
        )
        .unwrap();
        let owner = g.player_empire();
        let source = ColonyId(0);
        let home = g.colonies()[&source].star_id;
        let p = g
            .planets()
            .values()
            .find(|p| {
                p.star_id != home
                    && p.colony_id.is_none()
                    && p.body == Body::Planet
                    && g.is_star_in_fuel_range(&content, owner, FleetId(1), p.star_id)
            })
            .unwrap()
            .clone();
        let order = |g: &mut GameState, cmd| g.apply_command(&content, owner, cmd).unwrap();
        order(
            &mut g,
            PlayerCommand::SetBuildQueue {
                colony_id: source,
                queue: vec![BuildItem::Project("freighter_fleet".into())],
            },
        );
        order(
            &mut g,
            PlayerCommand::MoveFleet {
                fleet_id: FleetId(1),
                destination: p.star_id,
            },
        );
        while g.fleets()[&FleetId(1)].location != FleetLocation::Orbiting(p.star_id) {
            order(&mut g, PlayerCommand::EndTurn);
        }
        order(
            &mut g,
            PlayerCommand::ColonizePlanet {
                fleet_id: FleetId(1),
                planet_id: p.id,
            },
        );
        let destination = g.planets()[&p.id].colony_id.unwrap();
        while g.empires()[&owner].freight < 5 {
            order(&mut g, PlayerCommand::EndTurn);
        }
        let n = g.colonies()[&source].population();
        order(
            &mut g,
            PlayerCommand::SetPopulationJobs {
                colony_id: source,
                farmers: 0,
                workers: 0,
                scientists: n,
            },
        );
        let local = g.colonies()[&destination].residents[0].id;
        order(
            &mut g,
            PlayerCommand::AssignResident {
                colony_id: destination,
                resident_id: local,
                job: Job::Worker,
            },
        );
        let resident = g.colonies()[&source].residents[0].id;
        let mut list = Colonies {
            person: Some((source, resident)),
            ..Default::default()
        };
        let forecast = g.forecast(&content, owner).unwrap();
        let by_name = list.rows(&g, &forecast);
        list.sort = Sort::Production;
        let by_rate = list.rows(&g, &forecast);
        assert_ne!(by_name, by_rate);
        list.send_selected(destination);
        let Some(FreightDialog::Transfer {
            source: from,
            resident: person,
            destination: Some(to),
        }) = list.dialog
        else {
            panic!("missing order")
        };
        order(
            &mut g,
            PlayerCommand::Transfer {
                source: from,
                resident: person,
                destination: to,
                accept_loss: true,
            },
        );
        let passenger = &g.settlers()[0];
        assert_eq!(
            (
                passenger.source,
                passenger.resident.id,
                passenger.destination
            ),
            (source, resident, destination)
        );
    }
}
