//! Ordinary inputs from the Jade Sword route; only the named HP/Shield edge
//! cases change stats. Validate each snapshot from a pristine tower.
use super::*;
use crate::game::{jar::GOLDEN, story::StoryBeat::GoldenJarOffer, tower::master_key};

fn entry() -> Run {
    let mut r = super::super::f47_treasury::start();
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9 R");
    assert_eq!((r.hero, r.stats.health), (loc(46, 10, 9), 1831));
    r
}
fn south(r: &mut Run) {
    r.follow("D2 L7");
    assert_eq!(r.hero, SOUTH_BERTH);
}
fn current(r: &Run) -> Option<High> {
    capture(r.tower.floor(46)).unwrap()
}
fn both() -> Run {
    let mut r = entry();
    r.follow("L U L3 D L3 U L");
    assert_eq!(r.hero, BERTH);
    assert_eq!(current(&r), None);
    r.follow("D R3 U R3 D R");
    south(&mut r);
    r.follow("L3 U L U2");
    assert_eq!((r.hero, current(&r)), (PIN, Some(High::OnGate)));
    r
}
#[test]
fn southern_payment_prices_the_next_real_step_not_its_prizes() {
    let mut r = entry();
    south(&mut r);
    let original = save(&r);
    r.stats.yellow_keys = 0;
    let before = r.stats;
    assert!(matches!(
        r.step(Left),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!((r.hero, r.stats), (SOUTH_BERTH, before));
    r = load(original.clone()).unwrap();
    r.stats.health = 100;
    let before = r.stats;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), (SOUTH_BERTH, before));
    assert_eq!(
        r.tower.floor(46).get(SOUTH.at),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    for (hp, shield, damage) in [(101, None, 100), (1, Some(Shield::SacredShield), 0)] {
        let mut r = load(original.clone()).unwrap();
        r.stats.health = hp;
        r.stats.shield = shield;
        let before = r.stats;
        assert!(
            matches!(r.step(Left),ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==SOUTH.at)
        );
        assert_eq!(
            (r.hero, r.stats),
            (
                SOUTH_BERTH,
                PlayerStats {
                    yellow_keys: before.yellow_keys - 1,
                    ..before
                }
            )
        );
        r.step(Left);
        assert_eq!(
            (r.hero, r.stats.health, current(&r)),
            (SOUTH, hp - damage, None)
        );
        r.step(Right);
        assert_eq!((r.hero, r.stats.health), (SOUTH_BERTH, 1));
    }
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
        let mut r = load(original.clone()).unwrap();
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert_eq!(save(&r), original);
    }
}
#[test]
fn south_only_reaches_unchanged_jar_then_can_pay_golden_blue_in_reverse() {
    let mut r = entry();
    south(&mut r);
    r.follow("L3");
    assert_eq!(r.hero, APPRENTICE);
    restore(&mut r);
    r.follow("U2");
    assert_eq!((r.hero, current(&r)), (loc(46, 1, 9), None));
    r.follow("U R4");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys,
            current(&r)
        ),
        (loc(46, 4, 10), 1144, 607, 0, 2, Some(High::Defeated))
    );
    assert_eq!(
        r.tower.floor(46).get(GOLDEN_GATE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    for p in [GEM, POTION] {
        assert!(matches!(r.tower.floor(46).get(p.at), Some(Tile::Item(_))))
    }
    let ready = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::Dialogue(GoldenJarOffer)
    ));
    assert_eq!(save(&r), ready);
    let mut out = load(ready).unwrap();
    out.follow("D R3 U");
    assert_eq!(out.hero, loc(46, 7, 10));
    assert!(
        matches!(out.step(Right),ActionResult::OpenedDoor{at,color:DoorColor::Blue} if at==GOLDEN_GATE.at)
    );
    assert_eq!((out.hero, out.stats.blue_keys), (GOLDEN_GATE, 1));
    restore(&mut out);
    r.follow("L3 D3 R9 U3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (loc(45, 9, 10), 1144, 2)
    );
    restore(&mut r);
}
#[test]
fn east_poses_overlay_the_single_paid_yellow_and_need_two_independent_entries() {
    let mut r = both();
    let on = save(&r);
    assert_eq!(on["f46_northwest_high"], json!("on_gate"));
    assert_eq!(
        on["cells"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|d| d["site"] == json!(GATE))
            .collect::<Vec<_>>(),
        [&json!({"site":GATE,"value":"empty"})]
    );
    for (gate, key) in [
        (GATE, "yellow_keys"),
        (SOUTH, "yellow_keys"),
        (GOLDEN_GATE, "blue_keys"),
    ] {
        let mut v = on.clone();
        drop_delta(&mut v, gate);
        v["stats"][key] = json!(v["stats"][key].as_u64().unwrap() + 1);
        assert!(load(v).is_err(), "{gate:?}");
    }
    let mut missing = on.clone();
    drop_delta(&mut missing, APPRENTICE);
    assert!(load(missing).is_err());
    let mut old = on.clone();
    old["content"] = json!("tower-f01-f50-v49");
    assert!(load(old).is_err());
    let mut duplicate = on.clone();
    append(&mut duplicate, loc(46, 4, 10), "empty");
    duplicate["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|d| d["site"] == json!(loc(46, 4, 10)))
        .unwrap()["value"] = json!({"enemy":27});
    assert!(load(duplicate).is_err());
    let mut wrong = on.clone();
    wrong["hero"] = json!(GATE);
    assert!(load(wrong).is_err());
    let mut reverse = load(on).unwrap();
    reverse.follow("D2 R D R9 U2 L U L3 D L3 U");
    assert_eq!((reverse.hero, current(&reverse)), (BERTH, None));
    reverse.step(Left);
    assert_eq!(
        (reverse.hero, current(&reverse)),
        (GATE, Some(High::Pinned))
    );
    restore(&mut reverse);
    for (dest, expected) in [
        (ANCHOR, High::EastBerth),
        (GATE, High::AtJar),
        (BERTH, High::AtJar),
    ] {
        let h = r.stats.health;
        r.step(Right);
        assert_eq!(
            (r.hero, current(&r), r.stats.health),
            (dest, Some(expected), h - 200)
        );
        restore(&mut r);
    }
    assert_eq!(
        r.tower.floor(46).get(GOLDEN.site.at),
        Some(&Tile::Story(GoldenJarOffer))
    );
}
#[test]
fn a_fresh_artifact_opens_both_plain_connectors_not_the_reserved_north_gate() {
    let mut r = super::super::master_key::held();
    r.follow("D R2 U3 L4 D5 R9 U R U9 R");
    assert_eq!(r.hero, loc(46, 10, 9));
    let before = (r.hero, r.stats);
    assert_eq!(
        master_key::use_key(&mut r.tower, r.hero, &r.stats, TurnRules::STANDARD).ok(),
        Some(vec![SOUTH, loc(46, 6, 3)])
    );
    assert_eq!((r.hero, r.stats), before);
    assert_eq!(
        r.tower.floor(46).get(GATE.at),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    let snapshot = save(&r);
    assert_eq!(snapshot["master_key"]["catalogue"], json!("v51"));
    restore(&mut r);
    for ver in ["v48", "v49"] {
        let mut v = snapshot.clone();
        v["master_key"]["catalogue"] = json!(ver);
        assert!(load(v).is_err());
    }
}

#[test]
fn a_mobile_body_changes_the_only_exit_and_sacred_stops_future_pushes() {
    let mut r = both();
    r.step(Right);
    assert_eq!((r.hero, current(&r)), (ANCHOR, Some(High::EastBerth)));
    // Deliberately isolate the north exit to test the no-loot solver. The
    // current body at x3 blocks the only north checkout if frozen. Actual
    // arrivals move it to x4: two casts to reach x3, then one at (4,9)
    // on the original hall walk to the real exit.
    r.tower.set(SOUTH, Tile::Door(DoorColor::Yellow));
    r.stats.health = 600;
    let before = (r.hero, r.stats, current(&r));
    assert!(!can_retreat(&r.tower, r.hero, &r.stats));
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats, current(&r)), before);
    r.stats.health = 601;
    assert!(can_retreat(&r.tower, r.hero, &r.stats));
    let mut walk = both();
    walk.step(Right);
    walk.tower.set(SOUTH, Tile::Door(DoorColor::Yellow));
    walk.stats.health = 601;
    walk.follow("R2 D R3 U R3 D R U");
    assert_eq!((walk.hero, walk.stats.health), (loc(45, 9, 10), 1));
    r.stats.shield = Some(Shield::SacredShield);
    assert!(!can_retreat(&r.tower, r.hero, &r.stats));
    r.tower.clear(SOUTH);
    r.stats.health = 1;
    assert!(can_retreat(&r.tower, r.hero, &r.stats));
    let before = current(&r);
    r.step(Right);
    assert_eq!((r.hero, r.stats.health, current(&r)), (GATE, 1, before));
}
#[test]
fn later_high_cannot_erase_a_genuine_v49_spend_on_its_own_new_berth() {
    // Modeled old wire receipt; the native regression additionally obtains
    // this exact spend by pressing Y in an unmodified v49 executable.
    let mut r = super::super::master_key::held();
    r.follow("D R2 U3 L4 D5 R9 U R U9 L9 U9 R2 D3 L2");
    r.follow("D2 R2 D2 L2 D2 R2 L2 U2 R2 U2 L2 U2 R2 U3 L2 U D9 R9 L U L3 D L2 U");
    let berth = loc(46, 4, 10);
    let connector = loc(46, 6, 3);
    assert_eq!((r.hero, r.stats.yellow_keys), (berth, 4));
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f50-v49");
    old["master_key"] = json!({"origin":berth,"catalogue":"v49","doors":[[6,3]]});
    append(&mut old, connector, "empty");
    let mut r = load(old).unwrap();
    r.follow("L L D R3 U R3 D R");
    south(&mut r);
    r.follow("L3 U L U2 R2");
    assert_eq!((r.hero, current(&r)), (GATE, Some(High::AtJar)));
    let authentic = save(&r);
    assert_eq!(
        authentic["master_key"],
        json!({"origin":berth,"catalogue":"v49","doors":[[6,3]]})
    );
    restore(&mut r);
    restore(&mut r);
    let mut forged = authentic;
    forged["master_key"]["catalogue"] = json!("v50");
    assert!(load(forged).is_err());
}

fn north_first(r: &mut Run, take_gem: bool) {
    r.follow("L U L3 D L3 U L L L");
    assert_eq!((r.hero, current(r)), (ANCHOR, Some(High::Pinned)));
    r.follow(if take_gem { "D L D R" } else { "D2" });
    assert_eq!(r.hero, loc(46, 1, 8));
    r.step(Down);
    assert_eq!(r.hero, APPRENTICE);
    assert!(
        matches!(r.step(Right),ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==SOUTH.at)
    );
    assert_eq!(r.hero, APPRENTICE);
    restore(r);
}
fn closed_top(r: &Run) {
    assert_eq!(
        r.tower.floor(46).get([10, 8].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    assert_eq!(current(r), Some(High::Pinned));
}
#[test]
fn north_only_prices_the_pinned_return_before_fighting_the_bat_from_the_west() {
    let mut r = super::super::east_approach::first_f46();
    north_first(&mut r, true);
    r.follow("R6");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack),
        (loc(46, 7, 7), 812, 154)
    );
    let before = save(&r);
    r.stats.health = 764;
    let weak = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), weak);
    r.stats.health = 765;
    r.step(Right);
    assert_eq!((r.hero, r.stats.health), (loc(46, 8, 7), 201));
    closed_top(&r);
    restore(&mut r);
    r.follow("L7 U3 R2 D R3 U R3 D R U");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
    r = load(before).unwrap();
    r.follow("R3");
    closed_top(&r);
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(46, 10, 7), 248, 899, 4, 0)
    );
    r.follow("L9 U3 R2 D R3 U R3 D R U");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 48));
    restore(&mut r);
}
#[test]
fn original_f47_stairs_work_without_the_upper_east_yellow_and_charge_the_actual_return() {
    let mut r = super::super::east_approach::first_f43_funded();
    r.follow("D9 R9");
    north_first(&mut r, false);
    r.follow("R9 D7");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(47, 9, 0), 3007, 0, 2)
    );
    closed_top(&r);
    restore(&mut r);
    let upper = save(&r);
    let mut unsafe_return = upper.clone();
    unsafe_return["stats"]["health"] = json!(300);
    assert!(load(unsafe_return).is_err());
    let mut just = upper;
    just["stats"]["health"] = json!(301);
    let mut poor = load(just).unwrap();
    poor.follow("R U6 L9 U3 R2 D R3 U R3 D R U");
    assert_eq!((poor.hero, poor.stats.health), (loc(45, 9, 10), 1));
    restore(&mut poor);
    r.follow("R U6 L9 U3 R2 D R3 U R3 D R U");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 2707));
    closed_top(&r);
    restore(&mut r);
}
#[test]
fn the_earned_north_first_key_and_f47_treasury_share_the_paid_golden_blue() {
    let mut r = super::super::east_approach::first_f43_funded();
    // Bank the four real F42 keys (one initial hand-payment) and its separate
    // supplies before approaching F46; no Key-enabled refund funds its own use.
    r.follow("U R2 D3 L2 D2 R2 D2 L2 D2 R2");
    assert_eq!(r.hero, loc(42, 2, 0));
    r.follow("L2 U2 R2 U2 L2 U2 R2 U3 L2 U D9 R9");
    north_first(&mut r, false);
    r.follow("R9 D6 L D L4");
    assert_eq!(r.hero, master_key::BLUE);
    r.follow("L5 U5 R4 D3 L2 U");
    assert_eq!(r.hero, master_key::ITEM);
    assert!(r.tower.has_master_key());
    closed_top(&r);
    restore(&mut r);
    let mut rail = load(save(&r)).unwrap();
    rail.follow("D R2 U3 L4 D5 R9 U R U6 L9 U3");
    assert_eq!((rail.hero, current(&rail)), (ANCHOR, Some(High::Pinned)));
    let before = save(&rail);
    assert!(matches!(
        master_key::use_key(&mut rail.tower, rail.hero, &rail.stats, TurnRules::STANDARD),
        Err(master_key::Refusal::Ground)
    ));
    assert_eq!(save(&rail), before);
    assert_eq!(
        master_key::use_key(&mut r.tower, r.hero, &r.stats, TurnRules::STANDARD).ok(),
        Some(vec![loc(46, 6, 3)])
    );
    restore(&mut r);
    let paid = save(&r);
    // The only north path cannot precede its own artifact release; v49 also
    // could not spend from this pickup by treating the future South as paid.
    let mut cycle = paid.clone();
    cycle["master_key"]["doors"] = json!([[2, 7], [6, 3]]);
    cycle["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(cycle).is_err());
    let mut old = paid;
    old["master_key"]["catalogue"] = json!("v49");
    assert!(load(old).is_err());
    r.follow("D R2 U3 L4 D5 R9 U R D");
    assert_eq!(r.hero, loc(47, 9, 0));
    r.follow("L2 U3 R3 U2 L3 U5");
    assert_eq!(r.hero, crate::game::wizard::high::PIN);
    r.follow("R3 D2 U2 L9 D L");
    assert_eq!(r.hero, loc(47, 0, 9));
    r.follow("D4 R");
    assert_eq!(r.hero, crate::game::tower::f47_treasury::YELLOW);
    let done = save(&r);
    closed_top(&r);
    restore(&mut r);
    restore(&mut r);
    for (missing, key) in [
        (GOLDEN_GATE, "blue_keys"),
        (GATE, "yellow_keys"),
        (SOUTH, "yellow_keys"),
    ] {
        let mut bad = done.clone();
        drop_delta(&mut bad, missing);
        bad["stats"][key] = json!(bad["stats"][key].as_u64().unwrap() + 1);
        assert!(load(bad).is_err());
    }
}
