use crate::*;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefitOffer {
    pub ship: ShipId,
    pub colony: ColonyId,
    pub design: DesignOffer,
    pub price: i32,
    pub displaced: Option<BuildItem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScrapOffer {
    pub ships: BTreeSet<ShipId>,
    pub refund: i32,
    pub command: i32,
}

impl GameState {
    pub fn refit_offer(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        colony: ColonyId,
        ship: ShipId,
        design: DesignId,
    ) -> Result<RefitOffer, CommandError> {
        let yard = self.owned_colony(owner, colony)?;
        let s = self
            .ships
            .get(&ship)
            .ok_or(CommandError::Order("This ship is unavailable"))?;
        if s.owner != owner || s.builder.unwrap_or(s.owner) != owner {
            return Err(CommandError::NotOwner);
        }
        if !self
            .fleet_of(ship)
            .is_some_and(|f| f.location == FleetLocation::Orbiting(yard.star_id))
        {
            return Err(CommandError::WrongSystem);
        }
        if yard.blockaded || yard.outpost || yard.population() == 0 {
            return Err(CommandError::Order("The yard is unavailable"));
        }
        let e = &self.empires[&owner];
        let design = e.design_offer(c, design)?;
        if !s.fitted.as_ref().is_some_and(|f| f.fit.hull == design.hull) {
            return Err(CommandError::Order(
                "Select a blueprint of the same combat hull class",
            ));
        }
        self.check_product(c, yard, &BuildItem::Design(design.clone()))?;
        if yard.paid_work > 0
            || matches!(yard.build_queue.first(),Some(BuildItem::Reserved(r)) if r.veteran.is_some())
        {
            return Err(CommandError::Order(
                "Finish or remove the committed head project first",
            ));
        }
        let hull = c
            .equipment
            .classes
            .iter()
            .find(|h| h.id == design.hull)
            .ok_or_else(|| missing("combat hull", &design.hull))?;
        let price = (2 * i64::from(design.price - s.recorded_price)).max(i64::from(hull.price / 4));
        Ok(RefitOffer {
            ship,
            colony,
            design,
            price: crate::economy::amount(price)?,
            displaced: yard.build_queue.first().cloned(),
        })
    }

    pub(crate) fn take_ship(&mut self, id: ShipId) -> Ship {
        let fleet = self.fleet_of(id).unwrap().id;
        let f = self.fleets.get_mut(&fleet).unwrap();
        f.ships.retain(|s| *s != id);
        if f.ships.is_empty() {
            self.fleets.remove(&fleet);
        }
        self.missions.remove(&id);
        self.ships.remove(&id).unwrap()
    }

    pub(crate) fn begin_refit(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        offer: RefitOffer,
    ) -> Result<(), CommandError> {
        if self.refit_offer(c, owner, offer.colony, offer.ship, offer.design.id)? != offer {
            return Err(CommandError::StaleDesign);
        }
        let e = &self.empires[&owner];
        let fitted = e.fitted(c, &e.library[&offer.design.id])?;
        let veteran = self.take_ship(offer.ship);
        let yard = self.colonies.get_mut(&offer.colony).unwrap();
        let end = usize::from(!yard.build_queue.is_empty());
        let order = Reservation {
            ship: offer.ship,
            colony: offer.colony,
            owner,
            hull: offer.design.hull,
            name: format!("Refit {}", veteran.name),
            price: offer.price,
            fitted: Some(Box::new(fitted)),
            veteran: Some(Box::new(veteran)),
        };
        yard.build_queue
            .splice(..end, [BuildItem::Reserved(Box::new(order))]);
        yard.auto_build = false;
        Ok(())
    }
    pub(crate) fn remove_refit(
        &mut self,
        owner: EmpireId,
        colony: ColonyId,
        ship: ShipId,
    ) -> Result<(), CommandError> {
        let yard = self.owned_colony(owner, colony)?;
        let slot = yard
            .build_queue
            .iter()
            .position(|i| matches!(i,BuildItem::Reserved(r) if r.ship==ship && r.veteran.is_some()))
            .ok_or(CommandError::InvalidReservation)?;
        let yard = self.colonies.get_mut(&colony).unwrap();
        if slot == 0 {
            yard.paid_work = 0;
        }
        yard.build_queue.remove(slot);
        self.release_ship_post(owner, ship);
        Ok(())
    }
    pub(crate) fn set_relocation(
        &mut self,
        owner: EmpireId,
        colony: ColonyId,
        target: Option<StarId>,
    ) -> Result<(), CommandError> {
        let source = self.owned_colony(owner, colony)?.star_id;
        if let Some(star) = target
            && !self.empires[&owner].explored_stars.contains(&star)
        {
            return Err(CommandError::Order("Select a surveyed destination"));
        }
        for col in self
            .colonies
            .values_mut()
            .filter(|c| c.owner == owner && c.star_id == source)
        {
            col.relocation = target.filter(|target| *target != source);
        }
        Ok(())
    }
    fn at_owned_colony(&self, s: &Ship) -> bool {
        self.fleet_of(s.id).is_some_and(|f| matches!(f.location,FleetLocation::Orbiting(star) if self.colonies.values().any(|c|c.owner==s.owner && c.star_id==star)))
    }
    pub fn scrap_offer(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        ships: &BTreeSet<ShipId>,
    ) -> Result<ScrapOffer, CommandError> {
        if ships.is_empty() {
            return Err(CommandError::Order("Select ships to scrap"));
        }
        let mut refund = 0i64;
        let mut command = 0i64;
        for id in ships {
            let ship = self.ships.get(id).ok_or(CommandError::Order(
                "One of the selected ships is unavailable",
            ))?;
            if ship.owner != owner {
                return Err(CommandError::NotOwner);
            }
            if self.at_owned_colony(ship) {
                refund += i64::from(ship.recorded_price / 4);
            }
            command += i64::from(
                c.hulls
                    .get(&ship.hull_id)
                    .ok_or_else(|| missing("hull", &ship.hull_id))?
                    .command_points,
            );
        }
        Ok(ScrapOffer {
            ships: ships.clone(),
            refund: crate::economy::amount(refund)?,
            command: crate::economy::amount(command)?,
        })
    }
    pub(crate) fn scrap_selected(
        &mut self,
        c: &ContentRegistry,
        owner: EmpireId,
        offer: ScrapOffer,
    ) -> Result<(), CommandError> {
        if self.scrap_offer(c, owner, &offer.ships)? != offer {
            return Err(CommandError::StaleDesign);
        }
        let balance = crate::economy::amount(
            i64::from(self.empires[&owner].treasury) + i64::from(offer.refund),
        )?;
        let mut next = self.clone();
        for id in offer.ships {
            let ship = &next.ships[&id];
            if ship.builder.unwrap_or(owner) != owner
                && next.at_owned_colony(ship)
                && ship.recorded_price >= 4
            {
                next.salvage(c, owner, id);
            }
            next.release_ship_post(owner, id);
            next.take_ship(id);
        }
        next.empires.get_mut(&owner).unwrap().treasury = balance;
        next.refresh_equipment(c, owner)?;
        *self = next;
        Ok(())
    }
    fn salvage(&mut self, c: &ContentRegistry, owner: EmpireId, id: ShipId) {
        let Some(f) = &self.ships[&id].fitted else {
            return;
        };
        let e = &self.empires[&owner];
        let fuel = c
            .equipment
            .fuel
            .iter()
            .rev()
            .find(|f| e.known_techs.contains(&f.tech))
            .or(c.equipment.fuel.first());
        let mut candidates: Vec<_> = fuel
            .into_iter()
            .map(|f| &f.tech)
            .chain([&f.quote.drive, &f.quote.computer, &f.quote.armor])
            .chain(f.fit.banks.iter().map(|b| &b.weapon))
            .chain(
                c.equipment
                    .specials
                    .iter()
                    .filter(|s| f.fit.specials.contains(&s.id))
                    .map(|s| &s.id),
            )
            .filter(|key| c.techs.contains_key(*key) && !e.known_techs.contains(*key))
            .cloned()
            .collect();
        if candidates.is_empty() {
            return;
        }
        let first = self.rng.index(candidates.len());
        let mut selected = vec![candidates.remove(first)];
        for candidate in candidates {
            let chance = 25usize.saturating_sub(5 * (selected.len() - 1));
            if self.rng.index(100) < chance {
                selected.push(candidate);
            }
        }
        for key in selected {
            self.empires
                .get_mut(&owner)
                .unwrap()
                .grant_outside(c, &c.techs[&key]);
        }
    }
}
