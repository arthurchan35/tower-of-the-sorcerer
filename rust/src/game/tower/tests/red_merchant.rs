//! The northwest merchant is approached on foot, not through a Mirror or
//! the separate concealed northeast actor. An early sale can fund F20.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    fire_jar,
    story::StoryBeat::{FireJarOffer, RedKeyOffer, RedKeyTip},
};
use serde_json::{Value, json};

fn omit(v: &mut Value, at: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(at));
}

fn early_counter() -> Run {
    let mut r = super::cross::at_blue_door();
    super::cross::reveal(&mut r);
    r.step(Up);
    assert_eq!(
        (r.hero, r.stats.gold, r.stats.red_keys),
        (loc(19, 5, 8), 958, 0)
    );
    // Take two yellow keys in the already-open Cross room. Leave F14's
    // concealed red key untouched: only the merchant can pay the Vampire.
    r.follow("D L2 D U R4 D U L2 U");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(19, 5, 8), 3));
    r.follow("D L D2 R D2 L5 U7 R U R3 D R U L D6 R D3 U3 L U2 R U4 R U R4 D3 L2 D7 L2 U L D U2 R3 D2 R2 D L9 R4 U");
    assert_eq!(r.hero, loc(12, 5, 1));
    // Bound only the RNG for repeated, paid Fire Jar offers. The merchant
    // has no lifetime-gold ceiling and doesn't require these particular rolls.
    for (category, amount) in [(61, 19), (61, 19), (31, 19), (31, 19), (31, 19), (99, 199)] {
        assert!(matches!(r.step(Up), ActionResult::Dialogue(FireJarOffer)));
        fire_jar::replay(&mut r.stats, category, amount);
    }
    r.follow("D R4 U2 R U3 L4 U L6 U2 R2 U2");
    assert_eq!(r.hero, loc(12, 2, 10));
    assert!(matches!(r.step(Left), ActionResult::RevealedPassage { at } if at == [1, 10].into()));
    assert_eq!(r.hero, loc(12, 2, 10));
    r.step(Left);
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(12, 1, 10), 1));
    assert_eq!(
        r.tower.floor(12).get([10, 10].into()),
        Some(&Tile::Blocker(Blocker::ConcealedMerchant))
    );
    r
}

#[test]
fn an_early_sale_can_fund_the_vampire_without_the_floor14_or_floor34_keys() {
    let mut r = early_counter();
    let old = save(&r);
    assert!(matches!(r.step(Left), ActionResult::Dialogue(RedKeyOffer)));
    assert_eq!(save(&r), old);
    assert!(r.confirm(RedKeyTip).is_none());
    let before = r.stats;
    assert_eq!(r.confirm(RedKeyOffer), Some(vec![RED_KEY_MERCHANT]));
    assert_eq!(
        r.stats,
        PlayerStats {
            gold: before.gold - 800,
            red_keys: 1,
            ..before
        }
    );
    assert!(r.confirm(RedKeyOffer).is_none());
    restore(&mut r);
    let bought = save(&r);
    assert_eq!(bought["red_key_purchase"], "before_vampire_door");
    assert!(matches!(r.step(Left), ActionResult::Dialogue(RedKeyTip)));
    assert_eq!(r.confirm(RedKeyTip), Some(vec![RED_KEY_MERCHANT]));
    assert!(r.confirm(RedKeyTip).is_none());
    restore(&mut r);
    let departed = save(&r);
    let mut unfunded_f10 = departed.clone();
    omit(&mut unfunded_f10, loc(8, 9, 9));
    unfunded_f10["stats"]["red_keys"] = json!(0);
    assert!(
        load(unfunded_f10).is_err(),
        "a genuine F12 purchase cannot retroactively fund F10"
    );
    for s in [bought.clone(), departed.clone()] {
        for (at, change) in [
            (loc(12, 1, 10), None), // loose wall
            (loc(12, 3, 6), None),  // central corridor's paid yellow door
            (loc(12, 0, 7), None),  // west room's paid yellow door
            (loc(12, 2, 9), None),  // Great Bat
            (RED_KEY_MERCHANT, Some("merchant_tip")),
            (RED_KEY_MERCHANT, Some("key_bundle_tip")),
            (RED_KEY_MERCHANT, None),
        ] {
            let mut bad = s.clone();
            omit(&mut bad, at);
            if let Some(value) = change {
                append(&mut bad, at, value);
            }
            assert!(load(bad).is_err(), "{at:?} {change:?}");
        }
        for red in [0, 2] {
            let mut bad = s.clone();
            bad["stats"]["red_keys"] = json!(red);
            assert!(load(bad).is_err());
        }
        for color in ["yellow_keys", "blue_keys"] {
            let mut bad = s.clone();
            bad["stats"][color] = json!(r.stats.yellow_keys + 3);
            assert!(load(bad).is_err());
        }
        for previous in ["tower-f01-f39-v1", "tower-f01-f38-v1", "tower-f01-f20-v3"] {
            let mut bad = s.clone();
            bad["content"] = json!(previous);
            assert!(load(bad).is_err());
        }
        let mut bad = s.clone();
        bad.as_object_mut().unwrap().remove("red_key_purchase");
        assert!(load(bad).is_err());
        let mut bad = s;
        bad["red_key_purchase"] = json!("after_vampire_door");
        assert!(load(bad).is_err(), "F20 still closed");
    }
    r.follow("R D2 L2 D2 R6 D R4 D3 L D2 L4 U");
    assert_eq!(r.hero, loc(12, 5, 1));
    r.follow(super::fire_jar::BACK_TO_F20);
    assert_eq!((r.hero, r.stats.red_keys), (vampire::MOUTH, 1));
    assert_eq!(
        r.tower.floor(14).get([0, 8].into()),
        Some(&Tile::Blocker(Blocker::ConcealedRedKey))
    );
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    assert_eq!(r.stats.red_keys, 0);
    restore(&mut r);
    let mut bad = save(&r);
    bad["red_key_purchase"] = json!("after_vampire_door");
    assert!(
        load(bad).is_err(),
        "a late purchase balances the wallet but cannot pay the earlier F20 door"
    );
}

#[test]
fn an_unpaid_counter_cannot_mint_a_red_key_or_accept_a_sale_from_inside_the_wall() {
    let mut r = early_counter();
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f39-v1");
    let mut modern = old.clone();
    modern["content"] = json!(checkpoint::CONTENT);
    assert_eq!(save(&load(old).unwrap()), modern);
    let mut forged = modern.clone();
    forged["stats"]["red_keys"] = json!(1);
    assert!(load(forged).is_err());
    forged = modern;
    forged["red_key_purchase"] = json!("before_vampire_door");
    assert!(load(forged).is_err());
    for (cash, keys) in [
        (799, 0),
        (800, crate::game::stats::MAX_SAVED_STAT as u32),
        (800, u32::MAX),
    ] {
        r.stats.gold = cash;
        r.stats.red_keys = keys;
        let before = r.stats;
        assert_eq!(r.confirm(RedKeyOffer), Some(vec![]));
        assert_eq!(r.stats, before);
        assert_eq!(r.tower.red_key_purchase, None);
    }
    r.tower.set(loc(12, 1, 10), Tile::SecretDoor);
    assert!(
        r.confirm(RedKeyOffer).is_none(),
        "cannot buy from within the loose wall"
    );
}

#[test]
fn the_previous_floor39_run_keeps_its_chapters_and_can_buy_but_not_backdate_a_late_key() {
    use super::clock_corridors::{OUT, ready};
    let mut r = load(ready()).unwrap();
    r.step(Right);
    r.follow(OUT);
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.red_keys),
        (loc(39, 10, 1), 1366, 2050, 0)
    );
    let mut legacy = save(&r);
    legacy["content"] = json!("tower-f01-f39-v1");
    let mut bundle_tip = legacy.clone();
    omit(&mut bundle_tip, BUNDLE_MERCHANT);
    append(&mut bundle_tip, BUNDLE_MERCHANT, "key_bundle_tip");
    let pending = load(bundle_tip).unwrap();
    assert_eq!(pending.stats, r.stats);
    assert_eq!(
        pending.tower.floor(31).get(BUNDLE_MERCHANT.at),
        Some(&Tile::Story(StoryBeat::KeyBundleTip))
    );
    r = load(legacy.clone()).unwrap();
    legacy["content"] = json!(checkpoint::CONTENT);
    assert_eq!(
        legacy,
        save(&r),
        "migrate the entire F39 slot with no payout"
    );
    assert_eq!(r.tower.landing(loc(39, 10, 0)), Some(loc(40, 9, 0)));
    descend_to_counter(&mut r);
    let before = r.stats;
    assert!(matches!(r.step(Left), ActionResult::Dialogue(RedKeyOffer)));
    r.confirm(RedKeyOffer).unwrap();
    let paid = PlayerStats {
        gold: 1422,
        red_keys: 1,
        ..before
    };
    for pending in [true, false] {
        if !pending {
            r.confirm(RedKeyTip).unwrap();
        }
        restore(&mut r);
        assert_eq!(r.stats, paid);
        let previous = save(&r);
        assert_eq!(previous["red_key_purchase"], "after_vampire_door");
        let mut bad = previous.clone();
        // Leave the legitimate F14 key *on its released cache*, not in the
        // wallet. F34 can pay F38 but the later F12 purchase cannot pay F20.
        omit(&mut bad, loc(14, 0, 8));
        append(&mut bad, loc(14, 0, 8), "red_key");
        bad["stats"]["red_keys"] = json!(0);
        assert!(
            load(bad).is_err(),
            "wallet balances but the Vampire was unfunded"
        );
        for site in [
            shield_trap::PLATE,
            shield_trap::WALL,
            shield_trap::SHIELD,
            BUNDLE_MERCHANT,
        ] {
            let mut bad = previous.clone();
            omit(&mut bad, site);
            assert!(
                load(bad).is_err(),
                "earlier progress still required at {site:?}"
            );
        }
        assert!(r.confirm(RedKeyOffer).is_none());
    }
}

/// Ordinary F39 → F12 backtrack, including the keys used to reach the counter.
pub(super) fn descend_to_counter(r: &mut Run) {
    // Match the native standard route. No mods, Fire Jar rolls or teleports:
    // three F38 keys, the southeast F34 reserve, then F19/F18 loose keys.
    for segment in [
        super::clock_corridors::BACK,
        "D R D5 L2 U3 D3 R2 U5 L U L9",
        "D L D8 R D R9 L D L4 U10 R5 L5 D L4 D9 R2 U2 R3 D2 R5 D L U L4",
        "L3 U L U8 L R9 L U L4 D10 L U9 D9 U9 L4 D L D9 R9 L8 U L U L D4 L10 U5 D4 U9 D9",
        "U4 R2 U2 L4 D D R2 D2 L4 U L U6 R U R3 D R2 U R4 D4",
        "U4 L4 D L U L D6 R D3 U9 R U R2 D R2 D3 L2 D6 L3 U2 R3 D3 R2 L9",
    ] {
        r.follow(segment);
    }
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(12, 1, 0), 7));
    r.follow("R8 U2 R U3 L4 U L6 U2 R2 U2 L2");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys
        ),
        (loc(12, 1, 10), 1264, 136, 181, 2222, 5)
    );
}
