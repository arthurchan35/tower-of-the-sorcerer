//! Walk from the ordinary healer/potion route. Only labeled boundary tests set
//! stats directly; no artificial equipment or currency funds the gameplay trace.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, Shield,
    action::step_with_melee,
    melee::Ending,
    stats::MAX_SAVED_STAT,
    story::StoryBeat::HealingOffer,
    wizard::{
        self,
        east_seal::{self, GUARDS, PLATE, SEAL, YELLOW},
    },
};
use serde_json::{Value, json};
use std::sync::OnceLock;

// An ordinary v25 F5 with the southeast gate paid and its potion collected.
fn potion() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            serde_json::from_str(include_str!(
                "../../../../tests/fixtures/f45-east-approach-v25.json"
            ))
            .unwrap()
        })
        .clone(),
    )
    .unwrap()
}
fn strong() -> Run {
    let mut r = potion();
    r.follow("U8 L");
    assert!(matches!(r.step(Left), ActionResult::Dialogue(HealingOffer)));
    assert!(r.confirm(HealingOffer).is_some());
    r.follow("R D7 L");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(45, 9, 1), 2955, 67)
    );
    r
}
fn check_guard(r: &mut Run, dir: Direction, last: bool) {
    let h = r.stats.health;
    let mut shown = false;
    let outcome = step_with_melee(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        dir,
        TurnRules::STANDARD,
        |p, k| {
            shown = true;
            assert!(matches!(k, Ending::Field));
            assert_eq!((p.initial_hp(), p.len()), ((h, 230), 3));
            for (i, damage) in [142, 196, 88].into_iter().enumerate() {
                let s = p.strike(i as u32).unwrap();
                assert_eq!((s.hero_attacks, s.damage), (i != 1, damage));
            }
        },
    );
    assert!(
        shown
            && matches!(outcome,ActionResult::Fought{opened_gate,dialogue:None,outcome:CombatOutcome::PlayerWins{hp_lost:196,gold_gained:100},..} if opened_gate == last.then_some(GateOpening::One(SEAL)))
    );
    assert_eq!(r.tower.floor(45).get(SEAL.at).is_none(), last);
    restore(r);
}
#[test]
fn real_paid_corridor_both_guard_orders_leave_separate_west_roster_intact() {
    for north_first in [true, false] {
        let mut r = strong();
        assert!(matches!(
            r.step(Left),
            ActionResult::OpenedDoor {
                color: DoorColor::Yellow,
                ..
            }
        ));
        assert_eq!(
            (r.hero, r.stats.health, r.stats.yellow_keys),
            (YELLOW, 2955, 0)
        );
        restore(&mut r);
        assert!(matches!(
            r.step(Left),
            ActionResult::GuardPulse { hp_lost: 1478 }
        ));
        let (first, second) = if north_first { (Up, Down) } else { (Down, Up) };
        check_guard(&mut r, first, false);
        r.step(second);
        assert_eq!((r.hero, r.stats.health), (PLATE, 1281));
        check_guard(&mut r, second, true);
        r.step(first);
        r.follow("L3");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (loc(45, 4, 1), 1085, 267)
        );
        assert!(matches!(
            r.step(Left),
            ActionResult::BlockedBy {
                blocker: Blocker::MagicDoor
            }
        ));
        for guard in wizard::west_seal::GUARDS {
            assert!(matches!(r.tower.floor(45).get(guard.at), Some(Tile::Enemy(e)) if e.id==30));
        }
        r.follow("R6 U3 L5 U6 L5");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (loc(43, 0, 1), 985, 267)
        );
        restore(&mut r);
    }
}
#[test]
fn non_sacred_repeats_and_weak_second_guard_refuses_before_retreat() {
    let mut s = strong();
    s.follow("L2 R L");
    assert_eq!((s.hero, s.stats.health), (PLATE, 738));
    restore(&mut s);
    let mut r = potion();
    r.follow("U L3");
    assert_eq!((r.hero, r.stats.health), (PLATE, 477));
    check_guard(&mut r, Up, false);
    r.step(Down);
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 16 }
    ));
    assert_eq!(save(&r), before);
    r.follow("R3 U3 L5 U6 L5");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(43, 0, 1), 181, 1167)
    );
    restore(&mut r);
}
#[test]
fn exact_midpoint_threshold_shield_caps_and_unassisted_berths() {
    let mut r = potion();
    r.follow("U L");
    for target in [YELLOW, GUARDS[0], GUARDS[1]] {
        let from = if target == YELLOW {
            loc(45, 9, 1)
        } else {
            PLATE
        };
        for flags in [(false, true), (true, false), (true, true)] {
            assert!(!east_seal::may_touch(
                &r.tower,
                from,
                target,
                TurnRules {
                    invulnerable: flags.0,
                    no_clip: flags.1
                }
            ));
        }
    }
    r.stats.health = 100;
    let before = (r.hero, r.stats);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), before);
    assert_eq!(
        r.tower.floor(45).get(YELLOW.at),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    r.stats.health = 201;
    r.step(Left);
    let p = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), p);
    r.stats.health = 202;
    assert!(matches!(
        r.step(Left),
        ActionResult::GuardPulse { hp_lost: 101 }
    ));
    assert_eq!(r.stats.health, 101);
    r.stats.shield = Some(Shield::SacredShield);
    r.follow("R L R L");
    assert_eq!(r.stats.health, 101);
    r.stats.shield = Some(Shield::KnightShield);
    r.stats.health = 500;
    r.stats.gold = MAX_SAVED_STAT - 99;
    let s = save(&r);
    assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
    assert_eq!(save(&r), s);
    r.stats.gold = MAX_SAVED_STAT - 100;
    r.step(Down);
    assert_eq!(r.stats.gold, MAX_SAVED_STAT);
}
#[test]
fn v29_and_earlier_cannot_claim_partial_or_noncausal_corridor_progress() {
    let mut r = strong();
    let near = save(&r);
    let old = |mut v: Value| {
        v["content"] = json!("tower-f01-f50-v29");
        v
    };
    assert_eq!(save(&load(old(near.clone())).unwrap()), near);
    r.follow("L2");
    let paid = save(&r);
    for x in 0..11 {
        for y in 0..11 {
            let site = loc(45, x, y);
            if east_seal::inside(site) {
                let mut fake = old(near.clone());
                fake["hero"] = json!(site);
                assert!(load(fake).is_err(), "{site:?}");
            }
        }
    }
    r.step(Down);
    let half = save(&r);
    r.follow("U U");
    let both = save(&r);
    for v in [&paid, &half, &both] {
        assert!(load(old(v.clone())).is_err());
        for unpaid in [wizard::SOUTHEAST_GATE, YELLOW, loc(45, 5, 9)] {
            let mut fake = v.clone();
            fake["hero"] = json!(loc(45, 1, 10));
            drop_delta(&mut fake, unpaid);
            fake["stats"]["yellow_keys"] = json!(1);
            // Erasing the *only* new receipt and returning to the old exterior
            // with the key restored is exactly the legitimate pre-payment prefix.
            if v == &paid && unpaid == YELLOW {
                assert!(load(fake).is_ok());
            } else {
                assert!(load(fake).is_err(), "missing {unpaid:?} in {:?}", v["hero"]);
            }
        }
        let mut refund = v.clone();
        refund["stats"]["yellow_keys"] = json!(1);
        assert!(load(refund).is_err());
    }
    let mut forged = half.clone();
    append(&mut forged, SEAL, "empty");
    assert!(load(forged).is_err());
    let mut missing = both.clone();
    drop_delta(&mut missing, SEAL);
    assert!(load(missing).is_err());
    let mut unreachable = half.clone();
    unreachable["hero"] = json!(loc(45, 5, 1));
    assert!(load(unreachable).is_err());
    let mut low = half;
    low["stats"]["health"] = json!(100);
    assert!(load(low).is_err());
    let mut western = both;
    append(&mut western, loc(45, 3, 1), "empty");
    assert!(load(western).is_err());
}
#[test]
fn a_right_opening_descriptor_cannot_be_reduced_or_moved_to_the_west() {
    let r = Run::new();
    let data: Value =
        serde_json::from_str(include_str!("../../../../assets/data/guard_gates.json")).unwrap();
    for i in 0..6 {
        let mut v = data.clone();
        let gate = &mut v["f45_east"];
        match i {
            0 => gate["door"]["at"] = json!([3, 1]),
            1 => gate["guards"][0]["at"] = json!([4, 0]),
            2 => gate["guards"][0]["enemy_id"] = json!(30),
            3 => {
                gate["guards"].as_array_mut().unwrap().pop();
            }
            4 => gate["guards"][1] = gate["guards"][0].clone(),
            _ => gate["effect"] = json!("reveal_red_key"),
        }
        assert!(
            serde_json::from_value::<GuardGates>(v)
                .unwrap()
                .validate(&r.tower.floors)
                .is_err()
        );
    }
}
