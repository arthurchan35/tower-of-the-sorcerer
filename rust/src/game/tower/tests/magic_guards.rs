//! Ordinary inputs from the prior chapter, plus focused edge cases for the
//! donor's post-arrival effect. No synthetic health or keys in the main route.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, Shield};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn previous_release() -> Value {
    static OLD: OnceLock<Value> = OnceLock::new();
    OLD.get_or_init(|| {
        let r = super::final_gauntlet::at_upstairs();
        let mut slot = save(&r);
        slot["content"] = json!("tower-f01-f40-v1");
        slot
    })
    .clone()
}

#[test]
fn ordinary_return_trip_pays_three_keys_and_takes_each_pulse_once() {
    let mut r = load(previous_release()).unwrap();
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(40, 5, 9), 1780, 4)
    );
    assert!(matches!(r.step(Up),ActionResult::ChangedFloor{to} if to == loc(41,5,9)));
    r.step(Down);
    assert!(matches!(
        r.step(Down),
        ActionResult::GuardPulse { hp_lost: 890 }
    ));
    assert_eq!(r.hero, loc(41, 5, 7));
    let pulsed = save(&r);
    restore(&mut r); // Standing between live guards is not an arrival.
    for d in [Left, Right] {
        assert!(matches!(
            r.step(d),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerDies { hp_needed: 411 },
                ..
            }
        ));
        assert_eq!(save(&r), pulsed);
    }
    r.follow("D2");
    assert!(matches!(
        r.step(Right),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Blue)
        }
    ));
    r.follow("D4");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.gold,
            r.stats.attack,
            r.stats.defense
        ),
        (loc(41, 5, 1), 890, 1, 2199, 145, 190)
    );
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor {to} if to == loc(42,4,0)));
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor {to} if to == loc(41,5,1)));
    restore(&mut r);
    r.follow("U5");
    assert!(matches!(
        r.step(Up),
        ActionResult::GuardPulse { hp_lost: 445 }
    ));
    r.follow("U3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(40, 5, 9), 445, 1)
    );
    restore(&mut r);
    r.follow("U D8");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(41, 5, 1), 222, 1)
    );
}

#[test]
fn pulse_rounds_remaining_hp_down_and_honors_only_equipped_sacred_shield() {
    let mut r = Run::new();
    r.hero = loc(41, 5, 8);
    r.stats.health = 11;
    r.stats.shield = Some(Shield::SacredShield);
    assert!(matches!(r.step(Down), ActionResult::Moved { .. }));
    assert_eq!(r.stats.health, 11);
    r.step(Down);
    r.stats.shield = Some(Shield::KnightShield);
    assert!(matches!(
        r.step(Up),
        ActionResult::GuardPulse { hp_lost: 6 }
    ));
    assert_eq!(r.stats.health, 5);
    r.follow("D U D U");
    assert_eq!(r.stats.health, 1);
    r.step(Down);
    assert!(matches!(
        r.step(Up),
        ActionResult::GuardPulse { hp_lost: 1 }
    ));
    assert_eq!(r.stats.health, 0);
    assert_eq!(r.hero, loc(41, 5, 7));
}

#[test]
fn either_solo_guard_fights_normally_without_a_field_even_after_restore() {
    for (near, back) in [(Left, Right), (Right, Left)] {
        let mut r = load(previous_release()).unwrap();
        r.follow("U D2");
        // Strengthened hero isolates guard kills from the ordinary refusal route above.
        r.stats.health = 4000;
        assert!(matches!(
            r.step(near),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {
                    hp_lost: 1300,
                    gold_gained: 100
                },
                ..
            }
        ));
        restore(&mut r);
        assert!(matches!(r.step(back), ActionResult::Moved { .. }));
        assert_eq!(r.stats.health, 2700);
        assert!(matches!(
            r.step(back),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { .. },
                ..
            }
        ));
        r.step(near);
        assert_eq!((r.stats.health, r.stats.gold), (1400, 2399));
        restore(&mut r);
        r.follow("U D");
        assert_eq!(r.stats.health, 1400);
    }
}

#[test]
fn slots_require_won_stair_and_reachable_f41_cells_and_keep_older_floor_bounds() {
    let base = previous_release();
    let mut r = load(base.clone()).unwrap();
    r.follow("U D8");
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f40-v1");
    assert!(load(old).is_err());
    // The same hand-off, while still at F40, is supported with the earned
    // late red-key purchase, generated spoils and staged stair intact.
    assert!(load(base.clone()).is_ok());
    let mut bad = base.clone();
    bad["stats"]["shield"] = json!("sacred_shield");
    assert!(load(bad).is_err());
    for xy in [[4, 5], [6, 5], [1, 10], [0, 9]] {
        let mut bad = save(&r);
        append(&mut bad, loc(41, xy[0], xy[1]), "empty");
        assert!(load(bad).is_err(), "{xy:?}");
    }
    let mut bad = save(&r);
    bad["hero"] = json!(loc(41, 3, 5));
    assert!(load(bad).is_err());
    let fresh = Run::new();
    assert!(fresh.tower.landing(gauntlet::CAPTAIN).is_none());
    let mut bad = super::clock_corridors::ready();
    bad["content"] = json!(checkpoint::CONTENT);
    bad["hero"] = json!(loc(41, 5, 9));
    assert!(load(bad).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn dev_controls_cannot_cut_into_deferred_wings_or_cancel_the_environmental_pulse() {
    let mut r = Run::new();
    r.hero = loc(41, 5, 9);
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
    r.step_with(Down, rules);
    assert!(matches!(
        r.step_with(Down, rules),
        ActionResult::GuardPulse { hp_lost: 500 }
    ));
    r.stats.attack = 145;
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 0, .. },
            ..
        }
    ));
    for d in [Left, Up, Down] {
        assert!(matches!(r.step_with(d, rules), ActionResult::Bumped));
    }
    r.step_with(Right, rules);
    r.follow("D2");
    r.stats.blue_keys = 1;
    assert!(matches!(
        r.step_with(Right, rules),
        ActionResult::BlockedBy { .. }
    ));
    assert_eq!(r.stats.blue_keys, 1);
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!(r.stats.blue_keys, 0);
}
