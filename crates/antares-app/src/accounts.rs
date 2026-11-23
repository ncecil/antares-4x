use antares_sim::*;
use eframe::egui::*;

pub enum Account {
    Colony(ColonyId),
    Budget(u8),
}
impl Account {
    pub fn show(
        &mut self,
        ctx: &Context,
        g: &GameState,
        c: &ContentRegistry,
        command: &mut Option<PlayerCommand>,
    ) -> bool {
        let owner = g.player_empire();
        let mut close = false;
        let modal=Modal::new("empire accounts".into()).show(ctx,|ui|{
            ui.set_max_width(580.);
            match self{
                Account::Colony(id)=>{
                    let col=&g.colonies()[id];ui.heading(&col.name);
                    ui.label(format!("Treasury {} BC",g.empires()[&owner].treasury));
                    if let Some(head)=col.build_queue.first(){
                        ui.strong(format!("{} · {} stored PP · {} paid PP",head.label(c),col.production_stored,col.paid_work));
                        match g.buy_quote(c,*id){
                            Ok((head,price))=>{
                                ui.label(format!("Purchase the remaining work for {price} BC. Completion occurs on End Turn."));
                                let affordable=g.empires()[&owner].treasury>=price;
                                if ui.add_enabled(affordable,Button::new(format!("Confirm purchase · {price} BC"))).on_disabled_hover_text("Insufficient treasury").clicked(){
                                    *command=Some(PlayerCommand::Buy{colony_id:*id,head,price});close=true;
                                }
                            }
                            Err(e)=>{ui.label(e.to_string());}
                        }
                    }
                    ui.separator(); ui.strong("Installed structures");
                    ScrollArea::vertical().max_height(250.).show(ui,|ui|{
                        for key in &col.buildings{
                            let Some(b)=c.buildings().get(key) else{continue};
                            ui.horizontal(|ui|{
                                ui.label(&b.name);
                                if let Ok(refund)=g.sale_quote(c,col,key){
                                    let cmd=PlayerCommand::Sell{colony_id:*id,building:key.clone()};
                                    if ui.button(format!("Sell for {refund} BC…")).clicked(){ui.data_mut(|d|d.insert_temp(Id::new("sale quote"),(*id,key.clone())));}
                                    if ui.data(|d|d.get_temp::<(ColonyId,String)>(Id::new("sale quote")).as_ref()==Some(&(*id,key.clone()))){
                                        let mut preview=g.clone();
                                        if preview.apply_command(c,owner,cmd.clone()).is_ok() && let (Ok(next),Ok(y))=(preview.empire_summary(c,owner),preview.colony_yields(c,*id)){
                                            ui.label(format!("After sale {:+} BC/turn · {} CP capacity · {} PP · {} RP · food {:+}",next.net_income,next.command_capacity,y.production,y.research,y.food_net));
                                        }
                                        if ui.button("Confirm sale").clicked(){*command=Some(cmd);close=true;}
                                    }
                                }
                            });
                        }
                    });
                    let mut auto=col.auto_build;let mut repeat=col.repeat;
                    let a=ui.checkbox(&mut auto,"Auto Build").changed();let r=ui.checkbox(&mut repeat,"Repeat completed project").changed();
                    if a||r{*command=Some(PlayerCommand::Policy{colony_id:*id,auto_build:auto,repeat});}
                }
                Account::Budget(rate)=>{
                    ui.heading("Empire budget");
                    let mut preview=g.clone();ui.horizontal(|ui|{ui.label("Industry tax");for n in (0..=50).step_by(10){ui.selectable_value(rate,n,format!("{n}%"));}});
                    let cmd=PlayerCommand::SetTax{percent:*rate};
                    if preview.apply_command(c,owner,cmd.clone()).is_ok() && let (Ok(s),Ok(f))=(preview.empire_summary(c,owner),preview.forecast(c,owner)){
                        ui.label(format!("Treasury {} BC · next change {:+} BC",s.treasury,s.net_income));
                        ui.label(format!("Agreements {:+} BC · {:+} RP · tribute {:+} BC",s.treaty_bc,s.treaty_rp,s.tribute_net));
                        ui.label(format!("Officer salaries {} BC",s.officer_upkeep));
                        ui.label(format!("Spy maintenance {} BC",s.spy_upkeep));
                        ui.label(format!("Command {} used / {} capacity · {} BC excess charges · {} BC freight",s.command_used,s.command_capacity,s.command_cost,s.freight_upkeep));
                        ui.label(format!("Food sales {} BC · {} food delivered · {} unmet · {} free freight",s.food_sale,s.freight_used,s.unmet_food,s.freight_free));
                        ScrollArea::vertical().max_height(280.).show(ui,|ui|{for (id,y) in f.colonies{ui.label(format!("{} · {:+} BC income − {} upkeep · {} PP tax · {} PP available",g.colonies()[&id].name,y.gross_income,y.maintenance,y.tax,y.production));}});
                    }
                    if ui.button("Apply tax").clicked(){*command=Some(cmd);close=true;}
                }
            }
            if ui.button("Close").clicked(){close=true;}
        });
        if close || modal.should_close() {
            ctx.data_mut(|d| d.remove::<(ColonyId, String)>(Id::new("sale quote")));
            true
        } else {
            false
        }
    }
}
