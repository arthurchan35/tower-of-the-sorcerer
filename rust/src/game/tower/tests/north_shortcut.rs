//! The main route replays the climb from F1. Only the explicitly labelled
//! threshold/forgery fixtures below alter HP or selected board cells directly.
use super::checkpoints::restore;
use super::east_approach::CacheRoute;
use super::northwest::at_pin;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, wizard};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn funded() -> Run {
    static ENTRY: OnceLock<Value> = OnceLock::new();
    let slot = ENTRY.get_or_init(|| {
        let mut r = at_pin(CacheRoute::FundNorthShortcut, false);
        r.follow("R3 D2 U2 L10");
        assert_eq!(
            (
                r.hero,
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold,
                r.stats.yellow_keys,
                r.stats.blue_keys
            ),
            (loc(48, 10, 1), 1288, 157, 211, 915, 2, 2)
        );
        save(&r)
    });
    load(slot.clone()).unwrap()
}

#[test]
fn two_earned_blues_bypass_the_half_to_the_real_stair_guard_and_home() {
    let mut r = funded();
    r.follow("U9 L6");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (loc(48, 4, 10), 1788, 1)
    );
    assert!(
        matches!(r.step(Down), ActionResult::OpenedDoor {at, color: DoorColor::Blue}
        if at == wizard::NORTH_SHORTCUT.at)
    );
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (wizard::NORTH_SHORTCUT, 1788, 0)
    );
    restore(&mut r);
    r.follow("D U D"); // Re-enter either side for free; no spell on the door.
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (loc(48, 4, 8), 1788, 0)
    );
    r.follow("D2 L4 D3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(48, 0, 3), 1132, 1005)
    );
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 636,
                gold_gained: 80
            },
            ..
        }
    ));
    r.follow("D");
    let before = save(&r);
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(49,1,0)));
    let at_red = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    assert_eq!(save(&r), at_red);
    restore(&mut r);
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(48,0,1)));
    assert_eq!(save(&r), before);
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(48, 0, 1), 496, 1085, 2)
    );
    restore(&mut r);
    r.follow("U5 R4 U4 R6 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 396));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (loc(45, 9, 10), 96, 0)
    );
    restore(&mut r);
}

#[test]
fn west_only_payment_counts_the_top_potions_before_the_half_not_after_it() {
    // Boundary fixture: ordinary inventory and both gates shut. Raise HP for the
    // west approach; then lower it to test the exact prospective Blue payment.
    let mut r = super::stair_approach::landing();
    r.stats.health = 1804;
    r.follow("U6 L6 U");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (loc(48, 4, 8), 852, 1)
    );
    r.stats.health = 201;
    let before = (r.hero, r.stats);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), before);
    assert_eq!(
        r.tower.floor(48).get(wizard::NORTH_SHORTCUT.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    r.stats.health = 202; // 202 + three real 200 potions = 802 before the half.
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.blue_keys, r.stats.health),
        (wizard::NORTH_SHORTCUT, 0, 202)
    );
    restore(&mut r);
    r.follow("U R");
    r.stats.health = 201; // The +200 on this step must not also count as a remaining potion.
    let before = (r.hero, r.stats);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), before);
    assert_eq!(
        r.tower.floor(48).get([6, 10].into()),
        Some(&Tile::Item(ItemKind::Potion(200)))
    );
    r.stats.health = 202;
    r.follow("R5"); // Including the rightmost top cell (10,10), above the unpaid east gate.
    assert_eq!((r.hero, r.stats.health), (loc(48, 10, 10), 802));
    restore(&mut r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    r.follow("L6 D3 R2");
    assert_eq!((r.hero, r.stats.health), (loc(48, 6, 7), 401));
    r.follow("R4 D7");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 301));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
    restore(&mut r);
}

#[test]
fn shortcut_thresholds_follow_actual_casters_guard_and_potion_occupancy() {
    let mut r = Run::new();
    super::super::f47_passage::open_eastern_test_route(&mut r.tower); // Pure threshold matrix, not a playthrough.
    let sites = [
        loc(46, 9, 2),
        loc(47, 8, 6),
        loc(48, 9, 4),
        loc(48, 6, 6),
        wizard::POTION_GATE,
        wizard::NORTH_SHORTCUT,
    ];
    let tiles = sites.map(|s| *r.tower.floor(s.floor).get(s.at).unwrap());
    for mask in 0..64 {
        for (i, &s) in sites.iter().enumerate() {
            if mask & (1 << i) == 0 {
                r.tower.clear(s)
            } else {
                r.tower.set(s, tiles[i])
            }
        }
        let min = 1 + [100, 200, 100]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| mask & (1 << i) != 0)
            .map(|(_, v)| v)
            .sum::<i32>();
        let half = if mask & 8 != 0 { 2 } else { 1 };
        let east = mask & 16 == 0;
        let shortcut = mask & 32 == 0;
        for n in 0..=3 {
            for i in 0..3 {
                let s = loc(48, 6 + i, 10);
                if i < n {
                    r.tower.set(s, Tile::Item(ItemKind::Potion(200)))
                } else {
                    r.tower.clear(s)
                }
            }
            let west = match (east, shortcut) {
                (true, true) => (min - 200 * n).max(1),
                (true, false) => half * (min - 200 * n).max(1),
                (false, true) => (half * min - 200 * n).max(1),
                (false, false) => half * min,
            };
            let top = if east {
                (min - 200 * n).max(1)
            } else if shortcut {
                west
            } else {
                min
            };
            let middle = if east { (min - 200 * n).max(1) } else { min };
            for (at, required, incoming) in [
                // F49 must compose the earlier-floor minimum: potions before
                // versus after the half matter even from another floor.
                (loc(49, 1, 0), west, 0),
                (loc(49, 4, 0), west, 200),
                (loc(49, 7, 0), west + 400, 0),
                (loc(48, 0, 3), west, 100),
                (loc(48, 4, 8), west, 0),
                (loc(48, 4, 10), top, 0),
                (loc(48, 10, 10), top, 0),
                (loc(48, 6, 7), middle, 0),
                (loc(48, 10, 8), middle, 0),
            ]
            .into_iter()
            .chain(shortcut.then_some((wizard::NORTH_SHORTCUT, top, 0)))
            {
                r.stats.health = required - 1;
                assert!(!wizard::can_retreat(&r.tower, at, &r.stats));
                r.stats.health += 1;
                assert!(wizard::can_retreat(&r.tower, at, &r.stats));
                let factor = if at == loc(48, 6, 7) { half } else { 1 };
                r.stats.health = factor * required + incoming - 1;
                assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Err(1));
                r.stats.health += 1;
                assert_eq!(
                    wizard::arrival(&r.tower, at, &r.stats, 0, None),
                    Ok(incoming)
                );
            }
        }
    }
}

#[test]
fn v5_and_later_record_the_paid_shortcut_and_neither_gate_is_a_new_flood_fill_origin() {
    let mut r = funded();
    let base = save(&r);
    for x in [4, 5, 9, 10] {
        // Both gates shut, no top potion claimed.
        let mut forged = base.clone();
        forged["hero"] = json!(loc(48, x, 10));
        assert!(load(forged).is_err());
    }
    r.follow("U9 L6");
    let east = save(&r);
    for rev in 1..=4 {
        let mut old = east.clone();
        old["content"] = json!(format!("tower-f01-f48-v{rev}"));
        assert!(load(old.clone()).is_ok()); // (4,10) was already reachable from east.
        old["hero"] = json!(wizard::NORTH_SHORTCUT);
        assert!(load(old).is_err());
    }
    r.follow("D");
    let paid = save(&r);
    let mut previous = paid.clone();
    previous["content"] = json!("tower-f01-f48-v5");
    assert_eq!(
        save(&load(previous).unwrap()),
        paid,
        "keep the v5 shortcut and northwest Bomb history"
    );
    let mut extra = paid.clone();
    extra["stats"]["blue_keys"] = json!(1);
    assert!(load(extra).is_err(), "the second debit cannot be refunded");
    for rev in 1..=4 {
        let mut old = paid.clone();
        old["content"] = json!(format!("tower-f01-f48-v{rev}"));
        old["hero"] = json!(loc(47, 0, 9)); // Even away from the new site.
        assert!(load(old).is_err());
    }
    // No F47 northwest payment or route: a balanced-looking new F48 door
    // cannot create its own flood-fill seed above an inaccessible staircase.
    let mut unreachable = base.clone();
    unreachable["hero"] = json!(loc(47, 3, 10));
    unreachable["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|v| v["site"] != json!(wizard::NW_BLUE));
    append(&mut unreachable, wizard::NORTH_SHORTCUT, "empty");
    assert!(load(unreachable).is_err());
    // Only the shortcut paid: with all three solid potions intact neither
    // the player nor a loot delta beyond the first one can be reached.
    let mut west = base;
    west["stats"]["blue_keys"] = json!(1);
    append(&mut west, wizard::NORTH_SHORTCUT, "empty");
    west["hero"] = json!(loc(48, 4, 10));
    assert!(load(west.clone()).is_ok());
    let mut no_path = west.clone();
    no_path["hero"] = json!(loc(48, 10, 10));
    assert!(load(no_path).is_err());
    append(&mut west, loc(48, 8, 10), "empty");
    assert!(load(west).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_no_clip_cannot_replace_the_unspent_shortcut_or_its_side_wall() {
    let mut r = super::stair_approach::landing();
    r.follow("U9 L6");
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let before = save(&r);
    assert!(matches!(
        r.step_with(Down, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
    assert_eq!(save(&r), before);
}
