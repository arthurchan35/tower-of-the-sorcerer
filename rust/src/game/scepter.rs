//! Reusable F1 Pharaoh’s Scepter. A Page jump is never discovery: only a
//! real stair advances the small, consecutive set of visited early floors.
use super::{Direction, Location, Stair, Tile, TilePos, Tower, TurnRules};
use serde::{Deserialize, Serialize};

pub(super) const ITEM: Location = Location {
    floor: 1,
    at: TilePos { col: 1, row: 0 },
};
pub(super) const OLD_FOOTING: Location = Location {
    floor: 1,
    at: TilePos { col: 1, row: 1 },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Visits {
    ThroughF2,
    ThroughF3,
}

impl Visits {
    pub(super) fn highest(visits: Option<Self>) -> i32 {
        match visits {
            None => 1,
            Some(Self::ThroughF2) => 2,
            Some(Self::ThroughF3) => 3,
        }
    }
}

pub(super) fn may_collect(tower: &Tower, from: Location, rules: TurnRules) -> bool {
    !rules.invulnerable && !rules.no_clip && from.floor == ITEM.floor && tower.early_ground(from)
}

/// Called only after the resolver accepts a physical stair and its landing.
pub(super) fn record_stair(tower: &mut Tower, from: Location, to: Location, rules: TurnRules) {
    super::down_flyer::record_stair(tower, from, to, rules);
    let next = match (tower.stair_visits, from.floor, to.floor) {
        (None, 1, 2) => Visits::ThroughF2,
        (Some(Visits::ThroughF2), 2, 3) => Visits::ThroughF3,
        _ => return,
    };
    if !rules.invulnerable
        && !rules.no_clip
        && tower.early_ground(from)
        && tower.early_landing(from.floor, to.floor) == Some(to)
        && tower.floor(to.floor).get(to.at).is_none()
    {
        tower.stair_visits = Some(next);
    }
}

#[derive(Debug, Eq, PartialEq)]
pub(super) enum Refusal {
    Approach,
    OutsideRange,
    Undiscovered,
}

pub(super) fn travel(
    tower: &Tower,
    hero: Location,
    direction: Stair,
    rules: TurnRules,
) -> Result<Location, Refusal> {
    if !tower.has_scepter() || rules.no_clip || rules.invulnerable {
        return Err(Refusal::Approach);
    }
    if hero.floor == 41 {
        return super::down_flyer::page(tower, hero, direction).ok_or(if !tower.visited_f42 {
            Refusal::Undiscovered
        } else {
            Refusal::Approach
        });
    }
    if !tower.early_ground(hero)
        || ![
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ]
        .into_iter()
        .any(|d| {
            let stair = Location {
                at: hero.at.step(d),
                ..hero
            };
            matches!(tower.floor(hero.floor).get(stair.at), Some(Tile::Stairs(_)))
                && tower.landing(stair).is_some()
        })
    {
        return Err(Refusal::Approach);
    }
    let floor = match direction {
        Stair::Up => hero.floor + 1,
        Stair::Down => hero.floor - 1,
    };
    if !(1..=3).contains(&floor) {
        return Err(Refusal::OutsideRange);
    }
    if direction == Stair::Up && floor > Visits::highest(tower.stair_visits) {
        return Err(Refusal::Undiscovered);
    }
    tower
        .early_landing(hero.floor, floor)
        .filter(|to| tower.early_ground(*to))
        .ok_or(Refusal::Approach)
}
