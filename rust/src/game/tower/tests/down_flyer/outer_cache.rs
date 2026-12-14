//! The three far southwest payments are independent of the inner room/Highs.
//! Build the real old F40 route first; only explicitly labeled boundary tests set stats.
use super::super::lower_magic_door::drop_delta;
use super::*;
use crate::game::magic_guard::{OUTER_CACHE as CACHE, OUTER_MOUTH as MOUTH};
use crate::game::{gauntlet, wizard};

fn mouth() -> Run {
    let mut r = earned();
    r.follow("D4 L5 D");
    assert_eq!((r.hero, r.stats.yellow_keys), (MOUTH, 4));
    assert!(!r.tower.visited_f42 && r.tower.down_flyer.is_none());
    r
}

#[test]
fn three_partial_payments_and_the_separate_potion_survive_cold_withdrawal() {
    let mut r = mouth();
    let initial = save(&r);
    let mut v28 = initial.clone();
    v28["content"] = json!("tower-f01-f50-v28");
    assert_eq!(save(&load(v28).unwrap()), initial);
    let mut expected = initial;
    let mut stats = r.stats;
    for (i, s) in CACHE.into_iter().enumerate() {
        if i < 3 {
            assert!(
                matches!(r.step(Down),ActionResult::OpenedDoor {at,color: DoorColor::Yellow} if at==s.at)
            );
            stats.yellow_keys -= 1;
        } else {
            assert!(
                matches!(r.step(Down),ActionResult::PickedUp {at,item:ItemKind::Potion(500)} if at==s.at)
            );
            stats.health += 500;
        }
        append(&mut expected, s, "empty");
        expected["hero"] = json!(s);
        expected["stats"] = json!(stats);
        assert_eq!(save(&r), expected);
        r = load(expected.clone()).unwrap();
        r.walk(Up, i + 1);
        assert_eq!((r.hero, r.stats), (MOUTH, stats));
        r.walk(Down, i + 1);
        assert_eq!(save(&r), expected);
    }
    // The south doors were never paid. Leave by the actual north stair instead.
    r.follow("U5 R5 U5");
    assert_eq!((r.hero, r.stats), (event::F40, stats));
    restore(&mut r);
}

#[test]
fn unassisted_roots_and_exactly_four_source_tiles() {
    let mut r = mouth();
    let before = save(&r);
    let wrong = [
        TurnRules {
            no_clip: true,
            ..TurnRules::STANDARD
        },
        TurnRules {
            invulnerable: true,
            ..TurnRules::STANDARD
        },
    ];
    for mode in wrong {
        assert!(matches!(r.step_with(Down, mode), ActionResult::Bumped));
    }
    assert_eq!(save(&r), before);
    for x in [0, 10] {
        for y in 0..=3 {
            let v = r.tower.floor(41).get([x, y].into()).unwrap();
            match (x, y) {
                (0, 0) => assert_eq!(v, &Tile::Item(ItemKind::Potion(500))),
                (0, _) => assert_eq!(v, &Tile::Door(DoorColor::Yellow)),
                (10, 0) => assert_eq!(v, &Tile::Blocker(Blocker::DormantItem(6))),
                _ => assert_eq!(v, &Tile::Blocker(Blocker::SealedGate(DoorColor::Yellow))),
            }
            assert_eq!(r.tower.floor(41).get([1, y].into()), Some(&Tile::Wall));
        }
    }
    for (s, orig) in [
        (loc(41, 5, 8), Tile::Wall),
        (gauntlet::CAPTAIN, Tile::Wall),
        (loc(41, 4, 5), Tile::Door(DoorColor::Blue)),
    ] {
        let mut blocked = load(before.clone()).unwrap();
        blocked.tower.set(s, orig);
        assert!(matches!(blocked.step(Down), ActionResult::Bumped));
    }
    r.follow("D3");
    let before = save(&r);
    for mode in wrong {
        assert!(matches!(r.step_with(Down, mode), ActionResult::Bumped));
    }
    assert_eq!(save(&r), before);
    r.stats.health = MAX_SAVED_STAT - 499; // Isolate the exact save cap.
    let h = r.stats;
    assert!(matches!(r.step(Down), ActionResult::SacredRoomLimit));
    assert_eq!((r.hero, r.stats), (CACHE[2], h));
    assert_eq!(
        r.tower.floor(41).get(CACHE[3].at),
        Some(&Tile::Item(ItemKind::Potion(500)))
    );
    r.stats.health -= 1;
    r.step(Down);
    assert_eq!(r.stats.health, MAX_SAVED_STAT);
}

#[test]
fn every_outer_position_shares_the_west_return_and_exact_north_exit_minimum() {
    let fresh = Tower::bundled().unwrap();
    for lower in [0, 1, 2, 3] {
        for (active_pair, unpaid_south) in
            [(true, true), (false, true), (true, false), (false, false)]
        {
            let mut r = mouth();
            r.stats.shield = None;
            // Synthetic geometry variants isolate the ward arithmetic, without
            // implying these independent party stats or door states were earned.
            for (bit, x) in [(1, 1), (2, 2)] {
                if lower & bit != 0 {
                    r.tower.clear(loc(41, x, 4));
                }
            }
            for x in [4, 6] {
                let guard = loc(41, x, 7);
                r.tower.set(guard, *fresh.floor(41).get(guard.at).unwrap());
            }
            if !active_pair {
                r.tower.clear(loc(41, 4, 7));
            }
            for y in 2..=4 {
                let s = loc(41, 5, y);
                r.tower.clear(s);
            }
            if unpaid_south {
                let s = loc(41, 5, 3);
                r.tower.set(s, *fresh.floor(41).get(s.at).unwrap());
            }
            let reserve =
                1 + if lower == 3 { 0 } else { 100 } + i32::from(active_pair && unpaid_south);
            assert_eq!(
                wizard::minimum_after(&r.tower, MOUTH, None),
                1 + if lower == 3 { 0 } else { 100 }
            );
            for s in CACHE {
                r.stats.health = reserve - 1;
                assert_eq!(wizard::minimum_after(&r.tower, s, None), reserve);
                assert!(!wizard::can_retreat(&r.tower, s, &r.stats));
                let prev = (r.hero, r.stats, r.tower.floor(41).get(s.at).copied());
                assert!(matches!(
                    r.step(Down),
                    ActionResult::WizardRefused { hp_needed: 1 }
                ));
                assert_eq!(
                    (r.hero, r.stats, r.tower.floor(41).get(s.at).copied()),
                    prev
                );
                r.stats.health = reserve;
                assert!(wizard::can_retreat(&r.tower, s, &r.stats));
                r.step(Down);
                assert_eq!(r.hero, s);
            }
        }
    }
    // At the 102 boundary the actual return loses the real 100, then the old
    // north half leaves exactly 1. The untouched potion cannot fund that path.
    let mut r = mouth();
    r.stats.shield = None;
    for (x, y) in [(4, 7), (6, 7), (5, 3)] {
        let at = loc(41, x, y);
        r.tower.set(at, *fresh.floor(41).get(at.at).unwrap());
    }
    r.stats.health = 102;
    r.follow("D U2 R5 U5");
    assert_eq!((r.hero, r.stats.health), (event::F40, 1));
}

#[test]
fn rooted_prefix_era_wallet_and_saved_pose_must_all_agree() {
    let mut r = mouth();
    r.follow("D4");
    let saved = save(&r);
    for (idx, s) in CACHE.into_iter().enumerate() {
        let mut v = saved.clone();
        drop_delta(&mut v, s);
        v["hero"] = json!(MOUTH);
        if idx < 3 {
            v["stats"]["yellow_keys"] = json!(2);
        }
        if idx < 3 {
            assert!(load(v).is_err(), "skipped door {idx}");
        } else {
            assert!(load(v).is_ok(), "three paid doors, untouched potion");
        }
    }
    for s in [MOUTH, CACHE[3]] {
        let mut old = saved.clone();
        old["hero"] = json!(s);
        old["content"] = json!("tower-f01-f50-v28");
        assert!(load(old).is_err());
    }
    let mut pose = save(&mouth());
    pose["hero"] = json!(CACHE[0]);
    assert!(load(pose).is_err());
    let mut free = saved.clone();
    free["stats"]["yellow_keys"] = json!(2);
    assert!(load(free).is_err());
    let mut shut = saved.clone();
    drop_delta(&mut shut, loc(41, 4, 5));
    shut["stats"]["blue_keys"] = json!(1);
    assert!(load(shut).is_err());
    let mut bogus = saved.clone();
    append(&mut bogus, loc(41, 1, 0), "empty");
    assert!(load(bogus).is_err());
}

#[test]
fn certified_south_detour_funds_the_same_physical_cache_without_a_new_root() {
    let mut r = earned();
    west(&mut r, true);
    wall(&mut r);
    r.follow("L R D3 L D L4 D3 D");
    assert!(page(&mut r, Stair::Down, TurnRules::STANDARD));
    r.follow("U D D U2");
    assert!(r.tower.has_down_flyer());
    assert!(page(&mut r, Stair::Up, TurnRules::STANDARD));
    r.step(Right);
    assert_eq!((r.hero, r.stats.yellow_keys), (event::SOUTH, 0));
    let south = save(&r);
    r.follow("U4 L5 D");
    let empty_wallet = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), empty_wallet);
    r = load(south).unwrap();
    assert!(page(&mut r, Stair::Down, TurnRules::STANDARD));
    r.follow("D9 R5 U L3 U L2 D L2 D");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(39, 2, 0), 1));
    r.follow("U R2 U R2 D R3 D R L4 U10");
    assert_eq!(r.hero, event::NORTH);
    assert!(page(&mut r, Stair::Up, TurnRules::STANDARD));
    r.follow("U R U5 R4 U3 L U R2 D L D3 L4 D5 L D R");
    assert_eq!(
        (r.hero, r.stats.yellow_keys, r.stats.blue_keys),
        (event::SOUTH, 5, 1)
    );
    r.follow("U4 L5 D D4");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (CACHE[3], 3592, 886, 2)
    );
    let v = save(&r);
    restore(&mut r);
    let mut bad = v.clone();
    bad["visited_f42"] = json!(false);
    assert!(load(bad).is_err());
    let mut bad = v;
    drop_delta(&mut bad, scepter::ITEM);
    assert!(load(bad).is_err());
    r.follow("U5 R5 D5");
    assert_eq!(r.hero, event::F42);
}
