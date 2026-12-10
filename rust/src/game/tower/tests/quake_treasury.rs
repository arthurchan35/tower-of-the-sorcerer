use super::super::foothold::in_quake_treasury;
use super::checkpoints::restore;
use super::key_bundle::{at_counter, back_to_floor36, previous_floor36};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::story::{
    EARTHQUAKE_GUIDE,
    StoryBeat::{EarthquakeHint, KeyBundleOffer, KeyBundleTip},
};
use serde_json::{Value, json};

fn migrate(old: Value) -> Run {
    let r = load(old.clone()).unwrap();
    let mut expected = old;
    expected["content"] = json!(checkpoint::CONTENT);
    assert_eq!(
        save(&r),
        expected,
        "no old cells, stats or positions change"
    );
    r
}

fn ledger(r: &Run, pos: [i32; 2], hp: i32, gold: i32, ys: u32, bs: u32) {
    assert_eq!(r.hero, loc(37, pos[0], pos[1]));
    assert_eq!(
        (
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (hp, gold, ys, bs)
    );
    assert_eq!(
        (
            r.stats.attack,
            r.stats.defense,
            r.stats.red_keys,
            r.stats.has_cross
        ),
        (130, 141, 1, true)
    );
}

// All 32 treasures (including the deferred Bomb) sit behind the original
// masonry. Compare the complete interior, not just the hero's inventory.
fn interior(r: &Run) -> Vec<(TilePos, Tile)> {
    let mut result: Vec<_> = r
        .tower
        .floor(37)
        .iter()
        .filter(|(at, _)| in_quake_treasury(*at))
        .map(|(at, tile)| (at, *tile))
        .collect();
    assert_eq!(
        result
            .iter()
            .filter(|(_, t)| matches!(t, Tile::Item(_) | Tile::Blocker(Blocker::Bomb)))
            .count(),
        32
    );
    result.sort_by_key(|(at, _)| *at);
    result
}

#[test]
fn eastern_route_reaches_the_northwest_stair_without_the_merchant_or_guide() {
    let mut r = migrate(previous_floor36());
    assert_eq!(
        r.tower.floor(31).get(BUNDLE_MERCHANT.at),
        Some(&Tile::Story(KeyBundleOffer))
    );
    let vault = interior(&r);
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(37,10,1)));
    ledger(&r, [10, 1], 1884, 2302, 2, 0);
    r.follow("U9 L9");
    ledger(&r, [1, 10], 600, 2532, 1, 0);
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(38, 1, 10)));
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(37, 1, 10)));
    restore(&mut r);
    assert_eq!(
        r.tower.floor(37).get(EARTHQUAKE_GUIDE.at),
        Some(&Tile::Story(EarthquakeHint))
    );
    assert_eq!(
        r.tower.floor(37).get([0, 8].into()),
        Some(&Tile::Door(DoorColor::Blue))
    );
    r.follow("R9 D10");
    assert_eq!(r.hero, loc(36, 10, 1));
    r.step(Down);
    ledger(&r, [10, 1], 600, 2532, 1, 0);
    assert_eq!(interior(&r), vault);
}

#[test]
fn the_unpaid_west_door_does_not_trap_or_charge_a_traveler() {
    let mut r = migrate(previous_floor36());
    r.follow("R L D L8 U L U6");
    ledger(&r, [0, 7], 1829, 2412, 2, 0);
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("D6 R D R9");
    assert_eq!(r.hero, loc(36, 10, 1));
    restore(&mut r);
}

#[test]
fn western_route_spends_the_earned_blue_key_and_the_hint_never_opens_the_treasury() {
    let mut r = at_counter();
    assert!(r.confirm(KeyBundleOffer).is_some());
    for merchant in [Some(Tile::Story(KeyBundleTip)), None] {
        // Both the paid merchant awaiting his tip and his departed phase were
        // legal in v2, and neither is payment twice in the new revision.
        if merchant.is_none() {
            assert!(r.confirm(KeyBundleTip).is_some());
        }
        let mut old = save(&r);
        old["content"] = json!("tower-f01-f36-v2");
        r = migrate(old);
        assert_eq!(r.tower.floor(31).get(BUNDLE_MERCHANT.at), merchant.as_ref());
    }
    back_to_floor36(&mut r);
    let vault = interior(&r);
    r.follow("R L D L8");
    assert_eq!(r.hero, loc(37, 1, 0));
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::Dialogue(EarthquakeHint)
    ));
    assert_eq!(save(&r), before);
    assert_eq!(r.confirm(EarthquakeHint), Some(vec![EARTHQUAKE_GUIDE]));
    assert!(r.confirm(EarthquakeHint).is_none());
    let after = save(&r);
    let mut expected = before;
    append(&mut expected, EARTHQUAKE_GUIDE, "empty");
    assert_eq!(after, expected, "only the NPC departs");
    restore(&mut r);
    assert!(matches!(r.step(Left), ActionResult::Moved { .. }));
    r.step(Right);
    r.follow("U L U4");
    assert_eq!(r.hero, loc(37, 0, 5));
    let before_wall = save(&r);
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    assert_eq!(save(&r), before_wall);
    r.follow("U4");
    ledger(&r, [0, 9], 1829, 1412, 6, 0);
    restore(&mut r);
    r.follow("R U R9 L9");
    ledger(&r, [1, 10], 2152, 1457, 5, 0);
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(38, 1, 10)));
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(37, 1, 10)));
    restore(&mut r);
    r.follow("D L D8 R D R9");
    assert_eq!(r.hero, loc(36, 10, 1));
    r.step(Down);
    ledger(&r, [10, 1], 2152, 1457, 5, 0);
    assert_eq!(interior(&r), vault);
}

#[test]
fn old_headers_and_inaccessible_treasury_changes_are_rejected() {
    let mut r = migrate(previous_floor36());
    r.follow("R");
    let entering = save(&r);
    for rev in ["tower-f01-f36-v1", "tower-f01-f36-v2"] {
        let mut old = entering.clone();
        old["content"] = json!(rev);
        assert!(load(old).is_err());
        let mut old = previous_floor36();
        old["content"] = json!(rev);
        append(&mut old, EARTHQUAKE_GUIDE, "empty");
        assert!(load(old).is_err(), "older hero can't hide an F37 delta");
    }
    for pos in [
        [0, 0],
        [0, 5],
        [2, 7],
        [3, 4],
        [4, 6],
        [1, 5],
        [5, 3],
        [9, 3],
    ] {
        let mut bad = entering.clone();
        append(&mut bad, loc(37, pos[0], pos[1]), "empty");
        assert!(load(bad).is_err(), "fabricated removal at {pos:?}");
    }
    let mut bad = entering;
    bad["hero"] = json!(loc(37, 2, 7));
    append(&mut bad, loc(37, 2, 7), "empty");
    assert!(load(bad).is_err(), "unreachable hero inside the treasury");
}

#[cfg(feature = "dev-tools")]
#[test]
fn phasing_cannot_enter_the_treasury_from_any_edge_or_take_the_dormant_bomb() {
    let tools = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let mut r = migrate(previous_floor36());
    let vault = interior(&r);
    for x in 0..11 {
        for y in 0..11 {
            let at = TilePos::new(x, y);
            if in_quake_treasury(at) {
                continue;
            }
            for dir in [Up, Down, Left, Right] {
                if in_quake_treasury(at.step(dir)) {
                    r.hero = loc(37, x, y);
                    assert!(matches!(r.step_with(dir, tools), ActionResult::Bumped));
                    assert_eq!(r.hero.at, at);
                }
            }
        }
    }
    r.hero = loc(37, 3, 6); // focused fixture inside the otherwise sealed chamber
    let before = r.stats;
    for rules in [TurnRules::STANDARD, tools] {
        assert!(matches!(
            r.step_with(Right, rules),
            ActionResult::BlockedBy {
                blocker: Blocker::Bomb
            }
        ));
    }
    assert_eq!(r.stats, before);
    assert_eq!(interior(&r), vault);
}
