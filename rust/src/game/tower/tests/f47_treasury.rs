//! Genuine itinerary stops after the Jade Sword; synthetic stats are used
//! only for explicit cap, shield and exact-HP boundary cases.
use super::{
    super::f47_treasury::*,
    checkpoints::restore,
    jade_sword::landing,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{CombatOutcome, Shield, pickaxe_cache, stats::MAX_SAVED_STAT};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn start() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = landing();
            assert!(pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero).is_some());
            r.follow("L3 R3 D");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.yellow_keys,
                    r.stats.blue_keys
                ),
                (loc(47, 0, 9), 2131, 242, 2, 2)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}
fn blue(r: &mut Run) {
    r.follow("D4 R2 D2 R");
    assert_eq!(r.hero, BLUE);
}
fn at_right() -> Run {
    let mut r = start();
    blue(&mut r);
    r.follow("R2 U");
    assert_eq!(r.hero, YELLOW_KEY);
    r
}
fn fights(r: &mut Run, d: Direction, guard: Location, hp: i32, g: i32) {
    let before = r.stats;
    let mut plan = None;
    let result = crate::game::action::step_with_melee(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        d,
        TurnRules::STANDARD,
        |p, e| {
            assert!(e == crate::game::melee::Ending::Field);
            plan = Some(p);
        },
    );
    assert!(
        matches!(result,ActionResult::Fought{outcome:CombatOutcome::PlayerWins{hp_lost,gold_gained},opened_gate:None,dialogue:None,..} if (hp_lost,gold_gained)==(hp,g))
    );
    assert!(plan.is_some());
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (guard, before.health - hp, before.gold + g)
    );
    restore(r);
}
#[test]
fn both_optional_guards_and_four_separate_pickups_then_physical_f45() {
    let mut r = start();
    r.follow("D4 R");
    assert_eq!(
        (r.hero, r.stats.yellow_keys, r.stats.blue_keys),
        (YELLOW, 1, 2)
    );
    restore(&mut r);
    r.step(Right);
    fights(&mut r, Up, BAT, 139, 50);
    r.follow("U");
    assert_eq!(r.hero, loc(47, 2, 7));
    r.follow("D4 R");
    assert_eq!(
        (r.hero, r.stats.yellow_keys, r.stats.blue_keys),
        (BLUE, 1, 1)
    );
    restore(&mut r);
    for (d, p) in [
        (Right, ATTACK),
        (Right, DEFENSE),
        (Up, YELLOW_KEY),
        (Left, BLUE_KEY),
    ] {
        assert!(matches!(r.step(d), ActionResult::PickedUp { .. }));
        assert_eq!(r.hero, p);
        restore(&mut r);
    }
    r.follow("R U");
    assert_eq!((r.hero, r.stats.health), (loc(47, 5, 5), 1892));
    fights(&mut r, Up, APPRENTICE, 116, 80);
    assert_eq!(
        (
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (1776, 245, 254, 517, 2, 2)
    );
    // The historical Blue route may return below the newly live caster.
    r.follow("D3 L3 U2 L2 U4");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 1776));
    r.follow("U D R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1476));
    restore(&mut r);
}
#[test]
fn partial_refund_order_prices_real_fight_free_loot_free_retreat_on_move_and_reload() {
    let mut r = at_right();
    // Original Yellow pickup leaves the Blue refund solid. Enter the right apron.
    r.stats.health = 501;
    r.follow("U");
    assert_eq!((r.hero, r.stats.health), (loc(47, 5, 5), 401));
    r.stats.health = 400;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    r.stats.health = 401;
    r.step(Left);
    assert_eq!(r.hero, loc(47, 4, 5));
    restore(&mut r);
    let j = save(&r);
    let mut bad = j.clone();
    bad["stats"]["health"] = 400.into();
    assert!(load(bad).is_err());
    r.stats.health = 700;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    r.stats.health = 701;
    r.step(Up);
    assert_eq!((r.hero, r.stats.health), (loc(47, 4, 6), 401));
    restore(&mut r);
    r.follow("D R D2 L4 U2 L2 U4 R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
    restore(&mut r);
    let mut r = load(j).unwrap();
    r.follow("D U");
    assert_eq!(r.hero, loc(47, 4, 5));
    r.stats.health = 600;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    r.stats.health = 601;
    r.step(Up);
    assert_eq!((r.hero, r.stats.health), (loc(47, 4, 6), 301));
    restore(&mut r);
}
#[test]
fn caps_shield_and_developer_do_not_debit_or_waive_keys_and_combat() {
    let mut r = start();
    r.follow("D4");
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
        let j = save(&r);
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!(save(&r), j);
    }
    r.stats.health = 300;
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    r.stats.health = 301;
    r.follow("R2 D2 R");
    assert_eq!(r.hero, BLUE);
    r.stats.attack = MAX_SAVED_STAT - 2;
    assert!(matches!(r.step(Right), ActionResult::SacredRoomLimit));
    assert_eq!(r.hero, BLUE);
    r.stats.attack = 242;
    r.step(Right);
    r.stats.defense = MAX_SAVED_STAT - 2;
    assert!(matches!(r.step(Right), ActionResult::SacredRoomLimit));
    r.stats.defense = 251;
    r.stats.blue_keys = MAX_SAVED_STAT as u32;
    assert!(matches!(r.step(Up), ActionResult::KeyLimit));
    r.stats.blue_keys = 1;
    r.follow("U R");
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.health = 1;
    r.step(Up);
    assert_eq!((r.hero, r.stats.health), (loc(47, 5, 5), 1));
    r.stats.health = 1000;
    r.stats.has_lucky_coin = true;
    r.stats.gold = MAX_SAVED_STAT - 159;
    assert!(matches!(r.step(Up), ActionResult::CombatRewardLimit));
    r.stats.gold -= 1;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 160,
                ..
            },
            ..
        }
    ));
    assert_eq!(r.stats.gold, MAX_SAVED_STAT);
}
#[test]
fn room_claims_need_prior_local_frontier_v43_and_authentic_stair_prefix() {
    let r = at_right();
    let j = save(&r);
    for g in [
        ATTACK,
        BLUE,
        YELLOW,
        crate::game::wizard::NW_YELLOW,
        crate::game::wizard::NW_BLUE,
        loc(46, 10, 3),
        crate::game::wizard::high::ANCHOR,
    ] {
        let mut bad = j.clone();
        drop_delta(&mut bad, g);
        if let Some(Tile::Door(c)) = Tower::bundled().unwrap().floor(g.floor).get(g.at) {
            let k = if *c == DoorColor::Yellow {
                "yellow_keys"
            } else {
                "blue_keys"
            };
            bad["stats"][k] = (bad["stats"][k].as_u64().unwrap() + 1).into();
        }
        assert!(load(bad).is_err(), "{g:?}");
    }
    let mut bad = j.clone();
    bad["content"] = "tower-f01-f50-v42".into();
    assert!(load(bad).is_err());
    let mut bad = j.clone();
    append(&mut bad, loc(47, 4, 5), "wall");
    assert!(load(bad).is_err());
    let mut bad = j.clone();
    bad["hero"] = json!(loc(47, 5, 7));
    assert!(load(bad).is_err());
    let mut bad = j.clone();
    drop_delta(&mut bad, YELLOW_KEY);
    bad["stats"]["yellow_keys"] = 1.into();
    bad["hero"] = json!(loc(47, 4, 5));
    assert!(load(bad).is_err());
    let mut bad = j;
    bad["stats"]["attack"] = 183.into();
    assert!(
        load(bad).is_err(),
        "the +3 gem and +50 Jade cannot fund their prerequisite east High"
    );
}

#[test]
fn old_casters_and_sacred_shield_change_only_their_real_reserve() {
    let mut r = at_right();
    let here = loc(47, 4, 5);
    r.follow("U L");
    assert_eq!(r.hero, here);
    let old = save(&r);
    for (gone47, gone46, wizard, min) in [
        (false, false, false, 401),
        (true, false, false, 201),
        (false, true, false, 301),
        (true, true, false, 101),
        (false, false, true, 301),
    ] {
        let mut t = load(old.clone()).unwrap();
        if gone47 {
            t.tower.clear(loc(47, 8, 6));
        }
        if gone46 {
            t.tower.clear(loc(46, 9, 2));
        }
        if wizard {
            t.tower.clear(APPRENTICE);
        }
        let reserve = crate::game::wizard::minimum_after(&t.tower, here, None);
        assert_eq!(reserve, min);
        t.stats.health = min - 1;
        assert!(!crate::game::wizard::can_retreat(&t.tower, here, &t.stats));
        t.stats.health = min;
        assert!(crate::game::wizard::can_retreat(&t.tower, here, &t.stats));
        t.stats.health = 1;
        t.stats.shield = Some(Shield::SacredShield);
        assert!(crate::game::wizard::can_retreat(&t.tower, here, &t.stats));
    }
}

#[test]
fn non_circular_joint_blue_and_yellow_credit_can_use_later_refunds_but_not_as_payers() {
    // First stage with only the mandatory prior Blue paid. A two-key net
    // F41 contribution costs one Yellow and another independent East Blue.
    for (n, outside, blue, ok) in [
        (0, 13, 1, true),
        (3, 13, 1, true),
        (3, 11, 1, false),
        (3, 10, 2, false),
        (3, 11, 2, true),
        (2, 12, 2, true),
        (1, 12, 2, false),
    ] {
        assert_eq!(funded(outside, n, blue, false, false, 0, 0), ok);
        // The deeper Blue adds exactly one requirement; F2 adds another if needed.
        assert_eq!(funded(outside, n, blue + 2, true, true, 0, 0), ok);
    }
}

#[test]
fn the_earlier_f43_crossing_can_be_bought_without_a_blue_but_not_an_undefeated_high() {
    let mut r = super::east_approach::first_f43_funded();
    let base = Tower::bundled().unwrap();
    r.follow("D R R R R"); // West Yellow paid, displaced High remains on its rail.
    assert_eq!(no_blue_crossing(&r.tower, &base, r.stats.attack), None);
    r.follow("D D L3 D6");
    assert_eq!(r.hero, loc(45, 1, 10));
    assert_eq!(no_blue_crossing(&r.tower, &base, r.stats.attack), Some(1));
    assert_eq!(no_blue_crossing(&r.tower, &base, 130), None);
    assert_eq!(
        r.tower.floor(43).get([0, 7].into()),
        Some(&Tile::Door(DoorColor::Blue))
    );
}

mod crossover;
mod payment;
