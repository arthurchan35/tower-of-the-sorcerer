//! East/west loose keys are map pickups, separate from the two-High event.
use super::super::lower_magic_door::drop_delta;
use super::*;
use crate::game::tower::checkpoint::Checkpoint;

fn ground() -> Run {
    let mut r = earned();
    west(&mut r, true);
    wall(&mut r);
    r.step(Left);
    assert_eq!(
        (r.tower.down_flyer, r.hero, r.stats.blue_keys),
        (Some(Phase::Ground), event::EAST, 0)
    );
    r
}

#[test]
fn both_paid_pickup_orders_have_only_one_delta_per_key_and_no_free_refill() {
    for (east_first, route, direction) in [(true, "L2", Up), (false, "L U", Left)] {
        let mut r = ground();
        if !east_first {
            r.follow("R D3 L D L4 L3 U4 U R");
            assert_eq!((r.hero, r.stats.blue_keys), (event::WEST_KEY, 1));
            let mut old = save(&r);
            old["content"] = "tower-f01-f50-v22".into();
            r = load(old).unwrap();
            r.follow("D L D4 R3 R4 U R U3 L");
        }
        assert_eq!(r.hero, event::EAST);
        r.follow(route);
        let mut expected = save(&r);
        let initial = r.stats;
        assert!(
            matches!(r.step(direction), ActionResult::PickedUp { at, item: ItemKind::BlueKey } if at==event::EAST_KEY.at)
        );
        let after = PlayerStats {
            blue_keys: initial.blue_keys + 1,
            ..initial
        };
        assert_eq!((r.hero, r.stats), (event::EAST_KEY, after));
        append(&mut expected, event::EAST_KEY, "empty");
        expected["hero"] = json!(event::EAST_KEY);
        expected["stats"] = json!(after);
        assert_eq!(save(&r), expected);
        r = load(expected.clone()).unwrap();
        r.follow("D U R L");
        assert_eq!(save(&r), expected);
        r.follow("R D R2 D3 L D L4");
        if east_first {
            r.follow("L3 U4 U R");
            assert_eq!((r.hero, r.stats.blue_keys), (event::WEST_KEY, 2));
            restore(&mut r);
        } else {
            r.follow("D5");
            assert_eq!((r.hero, r.stats.blue_keys), (event::F42, 2));
        }
        assert_eq!(r.tower.down_flyer, Some(Phase::Ground));
        assert_eq!(
            r.tower.floor(41).get(event::DROP.at),
            Some(&Tile::Item(ItemKind::DownFlyer))
        );
    }
}

#[test]
fn a_real_west_refund_can_pay_east_after_an_optional_prior_floor_spend() {
    let mut r = west_key_junction();
    r.follow("D4 R3 U5 D7 L D2 L");
    assert_eq!((r.hero, r.stats.blue_keys), (loc(40, 3, 0), 0));
    r.follow("R U2 R U8 D4");
    assert!(matches!(
        r.step(Right),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    r.follow("L3 U4 U R D L L");
    assert_eq!(
        (r.hero, r.stats.blue_keys, r.tower.down_flyer),
        (event::WEST, 1, Some(Phase::Hidden))
    );
    restore(&mut r);
    r.follow("R D4 R3 R4 U R U3 L L");
    assert_eq!(
        (r.hero, r.stats.blue_keys, r.tower.down_flyer),
        (event::EAST, 0, Some(Phase::Ground))
    );
    r.follow("L2 U");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.blue_keys),
        (event::EAST_KEY, 3092, 836, 1)
    );
    restore(&mut r);
}

fn pinned_berth(live_app: bool) -> Run {
    let mut r = earned();
    west(&mut r, false);
    if !live_app {
        r.follow("R3 U D L3"); // Defeat the original east Apprentice; return to the junction.
    }
    r.stats.shield = Some(Shield::JadeShield);
    wall(&mut r);
    r.follow("L L U");
    assert_eq!(
        (r.hero, r.tower.down_flyer),
        (loc(41, 8, 10), Some(Phase::Pinned))
    );
    assert!(!r.tower.visited_f42);
    r
}

#[test]
fn pinned_key_reserves_the_real_spells_and_an_actual_stair_after_the_last_two_hp() {
    let map = Tower::bundled().unwrap();
    for live_app in [true, false] {
        for (south_open, both_guards) in [(false, true), (true, true), (false, false)] {
            let mut r = pinned_berth(live_app);
            // Synthetic boundary only: put real authored guards/door back into this
            // unit tower and pose exact HP. No historical save or dev input is claimed.
            for x in if both_guards { &[4, 6][..] } else { &[4][..] } {
                let s = loc(41, *x, 7);
                r.tower.set(s, *map.floor(41).get(s.at).unwrap());
            }
            if !south_open {
                let s = loc(41, 5, 2);
                r.tower.set(s, *map.floor(41).get(s.at).unwrap());
            }
            let north_half = !south_open && both_guards;
            let final_reserve = if north_half { 2 } else { 1 };
            let flat = 400 + if live_app { 200 } else { 0 };
            r.stats.health = flat + final_reserve - 1;
            let before = save(&r);
            assert!(matches!(
                r.step(Left),
                ActionResult::WizardRefused { hp_needed: 1 }
            ));
            assert_eq!(save(&r), before); // no payment, shift, pickup, move or HP loss
            r.stats.health += 1;
            assert!(matches!(
                r.step(Left),
                ActionResult::PickedUp {
                    item: ItemKind::BlueKey,
                    ..
                }
            ));
            assert_eq!(r.stats.health, flat + final_reserve - 200);
            assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_ok());
            let weak = PlayerStats {
                health: r.stats.health - 1,
                ..r.stats
            };
            assert!(Checkpoint::capture(&r.tower, r.hero, weak).is_err());
            r.follow("R D R2 D3 L D L4");
            assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), final_reserve));
            if south_open {
                r.follow("D5");
                assert_eq!(r.hero, event::F42);
            } else {
                r.step(Up);
                let guard_step = r.step(Up);
                if both_guards {
                    assert!(matches!(
                        guard_step,
                        ActionResult::GuardPulse { hp_lost: 1 }
                    ));
                } else {
                    assert!(matches!(guard_step, ActionResult::Moved { .. }));
                }
                r.follow("U3");
                assert_eq!(r.hero, event::F40);
            }
            assert_eq!(
                (r.stats.health, r.tower.down_flyer),
                (1, Some(Phase::Pinned))
            );
        }
    }
    let mut r = ground();
    r.stats.health = 1; // Isolate existing Sacred Shield immunity on its lawful route.
    r.follow("L U L");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (event::EAST_KEY, 1, 1)
    );
}

#[test]
fn east_requires_own_receipt_exact_phase_ordinary_berth_and_funded_gates() {
    let mut r = pinned_berth(true);
    let curb = save(&r);
    for rules in [
        TurnRules {
            invulnerable: true,
            no_clip: false,
        },
        TurnRules {
            invulnerable: false,
            no_clip: true,
        },
        TurnRules {
            invulnerable: true,
            no_clip: true,
        },
    ] {
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert_eq!(save(&r), curb);
    }
    r.stats.blue_keys = MAX_SAVED_STAT as u32;
    assert!(matches!(r.step(Left), ActionResult::KeyLimit));
    assert_eq!(r.hero, loc(41, 8, 10));
    r = load(curb.clone()).unwrap();
    for (x, y, d) in [(6, 10, Right), (7, 9, Up)] {
        r.hero = loc(41, x, y); // masonry or the live High, not an ordinary approach
        assert!(matches!(r.step(d), ActionResult::Bumped));
    }
    r = load(curb.clone()).unwrap();
    r.step(Left);
    assert_eq!(r.hero, event::EAST_KEY);
    let claim = save(&r);
    assert_eq!(save(&load(claim.clone()).unwrap()), claim);
    for header in ["tower-f01-f50-v22", "tower-f01-f50-v21", "tower-f01-f50-v6"] {
        let mut bad = claim.clone();
        bad["content"] = header.into();
        assert!(load(bad).is_err());
        let mut stand = curb.clone();
        stand["content"] = header.into();
        stand["hero"] = json!(event::EAST_KEY);
        assert!(load(stand).is_err());
    }
    for phase in [
        None,
        Some("hidden"),
        Some("hidden_shifted"),
        Some("exposed"),
        Some("exposed_shifted"),
    ] {
        let mut bad = claim.clone();
        bad["down_flyer"] = json!(phase);
        bad["hero"] = json!(event::NORTH); // pose is not a root (or an excuse to reject a fake receipt)
        assert!(load(bad).is_err());
    }
    for (x, y, currency) in [
        (4, 5, Some("blue_keys")),
        (6, 5, Some("blue_keys")),
        (2, 7, Some("yellow_keys")),
        (2, 6, None),
        (10, 7, Some("yellow_keys")),
        (10, 8, Some("yellow_keys")),
        (10, 9, Some("yellow_keys")),
    ] {
        let mut bad = claim.clone();
        drop_delta(&mut bad, loc(41, x, y));
        if let Some(currency) = currency {
            bad["stats"][currency] = json!(bad["stats"][currency].as_u64().unwrap() + 1);
        }
        assert!(load(bad).is_err(), "unpaid or blocked F41({x},{y})");
    }
    let mut bad = curb.clone();
    bad["hero"] = json!(event::EAST_KEY);
    assert!(load(bad).is_err());
    let mut bad = claim.clone();
    bad["stats"]["blue_keys"] = json!(r.stats.blue_keys + 1);
    assert!(load(bad).is_err());
    let mut bad = claim.clone();
    bad["stats"]["health"] = json!(400);
    assert!(load(bad).is_err());
    let mut bad = claim.clone();
    bad["stats"]["health"] = json!(401);
    assert!(load(bad).is_ok());
    let mut bad = claim.clone();
    drop_delta(&mut bad, event::EAST_KEY);
    append(&mut bad, event::EAST_KEY, "yellow_key");
    assert!(load(bad).is_err());
    let mut bad = claim;
    append(&mut bad, event::EAST_KEY, "empty");
    assert!(load(bad).is_err());
}
