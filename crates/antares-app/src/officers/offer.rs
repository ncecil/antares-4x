use super::*;

pub struct Offer {
    pub id: LeaderId,
    acknowledgement: Option<OfficerOrder>,
    help: Option<(String, String)>,
}
impl Offer {
    pub fn new(id: LeaderId) -> Self {
        Self {
            id,
            acknowledgement: None,
            help: None,
        }
    }
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        a: &Art,
        manual: bool,
    ) -> Option<Action> {
        let o = g.officers().get(&self.id)?;
        let empire = g.player_empire();
        let (fee, pay) = g.officer_terms(c, empire, self.id)?;
        let treasury = g.empires()[&empire].treasury;
        let full = g
            .officers()
            .values()
            .filter(|s| {
                s.owner == Some(empire) && s.profession == o.profession && s.service.hired()
            })
            .count()
            >= c.officers.slots[o.profession as usize];
        let available = treasury >= fee && !full;
        let mut result = None;
        let window = Modal::new(Id::new("officer offer"))
            .frame(Frame::NONE)
            .backdrop_color(Color32::from_black_alpha(28));
        let modal = window.show(ctx, |ui| {
            let size = ctx.screen_rect().size();
            let scale = (size.y / 480.).min(size.x / 640.);
            let (rect, _) = ui.allocate_exact_size(vec2(306., 266.) * scale, Sense::hover());
            let p = Panel::new(rect, vec2(306., 266.));
            picture(ui, &a.panels[&PanelArt::OfficerOffer], rect);
            let (name, title) = identity(g, c, a, o);
            line(ui, p, a, [10., 20., 286., 16.], &format!("{name}, {title}"), Align::Center);
            if let Some(image) = portrait(c, a, o) {
                picture(ui, image, p.area(13., 55., 73., 88.));
            }
            let rows = display_skills(c, o);
            let height = (86. / rows.len().max(1) as f32).min(17.);
            for (i, (rule, grade)) in rows.into_iter().enumerate() {
                let rect = p.area(97., 54. + i as f32 * height, 197., height);
                if let Some(help) = skill_row(ui, a, g, c, o, rule, grade, rect) {
                    self.help = Some(help);
                }
            }
            let (first, second) = match self.acknowledgement {
                Some(OfficerOrder::Hire) => (
                    "The officer accepts the appointment.".into(),
                    format!("{fee} BC now and {pay} BC per turn."),
                ),
                Some(_) => (
                    "The applicant will remain available.".into(),
                    "Open Leaders to reconsider the offer.".into(),
                ),
                None if full => (
                    "All positions in this profession are filled.".into(),
                    "This applicant can wait in Leaders.".into(),
                ),
                None if !available => (
                    format!("Hiring requires {fee} BC. You have {treasury} BC."),
                    "This applicant can wait in Leaders.".into(),
                ),
                None => (
                    format!("{name} offers to join you for {fee} BC"),
                    format!("and {pay} BC per turn. Do you accept?"),
                ),
            };
            line(ui, p, a, [12., 160., 282., 16.], &first, Align::Center);
            line(ui, p, a, [12., 176., 282., 16.], &second, Align::Center);
            line(ui, p, a, [12., 197., 282., 16.], &gift_text(c, o), Align::Center);
            if self.help.is_some() {
                return;
            }
            let key = |key| ctx.input_mut(|i| i.consume_key(Modifiers::NONE, key));
            if !available || self.acknowledgement.is_some() {
                // The installed background includes both idle choices. Continue the metal
                // between them across the wells when only acknowledgement is available.
                let shoulder = Rect::from_min_max(pos2(146. / 306., 223. / 266.), pos2(158. / 306., 256. / 266.));
                ui.painter().image(a.panels[&PanelArt::OfficerOffer].id(), p.area(39.,223.,226.,33.), shoulder, Color32::WHITE);
                if metal_action(ui, a, p.area(107., 226., 92., 27.), "OK", true).activated()
                    || key(Key::O)
                {
                    result = Some(if o.service != Service::Visiting && self.acknowledgement.is_none() {
                        Action::Close
                    } else {
                        order(o.id, self.acknowledgement.unwrap_or(OfficerOrder::Defer))
                    });
                }
                return;
            }
            let reject = field(ui, p, [44., 226.], &a.offer_keys[0], "Reject", false, true);
            let hire = field(ui, p, [175., 226.], &a.offer_keys[1], "Hire", false, true);
            if reject.secondary_clicked() || hire.secondary_clicked() {
                self.help = Some(("Officer offer".into(), format!(
                    "Hire for {fee} BC and {pay} BC per turn. A rejected visitor waits in Leaders for 30 turns."
                )));
                return;
            }
            let decision = if hire.activated() || key(Key::H) {
                OfficerOrder::Hire
            } else if reject.activated() || key(Key::R) {
                OfficerOrder::Defer
            } else {
                return;
            };
            if decision == OfficerOrder::Defer && o.service != Service::Visiting {
                result = Some(Action::Close);
            } else if !manual && matches!(g.difficulty(), Difficulty::Easy | Difficulty::Tutor) {
                self.acknowledgement = Some(decision);
            } else {
                result = Some(order(o.id, decision));
            }
        });
        if let Some((title, body)) = &self.help {
            if notice(ctx, a, "officer offer help", title, body) {
                self.help = None;
            }
        } else if manual && modal.should_close() {
            result = Some(Action::Close);
        }
        result
    }
}
