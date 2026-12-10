//! F32 is a challenge in passing, not the F40 boss. Only the consumed trigger
//! persists. The Captain's appearance and retreat are indivisible modal turns.
use crate::data::EnemyStats;

use super::story::{Confirmation, StoryBeat};
use super::{
    ActionResult, CombatOutcome, EnemyTile, Location, PlayerStats, Tile, TilePos, Tower, TurnRules,
    resolve_combat,
};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: 32,
        at: TilePos { col: x, row: y },
    }
}
pub(super) const LANDING: Location = site(5, 0);
pub(super) const TRIGGER: Location = site(5, 1);
// On the first dialogue the Captain has already walked here from the up stair.
pub(super) const LOOKOUT: Location = site(5, 10);
pub(super) const ID: u32 = 25;

pub(super) struct Encounter {
    pub(super) enemy: EnemyTile,
    phase: Option<Phase>,
}

#[derive(Clone, Copy)]
enum Phase {
    Taunt,
    Retreat,
}

impl Encounter {
    pub(super) fn new(stats: EnemyStats) -> Self {
        Self {
            enemy: EnemyTile { id: ID, stats },
            phase: None,
        }
    }
    pub(super) fn modal(&self) -> Option<StoryBeat> {
        self.phase.map(|p| match p {
            Phase::Taunt => StoryBeat::KnightCharge,
            Phase::Retreat => StoryBeat::KnightRetreat,
        })
    }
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
    tower.set(LOOKOUT, Tile::Enemy(tower.knight_captain.enemy));
    tower.knight_captain.phase = Some(Phase::Taunt);
    ActionResult::Scene {
        beat: StoryBeat::KnightCharge,
        changes: vec![TRIGGER, LOOKOUT],
    }
}

pub(super) fn confirm(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    hero: Location,
    beat: StoryBeat,
    rules: TurnRules,
) -> Option<Confirmation> {
    if hero != TRIGGER || tower.knight_captain.modal() != Some(beat) {
        return None;
    }
    let enemy = tower.knight_captain.enemy;
    match beat {
        StoryBeat::KnightCharge => {
            // He rushes the hero, not the other way around. Neither this fight
            // nor his departure replaces the F33 stair or credits a side guard.
            let CombatOutcome::PlayerWins {
                gold_gained,
                hp_lost,
            } = resolve_combat(stats, &enemy, rules)
            else {
                return None;
            };
            stats.health -= hp_lost;
            stats.gold += gold_gained;
            tower.clear(LOOKOUT);
            tower.set(TRIGGER, Tile::Enemy(enemy));
            tower.knight_captain.phase = Some(Phase::Retreat);
            Some(Confirmation {
                changes: vec![LOOKOUT, TRIGGER],
                status: format!("Knight Captain: -{hp_lost} HP, +{gold_gained} gold."),
                next: Some(StoryBeat::KnightRetreat),
            })
        }
        StoryBeat::KnightRetreat => {
            tower.clear(TRIGGER);
            tower.knight_captain.phase = None;
            Some(Confirmation {
                changes: vec![TRIGGER],
                status: beat.aftermath().into(),
                next: None,
            })
        }
        _ => None,
    }
}
