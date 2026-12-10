//! The guard pair owns no separate phase: its occupied cells are the source
//! of truth, including after a checkpoint restore.
use super::{Floor, Location, PlayerStats, Shield, Tile, TilePos, Tower};
use anyhow::{Result, ensure};

pub(super) const FLOOR: i32 = 41;
pub(super) const ENTRY: Location = Location {
    floor: FLOOR,
    at: TilePos { col: 5, row: 9 },
};
const MIDPOINT: TilePos = TilePos { col: 5, row: 7 };
const ID: u32 = 31;

fn has_guard(floor: &Floor, col: i32) -> bool {
    matches!(floor.get(TilePos::new(col, MIDPOINT.row)), Some(Tile::Enemy(e)) if e.id == ID)
}

/// Called at the turn boundary only after a successful arrival, never on a
/// render tick or load. This particular tile has no other authored effect.
pub(super) fn on_arrival(tower: &Tower, at: Location, stats: &mut PlayerStats) -> Option<i32> {
    if at.floor != FLOOR || at.at != MIDPOINT || stats.shield == Some(Shield::SacredShield) {
        return None;
    }
    let floor = tower.floor(FLOOR);
    if !has_guard(floor, 4) || !has_guard(floor, 6) {
        return None;
    }
    let before = stats.health;
    stats.health /= 2; // The reference rounds *remaining* HP down, even at 1 HP.
    Some(before - stats.health)
}

/// Sealed side wings cannot be entered by phasing around their blue doors
/// or through the back of a defeated guard's alcove.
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
            has_guard(floor, col),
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
