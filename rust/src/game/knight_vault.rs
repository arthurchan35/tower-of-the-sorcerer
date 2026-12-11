//! On F33 one contact closes two doors around the same four guards. The board is
//! the journal: a live trigger is dormant; a consumed trigger with survivors is
//! active; with no survivors it is complete. No duplicate saved phase or counters.
use anyhow::{Result, ensure};

use super::{
    ActionResult, Blocker, DoorColor, Floor, ItemKind, LetterWall, Location, PlayerStats, Tile,
    TilePos, Tower, TurnRules, Weapon,
};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: 33,
        at: TilePos { col: x, row: y },
    }
}
pub(super) const TRIGGER: Location = site(9, 6);
pub(super) const SIDE: Location = site(8, 1);
pub(super) const REAR: Location = site(7, 1);
pub(super) const WEST: Location = site(6, 1);
pub(super) const ENTRY: Location = site(9, 10);
pub(super) const EXIT: Location = site(7, 9);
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
    ensure!(
        floor.get(SIDE.at) == Some(&Tile::KnightVaultTrigger)
            && floor.get(REAR.at).is_none()
            && matches!(floor.get(WEST.at), Some(Tile::Enemy(e)) if e.id == 20)
            && floor.get(EXIT.at) == Some(&Tile::Door(DoorColor::Yellow)),
        "incorrect F33 side trigger, rear wall site or north exit"
    );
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
    // F7 cannot cross the spawned rear, nor slip past the paired chamber walls.
    to.floor == 33
        && ((to == REAR && side_used(tower))
            || (tower.floor(33).get(TRIGGER.at).is_some() || active(tower))
                && ((to.at.col == 7 && to.at.row <= 7)
                    || (to.at.col >= 8 && matches!(to.at.row, 3 | 7))))
}

/// Account for all surviving guards before sealing both exits; room for
/// the last Coin payout matters even when each fight alone would fit.
pub(super) fn survival(tower: &Tower, stats: &PlayerStats) -> Result<(), ActionResult> {
    forecast(tower, stats, None, false)
}

fn forecast(
    tower: &Tower,
    stats: &PlayerStats,
    just_defeated: Option<Location>,
    strict_reward_limit: bool,
) -> Result<(), ActionResult> {
    let mut guards = Vec::new();
    for (site, id) in GUARDS {
        if just_defeated == Some(site) {
            continue;
        }
        match tower.floor(33).get(site.at) {
            None => (),
            Some(Tile::Enemy(e)) if e.id == id => guards.push(e),
            _ => return Err(ActionResult::VaultRefused { hp_needed: None }),
        }
    }
    super::combat::survive_formation(stats, guards.iter().copied())
        .map_err(|hp_needed| ActionResult::VaultRefused { hp_needed })?;
    // The new side route promises all remaining payouts fit, with or without a Coin.
    if (strict_reward_limit || stats.has_lucky_coin) && !super::combat::rewards_fit(stats, guards) {
        return Err(ActionResult::CombatRewardLimit);
    }
    Ok(())
}

pub(super) fn side_used(tower: &Tower) -> bool {
    tower.floor(33).get(SIDE.at).is_none()
}

pub(super) fn side_escape(
    tower: &Tower,
    stats: &PlayerStats,
    just_defeated: Option<Location>,
) -> Result<(), ActionResult> {
    if tower.floor(33).get(EXIT.at).is_some() && stats.yellow_keys == 0 {
        return Err(ActionResult::VaultExitKey);
    }
    let mut best = *stats;
    if !active(tower)
        && let Some(&Tile::Item(ItemKind::Weapon { kind, attack_bonus })) =
            tower.floor(33).get(SWORD.at)
        && best.weapon != Some(kind)
        && best.attack <= super::stats::MAX_SAVED_STAT - attack_bonus
    {
        best.attack += attack_bonus;
    }
    forecast(tower, &best, just_defeated, true)
}

pub(super) fn project_side(tower: &mut Tower, wall: LetterWall) {
    tower.clear(SIDE);
    tower.set(REAR, Tile::LetterWall(wall));
}

pub(super) fn enter_side(
    tower: &mut Tower,
    stats: &PlayerStats,
    hero: &mut Location,
    rules: TurnRules,
) -> ActionResult {
    if rules.no_clip || rules.invulnerable || !tower.rooted_ground(ENTRY, *hero) {
        return ActionResult::Bumped;
    }
    if *hero != REAR && (tower.floor(33).get(TRIGGER.at).is_some() || active(tower)) {
        return ActionResult::Bumped;
    }
    if let Err(reason) = side_escape(tower, stats, None) {
        return reason;
    }
    project_side(tower, LetterWall::Hidden);
    *hero = SIDE;
    ActionResult::VaultSideEntered
}

pub(super) fn enter(tower: &mut Tower, stats: &PlayerStats, hero: &mut Location) -> ActionResult {
    if let Err(refusal) = survival(tower, stats) {
        return refusal;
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
