//! The F24 transfer is one-way. Prove the ordinary fight before admitting the
//! hero, then project the two actors from a small stable encounter phase.
use std::time::Duration;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    ActionResult, Blocker, CombatOutcome, EnemyTile, Floor, Location, PlayerStats, Tile, TilePos,
    Tower, TurnRules, portal_corridor,
    puppet::Plot18,
    resolve_combat,
    stats::MAX_SAVED_STAT,
    story::{Confirmation, StoryBeat},
};
use crate::data::ResourceKind;

const fn site(floor: i32, x: i32, y: i32) -> Location {
    Location {
        floor,
        at: TilePos { col: x, row: y },
    }
}
pub(super) const PORTAL: Location = site(24, 5, 10);
pub(super) const MOUTH: Location = site(24, 5, 9);
pub(super) const FLOOR: i32 = 50;
pub(super) const ENTRY: Location = site(FLOOR, 5, 5);
pub(super) const ACTOR: Location = site(FLOOR, 5, 6);
pub(super) const ID: u32 = 34;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Phase {
    AwaitingThief,
    BossReady,
    Complete,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct Cue(u8);
const THIEF: Cue = Cue(0);
const MORPH: Cue = Cue(1);
pub(super) const REACTION: Cue = Cue(2);
const LAST: Cue = Cue(16);
pub(super) const CREDITS: Cue = Cue(17);
impl Cue {
    pub fn line(self) -> &'static str {
        LINES[self.0 as usize]
    }
}

pub(super) const THIEF_TILE: Tile = Tile::Story(StoryBeat::Finale(THIEF));

fn radius(at: TilePos) -> u32 {
    at.col.abs_diff(5).max(at.row.abs_diff(5))
}

/// Exactly two actors, sixteen ring stones, and ninety-six starscape cells.
/// The seven other cells inside the ring have no placement in the source.
pub(super) fn placement(at: TilePos) -> Option<(ResourceKind, u32)> {
    match radius(at) {
        0 => Some((ResourceKind::Actor, 1)),
        1 if at == ACTOR.at => Some((ResourceKind::Actor, 46)),
        1 => None,
        2 => Some((ResourceKind::Environment, 6)),
        _ => Some((ResourceKind::Environment, 38)),
    }
}
pub(super) fn validate_layout(board: &Floor, marker: Option<TilePos>) -> Result<()> {
    ensure!(marker == Some(ENTRY.at), "missing F50 hero landing");
    for x in 0..super::GRID_SIZE {
        for y in 0..super::GRID_SIZE {
            let at = TilePos::new(x, y);
            let want = match placement(at) {
                Some((ResourceKind::Actor, 46)) => Some(THIEF_TILE),
                Some((ResourceKind::Environment, 6)) => Some(Tile::Wall),
                Some((ResourceKind::Environment, 38)) => Some(Tile::Blocker(Blocker::Starscape)),
                _ => None,
            };
            ensure!(
                board.get(at) == want.as_ref(),
                "invalid F50 chamber at {at:?}"
            );
        }
    }
    Ok(())
}

// Only Phase is saved. The second thief confirmation commits the boss tile
// immediately; this one local scene owns both the fade and the speech delay.
const HIDE: Duration = Duration::from_millis(500);
const REACT: Duration = Duration::from_secs(1);

#[derive(Clone, Copy)]
enum Scene {
    Dialogue(Cue),
    Reveal(Duration),
}

pub(super) struct Encounter {
    pub phase: Option<Phase>,
    scene: Option<Scene>,
    pub boss: EnemyTile,
}
impl Encounter {
    pub fn new(stats: crate::data::EnemyStats) -> Self {
        Self {
            phase: None,
            scene: None,
            boss: EnemyTile { id: ID, stats },
        }
    }
    pub fn complete(&self) -> bool {
        self.phase == Some(Phase::Complete)
    }
    pub fn active(&self) -> bool {
        self.scene.is_some()
    }
    pub fn modal(&self) -> Option<Cue> {
        match self.scene? {
            Scene::Dialogue(cue) => Some(cue),
            Scene::Reveal(_) => None,
        }
    }
    pub fn revealing(&self) -> bool {
        matches!(self.scene, Some(Scene::Reveal(_)))
    }
    pub fn tick(&mut self, delta: Duration) -> Option<Cue> {
        let Some(Scene::Reveal(elapsed)) = &mut self.scene else {
            return None;
        };
        *elapsed = elapsed.saturating_add(delta);
        if *elapsed < REACT {
            return None;
        }
        self.scene = Some(Scene::Dialogue(REACTION));
        Some(REACTION)
    }
    fn refusal(&self, stats: &PlayerStats) -> Option<ActionResult> {
        match resolve_combat(stats, &self.boss, TurnRules::STANDARD) {
            CombatOutcome::PlayerDies { hp_needed } => Some(ActionResult::FinaleRefused {
                hp_needed: Some(hp_needed),
            }),
            CombatOutcome::Impossible => Some(ActionResult::FinaleRefused { hp_needed: None }),
            CombatOutcome::PlayerWins { gold_gained, .. }
                if stats.gold > MAX_SAVED_STAT - gold_gained =>
            {
                Some(ActionResult::FinaleRewardLimit)
            }
            _ => None,
        }
    }
}

/// Stationary outgoing Actor46 above the already-committed Devil. Its donor
/// hide clip has zero-slope endpoints; no sprite survives the half-second.
pub(crate) fn thief_overlay(t: &Tower, floor: i32) -> Option<(TilePos, f32)> {
    let Scene::Reveal(elapsed) = t.finale.scene? else {
        return None;
    };
    if floor != ACTOR.floor || elapsed >= HIDE {
        return None;
    }
    let u = elapsed.as_secs_f32() / HIDE.as_secs_f32();
    Some((ACTOR.at, 1.0 - u * u * (3.0 - 2.0 * u)))
}

pub(super) fn enter(t: &mut Tower, stats: &PlayerStats, hero: &mut Location) -> ActionResult {
    if *hero != MOUTH
        || t.plot18 != Some(Plot18::CorridorReady)
        || t.finale.phase.is_some()
        || t.floor(24).get(portal_corridor::DOOR.at).is_some()
        || t.floor(24).get(MOUTH.at).is_some()
    {
        return ActionResult::BlockedBy {
            blocker: Blocker::DormantPortal,
        };
    }
    if let Some(refusal) = t.finale.refusal(stats) {
        return refusal;
    }
    t.finale.phase = Some(Phase::AwaitingThief);
    *hero = ENTRY;
    ActionResult::ChangedFloor { to: *hero }
}
fn beside(hero: Location) -> bool {
    hero.floor == FLOOR
        && radius(hero.at) <= 1
        && (hero.at.col - ACTOR.at.col).abs() + (hero.at.row - ACTOR.at.row).abs() == 1
}
pub(super) fn speak(t: &mut Tower, hero: Location) -> ActionResult {
    if !beside(hero) || t.finale.phase != Some(Phase::AwaitingThief) {
        return ActionResult::Bumped;
    }
    t.finale.scene = Some(Scene::Dialogue(THIEF));
    ActionResult::Dialogue(StoryBeat::Finale(THIEF))
}
pub(super) fn may_fight(t: &Tower, hero: Location) -> bool {
    beside(hero) && t.finale.phase == Some(Phase::BossReady) && !t.finale.active()
}
pub(super) fn victory(t: &mut Tower) -> StoryBeat {
    t.clear(ACTOR);
    t.finale.phase = Some(Phase::Complete);
    t.finale.scene = Some(Scene::Dialogue(CREDITS));
    StoryBeat::Finale(CREDITS)
}
pub(super) fn confirm(t: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if t.finale.modal() != Some(cue)
        || (cue == CREDITS && hero != ACTOR)
        || (cue != CREDITS && !beside(hero))
    {
        return None;
    }
    if cue == MORPH {
        t.finale.phase = Some(Phase::BossReady);
        t.set(ACTOR, Tile::Enemy(t.finale.boss));
        t.finale.scene = Some(Scene::Reveal(Duration::ZERO));
        return Some(Confirmation {
            // Replace the visible tile on the first applied reveal frame,
            // not while the previous thief dialogue is still on screen.
            changes: vec![],
            next: None,
            status: "Press Enter to continue.".into(),
        });
    }
    let next = if cue == LAST || cue == CREDITS {
        None
    } else {
        Some(Cue(cue.0 + 1))
    };
    t.finale.scene = next.map(Scene::Dialogue);
    Some(Confirmation {
        changes: vec![],
        next: next.map(StoryBeat::Finale),
        status: if cue == LAST {
            "Face the true Demon King."
        } else if cue == CREDITS {
            "The tower is free."
        } else {
            "Press Enter to continue."
        }
        .into(),
    })
}

/// The outside flood never shortcuts through F50. A true transfer starts in
/// the middle of this sealed 3×3 room; every open inner square is connected to
/// that marker. Complete is the *post*-fight pose/wallet, not a new admission.
pub(super) fn restore(
    t: &mut Tower,
    phase: Phase,
    hero: Location,
    stats: &PlayerStats,
) -> Result<()> {
    ensure!(
        t.plot18 == Some(Plot18::CorridorReady) && hero.floor == FLOOR && radius(hero.at) <= 1,
        "invalid F50 phase or pose"
    );
    match phase {
        Phase::Complete => {
            ensure!(
                hero == ACTOR && stats.gold >= super::combat::gold_reward(stats, &t.finale.boss),
                "invalid completed finale"
            );
            let cap = PlayerStats {
                health: MAX_SAVED_STAT,
                ..*stats
            };
            ensure!(
                matches!(resolve_combat(&cap,&t.finale.boss,TurnRules::STANDARD),
              CombatOutcome::PlayerWins{hp_lost,..} if stats.health <= MAX_SAVED_STAT-hp_lost),
                "impossible pre-victory health"
            );
            t.clear(ACTOR);
        }
        Phase::AwaitingThief | Phase::BossReady => {
            ensure!(
                hero != ACTOR && t.finale.refusal(stats).is_none(),
                "unwinnable or occupied final chamber"
            );
            if phase == Phase::BossReady {
                t.set(ACTOR, Tile::Enemy(t.finale.boss));
            }
        }
    }
    t.finale.phase = Some(phase);
    Ok(())
}

// EventLevel50Actor1's two lines, then DevilController's nine lists of
// 1/1/3/1/1/3/2/1/2 lines. The last entry is its separate victory credit.
const LINES: [&str; 18] = [
    "HERO\nHow did you get here? Who are you, really?",
    "THIEF\nThe reason is...",
    "HERO\nYou're the Demon King? How are you still alive?",
    "DEMON KING\nI cannot die. What you faced before was only a test of your abilities.",
    "HERO\nWhat?",
    "HERO\nWhat do you mean?",
    "HERO\nWhy would you do that?",
    "DEMON KING\nThe prophet foretold the Sacred Sword. Only a true warrior with wisdom enough can wield it.",
    "HERO\nAm I that warrior?",
    "DEMON KING\nYes. You are the best choice.",
    "DEMON KING\nWhen you first came to the tower, you were not yet strong enough to wield it.",
    "DEMON KING\nSo I set you trials to train you.",
    "HERO\nThen the tale of the princess trapped in the tower was a lie?",
    "HERO\nYou only wanted to lure me here?",
    "DEMON KING\nYes. Work with me and a great age will dawn.",
    "HERO\nI won't let you do that!",
    "HERO\nPrepare to die!",
    "MrSunyner\nCongratulations on clearing the game! This was my first complete game, so please forgive its rough edges. Thank you for playing. Goodbye.",
];
