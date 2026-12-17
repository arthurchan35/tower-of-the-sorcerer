//! Replay from the committed native v22 slot via the F47 sale, F37 treasury
//! and original stairs. No stats, keys or tiles are injected in the main route.
use super::{
    checkpoints::restore,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    CombatOutcome, Shield, earthquake,
    flyer::{self, Flyer, Refusal},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn previous() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::earthquake_scroll::treasury();
            assert_eq!(
                earthquake::use_scroll(&mut r.tower, r.hero, TurnRules::STANDARD).len(),
                45
            );
            r.follow("R5 D4 R2 L2 U4 L6 R9 L D3 R D2 L D2 R D2 L3 U L U9 D9 U R U5 L3 U4 L2 D9");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.gold,
                    r.stats.yellow_keys,
                    r.stats.red_keys
                ),
                (loc(45, 1, 10), 1592, 21, 2, 2)
            );
            let mut old = save(&r);
            old.as_object_mut().unwrap().remove("visited_f42"); // Not recorded by this historical release.
            old["content"] = "tower-f01-f50-v2".into();
            old
        })
        .clone(),
    )
    .unwrap()
}
pub(super) fn berth() -> Run {
    let mut r = previous();
    let start = r.stats;
    r.follow("R4 D6 L4 D3");
    assert_eq!(
        (r.hero, r.tower.flyer, r.stats),
        (
            flyer::ITEM,
            Some(Flyer::Held),
            PlayerStats {
                yellow_keys: 1,
                red_keys: 1,
                ..start
            }
        )
    );
    restore(&mut r);
    let held = save(&r);
    assert_eq!(cast(&mut r, TurnRules::STANDARD), Err(Refusal::Ground));
    assert_eq!(save(&r), held);
    r.follow("U3 R4 U6 L5");
    assert_eq!(r.hero, flyer::RETURN);
    r
}
fn cast(r: &mut Run, rules: TurnRules) -> Result<(), Refusal> {
    flyer::cast(&mut r.tower, &mut r.hero, &r.stats, rules)
}
fn spend(r: &mut Run) {
    cast(r, TurnRules::STANDARD).unwrap();
    assert_eq!((r.hero, r.tower.flyer), (flyer::ENTRY, Some(Flyer::Spent)));
}
fn guard(r: &mut Run, dir: Direction, last: bool) {
    assert!(
        matches!(r.step(dir),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{hp_lost:0,gold_gained:200},opened_gate,..} if opened_gate==last.then_some(GateOpening::One(flyer::SEAL)))
    );
}

#[test]
fn one_trip_two_real_guards_four_separate_potions_and_a_protected_live_spell() {
    let mut r = berth();
    let before = r.stats;
    spend(&mut r);
    restore(&mut r);
    assert_eq!(r.tower.floor(44).iter().count(), 27); // 28 authored entries incl. the marker
    r.follow("D9 R3");
    guard(&mut r, Up, false);
    restore(&mut r);
    r.follow("R");
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    guard(&mut r, Right, true);
    restore(&mut r);
    r.follow("L U3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.defense, r.stats.shield),
        (flyer::SHIELD, 1792, 532, Some(Shield::SacredShield))
    );
    restore(&mut r);
    for (path, hp) in [("L", 1992), ("R2", 2192), ("L U", 2392)] {
        r.follow(path);
        assert_eq!(r.stats.health, hp);
        restore(&mut r);
    }
    let all = PlayerStats {
        health: before.health + 800,
        gold: before.gold + 400,
        defense: before.defense + 100,
        shield: Some(Shield::SacredShield),
        ..before
    };
    assert_eq!(r.stats, all);
    r.follow("D5 L5 U9");
    assert_eq!(r.hero, loc(45, 1, 10));
    restore(&mut r);
    r.follow("L");
    let spent = save(&r);
    assert_eq!(cast(&mut r, TurnRules::STANDARD), Err(Refusal::Ground));
    assert_eq!(save(&r), spent);
    r.follow("U8 R U R9 D6");
    let hp = r.stats.health;
    assert!(matches!(r.step(Left), ActionResult::Moved { .. }));
    assert_eq!((r.hero, r.stats.health), (loc(43, 9, 4), hp));
    assert!(matches!(r.tower.floor(43).get([8,4].into()),Some(Tile::Enemy(e)) if e.id==26));
    restore(&mut r);
    // Same final save may name a lower shield earned later, without refunding its +100.
    let mut lower = save(&r);
    lower["stats"]["shield"] = json!(Shield::KnightShield);
    let mut lower = load(lower).unwrap();
    let base = lower.stats;
    lower.follow("R L");
    assert_eq!(
        (lower.stats.defense, lower.stats.health),
        (base.defense, base.health - 100)
    );
}

#[test]
fn unrelated_guards_never_open_the_vault_and_optional_exit_forfeits_the_visit() {
    let mut r = berth();
    spend(&mut r);
    assert_eq!(
        r.tower.floor(44).get(flyer::SEAL.at),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
    assert_eq!(r.tower.defeat_enemy(flyer::GUARDS[0], 31).0, None);
    r.follow("D9 R5");
    guard(&mut r, Up, false);
    r.step(Left);
    guard(&mut r, Left, true);
    let mut early = berth();
    spend(&mut early);
    early.follow("L L");
    assert_eq!(early.hero, flyer::RETURN);
    restore(&mut early);
    assert!(cast(&mut early, TurnRules::STANDARD).is_err());
    assert!(early.tower.floor(44).get(flyer::SHIELD.at).is_some());
    assert_eq!(
        early.tower.links.values().filter(|s| s.floor == 44).count(),
        0
    );
}

#[test]
fn attack_equality_hp_equality_unrooted_pose_dev_assist_and_overflow_never_spend() {
    let mut r = berth();
    r.stats.attack = 360;
    assert_eq!(
        cast(&mut r, TurnRules::STANDARD),
        Err(Refusal::Unsafe(None))
    );
    r.stats.attack = 450;
    r.stats.defense = 459;
    r.stats.health = 2; // 2 hits each, one counter of 1 per guard
    let before = save(&r);
    assert_eq!(
        cast(&mut r, TurnRules::STANDARD),
        Err(Refusal::Unsafe(Some(1)))
    );
    assert_eq!(save(&r), before);
    r.stats.health = 3;
    for rules in [
        TurnRules {
            invulnerable: true,
            no_clip: false,
        },
        TurnRules {
            invulnerable: false,
            no_clip: true,
        },
    ] {
        assert_eq!(cast(&mut r, rules), Err(Refusal::Ground));
    }
    r.hero = loc(43, 1, 3);
    assert_eq!(cast(&mut r, TurnRules::STANDARD), Err(Refusal::Ground)); // masonry
    r.hero = flyer::RETURN;
    r.stats.gold = 999_601;
    assert_eq!(cast(&mut r, TurnRules::STANDARD), Err(Refusal::Purse));
    r.stats.gold = 999_600;
    spend(&mut r);
    r.follow("D9 R3");
    let assist = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    assert!(matches!(
        r.step_with(Up, assist),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 1, .. },
            ..
        }
    ));
    r.step(Right);
    assert!(matches!(
        r.step_with(Up, assist),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert!(matches!(
        r.step_with(Right, assist),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 1, .. },
            ..
        }
    ));
    assert_eq!((r.stats.health, r.stats.gold), (1, 1_000_000));
}

#[test]
fn f45_pocket_reserves_both_live_spells_before_paying_or_taking_the_flyer() {
    // Edge fixture only: the four original casters give 300 at (5,8), 300 at (5,6).
    let mut r = previous();
    r.follow("R4 D6 L");
    assert_eq!(r.hero, loc(45, 4, 4));
    let board = Tower::bundled().unwrap();
    for at in [[4, 6], [6, 6], [4, 8], [6, 8]] {
        let s = loc(45, at[0], at[1]);
        r.tower.set(s, *board.floor(45).get(s.at).unwrap());
    }
    r.stats.health = 600;
    r.stats.yellow_keys = 1;
    r.stats.red_keys = 1;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(45, 4, 4), 1));
    r.stats.health += 1;
    r.follow("L3");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(45, 1, 4), 0));
    r.stats.health -= 1;
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(r.stats.red_keys, 1);
    r.stats.health += 1;
    r.follow("D2");
    assert_eq!(r.hero, loc(45, 1, 2));
    r.stats.health -= 1;
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert!(r.tower.flyer.is_none());
    r.stats.health += 1;
    r.step(Down);
    assert!(r.tower.has_flyer());
    for x in [3, 6] {
        assert_eq!(
            r.tower.floor(45).get([x, 1].into()),
            Some(&Tile::Blocker(Blocker::MagicDoor))
        );
    }
}

#[test]
fn receipt_and_claims_are_rooted_outside_first_never_in_the_vault_or_a_legacy_tag() {
    let fresh = save(&previous());
    let mut r = berth();
    let held = save(&r);
    spend(&mut r);
    let entered = save(&r);
    r.follow("D9 R3 U R2 L U3");
    let claimed = save(&r);
    for tag in ["tower-f01-f50-v2", "tower-f01-f50-v1", "tower-f01-f49-v8"] {
        for original in [&held, &entered, &claimed] {
            let mut v = original.clone();
            v["content"] = tag.into();
            assert!(load(v).is_err(), "{tag}");
        }
        let mut past = fresh.clone();
        past["content"] = tag.into();
        past["hero"] = json!(loc(45, 0, 4));
        assert!(load(past).is_err());
    }
    let mut bare = fresh.clone();
    bare["flyer"] = json!(Flyer::Spent);
    bare["hero"] = json!(flyer::ENTRY);
    assert!(load(bare).is_err());
    for (site, refund) in [
        (flyer::YELLOW, Some("yellow_keys")),
        (flyer::RED, Some("red_keys")),
        (flyer::ITEM, None),
        (loc(45, 5, 5), Some("yellow_keys")),
    ] {
        let mut v = entered.clone();
        drop_delta(&mut v, site);
        if let Some(key) = refund {
            v["stats"][key] = (v["stats"][key].as_u64().unwrap() + 1).into();
        }
        assert!(load(v).is_err(), "{site:?}"); // F44 cannot seed the F45 source
    }
    let mut weak = entered.clone();
    weak["stats"]["attack"] = 360.into();
    assert!(load(weak).is_err());
    let mut duplicate = held.clone();
    duplicate["flyer"] = json!(["held", "spent"]);
    assert!(load(duplicate).is_err());
    let mut h = held.clone();
    h["hero"] = json!(flyer::ENTRY);
    assert!(load(h).is_err());
    let mut door = entered.clone();
    append(&mut door, flyer::SEAL, "empty");
    assert!(load(door).is_err());
    let mut prize = entered.clone();
    append(&mut prize, flyer::SHIELD, "empty");
    prize["stats"]["shield"] = json!(Shield::SacredShield);
    assert!(load(prize).is_err());
    let mut no_seal = claimed.clone();
    drop_delta(&mut no_seal, flyer::SEAL);
    assert!(load(no_seal).is_err());
    let mut one = claimed.clone();
    drop_delta(&mut one, flyer::GUARDS[1]);
    assert!(load(one).is_err());
    let mut no_gear = claimed.clone();
    drop_delta(&mut no_gear, flyer::SHIELD);
    assert!(load(no_gear).is_err());
    let mut low = claimed.clone();
    low["stats"]["defense"] = 99.into();
    assert!(load(low).is_err());
    let mut carried = claimed;
    carried["flyer"] = json!(Flyer::Held);
    assert!(load(carried).is_err());
}

#[test]
fn a_later_ground_shield_changes_immunity_not_the_earned_sacred_bonus() {
    // Isolate the already-shared, cumulative equipment rule. Trigger the real
    // F9 Iron Shield pickup, then step beside the live F43 Apprentice.
    let mut r = Run::new();
    r.hero = loc(9, 7, 4);
    r.stats.defense = 532;
    r.stats.shield = Some(Shield::SacredShield);
    assert!(matches!(
        r.step(Right),
        ActionResult::PickedUp {
            item: ItemKind::Shield {
                kind: Shield::IronShield,
                defense_bonus: 10
            },
            ..
        }
    ));
    assert_eq!(
        (r.stats.shield, r.stats.defense),
        (Some(Shield::IronShield), 542)
    );
    r.hero = loc(43, 10, 4);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
}

mod playback;
