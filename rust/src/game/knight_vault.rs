//! On F33 one contact closes two doors around the same four guards. The board is
//! the journal: a live trigger is dormant; a consumed trigger with survivors is
//! active; with no survivors it is complete. No duplicate saved phase or counters.
use anyhow::{Result, ensure};

use super::{
    ActionResult, Blocker, CombatOutcome, Floor, ItemKind, Location, PlayerStats, Tile, TilePos,
    Tower, TurnRules, Weapon, resolve_combat,
};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: 33,
        at: TilePos { col: x, row: y },
    }
}
pub(super) const TRIGGER: Location = site(9, 6);
pub(super) const MOUTH: Location = site(9, 8);
pub(super) const SEALS: [Location; 2] = [site(9, 7), site(9, 3)];
pub(super) const SWORD: Location = site(9, 1);
pub(super) const GUARDS: [(Location, u32); 4] = [
    (site(8, 6), 18),
    (site(10, 6), 18),
    (site(8, 4), 19),
    (site(10, 4), 19),
];

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    for (site, id) in GUARDS {
        ensure!(
            matches!(floor.get(site.at), Some(Tile::Enemy(e)) if e.id == id),
            "missing vault guard {id} at {site:?}"
        );
    }
    ensure!(
        matches!(
            floor.get(SWORD.at),
            Some(Tile::Item(ItemKind::Weapon {
                kind: Weapon::KnightSword,
                ..
            }))
        ),
        "missing Knight Sword"
    );
    // Each seal must close an empty cell and the hero must be able to walk up
    // to every surviving guard without taking damage from any other enemy.
    for at in [
        [9, 7],
        [9, 3],
        [9, 8],
        [8, 5],
        [9, 5],
        [10, 5],
        [9, 4],
        [9, 2],
    ] {
        ensure!(
            floor.get(at.into()).is_none(),
            "occupied vault corridor at {at:?}"
        );
    }
    for (x, y) in
        (0..=7)
            .filter(|&y| y != 1)
            .map(|y| (7, y))
            .chain([(8, 7), (10, 7), (8, 3), (10, 3)])
    {
        ensure!(
            floor.get([x, y].into()) == Some(&Tile::Wall),
            "missing vault wall at {x},{y}"
        );
    }
    Ok(())
}

pub(super) fn inside(site: Location) -> bool {
    site.floor == 33 && site.at.col >= 8 && (4..=6).contains(&site.at.row)
}

pub(super) fn active(tower: &Tower) -> bool {
    tower.floor(33).get(SEALS[0].at) == Some(&Tile::Blocker(Blocker::MagicDoor))
}

pub(super) fn blocks_phasing(tower: &Tower, to: Location) -> bool {
    // Ordinary scenery outside the vault still supports F7. Preserve the only
    // implemented way into the treasury until the real four-guard fight ends.
    to.floor == 33
        && (tower.floor(33).get(TRIGGER.at).is_some() || active(tower))
        && ((to.at.col == 7 && to.at.row <= 7) || (to.at.col >= 8 && matches!(to.at.row, 3 | 7)))
}

/// None means impenetrable armor; Some is additional HP, not an HP threshold.
/// Account for *all* surviving counters, even when each fight alone is safe.
pub(super) fn survival(tower: &Tower, stats: &PlayerStats) -> Result<(), Option<i64>> {
    let mut total = 0_i64;
    for (site, id) in GUARDS {
        match tower.floor(33).get(site.at) {
            None => continue,
            Some(Tile::Enemy(e)) if e.id == id => {
                total += match resolve_combat(stats, e, TurnRules::STANDARD) {
                    CombatOutcome::PlayerWins { hp_lost, .. } => i64::from(hp_lost),
                    CombatOutcome::PlayerDies { hp_needed } => {
                        i64::from(stats.health) + i64::from(hp_needed) - 1
                    }
                    CombatOutcome::Impossible => return Err(None),
                };
            }
            _ => return Err(None),
        }
    }
    let shortfall = total + 1 - i64::from(stats.health);
    if shortfall > 0 {
        Err(Some(shortfall))
    } else {
        Ok(())
    }
}

pub(super) fn enter(tower: &mut Tower, stats: &PlayerStats, hero: &mut Location) -> ActionResult {
    if let Err(hp_needed) = survival(tower, stats) {
        return ActionResult::VaultRefused { hp_needed };
    }
    *hero = TRIGGER;
    let has_guards = GUARDS
        .iter()
        .any(|(site, _)| tower.floor(33).get(site.at).is_some());
    project(tower, has_guards);
    ActionResult::VaultEntered {
        sealed: has_guards,
        changes: [TRIGGER, SEALS[0], SEALS[1]],
    }
}

pub(super) fn project(tower: &mut Tower, has_guards: bool) {
    tower.clear(TRIGGER);
    for seal in SEALS {
        if has_guards {
            tower.set(seal, Tile::Blocker(Blocker::MagicDoor));
        } else {
            tower.clear(seal);
        }
    }
}

/// Called after a real combat victory removed its target. Off-roster enemies
/// (including others of the same kind) cannot release either door.
pub(super) fn victory(tower: &mut Tower, site: Location, id: u32) -> Option<[Location; 2]> {
    if !GUARDS.contains(&(site, id))
        || !active(tower)
        || GUARDS
            .iter()
            .any(|(guard, _)| tower.floor(33).get(guard.at).is_some())
    {
        return None;
    }
    project(tower, false);
    Some(SEALS)
}
