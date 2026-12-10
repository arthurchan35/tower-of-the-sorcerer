//! Replay normal inputs from the existing native F47 checkpoint through
//! the F44 Shield and the Quake treasury. No fabricated positive inventory.
use super::{
    checkpoints::restore,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    clock::{self, Mirror},
    flyer,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

const ROUTE: &str = "L D3 R D2 L D2 R D L4 U L2 D L3 U2";
const BANK: &str = "D3 L2 D3 R3 U R2 D R4 D";

fn funded() -> Run {
    static V: OnceLock<Value> = OnceLock::new();
    load(
        V.get_or_init(|| {
            let mut r = super::sacred_shield::berth();
            flyer::cast(&mut r.tower, &mut r.hero, &r.stats, TurnRules::STANDARD).unwrap();
            r.follow(
                "D9 R3 U R2 L U3 L R2 L U D5 L5 U9 L U9 R2 D3 R3 D6 U9 D9 R5 U4 R U2 L U4 R L9",
            );
            assert_eq!(
                (r.hero, r.stats.health, r.stats.defense),
                (loc(37, 1, 10), 2392, 532)
            );
            r.follow("D8 R3 U L2 U3 R U R R D5 R2 L2 U7 L4 U L R9");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.defense,
                    r.stats.gold,
                    r.stats.yellow_keys,
                    r.stats.blue_keys,
                    r.stats.red_keys
                ),
                (clock::ENTRY, 3092, 601, 535, 421, 8, 2, 1)
            );
            let mut v = save(&r);
            v.as_object_mut().unwrap().remove("visited_f42"); // Not recorded by this historical release.
            v["content"] = "tower-f01-f50-v3".into();
            v
        })
        .clone(),
    )
    .unwrap()
}

pub(super) fn entrance() -> Run {
    let mut r = funded();
    let before = r.stats;
    r.follow(ROUTE);
    assert_eq!(
        (r.hero, r.stats),
        (
            clock::BLUE,
            PlayerStats {
                defense: 538,
                gold: 576,
                yellow_keys: 6,
                blue_keys: 1,
                ..before
            }
        )
    );
    assert!(r.tower.clock.is_none());
    restore(&mut r);
    r
}
fn reflect(r: &mut Run, rules: TurnRules) -> bool {
    clock::reflect(&mut r.tower, &mut r.hero, rules)
}

#[test]
fn both_orders_open_seven_free_leave_a_ground_item_and_bank_the_same_charge() {
    let mut same_slot = None;
    for (first, second, paid, bit) in [
        ("U R U5 R", "D R2 D", "L2", 2),
        ("U R3 U3 R", "U L2 U", "D2", 32),
    ] {
        let mut r = entrance();
        r.follow(first);
        assert_eq!(save(&r)["clock"], json!({"paid":bit}));
        assert_eq!(r.stats.yellow_keys, 5);
        restore(&mut r);
        r.follow(second);
        let ground = save(&r);
        assert_eq!(ground["clock"], json!({"paid":34,"mirror":"ground"}));
        assert!(
            !ground["cells"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| clock::owns(serde_json::from_value(d["site"].clone()).unwrap()))
        );
        assert_eq!(r.stats.yellow_keys, 4);
        restore(&mut r);
        for site in clock::FACE {
            let expected = (site == clock::DROP).then_some(Tile::Item(ItemKind::Mirror));
            assert_eq!(r.tower.floor(39).get(site.at), expected.as_ref());
        }
        r.follow(paid);
        assert_eq!(r.hero, clock::DROP);
        let held = save(&r);
        assert_eq!(held["clock"], json!({"paid":34,"mirror":"held"}));
        if let Some(previous) = same_slot.replace(held.clone()) {
            assert_eq!(held, previous);
        }
        restore(&mut r);
        assert!(!reflect(&mut r, TurnRules::STANDARD));
        assert_eq!(save(&r), held);
        r.follow(BANK);
        assert_eq!(
            (r.hero, r.stats.yellow_keys, r.stats.blue_keys),
            (loc(40, 9, 0), 4, 1)
        );
        let carried = save(&r);
        assert!(!reflect(&mut r, TurnRules::STANDARD));
        assert_eq!(save(&r), carried);
        restore(&mut r);
        assert!(r.tower.has_mirror());
        let mut r = load(held).unwrap();
        r.follow("D3 L2");
        let mut after = save(&r);
        assert!(reflect(&mut r, TurnRules::STANDARD));
        after["hero"] = json!(loc(39, 9, 6));
        after["clock"]["mirror"] = "spent".into();
        assert_eq!(save(&r), after);
        restore(&mut r);
        assert!(!reflect(&mut r, TurnRules::STANDARD));
        assert_eq!(save(&r), after);
    }
}

#[test]
fn a_real_wrong_payment_blocks_the_reward_even_after_both_hands_and_a_cold_return() {
    let mut r = entrance();
    r.follow("U2 D2 U R U5 R D R2 D");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(39, 5, 7), 3));
    let wrong = save(&r);
    assert_eq!(wrong["clock"], json!({"paid":98}));
    restore(&mut r);
    assert!(matches!(
        r.tower.floor(39).get(clock::DROP.at),
        Some(Tile::Door(DoorColor::Yellow))
    ));
    r.follow("L D3 L3 D");
    assert_eq!((r.hero, r.stats.yellow_keys), (clock::BLUE, 3));
    restore(&mut r);
    assert!(r.tower.clock.unwrap().mirror.is_none());
}

#[test]
fn saves_reject_old_era_impossible_phases_free_deltas_unfunded_or_unrooted_entries() {
    let mut r = entrance();
    let blue = save(&r);
    let mut old = blue.clone();
    old["content"] = "tower-f01-f50-v3".into();
    assert!(load(old).is_err());
    r.follow("U R U5 R D R2 D");
    let solved = save(&r);
    for fake in [
        json!({"paid":0}),
        json!({"paid":512}),
        json!({"paid":34}),
        json!({"paid":0,"mirror":"held"}),
        json!({"paid":98,"mirror":"spent"}),
        json!({"paid":2,"mirror":"ground"}),
        json!({"paid":34,"mirror":"other"}),
    ] {
        let mut v = solved.clone();
        v["clock"] = fake;
        assert!(load(v).is_err());
    }
    let mut v = solved.clone();
    v["hero"] = json!(clock::DROP);
    assert!(load(v).is_err(), "cannot stand on the uncollected Mirror");
    for (site, wallet) in [
        (clock::BLUE, "blue_keys"),
        (loc(39, 7, 1), "yellow_keys"),
        (loc(39, 3, 1), "yellow_keys"),
    ] {
        let mut v = solved.clone();
        drop_delta(&mut v, site);
        v["stats"][wallet] = (v["stats"][wallet].as_u64().unwrap() + 1).into();
        assert!(
            load(v).is_err(),
            "refund cannot substitute for the actual approach"
        );
    }
    for site in clock::FACE {
        let mut v = solved.clone();
        append(&mut v, site, "empty");
        assert!(load(v).is_err(), "free cell is not a separate receipt");
    }
    for y in [0, 3, 5, 8, 11] {
        let mut v = solved.clone();
        v["stats"]["yellow_keys"] = y.into();
        assert!(load(v).is_err());
    }
    let mut v = solved.clone();
    v["content"] = "tower-f01-f50-v3".into();
    assert!(load(v).is_err());
    for site in [loc(39, 5, 1), loc(39, 7, 3)] {
        let mut v = solved.clone();
        append(&mut v, site, "empty");
        assert!(load(v).is_err());
    }
    let mut v = solved.clone();
    drop_delta(&mut v, loc(39, 6, 2));
    assert!(
        load(v).is_err(),
        "restored Knight blocks the only cleared crossing"
    );
}

#[test]
fn insufficient_key_and_stale_ground_never_mutate_anything() {
    let mut r = entrance();
    r.follow("U R U5");
    r.stats.yellow_keys = 0; // boundary-only fixture, not positive route evidence
    let original = r.stats;
    assert!(matches!(
        r.step(Right),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(r.stats, original);
    assert!(r.tower.clock.is_none());
    let mut r = entrance();
    r.follow("U R U5 R D R2 D L2 D");
    r.tower.set(clock::DROP, Tile::Item(ItemKind::Mirror)); // stale sprite/board cannot duplicate it
    let old = r.stats;
    let at = r.hero;
    assert!(matches!(r.step(Up), ActionResult::Bumped));
    assert_eq!(
        (r.hero, r.stats, r.tower.clock.unwrap().mirror),
        (at, old, Some(Mirror::Held))
    );
}

#[cfg(feature = "dev-tools")]
#[test]
fn powers_block_entry_payment_pickup_and_use_without_side_effects() {
    for rules in [
        TurnRules {
            no_clip: true,
            invulnerable: false,
        },
        TurnRules {
            no_clip: false,
            invulnerable: true,
        },
    ] {
        let mut r = funded();
        r.follow("L D3 R D2 L D2 R D L4 U L2 D L3 U");
        let prev = save(&r);
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert_eq!(save(&r), prev);
        r.step(Up);
        r.follow("U R U5");
        let prev = save(&r);
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!(save(&r), prev);
        r.follow("R D R2 D L");
        let prev = save(&r);
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert_eq!(save(&r), prev);
        r.follow("L D3 L2");
        let prev = save(&r);
        assert!(!reflect(&mut r, rules));
        assert_eq!(save(&r), prev);
    }
}

#[test]
fn each_of_the_nine_authored_doors_can_be_the_first_real_payment() {
    let blue = save(&entrance());
    for (i, route) in [
        "U R U5 L",
        "U R U5 R",
        "U R3 U5 R",
        "U R U3 L",
        "U R U3 R",
        "U R3 U3 R",
        "U2",
        "U R2 U",
        "U R4 U",
    ]
    .into_iter()
    .enumerate()
    {
        let mut r = load(blue.clone()).unwrap();
        r.follow(route);
        assert_eq!((r.hero, r.stats.yellow_keys), (clock::FACE[i], 5));
        let partial = save(&r);
        assert_eq!(partial["clock"], json!({"paid":1u16<<i}));
        let r = load(partial).unwrap();
        for (j, d) in clock::FACE.into_iter().enumerate() {
            assert_eq!(
                r.tower.floor(39).get(d.at).copied(),
                (i != j).then_some(Tile::Door(DoorColor::Yellow))
            );
        }
    }
}

#[test]
fn reflection_requires_an_empty_retreat_on_both_ends_and_an_actual_move() {
    let mut r = entrance();
    r.follow("U R U5 R D R2 D L2");
    let stats = r.stats;
    // Focused origins; the native positive route separately proves ordinary placement.
    for (x, y) in [(5, 5), (0, 10), (2, 1), (2, 5), (8, 10), (5, 9)] {
        r.hero = loc(39, x, y);
        assert!(r.tower.clock_ground(r.hero));
        assert!(
            !reflect(&mut r, TurnRules::STANDARD),
            "must not consume at {x},{y}"
        );
        assert_eq!(
            (r.hero, r.stats, r.tower.has_mirror()),
            (loc(39, x, y), stats, true)
        );
    }
    let island = loc(39, 2, 6);
    for dir in [Left, Right, Up, Down] {
        r.tower.set(
            Location {
                at: island.at.step(dir),
                ..island
            },
            Tile::Wall,
        );
    }
    r.hero = loc(39, 8, 4); // target is clear but now cut off
    assert!(r.tower.clock_ground(r.hero));
    assert!(r.tower.floor(39).get(island.at).is_none());
    assert!(!r.tower.clock_ground(island));
    assert!(!reflect(&mut r, TurnRules::STANDARD));
    r.hero = island; // a phased origin cannot reach the ordinary eastern corridor
    assert!(!reflect(&mut r, TurnRules::STANDARD));
    assert!(r.tower.has_mirror());
}
