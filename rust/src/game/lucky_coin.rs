//! Item22 descends one floor and is consumed. This slice supports its F1→F0
//! route; only the original physical F0 stair returns. The coin is a separate
//! ordinary pickup, not a side effect of arrival or combat with the F41 guards.
use super::{ItemKind, Location, Stair, Tile, TilePos, Tower, TurnRules, down_flyer::Phase};

const fn here(x: i32, y: i32) -> Location {
    Location {
        floor: 0,
        at: TilePos { col: x, row: y },
    }
}
pub(super) const ENTRY: Location = here(0, 9);
pub(super) const ITEM: Location = here(5, 5);
pub(super) const EXIT: Location = here(0, 10);
pub(super) const RETURN: Location = Location {
    floor: 1,
    at: TilePos { col: 5, row: 0 },
};

/// A return stair is not a proof of entry. Authenticate the late receipt
/// separately and require the actual F2 return to be connected to F1 ground.
pub(super) fn route(t: &Tower) -> bool {
    t.start == RETURN
        && t.early_landing(2, 1).is_some_and(|at| t.early_ground(at))
        && t.floor(0).get(ENTRY.at).is_none()
        && t.floor(0).get(EXIT.at) == Some(&Tile::Stairs(Stair::Up))
        && t.landing(EXIT) == Some(RETURN)
}

pub(super) fn descend(t: &mut Tower, hero: &mut Location, rules: TurnRules) -> bool {
    if rules.invulnerable
        || rules.no_clip
        || !t.has_down_flyer()
        || hero.floor != 1
        || !t.early_ground(*hero)
        || !route(t)
        || t.floor(0).get(ITEM.at) != Some(&Tile::Item(ItemKind::LuckyCoin))
    {
        return false;
    }
    t.down_flyer = Some(Phase::Spent);
    *hero = ENTRY;
    true
}

pub(super) fn may_collect(t: &Tower, from: Location, rules: TurnRules) -> bool {
    !rules.no_clip
        && !rules.invulnerable
        && t.down_flyer == Some(Phase::Spent)
        && t.rooted_ground(ENTRY, from)
}
