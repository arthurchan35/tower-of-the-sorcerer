//! The second F45 right-opening seal. Its Knights can only be approached
//! through the first seal; the existing keyed Flyer entrance stays independent.
use super::{ANTECHAMBER, Location, Tile, TilePos, Tower, east_seal, west_attack};
use crate::game::{TurnRules, flyer};
use anyhow::{Result, ensure};

const fn here(col: i32, row: i32) -> Location {
    Location {
        floor: ANTECHAMBER,
        at: TilePos { col, row },
    }
}
pub(in crate::game) const SEAL: Location = here(3, 1);
pub(in crate::game) const GUARDS: [Location; 2] = [here(4, 0), here(4, 2)];
pub(in crate::game) const ID: u32 = 30;
const PLATE: Location = here(4, 1);
const KEYED_RED: Location = here(1, 4);
const REVERSE_RED: Location = here(1, 2);
const KEYED_YELLOW: Location = here(4, 4);

pub(in crate::game) fn owns(s: Location) -> bool {
    s == SEAL || GUARDS.contains(&s)
}
pub(in crate::game) fn staged_cell(s: Location) -> bool {
    owns(s) || [flyer::YELLOW, flyer::RED, flyer::ITEM].contains(&s)
}
fn clear(t: &Tower, s: Location) -> bool {
    t.floor(ANTECHAMBER).get(s.at).is_none()
}
fn east_open(t: &Tower) -> bool {
    [east_seal::YELLOW, east_seal::SEAL]
        .into_iter()
        .chain(east_seal::GUARDS)
        .all(|s| clear(t, s))
        && east_seal::rooted(t)
}
pub(in crate::game) fn cleared_seals(t: &Tower) -> bool {
    [SEAL].into_iter().chain(GUARDS).all(|s| clear(t, s)) && east_open(t)
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(in crate::game) enum Ingress {
    KeyedWest,
    ClearedSeals,
}

/// A payment pair or the two complete rosters, never the hero's location.
/// Hold the opposite seal shut when proving the older, independent entrance.
pub(in crate::game) fn ingress(t: &Tower) -> Option<Ingress> {
    if clear(t, flyer::YELLOW)
        && clear(t, flyer::RED)
        && t.ordinary_berths_avoiding(flyer::RED, Some(SEAL))
            .any(|s| s == KEYED_RED)
    {
        Some(Ingress::KeyedWest)
    } else {
        cleared_seals(t).then_some(Ingress::ClearedSeals)
    }
}
pub(in crate::game) fn pickup(t: &Tower, from: Option<Location>) -> bool {
    ingress(t).is_some()
        && t.ordinary_berths(flyer::ITEM)
            .any(|p| from.is_none_or(|f| p == f))
}

fn guard_berth(t: &Tower, from: Option<Location>, guard: Location) -> bool {
    east_open(t)
        && t.ordinary_berths_avoiding(guard, Some(SEAL))
            .any(|p| (p == PLATE || p == here(5, guard.at.row)) && from.is_none_or(|f| f == p))
}
fn keyed_berth(t: &Tower, target: Location, from: Location) -> bool {
    t.ordinary_berths_avoiding(target, Some(SEAL))
        .any(|p| p == from)
}
fn pay(t: &Tower, from: Location, to: Location) -> bool {
    if to == flyer::RED {
        (from == KEYED_RED && clear(t, flyer::YELLOW) && keyed_berth(t, to, from))
            || (from == REVERSE_RED && cleared_seals(t) && t.ordinary_berths(to).any(|p| p == from))
    } else {
        (from == KEYED_YELLOW && keyed_berth(t, to, from))
            || (from == here(2, 4)
                && clear(t, flyer::RED)
                && cleared_seals(t)
                && t.ordinary_berths(to).any(|p| p == from))
    }
}
pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    target: Location,
    rules: TurnRules,
) -> bool {
    !rules.no_clip
        && !rules.invulnerable
        && if GUARDS.contains(&target) {
            guard_berth(t, Some(from), target)
        } else if target == flyer::ITEM {
            pickup(t, Some(from))
        } else {
            [flyer::YELLOW, flyer::RED].contains(&target) && pay(t, from, target)
        }
}

/// Project the old payments and the new roster before any later shelf or F44
/// receipt. Actors, seal, Red and item are still solid on entry.
pub(in crate::game) fn restore(
    t: &mut Tower,
    taken: &impl Fn(Location) -> bool,
    attack: i32,
) -> Result<()> {
    let yellow = taken(flyer::YELLOW);
    let red = taken(flyer::RED);
    let independent_yellow = yellow && pay(t, KEYED_YELLOW, flyer::YELLOW);
    if independent_yellow {
        t.clear(flyer::YELLOW);
    }
    // Only gems a player could have earned without the new seal may pierce its Knights.
    let earned_later = if independent_yellow {
        0
    } else {
        west_attack::GEMS.into_iter().filter(|&s| taken(s)).count() as i32
    };
    let before_fights = attack - 3 * earned_later;
    for g in GUARDS.into_iter().filter(|&s| taken(s)) {
        ensure!(
            guard_berth(t, None, g)
                && matches!(t.floor(ANTECHAMBER).get(g.at), Some(Tile::Enemy(e)) if e.id == ID && before_fights > e.stats.defense),
            "F45 west Knight without an eastern approach or pre-fight attack"
        );
        t.defeat_enemy(g, ID);
    }
    ensure!(
        taken(SEAL) == clear(t, SEAL),
        "F45 west seal disagrees with its two Knights"
    );
    if red {
        ensure!(
            pay(t, KEYED_RED, flyer::RED) || pay(t, REVERSE_RED, flyer::RED),
            "unrooted F45 Flyer red payment"
        );
        t.clear(flyer::RED);
    }
    if yellow && !independent_yellow {
        ensure!(
            pay(t, here(2, 4), flyer::YELLOW),
            "unrooted F45 Flyer yellow payment"
        );
        t.clear(flyer::YELLOW);
    }
    if taken(flyer::ITEM) {
        ensure!(pickup(t, None), "Up Flyer without a rooted pickup");
        t.clear(flyer::ITEM);
    }
    Ok(())
}
