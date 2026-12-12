//! The funded route starts on the existing normal Jade playthrough: take F42's
//! west supplies and fight both F43 west enemies. No new stats or keys are set.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    stats::MAX_SAVED_STAT,
    story::{
        HEALING_MERCHANT as COUNTER,
        StoryBeat::{HealingOffer as Offer, HealingTip as Tip},
    },
};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn approach() -> Run {
    static OLD: OnceLock<Value> = OnceLock::new();
    load(
        OLD.get_or_init(|| {
            let mut r = super::north_black_knight::approach();
            r.follow("L5 D2 R2 D2 L2 R2 U2 L2 U2 R2 U3 L2 U"); // leave F42 with potion + two loose keys
            assert_eq!(r.hero, loc(43, 0, 9));
            r.follow("D3 R L D4 R L D2 R4"); // fight Slime King and Bat on F43
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.defense,
                    r.stats.gold,
                    r.stats.yellow_keys
                ),
                (loc(45, 5, 10), 1994, 242, 251, 527, 3)
            );
            let mut old = save(&r);
            old["content"] = json!("tower-f01-f49-v7");
            old
        })
        .clone(),
    )
    .unwrap()
}

fn at_shop(full: bool) -> Run {
    let mut r = approach();
    r.follow("D2 R");
    if full {
        r.follow("L2 R2");
    } // optional upper-west Apprentice for another 80 G
    r.follow("D2 L2 R D2 R4 D U R U3 L U");
    assert_eq!(
        (r.hero, r.stats.gold, r.stats.yellow_keys),
        (loc(45, 9, 8), if full { 1047 } else { 967 }, 1)
    );
    r
}

#[test]
fn full_ordinary_route_pays_once_and_returns_without_borrowing_future_healing() {
    let mut r = at_shop(true);
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::Dialogue(Offer)));
    assert_eq!(save(&r), before);
    let pose = r.hero;
    let starting = r.stats;
    let mut refused = load(before.clone()).unwrap();
    refused.follow("D R D3 L5 U6");
    assert_eq!((refused.hero, refused.stats), (loc(45, 5, 10), starting));
    assert!(r.confirm(Tip).is_none());
    assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
    let expected = PlayerStats {
        health: starting.health + 2000,
        gold: 47,
        ..starting
    };
    assert_eq!((r.hero, r.stats), (pose, expected));
    restore(&mut r);
    assert!(r.confirm(Offer).is_none());
    assert!(matches!(r.step(Left), ActionResult::Dialogue(Tip)));
    assert_eq!(r.confirm(Tip), Some(vec![COUNTER]));
    restore(&mut r);
    assert!(r.confirm(Tip).is_none());
    r.follow("L R D R D3 L5 U6");
    assert_eq!((r.hero, r.stats), (loc(45, 5, 10), expected));
    restore(&mut r);
    // The four-mage variation has already reached the actor, but lacks the gold.
    let mut low = at_shop(false);
    let unpaid = save(&low);
    assert_eq!(low.confirm(Offer), Some(vec![]));
    assert_eq!(save(&low), unpaid);
    let hp = low.stats.health;
    low.follow("D R D3 L5 U6");
    assert_eq!((low.hero, low.stats.health), (loc(45, 5, 10), hp - 100));
    restore(&mut low);
}

#[test]
fn only_new_revision_and_a_cleared_route_from_the_entrance_can_claim_the_merchant() {
    let mut r = at_shop(true);
    r.confirm(Offer).unwrap();
    let paid = save(&r);
    let omit = |v: &mut Value, site| {
        v["cells"]
            .as_array_mut()
            .unwrap()
            .retain(|d| d["site"] != json!(site))
    };
    for stage in ["healing_tip", "empty"] {
        let mut sale = paid.clone();
        omit(&mut sale, COUNTER);
        append(&mut sale, COUNTER, stage);
        // It is legal to come back later with neither the 1000 G nor the 2000 HP.
        sale["stats"]["gold"] = json!(0);
        sale["stats"]["health"] = json!(1);
        assert!(load(sale.clone()).is_ok());
        for version in ["tower-f01-f45-v1", "tower-f01-f49-v6", "tower-f01-f49-v7"] {
            let mut bad = sale.clone();
            bad["content"] = json!(version);
            assert!(load(bad).is_err());
        }
        for (site, key_adjust) in [
            (loc(45, 5, 9), 1),
            (loc(45, 5, 5), 1),
            (loc(45, 6, 4), 0),
            (loc(45, 10, 4), -1),
            (loc(45, 10, 6), 1),
            (loc(45, 10, 7), 0),
        ] {
            let mut bad = sale.clone();
            omit(&mut bad, site);
            bad["stats"]["yellow_keys"] = json!(r.stats.yellow_keys as i32 + key_adjust);
            assert!(
                load(bad).is_err(),
                "counter beyond {site:?} even with balanced wallet"
            );
        }
        let mut wrong = sale.clone();
        omit(&mut wrong, COUNTER);
        append(&mut wrong, COUNTER, "yellow_key_tip");
        assert!(load(wrong).is_err());
    }
    let mut old = approach();
    old.follow("D2 R"); // valid partially cleared, previously playable upper room
    let mut slot = save(&old);
    slot["content"] = json!("tower-f01-f49-v7");
    assert_eq!(save(&load(slot.clone()).unwrap()), save(&old));
    for xy in [[5, 5], [4, 4], [10, 3], [10, 4], [10, 6], [9, 8], [8, 8]] {
        let mut bad = slot.clone();
        bad["hero"] = json!(loc(45, xy[0], xy[1]));
        assert!(load(bad).is_err());
    }
}

#[test]
fn fifth_mage_and_loose_pickup_refuse_when_their_real_return_is_one_hp_too_far() {
    // Isolate the exact weak native health/defense boundary on a real approach board.
    let mut r = approach();
    r.stats.health = 1445;
    r.stats.defense = 254;
    r.follow("D2 R D2 L2 R D2 R4");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 4), 141));
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 86 }
    ));
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 160 }
    ));
    assert_eq!(save(&r), before);
    assert!(matches!(r.tower.floor(45).get([9,3].into()),Some(Tile::Enemy(e)) if e.id==27));
    assert_eq!(
        r.tower.floor(45).get([10, 4].into()),
        Some(&Tile::Item(ItemKind::YellowKey))
    );
    // On the ward itself the 200 incoming damage has already been taken.
    // The pickup one tile east must instead reserve that crossing AND the
    // upper 100. Check both checkpoint boundaries and the actual return.
    let mut boundary = before.clone();
    boundary["stats"]["health"] = json!(100);
    assert!(load(boundary.clone()).is_err());
    boundary["stats"]["health"] = json!(101);
    assert!(load(boundary.clone()).is_ok());
    boundary["stats"]["health"] = json!(301);
    let mut exact = load(boundary).unwrap();
    assert!(matches!(
        exact.step(Right),
        ActionResult::PickedUp {
            item: ItemKind::YellowKey,
            ..
        }
    ));
    let mut edge = save(&exact);
    edge["stats"]["health"] = json!(300);
    assert!(load(edge).is_err());
    restore(&mut exact);
    exact.follow("L5 U6");
    assert_eq!((exact.hero, exact.stats.health), (loc(45, 5, 10), 1));
    r.follow("L4 U6");
    assert_eq!((r.hero, r.stats.health), (loc(45, 5, 10), 41));
    restore(&mut r);
}

#[test]
fn both_paid_approaches_preflight_and_the_shop_refuses_overflows_or_stale_confirm() {
    for (from, dir, need) in [(loc(45, 5, 6), Down, 601), (loc(45, 10, 5), Up, 801)] {
        // Synthetic intact board: all five casters still contribute their authored spells.
        let mut r = Run::new();
        r.hero = from;
        r.stats.yellow_keys = 1;
        r.stats.health = need - 1;
        assert!(matches!(
            r.step(dir),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats.yellow_keys), (from, 1));
        r.stats.health += 1;
        assert!(matches!(r.step(dir), ActionResult::OpenedDoor { .. }));
        assert_eq!((r.stats.health, r.stats.yellow_keys), (need, 0));
    }
    let mut r = at_shop(true);
    r.stats.gold = 1000;
    r.stats.health = MAX_SAVED_STAT - 1999;
    let before = save(&r);
    assert_eq!(r.confirm(Offer), Some(vec![]));
    assert_eq!(save(&r), before);
    // Both play (adjacent clear tiles) and the stale confirmer reject other approaches.
    r.hero = loc(45, 8, 9);
    assert!(r.confirm(Offer).is_none());
    r.hero = loc(45, 8, 7);
    r.stats.health = MAX_SAVED_STAT - 2000;
    assert!(matches!(r.step(Up), ActionResult::Dialogue(Offer)));
    assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
    assert_eq!((r.stats.health, r.stats.gold), (MAX_SAVED_STAT, 0));
    r.hero = loc(45, 8, 9);
    assert!(r.confirm(Tip).is_none());
}
