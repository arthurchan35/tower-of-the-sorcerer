//! The ordinary paid F45 route is reused; explicit HP/wallet/board substitutions
//! below exercise boundaries, not evidence that a native run earned those stats.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    Shield,
    stats::MAX_SAVED_STAT,
    wizard::{self, SOUTHEAST_GATE as GATE, SOUTHEAST_POTION as POT},
};
use serde_json::json;

fn mouth(live_high: bool) -> Run {
    let mut r = super::healing_merchant::approach();
    r.follow("D2 R D2 L2 R D2 R4");
    if !live_high {
        r.follow("D U");
    }
    r.follow("R D");
    assert_eq!(r.hero, loc(45, 10, 3));
    assert!(r.stats.yellow_keys > 0);
    restore(&mut r);
    r
}

fn pay(r: &mut Run) {
    let before = r.stats;
    assert!(
        matches!(r.step(Down), ActionResult::OpenedDoor { at, color: DoorColor::Yellow } if at == GATE.at)
    );
    assert_eq!(
        (r.hero, r.stats),
        (
            GATE,
            PlayerStats {
                yellow_keys: before.yellow_keys - 1,
                ..before
            }
        )
    );
    assert_eq!(
        r.tower.floor(45).get(POT.at),
        Some(&Tile::Item(ItemKind::LARGE_POTION))
    );
    restore(r);
}

#[test]
fn the_key_opens_only_the_east_mouth_and_leaves_the_ground_potion_optional() {
    let mut r = mouth(false);
    let before = save(&r);
    let mut expected = before.clone();
    let g = r.stats.gold;
    let h = r.stats.health;
    pay(&mut r);
    append(&mut expected, GATE, "empty");
    expected["hero"] = json!(GATE);
    expected["stats"]["yellow_keys"] = json!(r.stats.yellow_keys);
    assert_eq!(save(&r), expected);
    r.follow("U D D L");
    assert_eq!(r.hero, loc(45, 9, 1));
    let curb = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    assert_eq!(save(&r), curb);
    r.follow("D");
    restore(&mut r);
    assert_eq!(r.hero, loc(45, 9, 0));
    assert!(
        matches!(r.step(Right), ActionResult::PickedUp { at, item:ItemKind::LARGE_POTION } if at==POT.at)
    );
    append(&mut expected, POT, "empty");
    expected["hero"] = json!(POT);
    expected["stats"]["health"] = json!(h + 500);
    assert_eq!(save(&r), expected);
    restore(&mut r);
    r.follow("L R");
    assert_eq!(save(&r), expected);
    r.follow("U4 L5 U6 L5");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(43, 0, 1), h + 400, g)
    );
    restore(&mut r);
}

#[test]
fn no_potion_credit_two_high_crossings_and_missing_key_first() {
    let mut r = mouth(true);
    let keys = r.stats.yellow_keys;
    r.stats.health = 500;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    let phase = TurnRules {
        no_clip: true,
        ..TurnRules::STANDARD
    };
    assert!(matches!(
        r.step_with(Down, phase),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    for hp in [500, 501] {
        r.stats.health = hp;
        r.stats.yellow_keys = 0;
        let dry = save(&r);
        assert!(matches!(
            r.step(Down),
            ActionResult::LockedDoor {
                color: DoorColor::Yellow
            }
        ));
        assert_eq!(save(&r), dry);
        assert!(matches!(
            r.step_with(Down, phase),
            ActionResult::LockedDoor {
                color: DoorColor::Yellow
            }
        ));
        assert_eq!(save(&r), dry);
    }
    r.stats.yellow_keys = keys;
    pay(&mut r);
    let paid = save(&r);
    for (x, y) in [(10, 2), (10, 1), (9, 1), (9, 0), (10, 0)] {
        let mut edge = paid.clone();
        if (x, y) == (10, 0) {
            append(&mut edge, POT, "empty");
        }
        edge["hero"] = json!(loc(45, x, y));
        assert!(load(edge.clone()).is_ok());
        edge["stats"]["health"] = json!(500);
        assert!(load(edge).is_err());
    }
    // Do not take the potion, even on the exact minimum return budget.
    r.follow("D L D U R U U");
    assert_eq!((r.hero, r.stats.health), (loc(45, 10, 3), 301));
    r.follow("U L5 U6 L5");
    assert_eq!((r.hero, r.stats.health), (loc(43, 0, 1), 1));
    assert_eq!(
        r.tower.floor(45).get(POT.at),
        Some(&Tile::Item(ItemKind::LARGE_POTION))
    );
    restore(&mut r);
}

#[test]
fn pocket_reserve_follows_each_remaining_wizard_and_only_the_five_cells() {
    let casters = [
        (4, 8, 100),
        (6, 8, 200),
        (4, 6, 200),
        (6, 6, 100),
        (9, 3, 400),
    ];
    for mask in 0..32 {
        let mut r = Run::new();
        let mut expected = 1;
        for (i, (x, y, weight)) in casters.into_iter().enumerate() {
            if mask & (1 << i) == 0 {
                r.tower.clear(loc(45, x, y));
            } else {
                expected += weight;
            }
        }
        for y in 0..11 {
            for x in 0..11 {
                let at = loc(45, x, y);
                assert_eq!(
                    wizard::southeast_pocket(at),
                    [(10, 2), (10, 1), (10, 0), (9, 0), (9, 1)].contains(&(x, y))
                );
                if !wizard::southeast_pocket(at) {
                    continue;
                }
                assert_eq!(wizard::minimum_after(&r.tower, at, None), expected);
                r.stats.health = expected;
                assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Ok(0));
                r.stats.health = expected - 1;
                assert!(!wizard::can_retreat(&r.tower, at, &r.stats));
            }
        }
    }
    let mut r = mouth(true);
    r.stats.health = 1;
    r.stats.shield = Some(Shield::SacredShield); // resolver-only: no synthetic shield receipt
    r.stats.yellow_keys = 0;
    assert!(matches!(r.step(Down), ActionResult::LockedDoor { .. }));
    r.stats.yellow_keys = 1;
    assert!(matches!(r.step(Down), ActionResult::OpenedDoor { .. }));
    r.follow("U");
    assert_eq!(r.stats.health, 1);
}

#[test]
fn saveable_potion_cap_does_not_trap_the_hero_or_consume_the_item() {
    let mut r = mouth(false);
    r.stats.health = MAX_SAVED_STAT - 499;
    pay(&mut r);
    r.follow("D L D");
    let before = save(&r);
    assert!(matches!(r.step(Right), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.follow("U R U U");
    assert_eq!(r.hero, loc(45, 10, 3));
    restore(&mut r);
    r.stats.health = MAX_SAVED_STAT - 500;
    r.follow("D3");
    assert_eq!((r.hero, r.stats.health), (POT, MAX_SAVED_STAT));
    restore(&mut r);
}

#[test]
fn pocket_requires_its_revision_real_berth_paid_door_and_balanced_wallet() {
    let mut r = mouth(false);
    let before = save(&r);
    let mut legacy = before.clone();
    legacy["content"] = json!("tower-f01-f50-v24");
    assert_eq!(save(&load(legacy).unwrap()), before);
    pay(&mut r);
    let mut paid = save(&r);
    paid["hero"] = before["hero"].clone();
    for xy in [[10, 2], [10, 1], [9, 1], [9, 0], [10, 0]] {
        let at = loc(45, xy[0], xy[1]);
        let mut unpaid = before.clone();
        unpaid["hero"] = json!(at);
        assert!(load(unpaid).is_err());
        let mut old = paid.clone();
        old["content"] = json!("tower-f01-f50-v24");
        old["hero"] = json!(at);
        assert!(load(old).is_err());
    }
    let mut legacy = paid.clone();
    legacy["content"] = json!("tower-f01-f50-v24");
    assert!(load(legacy).is_err());
    let mut unpaid = before.clone();
    append(&mut unpaid, POT, "empty");
    assert!(load(unpaid).is_err());
    let mut minted = paid.clone();
    minted["stats"]["yellow_keys"] = before["stats"]["yellow_keys"].clone();
    assert!(load(minted).is_err());
    let mut live = mouth(true);
    live.stats.health = 501;
    pay(&mut live);
    let mut missing_berth = save(&live);
    // With the eastern High still at (9,3), the unclaimed Yellow blocks the only berth. Wallet is balanced.
    drop_delta(&mut missing_berth, loc(45, 10, 4));
    missing_berth["stats"]["yellow_keys"] = json!(live.stats.yellow_keys - 1);
    missing_berth["hero"] = json!(loc(45, 1, 10));
    assert!(load(missing_berth).is_err());
    let mut remote = paid.clone();
    // Neither a F46 return stair nor standing inside can certify payment from below.
    drop_delta(&mut remote, loc(45, 5, 9));
    remote["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(remote).is_err());
    let mut duplicate = paid.clone();
    append(&mut duplicate, GATE, "empty");
    assert!(load(duplicate).is_err());
    let mut wrong_kind = before.clone();
    append(&mut wrong_kind, GATE, "yellow_key_tip");
    assert!(load(wrong_kind).is_err());
    for (site, val) in [
        (loc(45, 9, 0), "empty"),
        (loc(45, 8, 1), "empty"),
        (POT, "yellow_key_tip"),
    ] {
        let mut fake = paid.clone();
        append(&mut fake, site, val);
        assert!(load(fake).is_err());
    }
}
