//! One supported use of the F15 Pickaxe: the northwest treasury on F37.
//! The original tool clears adjacent ordinary walls; at this approach there
//! is exactly one. The cleared wall is the record of spending the tool.
use super::{Direction, Floor, ItemKind, Location, PlayerStats, Tile, TilePos, Tower, octopus};
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 37,
        at: TilePos { col, row },
    }
}

pub(super) const APPROACH: Location = site(0, 6);
pub(super) const BREACH: Location = site(1, 6);
pub(super) const BOMB: Location = site(4, 6);

pub(super) fn prize(at: TilePos) -> Option<(u32, ItemKind)> {
    Some(match (at.col, at.row) {
        (2 | 3, 6) | (4, 7) => (1, ItemKind::YellowKey),
        (2 | 3, 7) | (3 | 4, 8) => (5, ItemKind::Potion(200)),
        _ if at == BOMB.at => (16, ItemKind::Bomb),
        _ => return None,
    })
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    ensure!(
        floor.get(APPROACH.at).is_none(),
        "occupied Pickaxe approach"
    );
    for (at, tile) in floor.iter() {
        if let Some((_, item)) = prize(at) {
            ensure!(
                *tile == Tile::Item(item),
                "wrong Pickaxe cache item at {at:?}"
            );
            for dir in [
                Direction::Up,
                Direction::Down,
                Direction::Left,
                Direction::Right,
            ] {
                let neighbor = at.step(dir);
                ensure!(
                    prize(neighbor).is_some() || floor.get(neighbor) == Some(&Tile::Wall),
                    "missing Pickaxe cache boundary at {neighbor:?}"
                );
            }
        }
    }
    Ok(())
}

pub(super) fn use_pickaxe(tower: &mut Tower, stats: &mut PlayerStats, hero: Location) -> bool {
    if hero != APPROACH
        || !stats.has_pickaxe
        || tower
            .floor(octopus::CENTER.floor)
            .get(octopus::CENTER.at)
            .is_some()
        || tower.floor(BREACH.floor).get(BREACH.at) != Some(&Tile::Wall)
    {
        return false;
    }
    tower.clear(BREACH);
    stats.has_pickaxe = false;
    true
}

/// Even developer phasing must not grant any pickup behind the unbroken wall.
pub(super) fn sealed_prize(tower: &Tower, target: Location) -> bool {
    target.floor == BREACH.floor
        && prize(target.at).is_some()
        && tower.floor(BREACH.floor).get(BREACH.at).is_some()
}
