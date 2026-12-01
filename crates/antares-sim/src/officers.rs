use crate::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::OnceLock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Profession {
    Captain,
    Administrator,
}

#[derive(Debug, Deserialize)]
pub struct SkillRule {
    pub kind: usize,
    pub bit: u8,
    pub factors: [i32; 2],
    pub step: i32,
    pub value: i32,
    pub labels: [usize; 2],
}

#[derive(Debug, Deserialize)]
pub struct OfficerTemplate {
    #[serde(default)]
    pub name: Option<String>,
    pub id: LeaderId,
    pub profession: Profession,
    pub portrait: usize,
    pub xp: u32,
    pub general: u32,
    pub specialty: u32,
    pub gifts: Vec<u8>,
    #[serde(default)]
    pub random_skills: bool,
    #[serde(default)]
    pub government_gift: bool,
    #[serde(default = "ordinary_visit")]
    pub visit: bool,
    #[serde(default)]
    pub free_salary: bool,
    #[serde(default)]
    pub random_gifts: bool,
    #[serde(default)]
    pub fixed_rank: bool,
}
fn ordinary_visit() -> bool {
    true
}
#[derive(Debug, Deserialize)]
pub struct OfficerRules {
    pub slots: [usize; 2],
    pub promotion_xp: Vec<u32>,
    pub skills: Vec<SkillRule>,
    pub roster: Vec<OfficerTemplate>,
}
impl OfficerRules {
    pub fn template(&self, id: LeaderId) -> Option<&OfficerTemplate> {
        self.roster.iter().find(|t| t.id == id)
    }
    pub(crate) fn validate(&self) -> bool {
        let ids: BTreeSet<_> = self.roster.iter().map(|t| t.id).collect();
        !ids.is_empty()
            && ids.len() == self.roster.len()
            && self.promotion_xp.len() >= 2
            && self.promotion_xp.windows(2).all(|r| r[0] < r[1])
            && self
                .skills
                .iter()
                .all(|s| s.kind <= 2 && s.bit <= 30 && s.step > 0)
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize, Serialize)]
pub enum OfficerPost {
    System(StarId),
    Ship(ShipId),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
pub enum Service {
    Stranded(StarId),
    Free,
    Visiting,
    Waiting(u8),
    Reserve,
    Posted { post: OfficerPost, eta: u8 },
    Lost,
}
impl Service {
    pub fn hired(self) -> bool {
        matches!(self, Self::Reserve | Self::Posted { .. })
    }
}
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct Officer {
    pub id: LeaderId,
    pub profession: Profession,
    pub owner: Option<EmpireId>,
    pub service: Service,
    pub xp: u32,
    pub general: u32,
    pub specialty: u32,
    pub gifts: Vec<u8>,
    value: i32,
}
#[derive(Debug, Default, Clone, Deserialize, Serialize)]
pub struct Officers {
    #[serde(skip)]
    employees: OnceLock<BTreeMap<EmpireId, Vec<LeaderId>>>,
    pub(crate) people: BTreeMap<LeaderId, Officer>,
    last: BTreeMap<EmpireId, u32>,
    rng: Option<OfficerRandom>,
    pub(crate) lore: BTreeSet<EmpireId>,
}
// Older saves retain the exact random stream they started with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
enum OfficerRandom {
    Classic(crate::galaxy::MapRandom),
    Legacy(SimRng),
}
impl OfficerRandom {
    fn index(&mut self, limit: usize) -> usize {
        match self {
            Self::Classic(rng) => rng.index(limit),
            Self::Legacy(rng) => rng.index(limit),
        }
    }
}
// The index is derived from careers. Saving or warming it cannot change campaign equality.
impl PartialEq for Officers {
    fn eq(&self, other: &Self) -> bool {
        self.people == other.people
            && self.last == other.last
            && self.rng == other.rng
            && self.lore == other.lore
    }
}
impl Eq for Officers {}
fn grade(bits: u32, bit: u8) -> Option<usize> {
    match (bits >> bit) & 3 {
        0 => None,
        1 => Some(0),
        _ => Some(1),
    }
}
impl Officer {
    pub fn rank(&self, c: &ContentRegistry, elite: bool) -> i32 {
        let levels = &c.officers.promotion_xp;
        let elite = elite && !c.officers.template(self.id).is_some_and(|t| t.fixed_rank);
        1 + levels
            .iter()
            .take(levels.len() - usize::from(!elite))
            .take_while(|&&v| v <= self.xp)
            .count() as i32
    }
    fn strength(&self, bit: u8, role: bool, rank: i32, normal: i32, enhanced: i32) -> i32 {
        grade(if role { self.specialty } else { self.general }, bit)
            .map_or(0, |g| rank * [normal, enhanced][g] / 10)
    }
    pub fn skills<'a>(
        &self,
        c: &'a ContentRegistry,
    ) -> impl Iterator<Item = (&'a SkillRule, usize)> {
        c.officers.skills.iter().filter_map(|s| {
            let bits = if s.kind == 0 {
                self.general
            } else if s.kind == 1 + self.profession as usize {
                self.specialty
            } else {
                return None;
            };
            grade(bits, s.bit).map(|g| (s, g))
        })
    }
}
impl GameState {
    pub fn officers(&self) -> &BTreeMap<LeaderId, Officer> {
        &self.officers.people
    }
    pub fn officer_rank(&self, c: &ContentRegistry, o: &Officer) -> i32 {
        o.rank(
            c,
            o.owner
                .and_then(|id| self.empires.get(&id))
                .is_some_and(|e| e.race(c).warlord),
        )
    }
    /// Effective skill at the current rank, in the units used by the consuming rule.
    pub fn officer_skill_value(
        &self,
        c: &ContentRegistry,
        o: &Officer,
        rule: &SkillRule,
        grade: usize,
    ) -> i32 {
        if grade > 1 {
            return 0;
        }
        let rank = self.officer_rank(c, o);
        let factor = i64::from(rule.factors[grade]);
        let value = match (rule.kind, rule.bit) {
            // The original assassination roll tests the enhanced bit twice.
            (0, 0) if grade == 0 => 0,
            (0, 2) if o.profession == Profession::Captain => (i64::from(rank) * factor + 2) / 4,
            (0, 8) => [10, 15][grade],
            (0, 16) => i64::from(rank - 1) * factor / 10,
            (1, 8) => i64::from(1 + (rank - 1) / [4, 3][grade]),
            (2, 14) => 5 * ((i64::from(rank) * factor + 25) / 50),
            _ => {
                ((i64::from(rank) + i64::from(rule.step) - 1) / i64::from(rule.step)) * factor / 10
            }
        };
        value.clamp(0, i64::from(i32::MAX)) as i32
    }
    fn skill_at_rank(&self, c: &ContentRegistry, o: &Officer, kind: usize, bit: u8) -> i32 {
        let bits = if kind == 0 { o.general } else { o.specialty };
        grade(bits, bit)
            .and_then(|g| {
                c.officers
                    .skills
                    .iter()
                    .find(|r| r.kind == kind && r.bit == bit)
                    .map(|r| self.officer_skill_value(c, o, r, g))
            })
            .unwrap_or(0)
    }
    pub(crate) fn initialize_officers(&mut self, c: &ContentRegistry, advanced: bool) {
        if !self.officers.people.is_empty() {
            return;
        }
        let mut rng = if self.galaxy_age == GalaxyAge::Legacy {
            OfficerRandom::Legacy(self.rng)
        } else {
            OfficerRandom::Classic(crate::galaxy::MapRandom(self.rng.state as u32))
        };
        for t in &c.officers.roster {
            let mut o = Officer {
                id: t.id,
                profession: t.profession,
                owner: None,
                service: Service::Free,
                xp: t.xp,
                general: t.general,
                specialty: t.specialty,
                gifts: t.gifts.clone(),
                value: 0,
            };
            if t.random_skills {
                o.general = 0;
                o.specialty = 0;
                for _ in 0..5 {
                    let kind = if rng.index(7) < 2 {
                        0
                    } else {
                        1 + t.profession as usize
                    };
                    let bits = if kind == 0 {
                        &mut o.general
                    } else {
                        &mut o.specialty
                    };
                    let choices: Vec<_> = c
                        .officers
                        .skills
                        .iter()
                        .filter(|s| s.kind == kind && grade(*bits, s.bit).is_none())
                        .collect();
                    if !choices.is_empty() {
                        *bits |=
                            1 << (choices[rng.index(choices.len())].bit as usize + rng.index(2));
                    }
                }
            }
            if t.random_gifts {
                o.gifts = vec![rng.index(102) as u8, 102 + rng.index(102) as u8];
            }
            o.value = o
                .skills(c)
                .map(|(s, g)| {
                    let value = if s.kind == 0 && s.bit == 2 {
                        if o.profession == Profession::Captain {
                            3
                        } else {
                            1
                        }
                    } else {
                        s.value
                    };
                    value * (1 + g as i32)
                })
                .sum();
            for app in &o.gifts {
                if *app == 0 {
                    continue;
                }
                if let Some(field) = c
                    .techs
                    .values()
                    .find(|t| t.application == Some(u16::from(*app)))
                    .and_then(|t| c.research_field(&t.id))
                {
                    o.value += if field.cost < 1000 {
                        1
                    } else if field.cost < 5000 {
                        3
                    } else {
                        4
                    };
                } else {
                    o.value = 1
                }
            }
            self.officers.people.insert(t.id, o);
        }
        if advanced {
            let pool: Vec<_> = c
                .officers
                .roster
                .iter()
                .filter(|t| t.visit)
                .map(|t| t.id)
                .collect();
            for (repulsive, n) in [(true, 10), (false, 25)] {
                let mut order = pool.clone();
                let size = order.len().min(n);
                for _ in 0..size {
                    order.swap(rng.index(size), rng.index(size));
                }
                let mut candidates = order
                    .into_iter()
                    .filter(|id| self.officers.people[id].owner.is_none())
                    .collect::<Vec<_>>()
                    .into_iter();
                for e in self
                    .empires
                    .values()
                    .filter(|e| (e.race(c).trait_levels[19] > 0) == repulsive)
                {
                    for id in candidates.by_ref().take(if repulsive { 1 } else { 2 }) {
                        let o = self.officers.people.get_mut(&id).unwrap();
                        o.service = Service::Waiting(0);
                        o.owner = Some(e.id);
                    }
                }
            }
        }
        self.officers.rng = Some(rng);
    }
    pub fn officer_terms(
        &self,
        c: &ContentRegistry,
        a: EmpireId,
        id: LeaderId,
    ) -> Option<(i32, i32)> {
        let o = self.officers.people.get(&id)?;
        let discount = self.empire_skill(c, a, 6, false);
        let wealthy = grade(o.general, 8).is_some();
        let base = i64::from(o.value) * i64::from(o.rank(c, false)) * 10;
        let fee = (base * (1 + i64::from(wealthy)) - i64::from(discount))
            .clamp(0, i64::from(i32::MAX)) as i32;
        Some((
            fee,
            if wealthy || c.officers.template(id)?.free_salary {
                0
            } else {
                (fee / 100 + i32::from(fee % 100 != 0)).max(1)
            },
        ))
    }
    fn staff(&self, a: EmpireId) -> impl Iterator<Item = &Officer> {
        self.officers
            .employees
            .get_or_init(|| {
                let mut by_owner: BTreeMap<_, Vec<_>> = BTreeMap::new();
                for o in self.officers.people.values().filter(|o| o.service.hired()) {
                    if let Some(owner) = o.owner {
                        by_owner.entry(owner).or_default().push(o.id);
                    }
                }
                by_owner
            })
            .get(&a)
            .into_iter()
            .flatten()
            .map(|id| &self.officers.people[id])
    }
    pub(crate) fn empire_skill(
        &self,
        c: &ContentRegistry,
        a: EmpireId,
        bit: u8,
        cumulative: bool,
    ) -> i32 {
        let values = self.staff(a).map(|o| self.skill_at_rank(c, o, 0, bit));
        if cumulative {
            values.sum()
        } else {
            values.max().unwrap_or(0)
        }
    }
    fn officer_at(&self, a: EmpireId, p: OfficerPost) -> Option<&Officer> {
        self.staff(a)
            .find(|o| o.service == Service::Posted { post: p, eta: 0 })
    }
    pub(crate) fn officer_wealth(&self, a: EmpireId) -> i32 {
        self.staff(a)
            .map(|o| o.strength(8, false, 1, 100, 150))
            .sum()
    }
    pub(crate) fn navigator(&self, c: &ContentRegistry, f: &Fleet) -> i32 {
        f.ships
            .iter()
            .map(|&ship| self.ship_navigator_bonus(c, f.owner, ship))
            .max()
            .unwrap_or(0)
    }
    pub(crate) fn ship_navigator_bonus(
        &self,
        c: &ContentRegistry,
        owner: EmpireId,
        ship: ShipId,
    ) -> i32 {
        self.officer_at(owner, OfficerPost::Ship(ship))
            .and_then(|o| {
                grade(o.specialty, 8).map(|g| 1 + (self.officer_rank(c, o) - 1) / [4, 3][g])
            })
            .unwrap_or(0)
    }
    pub(crate) fn counterspy(&self, c: &ContentRegistry, a: EmpireId) -> i32 {
        self.staff(a)
            .map(|o| o.strength(16, false, self.officer_rank(c, o) - 1, 20, 30))
            .max()
            .unwrap_or(0)
    }
    pub(crate) fn ship_instructor(&self, c: &ContentRegistry, a: EmpireId) -> u32 {
        self.staff(a)
            .filter(|o| {
                o.profession == Profession::Administrator
                    && !matches!(o.service, Service::Posted { eta: 1.., .. })
            })
            .map(|o| o.strength(6, true, self.officer_rank(c, o), 10, 15))
            .max()
            .unwrap_or(0) as u32
    }
    pub(crate) fn ground_officer(
        &self,
        c: &ContentRegistry,
        a: EmpireId,
        post: OfficerPost,
    ) -> i32 {
        self.officer_at(a, post)
            .map_or(0, |o| self.skill_at_rank(c, o, 0, 2))
    }
    pub(crate) fn network_assassins(&self, c: &ContentRegistry) -> Vec<(EmpireId, i32)> {
        self.officers
            .people
            .values()
            .rev()
            .filter(|o| o.service.hired() && o.general & 2 != 0)
            .filter_map(|o| Some((o.owner?, 3 * self.officer_rank(c, o))))
            .collect()
    }
    pub(crate) fn officer_pay(&self, c: &ContentRegistry, a: EmpireId) -> i32 {
        self.staff(a)
            .filter_map(|o| self.officer_terms(c, a, o.id))
            .map(|(_, pay)| pay)
            .sum()
    }
    pub(crate) fn local_skill(
        &self,
        c: &ContentRegistry,
        a: EmpireId,
        post: OfficerPost,
        bit: u8,
    ) -> i32 {
        if let Some(defense) = &self.antarans.expedition
            && a == defense.defender
            && post == OfficerPost::Ship(defense.fortress)
            && let Some(o) = self.officers.people.get(&LeaderId(66))
        {
            return self.skill_at_rank(c, o, 2, bit);
        }
        self.staff(a)
            .find(|o| o.service == Service::Posted { post, eta: 0 })
            .map_or(0, |o| {
                self.skill_at_rank(c, o, 1 + o.profession as usize, bit)
            })
    }
    pub fn officer_sites(&self, a: EmpireId, profession: Profession) -> Vec<OfficerPost> {
        match profession {
            Profession::Administrator => self
                .colonies
                .values()
                .filter(|x| x.owner == a && !x.outpost && !x.occupation.vacant)
                .map(|x| x.star_id)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .map(OfficerPost::System)
                .collect(),
            Profession::Captain => self
                .ships
                .values()
                .filter(|s| {
                    s.owner == a
                        && s.fitted.is_some()
                        && self.fleets.values().any(|f| f.ships.contains(&s.id))
                })
                .map(|s| OfficerPost::Ship(s.id))
                .collect(),
        }
    }
    fn post_site(&self, p: OfficerPost) -> Option<StarId> {
        match p {
            OfficerPost::System(id) => Some(id),
            OfficerPost::Ship(id) => self
                .fleets
                .values()
                .find(|f| f.ships.contains(&id))
                .and_then(|f| match f.location {
                    FleetLocation::Orbiting(s) => Some(s),
                    _ => None,
                }),
        }
    }
    pub fn transfer_eta(
        &self,
        a: EmpireId,
        id: LeaderId,
        p: OfficerPost,
    ) -> Result<u8, CommandError> {
        let (eta, occupant) = self.posting_quote(a, id, p)?;
        if occupant.is_some() {
            return Err(CommandError::Order("This posting is occupied"));
        }
        Ok(eta)
    }
    /// The incumbent must still match this preview when the player confirms a replacement.
    pub fn posting_quote(
        &self,
        a: EmpireId,
        id: LeaderId,
        p: OfficerPost,
    ) -> Result<(u8, Option<LeaderId>), CommandError> {
        let o = self
            .officers
            .people
            .get(&id)
            .filter(|o| o.owner == Some(a) && o.service.hired())
            .ok_or(CommandError::Order("Hire this officer before posting"))?;
        if !self.officer_sites(a, o.profession).contains(&p) {
            return Err(CommandError::Order("This posting is unavailable"));
        }
        let occupant = self
            .staff(a)
            .find(|other| matches!(other.service,Service::Posted{post,..} if post==p))
            .map(|o| o.id);
        if occupant == Some(id) {
            return Err(CommandError::Order("Already assigned here"));
        }
        let origin = match o.service {
            Service::Posted { post, eta: 0 } => self.post_site(post),
            Service::Posted { .. } => {
                return Err(CommandError::Order("This officer is in transit"));
            }
            _ => self
                .colonies
                .values()
                .find(|col| col.owner == a && col.buildings.contains("capitol"))
                .or_else(|| self.colonies.values().find(|col| col.owner == a))
                .map(|col| col.star_id),
        };
        Ok((
            if origin.is_some() && origin == self.post_site(p) {
                0
            } else {
                5
            },
            occupant,
        ))
    }
    pub(crate) fn rescue_officer(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        id: LeaderId,
    ) -> bool {
        let profession = self.officers.people[&id].profession;
        if self.staff(a).filter(|o| o.profession == profession).count()
            >= c.officers.slots[profession as usize]
        {
            return false;
        }
        let o = self.officers.people.get_mut(&id).unwrap();
        o.service = Service::Reserve;
        o.owner = Some(a);
        self.officers.employees.take();
        true
    }
    pub(crate) fn officer_command(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        id: LeaderId,
        order: OfficerOrder,
    ) -> Result<(), CommandError> {
        let o = self
            .officers
            .people
            .get(&id)
            .filter(|o| o.owner == Some(a))
            .ok_or(CommandError::Order("Officer unavailable"))?
            .clone();
        let service = match order {
            OfficerOrder::Hire => {
                if !matches!(o.service, Service::Visiting | Service::Waiting(_)) {
                    return Err(CommandError::Order("This officer has no outstanding offer"));
                }
                if self
                    .staff(a)
                    .filter(|s| s.profession == o.profession)
                    .count()
                    >= c.officers.slots[o.profession as usize]
                {
                    return Err(CommandError::Order(
                        "All positions in this profession are filled",
                    ));
                }
                let (cost, _) = self
                    .officer_terms(c, a, id)
                    .ok_or(CommandError::Order("Unknown officer template"))?;
                let empire = self.empires.get_mut(&a).unwrap();
                if empire.treasury < cost {
                    return Err(CommandError::Order("Insufficient BC to hire this officer"));
                }
                empire.treasury -= cost;
                let t = c.officers.template(id).unwrap();
                let gifts = if t.government_gift {
                    vec![match empire.race(c).government {
                        Government::Feudal => 42,
                        Government::Dictatorship => 92,
                        Government::Democracy => 65,
                        Government::Unification => 77,
                    }]
                } else {
                    o.gifts.clone()
                };
                for app in gifts {
                    if let Some(t) = c
                        .techs
                        .values()
                        .find(|t| t.application == Some(u16::from(app)))
                        && self.empires[&a].receives_outside(c, t)
                    {
                        self.grant_application(c, a, &t.id)?;
                    }
                }
                if o.profession == Profession::Captain && grade(o.specialty, 4).is_some() {
                    self.officers.lore.insert(a);
                    self.record_surveys(c);
                }
                Service::Reserve
            }
            OfficerOrder::Defer if o.service == Service::Visiting => Service::Waiting(0),
            OfficerOrder::Dismiss
                if o.service.hired() || matches!(o.service, Service::Waiting(_)) =>
            {
                Service::Free
            }
            OfficerOrder::Recall if matches!(o.service, Service::Posted { .. }) => Service::Reserve,
            OfficerOrder::Replace { post, incumbent } => {
                let (eta, occupant) = self.posting_quote(a, id, post)?;
                if occupant != Some(incumbent) {
                    return Err(CommandError::Order("The previous posting has changed"));
                }
                self.officers.people.get_mut(&incumbent).unwrap().service = Service::Reserve;
                Service::Posted { post, eta }
            }
            OfficerOrder::Post(post) => Service::Posted {
                post,
                eta: self.transfer_eta(a, id, post)?,
            },
            _ => return Err(CommandError::Order("Officer order unavailable")),
        };
        let o = self.officers.people.get_mut(&id).unwrap();
        o.service = service;
        self.officers.employees.take();
        if service == Service::Free {
            let level = o.rank(c, self.empires[&a].race(c).warlord) as usize - 1;
            if let Some(xp) = c.officers.promotion_xp.get(level) {
                o.xp = *xp;
            }
            o.owner = None;
        }
        Ok(())
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OfficerOrder {
    Hire,
    Defer,
    Dismiss,
    Recall,
    Post(OfficerPost),
    Replace {
        post: OfficerPost,
        incumbent: LeaderId,
    },
}
impl GameState {
    pub fn ship_officer_bonus(&self, c: &ContentRegistry, ship: ShipId) -> (i32, i32) {
        let Some(s) = self.ships.get(&ship) else {
            return (0, 0);
        };
        let site = OfficerPost::Ship(ship);
        (
            self.local_skill(c, s.owner, site, 14),
            self.local_skill(c, s.owner, site, 6),
        )
    }
    pub(crate) fn battle_officers(
        &mut self,
        c: &ContentRegistry,
        report: &BattleReport,
        xp: Option<u32>,
    ) {
        let winner = if report.attacker_won {
            report.target.attacker
        } else {
            report.target.defender
        };
        let mut rescues = Vec::new();
        for ship in &report.ships {
            let Some(o) = self.officers.people.values_mut().find(
                |o| matches!(o.service,Service::Posted{post:OfficerPost::Ship(s),..} if s==ship.id),
            ) else {
                continue;
            };
            let Some(owner) = o.owner else { continue };
            let arrived = matches!(o.service, Service::Posted { eta: 0, .. });
            if ship.captured_from.is_some()
                || matches!(ship.fate, ShipFate::Destroyed | ShipFate::Stranded)
            {
                if !arrived {
                    o.service = Service::Reserve
                } else if ship.captured_from.is_none()
                    && self.empires[&owner].known_techs.contains("survival_pods")
                {
                    o.service = Service::Reserve;
                    rescues.push((o.id, owner));
                } else {
                    o.service = Service::Lost;
                    o.owner = None;
                }
            } else if arrived
                && owner == winner
                && let Some(xp) = xp
            {
                let elite = self.empires[&owner].race(c).warlord;
                let before = o.rank(c, elite);
                o.xp = o.xp.saturating_add(xp).min(30000);
                if o.rank(c, elite) > before {
                    let event = Self::officer_notice(
                        owner,
                        o.id,
                        format!("Captain #{} promoted in battle", o.id.0),
                    );
                    self.encounters.officer_reports.push(event);
                }
            }
        }
        self.officers.employees.take();
        for (id, a) in rescues {
            let mut survivors = report
                .ships
                .iter()
                .filter(|s| s.owner == a && self.ships.contains_key(&s.id));
            let first = survivors.next().map(|s| s.id);
            let free = first.into_iter().chain(survivors.map(|s| s.id)).find(|s| {
                !self.staff(a).any(
                    |o| matches!(o.service,Service::Posted{post:OfficerPost::Ship(n),..} if n==*s),
                )
            });
            let o = self.officers.people.get_mut(&id).unwrap();
            if let Some(s) = free {
                o.service = Service::Posted {
                    post: OfficerPost::Ship(s),
                    eta: 0,
                }
            } else if first.is_none() {
                o.service = Service::Lost;
                o.owner = None
            }
            if first.is_some()
                && winner == a
                && let Some(xp) = xp
            {
                o.xp = o.xp.saturating_add(xp).min(30000);
            }
        }
        self.officers.employees.take();
    }
    fn owns_officer_post(&self, a: EmpireId, post: OfficerPost) -> bool {
        match post {
            OfficerPost::System(site) => self.colonies.values().any(|col| {
                col.owner == a && col.star_id == site && !col.outpost && !col.occupation.vacant
            }),
            OfficerPost::Ship(id) => {
                self.ships.get(&id).is_some_and(|ship| ship.owner == a)
                    || self.colonies.values().filter(|col| col.owner == a)
                        .flat_map(|col| &col.build_queue)
                        .any(|item| matches!(item, BuildItem::Reserved(r) if r.ship == id && r.veteran.is_some()))
            }
        }
    }
    pub(crate) fn reconcile_officers(&mut self) {
        let invalid: Vec<_> = self
            .officers
            .people
            .values()
            .filter_map(|o| {
                let owner = o.owner?;
                if self.empires.get(&owner).is_none_or(|e| e.eliminated) {
                    return Some((o.id, Service::Free));
                }
                let Service::Posted { post, eta } = o.service else {
                    return None;
                };
                if self.owns_officer_post(owner, post) {
                    return None;
                }
                Some((
                    o.id,
                    if eta > 0 {
                        Service::Reserve
                    } else {
                        Service::Lost
                    },
                ))
            })
            .collect();
        if !invalid.is_empty() {
            self.officers.employees.take();
        }
        for (id, status) in invalid {
            let o = self.officers.people.get_mut(&id).unwrap();
            o.service = status;
            if status != Service::Reserve {
                o.owner = None;
            }
        }
    }
    pub(crate) fn release_ship_post(&mut self, a: EmpireId, id: ShipId) {
        for o in self
            .officers
            .people
            .values_mut()
            .filter(|o| o.owner == Some(a))
        {
            if matches!(o.service,Service::Posted{post:OfficerPost::Ship(s),..} if s==id) {
                o.service = Service::Reserve;
            }
        }
    }
    pub(crate) fn vacate_system(&mut self, a: EmpireId, site: StarId) {
        for o in self
            .officers
            .people
            .values_mut()
            .filter(|o| o.owner == Some(a))
        {
            if matches!(o.service,Service::Posted{post:OfficerPost::System(s),..} if s==site) {
                o.service = Service::Reserve
            }
        }
    }
    fn officer_notice(a: EmpireId, id: LeaderId, message: String) -> TurnEvent {
        TurnEvent::Officer {
            owner: a,
            id,
            message,
        }
    }
    fn offer_visit(
        &mut self,
        c: &ContentRegistry,
        a: EmpireId,
        rng: &mut OfficerRandom,
        events: &mut Vec<TurnEvent>,
    ) {
        let elapsed = self.turn.saturating_sub(1);
        if elapsed < 5 {
            return;
        }
        let mut counts = [0; 2];
        let mut fame = 0;
        for o in self.officers.people.values().filter(|o| o.owner == Some(a)) {
            if o.service == Service::Visiting {
                return;
            }
            counts[o.profession as usize] += 1;
            if o.service.hired() {
                fame += o.strength(6, false, self.officer_rank(c, o), 10, 15)
            }
        }
        let traits = self.empires[&a].race(c).trait_levels;
        let charming = traits[20] > 0;
        let repulsive = traits[19] > 0;
        let since = elapsed.saturating_sub(*self.officers.last.get(&a).unwrap_or(&0));
        let chance = i32::from(
            (since.wrapping_add(1) as i64 + 5 * i64::from(charming) - 10 * i64::from(repulsive)
                + i64::from(fame)) as i16,
        ) / (1 + counts.iter().sum::<usize>() as i32);
        if chance <= 0
            || counts
                .iter()
                .zip(c.officers.slots)
                .all(|(n, max)| *n >= max)
            || rng.index(100) as i32 >= chance
        {
            return;
        }
        let pool = (elapsed as usize / 5 + 10 + self.empires.len() + 10 * usize::from(charming))
            / (1 + usize::from(!charming && repulsive));
        let size = pool.min(c.officers.roster.len());
        for _ in 0..101 {
            let t = &c.officers.roster[rng.index(size)];
            let Some(o) = self.officers.people.get_mut(&t.id) else {
                continue;
            };
            if t.visit
                && o.service == Service::Free
                && counts[o.profession as usize] < c.officers.slots[o.profession as usize]
            {
                o.owner = Some(a);
                o.service = Service::Visiting;
                self.officers.last.insert(a, elapsed);
                events.push(Self::officer_notice(
                    a,
                    o.id,
                    format!("{:?} #{} seeks employment", o.profession, o.id.0),
                ));
                break;
            }
        }
    }
    fn ai_captain_post(
        &self,
        c: &ContentRegistry,
        a: EmpireId,
        id: LeaderId,
        sites: &[OfficerPost],
    ) -> Option<OfficerPost> {
        let previous = match self.officers.people[&id].service {
            Service::Reserve => None,
            Service::Posted {
                post: OfficerPost::Ship(s),
                eta: 0,
            } => Some(s),
            _ => return None,
        };
        let mut best = previous;
        for &post in sites.iter().rev() {
            let OfficerPost::Ship(candidate) = post else {
                continue;
            };
            if self.transfer_eta(a, id, post).is_err() {
                continue;
            }
            if let Some(old) = previous {
                let same_place = self
                    .fleet_of(old)
                    .zip(self.fleet_of(candidate))
                    .is_some_and(|(old, new)| old.position == new.position);
                if !same_place {
                    continue;
                }
            }
            if best.is_none_or(|old| {
                let ship = &self.ships[&candidate];
                let incumbent = &self.ships[&old];
                let grades = |fit: &FittedShip| {
                    [
                        c.equipment
                            .classes
                            .iter()
                            .position(|x| x.id == fit.fit.hull),
                        c.equipment
                            .shields
                            .iter()
                            .position(|x| x.tech == fit.quote.shield),
                        c.equipment
                            .armor
                            .iter()
                            .position(|x| x.tech == fit.quote.armor),
                        c.equipment
                            .computers
                            .iter()
                            .position(|x| x.tech == fit.quote.computer),
                    ]
                };
                ship.crew_experience > incumbent.crew_experience
                    && ship
                        .fitted
                        .as_ref()
                        .zip(incumbent.fitted.as_ref())
                        .is_some_and(|(candidate, current)| {
                            grades(candidate)
                                .into_iter()
                                .zip(grades(current))
                                .all(|(new, old)| new >= old)
                        })
            }) {
                best = Some(candidate);
            }
        }
        best.filter(|best| Some(*best) != previous)
            .map(OfficerPost::Ship)
    }
    fn ai_officers(&mut self, c: &ContentRegistry, a: EmpireId) -> Result<(), CommandError> {
        let people: Vec<_> = self
            .officers
            .people
            .values()
            .rev()
            .filter(|o| o.owner == Some(a))
            .map(|o| o.id)
            .collect();
        for id in people {
            let o = &self.officers.people[&id];
            let role = o.profession;
            let empire = &self.empires[&a];
            let sites = self.officer_sites(a, role);
            if o.service == Service::Visiting {
                let useful = o.general & 0x3cfc3 != 0
                    || empire.hyper_levels.is_empty() && o.general & 0x3000 != 0
                    || empire.race(c).trait_levels[19] == 0 && o.general & 0xc0000 != 0
                    || role == Profession::Captain && o.specialty & 0xc0c0 != 0;
                let fee = self.officer_terms(c, a, id).unwrap().0;
                let hire =
                    useful && !sites.is_empty() && i64::from(empire.treasury) > i64::from(fee) + 50;
                self.apply_command(
                    c,
                    a,
                    PlayerCommand::Officer {
                        id,
                        order: if hire {
                            OfficerOrder::Hire
                        } else {
                            OfficerOrder::Defer
                        },
                    },
                )?;
            }
            if role == Profession::Captain {
                if let Some(post) = self.ai_captain_post(c, a, id, &sites) {
                    self.apply_command(
                        c,
                        a,
                        PlayerCommand::Officer {
                            id,
                            order: OfficerOrder::Post(post),
                        },
                    )?;
                }
                continue;
            }
            if self.officers.people[&id].service != Service::Reserve {
                continue;
            }
            let o = &self.officers.people[&id];
            let mut best = None;
            for site in sites {
                if self.transfer_eta(a, id, site).is_err() {
                    continue;
                }
                let OfficerPost::System(s) = site else {
                    continue;
                };
                let mut score = 0;
                for col in self
                    .colonies
                    .values()
                    .filter(|col| col.owner == a && col.star_id == s && !col.outpost)
                {
                    let y = self.local_yields(c, col.id)?;
                    let pop = col.population() as i32;
                    for (bit, weight) in [
                        (0, y.cleanup),
                        (2, y.food_produced),
                        (4, pop),
                        (8, y.production),
                        (10, y.max_population as i32 - pop),
                        (12, y.research),
                        (14, pop),
                        (16, i32::from(col.blockaded)),
                    ] {
                        if grade(o.specialty, bit).is_some() {
                            score += i64::from(weight.max(0))
                        }
                    }
                }
                if score > 0 && best.is_none_or(|(prior, _)| score >= prior) {
                    best = Some((score, site))
                }
            }
            if let Some((_, post)) = best {
                self.apply_command(
                    c,
                    a,
                    PlayerCommand::Officer {
                        id,
                        order: OfficerOrder::Post(post),
                    },
                )?;
            }
        }
        Ok(())
    }
    pub(crate) fn advance_officers(
        &mut self,
        c: &ContentRegistry,
        events: &mut Vec<TurnEvent>,
    ) -> Result<(), CommandError> {
        self.initialize_officers(c, false);
        self.reconcile_officers();
        let mut rng = self.officers.rng.unwrap_or(OfficerRandom::Legacy(self.rng));
        for o in self.officers.people.values_mut() {
            let Some(a) = o.owner else { continue };
            if o.service.hired() {
                let elite = self.empires[&a].race(c).warlord;
                let before = o.rank(c, elite);
                o.xp = (o.xp + 1).min(30000);
                let now = o.rank(c, elite);
                if before != now {
                    events.push(Self::officer_notice(
                        a,
                        o.id,
                        format!("{:?} #{} promoted to rank {now}", o.profession, o.id.0),
                    ));
                }
            }
            match o.service {
                Service::Waiting(29..) => {
                    let level = o.rank(c, self.empires[&a].race(c).warlord) as usize - 1;
                    if let Some(xp) = c.officers.promotion_xp.get(level) {
                        o.xp = *xp;
                    }
                    o.service = Service::Free;
                    o.owner = None;
                }
                Service::Waiting(age) => o.service = Service::Waiting(age + 1),
                Service::Posted { post, eta } if eta > 0 => {
                    o.service = Service::Posted { post, eta: eta - 1 };
                    if eta == 1 {
                        events.push(Self::officer_notice(
                            a,
                            o.id,
                            format!("{:?} #{} reached the assigned post", o.profession, o.id.0),
                        ));
                    }
                }
                _ => {}
            }
        }
        let actors: Vec<_> = self
            .empires
            .values()
            .filter(|e| !e.eliminated)
            .map(|e| e.id)
            .collect();
        for a in actors {
            self.offer_visit(c, a, &mut rng, events);
            if !self.empires[&a].is_human && self.conventional_winner().is_none() {
                self.ai_officers(c, a)?;
            }
        }
        self.officers.rng = Some(rng);
        Ok(())
    }
}
impl GameState {
    pub(crate) fn validate_officers(&self, c: Option<&ContentRegistry>) -> Result<(), SaveError> {
        let mut posts = BTreeSet::new();
        for (id, o) in self.officers() {
            let valid_post = match o.service {
                Service::Posted { post, eta } => {
                    let profession = match post {
                        OfficerPost::Ship(_) => Profession::Captain,
                        OfficerPost::System(_) => Profession::Administrator,
                    };
                    profession == o.profession
                        && eta <= 5
                        && o.owner.is_some_and(|a| {
                            posts.insert((a, post)) && self.owns_officer_post(a, post)
                        })
                }
                Service::Waiting(age) => age < 30,
                _ => true,
            };
            if id != &o.id
                || o.xp > 30000
                || o.value < 0
                || !valid_post
                || o.owner.is_some_and(|a| !self.empires.contains_key(&a))
                || matches!(
                    o.service,
                    Service::Stranded(_) | Service::Free | Service::Lost
                ) != o.owner.is_none()
                || c.is_some_and(|c| {
                    c.officers
                        .template(*id)
                        .is_none_or(|t| t.profession != o.profession)
                })
            {
                return Err(SaveError::InvalidState("Invalid officer or posting".into()));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
