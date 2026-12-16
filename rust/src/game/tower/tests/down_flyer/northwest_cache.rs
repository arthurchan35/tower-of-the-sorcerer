//! The inner door is one paid step after the ordinary West High. The bottle is another.
use super::super::lower_magic_door::drop_delta;
use super::*;
use crate::game::{
    down_flyer::northwest::{GATE, POTION},
    wizard,
};

fn outside(visited_south: bool) -> Run {
    let mut r = earned();
    west(&mut r, visited_south);
    r.follow("L3 U4 L");
    assert_eq!(r.hero, event::WEST);
    r
}

#[test]
fn living_west_and_solid_side_berths_do_not_open_the_door() {
    let mut r = earned();
    r.follow("D4 L3 U4");
    assert_eq!(r.hero, loc(41, 2, 9));
    assert!(r.tower.down_flyer.is_none());
    assert!(!event::northwest::may_touch(
        &r.tower,
        event::WEST,
        GATE,
        TurnRules::STANDARD
    ));
    for site in [loc(41, 0, 7), loc(41, 0, 8)] {
        assert_eq!(
            r.tower.floor(41).get(site.at),
            Some(&Tile::Door(DoorColor::Yellow))
        );
    }
    assert_eq!(r.tower.floor(41).get(loc(41, 1, 10).at), Some(&Tile::Wall));
    r = outside(false);
    for from in [loc(41, 0, 8), POTION] {
        assert!(!event::northwest::may_touch(
            &r.tower,
            from,
            GATE,
            TurnRules::STANDARD
        ));
    }
    for from in [loc(41, 1, 10), GATE] {
        assert!(!event::northwest::may_touch(
            &r.tower,
            from,
            POTION,
            TurnRules::STANDARD
        ));
    }
}

#[test]
fn pay_enter_then_pick_and_walk_back_to_the_real_north_root() {
    let mut r = outside(false);
    let before = save(&r);
    for version in ["tower-f01-f50-v31", "tower-f01-f50-v32"] {
        let mut old = before.clone();
        old["content"] = json!(version);
        assert_eq!(save(&load(old).unwrap()), before);
    }
    assert!(
        matches!(r.step(Left), ActionResult::OpenedDoor { at, color: DoorColor::Yellow } if at == GATE.at)
    );
    let mut paid = before.clone();
    append(&mut paid, GATE, "empty");
    paid["hero"] = json!(GATE);
    paid["stats"]["yellow_keys"] = json!(before["stats"]["yellow_keys"].as_u64().unwrap() - 1);
    assert_eq!(save(&r), paid);
    r = load(paid.clone()).unwrap();
    r.follow("R L");
    assert_eq!(save(&r), paid);
    let mut reverse = load(paid.clone()).unwrap();
    assert!(matches!(reverse.step(Down),ActionResult::OpenedDoor{at,..} if at==[0,8].into()));
    assert_eq!(
        reverse.tower.floor(41).get([0, 7].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    restore(&mut reverse);
    assert_eq!(save(&r), paid);
    assert!(
        matches!(r.step(Up), ActionResult::PickedUp{at,item: ItemKind::Potion(200)} if at==POTION.at)
    );
    let mut picked = paid;
    append(&mut picked, POTION, "empty");
    picked["hero"] = json!(POTION);
    picked["stats"]["health"] = json!(before["stats"]["health"].as_i64().unwrap() + 200);
    assert_eq!(save(&r), picked);
    r = load(picked.clone()).unwrap();
    r.follow("D U");
    assert_eq!(save(&r), picked);
    r.follow("D R2 D4 R3 U5");
    assert_eq!(r.hero, event::F40);
    restore(&mut r);
}

#[test]
fn no_key_assists_and_overflow_leave_the_exact_object_in_place() {
    let mut broke = outside(true);
    // Pay the existing three east-wing Yellows, then return without an extra loose key.
    broke.follow("R D4 R7 U R U3 D3 L D L7 U4 L");
    assert_eq!(broke.hero, event::WEST);
    let before = save(&broke);
    assert_eq!(broke.stats.yellow_keys, 0);
    assert!(matches!(
        broke.step(Left),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&broke), before);
    let mut r = outside(false);
    for (key, expected) in [(Left, GATE), (Up, POTION)] {
        let before = save(&r);
        for (no_clip, invulnerable) in [(true, false), (false, true), (true, true)] {
            assert!(matches!(
                r.step_with(
                    key,
                    TurnRules {
                        no_clip,
                        invulnerable
                    }
                ),
                ActionResult::Bumped
            ));
            assert_eq!(save(&r), before);
        }
        if expected == POTION {
            r.stats.health = MAX_SAVED_STAT - 199;
            let before_cap = save(&r);
            assert!(matches!(r.step(Up), ActionResult::SacredRoomLimit));
            assert_eq!(save(&r), before_cap);
            r.stats.health -= 1;
        }
        r.step(key);
        assert_eq!(r.hero, expected);
    }
    assert_eq!(r.stats.health, MAX_SAVED_STAT);
    restore(&mut r);
}

#[test]
fn each_step_reserves_the_one_live_center_half_before_credit() {
    for (paid_south, paired, sacred, minimum) in [
        (false, true, false, 2),
        (false, false, false, 1),
        (true, true, false, 1),
        (false, true, true, 1),
    ] {
        let mut r = outside(false);
        // Deliberately isolate marginal HP on the real map; these are not campaign receipts.
        r.stats.shield = sacred.then_some(Shield::SacredShield);
        let original = Tower::bundled().unwrap();
        for x in [4, 6] {
            let s = loc(41, x, 7);
            if paired || x == 6 {
                r.tower.set(s, *original.floor(41).get(s.at).unwrap());
            } else {
                r.tower.clear(s);
            }
        }
        for y in 2..=4 {
            let s = loc(41, 5, y);
            if paid_south {
                r.tower.clear(s);
            } else {
                r.tower.set(s, *original.floor(41).get(s.at).unwrap());
            }
        }
        for (target, key) in [(GATE, Left), (POTION, Up)] {
            assert_eq!(
                wizard::minimum_after(&r.tower, target, None),
                if sacred { 2 } else { minimum }
            );
            if minimum == 2 {
                r.stats.health = 1;
                let pose = r.hero;
                let wallet = r.stats;
                assert!(!wizard::can_retreat(&r.tower, target, &r.stats));
                assert!(matches!(
                    r.step(key),
                    ActionResult::WizardRefused { hp_needed: 1 }
                ));
                assert_eq!((r.hero, r.stats), (pose, wallet));
            }
            r.stats.health = minimum;
            assert!(wizard::can_retreat(&r.tower, target, &r.stats));
            r.step(key);
            assert_eq!(r.hero, target);
        }
        assert_eq!(r.stats.health, minimum + 200);
        r.stats.health = minimum; // Prove the return without spending the reward.
        r.follow("D R2 D4 R3");
        r.follow(if paid_south { "D5" } else { "U5" });
        assert_eq!(
            (r.hero, r.stats.health),
            (if paid_south { event::F42 } else { event::F40 }, 1)
        );
    }
}

#[test]
fn staged_restore_refuses_unearned_poses_wrong_revisions_and_backdated_payments() {
    let mut r = outside(false);
    let outside = save(&r);
    r.step(Left);
    let paid = save(&r);
    r.step(Up);
    let taken = save(&r);
    for site in [GATE, POTION] {
        let mut bare = outside.clone();
        bare["hero"] = json!(site);
        assert!(load(bare.clone()).is_err());
        for header in ["tower-f01-f50-v31", "tower-f01-f50-v32"] {
            bare["content"] = json!(header);
            assert!(load(bare.clone()).is_err());
            let mut old = taken.clone();
            old["content"] = json!(header);
            old["hero"] = json!(event::NORTH);
            assert!(load(old).is_err());
        }
        let mut dup = taken.clone();
        append(&mut dup, site, "empty");
        assert!(load(dup).is_err());
        let mut wrong = taken.clone();
        drop_delta(&mut wrong, site);
        append(&mut wrong, site, "wall");
        assert!(load(wrong).is_err());
    }
    let mut unpaid_pose = paid.clone();
    unpaid_pose["hero"] = json!(POTION);
    assert!(load(unpaid_pose).is_err());
    for (site, wallet) in [
        (GATE, Some("yellow_keys")),
        (loc(41, 4, 5), Some("blue_keys")),
        (loc(41, 2, 7), Some("yellow_keys")),
        (loc(41, 2, 6), None),
    ] {
        let mut lost = taken.clone();
        drop_delta(&mut lost, site);
        if let Some(key) = wallet {
            lost["stats"][key] = json!(lost["stats"][key].as_u64().unwrap() + 1);
        }
        lost["hero"] = json!(event::NORTH);
        assert!(load(lost).is_err(), "cannot fund own route via {site:?}");
    }
    let mut unearned = taken.clone();
    unearned["down_flyer"] = Value::Null;
    assert!(load(unearned).is_err());
    let mut wallet = paid;
    wallet["stats"]["yellow_keys"] = json!(outside["stats"]["yellow_keys"]);
    assert!(load(wallet).is_err());
}
