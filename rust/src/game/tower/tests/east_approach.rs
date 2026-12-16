//! Replay the native supply itinerary, not a hero with injected late-game stats.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, pickaxe_cache, story::StoryBeat::LateBlueKeyOffer};
use serde_json::{Value, json};
use std::sync::OnceLock;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum CacheRoute {
    CarryBomb,
    LeaveBomb,
    Skip,
    SpendSpareKeys,
    SaveBlueForF48,
    FundStairApproach,
    FundNorthShortcut,
    FundF49Red,
    FundF49Highs,
    CarryToJade,
}
use CacheRoute::*;

pub(super) fn entrance(route: CacheRoute) -> Run {
    itinerary(route, Stop::F47)
}

/// Stop the existing late-game supply itinerary on its first F43 landing,
/// before either route has spent a key or changed a tile on this floor.
pub(super) fn first_f43_funded() -> Run {
    itinerary(FundF49Highs, Stop::F43)
}

pub(super) fn first_f46() -> Run {
    itinerary(CarryBomb, Stop::F46)
}
#[derive(Clone, Copy, PartialEq)]
enum Stop {
    F43,
    F46,
    F47,
}
fn itinerary(route: CacheRoute, stop: Stop) -> Run {
    static FIRST_F43: OnceLock<Value> = OnceLock::new();
    static FUNDED: OnceLock<Value> = OnceLock::new();
    static NO_YELLOW: OnceLock<Value> = OnceLock::new();
    static NO_BOMB: OnceLock<Value> = OnceLock::new();
    static TIGHT: OnceLock<Value> = OnceLock::new();
    static ONE_BLUE: OnceLock<Value> = OnceLock::new();
    static STAIR: OnceLock<Value> = OnceLock::new();
    static SHORTCUT: OnceLock<Value> = OnceLock::new();
    static RED: OnceLock<Value> = OnceLock::new();
    static HIGHS: OnceLock<Value> = OnceLock::new();
    static JADE: OnceLock<Value> = OnceLock::new();
    let jade = route == CarryToJade;
    let highs = route == FundF49Highs || jade;
    let red = route == FundF49Red || highs;
    let shortcut = route == FundNorthShortcut || red;
    let strong = route == FundStairApproach || shortcut;
    let tight = route == SpendSpareKeys;
    let spare = route == SaveBlueForF48 || strong;
    static FIRST_F46: OnceLock<Value> = OnceLock::new();
    let cache = if stop == Stop::F46 {
        &FIRST_F46
    } else if stop == Stop::F43 {
        &FIRST_F43
    } else {
        match route {
            CarryBomb => &FUNDED,
            LeaveBomb => &NO_BOMB,
            Skip => &NO_YELLOW,
            SpendSpareKeys => &TIGHT,
            SaveBlueForF48 => &ONE_BLUE,
            FundStairApproach => &STAIR,
            FundNorthShortcut => &SHORTCUT,
            FundF49Red => &RED,
            FundF49Highs => &HIGHS,
            CarryToJade => &JADE,
        }
    };
    let slot = cache.get_or_init(|| {
        let mut r = super::final_gauntlet::at_upstairs();
        // Before crossing F41's Guards, buy the F39 keys and visit the F34,
        // F32 and F31 reserves. The optional F40 treasury costs one blue.
        r.follow("D9 R5 U4 R U2 L U3");
        assert!(matches!(r.step(Left), ActionResult::Dialogue(LateBlueKeyOffer)));
        r.confirm(LateBlueKeyOffer).unwrap();
        if shortcut {
            r.follow("R U L9"); // Keep the F40 treasury's blue for the F48 shortcut.
        } else {
            r.follow("D3 R D2 L D4 R L9 U2 R D2 R9 U4 R U2 L U2 R U2 L9");
        }
        r.follow("D L D8 R D R9 L D L4 U10 R5 L5 D L4 D9 R2 U2 R3 D2 R5 D L U L4");
        r.follow("L3 D L2 R2 U R3 L3 U L U7 R4 U D R4 U L R2 D L10 U R9 L U L4 D2 R2 D5 R3 U L");
        r.follow("D L2 U5 L2 D8 L U4 R5 U4 L U D R D4 L5 D4");
        assert_eq!((r.hero, r.stats.health), (loc(31,5,1), if shortcut { 2429 } else { 2833 }));
        // Return to F15 through the already cleared floors, defeat the Octopus,
        // and collect the earlier F15/F14/F9/F6 supply pockets on the way back.
        r.follow("U9 D9 U9 L4 D L D9 R9 L8 U L U L D4 L10 U5 D4 U9 D9");
        r.follow("U4 R2 U2 L4 D D R2 D2 L4 U L U6 R U R3 D R2 U R4 D4 U4 L4 D L U L D6 R D3 U9");
        r.follow("R U R4 D3 L2 D7 L2 U L U3 U2 U3 L U L4 R4 D R D9 U2 R5 U3 L4 U4 L2 R2 D4 R4 D3 L2 D2 R2 D");
        r.follow("L9 R9 U L5 D2 L D L2 U3 L2 D3 R D R9 L U2 L D2 L2 U6 L U4 L U L4 D4 R10 D5");
        r.follow("U2 L2 D3 L");
        if strong {
            // From the same mature F6 run, collect the remaining ordinary F3–6
            // supplies before the F41 half. Return to the exact departure tile.
            r.follow("R U3 L3 U2 L5 U5 D R3 D2 L3 D R D3 L R2 L U3 L U R3 U2 U2 R2 D10 L5");
            r.follow("U4 R2 U R7 U3 L R2 L D3 L7 D L2 D4 U3 R7 D3 L R2 L U3 R3 D4");
            r.follow("L2 U6 D3 R3 U D L3 U3 L7 D3 R D L U4 U4 R D L D3");
            if shortcut {
                // Three F2 yellow keys and the still-unclaimed F1 gems/potion
                // fund the climb without paying the optional F40 treasury.
                r.follow("R4 D6 L4 U3 R3 D R2 U3 L3 U R D R2 D3 L2 U L3 U6");
                r.follow("R9 D7 L6 U2 R4 U3 L2 D R");
                if red {
                    // F1 western +600 HP, then the southeast +500 potion.
                    r.follow("R D2 L4 U3 L4 R D3 L R D4 L D U R R D U L U7 R3 D5 R5 D3 U3 R U7 L10");
                } else {
                    r.follow("R D2 L4 D2 R6 U7 L10");
                }
                r.follow("D9 R3 U6 R3 D6 R3");
            } else {
                r.follow("R7 D6 R3");
            }
            r.follow("U3 L10 D4 R4 U10 L2 D2 L3 U2 D4 R5 U5 R5 D2 L3 R3 U2 L5 D7 R3 D3 L");
            assert_eq!((r.hero, r.stats.health, r.stats.attack, r.stats.defense), (loc(6,7,0),if red {6229} else if shortcut {5129} else {5333},154,208));
        } else if spare {
            // Earn the F4 +500 potion before the F41 halving; return to the same F6 square.
            r.follow("R U3 L3 U2 L5 U5 D R3 U2 R2 D10 L5 U4 R2 U R7 U3 L R2");
            r.follow("L D3 L7 D L2 D5 R4 U10 L2 D2 L3 U2 D4 R5 D2 R3 D3 L");
        }
        r.follow("R U3 R2 D3 U4 L10 U5 R U R4");
        if red {
            r.follow("D2 L D L4 R U L U2 R L D3 R4 U R U2"); // F9: +3 DEF.
        }
        r.follow("D2 R D7 L6 U2 R2 D3 R3 U R5 D2");
        if red {
            r.follow("L4 U");
            // These are observed sequential purchases, not free stats. The red
            // door route stopped after three; the High Wizard route bought ten more.
            let gifts = [(61,10), (0,310), (61,17), (0,229), (0,119), (0,185), (0,144),
                (0,112), (31,7), (0,155), (61,10), (31,13), (31,15)];
            for &(category, amount) in &gifts[..if highs { 13 } else { 3 }] {
                assert!(matches!(r.step(Up), ActionResult::Dialogue(StoryBeat::FireJarOffer)));
                crate::game::jar::replay_fire(&mut r.stats, category, amount);
            }
            if jade {
                // No F37 key cache: return to F5, pay one yellow and take four.
                r.follow("D R5 U L5 D2 L D L2 U3 L2 D3 R D R5 U7 L U3 L U L4 D4 R10 D5 U4 L10 U5");
                r.follow("D R3 U2 R2 D5 R5 U5 L2 D3 L U U2 R3 D5 L5 U5 L2 D2 L3 U2");
                r.follow("D4 R10 D5 U4 L10 U5 R U R4 D2 R D7 L6 U2 R2 D3 R3 U R5 D2 L4 U");
                assert_eq!((r.hero, r.stats.yellow_keys), (loc(12, 5, 1), 11));
            }
            r.follow("D L5");
        } else {
            r.follow("L9");
        }
        r.follow("R9 L2 U2 L3 D3 U9");
        assert_eq!((r.hero, r.stats.health, r.stats.has_pickaxe), (loc(16,5,9), if highs { 7483 } else if red { 6539 } else if shortcut { 5129 } else if strong { 5333 } else if spare { 4133 } else { 3633 }, true));
        // Same trip with or without the optional F37 treasury. Its three
        // yellow keys are the only difference in the final key budget.
        r.follow("D9 U R U2 L U7 R L U L4 D6 R5 D3 U9 D9 U4 D4 R5 U5 R5 U L U R9 L9");
        r.follow("U9 R4 D R D9 U9 D4");
        if strong {
            // F31's remaining +3 attack gem. Rejoin the original path at (5,5).
            r.follow("R5 U4 L3 D2 U2 R3 D4 L5");
        }
        r.follow("D5 U10 R5 L9 D8 R D R2 D R U L3 D2 L2 U9 R4 U R6 L U L4 D10 R5 L D L8 U L U5");
        if red {
            r.follow("U3 R U R5");
            if jade {
                r.follow("L6"); // Walk past both F37 approaches with the original tool.
                assert!(r.stats.has_pickaxe);
            } else {
                assert_eq!(pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero), Some(pickaxe_cache::NORTHEAST.wall));
                r.follow("D4 R2 U L U L U2 L6");
            }
            assert_eq!((r.hero, r.stats.red_keys, r.stats.has_bomb), (loc(38,1,10), u32::from(!jade), false));
        } else if route != Skip {
            assert_eq!(pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero), Some(pickaxe_cache::NORTHWEST.wall));
            match route {
                CarryBomb | SpendSpareKeys | SaveBlueForF48 | FundStairApproach | FundNorthShortcut => r.follow("R4 U2 L D L D L2"),
                LeaveBomb => r.follow("R2 U R U R D L D L3"),
                Skip | FundF49Red | FundF49Highs | CarryToJade => unreachable!(),
            }
        }
        if !red { r.follow("U3 R U L"); }
        assert_eq!((r.hero, r.stats.has_bomb), (loc(38,1,10), matches!(route, CarryBomb | SpendSpareKeys | SaveBlueForF48 | FundStairApproach | FundNorthShortcut)));
        if tight {
            // Spend exactly one optional blue at F38 (3,5) and retrace the cleared route.
            r.follow("R8 D R D9 L9 U3 R U2 R L D2 L D3 R9 U9 L U L8");
            assert_eq!((r.hero, r.stats.blue_keys), (loc(38,1,10), 2));
        }
        if spare {
            // Take the F38 (8,2) yellow, skip the optional F41 blue room.
            r.follow("R8 D R D7 L2 R2 U7 L U R L D3 R D2 L D4 R L4 U10 D8");
        } else {
            r.follow("R9 L D3 R D2 L D4 R L4 U10 D4 L2 D3 L D2 R U U4 R2 D4");
        }
        super::captain_farewell::encounter(&mut r);
        r.follow("R U5 L3 U4 L2");
        if stop==Stop::F43 {
            assert_eq!((r.hero,r.stats.health,r.stats.attack,r.stats.defense,r.stats.gold,r.stats.yellow_keys,r.stats.blue_keys),
                (loc(43,0,9),3993,192,248,203,5,4));
            return save(&r);
        }
        r.follow("D9");
        if tight {
            // F45's optional central yellow and the first SW F47 yellow.
            r.follow("R4 D U L4");
        }
        r.follow("R9");
        if stop==Stop::F46 {return save(&r);}
        r.follow("D8 D");
        if tight {
            r.follow("L3 R3");
        }
        let (hp, attack, defense, gold, yellow, blue) = match route {
            CarryToJade => (3393, 192, 248, 207, 2, 3),
            FundF49Highs => (3893, 192, 248, 203, 1, 3),
            FundF49Red => (3381, 157, 238, 703, 1, 3),
            FundNorthShortcut => (2456, 157, 208, 825, 2, 3),
            FundStairApproach => (2558, 157, 208, 879, 1, 2),
            SaveBlueForF48 => (1934, 148, 202, 785, 1, 2),
            SpendSpareKeys => (1884, 151, 202, 769, 1, 0),
            Skip => (1484, 151, 202, 769, 0, 1),
            _ => (1884, 151, 202, 769, 3, 1),
        };
        assert_eq!((r.hero,r.stats.health,r.stats.attack,r.stats.defense,r.stats.gold,
            r.stats.yellow_keys,r.stats.blue_keys), (loc(47,9,0),hp,attack,defense,gold,yellow,blue));
        let mut old = save(&r);
        old["content"] = json!(if red { "tower-f01-f48-v6" } else { "tower-f01-f47-v3" });
        old.as_object_mut().unwrap().remove("visited_f42"); // Not recorded by this historical release.
        old.as_object_mut().unwrap().remove("stair_visits"); // Visiting floors was not journaled yet.
        old
    });
    load(slot.clone()).unwrap()
}

#[test]
fn both_fights_pay_once_and_the_warded_key_is_not_a_free_door() {
    let mut r = entrance(CarryBomb);
    let mut expected = save(&r);
    r.follow("L2 U2 U R3 U2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(47, 10, 5), 1104, 859, 2)
    );
    restore(&mut r);
    r.follow("L3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(47, 7, 5), 1004, 3)
    );
    restore(&mut r);
    r.follow("U");
    assert_eq!((r.hero, r.stats.health), (loc(47, 7, 6), 904));
    let here = save(&r);
    assert!(pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero).is_none());
    assert_eq!(save(&r), here);
    r.follow("D R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 704));
    for (x, y) in [(7, 2), (10, 4), (10, 5), (7, 5)] {
        append(&mut expected, loc(47, x, y), "empty");
    }
    expected["stats"]["health"] = json!(704);
    expected["stats"]["gold"] = json!(859);
    expected["hero"] = json!(r.hero);
    assert_eq!(
        save(&r),
        expected,
        "only two victories, one paid yellow, one claimed yellow and actual pulses"
    );
    restore(&mut r);
    expected["content"] = json!("tower-f01-f47-v3");
    assert!(
        load(expected).is_err(),
        "even a valid Bomb-era header cannot save new F47 deltas downstairs"
    );
}

#[test]
fn four_paid_health_boundaries_all_leave_a_real_walk_back_through_f46() {
    for (entrance_hp, approach, pos, remaining, refused_dir, retreat, ending_hp, keys) in [
        (784, "L2 U3 R3 U", [10, 4], 568, Up, "D L3 D3 R3", 468, 2),
        (
            884,
            "L2 U3 R3 U2 L",
            [9, 5],
            104,
            Left,
            "R D2 L3 D3 R3",
            4,
            2,
        ),
        (
            984,
            "L2 U3 R3 U2 L2",
            [8, 5],
            104,
            Left,
            "R2 D2 L3 D3 R3",
            4,
            2,
        ),
        (
            1084,
            "L2 U3 R3 U2 L3",
            [7, 5],
            204,
            Up,
            "R3 D2 L3 D3 R3",
            4,
            3,
        ),
    ] {
        let mut r = entrance(CarryBomb);
        r.follow("R");
        for _ in 0..(1884 - entrance_hp) / 100 {
            r.follow("U D");
        }
        r.follow("D");
        assert_eq!(r.stats.health, entrance_hp);
        r.follow(approach);
        assert_eq!(
            (r.hero.at, r.stats.health, r.stats.yellow_keys),
            (pos.into(), remaining, keys)
        );
        restore(&mut r);
        let before = save(&r);
        assert!(matches!(
            r.step(refused_dir),
            ActionResult::WizardRefused { hp_needed: 97 }
        ));
        assert_eq!(
            save(&r),
            before,
            "no fight, key, pulse or step may leak on refusal"
        );
        r.follow(retreat);
        assert_eq!(r.hero, loc(46, 10, 1));
        r.follow("U9");
        assert_eq!(
            (
                r.hero,
                r.stats.health,
                r.stats.yellow_keys,
                r.stats.has_bomb
            ),
            (loc(45, 9, 10), ending_hp, keys, true)
        );
    }
}

#[test]
fn defeating_the_eastern_caster_releases_only_its_own_ward() {
    let mut r = entrance(CarryBomb);
    r.follow("L2 U3 R3 U2 L2"); // (8,5), HP1004, opposite the real Apprentice
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 840,
                gold_gained: 80
            },
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(47, 8, 6), 164, 939)
    );
    restore(&mut r);
    // These are all three open cardinal neighbors of the defeated eastern caster.
    r.follow("R L L D");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(47, 7, 5), 164, 3)
    );
    let key = save(&r);
    let mut bad = key.clone();
    bad["stats"]["health"] = json!(100);
    assert!(
        load(bad).is_err(),
        "F46 Apprentice still guards the preceding floor"
    );
    let mut bad = key;
    bad["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(loc(47, 8, 6)));
    assert!(
        load(bad).is_err(),
        "cannot cold-load the living east ward without its reserve"
    );
    r.follow("R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 64));
}

#[test]
fn revisions_and_the_shared_reachability_check_keep_each_gate_honest() {
    let mut r = super::south_passage::prepared(); // Genuine no-Bomb run, compatible with v1–v3.
    r.step(Down);
    let entrance = save(&r);
    for rev in ["tower-f01-f47-v1", "tower-f01-f47-v2", "tower-f01-f47-v3"] {
        let mut old = entrance.clone();
        old["content"] = json!(rev);
        for at in [[7, 0], [7, 1], [8, 0], [9, 0], [9, 1], [10, 1]] {
            old["hero"] = json!(loc(47, at[0], at[1]));
            assert!(load(old.clone()).is_ok(), "{rev} ordinary entrance {at:?}");
        }
        old["hero"] = json!(loc(46, 10, 1));
        for (x, y) in [(7, 2), (10, 4), (10, 5), (7, 5), (8, 6)] {
            let mut bad = old.clone();
            append(&mut bad, loc(47, x, y), "empty");
            assert!(
                load(bad).is_err(),
                "{rev} cannot backdate the change at {x},{y}"
            );
        }
        old["hero"] = json!(loc(47, 7, 3));
        assert!(load(old).is_err());
    }
    // The weaker original character can defeat the first guard and pay the door,
    // but cannot kill the bat. A paid retreat remains legal in a new slot.
    r.follow("L2 U3 R3 U");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(47, 10, 4), 117, 1)
    );
    let paid = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 466 },
            ..
        }
    ));
    assert_eq!(save(&r), paid);
    r.follow("D L3 D3 R3");
    restore(&mut r);
    let returned = save(&r);
    // Counterbalanced forged changes still need the intermediate guard and door.
    let mut skipped = returned.clone();
    skipped["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(loc(47, 7, 2)));
    assert!(
        load(skipped).is_err(),
        "paid from behind a living Slime King"
    );
    let mut skipped = returned.clone();
    append(&mut skipped, loc(47, 7, 5), "empty");
    skipped["stats"]["yellow_keys"] = json!(2);
    assert!(
        load(skipped).is_err(),
        "a valid wallet cannot collect behind the living Bat"
    );
    let mut skipped = returned;
    skipped["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(loc(47, 10, 4)));
    skipped["stats"]["yellow_keys"] = json!(2);
    append(&mut skipped, loc(47, 10, 5), "empty");
    assert!(
        load(skipped).is_err(),
        "the Bat is beyond its own unpaid door"
    );
}

#[test]
fn a_skipped_f37_cache_leaves_no_key_to_pay_the_bat_room() {
    let mut r = entrance(Skip);
    r.follow("L2 U3 R3");
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    restore(&mut r);
    r.follow("L3 D3 R3 U9");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.has_pickaxe
        ),
        (loc(45, 9, 10), 1168, 0, true)
    );
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_powers_cannot_waive_the_east_gate_ward_or_next_seal() {
    let tools = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = entrance(Skip);
    r.follow("L2 U");
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 40
            },
            ..
        }
    ));
    r.follow("U R3");
    let before = save(&r);
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.step_with(Left, tools);
    assert!(matches!(r.step_with(Up, tools), ActionResult::Bumped)); // wall next to unpaid door
    let mut r = entrance(CarryBomb);
    r.follow("L2 U3 R3 U2 L");
    assert!(matches!(
        r.step_with(Left, tools),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    r.step_with(Left, tools);
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    // Even with F7, F47 masonry beside the upper gate stays solid.
    let before = save(&r);
    assert!(matches!(r.step_with(Left, tools), ActionResult::Bumped));
    assert_eq!(save(&r), before);
}
