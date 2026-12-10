//! Sell only at the authored F39 counter. Traverse the already-open floors
//! on a real prior-version run; the balance and the merchant are one journal.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    stats::MAX_SAVED_STAT,
    story::{
        LATE_BLUE_MERCHANT as COUNTER,
        StoryBeat::{LateBlueKeyOffer as Offer, LateBlueKeyTip as Tip},
    },
};
use serde_json::{Value, json};
use std::sync::OnceLock;

const OLD: &str = "tower-f01-f45-v1";

pub(super) fn previous() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = super::west_aisle::previous(true);
        r.follow("L D9 R8"); // F45 top walk, return through both living F41 guards.
        assert_eq!(r.hero, loc(45, 9, 10));
        r.follow("L9 U9 R2 D3 R3 D6 U9 D9 R5 U4 R U2 L U3");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.attack, r.stats.defense),
            (loc(39, 9, 9), 203, 145, 193)
        );
        assert_eq!(
            (
                r.stats.gold,
                r.stats.yellow_keys,
                r.stats.blue_keys,
                r.stats.red_keys
            ),
            (2439, 1, 0, 0)
        );
        let mut slot = save(&r);
        slot["content"] = json!(OLD);
        slot
    })
    .clone()
}

fn omit(slot: &mut Value, site: Location) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn a_real_f45_return_saves_each_stable_stage_and_spends_a_blue_on_the_f40_treasury() {
    let old = previous();
    let mut r = load(old.clone()).unwrap();
    let mut expected = old;
    expected["content"] = json!(checkpoint::CONTENT);
    assert_eq!(
        save(&r),
        expected,
        "migrating must not sell on the player's behalf"
    );
    assert!(matches!(r.step(Left), ActionResult::Dialogue(Offer)));
    assert!(r.confirm(Tip).is_none());
    assert_eq!(save(&r), expected);
    let bought = PlayerStats {
        gold: 439,
        blue_keys: 3,
        ..r.stats
    };
    assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
    expected["stats"] = json!(bought);
    append(&mut expected, COUNTER, "late_blue_key_tip");
    assert_eq!(save(&r), expected, "only the wallet and counter change");
    restore(&mut r);
    assert!(r.confirm(Offer).is_none());
    assert!(matches!(r.step(Left), ActionResult::Dialogue(Tip)));
    assert_eq!(r.confirm(Tip), Some(vec![COUNTER]));
    assert_eq!(r.stats, bought);
    restore(&mut r);
    assert!(r.confirm(Offer).is_none() && r.confirm(Tip).is_none());
    assert!(matches!(r.step(Left), ActionResult::Moved { .. }));
    assert_eq!(r.hero, COUNTER);
    restore(&mut r);
    r.step(Right);
    let dismissed = save(&r);
    // Spending a purchased key is legal whether or not the clue was heard.
    for (slot, seller) in [(expected, Some(Tile::Story(Tip))), (dismissed, None)] {
        let mut r = load(slot).unwrap();
        r.follow("R D L D2 R D2 L D3 R D");
        assert_eq!((r.hero, r.stats), (loc(40, 9, 0), bought));
        r.follow("L5");
        assert!(
            matches!(r.step(Left), ActionResult::OpenedDoor { at, color: DoorColor::Blue } if at == [3,0].into())
        );
        assert_eq!(
            r.stats,
            PlayerStats {
                blue_keys: 2,
                ..bought
            }
        );
        restore(&mut r);
        r.follow("L3 U2 R"); // Knight: -111 HP, +65 gold. Real loot: +500 HP, +3/+3, +1Y.
        assert_eq!(
            r.stats,
            PlayerStats {
                health: 592,
                attack: 148,
                defense: 196,
                gold: 504,
                yellow_keys: 2,
                blue_keys: 2,
                ..bought
            }
        );
        restore(&mut r);
        // Both paid F45-v2 states retain the three-key credit after actually
        // spending one. Upgrading must neither grant a second sale nor erase it.
        let mut old = save(&r);
        old["content"] = json!("tower-f01-f45-v2");
        let migrated = load(old).unwrap();
        assert_eq!(save(&migrated), save(&r));
        assert_eq!(r.tower.floor(39).get(COUNTER.at), seller.as_ref());
        assert!(r.tower.floor(40).get([3, 0].into()).is_none());
    }
}

#[test]
fn a_v1_slot_inside_the_paid_f45_chamber_keeps_the_door_and_wizard_damage() {
    let mut r = super::west_aisle::previous(true);
    r.follow("L D9 R4 D2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(45, 5, 8), 106, 0)
    );
    let current = save(&r);
    let mut old = current.clone();
    old["content"] = json!(OLD);
    let migrated = load(old).unwrap();
    assert_eq!(save(&migrated), current);
    assert_eq!(
        migrated.tower.floor(39).get(COUNTER.at),
        Some(&Tile::Story(Offer))
    );
}

#[test]
fn poor_older_shopper_keeps_f12_payment_and_can_return_without_buying() {
    let mut r = super::final_gauntlet::ready();
    r.follow("L U3 R U2 L U3");
    assert_eq!((r.hero, r.stats.gold), (loc(39, 9, 9), 1454));
    let before = save(&r);
    assert_eq!(before["red_key_purchase"], "after_vampire_door");
    for _ in 0..2 {
        assert!(matches!(r.step(Left), ActionResult::Dialogue(Offer)));
        assert_eq!(r.confirm(Offer), Some(vec![]));
        assert_eq!(save(&r), before);
        restore(&mut r);
    }
}

#[test]
fn balanced_merchant_deltas_need_the_right_revision_cell_and_reachable_counter() {
    let mut r = load(previous()).unwrap();
    let unsold = save(&r);
    let mut unpaid = unsold.clone();
    unpaid["stats"]["blue_keys"] = json!(3);
    assert!(load(unpaid).is_err());
    r.confirm(Offer).unwrap();
    for stage in ["late_blue_key_tip", "empty"] {
        if stage == "empty" {
            r.confirm(Tip).unwrap();
        }
        let paid = save(&r);
        for n in [0, 2, 4, 6] {
            let mut bad = paid.clone();
            bad["stats"]["blue_keys"] = json!(n);
            assert!(load(bad).is_err(), "wrong post-sale balance {n}");
        }
        for version in [OLD, "tower-f01-f43-v1", "tower-f01-f39-v2"] {
            let mut bad = paid.clone();
            bad["content"] = json!(version);
            assert!(load(bad).is_err(), "sale predates the current version");
        }
        let mut double = paid.clone();
        append(&mut double, COUNTER, stage);
        assert!(load(double).is_err());
        let mut missing = paid.clone();
        omit(&mut missing, COUNTER);
        assert!(
            load(missing).is_err(),
            "cannot erase the sale while retaining its keys"
        );
        let mut early = save(&super::key_bundle::at_counter());
        append(&mut early, COUNTER, stage);
        early["stats"]["blue_keys"] = json!(3);
        assert!(
            load(early).is_err(),
            "the F39 counter is unreachable with the F36 board"
        );
    }
    for (site, cell) in [
        (COUNTER, "key_bundle_tip"),
        (COUNTER, "merchant_tip"),
        (BUNDLE_MERCHANT, "late_blue_key_tip"),
        (loc(39, 0, 0), "late_blue_key_tip"),
    ] {
        let mut wrong = unsold.clone();
        omit(&mut wrong, site);
        append(&mut wrong, site, cell);
        assert!(
            load(wrong).is_err(),
            "wrong merchant stage {cell} at {site:?}"
        );
    }
}

#[test]
fn price_adjacency_and_the_three_key_capacity_are_checked_before_spending() {
    let mut r = Run::new();
    r.stats.gold = 2000;
    for p in [loc(38, 9, 9), loc(39, 10, 9), COUNTER, loc(39, 7, 9)] {
        r.hero = p;
        assert!(r.confirm(Offer).is_none());
    }
    r.hero = loc(39, 9, 9);
    let cap = MAX_SAVED_STAT as u32;
    for (gold, blue_keys) in [(1999, 0), (2000, cap - 2), (2000, u32::MAX)] {
        r.stats.gold = gold;
        r.stats.blue_keys = blue_keys;
        let before = r.stats;
        assert_eq!(r.confirm(Offer), Some(vec![]));
        assert_eq!(r.stats, before);
        assert_eq!(r.tower.floor(39).get(COUNTER.at), Some(&Tile::Story(Offer)));
    }
    r.stats.blue_keys = cap - 3;
    assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
    assert_eq!((r.stats.gold, r.stats.blue_keys), (0, cap));
    assert!(r.confirm(Offer).is_none());
}
