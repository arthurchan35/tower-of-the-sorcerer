//! Branch from the same ordinary F47 replay as the central guard corridor.
//! Only the explicit threshold cases below adjust HP.
use super::checkpoints::restore;
use super::east_entry::stair;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, wizard};
use serde_json::json;

const F47_TO_F45: &str = "R U R6 D5 R3 D2 L3 D3 R3 U9";

const WEST_RELEASE: [(i32, i32); 11] = [
    (2, 6),
    (1, 6),
    (0, 6),
    (0, 5),
    (3, 5),
    (2, 3),
    (3, 3),
    (4, 3),
    (2, 4),
    (3, 4),
    (4, 4),
];

fn porch() -> Run {
    let mut r = stair(true);
    r.follow("L U8 D2 L6 U D2 L");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys, r.stats.gold),
        (loc(48, 3, 6), 227, 1, 875)
    );
    r
}

#[test]
fn opening_is_not_arrival_and_the_paid_mouth_is_still_warded_after_load() {
    let mut r = porch();
    assert!(
        matches!(r.step(Down),ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==wizard::WEST_YELLOW.at)
    );
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(48, 3, 6), 227, 0)
    );
    restore(&mut r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (wizard::WEST_YELLOW, 127, 0)
    );
    restore(&mut r);
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 699 },
            ..
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("U R U R6 U3 L4");
    assert_eq!((r.hero, r.stats.health), (loc(48, 6, 10), 663));
    r.follow("R4 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 563));
    r.follow(F47_TO_F45);
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys, r.stats.gold),
        (loc(45, 9, 10), 263, 0, 875)
    );
}

#[test]
fn slime_ledge_survives_on_real_east_potions_and_unsafe_door_keeps_the_last_key() {
    let mut r = porch();
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 210,
                gold_gained: 40
            },
            opened_gate: None,
            dialogue: None,
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(48, 2, 6), 17, 915)
    );
    restore(&mut r);
    r.step(Right);
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 85 }
    ));
    assert_eq!(save(&r), before);
    r.follow("L2");
    let before = save(&r);
    assert_eq!(r.stats.blue_keys, 0); // Spent on the east route, not this new door.
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("L D");
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 539 },
            ..
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("U R4 U R6");
    assert_eq!((r.hero, r.stats.health), (loc(48, 10, 7), 8));
    r.follow("U3 L4 R4 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 508));
    r.follow(F47_TO_F45);
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(45, 9, 10), 208, 915, 1)
    );
}

#[test]
fn a_winning_fight_must_still_pay_the_west_return_and_never_borrows_gallery_loot() {
    let mut r = porch();
    // A bare win would leave one HP and the live midpoint would reduce it to zero.
    r.stats.health = 211;
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 926;
    r.step(Down);
    r.step(Down);
    assert_eq!(r.stats.health, 826);
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    let mut r = porch();
    r.stats.health = 927;
    r.follow("D2");
    assert_eq!((r.hero, r.stats.health), (wizard::WEST_YELLOW, 827));
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 825,
                gold_gained: 80
            },
            opened_gate: None,
            dialogue: None,
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(48, 3, 4), 2, 955)
    );
    restore(&mut r);
    r.follow("L D");
    assert_eq!(
        (r.hero, r.stats.attack, r.stats.health),
        (loc(48, 2, 3), 151, 2)
    );
    restore(&mut r);
    r.step(Right);
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("R L2 R2");
    assert_eq!(
        (r.hero, r.stats.attack, r.stats.health),
        (loc(48, 4, 3), 151, 202)
    );
    restore(&mut r);
    r.follow("U L U2 R U R6 U3 L4 R4 D10");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(47, 0, 9), 601, 955)
    );
    r.follow(F47_TO_F45);
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 301));
}

#[test]
fn every_west_cell_uses_the_same_real_return_but_only_the_live_mouth_casts_on_arrival() {
    let mut r = Run::new();
    super::super::f47_passage::open_eastern_test_route(&mut r.tower);
    // All downstream casters survive. One accessible eastern potion reduces
    // the flat reserve from 401 to 201; the west gallery potion is not credit.
    r.tower.clear(wizard::POTION_GATE);
    r.tower.clear(loc(48, 7, 10));
    r.tower.clear(loc(48, 8, 10));
    let guard = loc(48, 6, 8);
    let caster = loc(48, 3, 4);
    let guard_tile = *r.tower.floor(48).get(guard.at).unwrap();
    let caster_tile = *r.tower.floor(48).get(caster.at).unwrap();
    for paired in [true, false] {
        if paired {
            r.tower.set(guard, guard_tile);
        } else {
            r.tower.clear(guard);
        }
        let reserve = if paired { 402 } else { 201 };
        for live in [true, false] {
            if live {
                r.tower.set(caster, caster_tile);
            } else {
                r.tower.clear(caster);
            }
            for (x, y) in WEST_RELEASE {
                if live && y <= 4 {
                    continue;
                } // The gallery is still blocked.
                let at = loc(48, x, y);
                let incoming = if at == wizard::WEST_YELLOW && live {
                    100
                } else {
                    0
                };
                r.stats.health = reserve - 1;
                assert!(!wizard::can_retreat(&r.tower, at, &r.stats));
                r.stats.health = reserve;
                assert!(wizard::can_retreat(&r.tower, at, &r.stats));
                r.stats.health = reserve + incoming - 1;
                assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Err(1));
                r.stats.health += 1;
                assert_eq!(
                    wizard::arrival(&r.tower, at, &r.stats, 0, None),
                    Ok(incoming)
                );
            }
        }
    }
}

#[test]
fn a_paid_gate_is_not_a_pass_for_the_next_arrival() {
    let mut r = porch();
    r.stats.health = 101;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 102;
    r.follow("D2 U");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(48, 3, 6), 2, 0)
    );
    assert!(r.tower.floor(48).get(wizard::WEST_YELLOW.at).is_none());
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 100 }
    ));
    assert_eq!(save(&r), before);
}

#[test]
fn old_content_cannot_claim_west_cells_and_current_content_requires_a_real_open_path() {
    let mut r = porch();
    let mut v2 = save(&r);
    v2["content"] = json!("tower-f01-f48-v2");
    assert!(load(v2.clone()).is_ok()); // (3,6) was already reachable.
    for (x, y) in WEST_RELEASE {
        let mut old = v2.clone();
        old["hero"] = json!(loc(48, x, y));
        assert!(load(old).is_err(), "old west cell {x},{y}");
    }
    let start = save(&r);
    for (x, y) in [
        (3, 4),
        (2, 3),
        (4, 3),
        (3, 2),
        (0, 4),
        (1, 7),
        (1, 8),
        (4, 9),
    ] {
        let mut forged = start.clone();
        append(&mut forged, loc(48, x, y), "empty");
        assert!(load(forged).is_err(), "unearned delta at {x},{y}");
    }
    for (x, y) in [(1, 6), (0, 5), (4, 4), (3, 3)] {
        let mut forged = start.clone();
        forged["hero"] = json!(loc(48, x, y));
        assert!(load(forged).is_err(), "unearned stand at {x},{y}");
    }
    r.follow("D");
    let receipt = save(&r);
    let mut refund = receipt.clone();
    refund["stats"]["yellow_keys"] = json!(1);
    assert!(load(refund).is_err());
    let mut old = receipt.clone();
    old["content"] = json!("tower-f01-f48-v2");
    assert!(
        load(old).is_err(),
        "a stationary payment still changes the board"
    );
    for (x, y) in [(2, 3), (4, 3)] {
        let mut behind = receipt.clone();
        append(&mut behind, loc(48, x, y), "empty");
        assert!(
            load(behind).is_err(),
            "paid gate alone cannot clear the wizard"
        );
    }
    let mut old_slime = v2;
    append(&mut old_slime, loc(48, 2, 6), "empty");
    assert!(load(old_slime).is_err());
    r.follow("L");
    let mut impossible = save(&r);
    impossible["stats"]["health"] = json!(1);
    assert!(
        load(impossible).is_err(),
        "west requires surviving another half"
    );
}

#[cfg(feature = "dev-tools")]
#[test]
fn dev_powers_do_not_phase_past_the_mouth_or_remove_its_arrival_spell() {
    let mut r = porch();
    let dev = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    r.stats.yellow_keys = 0;
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.stats.yellow_keys = 1;
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::OpenedDoor { .. }
    ));
    assert_eq!(r.hero, loc(48, 3, 6));
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert!(matches!(r.step_with(Left, dev), ActionResult::Bumped));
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
    r.follow("D");
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
}
