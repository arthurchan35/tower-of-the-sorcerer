//! F48's lower gallery. The ordinary route earns the Pickaxe, Jade Sword and both
//! Blues from F1. Only the explicitly isolated boundary checks below edit stats.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, Shield,
    action::step_with_melee,
    melee::Ending,
    pickaxe_cache,
    stats::MAX_SAVED_STAT,
    wizard::{
        self, LOWER_WEST_GATE as GATE, LOWER_WEST_GEM as GEM, LOWER_WEST_KNIGHT as KNIGHT,
        LOWER_WEST_POTION as POTION,
    },
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn berth() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::jade_sword::landing();
            assert_eq!(
                pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero),
                Some(pickaxe_cache::JADE.wall)
            );
            r.follow("L3 R3 U9 L6 D4 L D4");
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
                (loc(48, 3, 3), 2412, 242, 251, 467, 1, 0)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}

#[test]
fn two_paid_yellows_then_eleven_ordinary_strikes_and_separate_prizes() {
    let mut r = berth();
    assert_eq!(r.tower.ordinary_berths(GATE).collect::<Vec<_>>(), [r.hero]);
    let mut expected = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    append(&mut expected, GATE, "empty");
    expected["hero"] = json!(GATE);
    expected["stats"]["yellow_keys"] = json!(0);
    assert_eq!(save(&r), expected);
    restore(&mut r);
    r.follow("U D");
    assert_eq!(save(&r), expected);
    let mut shown = false;
    let result = step_with_melee(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        Down,
        TurnRules::STANDARD,
        |plan, ending| {
            shown = true;
            assert!(matches!(ending, Ending::Field));
            assert_eq!(plan.initial_hp(), (2412, 180));
            assert_eq!(plan.len(), 11);
            for i in 0..plan.len() {
                let strike = plan.strike(i).unwrap();
                assert_eq!(strike.hero_attacks, i % 2 == 0);
                assert_eq!(
                    strike.damage,
                    if i == 10 {
                        20
                    } else if i % 2 == 0 {
                        32
                    } else {
                        179
                    }
                );
            }
        },
    );
    assert!(
        shown
            && matches!(result,ActionResult::Fought{at,outcome:CombatOutcome::PlayerWins{hp_lost:895,gold_gained:120},opened_gate:None,dialogue:None} if at==KNIGHT.at)
    );
    append(&mut expected, KNIGHT, "empty");
    expected["hero"] = json!(KNIGHT);
    expected["stats"]["health"] = json!(1517);
    expected["stats"]["gold"] = json!(587);
    assert_eq!(save(&r), expected);
    restore(&mut r);
    let mut bare = load(expected.clone()).unwrap();
    bare.follow("U5 R U4 R6 D10 R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((bare.hero, bare.stats.health), (loc(45, 9, 10), 1117));
    assert_eq!(
        bare.tower.floor(48).get(GEM.at),
        Some(&Tile::Item(ItemKind::DefenseGem(3)))
    );
    assert_eq!(
        bare.tower.floor(48).get(POTION.at),
        Some(&Tile::Item(ItemKind::Potion(500)))
    );
    restore(&mut bare);
    for gem_first in [true, false] {
        let mut branch = load(expected.clone()).unwrap();
        branch.follow("D");
        for gem in [gem_first, !gem_first] {
            let (direction, site, item) = if gem {
                (Left, GEM, ItemKind::DefenseGem(3))
            } else {
                (Right, POTION, ItemKind::Potion(500))
            };
            assert!(
                matches!(branch.step(direction),ActionResult::PickedUp{at,item:k} if at==site.at && k==item)
            );
            restore(&mut branch);
            branch.step(if gem { Right } else { Left });
        }
        let both = save(&branch);
        branch.follow("L R2 L");
        assert_eq!(save(&branch), both);
        assert_eq!(
            (branch.stats.health, branch.stats.defense, branch.stats.gold),
            (2017, 254, 587)
        );
    }
}

#[test]
fn every_lower_square_uses_the_same_flat_and_half_retreat_without_spending_ground_treasure() {
    let mut r = Run::new();
    super::super::f47_passage::open_eastern_test_route(&mut r.tower);
    let guard = loc(48, 6, 8);
    let original = |r: &Run, s: Location| *r.tower.floor(s.floor).get(s.at).unwrap();
    let guards = original(&r, guard);
    let east = wizard::POTION_GATE;
    let nw = wizard::NORTH_SHORTCUT;
    let east_door = original(&r, east);
    let west_door = original(&r, nw);
    let cells: Vec<_> = (0..11)
        .flat_map(|x| (0..11).map(move |y| loc(48, x, y)))
        .filter(|s| wizard::lower_west_footprint(s.at))
        .collect();
    assert_eq!(cells.len(), 7);
    for s in &cells {
        assert!(!wizard::west_footprint(s.at));
        assert!(s == &GATE || ((2..=4).contains(&s.at.col) && (0..=1).contains(&s.at.row)))
    }
    for paired in [false, true] {
        if paired {
            r.tower.set(guard, guards)
        } else {
            r.tower.clear(guard)
        }
        let factor = if paired { 2 } else { 1 };
        for e in [false, true] {
            if e {
                r.tower.clear(east)
            } else {
                r.tower.set(east, east_door)
            }
            for w in [false, true] {
                if w {
                    r.tower.clear(nw)
                } else {
                    r.tower.set(nw, west_door)
                }
                for mask in 0u8..8 {
                    for i in 0..3 {
                        let s = loc(48, 6 + i, 10);
                        if mask & (1 << i) != 0 {
                            r.tower.set(s, Tile::Item(ItemKind::Potion(200)))
                        } else {
                            r.tower.clear(s)
                        }
                    }
                    let pot = 200 * mask.count_ones() as i32;
                    let need = match (e, w) {
                        (true, true) => (401 - pot).max(1),
                        (true, false) => factor * (401 - pot).max(1),
                        (false, true) => (factor * 401 - pot).max(1),
                        (false, false) => factor * 401,
                    };
                    for &s in &cells {
                        assert_eq!(wizard::minimum_after(&r.tower, s, None), need);
                        r.stats.shield = None;
                        r.stats.health = need;
                        assert_eq!(wizard::arrival(&r.tower, s, &r.stats, 0, None), Ok(0));
                        r.stats.health -= 1;
                        assert_eq!(wizard::arrival(&r.tower, s, &r.stats, 0, None), Err(1));
                        r.stats.shield = Some(Shield::SacredShield);
                        r.stats.health = 1;
                        assert!(wizard::can_retreat(&r.tower, s, &r.stats));
                    }
                }
            }
        }
    }
}

#[test]
fn refusal_uses_actual_sword_loss_reserve_and_coin_aware_ceiling_before_committing() {
    let mut r = berth();
    r.stats.health = 400;
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(48, 3, 3), 1));
    r.stats.health = 401;
    assert!(matches!(r.step(Down), ActionResult::OpenedDoor { .. }));
    assert_eq!(r.hero, GATE);
    for (h, a, want) in [
        (1061, 242, "retreat"),
        (895, 242, "lethal"),
        (9999, 210, "impossible"),
    ] {
        r.stats.health = h;
        r.stats.attack = a;
        let before = save(&r);
        let result = step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Down,
            TurnRules::STANDARD,
            |_, _| panic!("no rejected combat animation"),
        );
        match want {
            "retreat" => assert!(matches!(
                result,
                ActionResult::WizardRefused { hp_needed: 235 }
            )),
            "lethal" => assert!(matches!(
                result,
                ActionResult::Fought {
                    outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
                    ..
                }
            )),
            _ => assert!(matches!(
                result,
                ActionResult::Fought {
                    outcome: CombatOutcome::Impossible,
                    ..
                }
            )),
        }
        assert_eq!(save(&r), before);
    }
    r.stats.attack = 242;
    r.stats.health = 1296; // exactly 401 after the five counters
    let before = save(&r);
    for coin in [false, true] {
        let mut r = load(before.clone()).unwrap();
        r.stats.has_lucky_coin = coin;
        let reward = if coin { 240 } else { 120 };
        r.stats.gold = MAX_SAVED_STAT - reward + 1;
        let stats = r.stats;
        assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
        assert_eq!((r.hero, r.stats), (GATE, stats));
        assert!(r.tower.floor(48).get(KNIGHT.at).is_some());
        r.stats.gold -= 1;
        assert!(
            matches!(r.step(Down),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{gold_gained,..},..} if gold_gained==reward)
        );
        assert_eq!((r.stats.health, r.stats.gold), (401, MAX_SAVED_STAT));
        r.follow("D");
        for (dir, site, gem) in [(Left, GEM, true), (Right, POTION, false)] {
            if gem {
                r.stats.defense = MAX_SAVED_STAT - 2
            } else {
                r.stats.health = MAX_SAVED_STAT - 499
            }
            let stats = r.stats;
            assert!(matches!(r.step(dir), ActionResult::SacredRoomLimit));
            assert_eq!(r.stats, stats);
            assert_eq!(r.hero, loc(48, 3, 0));
            assert!(r.tower.floor(48).get(site.at).is_some());
            if gem {
                r.stats.defense -= 1
            } else {
                r.stats.health -= 1
            }
            assert!(matches!(r.step(dir), ActionResult::PickedUp { .. }));
            assert_eq!(
                if gem { r.stats.defense } else { r.stats.health },
                MAX_SAVED_STAT
            );
            r.step(if gem { Right } else { Left });
        }
    }
}

#[test]
fn old_eras_or_unrooted_and_underfunded_new_claims_do_not_restore() {
    let mut r = berth();
    let entry = save(&r);
    r.step(Down);
    let paid = save(&r);
    r.step(Down);
    let won = save(&r);
    r.follow("D L R2");
    let looted = save(&r);
    let cells = [(3, 2), (3, 1), (2, 0), (4, 0), (2, 1), (3, 0), (4, 1)];
    for era in [
        "tower-f01-f50-v27",
        "tower-f01-f50-v26",
        "tower-f01-f50-v25",
    ] {
        let mut old = entry.clone();
        old["content"] = json!(era);
        assert_eq!(save(&load(old.clone()).unwrap()), entry);
        for &(x, y) in &cells {
            let mut bad = old.clone();
            bad["hero"] = json!(loc(48, x, y));
            assert!(load(bad).is_err());
            let mut bad = old.clone();
            append(&mut bad, loc(48, x, y), "empty");
            assert!(load(bad).is_err());
        }
    }
    for &(x, y) in &cells[1..] {
        let mut bad = paid.clone();
        bad["hero"] = json!(loc(48, x, y));
        assert!(load(bad).is_err());
    }
    for site in [GEM, POTION, loc(48, 2, 1), loc(48, 4, 1)] {
        let mut bad = paid.clone();
        append(&mut bad, site, "empty");
        assert!(load(bad).is_err());
    }
    for (site, refund) in [(GATE, 1), (wizard::WEST_YELLOW, 1), (loc(48, 3, 4), 0)] {
        let mut bad = looted.clone();
        drop_delta(&mut bad, site);
        bad["hero"] = json!(loc(48, 10, 1));
        bad["stats"]["yellow_keys"] = json!(refund);
        assert!(load(bad).is_err());
    }
    // F49's down stair cannot prove the F47 up route: even with the old Blue
    // refunded and the player outside the room, the local receipts must not load.
    let mut wrong_root = looted.clone();
    drop_delta(&mut wrong_root, wizard::NW_BLUE);
    wrong_root["stats"]["blue_keys"] = json!(1);
    wrong_root["hero"] = json!(loc(48, 10, 1));
    assert!(load(wrong_root).is_err());
    let mut refunded = paid.clone();
    refunded["stats"]["yellow_keys"] = json!(1);
    assert!(load(refunded).is_err());
    let mut weak = won.clone();
    weak["stats"]["health"] = json!(400);
    assert!(load(weak).is_err());
    let mut duplicate = won.clone();
    append(&mut duplicate, KNIGHT, "empty");
    assert!(load(duplicate).is_err());
    for (site, value) in [
        (loc(48, 3, 0), "empty"),
        (GEM, "large_potion"),
        (loc(48, 2, 2), "empty"),
        (loc(48, 1, 7), "empty"),
        (loc(48, 0, 2), "empty"),
    ] {
        let mut bad = paid.clone();
        append(&mut bad, site, value);
        assert!(load(bad).is_err(), "{site:?}");
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn development_toggles_cannot_phase_through_the_cache_or_spend_an_unowned_key() {
    let mut r = berth();
    let powers = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    r.stats.yellow_keys = 0;
    assert!(matches!(
        r.step_with(Down, powers),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.stats.yellow_keys = 1;
    assert!(matches!(
        r.step_with(Down, powers),
        ActionResult::OpenedDoor { .. }
    ));
    for d in [Left, Right] {
        assert!(matches!(r.step_with(d, powers), ActionResult::Bumped));
        assert_eq!(r.hero, GATE);
    }
    r.stats.has_pickaxe = true;
    assert_eq!(
        pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero),
        None
    );
    assert!(r.stats.has_pickaxe);
}
