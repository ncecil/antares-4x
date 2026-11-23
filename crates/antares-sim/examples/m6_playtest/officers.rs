use super::*;
fn posting(
    g: &mut GameState,
    c: &ContentRegistry,
    id: LeaderId,
    action: OfficerOrder,
) -> Result<()> {
    order(g, c, PlayerCommand::Officer { id, order: action })?;
    Ok(())
}
fn yields(g: &GameState, c: &ContentRegistry, id: ColonyId) -> Result<[i32; 5]> {
    let y = g.colony_yields(c, id)?;
    Ok([
        y.food_produced,
        y.production,
        y.research,
        y.gross_income,
        y.morale,
    ])
}
pub(super) fn journey(mut g: GameState, c: &ContentRegistry, out: &Path) -> Result<()> {
    let a = g.player_empire();
    let mut sites = g.colonies().values().filter(|col| col.owner == a);
    let home = sites.next().ok_or("Missing home colony")?.clone();
    let frontier = sites
        .find(|col| col.star_id != home.star_id)
        .ok_or("Missing frontier system")?
        .clone();
    let mut captain = None;
    let mut admin = None;
    for _ in 0..500 {
        let offers: Vec<_> = g
            .officers()
            .values()
            .filter(|o| o.owner == Some(a) && o.service == Service::Visiting)
            .cloned()
            .collect();
        for o in offers {
            let wanted = match o.profession {
                Profession::Administrator => admin.is_none() && o.specialty & 0xf33f != 0,
                Profession::Captain => captain.is_none() && o.specialty & 0xc000 != 0,
            };
            let (fee, pay) = g.officer_terms(c, a, o.id).unwrap();
            if !wanted || g.empires()[&a].treasury < fee {
                posting(&mut g, c, o.id, OfficerOrder::Defer)?;
                continue;
            }
            let before = g.empires()[&a].treasury;
            let salary = g.empire_summary(c, a)?.officer_upkeep;
            let mut defer = GameState::load_from_json(&g.save_to_json()?)?;
            posting(&mut defer, c, o.id, OfficerOrder::Defer)?;
            assert_eq!(before, defer.empires()[&a].treasury);
            posting(&mut g, c, o.id, OfficerOrder::Hire)?;
            assert_eq!(g.empires()[&a].treasury, before - fee);
            println!(
                "T{} hired {:?} #{} for {fee} BC, salary {pay}, cash {before} -> {}, payroll {salary} -> {}",
                g.turn(),
                o.profession,
                o.id.0,
                g.empires()[&a].treasury,
                g.empire_summary(c, a)?.officer_upkeep
            );
            match o.profession {
                Profession::Administrator => {
                    admin = Some(o.id);
                    let post = OfficerPost::System(home.star_id);
                    let before = yields(&g, c, home.id)?;
                    posting(&mut g, c, o.id, OfficerOrder::Post(post))?;
                    let after = yields(&g, c, home.id)?;
                    println!(
                        "{} before and after posting {before:?} -> {after:?}",
                        home.name
                    );
                }
                Profession::Captain => captain = Some(o.id),
            }
        }
        if admin.is_some() && captain.is_some() {
            break;
        }
        turn(&mut g, c)?;
    }
    let admin = admin.ok_or("No local administrator hired")?;
    let captain = captain.ok_or("No gunnery captain hired")?;
    let site = OfficerPost::System(frontier.star_id);
    let prior = yields(&g, c, home.id)?;
    assert_eq!(g.transfer_eta(a, admin, site)?, 5);
    posting(&mut g, c, admin, OfficerOrder::Post(site))?;
    println!(
        "T{} administrator transferred from {} to {}, home output {prior:?} -> {:?}",
        g.turn(),
        home.name,
        frontier.name,
        yields(&g, c, home.id)?
    );
    for _ in 0..4 {
        turn(&mut g, c)?;
    }
    assert_eq!(
        g.officers()[&admin].service,
        Service::Posted { post: site, eta: 1 }
    );
    let transit = yields(&g, c, frontier.id)?;
    turn(&mut g, c)?;
    let arrived = yields(&g, c, frontier.id)?;
    let mut reserve = g.clone();
    posting(&mut reserve, c, admin, OfficerOrder::Recall)?;
    println!(
        "T{} {} ETA1 {transit:?}, arrival {arrived:?}, same turn recalled {:?}",
        g.turn(),
        frontier.name,
        yields(&reserve, c, frontier.id)?
    );
    posting(
        &mut g,
        c,
        admin,
        OfficerOrder::Post(OfficerPost::System(home.star_id)),
    )?;
    for _ in 0..4 {
        turn(&mut g, c)?;
    }
    let transit = yields(&g, c, home.id)?;
    turn(&mut g, c)?;
    let arrived = yields(&g, c, home.id)?;
    let mut recalled = g.clone();
    posting(&mut recalled, c, admin, OfficerOrder::Recall)?;
    let without = yields(&recalled, c, home.id)?;
    assert_ne!(
        arrived, without,
        "The administrator must change actual colony output"
    );
    println!(
        "T{} returned to {}, in transit {transit:?}, arrived {arrived:?}, same turn in reserve {without:?}",
        g.turn(),
        home.name
    );
    // Commission the same armed hull used in the comparison branches.
    let design = g.empires()[&a]
        .library
        .values()
        .find(|d| d.original == "destroyer" && !d.retired)
        .ok_or("No destroyer")?
        .current
        .id;
    let product = BuildItem::Design(g.empires()[&a].design_offer(c, design)?);
    order(
        &mut g,
        c,
        PlayerCommand::SetBuildQueue {
            colony_id: home.id,
            queue: vec![product],
        },
    )?;
    if let Ok((head, price)) = g.buy_quote(c, home.id)
        && price <= g.empires()[&a].treasury
    {
        order(
            &mut g,
            c,
            PlayerCommand::Buy {
                colony_id: home.id,
                head,
                price,
            },
        )?;
    }
    let ship =
        loop {
            turn(&mut g, c)?;
            if let Some(s) = g.ships().values().find(|s| {
                s.owner == a && s.fitted.as_ref().is_some_and(|f| f.fit.hull == "destroyer")
            }) {
                break s.id;
            }
        };
    posting(
        &mut g,
        c,
        captain,
        OfficerOrder::Post(OfficerPost::Ship(ship)),
    )?;
    for _ in 0..5 {
        if matches!(
            g.officers()[&captain].service,
            Service::Posted { eta: 0, .. }
        ) {
            break;
        }
        turn(&mut g, c)?;
    }
    g.save_to_file(out.join("command.json"))?;
    let fleet = g.fleet_of(ship).unwrap().id;
    let skill = g.officer_rank(c, &g.officers()[&captain])
        * if g.officers()[&captain].specialty & 0x8000 != 0 {
            15
        } else {
            10
        }
        / 2;
    println!(
        "T{} captain #{} on ship #{} ({fleet:?}), arrived weaponry +{skill}",
        g.turn(),
        captain.0,
        ship.0
    );
    let mut routes: Vec<_> = g
        .stars()
        .keys()
        .copied()
        .filter(|s| *s != home.star_id && g.is_star_in_fuel_range(c, a, fleet, *s))
        .collect();
    routes.sort_by_key(|s| (g.fleet_eta_turns(c, fleet, *s), *s));
    // Try actual scouting orders from the same earned checkpoint. Report a
    // comparison only when both branches fight the same target and diverge.
    for destination in routes {
        let mut trial = g.clone();
        for rival in &g.empires()[&a].visible_empires {
            if !g.at_war(a, *rival) {
                order(
                    &mut trial,
                    c,
                    PlayerCommand::Negotiate {
                        other: *rival,
                        terms: Terms::War,
                    },
                )?;
            }
        }
        order(
            &mut trial,
            c,
            PlayerCommand::MoveFleet {
                fleet_id: fleet,
                destination,
            },
        )?;
        if compare_battle(trial, c, captain, fleet, out)? {
            return Ok(());
        }
    }
    Err("No armed encounter changed after recalling the captain".into())
}
fn compare_battle(
    mut g: GameState,
    c: &ContentRegistry,
    captain: LeaderId,
    fleet: FleetId,
    out: &Path,
) -> Result<bool> {
    let ship = match g.officers()[&captain].service {
        Service::Posted {
            post: OfficerPost::Ship(s),
            ..
        } => s,
        _ => return Ok(false),
    };
    let mut plain = g.clone();
    posting(&mut plain, c, captain, OfficerOrder::Recall)?;
    for _ in 0..35 {
        if !g.fleets().contains_key(&fleet) || !plain.fleets().contains_key(&fleet) {
            return Ok(false);
        }
        for branch in [&mut g, &mut plain] {
            order(branch, c, PlayerCommand::EndTurn)?;
        }
        loop {
            match (g.encounter(), plain.encounter()) {
                (None, None) => break,
                (Some(Encounter::Targets(x)), Some(Encounter::Targets(y))) if x == y => {
                    let target = x[0];
                    let engage = target.defender == g.player_empire()
                        || target.fleet == fleet
                        || g.defending_fleets(target).any(|f| f.id == fleet);
                    for branch in [&mut g, &mut plain] {
                        order(branch, c, PlayerCommand::DecideBattle { target, engage })?;
                    }
                }
                (Some(Encounter::Result(with)), Some(Encounter::Result(without))) => {
                    if with.ships.iter().any(|s| s.id == ship)
                        && with != without
                        && with.rounds > 0
                        && without.rounds > 0
                    {
                        println!(
                            "T{} battle at {} with / without captain: {} / {} rounds, damage and fates {:?} / {:?}",
                            g.turn(),
                            g.stars()[&with.target.star].name,
                            with.rounds,
                            without.rounds,
                            with.ships,
                            without.ships
                        );
                        g.save_to_file(out.join("officer-battle.json"))?;
                        for branch in [&mut g, &mut plain] {
                            order(branch, c, PlayerCommand::AcknowledgeBattle)?;
                        }
                        return Ok(true);
                    }
                    for branch in [&mut g, &mut plain] {
                        order(branch, c, PlayerCommand::AcknowledgeBattle)?;
                    }
                }
                (Some(Encounter::Orbit(x)), Some(Encounter::Orbit(y)))
                    if x.result.is_some() == y.result.is_some() =>
                {
                    let response = if x.result.is_some() {
                        OrbitOrder::Continue
                    } else {
                        OrbitOrder::Refrain
                    };
                    for branch in [&mut g, &mut plain] {
                        order(branch, c, PlayerCommand::Orbit(response))?;
                    }
                }
                _ => return Ok(false),
            }
        }
    }
    Ok(false)
}
