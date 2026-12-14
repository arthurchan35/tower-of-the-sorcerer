use super::super::lower_magic_door::drop_delta;
use super::*;
use crate::game::{
    down_flyer::{
        inner_east::{self as room, GATE, GEM, KEYS, POTION, SLIME},
        southeast,
    },
    wizard,
};

fn outside() -> Run {
    let mut r = earned();
    r.follow("D4 R2");
    assert_eq!(r.hero, loc(41, 7, 5));
    r
}

#[test]
fn ordinary_guard_one_payment_and_individual_prizes_restore_in_both_orders() {
    for right in [false, true] {
        let mut r = outside();
        let before = r.stats;
        assert!(matches!(
            r.step(Down),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {
                    gold_gained: 40,
                    hp_lost: 0
                },
                ..
            }
        ));
        restore(&mut r);
        assert_eq!((r.hero, r.stats.yellow_keys), (SLIME, before.yellow_keys));
        assert!(matches!(
            r.step(Down),
            ActionResult::OpenedDoor {
                color: DoorColor::Yellow,
                ..
            }
        ));
        restore(&mut r);
        r.follow("D");
        assert_eq!(
            (r.hero, r.stats.yellow_keys),
            (loc(41, 7, 2), before.yellow_keys - 1)
        );
        for (d, at) in if right {
            [
                (Right, POTION),
                (Down, KEYS[1]),
                (Down, KEYS[2]),
                (Left, GEM),
                (Up, KEYS[0]),
            ]
        } else {
            [
                (Down, KEYS[0]),
                (Down, GEM),
                (Right, KEYS[2]),
                (Up, KEYS[1]),
                (Up, POTION),
            ]
        } {
            let old = save(&r);
            for rules in [
                TurnRules {
                    no_clip: true,
                    ..TurnRules::STANDARD
                },
                TurnRules {
                    invulnerable: true,
                    ..TurnRules::STANDARD
                },
            ] {
                assert!(matches!(r.step_with(d, rules), ActionResult::Bumped));
            }
            assert_eq!(save(&r), old);
            assert!(matches!(r.step(d), ActionResult::PickedUp { .. }));
            assert_eq!(r.hero, at);
            restore(&mut r);
        }
        r.follow(if right { "U4 L2 U5" } else { "L U3 L2 U5" });
        assert_eq!(r.hero, event::F40);
        assert_eq!(
            (
                r.stats.gold,
                r.stats.health,
                r.stats.defense,
                r.stats.yellow_keys
            ),
            (
                before.gold + 40,
                before.health + 200,
                before.defense + 3,
                before.yellow_keys + 2
            )
        );
        for at in southeast::BATS {
            assert!(matches!(r.tower.floor(41).get(at.at),Some(Tile::Enemy(e)) if e.id==29));
        }
    }
}

#[test]
fn actual_approach_and_old_wards_only_discount_when_the_elbow_exists() {
    let mut r = outside();
    r.stats.shield = None;
    let f = r.tower.floor(41);
    assert!(
        !crate::game::magic_guard::f41_pair(f) || (2..=4).all(|y| f.get([5, y].into()).is_none())
    );
    let min = |r: &Run, x, y| wizard::minimum_after(&r.tower, loc(41, x, y), None);
    r.follow("R D");
    assert_eq!(r.hero, loc(41, 8, 4));
    assert_eq!(min(&r, 8, 4), 101);
    let west = r.stats;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.health), (SLIME, west.health));
    // Slime cannot waive the more distant pulse through the still-solid Lower.
    assert_eq!(min(&r, 8, 4), 1);
    assert_eq!(min(&r, 9, 5), 101);
    assert_eq!(min(&r, 10, 6), 201);
    r.follow("R R");
    assert_eq!(r.hero, southeast::LOWER);
    assert_eq!(min(&r, 9, 5), 1);
    assert_eq!(min(&r, 9, 6), 1);
    // Upper remains live: north still owes exactly the (9,6) pulse.
    assert_eq!(min(&r, 10, 6), 101);
    r.follow("U R");
    assert_eq!(r.hero, southeast::UPPER);
    assert_eq!(min(&r, 10, 6), 1);
    r.follow("L D L L U");
    assert_eq!((r.hero, r.stats.health), (loc(41, 7, 5), west.health));
    r.step(Right);
    assert_eq!(r.stats.health, west.health - 100);
}

#[test]
fn admission_prices_only_a_real_counter_and_actual_last_half_not_the_potion() {
    for south in [false, true] {
        let mut r = outside();
        let orig = Tower::bundled().unwrap();
        for x in [4, 6] {
            let g = loc(41, x, 7);
            r.tower.set(g, *orig.floor(41).get(g.at).unwrap());
        }
        for y in 2..=4 {
            let g = loc(41, 5, y);
            if south {
                r.tower.clear(g)
            } else {
                r.tower.set(g, *orig.floor(41).get(g.at).unwrap())
            }
        }
        let need = if south { 1 } else { 2 };
        r.stats.shield = None;
        r.stats.defense = 250;
        r.stats.attack = 20;
        assert!(matches!(
            r.step(Down),
            ActionResult::Fought {
                outcome: CombatOutcome::Impossible,
                ..
            }
        ));
        r.stats.attack = 256;
        r.stats.health = 60;
        assert!(matches!(
            r.step(Down),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
                ..
            }
        ));
        if !south {
            r.stats.health = 61;
            assert!(matches!(
                r.step(Down),
                ActionResult::WizardRefused { hp_needed: 1 }
            ));
        }
        r.stats.health = 60 + need;
        r.step(Down);
        assert_eq!((r.hero, r.stats.health), (SLIME, need));
        for (d, at) in [(Down, GATE), (Down, loc(41, 7, 2)), (Right, POTION)] {
            r.stats.health = need - 1;
            let old = (r.hero, r.stats);
            assert!(matches!(
                r.step(d),
                ActionResult::WizardRefused { hp_needed: 1 }
            ));
            assert_eq!((r.hero, r.stats), old);
            r.stats.health = need;
            r.step(d);
            assert_eq!(r.hero, at);
        }
        r.stats.health = need;
        r.follow("L U3 L2");
        r.follow(if south { "D5" } else { "U5" });
        assert_eq!(
            (r.hero, r.stats.health),
            (if south { event::F42 } else { event::F40 }, 1)
        );
    }
}

#[test]
fn exact_caps_and_zero_yellow_block_before_any_reward_or_payment() {
    for (lucky, gold) in [(false, 40), (true, 80)] {
        let mut r = outside();
        r.stats.has_lucky_coin = lucky;
        r.stats.gold = MAX_SAVED_STAT - gold + 1;
        assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
        r.stats.gold -= 1;
        r.step(Down);
        assert_eq!((r.hero, r.stats.gold), (SLIME, MAX_SAVED_STAT));
        r.stats.yellow_keys = 0;
        r.step(Down);
        assert_eq!((r.hero, r.stats.yellow_keys), (SLIME, 0));
        r.stats.yellow_keys = 1;
        r.follow("D D");
        let here = r.hero;
        r.stats.health = MAX_SAVED_STAT - 199;
        assert!(matches!(r.step(Right), ActionResult::SacredRoomLimit));
        assert_eq!(r.hero, here);
        r.stats.health -= 1;
        r.step(Right);
        assert_eq!(r.stats.health, MAX_SAVED_STAT);
        r.stats.yellow_keys = MAX_SAVED_STAT as u32;
        assert!(matches!(r.step(Down), ActionResult::KeyLimit));
        r.stats.yellow_keys -= 1;
        r.step(Down);
        assert_eq!(r.stats.yellow_keys, MAX_SAVED_STAT as u32);
        r.stats.yellow_keys = 0;
        r.step(Down);
        r.stats.defense = MAX_SAVED_STAT - 2;
        assert!(matches!(r.step(Left), ActionResult::SacredRoomLimit));
        assert_eq!(r.hero, KEYS[2]);
        r.stats.defense -= 1;
        r.step(Left);
        assert_eq!((r.hero, r.stats.defense), (GEM, MAX_SAVED_STAT));
    }
}

#[test]
fn snapshots_require_the_entrance_then_an_actually_connected_pickup_order() {
    let mut r = outside();
    let base = save(&r);
    r.follow("D D D R D D L U");
    let mut full = save(&r);
    full["hero"] = json!(event::NORTH);
    assert!(load(full.clone()).is_ok());
    for at in [SLIME, GATE, loc(41, 6, 5)] {
        let mut missing = full.clone();
        drop_delta(&mut missing, at);
        if at != SLIME {
            let k = if at == GATE {
                "yellow_keys"
            } else {
                "blue_keys"
            };
            missing["stats"][k] = json!(missing["stats"][k].as_u64().unwrap() + 1);
        }
        assert!(load(missing).is_err());
    }
    let mut brace = full.clone();
    drop_delta(&mut brace, KEYS[0]);
    drop_delta(&mut brace, POTION);
    brace["stats"]["yellow_keys"] = json!(r.stats.yellow_keys - 1);
    assert!(load(brace).is_err());
    for at in [SLIME, GATE, GEM, POTION, KEYS[0], loc(41, 7, 2)] {
        let mut old = base.clone();
        old["content"] = json!("tower-f01-f50-v36");
        old["hero"] = json!(at);
        assert!(load(old).is_err());
        let mut receipt = full.clone();
        receipt["content"] = json!("tower-f01-f50-v36");
        assert!(load(receipt).is_err());
    }
    for (at, v) in [(GEM, "empty"), (loc(41, 7, 2), "empty"), (GEM, "wall")] {
        let mut bad = full.clone();
        if v == "wall" {
            drop_delta(&mut bad, at)
        }
        append(&mut bad, at, v);
        assert!(load(bad).is_err());
    }
    let mut wrong = full;
    wrong["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(wrong).is_err());
    assert!(!room::may_touch(
        &r.tower,
        loc(41, 6, 4),
        SLIME,
        TurnRules::STANDARD
    ));
}

#[test]
fn split_refuses_unvisited_south_even_with_a_paid_blue_and_remote_hero() {
    let mut r = earned();
    west(&mut r, true);
    wall(&mut r);
    r.step(Left);
    r.follow("R D3 L D L2 D");
    assert_eq!(r.hero, SLIME);
    let mut bad = save(&r);
    assert!(load(bad.clone()).is_ok());
    bad["visited_f42"] = json!(false);
    assert!(load(bad).is_err());
}

#[test]
fn isolated_saved_defense_floor_counts_the_connected_gem_once() {
    let mut r = outside();
    r.follow("D D D R D D L U U4 L2 U5");
    assert_eq!(r.hero, event::F40);
    let full = save(&r);
    let mut unclaimed = full.clone();
    drop_delta(&mut unclaimed, GEM);
    // The other four prizes are all still reachable from the right, independently of the gem.
    assert!(load(unclaimed.clone()).is_ok());
    let minimum = |mut v: Value| {
        let (mut lo, mut hi) = (0, r.stats.defense);
        while lo < hi {
            let mid = (lo + hi) / 2;
            v["stats"]["defense"] = json!(mid);
            if load(v.clone()).is_ok() {
                hi = mid
            } else {
                lo = mid + 1
            }
        }
        lo
    };
    assert_eq!(minimum(full), minimum(unclaimed) + 3);
}
