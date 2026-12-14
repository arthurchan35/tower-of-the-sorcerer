//! The original northeast potion can be taken without triggering either High.
use super::super::lower_magic_door::drop_delta;
use super::*;
use crate::game::wizard;

const POT: Location = event::NORTHEAST_POTION;
fn berth() -> Run {
    let mut r = earned();
    r.follow("D4 R4 U R U3");
    assert_eq!(r.hero, loc(41, 10, 9));
    assert!(r.tower.down_flyer.is_none() && !r.tower.visited_f42);
    r
}

#[test]
fn before_either_high_the_separate_potion_round_trips_once() {
    let mut r = berth();
    let before = save(&r);
    let mut old = before.clone();
    old["content"] = json!("tower-f01-f50-v31");
    assert_eq!(save(&load(old).unwrap()), before);
    let mut expected = before.clone();
    append(&mut expected, POT, "empty");
    expected["hero"] = json!(POT);
    expected["stats"]["health"] = json!(r.stats.health + 200);
    assert!(
        matches!(r.step(Up), ActionResult::PickedUp { at, item: ItemKind::Potion(200) } if at == POT.at)
    );
    assert_eq!(save(&r), expected);
    r = load(expected.clone()).unwrap();
    r.follow("D U");
    assert_eq!(save(&r), expected);
    assert_eq!(
        r.tower.floor(41).get([0, 10].into()),
        Some(&Tile::Blocker(Blocker::DormantItem(5)))
    );
    r.follow("D4 L D L4 U5");
    assert_eq!(r.hero, event::F40);
    restore(&mut r);
}

#[test]
fn each_paid_gate_root_and_the_current_era_are_required() {
    let mut r = berth();
    let before = save(&r);
    for mode in [
        TurnRules {
            no_clip: true,
            ..TurnRules::STANDARD
        },
        TurnRules {
            invulnerable: true,
            ..TurnRules::STANDARD
        },
    ] {
        assert!(matches!(r.step_with(Up, mode), ActionResult::Bumped));
        assert_eq!(save(&r), before);
    }
    assert!(!event::may_take_potion(
        &r.tower,
        loc(41, 9, 10),
        TurnRules::STANDARD
    ));
    r.step(Up);
    let picked = save(&r);
    for gate in [
        loc(41, 6, 5),
        loc(41, 10, 7),
        loc(41, 10, 8),
        loc(41, 10, 9),
    ] {
        let mut v = picked.clone();
        v["hero"] = json!(event::NORTH);
        drop_delta(&mut v, gate);
        let key = if gate == loc(41, 6, 5) {
            "blue_keys"
        } else {
            "yellow_keys"
        };
        v["stats"][key] = json!(v["stats"][key].as_u64().unwrap() + 1);
        assert!(load(v).is_err(), "gate {gate:?}");
    }
    let mut old_receipt = picked.clone();
    old_receipt["content"] = json!("tower-f01-f50-v31");
    old_receipt["hero"] = json!(event::NORTH);
    assert!(load(old_receipt).is_err());
    let mut old_pose = before;
    old_pose["hero"] = json!(POT);
    assert!(load(old_pose.clone()).is_err());
    old_pose["content"] = json!("tower-f01-f50-v31");
    assert!(load(old_pose).is_err());
    let mut wrong = picked.clone();
    wrong["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|d| d["site"] == json!(POT))
        .unwrap()["value"] = json!("wall");
    assert!(load(wrong).is_err());
    let mut dup = picked;
    append(&mut dup, POT, "empty");
    assert!(load(dup).is_err());
}

#[test]
fn entry_and_pose_reserve_the_real_wards_without_spending_the_reward() {
    let fresh = Tower::bundled().unwrap();
    for (south_open, pair, minimum) in [(true, true, 201), (false, true, 202), (false, false, 201)]
    {
        let mut r = berth();
        // Isolate the exact integer boundaries using real authored caster/gate tiles.
        r.stats.shield = None;
        for s in [loc(41, 8, 6), loc(41, 4, 7), loc(41, 6, 7)] {
            r.tower.set(s, *fresh.floor(41).get(s.at).unwrap());
        }
        if !pair {
            r.tower.clear(loc(41, 4, 7));
        }
        for y in 2..=4 {
            r.tower.clear(loc(41, 5, y));
        }
        if !south_open {
            let s = loc(41, 5, 2);
            r.tower.set(s, *fresh.floor(41).get(s.at).unwrap());
        }
        assert_eq!(wizard::minimum_after(&r.tower, POT, None), minimum);
        r.stats.health = minimum - 1;
        assert!(!wizard::can_retreat(&r.tower, POT, &r.stats));
        let pre = r.stats;
        assert!(matches!(
            r.step(Up),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats), (loc(41, 10, 9), pre));
        r.stats.health = minimum;
        assert!(wizard::can_retreat(&r.tower, POT, &r.stats));
        r.step(Up);
        assert_eq!((r.hero, r.stats.health), (POT, minimum + 200));
        r.stats.health -= 200; // Prove the same return without any benefit from the bottle.
        r.follow("D4 L D L4");
        r.follow(if south_open { "D5" } else { "U5" });
        assert_eq!(
            (r.hero, r.stats.health),
            (if south_open { event::F42 } else { event::F40 }, 1)
        );
    }
    // Independently include the extra pulse only while the High is adjacent to OUTER.
    let mut r = berth();
    let s = event::EAST;
    r.tower.set(s, Tile::ConcealedEnemy(r.tower.down_high));
    let v = wizard::minimum_after(&r.tower, POT, None);
    r.tower.clear(s);
    assert_eq!(v - wizard::minimum_after(&r.tower, POT, None), 200);
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.health = 1;
    r.step(Up);
    assert_eq!((r.hero, r.stats.health), (POT, 201));
}

#[test]
fn overflow_refuses_the_whole_pickup() {
    let mut r = berth();
    r.stats.health = MAX_SAVED_STAT - 199;
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.stats.health -= 1;
    r.step(Up);
    assert_eq!((r.hero, r.stats.health), (POT, MAX_SAVED_STAT));
    restore(&mut r);
}
