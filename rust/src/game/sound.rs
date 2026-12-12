//! Feedback from a committed manual step, never from a preflight, render or restore.
use bevy::prelude::Message;

use super::{ActionResult, CombatOutcome, TurnRules};

#[derive(Message, Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TurnSound {
    Unlock,
    Pickup,
    Melee,
}

impl TurnSound {
    pub(super) fn committed(result: &ActionResult, rules: TurnRules) -> Option<Self> {
        if rules.invulnerable || rules.no_clip {
            return None;
        }
        match result {
            // ClockSolved is the final paid door, not an extra puzzle cue.
            ActionResult::OpenedDoor { .. }
            | ActionResult::WardedDoor { .. }
            | ActionResult::ClockSolved => Some(Self::Unlock),
            ActionResult::PickedUp { .. } | ActionResult::WardedFlyer { .. } => Some(Self::Pickup),
            // A fight that also releases a guard gate still has only one impact.
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { .. },
                ..
            } => Some(Self::Melee),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{GateOpening, TilePos};

    #[test]
    fn special_payments_collections_and_manual_wins_each_have_one_cue() {
        use ActionResult::*;
        let at = TilePos::new(4, 5);
        let fight = |outcome| Fought {
            at,
            outcome,
            opened_gate: Some(GateOpening::Dragon),
            dialogue: None,
        };
        let win = fight(CombatOutcome::PlayerWins {
            gold_gained: 800,
            hp_lost: 336,
        });
        for (result, expected) in [
            (
                WardedDoor {
                    at,
                    hp_lost: 1,
                    shift: None,
                },
                Some(TurnSound::Unlock),
            ),
            (ClockSolved, Some(TurnSound::Unlock)),
            (WardedFlyer { at, hp_lost: 1 }, Some(TurnSound::Pickup)),
            (win, Some(TurnSound::Melee)),
            (fight(CombatOutcome::Impossible), None),
            (fight(CombatOutcome::PlayerDies { hp_needed: 1 }), None),
            (CombatRewardLimit, None),
            (KeyLimit, None),
            (GuardPulse { hp_lost: 5 }, None),
            (RevealedWall { at }, None),
            (VampireFormation, None),
        ] {
            assert_eq!(TurnSound::committed(&result, TurnRules::STANDARD), expected);
            for (invulnerable, no_clip) in [(true, false), (false, true)] {
                assert_eq!(
                    TurnSound::committed(
                        &result,
                        TurnRules {
                            invulnerable,
                            no_clip
                        }
                    ),
                    None
                );
            }
        }
    }
}
