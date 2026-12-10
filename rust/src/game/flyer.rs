//! F45's one-use Up Flyer enters the otherwise skipped floor. It does not
//! create a stair or teleport back to the pickup. Only its receipt is saved;
//! both guards, the seal, the shield and four potions live on the ordinary board.
use super::{Location, PlayerStats, Tile, TilePos, Tower, TurnRules, combat};
use serde::{Deserialize, Serialize};

pub(super) const FLOOR: i32 = 44;
const fn site(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}
pub(super) const YELLOW: Location = site(45, 3, 4);
pub(super) const RED: Location = site(45, 1, 3);
pub(super) const ITEM: Location = site(45, 1, 1);
pub(super) const RETURN: Location = site(43, 0, 1);
pub(super) const ENTRY: Location = site(FLOOR, 1, 10);
pub(super) const SEAL: Location = site(FLOOR, 5, 3);
pub(super) const SHIELD: Location = site(FLOOR, 5, 5);
pub(super) const GUARDS: [Location; 2] = [site(FLOOR, 4, 2), site(FLOOR, 6, 2)];
pub(super) const ELITE: u32 = 32;

/// Newly released footprint. The two directional gates east of the Flyer stay solid.
pub(super) fn west_room(at: TilePos) -> bool {
    matches!((at.col, at.row), (0..=3, 4) | (1, 3) | (0..=2, 0..=2))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Flyer {
    Held,
    Spent,
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Refusal {
    Ground,
    Unsafe(Option<i64>),
    Purse,
}

pub(super) fn cast(
    tower: &mut Tower,
    hero: &mut Location,
    stats: &PlayerStats,
    rules: TurnRules,
) -> Result<(), Refusal> {
    if !tower.has_flyer()
        || rules.no_clip
        || rules.invulnerable
        || !tower.flyer_ground(*hero)
        || [ITEM, YELLOW, RED]
            .iter()
            .any(|s| tower.floor(s.floor).get(s.at).is_some())
    {
        return Err(Refusal::Ground);
    }
    let [Some(Tile::Enemy(a)), Some(Tile::Enemy(b))] =
        GUARDS.map(|s| tower.floor(s.floor).get(s.at))
    else {
        return Err(Refusal::Ground);
    };
    if a.id != ELITE || b.id != ELITE {
        return Err(Refusal::Ground);
    }
    combat::survive_formation(stats, [a, b]).map_err(Refusal::Unsafe)?;
    if stats.gold > super::stats::MAX_SAVED_STAT - a.stats.gold - b.stats.gold {
        return Err(Refusal::Purse);
    }
    tower.flyer = Some(Flyer::Spent);
    *hero = ENTRY;
    Ok(())
}
