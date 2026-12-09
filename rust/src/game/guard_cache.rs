//! Floor 34's eight one-door booths share a single reward. Their exact board
//! cells *are* the encounter state; there is no extra saved flag or kill count.
use anyhow::{Result, ensure};

use super::{Blocker, DoorColor, Floor, ItemKind, Location, Tile, TilePos, Tower};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 34,
        at: TilePos { col, row },
    }
}

pub(super) const ENTRY: Location = site(1, 10);
pub(super) const WALL: Location = site(1, 5);
pub(super) const GUARDS: [(Location, u32); 8] = [
    (site(4, 7), 1),
    (site(6, 7), 22),
    (site(8, 7), 9),
    (site(10, 7), 19),
    (site(4, 3), 18),
    (site(6, 3), 2),
    (site(8, 3), 24),
    (site(10, 3), 3),
];
pub(super) const REWARDS: [Location; 5] = [WALL, site(0, 4), site(2, 4), site(0, 6), site(2, 6)];

fn door(guard: Location) -> Location {
    site(guard.at.col, if guard.at.row == 7 { 6 } else { 4 })
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    for (guard, id) in GUARDS {
        let x = guard.at.col;
        let y = guard.at.row;
        let entrance = door(guard).at;
        ensure!(
            matches!(floor.get(guard.at), Some(Tile::Enemy(e)) if e.id == id)
                && floor.get(entrance) == Some(&Tile::Door(DoorColor::Yellow)),
            "missing exact guard {id} or its yellow door at {guard:?}"
        );
        // These are individual dead ends, not one room with eight entrances.
        let cap = y + (y - entrance.row);
        for (col, row) in [
            (x, cap),
            (x - 1, y),
            (x + 1, y),
            (x - 1, entrance.row),
            (x + 1, entrance.row),
        ] {
            let at = TilePos::new(col, row);
            ensure!(
                !at.in_bounds() || floor.get(at) == Some(&Tile::Wall),
                "open booth wall at {at:?}"
            );
        }
    }
    for pos in &REWARDS[1..] {
        ensure!(floor.get(pos.at).is_none(), "occupied key spawn at {pos:?}");
    }
    for x in 2..=10 {
        ensure!(
            floor.get(site(x, 5).at).is_none(),
            "blocked guard aisle at {x},5"
        );
    }
    Ok(())
}

pub(super) fn guard_behind_door(tower: &Tower, pos: Location) -> bool {
    pos.floor == 34
        && GUARDS.iter().any(|(g, _)| *g == pos)
        && tower.floor(34).get(door(pos).at).is_some()
}

pub(super) fn blocks_phasing(pos: Location) -> bool {
    pos.floor == 34 && (pos == WALL || GUARDS.iter().any(|&(g, _)| door(g) == pos))
}

pub(super) fn stage(tower: &mut Tower, empty: &impl Fn(Location) -> bool) -> Result<bool> {
    for (g, _) in GUARDS {
        ensure!(
            !empty(g) || empty(door(g)),
            "defeated guard behind unpaid F34 door at {g:?}"
        );
    }
    let cleared = GUARDS.iter().all(|(g, _)| empty(*g));
    if cleared {
        project(tower);
    }
    Ok(cleared)
}

pub(super) fn was_open_ground(pos: Location) -> bool {
    pos.floor == 34 && REWARDS[1..].contains(&pos)
}

fn project(tower: &mut Tower) {
    for pos in REWARDS {
        let key = if pos == WALL {
            ItemKind::RedKey
        } else {
            ItemKind::YellowKey
        };
        tower.set(pos, Tile::Item(key));
    }
}

pub(super) fn victory(tower: &mut Tower, pos: Location, id: u32) -> Option<[Location; 5]> {
    if !GUARDS.contains(&(pos, id))
        || tower.floor(34).get(WALL.at) != Some(&Tile::Blocker(Blocker::ConcealedRedKey))
        || GUARDS
            .iter()
            .any(|(g, _)| tower.floor(34).get(g.at).is_some())
    {
        return None;
    }
    project(tower);
    Some(REWARDS)
}
