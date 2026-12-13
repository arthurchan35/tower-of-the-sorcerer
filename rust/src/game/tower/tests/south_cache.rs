//! Walk here from the previous release. Only the explicit combat thresholds
//! and hostile saves below substitute a value.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::CombatOutcome::{Impossible, PlayerDies, PlayerWins};
use crate::game::tower::foothold::{F43_SOUTH_BLUE, F43_SOUTH_GATE};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn mouth() -> Run {
    static V12: OnceLock<Value> = OnceLock::new();
    load(
        V12.get_or_init(|| {
            let mut r = super::east_rim::mouth();
            // Collect the Jade Shield, then take the real east potion and both keys.
            r.follow("U3 L2 D3 U3 R2 D3 D4 L R D3 L2 U");
            assert_eq!(r.hero, loc(43, 8, 1));
            assert!(r.stats.yellow_keys > 0);
            let mut old = save(&r);
            old["content"] = json!("tower-f01-f49-v12");
            old
        })
        .clone(),
    )
    .unwrap()
}

#[test]
fn one_paid_door_one_melee_and_three_ground_potions_survive_each_restart() {
    let mut r = mouth();
    let mut expected = save(&r);
    assert_eq!(expected["content"], checkpoint::CONTENT);
    let before = r.stats;
    assert!(matches!(
        r.step(Left),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    expected["hero"] = json!(loc(43, 7, 1));
    append(&mut expected, loc(43, 7, 1), "empty");
    expected["stats"]["yellow_keys"] = json!(before.yellow_keys - 1);
    assert_eq!(save(&r), expected);
    restore(&mut r);

    // Preserve the original option: keep the blue key and take the fight.
    r.follow("L U");
    let guard = loc(43, 5, 2);
    let Some(Tile::Enemy(e)) = r.tower.floor(43).get(guard.at) else {
        panic!("missing Black Knight")
    };
    assert_eq!(
        (
            e.id,
            e.stats.health,
            e.stats.attack,
            e.stats.defense,
            e.stats.gold
        ),
        (30, 180, 430, 210, 120)
    );
    let PlayerWins {
        hp_lost,
        gold_gained,
    } = crate::game::resolve_combat(&r.stats, e, TurnRules::STANDARD)
    else {
        panic!("funded approach: {:?}", r.stats)
    };
    assert!(
        matches!(r.step(Left), ActionResult::Fought { at, outcome: PlayerWins { hp_lost:h, gold_gained:g }, opened_gate:None, dialogue:None } if at == guard.at && (h,g)==(hp_lost, gold_gained))
    );
    append(&mut expected, guard, "empty");
    expected["hero"] = json!(guard);
    expected["stats"]["health"] = json!(before.health - hp_lost);
    expected["stats"]["gold"] = json!(before.gold + 120);
    assert_eq!(save(&r), expected);
    restore(&mut r);

    r.step(Left);
    for (dir, row) in [(Left, 2), (Down, 1), (Down, 0)] {
        let site = loc(43, 3, row);
        assert!(
            matches!(r.step(dir), ActionResult::PickedUp {at,item:ItemKind::LARGE_POTION} if at == site.at)
        );
        expected["hero"] = json!(site);
        expected["stats"]["health"] = json!(before.health - hp_lost + 500 * (3 - row));
        append(&mut expected, site, "empty");
        assert_eq!(save(&r), expected, "one ground potion per step");
        restore(&mut r);
    }
    // A v23 victory keeps its original route out and gives no free blue opening.
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f50-v23");
    r = load(old).unwrap();
    assert_eq!(save(&r), expected);
    assert_eq!(
        r.tower.floor(43).get(F43_SOUTH_BLUE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    r.follow("U2 R3 D R2");
    expected["hero"] = json!(loc(43, 8, 1));
    assert_eq!(save(&r), expected);
    restore(&mut r);
}

fn open_bypass(r: &mut Run, dir: Direction) {
    let mut expected = save(r);
    let remaining = r.stats.blue_keys - 1;
    assert!(
        matches!(r.step(dir), ActionResult::OpenedDoor {at, color: DoorColor::Blue} if at == F43_SOUTH_BLUE.at)
    );
    append(&mut expected, F43_SOUTH_BLUE, "empty");
    expected["stats"]["blue_keys"] = json!(remaining);
    expected["hero"] = json!(F43_SOUTH_BLUE);
    assert_eq!(save(r), expected);
    restore(r);
    assert_eq!(save(r), expected);
}

#[test]
fn paying_from_east_bypasses_but_does_not_defeat_the_knight_or_take_his_potions() {
    let mut r = mouth();
    r.follow("L2 D");
    assert_eq!(r.hero, loc(43, 6, 0));
    open_bypass(&mut r, Left);
    let paid = save(&r);
    let wallet = r.stats;
    let guard = loc(43, 5, 2);
    for y in 0..=2 {
        assert_eq!(
            r.tower.floor(43).get([3, y].into()),
            Some(&Tile::Item(ItemKind::LARGE_POTION))
        );
    }
    assert!(matches!(r.tower.floor(43).get(guard.at), Some(Tile::Enemy(e)) if e.id == 30));
    r.follow("R L");
    assert_eq!(save(&r), paid);
    r.step(Left);
    for (dir, row) in [(Left, 0), (Up, 1), (Up, 2)] {
        assert!(
            matches!(r.step(dir), ActionResult::PickedUp{at, item:ItemKind::LARGE_POTION} if at == [3,row].into())
        );
        assert_eq!(r.stats.health, wallet.health + (row + 1) * 500);
        restore(&mut r);
    }
    r.follow("D2 R3 U R2");
    assert_eq!(r.hero, loc(43, 8, 1));
    assert_eq!(
        r.stats,
        PlayerStats {
            health: wallet.health + 1_500,
            ..wallet
        }
    );
    assert!(matches!(r.tower.floor(43).get(guard.at), Some(Tile::Enemy(e)) if e.id == 30));

    // Returning with more HP can win the *separate* fight and its usual reward.
    r.follow("L2 U");
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: PlayerWins {
                gold_gained: 120,
                ..
            },
            ..
        }
    ));
    restore(&mut r);
    assert_eq!(r.stats.gold, wallet.gold + 120);
}

#[test]
fn a_second_route_from_west_still_requires_one_real_blue() {
    let mut r = mouth();
    r.follow("L2 U L3 D2 R");
    assert_eq!(r.hero, loc(43, 4, 0));
    let earned = r.stats.blue_keys;
    r.stats.blue_keys = 0; // Exact boundary; native fixture also spends both keys normally.
    let no_key = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), no_key);
    r.stats.blue_keys = earned;
    open_bypass(&mut r, Right);
    let paid = save(&r);
    r.follow("R L2 R");
    assert_eq!(save(&r), paid);
    r.stats.health = 1; // No ward, forced fight or required pickup on egress.
    r.follow("R U R2");
    assert_eq!((r.hero, r.stats.health), (loc(43, 8, 1), 1));
}

#[test]
fn a_bypass_receipt_requires_its_era_yellow_entrance_and_exactly_one_blue_debit() {
    let mut r = mouth();
    r.follow("L2 D");
    let before = save(&r);
    open_bypass(&mut r, Left);
    let paid = save(&r);
    for tag in [
        "tower-f01-f50-v23",
        "tower-f01-f50-v22",
        "tower-f01-f49-v13",
    ] {
        let mut old = before.clone();
        old["content"] = json!(tag);
        assert_eq!(save(&load(old.clone()).unwrap()), before);
        old["hero"] = json!(F43_SOUTH_BLUE);
        let mut old_paid = paid.clone();
        old_paid["content"] = json!(tag);
        old_paid["hero"] = before["hero"].clone();
        for bad in [old, old_paid] {
            assert!(
                load(bad)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("F43 southern blue door was sealed")
            );
        }
    }
    let mut unpaid = paid.clone();
    unpaid["hero"] = json!(loc(43, 8, 1)); // With no pose inside, the blue delta alone must still need yellow.
    drop_delta(&mut unpaid, F43_SOUTH_GATE);
    unpaid["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(
        load(unpaid)
            .err()
            .unwrap()
            .to_string()
            .contains("F43 south cache reached without its paid yellow gate")
    );
    for amount in [r.stats.blue_keys + 1, r.stats.blue_keys - 1] {
        let mut wrong = paid.clone();
        wrong["stats"]["blue_keys"] = json!(amount);
        assert!(load(wrong).is_err());
    }
    let mut fake = before.clone();
    fake["hero"] = json!(F43_SOUTH_BLUE);
    assert!(load(fake).is_err());
    let mut duplicate = paid.clone();
    append(&mut duplicate, F43_SOUTH_BLUE, "empty");
    assert!(load(duplicate).is_err());
    let mut wrong_site = paid.clone();
    drop_delta(&mut wrong_site, F43_SOUTH_BLUE);
    append(&mut wrong_site, loc(43, 5, 1), "empty");
    assert!(load(wrong_site).is_err());
}

#[test]
fn lethal_or_undamageable_guard_and_empty_wallet_leave_a_safe_retreat() {
    let mut r = mouth();
    let earned_yellow = r.stats.yellow_keys;
    r.stats.yellow_keys = 0; // exact affordability boundary
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.stats.yellow_keys = earned_yellow;
    r.follow("L2 U");
    // Exact combat boundaries at the native 307-defense equipment tier.
    r.stats.attack = 210;
    let armored = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), armored);
    r.stats.attack = 245;
    r.stats.defense = 307;
    r.stats.health = 615;
    let lethal = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: PlayerDies { hp_needed: 1 },
            ..
        }
    ));
    assert_eq!(save(&r), lethal);
    r.follow("D R2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(43, 8, 1), 615, earned_yellow - 1)
    );
    r.follow("L2 U");
    r.stats.health = 616;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: PlayerWins {
                hp_lost: 615,
                gold_gained: 120
            },
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.health), (loc(43, 5, 2), 1));
    r.follow("R D R2");
    assert_eq!((r.hero, r.stats.health), (loc(43, 8, 1), 1));
}

#[test]
fn old_saves_keep_the_east_mouth_but_cannot_claim_any_new_cell() {
    let r = mouth();
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f49-v12");
    assert_eq!(save(&load(old.clone()).unwrap()), save(&r));
    for [x, y] in [
        [7, 1],
        [6, 0],
        [6, 1],
        [6, 2],
        [5, 2],
        [4, 2],
        [3, 2],
        [3, 1],
        [3, 0],
        [4, 0],
    ] {
        let site = loc(43, x, y);
        let mut pose = old.clone();
        pose["hero"] = json!(site);
        let mut delta = old.clone();
        append(&mut delta, site, "empty");
        for bad in [pose, delta] {
            assert!(
                load(bad)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("F43 south cache was sealed"),
                "{site:?}"
            );
        }
    }
}

#[test]
fn current_claims_require_real_payment_guard_and_a_route_through_the_actual_items() {
    let mut r = mouth();
    r.follow("L2 U L3 D2");
    let complete = save(&r);
    assert_eq!(r.hero, loc(43, 3, 0));
    for gate in [loc(43, 7, 1), loc(43, 10, 2), loc(43, 10, 6)] {
        let mut unpaid = complete.clone();
        drop_delta(&mut unpaid, gate);
        unpaid["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        assert!(load(unpaid).is_err(), "wallet alone cannot open {gate:?}");
    }
    for [x, y] in [[5, 2], [3, 2], [3, 1], [3, 0]] {
        let mut disconnected = complete.clone();
        drop_delta(&mut disconnected, loc(43, x, y));
        assert!(
            load(disconnected).is_err(),
            "unclaimed {x},{y} is not walkable"
        );
    }
    let mut poor = complete.clone();
    poor["stats"]["attack"] = json!(210);
    assert!(load(poor).is_err());
    let mut refunded = complete.clone();
    refunded["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(refunded).is_err());
    let mut wrong_blue = complete;
    append(&mut wrong_blue, loc(43, 5, 0), "empty");
    assert!(load(wrong_blue).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn phasing_cannot_bypass_the_wall_or_either_key_payment() {
    let mut r = mouth();
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let before = save(&r);
    assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    r.stats.yellow_keys = 0;
    let no_yellow = save(&r);
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), no_yellow);
    r = mouth();
    let count = r.stats.yellow_keys;
    r.step_with(Left, rules);
    assert_eq!(r.stats.yellow_keys, count - 1);
    r.follow("L D");
    r.stats.blue_keys = 0;
    let side = save(&r);
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), side);
}
