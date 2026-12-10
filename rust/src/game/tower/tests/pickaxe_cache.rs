//! Ordinary return trip from the existing F37 west itinerary to the live F15
//! Octopus and back. Cache the earned slot, never the result of a teleport.
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    octopus::{CENTER, SEAL},
    pickaxe_cache::{self, APPROACH, BOMB, BREACH},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn use_tool(r: &mut Run) -> bool {
    pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero)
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
fn only_the_west_approach_can_spend_the_pickaxe_and_only_eight_prizes_are_accessible() {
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
