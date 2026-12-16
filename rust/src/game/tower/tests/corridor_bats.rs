//! The same ordinary enemy from both sides of the late-game corridors. Set stats
//! only for the combat boundaries; approach, door receipts and sparse edits are real.
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::CombatOutcome::{Impossible, PlayerDies, PlayerWins};
use serde_json::json;

fn approach(floor: i32) -> Run {
    let mut r = if floor == 43 {
        let mut r = super::east_rim::mouth();
        r.follow("D6");
        r
    } else {
        let mut r = super::eastern_aisle::funded();
        r.follow("R D2 L");
        r
    };
    assert_eq!(
        r.hero,
        if floor == 43 {
            loc(43, 10, 1)
        } else {
            loc(46, 9, 7)
        }
    );
    r.stats.attack = 242;
    r.stats.defense = if floor == 43 { 307 } else { 251 };
    r
}

#[test]
fn both_corridor_rows_use_the_ordinary_refusal_reward_and_single_clear() {
    for (floor, bat, damage) in [(43, loc(43, 9, 1), 83), (46, loc(46, 8, 7), 139)] {
        for coin in [false, true] {
            let mut r = approach(floor);
            r.stats.has_lucky_coin = coin; // test only the ordinary reward multiplier
            r.stats.health = damage;
            let before = save(&r);
            assert!(matches!(
                r.step(Left),
                ActionResult::Fought {
                    outcome: PlayerDies { hp_needed: 1 },
                    ..
                }
            ));
            assert_eq!(save(&r), before);
            r.stats.attack = 90;
            let before = save(&r);
            assert!(matches!(
                r.step(Left),
                ActionResult::Fought {
                    outcome: Impossible,
                    ..
                }
            ));
            assert_eq!(save(&r), before);

            r.stats.health += 1;
            r.stats.attack = 242;
            let mut expected = save(&r);
            let reward = if coin { 100 } else { 50 };
            assert!(matches!(r.step(Left), ActionResult::Fought {
                outcome: PlayerWins { hp_lost, gold_gained },
                opened_gate: None, dialogue: None, ..
            } if (hp_lost, gold_gained) == (damage, reward)));
            expected["stats"]["health"] = json!(1);
            expected["stats"]["gold"] =
                json!(expected["stats"]["gold"].as_i64().unwrap() + i64::from(reward));
            expected["hero"] = json!(bat);
            append(&mut expected, bat, "empty");
            assert_eq!(save(&r), expected);
            r.follow("R L");
            assert_eq!(save(&r), expected);
        }
    }
}

#[test]
fn a_bat_defeat_needs_its_revision_a_rooted_approach_and_the_actual_empty_cell() {
    for (floor, bat, door) in [
        (43, loc(43, 9, 1), loc(43, 10, 2)),
        (46, loc(46, 8, 7), loc(46, 10, 8)),
    ] {
        let mut r = approach(floor);
        r.stats.health = 500;
        let before = save(&r);
        let mut historical = before.clone();
        historical["content"] = json!("tower-f01-f50-v46");
        assert_eq!(save(&load(historical.clone()).unwrap()), before);
        for slot in [before.clone(), historical] {
            let mut on_live = slot;
            on_live["hero"] = json!(bat);
            assert!(load(on_live).is_err(), "standing on live {bat:?}");
        }

        r.step(Left);
        let earned = save(&r);
        assert_eq!(r.hero, bat);
        assert_eq!(save(&load(earned.clone()).unwrap()), earned);
        let mut from_afar = earned.clone();
        from_afar["hero"] = before["hero"].clone();
        for tag in ["tower-f01-f50-v46", "tower-f01-f50-v45"] {
            let mut bad = from_afar.clone();
            bad["content"] = json!(tag);
            assert!(load(bad).is_err(), "historical defeat at {bat:?}");
        }
        let mut duplicate = earned.clone();
        append(&mut duplicate, bat, "empty");
        assert!(load(duplicate).is_err());
        let mut wrong = earned.clone();
        drop_delta(&mut wrong, bat);
        append(&mut wrong, bat, "revealed_wall");
        assert!(load(wrong).is_err());
        let mut no_hit = earned.clone();
        no_hit["stats"]["attack"] = json!(90);
        assert!(load(no_hit).is_err());
        let mut no_gate = earned;
        drop_delta(&mut no_gate, door);
        no_gate["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        assert!(load(no_gate).is_err(), "a refunded key is not a paid door");

        let mut elsewhere = save(&Run::new());
        append(&mut elsewhere, bat, "empty");
        assert!(load(elsewhere).is_err(), "no approach to the floor");
        if floor == 46 {
            let mut behind_live = before;
            behind_live["hero"] = json!(loc(46, 3, 7));
            for tag in [checkpoint::CONTENT, "tower-f01-f50-v46"] {
                behind_live["content"] = json!(tag);
                assert!(load(behind_live.clone()).is_err());
            }
            r.follow("L5");
            assert_eq!(r.hero, loc(46, 3, 7));
            let end = save(&r);
            assert_eq!(save(&load(end.clone()).unwrap()), end);
            let wallet = r.stats;
            assert!(
                matches!(r.step(Left),ActionResult::OpenedDoor{at,color:DoorColor::Yellow}
                if at==crate::game::wizard::north_room::SOUTH.at)
            );
            assert_eq!(
                (r.hero, r.stats),
                (
                    loc(46, 3, 7),
                    PlayerStats {
                        yellow_keys: wallet.yellow_keys - 1,
                        ..wallet
                    }
                )
            );
            assert_eq!(load(save(&r)).unwrap().hero, r.hero);
            r.follow("R7 U3");
            assert_eq!(r.hero, loc(45, 9, 10));
            assert_eq!(load(save(&r)).unwrap().hero, r.hero);
        }
    }
}
