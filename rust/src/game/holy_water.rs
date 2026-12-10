//! The F16 Old Man gives Item 17. Its healing is calculated at use, not at receipt.
use super::{Location, PlayerStats, TilePos, Tower, stats::MAX_SAVED_STAT};

pub(super) const SITE: Location = Location {
    floor: 16,
    at: TilePos { col: 10, row: 0 },
};
pub(super) const BERTH: Location = Location {
    floor: 16,
    at: TilePos { col: 9, row: 0 },
};

pub(super) fn at_berth(tower: &Tower, hero: Location) -> bool {
    hero == BERTH && tower.floor(BERTH.floor).get(BERTH.at).is_none()
}

/// Apply the entire blessing or leave both the bottle and HP untouched.
pub(super) fn drink(stats: &mut PlayerStats) -> Option<i32> {
    if !stats.has_holy_water {
        return None;
    }
    let heal = stats.attack.checked_add(stats.defense)?;
    let hp = stats.health.checked_add(heal)?;
    if hp > MAX_SAVED_STAT {
        return None;
    }
    stats.health = hp;
    stats.has_holy_water = false;
    Some(heal)
}
