//! F32 is a challenge in passing, not the F40 boss. Only the cleared trigger
//! persists; the Captain's legs and two lines never occupy collision cells.
use std::time::Duration;

use super::combat::{StrikePlan, resolve_with_strikes};
use super::story::{Confirmation, StoryBeat};
use super::{
    ActionResult, CombatOutcome, EnemyTile, Location, PlayerStats, TilePos, Tower, TurnRules,
    resolve_combat,
};
use crate::data::EnemyStats;

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 32,
        at: TilePos { col, row },
    }
}
pub(super) const LANDING: Location = site(5, 0);
pub(super) const TRIGGER: Location = site(5, 1);
pub(super) const LOOKOUT: Location = site(5, 10);
const STAIR: Location = site(10, 10);
const FLEE: Location = site(5, 2);
pub(super) const ID: u32 = 25;

#[derive(Clone, Copy)]
enum Phase {
    Approach(Duration),
    Taunt,
    Charge(Duration, TurnRules),
    Retreat,
    DepartNorth(Duration),
    DepartEast(Duration),
}

pub(super) struct Encounter {
    pub(super) enemy: EnemyTile,
    phase: Option<Phase>,
}
impl Encounter {
    pub(super) fn new(stats: EnemyStats) -> Self {
        Self {
            enemy: EnemyTile { id: ID, stats },
            phase: None,
        }
    }
    pub(super) fn active(&self) -> bool {
        self.phase.is_some()
    }
    pub(super) fn modal(&self) -> Option<StoryBeat> {
        match self.phase? {
            Phase::Taunt => Some(StoryBeat::KnightCharge),
            Phase::Retreat => Some(StoryBeat::KnightRetreat),
            _ => None,
        }
    }
}
const APPROACH: Duration = Duration::from_millis(1250);
const CHARGE: Duration = Duration::from_millis(2025);
const DEPART_NORTH: Duration = Duration::from_millis(1600);
const DEPART_EAST: Duration = Duration::from_millis(625);

/// Position of a single noninteractive figure. On the last displayed frame of a
/// dialogue the old line and its standing pose must still agree.
pub(crate) fn pose(
    tower: &Tower,
    floor: i32,
    displayed: Option<StoryBeat>,
) -> Option<(TilePos, TilePos, f32)> {
    if floor != TRIGGER.floor {
        return None;
    }
    let (from, to, t, duration) = match tower.knight_captain.phase? {
        Phase::Approach(t) => (STAIR, LOOKOUT, t, APPROACH),
        Phase::Charge(t, _) => (LOOKOUT, TRIGGER, t, CHARGE),
        Phase::DepartNorth(_) if displayed == Some(StoryBeat::KnightRetreat) => {
            return Some((TRIGGER.at, TRIGGER.at, 0.));
        }
        Phase::DepartNorth(t) => (FLEE, LOOKOUT, t, DEPART_NORTH),
        Phase::DepartEast(t) => (LOOKOUT, STAIR, t, DEPART_EAST),
        Phase::Taunt => return Some((LOOKOUT.at, LOOKOUT.at, 0.)),
        Phase::Retreat => return Some((TRIGGER.at, TRIGGER.at, 0.)),
    };
    Some((from.at, to.at, t.as_secs_f32() / duration.as_secs_f32()))
}
pub(super) fn enter(tower: &mut Tower, stats: &PlayerStats, hero: &mut Location) -> ActionResult {
    // A forced attack must be survivable without any developer settings.
    match resolve_combat(stats, &tower.knight_captain.enemy, TurnRules::STANDARD) {
        CombatOutcome::Impossible => return ActionResult::KnightRefused { hp_needed: None },
        CombatOutcome::PlayerDies { hp_needed } => {
            return ActionResult::KnightRefused {
                hp_needed: Some(hp_needed),
            };
        }
        CombatOutcome::PlayerWins { .. }
            if !super::combat::coin_rewards_fit(stats, [&tower.knight_captain.enemy]) =>
        {
            return ActionResult::CombatRewardLimit;
        }
        CombatOutcome::PlayerWins { .. } => {}
    }
    *hero = TRIGGER;
    tower.clear(TRIGGER);
    tower.knight_captain.phase = Some(Phase::Approach(Duration::ZERO));
    ActionResult::KnightApproach
}
pub(super) fn confirm(
    tower: &mut Tower,
    hero: Location,
    beat: StoryBeat,
    rules: TurnRules,
) -> Option<Confirmation> {
    if hero != TRIGGER || tower.knight_captain.modal() != Some(beat) {
        return None;
    }
    let (phase, status) = match beat {
        StoryBeat::KnightCharge => (
            Phase::Charge(Duration::ZERO, rules),
            "The Knight Captain charges.",
        ),
        StoryBeat::KnightRetreat => (
            Phase::DepartNorth(Duration::ZERO),
            "The Knight Captain retreats.",
        ),
        _ => return None,
    };
    tower.knight_captain.phase = Some(phase);
    Some(Confirmation {
        changes: vec![],
        status: status.into(),
        next: None,
    })
}
pub(super) struct MotionEvent {
    pub next: Option<StoryBeat>,
    pub status: String,
    pub duel: Option<StrikePlan>,
}

/// The turn simulation, not the sprite, owns the clock. Each leg presents its
/// endpoint for an update; a long frame cannot skip a corner or the duel.
pub(super) fn tick(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    dt: Duration,
) -> Option<MotionEvent> {
    let encounter = &mut tower.knight_captain;
    let phase = encounter.phase.as_mut()?;
    let (t, duration) = match phase {
        Phase::Approach(t) => (t, APPROACH),
        Phase::Charge(t, _) => (t, CHARGE),
        Phase::DepartNorth(t) => (t, DEPART_NORTH),
        Phase::DepartEast(t) => (t, DEPART_EAST),
        _ => return None,
    };
    if *t < duration {
        *t = t.saturating_add(dt).min(duration);
        return None;
    }
    let mut duel = None;
    let (next, status) = match *phase {
        Phase::Approach(_) => (Some(Phase::Taunt), "Press Enter to continue.".into()),
        Phase::Charge(_, rules) => {
            let (outcome, strikes) = resolve_with_strikes(stats, &encounter.enemy, rules);
            let CombatOutcome::PlayerWins {
                gold_gained,
                hp_lost,
            } = outcome
            else {
                return None;
            };
            stats.health -= hp_lost;
            stats.gold += gold_gained;
            if !rules.invulnerable && !rules.no_clip {
                duel = strikes;
            }
            (
                Some(Phase::Retreat),
                format!("Knight Captain: -{hp_lost} HP, +{gold_gained} gold."),
            )
        }
        Phase::DepartNorth(_) => {
            *phase = Phase::DepartEast(Duration::ZERO);
            return None;
        }
        Phase::DepartEast(_) => (None, StoryBeat::KnightRetreat.aftermath().into()),
        _ => return None,
    };
    encounter.phase = next;
    Some(MotionEvent {
        duel,
        status,
        next: encounter.modal(),
    })
}
