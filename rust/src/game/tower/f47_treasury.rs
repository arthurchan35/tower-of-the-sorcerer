//! The west treasury has one external mouth. Neither the stair back from F48
//! nor a future pickup is a witness for the first payment.
mod funding;
pub(super) use funding::{Credit, witness};
#[cfg(test)]
pub(super) use funding::{funded, no_blue_crossing};

use super::{Location, Tower, foothold};
use crate::game::{Direction, GRID_SIZE, Tile, TilePos, TurnRules, wizard};
use anyhow::{Result, ensure};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashSet},
};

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
const PRIOR_YELLOWS: [Location; 12] = [
    on(41, 5, 2),
    on(41, 5, 3),
    on(41, 5, 4),
    on(42, 3, 6),
    on(42, 2, 8),
    on(43, 0, 3),
    on(46, 10, 3),
    on(46, 10, 6),
    on(46, 10, 8),
    site(10, 4),
    wizard::high::GATE,
    wizard::NW_YELLOW,
];
pub(in crate::game) const YELLOW: Location = site(1, 5);
pub(in crate::game) const BLUE: Location = site(3, 3);
pub(in crate::game) const BAT: Location = site(2, 6);
pub(in crate::game) const APPRENTICE: Location = site(5, 6);
pub(in crate::game) const ATTACK: Location = site(4, 3);
pub(in crate::game) const DEFENSE: Location = site(5, 3);
pub(in crate::game) const BLUE_KEY: Location = site(4, 4);
pub(in crate::game) const YELLOW_KEY: Location = site(5, 4);
pub(super) const ROLES: [Location; 8] = [
    YELLOW, BLUE, ATTACK, DEFENSE, BLUE_KEY, YELLOW_KEY, BAT, APPRENTICE,
];
const MOUTH: Location = site(0, 5);
const BLUE_BERTH: Location = site(2, 3);

pub(in crate::game) fn inside(s: Location) -> bool {
    s.floor == 47
        && matches!(
            (s.at.col, s.at.row),
            (1, 5) | (2, 3..=7) | (3, 3) | (4..=5, 3..=6) | (5, 7)
        )
}

fn empty(t: &Tower, s: Location) -> bool {
    t.floor(s.floor).get(s.at).is_none()
}

/// Reach the west column from the lower F45→46 staircase, with no F48
/// return or new room as a seed. A displaced-but-still-live east High
/// blocks the paid northwest corridor just as in the previous revision.
fn rooted(t: &Tower) -> bool {
    PRIOR_YELLOWS
        .into_iter()
        .chain([wizard::NW_BLUE, wizard::high::ANCHOR, wizard::high::PIN])
        .all(|s| empty(t, s))
        && t.early_landing(45, 46).is_some_and(|entry| {
            foothold::walkable_avoiding(t, entry, 46..=47, false, inside).contains(&MOUTH)
        })
}

fn reached(t: &Tower, blocked: Option<Location>) -> HashSet<Location> {
    foothold::walkable_avoiding(t, MOUTH, 47..=47, false, |s| {
        (!inside(s) && s != MOUTH) || Some(s) == blocked
    })
}

fn berth(t: &Tower, from: Location, to: Location) -> bool {
    if !empty(t, to) {
        if to == YELLOW {
            return from == MOUTH;
        }
        if to == BLUE && from != BLUE_BERTH {
            return false;
        }
    }
    empty(t, from) && reached(t, None).contains(&from)
}

pub(in crate::game) fn may_enter(
    t: &Tower,
    from: Location,
    to: Location,
    rules: TurnRules,
) -> bool {
    !rules.no_clip && !rules.invulnerable && rooted(t) && berth(t, from, to)
}

/// Cheapest damage on *future* arrivals up to the outside column. Only this
/// turn's actual target is projected empty. A loose key, gem or living enemy
/// cannot shorten the return, even if collecting/defeating it would be safe.
pub(in crate::game) fn local_cost(t: &Tower, at: TilePos, removed: Option<TilePos>) -> Option<i32> {
    let floor = t.floor(47);
    let tile = |p| floor.get(p).copied().filter(|_| Some(p) != removed);
    if tile(at).is_some() {
        return None;
    }
    let mut costs = [[i32::MAX; GRID_SIZE as usize]; GRID_SIZE as usize];
    costs[at.row as usize][at.col as usize] = 0;
    let mut queue = BinaryHeap::from([Reverse((0, at))]);
    while let Some(Reverse((cost, p))) = queue.pop() {
        if p == MOUTH.at {
            return Some(cost);
        }
        if cost != costs[p.row as usize][p.col as usize] {
            continue;
        }
        for d in [
            Direction::Left,
            Direction::Right,
            Direction::Down,
            Direction::Up,
        ] {
            let q = p.step(d);
            if (q != MOUTH.at && !inside(Location { at: q, ..MOUTH })) || tile(q).is_some() {
                continue;
            }
            let next = cost + wizard::pulse_with(q, tile);
            let old = &mut costs[q.row as usize][q.col as usize];
            if next < *old {
                *old = next;
                queue.push(Reverse((next, q)));
            }
        }
    }
    None
}

/// Resolve only claimed original cells, from ground already witnessed. In
/// particular the attack gem blocks entry to the remaining three prizes.
/// The Bat fork doesn't require a Blue and neither fight gates the four items.
pub(super) fn restore(
    t: &mut Tower,
    taken: impl Fn(Location) -> bool,
    hero: Location,
    attack: i32,
) -> Result<()> {
    ensure!(
        taken(YELLOW) && rooted(t),
        "F47 treasury without its paid, rooted west entrance"
    );
    t.clear(YELLOW);
    if taken(BLUE) {
        ensure!(
            reached(t, Some(BLUE)).contains(&BLUE_BERTH),
            "unrooted F47 Blue"
        );
        t.clear(BLUE);
    }
    loop {
        let ground = reached(t, None);
        let mut changed = false;
        for s in [ATTACK, DEFENSE, BLUE_KEY, YELLOW_KEY, BAT, APPRENTICE] {
            if !taken(s) || empty(t, s) {
                continue;
            }
            let adjacent = [
                Direction::Up,
                Direction::Down,
                Direction::Right,
                Direction::Left,
            ]
            .into_iter()
            .any(|d| {
                ground.contains(&Location {
                    at: s.at.step(d),
                    ..s
                })
            });
            if !adjacent {
                continue;
            }
            if let Some(Tile::Enemy(e)) = t.floor(47).get(s.at) {
                ensure!(attack > e.stats.defense, "undamageable F47 treasury guard");
            }
            t.clear(s);
            changed = true;
        }
        if !changed {
            break;
        }
    }
    ensure!(
        ROLES.into_iter().all(|s| !taken(s) || empty(t, s))
            && (!inside(hero) || reached(t, None).contains(&hero)),
        "unreachable F47 treasury receipt or pose"
    );
    Ok(())
}
