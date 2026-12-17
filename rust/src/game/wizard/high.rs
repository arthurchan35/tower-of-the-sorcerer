//! The original eastern F47 High retains its identity across both entrances.
//! Its tile (not the sprite or a second position field) owns the encounter.
use super::{Floor, Location, PlayerStats, SOUTH_PASSAGE, Tile, TilePos, Tower};
use crate::game::DoorColor;
use anyhow::{Result, ensure};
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

fn anchored(floor: &Floor) -> Option<Tile> {
    match floor.get(ANCHOR.at) {
        Some(&tile @ Tile::Enemy(e)) if e.id == ID && floor.get(PIN.at).is_none() => Some(tile),
        _ => None,
    }
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    ensure!(
        floor.get(GATE.at) == Some(&Tile::Door(DoorColor::Yellow))
            && floor.get(APPROACH.at).is_none()
            && anchored(floor).is_some(),
        "invalid F47 east High, Yellow gate or retreat rail"
    );
    Ok(())
}

pub(crate) fn shift(tower: &mut Tower) -> bool {
    let Some(enemy) = anchored(tower.floor(SOUTH_PASSAGE)) else {
        return false;
    };
    tower.clear(ANCHOR);
    tower.set(PIN, enemy);
    true
}

/// The port preserves the named eastern target; the live board supplies its
/// position. A different High next to the hero is never an alternate target.
pub(crate) fn cardinal_bomb(hero: TilePos, east: TilePos, expanded: bool) -> bool {
    (expanded || hero == ANCHOR.at && east == PIN.at)
        && crate::game::tower::f47_passage::neighbors(hero).any(|q| q == east)
}
fn bomb_target(t: &Tower, stats: &PlayerStats, hero: Location) -> Option<Location> {
    use crate::game::tower::f47_passage as pass;
    if hero.floor != 47
        || !stats.has_bomb
        || t.bomb_use.is_some()
        || t.floor(47).get(hero.at).is_some()
    {
        return None;
    }
    let cache = crate::game::pickaxe_cache::BOMB;
    if t.floor(cache.floor).get(cache.at).is_some() {
        return None;
    }
    let at = pass::Bodies::read(t.floor(47)).0[2]?;
    let target = Location { at, ..ANCHOR };
    let extended = pass::extended(t);
    if !cardinal_bomb(hero.at, at, extended) || (extended && !pass::historically_open(t, hero)) {
        return None;
    }
    pass::admit(t, hero, stats, 0, Some(at), false).ok()?;
    Some(target)
}
pub(crate) fn detonate(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    hero: Location,
    rules: crate::game::TurnRules,
) -> Option<Location> {
    if rules.no_clip || rules.invulnerable {
        return None;
    }
    let target = bomb_target(tower, stats, hero)?;
    // The reference item recycles the enemy directly. No melee gold, death
    // callbacks, or step into a new square; a second B cannot do anything.
    tower.clear(target);
    tower.bomb_use = Some(BombUse::F47EastHigh);
    stats.has_bomb = false;
    Some(target)
}
#[cfg(test)]
pub(crate) fn use_bomb(t: &mut Tower, s: &mut PlayerStats, hero: Location) -> bool {
    detonate(t, s, hero, crate::game::TurnRules::STANDARD).is_some()
}
