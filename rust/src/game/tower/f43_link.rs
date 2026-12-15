//! F43's center/rim Yellow connects two already playable rooms. The route
//! proving its first payment must not cross the link it is trying to prove.
use super::foothold::{F43_CENTER_GATE, F43_RIM_GATE};
use super::{Location, Tower, f43_high, f43_knights};
use crate::game::{Direction, GRID_SIZE, TilePos, TurnRules, wizard};
use anyhow::Result;
use std::{cmp::Reverse, collections::BinaryHeap};

pub(in crate::game) const LINK: Location = Location {
    floor: 43,
    at: TilePos { col: 7, row: 5 },
};
const WEST: TilePos = TilePos { col: 6, row: 5 };
const EAST: TilePos = TilePos { col: 8, row: 5 };
const CARDINAL: [Direction; 4] = [
    Direction::Left,
    Direction::Right,
    Direction::Up,
    Direction::Down,
];

#[derive(Default)]
pub(super) struct Approaches {
    pub west: bool,
    pub east: bool,
}

pub(super) fn approaches(tower: &Tower) -> Approaches {
    let floor = tower.floor(LINK.floor);
    let mut roots = Approaches::default();
    for berth in tower.ordinary_berths(LINK) {
        roots.west |= berth.at == WEST && floor.get(F43_CENTER_GATE.at).is_none();
        roots.east |= berth.at == EAST && floor.get(F43_RIM_GATE.at).is_none();
    }
    roots
}

pub(in crate::game) fn may_pay(tower: &Tower, from: Location, rules: TurnRules) -> bool {
    if from.floor != LINK.floor || rules.no_clip || rules.invulnerable {
        return false;
    }
    let roots = approaches(tower);
    (from.at == WEST && roots.west) || (from.at == EAST && roots.east)
}

pub(in crate::game) fn open(tower: &Tower, site: Location) -> bool {
    site.floor == LINK.floor && tower.floor(LINK.floor).get(LINK.at).is_none()
}

/// The only newly shared dependency is the center link: restore the subset of
/// old claims that has a real payer/fighting berth on the board as it stands.
pub(super) fn advance(t: &mut Tower, taken: impl Fn(Location) -> bool, attack: i32) -> Result<()> {
    loop {
        let mut changed = f43_knights::advance(t, &taken, attack)?;
        if taken(LINK) && !open(t, LINK) {
            let r = approaches(t);
            if r.west || r.east {
                t.clear(LINK);
                changed = true;
            }
        }
        if !changed {
            return Ok(());
        }
    }
}

/// Lowest future damage to a real stair on the projected board. Each forward
/// edge pays its destination's live spells, never the hero's current cell.
/// Unclaimed loot, undefeated enemies and future payments are not exits.
pub(in crate::game) fn return_cost(
    tower: &Tower,
    at: TilePos,
    removed: Option<TilePos>,
    movement: Option<f43_high::Shift>,
    immune: bool,
) -> Option<i32> {
    let f = tower.floor(LINK.floor);
    let tile = |p| {
        if Some(p) == removed || movement.is_some_and(|m| m.from.at == p) {
            None
        } else if let Some(m) = movement.filter(|m| m.to.at == p) {
            Some(m.body)
        } else {
            f.get(p).copied()
        }
    };
    let ground = |p: TilePos| p.in_bounds() && tile(p).is_none();
    if !ground(at) {
        return None;
    }
    let exits = [(10, 42, 9), (0, 45, 1)].map(|(stair, exit, berth)| {
        tower
            .landing(Location {
                at: TilePos::new(0, stair),
                ..LINK
            })
            .filter(|s| s.floor == exit)
            .map(|_| TilePos::new(0, berth))
    });
    let mut distances = [[i32::MAX; GRID_SIZE as usize]; GRID_SIZE as usize];
    distances[at.row as usize][at.col as usize] = 0;
    let mut pending = BinaryHeap::from([Reverse((0, at))]);
    while let Some(Reverse((cost, p))) = pending.pop() {
        if exits.contains(&Some(p)) {
            return Some(cost);
        }
        if cost != distances[p.row as usize][p.col as usize] {
            continue;
        }
        for next in CARDINAL
            .map(|d| p.step(d))
            .into_iter()
            .filter(|&n| ground(n))
        {
            let distance = cost
                + if immune {
                    0
                } else {
                    wizard::pulse_with(next, tile)
                };
            let best = &mut distances[next.row as usize][next.col as usize];
            if distance < *best {
                *best = distance;
                pending.push(Reverse((distance, next)));
            }
        }
    }
    None
}
