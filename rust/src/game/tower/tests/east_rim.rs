//! Play forward from real F42 supplies. Only explicitly marked HP boundaries
//! and malformed-slot tests inject state; no replay starts inside a sealed room.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::CombatOutcome::PlayerWins;
use serde_json::{Value, json};
use std::sync::OnceLock;

fn mouth() -> Run {
    static OLD: OnceLock<Value> = OnceLock::new();
    load(
        OLD.get_or_init(|| {
            let mut r = super::north_black_knight::approach();
            r.follow("L5 D2 R2 D2 L2 D2 R2 L2 U2 R2 U2 L2 U2 R2 U3 L2 U");
            assert_eq!(r.hero, loc(43, 0, 9));
            r.follow("R U R9 D3");
            assert_eq!(r.hero, loc(43, 10, 7));
            assert!(r.stats.yellow_keys >= 2);
            let mut v = save(&r);
            v["content"] = json!("tower-f01-f49-v11");
            v
        })
        .clone(),
    )
    .unwrap()
}

#[test]
fn paid_rim_returns_a_yellow_or_trades_it_for_the_actual_ground_blue() {
    let mut r = mouth();
    let before = r.stats;
    let mut expected = save(&r);
    assert_eq!(expected["schema"], 1);
    assert_eq!(expected["content"], "tower-f01-f49-v12");
    for (route, x, y, health, yellow, blue) in [
        ("D", 10, 6, 0, -1, 0),
        ("D2", 10, 4, 200, -1, 0),
        ("D L", 9, 3, 200, 0, 0),
        ("R U4", 10, 7, 200, 0, 0),
        ("D5", 10, 2, 200, -1, 0),
        ("D2", 10, 0, 200, -1, 1),
        ("U D U7", 10, 7, 200, -1, 1),
    ] {
        r.follow(route);
        let site = loc(43, x, y);
        if (x, y) != (10, 7) {
            append(&mut expected, site, "empty");
        }
        expected["hero"] = json!(site);
        expected["stats"]["health"] = json!(before.health + health);
        expected["stats"]["yellow_keys"] = json!(before.yellow_keys as i32 + yellow);
        expected["stats"]["blue_keys"] = json!(before.blue_keys + blue);
        assert_eq!(save(&r), expected, "{route}");
        restore(&mut r);
        assert_eq!(
            save(&r),
            expected,
            "reload replays no pickup, pulse or charge"
        );
    }
}

#[test]
fn alternate_routes_need_not_take_the_potion_or_refund() {
    for (route, untreated, health, yellow) in [
        // Spend two carried keys without visiting the loose Yellow.
        ("D7", [9, 3], 200, -2),
        // Bypass the potion via one live ward; pay with the loose Yellow.
        ("D2 L D2 R D3", [10, 4], -100, -1),
    ] {
        let mut r = mouth();
        let before = r.stats;
        r.follow(route);
        assert_eq!(r.hero, loc(43, 10, 0));
        assert_eq!(
            r.stats,
            PlayerStats {
                health: before.health + health,
                yellow_keys: (before.yellow_keys as i32 + yellow) as u32,
                blue_keys: before.blue_keys + 1,
                ..before
            }
        );
        restore(&mut r);
        assert!(matches!(
            r.tower.floor(43).get(untreated.into()),
            Some(Tile::Item(_))
        ));
    }
}

#[test]
fn each_cardinal_ward_has_a_free_exit_and_disappears_only_with_its_apprentice() {
    for (setup, entry, back) in [
        ("D2 L", Left, Right),
        ("D3", Left, Right),
        ("D4 L", Left, Right),
    ] {
        let mut r = mouth();
        r.follow(setup);
        let start = r.hero;
        r.stats.health = 100; // exact synthetic HP boundary over an ordinary route
        let refusal = save(&r);
        assert!(matches!(
            r.step(entry),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!(save(&r), refusal);
        r.stats.health = 101;
        assert!(matches!(
            r.step(entry),
            ActionResult::WizardPulse { hp_lost: 100 }
        ));
        assert_eq!(r.stats.health, 1);
        restore(&mut r);
        assert_eq!(r.stats.health, 1);
        assert!(matches!(r.step(back), ActionResult::Moved { .. }));
        assert_eq!((r.hero, r.stats.health), (start, 1));
    }
    let mut r = mouth();
    r.follow("D4 L L"); // exactly one south pulse; neither key gates the fight
    // Native Jade + equipment boundary, without changing the authored enemy.
    r.stats.health = 64;
    r.stats.attack = 242;
    r.stats.defense = 307;
    let before = r.stats;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: PlayerWins {
                hp_lost: 63,
                gold_gained: 80
            },
            opened_gate: None,
            dialogue: None,
            ..
        }
    ));
    restore(&mut r);
    assert!(matches!(r.step(Right), ActionResult::Moved { .. }));
    r.follow("U L D D R");
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(43, 9, 3),
            PlayerStats {
                health: 1,
                gold: before.gold + 80,
                ..before
            }
        )
    );
}

#[test]
fn revision_rooted_gates_and_both_wallets_must_agree() {
    let mut r = mouth();
    let top = save(&r);
    for (x, y) in [(10, 6), (10, 2)]
        .into_iter()
        .chain((8..=10).flat_map(|x| [0, 1, 3, 4, 5].map(|y| (x, y))))
    {
        let site = loc(43, x, y);
        let mut old = top.clone();
        old["content"] = json!("tower-f01-f49-v11");
        let mut pose = old.clone();
        pose["hero"] = json!(site);
        append(&mut old, site, "empty");
        for forged in [pose, old] {
            assert!(
                load(forged)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("F43 east rim was sealed")
            );
        }
    }
    r.follow("D4 L R D3");
    let complete = save(&r);
    for gate in [loc(43, 10, 6), loc(43, 10, 2), loc(43, 7, 10)] {
        let mut v = complete.clone();
        drop_delta(&mut v, gate);
        v["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        assert!(load(v).is_err(), "a reconciled wallet cannot open {gate:?}");
    }
    for counter in ["yellow_keys", "blue_keys"] {
        let mut v = complete.clone();
        v["stats"][counter] = json!(v["stats"][counter].as_u64().unwrap() + 1);
        assert!(load(v).is_err(), "{counter}");
    }
    let mut v = complete.clone();
    drop_delta(&mut v, loc(43, 10, 4));
    drop_delta(&mut v, loc(43, 9, 3));
    v["stats"]["yellow_keys"] = json!(r.stats.yellow_keys - 1);
    assert!(
        load(v).is_err(),
        "cannot pass through two still-present pickups"
    );
    let mut v = complete;
    drop_delta(&mut v, loc(43, 10, 0));
    v["stats"]["blue_keys"] = json!(r.stats.blue_keys - 1);
    assert!(load(v).is_err(), "cannot stand on an unclaimed Blue");
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_waive_a_gate_or_open_the_west_room_or_sleeping_bat() {
    let mut r = mouth();
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    r.stats.yellow_keys = 0; // zero-key boundary only
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(r.hero, loc(43, 10, 7));
    r = mouth();
    r.follow("D2 L2");
    let before = save(&r);
    assert!(matches!(
        r.step_with(Left, dev),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    assert!(matches!(r.step_with(Up, dev), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    r.follow("R2 D5 L2 U");
    let before = save(&r);
    assert!(matches!(
        r.step_with(Right, dev),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantEnemy(29)
        }
    ));
    assert!(matches!(
        r.step_with(Left, dev),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    assert_eq!(save(&r), before);
}
