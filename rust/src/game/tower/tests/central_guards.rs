//! Authentic F47 stair fixtures; use synthetic budgets only for exact rule boundaries.
use super::checkpoints::restore;
use super::east_entry::stair;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, Shield, wizard};
use serde_json::json;

const HOME: &str = "R U R6 D5 R3 D2 L3 D3 R3 U9";

#[test]
fn leaving_the_three_potions_for_the_return_makes_the_west_explorable() {
    let mut r = stair(true);
    r.follow("L U8 D2 L3"); // Pay the real northern blue, but claim none of its loot.
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (loc(48, 7, 7), 454, 0)
    );
    assert!(matches!(
        r.step(Left),
        ActionResult::GuardPulse { hp_lost: 227 }
    ));
    restore(&mut r); // A cold load on the midpoint is not a second arrival.
    r.follow("L2 U");
    assert_eq!((r.hero, r.stats.health), (loc(48, 4, 8), 227));
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Blue)
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("D2 L");
    assert_eq!(r.hero, loc(48, 3, 6));
    for (dir, expected) in [
        (Down, Blocker::SealedGate(DoorColor::Yellow)),
        (Left, Blocker::DormantEnemy(28)),
    ] {
        let before = save(&r);
        assert!(matches!(r.step(dir), ActionResult::BlockedBy {blocker} if blocker == expected));
        assert_eq!(save(&r), before);
    }
    restore(&mut r);
    r.follow("R U R");
    assert!(matches!(
        r.step(Right),
        ActionResult::GuardPulse { hp_lost: 114 }
    ));
    r.follow("R4");
    assert_eq!((r.hero, r.stats.health), (loc(48, 10, 7), 113));
    // Walking straight south is unsafe, but the paid cache is still accessible.
    r.follow("D2");
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 288 }
    ));
    assert_eq!(save(&r), before);
    r.follow("U5 L4");
    assert_eq!((r.hero, r.stats.health), (loc(48, 6, 10), 713));
    restore(&mut r);
    r.follow("R4 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 613));
    r.follow(HOME);
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 313));
}

#[test]
fn spent_potions_or_a_missing_blue_cannot_fund_a_second_half_or_an_optional_guard() {
    let mut r = stair(true);
    r.follow("L U9 L4 R4 D3 L2");
    assert_eq!((r.hero, r.stats.health), (loc(48, 8, 7), 1054));
    for dir in [Up, Down] {
        let before = save(&r);
        // Both eastern guards cost 980 HP. A mere combat win would strand us.
        assert!(matches!(
            r.step(dir),
            ActionResult::WizardRefused { hp_needed: 327 }
        ));
        assert_eq!(save(&r), before);
    }
    r.follow("L2");
    assert_eq!((r.hero, r.stats.health), (loc(48, 6, 7), 527));
    restore(&mut r);
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 275 }
    ));
    assert_eq!(save(&r), before);
    r.follow("R");
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 275 }
    ));
    assert_eq!(save(&r), before);
    r.follow("R3 D7");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 427));
    r.follow(HOME);
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 127));

    let mut r = stair(false);
    r.follow("L U6 L3");
    assert_eq!((r.hero, r.stats.health), (loc(48, 7, 7), 404));
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 398 }
    ));
    assert_eq!(save(&r), before);
    r.follow("R3 D7");
    r.follow(HOME);
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 4));
}

#[test]
fn ordinary_guard_combat_pays_its_own_gold_only_and_the_pair_depends_on_which_guard_died() {
    for (x, dir) in [(6, Up), (6, Down), (8, Up), (8, Down)] {
        let mut r = stair(true);
        r.follow("L U9 L4 R4 D3");
        r.stats.health = if x == 6 { 2762 } else { 1381 }; // Focused melee/retreat boundary.
        r.walk(Left, (10 - x) as usize);
        assert_eq!(r.stats.health, 1381);
        let gold = r.stats.gold;
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {
                    hp_lost: 980,
                    gold_gained: 100
                },
                opened_gate: None,
                dialogue: None,
                ..
            }
        ));
        assert_eq!((r.stats.health, r.stats.gold), (401, gold + 100));
        let dead = r.hero;
        restore(&mut r);
        assert!(r.tower.floor(48).get(dead.at).is_none());
        assert_eq!(
            r.tower.floor(48).get([7, 3].into()),
            Some(&Tile::Blocker(Blocker::MagicDoor))
        );
        r.step(if matches!(dir, Up) { Down } else { Up });
        if x == 6 {
            r.follow("L R");
            assert_eq!((r.hero, r.stats.health), (loc(48, 6, 7), 401));
        } else {
            r.follow("L");
            let before = save(&r);
            assert!(matches!(
                r.step(Left),
                ActionResult::WizardRefused { hp_needed: 401 }
            ));
            assert_eq!(save(&r), before);
        }
        assert_eq!(r.stats.gold, gold + 100);
    }
}

#[test]
fn every_partial_cache_uses_the_surviving_spells_not_an_unpaid_gate_or_double_counted_heal() {
    let mut r = Run::new();
    let sites = [
        loc(46, 9, 2),
        loc(47, 8, 6),
        loc(48, 9, 4),
        wizard::POTION_GATE,
    ];
    let tiles = sites.map(|s| *r.tower.floor(s.floor).get(s.at).unwrap());
    let potion = Tile::Item(ItemKind::Potion(200));
    for casters in 0..8 {
        for (i, &site) in sites[..3].iter().enumerate() {
            if casters & (1 << i) == 0 {
                r.tower.clear(site)
            } else {
                r.tower.set(site, tiles[i])
            }
        }
        let reserve = [100, 200, 100]
            .into_iter()
            .enumerate()
            .filter(|(i, _)| casters & (1 << i) != 0)
            .map(|(_, v)| v)
            .sum::<i32>();
        for paid in [false, true] {
            if paid {
                r.tower.clear(sites[3])
            } else {
                r.tower.set(sites[3], tiles[3])
            }
            for remaining in 0..=3 {
                for i in 0..3 {
                    let site = loc(48, 8 - i, 10);
                    if i < remaining {
                        r.tower.set(site, potion)
                    } else {
                        r.tower.clear(site)
                    }
                }
                let min = (reserve + 1 - if paid { remaining * 200 } else { 0 }).max(1);
                for (x, req, inbound) in [(4, 2 * min, 2 * min), (6, min, 2 * min), (8, min, min)] {
                    let at = loc(48, x, 7);
                    r.stats.health = req - 1;
                    assert!(!wizard::can_retreat(&r.tower, at, &r.stats));
                    r.stats.health = req;
                    assert!(wizard::can_retreat(&r.tower, at, &r.stats));
                    r.stats.health = inbound - 1;
                    assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Err(1));
                    r.stats.health = inbound;
                    assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Ok(0));
                }
            }
        }
    }
}

#[test]
fn previous_cap_rejects_center_even_on_empty_ground_and_latest_rejects_unreachable_guards() {
    let mut r = stair(true);
    r.follow("L U9 L4");
    let mut v1 = save(&r);
    v1["content"] = json!("tower-f01-f48-v1");
    assert!(load(v1.clone()).is_ok());
    for (x, y) in [(9, 7), (8, 7), (6, 7), (5, 7), (4, 8), (4, 6), (3, 6)] {
        let mut stale = v1.clone();
        stale["hero"] = json!(loc(48, x, y));
        assert!(load(stale).is_err());
    }
    for (x, y) in [(6, 6), (6, 8), (8, 6), (8, 8)] {
        let mut stale = v1.clone();
        stale["hero"] = json!(loc(47, 0, 9));
        append(&mut stale, loc(48, x, y), "empty");
        assert!(load(stale).is_err());
        let mut occupied = save(&r);
        occupied["hero"] = json!(loc(48, x, y));
        assert!(load(occupied).is_err());
    }
    for (x, floor_min) in [(7, 401), (6, 401), (5, 802)] {
        let mut v = save(&r);
        v["hero"] = json!(loc(48, x, 7));
        v["stats"]["health"] = json!(floor_min - 1);
        assert!(load(v.clone()).is_err());
        v["stats"]["health"] = json!(floor_min);
        assert!(load(v).is_ok());
    }
    let mut paid = stair(true);
    paid.follow("L U8 D2");
    let mut slot = save(&paid);
    slot["stats"]["health"] = json!(2);
    assert!(load(slot.clone()).is_ok());
    slot["content"] = json!("tower-f01-f48-v1");
    assert!(load(slot).is_err()); // v1 could not rely on an unclaimed potion.
}

#[test]
fn sacred_shield_is_the_only_immunity_to_the_real_walkable_half() {
    let mut r = stair(false);
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.health = 1;
    r.follow("L U6 L6 R6 D7");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 1));
}

#[cfg(feature = "dev-tools")]
#[test]
fn invulnerability_keeps_the_half_and_no_clip_never_crosses_adjacent_masonry() {
    let rules = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = stair(true);
    r.follow("L U8 D2 L3");
    assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::GuardPulse { hp_lost: 227 }
    ));
    assert!(matches!(
        r.step_with(Down, rules),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 100
            },
            opened_gate: None,
            ..
        }
    ));
    r.follow("U");
    assert_eq!((r.hero, r.stats.health), (loc(48, 6, 7), 227));
}
