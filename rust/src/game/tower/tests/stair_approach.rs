//! The prepared route starts on F1, retrieves lower-floor supplies, and uses
//! ordinary inputs. HP is adjusted only in explicitly labeled boundary tests.
use super::checkpoints::restore;
use super::east_approach::CacheRoute;
use super::northwest::at_pin;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, wizard};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn landing() -> Run {
    static ENTRY: OnceLock<Value> = OnceLock::new();
    let slot = ENTRY.get_or_init(|| {
        let mut r = at_pin(CacheRoute::FundStairApproach, false);
        r.follow("R3 D2 U2 L10");
        assert_eq!(
            (
                r.hero,
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.yellow_keys,
                r.stats.blue_keys
            ),
            (loc(48, 10, 1), 1390, 157, 211, 1, 1)
        );
        save(&r)
    });
    load(slot.clone()).unwrap()
}

fn ledge() -> Run {
    let mut r = landing();
    r.follow("U9 L2 R2 D3 L6 D L4 D");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(48, 0, 5), 547, 1, 0)
    );
    r
}

#[test]
fn stair_approach_replays_a_real_bat_ward_refusal_and_return_to_floor_45() {
    let mut r = ledge();
    let gold = r.stats.gold;
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 358,
                gold_gained: 50
            },
            opened_gate: None,
            dialogue: None,
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(48, 0, 4), 189, gold + 50)
    );
    restore(&mut r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert_eq!((r.hero, r.stats.health), (loc(48, 0, 3), 89));
    restore(&mut r); // No attack or spell on reload.
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 548 },
            ..
        }
    ));
    assert_eq!(save(&r), before);
    r.step(Up);
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 13 }
    ));
    assert_eq!(save(&r), before);
    r.follow("U2 R4 U R6");
    assert_eq!((r.hero, r.stats.health), (loc(48, 10, 7), 44));
    r.follow("U3 L4 R4 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 344));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(45, 9, 10), 44, gold + 50, 1)
    );
    restore(&mut r);
}

#[test]
fn drinking_a_second_potion_too_early_leaves_a_winnable_bat_unsafe() {
    let mut r = landing();
    r.follow("U9 L3 R3 D3 L6 D L4 D");
    assert_eq!((r.hero, r.stats.health), (loc(48, 0, 5), 647));
    // 358 combat would leave 289, but only one potion is left: 402 HP
    // are needed west of the 50% guard to pay the upstream spells.
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 113 }
    ));
    assert_eq!(save(&r), before);
    r.follow("U R4 U R6 U3 L4 R4 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 423));
}

#[test]
fn exact_apprentice_win_unwards_the_return_after_visiting_floor_49() {
    let mut r = ledge();
    r.follow("D2");
    let gold = r.stats.gold;
    // Boundary fixture at the asserted ordinary ward cell. A bare combat win
    // leaving one HP still cannot cross the live central pair.
    r.stats.health = 637;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 638;
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 636,
                gold_gained: 80
            },
            opened_gate: None,
            dialogue: None,
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(48, 0, 2), 2, gold + 80)
    );
    restore(&mut r);
    r.step(Down);
    assert_eq!(r.hero, loc(48, 0, 1));
    restore(&mut r);
    let before = save(&r);
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(49,1,0)));
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(48,0,1)));
    assert_eq!(save(&r), before);
    r.follow("U2 D U");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(48, 0, 3), 2, gold + 80)
    );
    r.follow("U3 R4 U R6 U3 L4 R4 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 301));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
    restore(&mut r);
}

#[test]
fn stair_approach_reserve_depends_on_the_actual_midpoint_pair_and_paid_cache() {
    let mut r = Run::new();
    super::super::f47_passage::open_eastern_test_route(&mut r.tower);
    r.tower.clear(loc(48, 0, 4));
    r.tower.clear(wizard::POTION_GATE);
    r.tower.clear(loc(48, 8, 10));
    r.tower.clear(loc(48, 7, 10)); // One funded potion leaves east minimum 201.
    let caster = loc(48, 0, 2);
    let actor = *r.tower.floor(48).get(caster.at).unwrap();
    for (guard, reserve) in [
        (None, 402),
        (Some(loc(48, 8, 8)), 402),
        (Some(loc(48, 6, 6)), 201),
    ] {
        if let Some(guard) = guard {
            r.tower.clear(guard);
        }
        for live in [true, false] {
            if live {
                r.tower.set(caster, actor);
            } else {
                r.tower.clear(caster);
            }
            for y in (1..=4).filter(|y| !live || *y >= 3) {
                let at = loc(48, 0, y);
                let pulse = if live && y == 3 { 100 } else { 0 };
                r.stats.health = reserve - 1;
                assert!(!wizard::can_retreat(&r.tower, at, &r.stats));
                r.stats.health = reserve;
                assert!(wizard::can_retreat(&r.tower, at, &r.stats));
                r.stats.health = reserve + pulse - 1;
                assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Err(1));
                r.stats.health += 1;
                assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Ok(pulse));
            }
        }
    }
}

#[test]
fn v4_is_the_first_revision_that_can_record_the_reached_stair_approach() {
    let base = save(&landing());
    for old in 1..=3 {
        let mut slot = base.clone();
        slot["content"] = json!(format!("tower-f01-f48-v{old}"));
        assert!(load(slot.clone()).is_ok());
        for y in 1..=4 {
            let mut wrong = slot.clone();
            wrong["hero"] = json!(loc(48, 0, y));
            assert!(load(wrong).is_err(), "v{old} hero at (0,{y})");
        }
        for y in [2, 4] {
            let mut wrong = slot.clone();
            append(&mut wrong, loc(48, 0, y), "empty");
            assert!(
                load(wrong).is_err(),
                "v{old} stair approach delta from another floor/room"
            );
        }
    }

    let mut v3 = save(&ledge());
    v3["content"] = json!("tower-f01-f48-v3");
    let mut r = load(v3).unwrap(); // Old west-Slime clear is earned.
    let ledge = save(&r);
    let mut wrong = ledge.clone();
    append(&mut wrong, loc(48, 0, 2), "empty");
    assert!(
        load(wrong).is_err(),
        "cannot remove Apprentice through a living Bat"
    );
    let mut wrong = base;
    append(&mut wrong, loc(48, 0, 4), "empty");
    assert!(
        load(wrong).is_err(),
        "cannot clear Bat through a living Slime"
    );
    let mut wrong = ledge;
    wrong["hero"] = json!(loc(48, 0, 3));
    assert!(load(wrong).is_err(), "cannot stand beyond a living Bat");

    r.follow("D2");
    let ward = save(&r);
    for y in [0, 1, 2] {
        let mut wrong = ward.clone();
        wrong["hero"] = json!(loc(48, 0, y));
        assert!(
            load(wrong).is_err(),
            "standing on a stair/behind a live Apprentice: {y}"
        );
    }
    let mut wrong = ward.clone();
    wrong["stats"]["health"] = json!(1);
    assert!(load(wrong).is_err(), "must still survive the midpoint");
    let mut wrong = ward.clone();
    append(&mut wrong, loc(48, 0, 0), "empty");
    assert!(load(wrong).is_err(), "stair cannot be erased");
    let mut wrong = ward;
    wrong["hero"] = json!(loc(47, 0, 9));
    wrong["content"] = json!("tower-f01-f48-v3");
    assert!(
        load(wrong).is_err(),
        "Bat clear does not become a v3 slot downstairs"
    );
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_bypass_masonry_or_the_ward_on_the_way_to_floor_49() {
    let mut r = ledge();
    let dev = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 50
            },
            ..
        }
    ));
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped));
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 80
            },
            ..
        }
    ));
    r.step_with(Down, dev);
    let before = save(&r);
    assert!(
        matches!(r.step_with(Down, dev), ActionResult::ChangedFloor { to } if to == loc(49,1,0))
    );
    assert!(matches!(
        r.step_with(Right, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    r.step_with(Left, dev);
    assert_eq!(save(&r), before);
}
