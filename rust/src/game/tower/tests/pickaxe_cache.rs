//! Ordinary return trip from the existing F37 west itinerary to the live F15
//! Octopus and back. Cache the earned slot, never the result of a teleport.
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    octopus::{CENTER, SEAL},
    pickaxe_cache::{self, BOMB, NORTHEAST, NORTHWEST},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

const APPROACH: Location = NORTHWEST.approach;
const BREACH: Location = NORTHWEST.wall;

fn use_tool(r: &mut Run) -> bool {
    pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero).is_some()
}

fn held() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(SLOT.get_or_init(|| {
        let mut r = super::knight_shield::at_stair(true);
        let before = r.stats;
        // Return over the already-cleared F37–31 and F30–24 approaches.
        r.follow("D L D9 R10 L D L4 U10 R5 L3 D L6 D9 R2 U2 R3 D2 L3 U L U8 L R9 L U L4 D10 L U9");
        r.follow("D9 U9 L4 D L D9 R9 L8 U L U L");
        // Reverse the letter-floor detour and come around F15's real south side.
        r.follow("D4 L10 U5 D4 U9 D9 U2 L4 U L U6 R U R4 L D6 R D3 U9 R U R2 D R2 D3 L2 D6 L2 U L U3");
        assert_eq!((r.hero, r.stats), (loc(15,5,4), before));
        r.follow("U2");
        assert!(r.stats.has_pickaxe && r.hero == CENTER);
        let earned = r.stats;
        assert!(!use_tool(&mut r), "a different floor cannot spend the tool");
        r.follow("U4 D9 U R U2 L U7 R L U L4 D6 R5 D3 U9 D9 U4 D4 R5 U5 R5 U L U R9 L9");
        r.follow("U9 R4 D R D9 U9 D9 U10 R5 L9 D8 R D R2 D R U L3 D2 L2 U9 R4 U R6 L U L4 D10 R5");
        assert_eq!((r.hero, r.stats), (loc(37,10,1), earned));
        r.follow("L D L8 U L U5");
        assert_eq!((r.hero, r.stats), (APPROACH, earned));
        let mut old = save(&r);
        old["content"] = json!("tower-f01-f47-v2");
        old
    }).clone()).unwrap()
}

#[test]
fn west_breach_changes_one_wall_and_yields_only_the_eight_northwest_prizes() {
    let mut r = held();
    r.follow("D");
    let wrong_wall = save(&r);
    assert!(!use_tool(&mut r));
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    assert_eq!(save(&r), wrong_wall);
    r.follow("U");
    let pre = save(&r);
    assert!(matches!(r.step(Right), ActionResult::Bumped)); // movement never spends the tool
    assert_eq!(save(&r), pre);
    let original = r.stats;

    assert!(use_tool(&mut r));
    let mut expected = pre;
    expected["stats"]
        .as_object_mut()
        .unwrap()
        .remove("has_pickaxe");
    append(&mut expected, BREACH, "empty");
    assert_eq!(
        save(&r),
        expected,
        "only one wall and the carried tool change"
    );
    r = load(expected.clone()).unwrap(); // open, no prizes claimed yet
    assert!(!use_tool(&mut r));
    assert_eq!(save(&r), expected);
    r.follow("R4");
    assert_eq!(
        (r.hero, r.stats.yellow_keys, r.stats.has_bomb),
        (BOMB, original.yellow_keys + 2, true)
    );
    r = load(save(&r)).unwrap(); // mid-cache: Bomb carried, all four potions still there
    assert!(
        matches!(r.step(Right), ActionResult::Bumped),
        "the next treasury is sealed"
    );
    r.follow("U2 L D L");
    let final_stats = PlayerStats {
        has_pickaxe: false,
        has_bomb: true,
        yellow_keys: original.yellow_keys + 3,
        health: original.health + 800,
        ..original
    };
    assert_eq!((r.hero, r.stats), (loc(37, 2, 7), final_stats));
    for (col, row) in [
        (2, 6),
        (3, 6),
        (4, 7),
        (2, 7),
        (3, 7),
        (3, 8),
        (4, 8),
        (4, 6),
    ] {
        append(&mut expected, loc(37, col, row), "empty");
    }
    expected["stats"] = json!(final_stats);
    expected["hero"] = json!(r.hero);
    assert_eq!(
        save(&r),
        expected,
        "no other F37 treasure, wall or resource changed"
    );
    r = load(expected).unwrap();
    r.follow("D L2 U3 R U L");
    assert_eq!((r.hero, r.stats), (loc(38, 1, 10), final_stats));
    r.follow("L D L D3 R4"); // rediscover the original square empty on a later visit
    assert_eq!((r.hero, r.stats), (BOMB, final_stats));
    assert!(!use_tool(&mut r), "the carried Bomb has no Pickaxe action");
    assert_eq!(save(&load(save(&r)).unwrap()), save(&r));
}

fn omit(slot: &mut Value, site: Location) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(site));
}

#[test]
fn saves_bind_the_breach_and_each_pickup_to_the_right_revision_and_entry() {
    let mut r = held();
    let pre = save(&r);
    assert!(use_tool(&mut r));
    let open = save(&r);
    for rev in ["tower-f01-f47-v1", "tower-f01-f47-v2", "tower-f01-f37-v1"] {
        let mut bad = open.clone();
        bad["content"] = rev.into();
        assert!(
            load(bad).is_err(),
            "old header {rev} cannot spend a Pickaxe"
        );
    }
    for source in [None, Some("pickaxe")] {
        let mut bad = open.clone();
        omit(&mut bad, CENTER);
        if let Some(value) = source {
            append(&mut bad, CENTER, value)
        } else {
            omit(&mut bad, SEAL)
        }
        assert!(
            load(bad).is_err(),
            "breach with never-collected tool {source:?}"
        );
    }
    let mut bad = open.clone();
    bad["stats"]["has_pickaxe"] = true.into();
    assert!(load(bad).is_err(), "cannot keep a spent tool");
    let mut bad = pre.clone();
    bad["stats"]["has_pickaxe"] = false.into();
    assert!(load(bad).is_err(), "tool cannot disappear elsewhere");
    let mut bad = open.clone();
    bad["stats"]["has_bomb"] = true.into();
    assert!(load(bad).is_err(), "unclaimed Bomb in the HUD");
    for rev in ["tower-f01-f47-v2", checkpoint::CONTENT] {
        for site in [BREACH, loc(37, 2, 6), loc(37, 2, 7), BOMB] {
            let mut bad = pre.clone();
            bad["content"] = rev.into();
            bad["hero"] = json!(site);
            if site != BREACH {
                append(&mut bad, site, "empty");
            }
            if site == loc(37, 2, 6) {
                bad["stats"]["yellow_keys"] = (r.stats.yellow_keys + 1).into();
            }
            if site == BOMB {
                bad["stats"]["has_bomb"] = true.into();
            }
            assert!(load(bad).is_err(), "{rev}: behind intact wall {site:?}");
        }
    }
    for (site, value) in [
        (loc(37, 1, 7), "empty"),
        (loc(37, 6, 6), "empty"),
        (BOMB, "empty"),
    ] {
        let mut bad = open.clone();
        append(&mut bad, site, value);
        assert!(
            load(bad).is_err(),
            "unrelated wall, reserve, or uncarried Bomb {site:?}"
        );
    }
    let mut skipped = open;
    append(&mut skipped, BOMB, "empty");
    skipped["stats"]["has_bomb"] = true.into();
    assert!(
        load(skipped).is_err(),
        "cannot reach Bomb past uncollected entrance key"
    );
}

#[test]
fn an_unheld_pickaxe_or_nonordinary_target_cannot_open_the_cache() {
    let mut r = super::knight_shield::at_stair(true);
    r.follow("D L D3");
    assert_eq!(r.hero, APPROACH);
    let before = save(&r);
    assert!(!use_tool(&mut r));
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    r.stats.has_pickaxe = true; // counter alone, no earned F15 source
    assert!(!use_tool(&mut r));
    let mut r = held();
    r.tower.set(BREACH, Tile::SecretDoor);
    let before = r.stats;
    assert!(!use_tool(&mut r));
    assert_eq!(r.tower.floor(37).get(BREACH.at), Some(&Tile::SecretDoor));
    assert_eq!(r.stats, before);
}

#[cfg(feature = "dev-tools")]
#[test]
fn a_real_breach_does_not_grant_noclip_through_the_internal_dividers() {
    let mut r = held();
    let tools = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    assert!(matches!(r.step_with(Right, tools), ActionResult::Bumped));
    assert!(use_tool(&mut r));
    for _ in 0..4 {
        r.step_with(Right, tools);
    }
    assert_eq!(r.hero, BOMB);
    let before = save(&r);
    for dir in [Right, Down] {
        assert!(matches!(r.step_with(dir, tools), ActionResult::Bumped));
    }
    assert_eq!(save(&r), before);
}

fn north_entrance() -> Run {
    let mut r = held();
    let before = r.stats;
    r.follow("U3 R U R5");
    assert_eq!((r.hero, r.stats), (NORTHEAST.approach, before));
    r
}

#[test]
fn spending_the_tool_to_the_south_opens_the_red_key_room_instead_of_the_bomb_room() {
    let mut r = north_entrance();
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f48-v5");
    r = load(old.clone()).unwrap();
    let mut expected = old;
    expected["content"] = json!(checkpoint::CONTENT);
    assert_eq!(save(&r), expected);

    assert!(matches!(r.step(Down), ActionResult::Bumped));
    assert_eq!(save(&r), expected);
    assert_eq!(
        pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero),
        Some(NORTHEAST.wall)
    );
    expected["stats"]
        .as_object_mut()
        .unwrap()
        .remove("has_pickaxe");
    append(&mut expected, NORTHEAST.wall, "empty");
    assert_eq!(
        save(&r),
        expected,
        "same hero, only the spent tool and the selected opening change"
    );
    r = load(expected.clone()).unwrap();
    let before = r.stats;
    r.follow("D4");
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(37, 6, 6),
            PlayerStats {
                health: before.health + 400,
                red_keys: before.red_keys + 1,
                ..before
            }
        )
    );
    r = load(save(&r)).unwrap();
    r.follow("R2 U");
    assert!(
        matches!(r.step(Up), ActionResult::Bumped),
        "(8,8) stays masonry"
    );
    r.follow("L U");
    let after = PlayerStats {
        health: before.health + 1000,
        red_keys: before.red_keys + 1,
        yellow_keys: before.yellow_keys + 2,
        ..before
    };
    for (x, y) in [
        (6, 8),
        (6, 7),
        (7, 8),
        (7, 7),
        (8, 7),
        (6, 6),
        (7, 6),
        (8, 6),
    ] {
        append(&mut expected, loc(37, x, y), "empty");
    }
    expected["hero"] = json!(loc(37, 7, 8));
    expected["stats"] = json!(after);
    assert_eq!(
        save(&r),
        expected,
        "exactly the eight authored pickups, no Bomb or other breach"
    );
    r = load(expected).unwrap();
    r.follow("L U2 L6");
    assert_eq!((r.hero, r.stats), (loc(38, 1, 10), after));
    r.follow("L R5 D4");
    assert_eq!((r.hero, r.stats), (loc(37, 6, 6), after));
    r.follow("U4 L5 D L D3");
    assert_eq!(r.hero, APPROACH);
    let before = save(&r);
    assert!(!use_tool(&mut r));
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    assert_eq!(save(&r), before);
}

#[test]
fn northeast_history_requires_its_own_reachable_breach_and_cannot_backdate_a_red_key() {
    let mut r = north_entrance();
    let closed = save(&r);
    assert!(use_tool(&mut r));
    let open = save(&r);
    let red = loc(37, 6, 6);
    let pot = loc(37, 6, 8);

    for content in ["tower-f01-f47-v3", "tower-f01-f48-v4", "tower-f01-f48-v5"] {
        for (site, hero) in [
            (NORTHEAST.wall, false),
            (pot, false),
            (red, false),
            (pot, true),
        ] {
            let mut bad = closed.clone();
            bad["content"] = json!(content);
            if hero {
                bad["hero"] = json!(site);
            } else {
                append(&mut bad, site, "empty");
            }
            assert_eq!(
                load(bad).err().unwrap().to_string(),
                "F37 northeast cache was sealed in this revision"
            );
        }
    }
    let mut bad = open.clone();
    append(&mut bad, BREACH, "empty");
    assert!(load(bad).is_err(), "cannot spend the tool twice");
    for spent in [false, true] {
        let mut bad = open.clone();
        append(&mut bad, BOMB, "empty");
        if spent {
            bad["bomb_use"] = json!("f47_east_high");
        } else {
            bad["stats"]["has_bomb"] = json!(true);
        }
        assert!(
            load(bad).is_err(),
            "NE cannot supply a carried or spent Bomb"
        );
    }
    // Keep the wallet balanced in each forged slot: the actual path still matters.
    for (base, site, extra_red) in [
        (&closed, pot, 0),
        (&open, red, 1),
        (&open, loc(37, 2, 7), 0),
    ] {
        let mut bad = base.clone();
        append(&mut bad, site, "empty");
        bad["stats"]["red_keys"] = json!(r.stats.red_keys + extra_red);
        assert!(load(bad).is_err(), "unreachable prize at {site:?}");
    }

    r.follow("D4");
    let with_red = save(&r);
    for earlier in [loc(8, 9, 9), loc(14, 0, 8)] {
        let mut bad = with_red.clone();
        omit(&mut bad, earlier);
        if earlier.floor == 14 {
            append(&mut bad, earlier, "red_key"); // Revealed but unclaimed.
        }
        bad["stats"]["red_keys"] = json!(r.stats.red_keys - 1);
        assert_eq!(
            load(bad).err().unwrap().to_string(),
            "unfunded red key or earlier chapter"
        );
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn phasing_cannot_substitute_the_unchosen_northeast_entrance_or_its_prize() {
    let tools = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let mut r = held();
    assert!(use_tool(&mut r)); // Chose NW; the developer cannot also visit NE.
    r.follow("U3 R U R5");
    assert_eq!(r.hero, NORTHEAST.approach);
    let before = save(&r);
    assert!(!use_tool(&mut r));
    assert!(matches!(r.step_with(Down, tools), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    r.hero = loc(37, 6, 7); // Isolate the item guard even if already put inside.
    let stats = r.stats;
    assert!(matches!(r.step_with(Down, tools), ActionResult::Bumped));
    assert_eq!(r.stats, stats);
    assert_eq!(
        r.tower.floor(37).get([6, 6].into()),
        Some(&Tile::Item(ItemKind::RedKey))
    );
}
