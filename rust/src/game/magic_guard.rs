//! A guard ward is derived from its two occupied tiles, never a timer or saved phase.
use super::{Floor, Location, PlayerStats, Shield, Tile, TilePos, Tower};
use anyhow::{Result, ensure};

pub(super) const FLOOR: i32 = 41;
pub(super) const WEST_SUPPLY_GATE: Location = Location {
    floor: FLOOR,
    at: TilePos { col: 3, row: 3 },
};
pub(super) const ENTRY: Location = Location {
    floor: FLOOR,
    at: TilePos { col: 5, row: 9 },
};
// The far southwest dead end is entered only from (0,4), independently of
// the inner supply room and both High Wizard events.
const fn outer(row: i32) -> Location {
    Location {
        floor: FLOOR,
        at: TilePos { col: 0, row },
    }
}
pub(super) const OUTER_MOUTH: Location = outer(4);
pub(super) const OUTER_POTION: Location = outer(0);
pub(super) const OUTER_CACHE: [Location; 4] = [outer(3), outer(2), outer(1), OUTER_POTION];

pub(super) fn outer_cache(site: Location) -> bool {
    OUTER_CACHE.contains(&site)
}

pub(super) const MIDPOINT: TilePos = TilePos { col: 5, row: 7 };
const ID: u32 = 31;

fn has_guard(floor: &Floor, at: TilePos) -> bool {
    matches!(floor.get(at), Some(Tile::Enemy(e)) if e.id == ID)
}

/// On F48 the donor's first matching brother in spawn order matters: the
/// walkable ward belongs to (6,6) and (6,8), not the parallel pair at x=8.
/// Pin that authored relationship rather than persisting pooled object flags.
pub(super) fn central_pair(floor: &Floor, removed: Option<TilePos>) -> bool {
    [TilePos::new(6, 6), TilePos::new(6, 8)]
        .into_iter()
        .all(|at| removed != Some(at) && has_guard(floor, at))
}

pub(super) const CENTRAL_MIDPOINT: TilePos = TilePos { col: 6, row: 7 };

pub(super) fn validate_central_ward(floor: &Floor) -> Result<()> {
    ensure!(
        floor.get(CENTRAL_MIDPOINT).is_none() && central_pair(floor, None),
        "invalid F48 central Magic Guard ward"
    );
    Ok(())
}

pub(super) fn f41_pair(floor: &Floor) -> bool {
    [4, 6]
        .into_iter()
        .all(|x| has_guard(floor, TilePos::new(x, MIDPOINT.row)))
}

/// Called at the turn boundary only after a successful arrival, never on a
/// render tick or load. The F41 Flyer can share its arrival with the paired strike.
pub(super) fn on_arrival(tower: &Tower, at: Location, stats: &mut PlayerStats) -> Option<i32> {
    if stats.shield == Some(Shield::SacredShield) {
        return None;
    }
    let live = match at.floor {
        _ if at == super::wizard::east_seal::PLATE => {
            super::wizard::east_seal::live_pair(tower.floor(at.floor), None)
        }
        FLOOR if at.at == MIDPOINT => f41_pair(tower.floor(FLOOR)),
        super::east_wing::FLOOR if at.at == super::east_wing::MIDPOINT => {
            super::east_wing::live_pair(tower.floor(at.floor), None)
        }
        super::wizard::EAST_ENTRY if at.at == CENTRAL_MIDPOINT => {
            central_pair(tower.floor(at.floor), None)
        }
        _ => false,
    };
    if !live {
        return None;
    }
    let before = stats.health;
    stats.health /= 2; // The reference rounds *remaining* HP down, even at 1 HP.
    Some(before - stats.health)
}

/// West-side payments, east-side seals and the backs of the guard alcoves
/// cannot be bypassed with no-clip.
pub(super) fn blocks_phasing(at: Location) -> bool {
    at.floor == FLOOR && at.at.col != MIDPOINT.col
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    for y in [1, 5, 6, 7, 8, 9] {
        ensure!(
            floor.get(TilePos::new(5, y)).is_none(),
            "obstructed F41 center aisle at row {y}"
        );
    }
    for col in [4, 6] {
        ensure!(
            has_guard(floor, TilePos::new(col, MIDPOINT.row)),
            "missing F41 Magic Guard at column {col}"
        );
        // The side wings have no entrance behind either guard.
        for y in [0, 1, 2, 3, 4, 6, 8, 9, 10] {
            ensure!(
                floor.get(TilePos::new(col, y)) == Some(&Tile::Wall),
                "open F41 side wing at ({col},{y})"
            );
        }
    }
    for col in [3, 7] {
        ensure!(
            floor.get(TilePos::new(col, 7)) == Some(&Tile::Wall),
            "open F41 guard alcove"
        );
    }
    Ok(())
}
