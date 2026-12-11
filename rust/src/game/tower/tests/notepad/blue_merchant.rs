use super::*;
use crate::game::story::{
    EARLY_BLUE_MERCHANT as SHOP,
    StoryBeat::{EarlyBlueKeyOffer as Offer, EarlyBlueKeyTip as Tip},
};
use serde_json::Value;

fn shop() -> Run {
    super::super::early_blue_merchant::approach(true)
}

fn get_pad_from_shop(r: &mut Run) {
    r.follow("R2 U3 L5 D5 L5 U5 D R3 D2 L3 D R D3 L R2");
    assert_eq!(r.hero, loc(5, 2, 2));
    collect(r);
    r.follow("L2 U3 L U R3 U2 L3 U2 D4 R5 U5 R5 D3 L2");
    assert_eq!(r.hero, loc(6, 8, 7));
}

fn confirm_at_shop(r: &mut Run, beat: StoryBeat) {
    let before = save(r);
    assert!(matches!(r.step(Left), ActionResult::Dialogue(b) if b == beat));
    assert_eq!(save(r), before);
    assert_eq!(r.confirm(beat), Some(vec![SHOP]));
    assert!(r.confirm(beat).is_none());
}

fn legacy(mut v: Value, rev: &str) -> Value {
    v["content"] = json!(rev);
    v.as_object_mut().unwrap().remove("journal");
    v
}

#[test]
fn only_the_confirmed_tip_consults_current_ownership_and_records_once() {
    for held_when_confirming in [true, false] {
        let mut r = shop();
        let wallet = r.stats;
        confirm_at_shop(&mut r, Offer);
        assert_eq!(
            (r.stats.gold, r.stats.blue_keys),
            (wallet.gold - 50, wallet.blue_keys + 1)
        );
        restore(&mut r);
        assert!(!r.tower.has_notepad());
        if held_when_confirming {
            get_pad_from_shop(&mut r);
        }
        assert!(r.tower.notepad_entries().next().is_none());
        let (hero, stats) = (r.hero, r.stats);
        confirm_at_shop(&mut r, Tip);
        assert_eq!((r.hero, r.stats), (hero, stats));
        if !held_when_confirming {
            get_pad_from_shop(&mut r);
        }
        restore(&mut r);
        assert_eq!(
            r.tower.notepad_entries().collect::<Vec<_>>(),
            held_when_confirming
                .then_some(Tip.dialogue())
                .into_iter()
                .collect::<Vec<_>>()
        );
        assert!(r.confirm(Offer).is_none() && r.confirm(Tip).is_none());
    }
}

#[test]
fn a_boss_note_requires_the_departed_paid_vendor_the_pad_and_a_sound_blue_ledger() {
    let mut r = shop();
    get_pad_from_shop(&mut r);
    let unsold = save(&r);
    confirm_at_shop(&mut r, Offer);
    let paid = save(&r);
    confirm_at_shop(&mut r, Tip);
    let valid = save(&r);
    assert_eq!(valid["journal"], json!(["f6_merchant_bosses"]));
    for mut stage in [unsold, paid] {
        stage["journal"] = valid["journal"].clone();
        assert!(load(stage).is_err(), "sale is not a heard clue");
    }
    for field in [
        json!([99]),
        json!(["shop"]),
        json!(["f6_merchant_bosses", "f6_merchant_bosses"]),
    ] {
        let mut bad = valid.clone();
        bad["journal"] = field;
        assert!(load(bad).is_err());
    }
    for field in [ITEM, SHOP, loc(6, 10, 7)] {
        let mut bad = valid.clone();
        let deltas = bad["cells"].as_array_mut().unwrap();
        let prev_len = deltas.len();
        deltas.retain(|d| d["site"] != json!(field));
        assert_eq!(deltas.len() + 1, prev_len);
        assert!(load(bad).is_err(), "forged journal without {field:?}");
    }
    let mut bad = valid.clone();
    bad["stats"]["blue_keys"] = json!(0);
    assert!(load(bad).is_err());
    for (k, v) in [
        ("f6_merchant_note", json!(false)),
        ("f4_guard_note", json!("first")),
    ] {
        let mut bad = valid.clone();
        bad[k] = v;
        assert!(load(bad).is_err(), "mixed revision representations");
    }
    for rev in ["tower-f01-f50-v11", "tower-f01-f50-v12"] {
        let mut old = valid.clone();
        old["content"] = json!(rev);
        assert!(load(old).is_err(), "modern note on a historical board");
        let r = load(legacy(valid.clone(), rev)).unwrap();
        assert!(
            r.tower.notepad_entries().next().is_none(),
            "old departure never creates a new note"
        );
        assert!(r.tower.floor(6).get(SHOP.at).is_none());
    }
}

#[test]
fn source_order_survives_the_third_speaker_and_legacy_migration() {
    let mut r = shop();
    get_pad_from_shop(&mut r);
    confirm_at_shop(&mut r, Offer);
    confirm_at_shop(&mut r, Tip);
    r.follow("R2 U3 L5 D10 L5 U2 R3");
    assert_eq!(r.hero, loc(6, 3, 2));
    hear(&mut r);
    let mut old = legacy(save(&r), "tower-f01-f50-v11");
    old["f6_merchant_note"] = json!(true);
    let migrated = load(old).unwrap();
    assert_eq!(migrated.tower.notepad_entries().collect::<Vec<_>>(), [CLUE]);
    r.follow("L3 D2 R5 U5 L5 U5 D R3 D2 L3 D R D3 L R2");
    super::guard_doors::to_guard(&mut r);
    super::guard_doors::hear_guard(&mut r);
    restore(&mut r);
    assert_eq!(
        r.tower.notepad_entries().collect::<Vec<_>>(),
        [Tip.dialogue(), CLUE, Elder::GuardDoors.line()]
    );
    let mut v13 = save(&r);
    v13["content"] = json!("tower-f01-f50-v13");
    assert_eq!(
        save(&load(v13).unwrap()),
        save(&r),
        "v13 keeps its exact three-note order"
    );
    for (position, expected) in [
        ("first", [Elder::GuardDoors.line(), CLUE]),
        ("after_f6", [CLUE, Elder::GuardDoors.line()]),
    ] {
        let mut old = legacy(save(&r), "tower-f01-f50-v12");
        old["f6_merchant_note"] = json!(true);
        old["f4_guard_note"] = json!(position);
        let migrated = load(old).unwrap();
        assert_eq!(
            migrated.tower.notepad_entries().collect::<Vec<_>>(),
            expected
        );
        let wire = save(&migrated);
        assert!(wire.get("f4_guard_note").is_none() && wire.get("f6_merchant_note").is_none());
    }
}
