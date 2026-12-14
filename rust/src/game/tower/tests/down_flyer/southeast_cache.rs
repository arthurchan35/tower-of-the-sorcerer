//! Start at the real F40 landing; isolate HP/cap boundaries only where labeled.
use super::super::lower_magic_door::drop_delta;
use super::*;
use crate::game::{
    down_flyer::southeast::{BAT, GATES, MOUTH, POTION, TARGETS},
    wizard,
};

fn berth(north: bool) -> (Run, Direction) {
    let mut r = earned();
    r.follow(if north { "D4 R4" } else { "D4 R3 D" });
    assert_eq!(r.hero, if north { loc(41, 9, 5) } else { loc(41, 8, 4) });
    assert!(r.tower.down_flyer.is_none() && !r.tower.visited_f42);
    (r, if north { Down } else { Right })
}

fn assisted(r: &mut Run, d: Direction) {
    let before = save(r);
    for (no_clip, invulnerable) in [(true, false), (false, true), (true, true)] {
        assert!(matches!(
            r.step_with(
                d,
                TurnRules {
                    no_clip,
                    invulnerable
                }
            ),
            ActionResult::Bumped
        ));
        assert_eq!(save(r), before);
    }
}

#[test]
fn both_paid_berths_lead_to_one_bat_and_three_independent_payments() {
    for north in [true, false] {
        let (mut r, dir) = berth(north);
        let baseline = save(&r);
        let mut old = baseline.clone();
        old["content"] = json!("tower-f01-f50-v34");
        assert_eq!(save(&load(old).unwrap()), baseline);
        if north {
            assert!(matches!(
                r.step(Right),
                ActionResult::BlockedBy {
                    blocker: Blocker::DormantEnemy(29)
                }
            ));
        } else {
            assert!(matches!(
                r.step(Left),
                ActionResult::BlockedBy {
                    blocker: Blocker::DormantEnemy(28)
                }
            ));
        }
        assert_eq!(save(&r), baseline);
        let wallet = r.stats;
        assisted(&mut r, dir);
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {
                    gold_gained: 50,
                    hp_lost: 0
                },
                ..
            }
        ));
        assert_eq!(
            (r.hero, r.stats.gold, r.stats.health),
            (BAT, wallet.gold + 50, wallet.health)
        );
        restore(&mut r);
        r.step(Right);
        assert_eq!(r.hero, MOUTH);
        let mouth = save(&r);
        assert!(matches!(
            r.step(Up),
            ActionResult::BlockedBy {
                blocker: Blocker::DormantEnemy(29)
            }
        ));
        assert_eq!(save(&r), mouth);
        for (i, s) in GATES.into_iter().enumerate() {
            assisted(&mut r, Down);
            assert!(
                matches!(r.step(Down),ActionResult::OpenedDoor {at,color:DoorColor::Yellow} if at == s.at)
            );
            assert_eq!(
                (r.hero, r.stats.yellow_keys, r.stats.health),
                (s, wallet.yellow_keys - (i + 1) as u32, wallet.health)
            );
            restore(&mut r);
            let paid = save(&r);
            r.walk(Up, i + 1);
            assert_eq!(r.hero, MOUTH);
            r.walk(Down, i + 1);
            assert_eq!(save(&r), paid);
        }
        assisted(&mut r, Down);
        assert!(
            matches!(r.step(Down),ActionResult::PickedUp{at,item:ItemKind::Potion(500)} if at==POTION.at)
        );
        let full = r.stats;
        assert_eq!(full.health, wallet.health + 500);
        restore(&mut r);
        r.follow("U D U4 L U L4 U5");
        assert_eq!((r.hero, r.stats), (event::F40, full));
        restore(&mut r);
    }
}

#[test]
fn defense_and_egress_must_cover_the_real_counter_one_cast_and_optional_last_half() {
    for (south, minimum) in [(true, 101), (false, 102)] {
        let (mut r, dir) = berth(true);
        let original = Tower::bundled().unwrap();
        for x in [4, 6] {
            let g = loc(41, x, 7);
            r.tower.set(g, *original.floor(41).get(g.at).unwrap());
        }
        if south {
            for y in 2..=4 {
                r.tower.clear(loc(41, 5, y));
            }
        } else {
            let gate = loc(41, 5, 3);
            r.tower.set(gate, *original.floor(41).get(gate.at).unwrap());
        }
        assert_eq!(wizard::minimum_after(&r.tower, BAT, Some(BAT.at)), minimum);
        r.stats.shield = None;
        r.stats.attack = 250;
        r.stats.defense = 251; // two real attacks, one 139 counter
        let start = r.hero;
        r.stats.health = minimum + 139 - 1;
        let before = r.stats;
        assert!(matches!(
            r.step(dir),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats), (start, before));
        r.stats.health += 1;
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { hp_lost: 139, .. },
                ..
            }
        ));
        assert_eq!(r.stats.health, minimum);
        for (target, d) in [
            (MOUTH, Right),
            (GATES[0], Down),
            (GATES[1], Down),
            (GATES[2], Down),
            (POTION, Down),
        ] {
            assert_eq!(wizard::minimum_after(&r.tower, target, None), minimum);
            r.stats.health = minimum - 1;
            let before = (r.hero, r.stats);
            assert!(matches!(
                r.step(d),
                ActionResult::WizardRefused { hp_needed: 1 }
            ));
            assert_eq!((r.hero, r.stats), before);
            r.stats.health = minimum;
            r.step(d);
            assert_eq!(r.hero, target);
        }
        assert_eq!(r.stats.health, minimum + 500);
        r.stats.health = minimum; // Do not spend the potion to demonstrate the bounded walk.
        r.follow("U4 L U L4");
        assert_eq!(r.stats.health, minimum - 100);
        r.follow(if south { "D5" } else { "U5" });
        assert_eq!(
            (r.hero, r.stats.health),
            (if south { event::F42 } else { event::F40 }, 1)
        );
    }
}

#[test]
fn caps_and_a_zero_yellow_purse_refuse_before_mutation() {
    for (coin, gold) in [(false, 50), (true, 100)] {
        let (mut r, dir) = berth(false);
        r.stats.has_lucky_coin = coin;
        r.stats.gold = MAX_SAVED_STAT - gold + 1;
        let before = (r.hero, r.stats);
        assert!(matches!(r.step(dir), ActionResult::CombatRewardLimit));
        assert_eq!((r.hero, r.stats), before);
        r.stats.gold -= 1;
        r.step(dir);
        assert_eq!((r.hero, r.stats.gold), (BAT, MAX_SAVED_STAT));
        r.follow("R D3");
        assert_eq!(r.hero, GATES[2]);
        r.stats.health = MAX_SAVED_STAT - 499;
        let before = (r.hero, r.stats);
        assert!(matches!(r.step(Down), ActionResult::SacredRoomLimit));
        assert_eq!((r.hero, r.stats), before);
        r.stats.health -= 1;
        r.step(Down);
        assert_eq!((r.hero, r.stats.health), (POTION, MAX_SAVED_STAT));
    }
    // A genuinely spent final Yellow on the existing Highs route; no fabricated refill.
    let mut r = earned();
    west(&mut r, true);
    wall(&mut r);
    r.step(Left);
    assert_eq!(r.tower.down_flyer, Some(Phase::Ground));
    r.follow("R D3 L D D R");
    assert_eq!((r.hero, r.stats.yellow_keys), (MOUTH, 0));
    let broke = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), broke);
    restore(&mut r);
    for (k, v) in [
        ("visited_f42", json!(false)),
        ("content", json!("tower-f01-f50-v34")),
    ] {
        let mut bad = broke.clone();
        bad[k] = v;
        assert!(load(bad).is_err());
    }
    r.follow("L U L4 D5");
    assert_eq!(r.hero, event::F42);
    restore(&mut r);
}

#[test]
fn saved_pose_and_each_receipt_need_the_real_blue_bat_and_unbroken_door_prefix() {
    let (mut r, dir) = berth(true);
    let start = save(&r);
    for site in TARGETS.into_iter().chain([MOUTH]) {
        for era in ["tower-f01-f50-v34", "tower-f01-f50-v35"] {
            let mut pose = start.clone();
            pose["content"] = json!(era);
            pose["hero"] = json!(site);
            assert!(load(pose).is_err());
        }
    }
    r.step(dir);
    r.follow("R D4");
    let full = save(&r);
    let mut distant = full.clone();
    distant["hero"] = json!(event::NORTH);
    assert!(load(distant.clone()).is_ok());
    for site in TARGETS.into_iter().chain([loc(41, 6, 5)]) {
        let mut bad = distant.clone();
        drop_delta(&mut bad, site);
        if GATES.contains(&site) || site == loc(41, 6, 5) {
            let key = if GATES.contains(&site) {
                "yellow_keys"
            } else {
                "blue_keys"
            };
            bad["stats"][key] = json!(bad["stats"][key].as_u64().unwrap() + 1);
        }
        assert_eq!(load(bad).is_ok(), site == POTION);
    }
    let mut old = distant.clone();
    old["content"] = json!("tower-f01-f50-v34");
    assert!(load(old).is_err());
    for site in TARGETS {
        let mut wrong = distant.clone();
        drop_delta(&mut wrong, site);
        append(&mut wrong, site, "wall");
        assert!(load(wrong).is_err());
        let mut dup = distant.clone();
        append(&mut dup, site, "empty");
        assert!(load(dup).is_err());
    }
    for invalid in [MOUTH, loc(41, 10, 5), loc(41, 7, 4)] {
        let mut bad = distant.clone();
        append(&mut bad, invalid, "empty");
        assert!(load(bad).is_err());
    }
    let mut bad = distant;
    bad["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(bad).is_err());
}
