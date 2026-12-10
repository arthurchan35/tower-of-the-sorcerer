//! Load the old F49 entrance as it was: no new chamber cells were reachable,
//! even if the player had already defeated both High Wizards.
use super::checkpoints::restore;
use super::red_entry::strong_stair;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, guard_gate::F49_LOWER};
use serde_json::{Value, json};

fn drop_delta(v: &mut Value, site: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(site));
}

fn old_slot(r: &Run) -> Value {
    let mut v = save(r);
    v["content"] = json!("tower-f01-f49-v1");
    drop_delta(&mut v, F49_LOWER); // v1 always left the door intact.
    v
}

fn finish_high(r: &mut Run, last: bool) {
    assert!(matches!(r.step(Up), ActionResult::Fought {
        outcome: CombatOutcome::PlayerWins { hp_lost:387, gold_gained:90 }, opened_gate, dialogue:None, ..
    } if opened_gate == last.then_some(GateOpening::One(F49_LOWER))));
}

#[test]
fn genuine_purchases_fund_both_orders_and_a_cold_walk_out_of_the_new_vestibule() {
    for east_first in [false, true] {
        let mut r = strong_stair();
        r.follow("D R3");
        if east_first {
            r.follow("R2");
        }
        finish_high(&mut r, false);
        let historical = old_slot(&r);
        // One old victory restores its remaining partner, not an open gate.
        r = load(historical).unwrap();
        assert_eq!(
            r.tower.floor(49).get(F49_LOWER.at),
            Some(&Tile::Blocker(Blocker::MagicDoor))
        );
        r.follow(if east_first { "D L2" } else { "D R2" });
        finish_high(&mut r, true);
        r.follow(if east_first { "R" } else { "L" });
        let earned = r.stats;
        assert_eq!(
            (r.hero, earned.health, earned.gold, earned.red_keys),
            (loc(49, 5, 1), if east_first { 1162 } else { 1362 }, 733, 0)
        );
        let canonical = save(&r);
        for revision in [
            "tower-f01-f49-v2",
            "tower-f01-f49-v3",
            "tower-f01-f49-v4",
            "tower-f01-f49-v5",
        ] {
            let mut prior = canonical.clone();
            prior["content"] = json!(revision);
            assert_eq!(
                save(&load(prior).unwrap()),
                canonical,
                "{revision} retains the earned lower seal"
            );
        }

        let mut old = old_slot(&r);
        let old_hero = old["hero"].clone();
        let old_stats = old["stats"].clone();
        r = load(old.clone()).unwrap();
        assert_eq!(
            save(&r),
            canonical,
            "an old two-kill slot gains only the earned opening"
        );
        assert_eq!(old_hero, json!(r.hero));
        assert_eq!(old_stats, json!(r.stats));
        old["hero"] = json!(loc(49, 5, 3));
        assert!(load(old).is_err());
        r.follow("U2");
        assert_eq!(r.hero, loc(49, 5, 3));
        restore(&mut r);
        for side in [Left, Right] {
            let board = save(&r);
            assert!(matches!(
                r.step(side),
                ActionResult::Fought {
                    outcome: CombatOutcome::Impossible,
                    opened_gate: None,
                    ..
                }
            ));
            assert_eq!(save(&r), board);
        }
        assert!(matches!(
            r.step(Up),
            ActionResult::BlockedBy {
                blocker: Blocker::MagicDoor
            }
        ));
        r.follow("D3 L5");
        assert_eq!((r.hero, r.stats), (loc(48, 0, 1), earned));
        r.follow("U5 R4 U4 R6 D10 R U R6 D5 R3 D2 L3 D3 R3 U9");
        assert_eq!(
            (r.hero, r.stats.health),
            (loc(45, 9, 10), earned.health - 400)
        );
        restore(&mut r);
    }
}

#[test]
fn a_save_cannot_open_either_gate_early_or_move_a_knight_or_hero_through_it() {
    let mut r = strong_stair();
    r.follow("D R3");
    assert_eq!(save(&load(old_slot(&r)).unwrap()), save(&r));
    finish_high(&mut r, false);
    let one = save(&r);
    for revision in [
        "tower-f01-f49-v1",
        "tower-f01-f49-v2",
        "tower-f01-f49-v3",
        "tower-f01-f49-v4",
        "tower-f01-f49-v5",
        checkpoint::CONTENT,
    ] {
        for at in [
            F49_LOWER,
            loc(49, 4, 3),
            loc(49, 6, 3),
            loc(49, 5, 4),
            loc(49, 5, 5),
        ] {
            let mut bad = one.clone();
            bad["content"] = json!(revision);
            append(&mut bad, at, "empty");
            bad["stats"]["attack"] = json!(255); // Defeat would be possible, but the approach is not.
            assert!(load(bad).is_err(), "early {at:?} in {revision}");
        }
        for at in [F49_LOWER, loc(49, 5, 3)] {
            let mut bad = one.clone();
            bad["content"] = json!(revision);
            bad["hero"] = json!(at);
            assert!(load(bad).is_err());
        }
    }
    r.follow("D R2");
    finish_high(&mut r, true);
    r.follow("L");
    let good = save(&r);
    let mut closed = good.clone();
    drop_delta(&mut closed, F49_LOWER);
    for revision in ["tower-f01-f49-v5", checkpoint::CONTENT] {
        closed["content"] = json!(revision);
        assert!(
            load(closed.clone()).is_err(),
            "two kills but missing {revision} gate delta"
        );
    }
    let mut revived = good.clone();
    drop_delta(&mut revived, loc(49, 4, 1));
    assert!(load(revived).is_err(), "open gate with a revived High");
    let mut old_with_gate = good.clone();
    old_with_gate["content"] = json!("tower-f01-f49-v1");
    assert!(load(old_with_gate).is_err());
    for at in [F49_LOWER, loc(49, 5, 3), loc(49, 4, 3), loc(49, 6, 3)] {
        let mut bad = old_slot(&r);
        bad["hero"] = json!(at);
        assert!(load(bad).is_err());
    }
    for at in [loc(49, 4, 3), loc(49, 6, 3)] {
        let mut bad = old_slot(&r);
        bad["stats"]["attack"] = json!(255);
        append(&mut bad, at, "empty");
        assert!(load(bad).is_err(), "v1 with defeated knight");
        let mut bad = good.clone();
        append(&mut bad, at, "empty");
        assert!(load(bad).is_err(), "A192 cannot defeat the Knight");
    }
    for at in [F49_LOWER, loc(49, 5, 3)] {
        let mut edge = good.clone();
        edge["hero"] = json!(at);
        edge["stats"]["health"] = json!(400);
        assert!(load(edge.clone()).is_err(), "return to F48 needs 401");
        edge["stats"]["health"] = json!(401);
        assert!(load(edge).is_ok());
    }
}

#[test]
fn both_knights_have_their_own_ordinary_payout_and_never_open_the_upper_seal() {
    for (first, second) in [(Left, Right), (Right, Left)] {
        let mut r = strong_stair();
        r.follow("D R3 U D R2 U L U2");
        assert_eq!(r.hero, loc(49, 5, 3));
        // Threshold fixture, not an alternative campaign: at A255/D251 each
        // Knight takes three counters (537 HP), then F48 still needs 401.
        let coin = r.stats.gold;
        r.stats.attack = 255;
        r.stats.health = 937;
        let refused = save(&r);
        assert!(matches!(
            r.step(first),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!(save(&r), refused);
        r.stats.health = 401 + 2 * 537;
        for (step, back, count) in [(first, second, 1), (second, first, 2)] {
            assert!(matches!(
                r.step(step),
                ActionResult::Fought {
                    outcome: CombatOutcome::PlayerWins {
                        hp_lost: 537,
                        gold_gained: 120
                    },
                    opened_gate: None,
                    dialogue: None,
                    ..
                }
            ));
            let at = r.hero;
            assert_eq!(
                (r.stats.health, r.stats.gold),
                (401 + (2 - count) * 537, coin + 120 * count)
            );
            restore(&mut r);
            let mut stranded = save(&r);
            stranded["stats"]["health"] = json!(400);
            assert!(load(stranded).is_err(), "inside {at:?}");
            r.step(back);
            assert_eq!(r.hero, loc(49, 5, 3));
        }
        assert!(matches!(
            r.step(Up),
            ActionResult::BlockedBy {
                blocker: Blocker::MagicDoor
            }
        ));
        r.follow("D3 L5");
        assert_eq!((r.hero, r.stats.health), (loc(48, 0, 1), 401));
    }
}

#[test]
fn the_lower_descriptor_cannot_be_reassigned_to_the_other_valid_magic_gate_or_pair() {
    let r = Run::new();
    let base: Value =
        serde_json::from_str(include_str!("../../../../assets/data/guard_gates.json")).unwrap();
    for i in 0..5 {
        let mut bad = base.clone();
        let g = &mut bad["f49_lower"];
        match i {
            0 => g["door"]["at"] = json!([5, 4]),
            1 => g["guards"] = json!([{"at":[4,3],"enemy_id":30},{"at":[6,3],"enemy_id":30}]),
            2 => {
                g["guards"].as_array_mut().unwrap().pop();
            }
            3 => g["guards"][1] = g["guards"][0].clone(),
            _ => g["effect"] = json!("reveal_red_key"),
        }
        assert!(
            serde_json::from_value::<GuardGates>(bad)
                .unwrap()
                .validate(&r.tower.floors)
                .is_err()
        );
    }
}
