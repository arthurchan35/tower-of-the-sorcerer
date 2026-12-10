//! The eastern F47 High Wizard is the first Master4 with room to retreat.
//! Its tile (not the sprite or a second position field) owns the encounter.
use super::{Location, PlayerStats, SOUTH_PASSAGE, Tile, TilePos, Tower};
use serde::{Deserialize, Serialize};

const fn site(row: i32) -> Location {
    Location {
        floor: SOUTH_PASSAGE,
        at: TilePos { col: 7, row },
    }
}

pub(crate) const GATE: Location = site(7);
pub(crate) const APPROACH: Location = site(8);
pub(crate) const ANCHOR: Location = site(9);
pub(crate) const PIN: Location = site(10);
pub(crate) const ID: u32 = 27;

/// Melee and Bomb leave the same two empty squares, but only the latter
/// consumes the F37 item. No coordinate or reward is supplied by the save.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum BombUse {
    F47EastHigh,
}

pub(crate) fn shift(tower: &mut Tower) -> bool {
    let floor = tower.floor(SOUTH_PASSAGE);
    let Some(&enemy @ Tile::Enemy(e)) = floor.get(ANCHOR.at) else {
        return false;
    };
    if e.id != ID || floor.get(PIN.at).is_some() {
        return false;
    }
    tower.clear(ANCHOR);
    tower.set(PIN, enemy);
    true
}

pub(crate) fn use_bomb(tower: &mut Tower, stats: &mut PlayerStats, hero: Location) -> bool {
    if hero != ANCHOR || !stats.has_bomb || tower.bomb_use.is_some() {
        return false;
    }
    let cache = crate::game::pickaxe_cache::BOMB;
    let floor = tower.floor(SOUTH_PASSAGE);
    if tower.floor(cache.floor).get(cache.at).is_some()
        || floor.get(ANCHOR.at).is_some()
        || !matches!(floor.get(PIN.at), Some(Tile::Enemy(e)) if e.id == ID)
    {
        return false;
    }
    // The reference item recycles the enemy directly. No melee gold, death
    // callbacks, or step into a new square; a second B cannot do anything.
    tower.clear(PIN);
    tower.bomb_use = Some(BombUse::F47EastHigh);
    stats.has_bomb = false;
    true
}
