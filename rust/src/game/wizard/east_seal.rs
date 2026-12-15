//! The first F45 right-opening seal is earned from its eastern Yellow,
//! reached through the older southeast pocket, never through the west seal or F44.
use super::{ANTECHAMBER, Floor, Location, SOUTHEAST_GATE, Tile, TilePos, Tower};
use crate::game::TurnRules;

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: ANTECHAMBER,
        at: TilePos { col, row },
    }
}
pub(in crate::game) const YELLOW: Location = site(8, 1);
pub(in crate::game) const SEAL: Location = site(6, 1);
pub(in crate::game) const PLATE: Location = site(7, 1);
pub(in crate::game) const GUARDS: [Location; 2] = [site(7, 0), site(7, 2)];
pub(in crate::game) const ID: u32 = 31;
const BERTH: Location = site(9, 1);

pub(in crate::game) fn inside(s: Location) -> bool {
    s.floor == ANTECHAMBER && matches!((s.at.col, s.at.row), (4..=8, 1) | (5 | 7, 0 | 2))
}

pub(in crate::game) fn live_pair(floor: &Floor, removed: Option<TilePos>) -> bool {
    GUARDS.iter().all(|g| {
        Some(g.at) != removed && matches!(floor.get(g.at), Some(Tile::Enemy(e)) if e.id == ID)
    })
}

/// Keep the mouth blocked in the flood. A saved pose or a previously removed
/// guard is not an independent route to the first payment.
pub(in crate::game) fn rooted(tower: &Tower) -> bool {
    tower.floor(ANTECHAMBER).get(SOUTHEAST_GATE.at).is_none()
        && tower
            .ordinary_berths_avoiding(YELLOW, Some(super::west_seal::SEAL))
            .any(|s| s == BERTH)
}

pub(in crate::game) fn may_touch(
    tower: &Tower,
    from: Location,
    target: Location,
    rules: TurnRules,
) -> bool {
    !rules.no_clip
        && !rules.invulnerable
        && rooted(tower)
        && if target == YELLOW {
            from == BERTH
        } else {
            from == PLATE && tower.floor(ANTECHAMBER).get(YELLOW.at).is_none()
        }
}
