//! F43's center/rim Yellow connects two already playable rooms. The route
//! proving its first payment must not cross the link it is trying to prove.
use super::foothold::{F43_CENTER_GATE, F43_RIM_GATE};
use super::{Location, Tower};
use crate::game::{Direction, GRID_SIZE, TilePos, TurnRules, wizard};
use std::collections::VecDeque;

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

/// Least future pulse cost, *excluding* the current square. Reverse 0-1
/// search charges the square a forward traveler would enter, not its predecessor.
/// Items, enemies and unpaid doors are not promises of a free escape.
pub(in crate::game) fn return_cost(
    tower: &Tower,
    at: TilePos,
    removed: Option<TilePos>,
    immune: bool,
) -> Option<i32> {
    let floor = tower.floor(LINK.floor);
    let ground = |p: TilePos| p.in_bounds() && (Some(p) == removed || floor.get(p).is_none());
    if !ground(at) {
        return None;
    }
    let mut steps = [[u8::MAX; GRID_SIZE as usize]; GRID_SIZE as usize];
    let mut queue = VecDeque::new();
    for (stair, exit, berth) in [(10, 42, 9), (0, 45, 1)] {
        let p = TilePos::new(0, berth);
        if ground(p)
            && tower
                .landing(Location {
                    floor: LINK.floor,
                    at: TilePos::new(0, stair),
                })
                .is_some_and(|s| s.floor == exit)
        {
            steps[p.row as usize][p.col as usize] = 0;
            queue.push_back(p);
        }
    }
    while let Some(p) = queue.pop_front() {
        let distance = steps[p.row as usize][p.col as usize];
        if p == at {
            return Some(100 * i32::from(distance));
        }
        let warded = !immune && wizard::pulse(floor, p, removed) != 0;
        for prev in CARDINAL
            .map(|d| p.step(d))
            .into_iter()
            .filter(|&p| ground(p))
        {
            let best = &mut steps[prev.row as usize][prev.col as usize];
            let proposed = distance + u8::from(warded);
            if proposed < *best {
                *best = proposed;
                if warded {
                    queue.push_back(prev);
                } else {
                    queue.push_front(prev);
                }
            }
        }
    }
    None
}
