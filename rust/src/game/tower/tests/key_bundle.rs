//! Follow the actual central F36 route, return to the F31 counter, and
//! distinguish both unclaimed and already-spent keys on reload.
use super::checkpoints::restore;
use super::guard_cache::early_storefront;
use super::late_rescue::floor35_slot;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    late_thief,
    stats::MAX_SAVED_STAT,
    story::StoryBeat::{KeyBundleOffer, KeyBundleTip},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

const OLD: &str = "tower-f01-f36-v1";

fn ledger(r: &Run) -> (i32, i32, i32, i32, u32, u32, u32) {
    let p = r.stats;
    (
        p.health,
        p.attack,
        p.defense,
        p.gold,
        p.yellow_keys,
        p.blue_keys,
        p.red_keys,
    )
}

pub(super) fn previous_floor36() -> Value {
    static OLD_SLOT: OnceLock<Value> = OnceLock::new();
    OLD_SLOT
        .get_or_init(|| {
            let mut r = load(floor35_slot()).unwrap();
            r.follow("R L U L4 D10 L5 R9");
            assert_eq!(
                (r.hero, ledger(&r)),
                (loc(36, 9, 0), (1884, 130, 141, 2302, 2, 0, 1))
            );
            let mut old = save(&r);
            old["content"] = json!(OLD);
            old
        })
        .clone()
}

pub(super) fn at_counter() -> Run {
    let old = previous_floor36();
    let mut r = load(old.clone()).unwrap();
    let mut modern = old;
    modern["content"] = json!(checkpoint::CONTENT);
    assert_eq!(save(&r), modern);
    let earned = r.stats;
    for leg in [
        "L4 U10 R5",
        "L5 D L4 D9 R2 U2 R3 D2",
        "L3 U L U8 L",
        "R9",
        "L U L4 D10 L",
        "U4 L5 D4",
    ] {
        r.follow(leg);
        assert_eq!(
            r.stats, earned,
            "no additional fight, pickup or door on {leg}"
        );
    }
    assert_eq!(r.hero, loc(31, 0, 1));
    r
}

pub(super) fn back_to_floor36(r: &mut Run) {
    let inventory = r.stats;
    for leg in [
        "U4 R5 D5",
        "U10 R5",
        "L9",
        "D8 R D R2 D R",
        "U L3 D2 L2 U9 R4 U R6",
        "L U L4 D10 R4",
    ] {
        r.follow(leg);
        assert_eq!(r.stats, inventory, "no extra resources needed on {leg}");
    }
    assert_eq!(r.hero, loc(36, 9, 0));
}

fn omit(v: &mut Value, site: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn the_funded_round_trip_buys_one_bundle_and_the_optional_tip_grants_nothing() {
    let mut r = at_counter();
    let unsold = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Dialogue(KeyBundleOffer)
    ));
    assert!(r.confirm(KeyBundleTip).is_none());
    assert_eq!(save(&r), unsold);
    assert_eq!(r.confirm(KeyBundleOffer), Some(vec![BUNDLE_MERCHANT]));
    assert_eq!(
        (r.hero, ledger(&r)),
        (loc(31, 0, 1), (1884, 130, 141, 1302, 6, 1, 1))
    );
    let paid = save(&r);
    let mut expected = unsold;
    expected["stats"] = json!(r.stats);
    append(&mut expected, BUNDLE_MERCHANT, "key_bundle_tip");
    assert_eq!(paid, expected, "only stats and the merchant change");
    restore(&mut r);
    assert!(r.confirm(KeyBundleOffer).is_none());
    assert!(matches!(r.step(Down), ActionResult::Dialogue(KeyBundleTip)));
    let inventory = r.stats;
    assert_eq!(r.confirm(KeyBundleTip), Some(vec![BUNDLE_MERCHANT]));
    restore(&mut r);
    assert!(r.confirm(KeyBundleTip).is_none() && r.confirm(KeyBundleOffer).is_none());
    assert!(matches!(r.step(Down), ActionResult::Moved { .. }));
    r.follow("U");
    back_to_floor36(&mut r);
    assert_eq!(r.stats, inventory);
    restore(&mut r);

    // The hint need not be dismissed before the purchases actually enter play.
    let mut r = load(paid).unwrap();
    r.follow("U4 R5 D5 U10 R5 L8 D L");
    assert!(matches!(
        r.step(Down),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    r.follow("U R U R3 D2");
    assert!(matches!(
        r.step(Down),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!(ledger(&r), (1884, 130, 141, 1302, 5, 0, 1));
    restore(&mut r);
    assert_eq!(
        r.tower.floor(31).get(BUNDLE_MERCHANT.at),
        Some(&Tile::Story(KeyBundleTip))
    );
}

#[test]
fn an_affordable_early_visit_balances_keys_without_the_prison_or_f34_and_no_sale_replays() {
    let mut r = early_storefront();
    assert_eq!(
        r.tower.floor(2).get(late_thief::BLUE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    let ready = save(&r);
    assert!(
        ready["cells"]
            .as_array()
            .unwrap()
            .iter()
            .all(|d| d["site"]["floor"].as_i64().unwrap() <= 33)
    );
    assert!(matches!(
        r.step(Left),
        ActionResult::Dialogue(KeyBundleOffer)
    ));
    let before = r.stats;
    assert!(before.gold >= 1000);
    assert_eq!(r.confirm(KeyBundleOffer), Some(vec![BUNDLE_MERCHANT]));
    assert_eq!(
        r.stats,
        PlayerStats {
            gold: before.gold - 1000,
            yellow_keys: before.yellow_keys + 4,
            blue_keys: before.blue_keys + 1,
            ..before
        }
    );
    restore(&mut r);
    let bought = save(&r);
    for stage in ["key_bundle_tip", "empty"] {
        let mut corrupt = bought.clone();
        omit(&mut corrupt, BUNDLE_MERCHANT);
        append(&mut corrupt, BUNDLE_MERCHANT, stage);
        assert!(
            load(corrupt.clone()).is_ok(),
            "the uncorrupted {stage} stage must be legal"
        );
        for (key, n) in [
            ("yellow_keys", i64::from(r.stats.yellow_keys)),
            ("blue_keys", i64::from(r.stats.blue_keys)),
        ] {
            for value in [n - 1, n + 1] {
                let mut counterfeit = corrupt.clone();
                counterfeit["stats"][key] = json!(value);
                assert!(
                    load(counterfeit).is_err(),
                    "{stage} grants exactly four yellow and one blue"
                );
            }
        }
        for revision in [
            "tower-f01-f33-v1",
            "tower-f01-f34-v1",
            "tower-f01-f35-v1",
            OLD,
        ] {
            let mut legacy = corrupt.clone();
            legacy["content"] = json!(revision);
            assert!(load(legacy).is_err(), "inactive merchant on {revision}");
        }
    }
    let mut repeat = bought;
    omit(&mut repeat, BUNDLE_MERCHANT);
    assert!(
        load(repeat).is_err(),
        "cannot erase the paid stage while retaining the purchased keys"
    );
    for key in ["yellow_keys", "blue_keys"] {
        let mut counterfeit = ready.clone();
        counterfeit["stats"][key] = json!(ready["stats"][key].as_u64().unwrap() + 1);
        assert!(load(counterfeit).is_err(), "no credit before a sale");
    }
    let mut legacy = ready;
    legacy["content"] = json!("tower-f01-f33-v1");
    let mut r = load(legacy).unwrap();
    assert!(matches!(
        r.step(Left),
        ActionResult::Dialogue(KeyBundleOffer)
    ));
    assert_eq!(
        r.stats, before,
        "old inert actor becomes an offer, with no free payout"
    );
}

#[test]
fn the_storefront_must_be_reachable_and_only_its_own_stage_can_be_saved() {
    let mut r = load(super::slime_gate::floor30_slot()).unwrap();
    r.follow("U");
    let entrance = save(&r);
    for cell in ["key_bundle_tip", "empty"] {
        let mut bad = entrance.clone();
        append(&mut bad, BUNDLE_MERCHANT, cell);
        bad["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 4);
        bad["stats"]["blue_keys"] = json!(r.stats.blue_keys + 1);
        assert!(
            load(bad).err().unwrap().to_string().contains("unreachable"),
            "closing the ledger isn't proof of access"
        );
    }
    let ready = save(&at_counter());
    for (site, wire) in [
        (BUNDLE_MERCHANT, "merchant_tip"),
        (BLUE_KEY_MERCHANT, "key_bundle_tip"),
        (loc(31, 10, 10), "key_bundle_tip"),
    ] {
        let mut invalid = ready.clone();
        omit(&mut invalid, site);
        append(&mut invalid, site, wire);
        assert!(load(invalid).is_err());
    }
    let mut invalid = ready;
    invalid["hero"] = json!(BUNDLE_MERCHANT);
    assert!(
        load(invalid).is_err(),
        "the counter remains solid before departure"
    );
}

#[test]
fn neither_the_price_range_nor_either_inventory_cap_can_partially_charge_or_mint() {
    let mut r = Run::new();
    r.stats.gold = 1000;
    for hero in [loc(30, 0, 1), loc(31, 1, 1), BUNDLE_MERCHANT, loc(31, 1, 0)] {
        r.hero = hero; // (1,0) is a potion, not yet a standable approach.
        assert!(r.confirm(KeyBundleOffer).is_none());
    }
    r.hero = loc(31, 0, 1);
    let max = MAX_SAVED_STAT as u32;
    for (gold, yellow_keys, blue_keys) in [
        (999, 0, 0),
        (1000, max - 3, 0),
        (1000, 0, max),
        (1000, u32::MAX, 0),
        (1000, 0, u32::MAX),
    ] {
        r.stats = PlayerStats {
            gold,
            yellow_keys,
            blue_keys,
            ..r.stats
        };
        let before = r.stats;
        assert_eq!(r.confirm(KeyBundleOffer), Some(vec![]));
        assert_eq!(r.stats, before);
        assert_eq!(
            r.tower.floor(31).get(BUNDLE_MERCHANT.at),
            Some(&Tile::Story(KeyBundleOffer))
        );
    }
    r.stats = PlayerStats {
        gold: 1000,
        yellow_keys: max - 4,
        blue_keys: max - 1,
        ..r.stats
    };
    assert_eq!(r.confirm(KeyBundleOffer), Some(vec![BUNDLE_MERCHANT]));
    assert_eq!(
        (r.stats.gold, r.stats.yellow_keys, r.stats.blue_keys),
        (0, max, max)
    );
    assert!(r.confirm(KeyBundleOffer).is_none());
}
