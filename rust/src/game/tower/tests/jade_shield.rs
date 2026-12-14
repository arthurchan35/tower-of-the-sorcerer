//! Real F42 supplies fund F43's northern passage. Only corruption and explicitly
//! labeled affordability fixtures below modify a slot.
use super::super::foothold::{JADE_SHIELD, f43_jade_approach};
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome::PlayerWins, Shield, resolve_combat};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn entrance() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::north_black_knight::approach();
            r.follow("L5 D2 R2 D2 L2 R2 U2 L2 U2 R2 U3 L2 U");
            assert_eq!(r.hero, loc(43, 0, 9));
            assert!(r.stats.yellow_keys >= 3);
            let mut v = save(&r);
            v["content"] = json!("tower-f01-f49-v8");
            v
        })
        .clone(),
    )
    .unwrap()
}

fn omit(v: &mut Value, site: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn three_paid_doors_two_normal_fights_and_a_separate_permanent_pickup() {
    let mut r = entrance();
    let base = r.stats;
    r.follow("R U");
    let mut lost = 0;
    for x in 2..=8 {
        let at = TilePos::new(x, 10);
        let tile = r.tower.floor(43).get(at).cloned();
        let before = r.stats;
        let result = r.step(Right);
        match tile {
            Some(Tile::Door(DoorColor::Yellow)) if matches!(x, 2 | 6 | 7) => {
                assert!(matches!(
                    result,
                    ActionResult::OpenedDoor {
                        color: DoorColor::Yellow,
                        ..
                    }
                ));
                assert_eq!(
                    r.stats,
                    PlayerStats {
                        yellow_keys: before.yellow_keys - 1,
                        ..before
                    }
                );
            }
            Some(Tile::Enemy(e)) if matches!((x, e.id), (4, 28) | (8, 31)) => {
                let battle = resolve_combat(&before, &e, TurnRules::STANDARD);
                let PlayerWins {
                    hp_lost,
                    gold_gained,
                } = battle
                else {
                    panic!("expected normal melee")
                };
                assert!(
                    matches!(result, ActionResult::Fought{outcome: PlayerWins {hp_lost:h, gold_gained:g}, opened_gate: None, dialogue: None, ..} if (h,g) == (hp_lost,gold_gained))
                );
                assert_eq!(
                    r.stats,
                    PlayerStats {
                        health: before.health - hp_lost,
                        gold: before.gold + gold_gained,
                        ..before
                    }
                );
                lost += hp_lost;
            }
            None if x == 3 || x == 5 => assert_eq!(r.stats, before),
            _ => panic!("unexpected F43 north route at {at:?}"),
        }
        assert_eq!(r.hero.at, at);
        restore(&mut r);
    }
    let after = PlayerStats {
        health: base.health - lost,
        gold: base.gold + 140,
        yellow_keys: base.yellow_keys - 3,
        ..base
    };
    assert_eq!(r.stats, after);
    r.follow("D2");
    restore(&mut r);
    assert!(matches!(r.step(Down), ActionResult::PickedUp {
        at, item: ItemKind::Shield{kind:Shield::JadeShield,defense_bonus:50}
    } if at == JADE_SHIELD.at));
    assert_eq!(
        r.stats,
        PlayerStats {
            defense: after.defense + 50,
            shield: Some(Shield::JadeShield),
            ..after
        }
    );
    restore(&mut r);
    let picked = save(&r);
    r.follow("U D");
    assert_eq!(save(&r), picked);
    r.follow("U3 L7 D L U");
    assert_eq!(r.hero, loc(42, 0, 9));
    assert_eq!(
        (r.stats.defense, r.stats.shield),
        (after.defense + 50, Some(Shield::JadeShield))
    );
    restore(&mut r);
}

#[test]
fn older_slots_cannot_claim_new_ground_and_current_slots_need_paid_rooted_history() {
    let mut r = entrance();
    r.follow("R U");
    let entry = save(&r);
    let mut v8 = entry.clone();
    v8["content"] = json!("tower-f01-f49-v8");
    assert!(load(v8.clone()).is_ok()); // (1,10) was already open
    for x in 0..11 {
        for y in 0..11 {
            let site = loc(43, x, y);
            if f43_jade_approach(site) {
                let mut forged = v8.clone();
                forged["hero"] = json!(site);
                assert!(load(forged).is_err(), "legacy pose {site:?}");
            }
        }
    }
    let mut equipped = entry;
    equipped["stats"]["shield"] = json!("jade_shield");
    assert!(load(equipped).is_err());
    r.follow("R7 D3");
    let picked = save(&r);
    let mut v9 = picked.clone();
    v9["content"] = json!("tower-f01-f49-v9");
    assert_eq!(save(&load(v9).unwrap()), picked);
    for tag in ["tower-f01-f49-v7", "tower-f01-f49-v8"] {
        let mut old = picked.clone();
        old["content"] = json!(tag);
        assert!(load(old).is_err(), "{tag}");
    }
    for x in [2, 4, 6, 7, 8] {
        let mut forged = picked.clone();
        omit(&mut forged, loc(43, x, 10));
        if matches!(x, 2 | 6 | 7) {
            forged["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        }
        assert!(
            load(forged).is_err(),
            "missing and refunded predecessor x={x}"
        );
    }
    let mut refund = picked.clone();
    refund["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(refund).is_err());
    let mut absent = picked.clone();
    absent["hero"] = json!(loc(43, 8, 8));
    omit(&mut absent, JADE_SHIELD);
    assert!(load(absent).is_err());
    let mut wrong_marker = picked.clone();
    omit(&mut wrong_marker, JADE_SHIELD);
    append(&mut wrong_marker, JADE_SHIELD, "up_stair");
    assert!(load(wrong_marker).is_err());
    for (key, val) in [
        ("defense", json!(49)),
        ("shield", Value::Null),
        ("shield", json!("sacred_shield")),
    ] {
        let mut forged = picked.clone();
        forged["stats"][key] = val;
        assert!(load(forged).is_err());
    }
    // Equipment names the last collected shield: if a player delayed another
    // original pickup, taking it later doesn't lose the permanent Jade increase.
    let mut other = picked;
    other["stats"]["shield"] = json!("knight_shield");
    assert!(load(other).is_ok());
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_cross_the_west_wall_or_borrow_a_missing_third_key() {
    let mut r = entrance();
    r.stats.yellow_keys = 2; // affordability boundary, not a restorable slot
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    r.step(Right);
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped));
    r.follow("U R5");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(43, 6, 10), 0));
    let before = r.stats;
    assert!(matches!(
        r.step_with(Right, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(43, 6, 10), before));
    assert!(matches!(
        r.tower.floor(43).get(JADE_SHIELD.at),
        Some(Tile::Item(_))
    ));
}
