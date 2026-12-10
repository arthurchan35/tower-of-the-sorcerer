//! F39 begins with the F38 release's funded shield route. Every corridor and
//! hint itinerary below uses ordinary controls; focused gate tests say so.
use super::checkpoints::restore;
use super::knight_shield::at_stair;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    Shield,
    shield_trap::{PLATE, SHIELD, WALL},
    story::{CLOCK_GUIDE, StoryBeat::ClockHint},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

const OLD: &str = "tower-f01-f38-v1";
pub(super) const OUT: &str = "D L D2 R D2 L D3 L D R U R";
pub(super) const BACK: &str = "L U3 R U2 L U2 R U2";

fn ledger(r: &Run) -> (i32, i32, i32, i32, u32, u32, u32) {
    let s = r.stats;
    (
        s.health,
        s.attack,
        s.defense,
        s.gold,
        s.yellow_keys,
        s.blue_keys,
        s.red_keys,
    )
}

pub(super) fn ready() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = at_stair(true);
        // Defeat both southern Veterans, take the shield, spring the plate,
        // and walk back to the NE stair with all three blue doors still shut.
        r.follow("L R4 D U R4 D R D9 L9 L U R2 L U4 D5 R9 U9 L U");
        assert_eq!(
            (r.hero, ledger(&r)),
            (loc(38, 9, 10), (1468, 130, 181, 1905, 1, 0, 0))
        );
        assert_eq!(r.stats.shield, Some(Shield::KnightShield));
        assert_eq!(r.tower.floor(38).get(WALL.at), Some(&Tile::Wall));
        let mut old = save(&r);
        old["content"] = json!(OLD);
        old
    })
    .clone()
}

#[test]
fn current_and_previous_checkpoints_round_trip_the_two_paid_corridor_doors() {
    let mut expected = ready();
    let mut r = load(expected.clone()).unwrap();
    expected["content"] = json!(checkpoint::CONTENT);
    assert_eq!(
        save(&r),
        expected,
        "F38 shield, pressure pair and key bundle survive migration"
    );
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(39, 10, 9)));
    r.step(Left);
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::KeyMerchant
        }
    ));
    assert_eq!(save(&r), before);
    r.step(Right);
    r.step(Down);
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(39, 10, 8), 2));
    r.follow("L D");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(39, 9, 7), 1));
    restore(&mut r);
    r.follow("D R");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(39, 10, 6), 1));
    r.follow("D2 L D3 L D R U R");
    assert_eq!(
        (r.hero, ledger(&r)),
        (loc(39, 10, 1), (1366, 133, 181, 2050, 0, 0, 0))
    );
    assert_eq!(r.stats.shield, Some(Shield::KnightShield));
    for at in [[10, 8], [9, 7], [10, 6], [10, 5], [9, 3], [8, 0]] {
        assert!(r.tower.floor(39).get(at.into()).is_none());
    }
    assert_eq!(
        r.tower.floor(39).get([7, 1].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    let done = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::UnlinkedStair { stair: Stair::Up }
    ));
    assert_eq!(save(&r), done, "no F40 or reward");
    restore(&mut r);
    let earned = r.stats;
    r.follow(BACK);
    assert_eq!((r.hero, r.stats), (loc(38, 9, 10), earned));
    assert_eq!(r.tower.floor(38).get(WALL.at), Some(&Tile::Wall));
    assert_eq!(r.tower.floor(38).get(PLATE.at), None);
    restore(&mut r);
    r.step(Right);
    r.follow(OUT);
    assert_eq!(
        save(&r),
        done,
        "no respawn, second payment, or extra payout"
    );
}

#[test]
fn the_optional_three_oclock_hint_consumes_only_its_guide() {
    let mut r = load(ready()).unwrap();
    // Three spare F38 yellow keys allow the southern cross-corridor route.
    r.follow("D R D5 L2 U3 D3 R2 U5 L U R");
    r.follow(OUT);
    assert_eq!(
        (r.hero, ledger(&r)),
        (loc(39, 10, 1), (1072, 133, 181, 2115, 3, 0, 0))
    );
    assert!(r.confirm(ClockHint).is_none(), "no remote confirmation");
    r.follow("L4 U L R D");
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::Bumped)); // still masonry, not a Mirror
    assert_eq!(save(&r), before);
    r.follow("D L2 U L2 D L");
    assert_eq!(
        (r.hero, ledger(&r)),
        (loc(39, 1, 0), (827, 133, 184, 2210, 2, 0, 0))
    );
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::Dialogue(ClockHint)));
    assert_eq!(save(&r), before);
    assert_eq!(r.confirm(ClockHint), Some(vec![CLOCK_GUIDE]));
    let mut expected = before;
    append(&mut expected, CLOCK_GUIDE, "empty");
    assert_eq!(save(&r), expected, "nothing but the old man changes");
    restore(&mut r);
    assert!(r.confirm(ClockHint).is_none());
    assert!(matches!(r.step(Left), ActionResult::Moved { .. }));
    r.step(Right);
    let earned = r.stats;
    r.follow("R U R2 D R2 U R4");
    assert_eq!((r.hero, r.stats), (loc(39, 10, 1), earned));
    r.follow(BACK);
    assert_eq!(r.hero, loc(38, 9, 10));
}

#[test]
fn clock_and_merchant_stay_sealed_and_f38_cannot_claim_f39() {
    let old = ready();
    let mut v = old.clone();
    v["hero"] = json!(loc(39, 10, 9));
    assert!(load(v).is_err());
    for site in [loc(39, 10, 5), CLOCK_GUIDE] {
        let mut bad = old.clone();
        append(&mut bad, site, "empty");
        assert!(load(bad).is_err(), "F38 may not describe F39");
    }
    let mut r = load(old).unwrap();
    r.step(Right);
    r.follow(OUT);
    let v = save(&r);
    let mut bad = v.clone();
    bad["hero"] = json!(loc(39, 3, 6));
    assert!(load(bad).is_err(), "cannot start inside the sealed clock");
    for (site, val) in [
        (CLOCK_GUIDE, "empty"), // guide unreachable from east until the two real doors open
        (loc(39, 8, 9), "empty"),
        (loc(39, 5, 1), "empty"),
        (loc(39, 1, 3), "empty"),
        (loc(39, 3, 9), "empty"),
        (loc(39, 3, 7), "cross"),
        (loc(39, 10, 0), "empty"),
    ] {
        let mut bad = v.clone();
        append(&mut bad, site, val);
        assert!(load(bad).is_err(), "fabricated F39 delta at {site:?}");
    }
    for missing in [PLATE, WALL, SHIELD, loc(8, 9, 9)] {
        let mut bad = v.clone();
        bad["cells"]
            .as_array_mut()
            .unwrap()
            .retain(|d| d["site"] != json!(missing));
        assert!(load(bad).is_err(), "F39 lost provenance of {missing:?}");
    }
    let mut bad = v;
    bad["stats"]["yellow_keys"] = json!(1);
    assert!(load(bad).is_err());
    // A focused collision test with keys earned at the real F31 counter, not
    // evidence of reaching the clock: even a funded bump must never charge.
    let mut funded = super::key_bundle::at_counter();
    funded.confirm(StoryBeat::KeyBundleOffer).unwrap();
    funded.hero = loc(39, 1, 2);
    let wallet = funded.stats;
    for (at, dir, color) in [
        (loc(39, 1, 2), Up, DoorColor::Blue),
        (loc(39, 3, 8), Up, DoorColor::Yellow),
    ] {
        funded.hero = at;
        assert!(
            matches!(funded.step(dir), ActionResult::BlockedBy {blocker: Blocker::SealedGate(c)} if c == color)
        );
        assert_eq!((funded.hero, funded.stats), (at, wallet));
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn phasing_cannot_breach_the_clock_or_controller_but_corridor_doors_are_ordinary() {
    let mut r = load(ready()).unwrap();
    let tools = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let stats = r.stats;
    for (at, dir) in (3..=10)
        .map(|y| (loc(39, 8, y), Left))
        .chain((0..=7).map(|x| (loc(39, x, 2), Up)))
        .chain([(loc(39, 6, 1), Left)])
    {
        r.hero = at; // focused edge probes, including phasing from adjacent wall tiles
        assert!(matches!(
            r.step_with(dir, tools),
            ActionResult::Bumped | ActionResult::BlockedBy { .. }
        ));
        assert_eq!((r.hero, r.stats), (at, stats));
    }
    r.hero = loc(39, 9, 8);
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::Moved { .. }
    ));
    assert_eq!(r.stats, stats);
    assert_eq!(
        r.tower.floor(39).get([9, 7].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    r.hero = loc(39, 10, 1);
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::UnlinkedStair { stair: Stair::Up }
    ));
}
