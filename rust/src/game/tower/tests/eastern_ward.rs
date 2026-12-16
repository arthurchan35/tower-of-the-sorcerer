//! The ordinary F45 route funds exactly this door after the two upper east gates.
//! HP, shield and wallet substitutions below isolate resolver/restore boundaries.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, Shield,
    stats::MAX_SAVED_STAT,
    wizard::{self, WARD_GATE as GATE, WARD_HIGH as HIGH, WARD_POTION as POT},
};
use serde_json::json;

fn mouth() -> Run {
    let mut r = super::eastern_aisle::funded();
    r.follow("R D4 L");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(46, 9, 5), 1));
    restore(&mut r);
    r
}

fn pay(r: &mut Run) {
    let s = r.stats;
    assert!(
        matches!(r.step(Left), ActionResult::OpenedDoor { at, color: DoorColor::Yellow } if at == GATE.at)
    );
    assert_eq!(
        (r.hero, r.stats),
        (
            GATE,
            PlayerStats {
                yellow_keys: s.yellow_keys - 1,
                ..s
            }
        )
    );
}

#[test]
fn only_three_original_placements_and_two_genuine_pinned_cast_berths() {
    let mut r = mouth();
    let f = r.tower.floor(46);
    assert_eq!(f.get(GATE.at), Some(&Tile::Door(DoorColor::Yellow)));
    let Some(Tile::Enemy(high)) = f.get(HIGH.at) else {
        panic!("missing High Wizard at its authored cell");
    };
    assert_eq!(
        (
            high.id,
            high.stats.health,
            high.stats.attack,
            high.stats.defense,
            high.stats.gold
        ),
        (27, 200, 380, 130, 90),
    );
    assert_eq!(f.get(POT.at), Some(&Tile::Item(ItemKind::Potion(200))));
    for (berth, wall) in [((7, 5), (7, 3)), ((6, 4), (8, 4))] {
        assert!(f.get(loc(46, berth.0, berth.1).at).is_none());
        assert_eq!(f.get(loc(46, wall.0, wall.1).at), Some(&Tile::Wall));
    }
    for y in 0..11 {
        for x in 0..11 {
            let site = loc(46, x, y);
            assert_eq!(
                wizard::ward_alcove(site),
                [(6, 4), (6, 5), (7, 4), (7, 5), (8, 5)].contains(&(x, y))
            );
            let from_this_high =
                wizard::pulse(f, site.at, None) - wizard::pulse(f, site.at, Some(HIGH.at));
            // Adjacent masonry also has a nominal pulse, but no such arrival exists.
            if f.get(site.at) != Some(&Tile::Wall) {
                assert_eq!(
                    from_this_high,
                    if [(7, 5), (6, 4)].contains(&(x, y)) {
                        200
                    } else {
                        0
                    }
                );
            }
        }
    }
    let phase = TurnRules {
        no_clip: true,
        ..TurnRules::STANDARD
    };
    r.stats.health = 1;
    r.stats.yellow_keys = 0;
    let before = save(&r);
    assert!(matches!(
        r.step_with(Left, phase),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.stats.yellow_keys = 1;
    pay(&mut r);
    restore(&mut r);
    for (d, needed) in [(Left, 200), (Up, 0), (Down, 0)] {
        let before = save(&r);
        let result = r.step_with(d, phase);
        assert!(if needed > 0 {
            matches!(result,ActionResult::WizardRefused{ hp_needed } if hp_needed==needed)
        } else {
            matches!(result, ActionResult::Bumped)
        });
        assert_eq!(save(&r), before);
    }
    r.follow("R2 U5");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
    restore(&mut r);
}

#[test]
fn the_optional_potion_only_funds_its_own_step_and_assistance_cannot_pay_the_connector() {
    let mut r = mouth();
    pay(&mut r);
    r.stats.health = 200;
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 201;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert_eq!(r.stats.health, 1);
    restore(&mut r);
    let live = save(&r);
    r.follow("R");
    assert_eq!((r.hero, r.stats.health), (GATE, 1));
    r = load(live).unwrap();
    assert!(
        matches!(r.step(Left), ActionResult::PickedUp { at, item: ItemKind::Potion(200) } if at == POT.at)
    );
    assert_eq!(r.stats.health, 201);
    restore(&mut r);
    r.follow("R");
    assert_eq!(r.stats.health, 1);
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 200 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 400;
    r.follow("L");
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 401;
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert_eq!((r.hero, r.stats.health), (loc(46, 6, 4), 201));
    restore(&mut r);
    let inner = save(&r);
    let mut unsafe_inner = inner.clone();
    unsafe_inner["stats"]["health"] = json!(200);
    assert!(load(unsafe_inner).is_err());
    for d in [Down, Left] {
        let result = r.step_with(
            d,
            TurnRules {
                no_clip: true,
                ..TurnRules::STANDARD
            },
        );
        assert!(matches!(
            result,
            ActionResult::BlockedBy {
                blocker: Blocker::SealedGate(DoorColor::Yellow)
            } | ActionResult::Bumped
        ));
        assert_eq!(save(&r), inner);
    }
    r.follow("U R4 U5");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
    restore(&mut r);
    let mut shielded = mouth();
    shielded.stats.shield = Some(Shield::SacredShield);
    shielded.stats.health = 1;
    pay(&mut shielded);
    shielded.follow("L2 D U R4 U5");
    assert_eq!(
        (shielded.hero, shielded.stats.health),
        (loc(45, 9, 10), 201)
    );
}

#[test]
fn real_combat_clears_only_the_high_and_both_reward_caps_are_exact() {
    for (coin, award) in [(false, 90), (true, 180)] {
        let mut r = mouth();
        pay(&mut r);
        r.stats.health = 962;
        r.stats.attack = 192;
        r.stats.defense = 251;
        r.follow("L");
        assert_eq!(r.stats.health, 762);
        r.stats.has_lucky_coin = coin;
        r.stats.gold = MAX_SAVED_STAT - award + 1;
        let before = save(&r);
        assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
        assert_eq!(save(&r), before);
        r.stats.gold -= 1;
        assert!(matches!(
            r.step(Down),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { hp_lost: 387, gold_gained },
                opened_gate: None,
                dialogue: None,
                ..
            } if gold_gained == award
        ));
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (HIGH, 375, MAX_SAVED_STAT)
        );
        assert!(r.tower.floor(46).get(HIGH.at).is_none());
        r.follow("L");
        assert_eq!(r.hero, loc(46, 6, 4));
        assert_eq!(
            r.tower.floor(46).get(POT.at),
            Some(&Tile::Item(ItemKind::Potion(200)))
        );
        // Synthetic Coin tests reward math only, not an earned Coin receipt.
        if !coin {
            restore(&mut r);
        }
        r.stats.health = MAX_SAVED_STAT - 199;
        let before = save(&r);
        assert!(matches!(r.step(Up), ActionResult::SacredRoomLimit));
        assert_eq!(save(&r), before);
        r.stats.health -= 1;
        r.follow("U R4 U5");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (loc(45, 9, 10), MAX_SAVED_STAT, MAX_SAVED_STAT)
        );
        if !coin {
            restore(&mut r);
        }
    }
}

#[test]
fn current_receipts_need_the_true_lower_stair_berth_even_after_leaving_and_never_retrofit_v25() {
    let mut r = mouth();
    let before = save(&r);
    let mut old = before.clone();
    old["content"] = json!("tower-f01-f50-v25");
    assert_eq!(save(&load(old).unwrap()), before);
    pay(&mut r);
    r.stats.health = 500;
    let mut paid = save(&r);
    paid["hero"] = before["hero"].clone();
    // The unrelated lower (10,3) gate is still shut in this real paid run.
    assert!(r.tower.floor(46).get([10, 3].into()).is_some());
    assert!(load(paid.clone()).is_ok());
    for site in [GATE, loc(46, 7, 5), POT, loc(46, 6, 4), HIGH] {
        let mut historical = before.clone();
        historical["content"] = json!("tower-f01-f50-v25");
        historical["hero"] = json!(site);
        assert!(
            load(historical)
                .err()
                .unwrap()
                .to_string()
                .contains("F46 ward alcove was sealed"),
            "the content tag alone must reject a future hero or cell claim"
        );
        let mut unpaid = before.clone();
        unpaid["hero"] = json!(site);
        assert!(load(unpaid).is_err());
    }
    for site in [GATE, HIGH, POT] {
        let mut historical = before.clone();
        historical["content"] = json!("tower-f01-f50-v25");
        append(&mut historical, site, "empty");
        assert!(
            load(historical)
                .err()
                .unwrap()
                .to_string()
                .contains("F46 ward alcove was sealed"),
            "the content tag alone must reject a future hero or cell claim"
        );
    }
    for site in [HIGH, POT] {
        let mut unearned = before.clone();
        append(&mut unearned, site, "empty");
        assert!(load(unearned).is_err());
    }
    // Without either inner object cleared, no rooted path reaches (6,4).
    let mut pose = paid.clone();
    pose["hero"] = json!(loc(46, 6, 4));
    assert!(load(pose).is_err());
    for outer in [loc(46, 10, 6), loc(46, 10, 8)] {
        let mut unrooted = paid.clone();
        drop_delta(&mut unrooted, outer);
        unrooted["stats"]["yellow_keys"] = json!(1);
        unrooted["hero"] = json!(loc(45, 9, 10));
        assert!(load(unrooted).is_err());
    }
    let mut minted = paid.clone();
    minted["stats"]["yellow_keys"] = json!(1);
    assert!(load(minted).is_err());
    let mut undamageable = paid.clone();
    append(&mut undamageable, HIGH, "empty");
    undamageable["stats"]["attack"] = json!(130);
    assert!(load(undamageable).is_err());
    for (site, kind) in [
        (GATE, "empty"),
        (loc(46, 7, 5), "empty"),
        (loc(46, 6, 3), "empty"),
        (POT, "red_key"),
        (HIGH, "red_key"),
    ] {
        let mut fake = paid.clone();
        append(&mut fake, site, kind);
        assert!(load(fake).is_err());
    }
}
