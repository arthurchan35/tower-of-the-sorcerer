//! Feedback from a committed manual step or its presented strike, never a preflight or restore.
use bevy::prelude::{Message, Resource};

use super::{ActionResult, CombatOutcome, Location, TurnRules};

fn enabled(rules: TurnRules) -> bool {
    !rules.invulnerable && !rules.no_clip
}

/// Same-update handoff, outside the sound queue that a scene cut discards.
#[derive(Resource, Default)]
pub(crate) struct StairArrival(Option<(Location, Location)>);

impl StairArrival {
    pub(super) fn clear(&mut self) {
        self.0 = None;
    }

    pub(super) fn commit(&mut self, contact: Option<Location>, landed: Location, rules: TurnRules) {
        self.0 = contact
            .filter(|from| enabled(rules) && from.floor != landed.floor)
            .map(|from| (from, landed));
    }

    pub(crate) fn take_for_cut(&mut self, cut: bool, floor: i32) -> bool {
        self.0
            .take()
            .is_some_and(|(_, to)| cut && to.floor == floor)
    }
}

#[derive(Message, Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TurnSound {
    Unlock,
    Pickup,
    Melee,
    PresentedStrike,
}

impl TurnSound {
    pub(super) fn committed(result: &ActionResult, rules: TurnRules) -> Option<Self> {
        if !enabled(rules) {
            return None;
        }
        match result {
            // ClockSolved is the final paid door, not an extra puzzle cue.
            ActionResult::OpenedDoor { .. }
            | ActionResult::WardedDoor { .. }
            | ActionResult::ClockSolved => Some(Self::Unlock),
            ActionResult::PickedUp { .. }
            | ActionResult::WardedPickup { .. }
            | ActionResult::WardedFlyer { .. } => Some(Self::Pickup),
            // Instant fights keep their single cue, including a simultaneous gate release.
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
            (
                WardedPickup {
                    at,
                    item: crate::game::ItemKind::LARGE_POTION,
                    hp_lost: 200,
                    shift: None,
                },
                Some(TurnSound::Pickup),
            ),
            (win, Some(TurnSound::Melee)),
            (fight(CombatOutcome::Impossible), None),
            (fight(CombatOutcome::PlayerDies { hp_needed: 1 }), None),
            (
                ChangedFloor {
                    to: super::Location { floor: 50, at },
                },
                None,
            ),
            (AwaitingThief, None),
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

#[cfg(test)]
#[test]
fn stair_handoff_consumes_even_an_unapplied_cut_once() {
    let site = |floor| Location {
        floor,
        at: super::TilePos::new(0, 0),
    };
    let mut arrival = StairArrival::default();
    for (cut, floor, expected) in [
        (true, 1, false),
        (true, 3, false),
        (false, 2, false),
        (true, 2, true),
    ] {
        arrival.commit(Some(site(1)), site(2), TurnRules::STANDARD);
        assert_eq!(arrival.take_for_cut(cut, floor), expected);
        assert!(!arrival.take_for_cut(true, 2));
    }
    for contact in [None, Some(site(2))] {
        arrival.commit(contact, site(2), TurnRules::STANDARD);
        assert!(!arrival.take_for_cut(true, 2));
    }
}

#[cfg(test)]
#[test]
fn unsafe_warded_stair_reports_no_arrival_until_the_real_landing_is_admitted() {
    use super::{
        CurrentFloor, Direction, GamePlugin, Player, PlayerStats, StatusMessage, TilePos, Tower,
        vampire,
    };
    use crate::input::{InputPlugin, TurnIntent};
    use bevy::{prelude::*, state::app::StatesPlugin};
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin, InputPlugin))
        .init_resource::<ButtonInput<KeyCode>>();
    app.update();
    app.insert_resource(CurrentFloor(47));
    app.world_mut().resource_mut::<Tower>().vampire = vampire::Phase::Complete;
    let mut map = app.world_mut().resource_mut::<Tower>();
    // This listener scenario begins above F46: the ordinary three eastern
    // doors must already have been paid. Never seed a synthetic first ascent.
    for y in [3, 6, 8] {
        map.clear(super::tower::Location {
            floor: 46,
            at: [10, y].into(),
        });
    }
    super::tower::f47_passage::open_eastern_test_route(&mut map);
    let w = app.world_mut();
    let hero = w
        .query_filtered::<Entity, With<Player>>()
        .single(w)
        .unwrap();
    w.entity_mut(hero).insert(TilePos::new(1, 10));
    for (hp, floor, arrived) in [(300, 47, false), (301, 48, true)] {
        app.world_mut().get_mut::<PlayerStats>(hero).unwrap().health = hp;
        app.world_mut()
            .write_message(TurnIntent::Move(Direction::Left));
        app.update();
        assert_eq!(
            app.world().resource::<CurrentFloor>().0,
            floor,
            "{}",
            app.world().resource::<StatusMessage>().0
        );
        assert_eq!(
            app.world_mut()
                .resource_mut::<StairArrival>()
                .take_for_cut(true, floor),
            arrived
        );
    }
}
