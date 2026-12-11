//! The two doors, formation and rewards are one encounter, not nine fights.
//! Runtime and checkpoint staging share its deterministic board transitions.
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::story::{Confirmation, StoryBeat};
use super::{
    Blocker, CombatOutcome, ItemKind, Location, PlayerStats, Tile, TilePos, Tower, TurnRules,
    resolve_combat,
};

const fn site(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}

pub(super) const MOUTH: Location = site(20, 5, 1);
pub(super) const DOOR: Location = site(20, 5, 2);
pub(super) const TRIGGER: Location = site(20, 5, 3);
pub(super) const BOSS: Location = site(20, 5, 5);
pub(super) const UPPER: Location = site(20, 5, 8);
pub(super) const EXIT: Location = site(20, 5, 10);
pub(super) const RETURN: Location = site(21, 5, 10);
pub(super) const HINT: Location = site(21, 5, 5);
pub(super) const ENEMY_ID: u32 = 16;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Phase {
    #[default]
    Dormant,
    Unlocked,
    // Neither the approach animation nor its surrounding dialogue is a checkpoint.
    #[serde(skip)]
    Forming(Duration),
    #[serde(skip)]
    Intro,
    Active,
    #[serde(skip)]
    Victory(VictoryCue),
    Complete,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum VictoryCue {
    Disbelief,
    Warning,
}

impl Phase {
    pub(super) fn is_transient(self) -> bool {
        matches!(self, Self::Forming(_) | Self::Intro | Self::Victory(_))
    }

    pub(super) fn dormant(&self) -> bool {
        *self == Self::Dormant
    }
}

pub(super) fn is_bat(p: TilePos) -> bool {
    (4..=6).contains(&p.col) && (4..=6).contains(&p.row) && p != BOSS.at
}

pub(super) fn reward(p: TilePos) -> Option<ItemKind> {
    Some(match (p.col, p.row) {
        (4..=6, 3) => ItemKind::LARGE_POTION,
        (3, 4..=6) => ItemKind::RED_GEM,
        (7, 4..=6) => ItemKind::BLUE_GEM,
        (4..=6, 7) => ItemKind::YellowKey,
        _ => return None,
    })
}

/// The general checkpoint rules may not independently remove the boss or either lock.
pub(super) fn owns(s: Location) -> bool {
    s.floor == 20
        && (matches!(s, DOOR | TRIGGER | BOSS | UPPER) || is_bat(s.at) || reward(s.at).is_some())
}

pub(super) fn inside(s: Location) -> bool {
    s.floor == 20 && (3..=7).contains(&s.at.col) && (3..=7).contains(&s.at.row)
}

/// Encounter doors always require their real transaction. Once trapped, a hero
/// cannot use a wall to leave the active room and return with less health.
pub(super) fn blocks_phasing(phase: Phase, from: Location, to: Location) -> bool {
    matches!(to, DOOR | UPPER) || (phase == Phase::Active && inside(from) && !inside(to))
}

/// Both admission and checkpoint validation use normal combat, irrespective
/// of the developer toggles. Only the actual fight can use invulnerability.
pub(super) fn preview(tower: &Tower, stats: &PlayerStats) -> CombatOutcome {
    resolve_combat(stats, &tower.vampire_enemy, TurnRules::STANDARD)
}

pub(super) fn unlock(tower: &mut Tower) {
    tower.clear(DOOR);
    tower.vampire = Phase::Unlocked;
}

// EventLevel20Floor1 starts all eight flights together. Its squared-distance
// timing gives cardinals half the diagonals' duration; slow both for readability.
const CARDINAL: Duration = Duration::from_millis(300);
const DIAGONAL: Duration = Duration::from_millis(600);

pub(crate) fn bat_flight(tower: &Tower, site: Location) -> Option<(TilePos, f32)> {
    let Phase::Forming(elapsed) = tower.vampire else {
        return None;
    };
    if site.floor != BOSS.floor || !is_bat(site.at) {
        return None;
    }
    let duration = if site.at.col == BOSS.at.col || site.at.row == BOSS.at.row {
        CARDINAL
    } else {
        DIAGONAL
    };
    Some((
        BOSS.at,
        elapsed.min(duration).as_secs_f32() / duration.as_secs_f32(),
    ))
}

pub(super) fn tick(tower: &mut Tower, dt: Duration) -> Option<Vec<Location>> {
    let Phase::Forming(ref mut elapsed) = tower.vampire else {
        return None;
    };
    *elapsed = elapsed.saturating_add(dt);
    (*elapsed >= DIAGONAL).then(|| summon(tower))
}

fn summon(tower: &mut Tower) -> Vec<Location> {
    tower.clear(TRIGGER);
    tower.set(DOOR, Tile::Blocker(Blocker::MagicDoor));
    let mut changed = vec![TRIGGER, DOOR, BOSS];
    for x in 4..=6 {
        for y in 4..=6 {
            let s = site(20, x, y);
            if is_bat(s.at) {
                tower.clear(s);
                changed.push(s);
            }
        }
    }
    tower.set(BOSS, Tile::Enemy(tower.vampire_enemy));
    tower.vampire = Phase::Intro;
    changed
}

pub(super) fn victory(tower: &mut Tower, s: Location, id: u32) -> Option<StoryBeat> {
    if s != BOSS || id != ENEMY_ID || tower.vampire != Phase::Active {
        return None;
    }
    tower.vampire = Phase::Victory(VictoryCue::Disbelief);
    Some(StoryBeat::VampireVictory(VictoryCue::Disbelief))
}

fn release(tower: &mut Tower) -> Vec<Location> {
    let mut changed = vec![DOOR, UPPER];
    tower.clear(DOOR);
    tower.clear(UPPER);
    for x in 3..=7 {
        for y in 3..=7 {
            let s = site(20, x, y);
            if let Some(item) = reward(s.at) {
                tower.set(s, Tile::Item(item));
                changed.push(s);
            }
        }
    }
    tower.vampire = Phase::Complete;
    changed
}

/// The two door sprites may open during either line; collision and prizes still
/// belong to the terminal confirmation, never to the animation clock.
pub(crate) fn opening_gates(tower: &Tower, floor: i32) -> Option<[TilePos; 2]> {
    (floor == BOSS.floor && matches!(tower.vampire, Phase::Victory(_)))
        .then_some([DOOR.at, UPPER.at])
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, beat: StoryBeat) -> Option<Confirmation> {
    let (changes, next) = match (tower.vampire, hero, beat) {
        (Phase::Intro, TRIGGER, StoryBeat::VampireIntro) => {
            tower.vampire = Phase::Active;
            (vec![], None)
        }
        (Phase::Victory(current), BOSS, StoryBeat::VampireVictory(cue)) if cue == current => {
            match cue {
                VictoryCue::Disbelief => {
                    tower.vampire = Phase::Victory(VictoryCue::Warning);
                    (vec![], Some(StoryBeat::VampireVictory(VictoryCue::Warning)))
                }
                VictoryCue::Warning => (release(tower), None),
            }
        }
        _ => return None,
    };
    Some(Confirmation {
        changes,
        next,
        status: beat.aftermath().into(),
    })
}

/// Replay only chapter edits on a fresh board, then the checkpoint reader
/// verifies its supplied cells against this projection (including unpaid rewards).
pub(super) fn project(tower: &mut Tower, phase: Phase) {
    if phase == Phase::Dormant {
        return;
    }
    unlock(tower);
    if phase == Phase::Unlocked {
        return;
    }
    summon(tower);
    tower.vampire = Phase::Active;
    if phase == Phase::Complete {
        tower.clear(BOSS);
        release(tower);
    }
}
