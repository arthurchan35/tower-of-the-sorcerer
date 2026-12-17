//! The west treasury has one external mouth. Neither the stair back from F48
//! nor a future pickup is a witness for the first payment.

mod funding;
mod history;
pub(super) use history::Goal;
mod rail;

#[cfg(test)]
pub(super) use funding::funded;
pub(super) use funding::{Credit, no_blue_crossing, witness};
pub(in crate::game) use rail::{HIGH, UPPER, validate};

use super::{Location, Tower, foothold};
#[cfg(test)]
use crate::game::{ActionResult, PlayerStats};
use crate::game::{Direction, Tile, TilePos, TurnRules, wizard};
use anyhow::{Result, ensure};
use std::collections::HashSet;

const fn on(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}
const fn site(col: i32, row: i32) -> Location {
    on(wizard::SOUTH_PASSAGE, col, row)
}
/// Unavoidable historical payments, not every optional open door on these
/// floors. Visiting F42 for the first time predates the F41 cut and Page travel.
pub(super) const PRIOR_YELLOWS: [Location; 10] = [
    on(41, 5, 2),
    on(41, 5, 3),
    on(41, 5, 4),
    on(42, 3, 6),
    on(42, 2, 8),
    on(43, 0, 3),
    on(46, 10, 6),
    EAST_OUTER,
    wizard::high::GATE,
    wizard::NW_YELLOW,
];
pub(super) const EAST_OUTER: Location = site(10, 4);
pub(super) fn prior_yellow(s: Location) -> bool {
    PRIOR_YELLOWS.contains(&s)
        || [super::f46_passage::EAST, super::f46_passage::UPPER_EAST].contains(&s)
}
pub(in crate::game) const YELLOW: Location = site(1, 5);
pub(in crate::game) const BLUE: Location = site(3, 3);
pub(in crate::game) const BAT: Location = site(2, 6);
pub(in crate::game) const APPRENTICE: Location = site(5, 6);
pub(in crate::game) const ATTACK: Location = site(4, 3);
pub(in crate::game) const DEFENSE: Location = site(5, 3);
pub(in crate::game) const BLUE_KEY: Location = site(4, 4);
pub(in crate::game) const YELLOW_KEY: Location = site(5, 4);
pub(super) const ROLES: [Location; 9] = [
    YELLOW, BLUE, ATTACK, DEFENSE, BLUE_KEY, YELLOW_KEY, BAT, APPRENTICE, UPPER,
];
pub(super) const MOUTH: Location = site(0, 5);
const BLUE_BERTH: Location = site(2, 3);

/// The upper Yellow buys passage without stepping onto the live caster's rail.
pub(in crate::game) fn payment_berth(from: Location, door: Location) -> Option<(Location, bool)> {
    match door {
        YELLOW | BLUE => Some((door, true)),
        UPPER => Some((from, false)),
        _ => None,
    }
}
#[cfg(test)]
pub(in crate::game) fn plan_door_payment(
    tower: &Tower,
    from: Location,
    door: Location,
    stats: &PlayerStats,
) -> Option<Result<Location, ActionResult>> {
    let (landing, arrival) = payment_berth(from, door)?;
    Some(
        super::f47_passage::admit(tower, landing, stats, 0, Some(door.at), arrival)
            .map(|_| landing),
    )
}

pub(in crate::game) fn inside(s: Location) -> bool {
    s.floor == 47
        && matches!(
            (s.at.col, s.at.row),
            (1, 5) | (2, 3..=7) | (3, 3 | 7) | (4..=5, 3..=7)
        )
}

fn domain(p: TilePos) -> bool {
    p == MOUTH.at || inside(Location { at: p, ..MOUTH })
}
fn neighbors(p: TilePos) -> impl Iterator<Item = TilePos> {
    [
        Direction::Left,
        Direction::Right,
        Direction::Down,
        Direction::Up,
    ]
    .map(|d| p.step(d))
    .into_iter()
}
pub(in crate::game) fn rail(s: Location) -> bool {
    rail::RAIL.contains(&s)
}
fn empty(t: &Tower, s: Location) -> bool {
    t.floor(s.floor).get(s.at).is_none()
}

/// Reach the west column from the lower F45→46 staircase, with no F48
/// return or new room as a seed. A displaced-but-still-live east High
/// blocks the paid northwest corridor just as in the previous revision.
pub(super) fn rooted(t: &Tower) -> bool {
    if super::f47_passage::extended(t) {
        return super::f47_passage::historically_open(t, MOUTH);
    }
    super::f46_passage::Berth::Upstairs
        .routes(t)
        .next()
        .is_some()
        && PRIOR_YELLOWS
            .into_iter()
            .chain([wizard::NW_BLUE, wizard::high::ANCHOR, wizard::high::PIN])
            .all(|s| empty(t, s))
        && t.early_landing(45, 46).is_some_and(|entry| {
            foothold::walkable_avoiding(t, entry, 46..=47, false, inside).contains(&MOUTH)
        })
}

fn reached(t: &Tower) -> HashSet<Location> {
    foothold::walkable_avoiding(t, MOUTH, 47..=47, false, |s| !inside(s) && s != MOUTH)
}

pub(super) fn payer(to: Location, from: TilePos) -> bool {
    if to == YELLOW {
        from == MOUTH.at
    } else if to == BLUE {
        from == BLUE_BERTH.at || from == ATTACK.at
    } else if to == UPPER {
        from == site(2, 7).at || from == HIGH.at
    } else {
        false
    }
}
fn berth(t: &Tower, from: Location, to: Location) -> bool {
    if matches!(t.floor(47).get(to.at), Some(Tile::Door(_))) && !payer(to, from.at) {
        return false;
    }
    empty(t, from) && reached(t).contains(&from)
}

pub(in crate::game) fn may_enter(
    t: &Tower,
    from: Location,
    to: Location,
    rules: TurnRules,
) -> bool {
    !rules.no_clip && !rules.invulnerable && rooted(t) && berth(t, from, to)
}

/// Stage only the signed sparse board. A paid Yellow overlaid by an Enemy
/// is one receipt, not an independent Boolean. Funding and order are proved
/// jointly by the local history witness after the exact wallet is available.
pub(super) fn project(
    t: &mut Tower,
    taken: impl Fn(Location) -> bool,
    shifted: impl Fn(Location) -> bool,
) -> Result<()> {
    ensure!(
        taken(YELLOW) && rooted(t),
        "F47 treasury without rooted paid entrance"
    );
    let displaced: Vec<_> = rail::RAIL.into_iter().filter(|&s| shifted(s)).collect();
    ensure!(
        displaced.len() <= 1 && (displaced.is_empty() || taken(HIGH)),
        "duplicate F47 treasury High"
    );
    let (_, actor) = rail::body(t.floor(47)).expect("validated treasury layout");
    for s in ROLES.into_iter().chain([HIGH]) {
        if taken(s) {
            t.clear(s);
        }
    }
    if let Some(&s) = displaced.first() {
        t.set(s, actor);
    }
    Ok(())
}
