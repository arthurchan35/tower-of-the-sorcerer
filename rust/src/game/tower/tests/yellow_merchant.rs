//! F38's one-time sale uses the same wallet as F31 and ordinary doors.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    stats::MAX_SAVED_STAT,
    story::{
        StoryBeat::{YellowKeyOffer as Offer, YellowKeyTip as Tip},
        YELLOW_KEY_MERCHANT as COUNTER,
    },
};
use serde_json::json;

#[test]
fn three_authored_approaches_buy_once_then_spend_the_credit_on_another_floor() {
    // This real F38 route already bought the F31 bundle and took the loose
    // key beside this counter. Revisions before v7 had only a blocking actor.
    for (path, from, towards, back) in [
        ("L5", loc(38, 4, 10), Down, "R6"),
        ("L6 D", loc(38, 3, 9), Right, "U R7"),
        ("L4 D", loc(38, 5, 9), Left, "U R5"),
    ] {
        let mut r = load(super::clock_corridors::ready()).unwrap();
        r.follow(path);
        assert_eq!(r.hero, from);
        let mut old = save(&r);
        old["content"] = json!("tower-f01-f49-v6");
        r = load(old.clone()).unwrap();
        old["content"] = json!(checkpoint::CONTENT);
        assert_eq!(save(&r), old);
        assert!(matches!(r.step(towards), ActionResult::Dialogue(Offer)));
        assert!(r.confirm(Tip).is_none());
        assert_eq!(save(&r), old);
        let paid = PlayerStats {
            gold: r.stats.gold - 200,
            yellow_keys: r.stats.yellow_keys + 3,
            ..r.stats
        };
        assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
        old["stats"] = json!(paid);
        append(&mut old, COUNTER, "yellow_key_tip");
        assert_eq!(save(&r), old);
        restore(&mut r);
        assert!(r.confirm(Offer).is_none());
        // Leave one seller untouched after purchase; dismiss the others.
        if from.at.col != 4 {
            assert!(matches!(r.step(towards), ActionResult::Dialogue(Tip)));
            assert_eq!(r.confirm(Tip), Some(vec![COUNTER]));
            assert!(r.confirm(Tip).is_none());
            assert_eq!(r.stats, paid);
            restore(&mut r);
        }
        r.follow(back);
        assert_eq!(r.hero, loc(39, 10, 9));
        r.follow("D L"); // existing F39 loose key
        assert!(matches!(
            r.step(Down),
            ActionResult::OpenedDoor {
                color: DoorColor::Yellow,
                ..
            }
        ));
        assert_eq!(r.stats.yellow_keys, paid.yellow_keys);
        restore(&mut r);
        assert_eq!(
            r.tower.floor(38).get(COUNTER.at),
            (from.at.col == 4).then_some(Tile::Story(Tip)).as_ref()
        );
    }
}

#[test]
fn both_paid_stages_need_the_right_revision_counter_reachable_entrance_and_exact_wallet() {
    let mut r = super::knight_shield::at_stair(false);
    r.follow("L"); // F37 -> F38; the Red door and western Ghost are still solid.
    assert_eq!(r.hero, loc(38, 1, 10));
    let arrival = save(&r);
    r.follow("R3");
    assert_eq!(r.hero, loc(38, 4, 10));
    let mut unsold = save(&r);
    for stage in ["yellow_key_tip", "empty"] {
        let mut early = arrival.clone();
        early["stats"]["yellow_keys"] = json!(early["stats"]["yellow_keys"].as_u64().unwrap() + 3);
        early["stats"]["gold"] = json!(early["stats"]["gold"].as_i64().unwrap() - 200);
        append(&mut early, COUNTER, stage);
        for forged_hero in [loc(38, 4, 10), loc(37, 1, 10)] {
            early["hero"] = json!(forged_hero);
            assert!(
                load(early.clone())
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("unreachable F38"),
                "neither the hero nor departed square may seed a sale"
            );
        }
        let mut paid = unsold.clone();
        append(&mut paid, COUNTER, stage);
        let y = r.stats.yellow_keys;
        paid["stats"]["yellow_keys"] = json!(y + 3);
        paid["stats"]["gold"] = json!(0); // subsequent spending is legal
        assert!(load(paid.clone()).is_ok());
        for wrong in [y, y + 2, y + 4, y + 6] {
            let mut bad = paid.clone();
            bad["stats"]["yellow_keys"] = json!(wrong);
            assert!(load(bad).is_err());
        }
        for version in ["tower-f01-f38-v1", "tower-f01-f49-v5", "tower-f01-f49-v6"] {
            let mut old = paid.clone();
            old["content"] = json!(version);
            assert!(load(old).is_err());
        }
        let mut occupied = paid.clone();
        occupied["hero"] = json!(COUNTER);
        assert_eq!(load(occupied).is_ok(), stage == "empty");
        append(&mut paid, COUNTER, stage);
        assert!(load(paid).is_err());
    }
    for (site, value) in [
        (COUNTER, "late_blue_key_tip"),
        (BUNDLE_MERCHANT, "yellow_key_tip"),
        (loc(38, 3, 9), "yellow_key_tip"),
    ] {
        let mut bad = unsold.clone();
        bad["cells"]
            .as_array_mut()
            .unwrap()
            .retain(|d| d["site"] != json!(site));
        append(&mut bad, site, value);
        assert!(load(bad).is_err());
    }
    assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
    restore(&mut r);
    assert_eq!(
        r.tower.floor(31).get(BUNDLE_MERCHANT.at),
        Some(&Tile::Story(StoryBeat::KeyBundleOffer)),
        "F38 does not require or buy the F31 bundle"
    );
    unsold["hero"] = json!(COUNTER);
    for version in ["tower-f01-f49-v6", checkpoint::CONTENT] {
        unsold["content"] = json!(version);
        assert!(
            load(unsold.clone()).is_err(),
            "occupied solid counter on {version}"
        );
    }
}

#[test]
fn exact_source_counter_and_capacity_preserve_surrounding_masonry_doors_and_loose_key() {
    let mut r = Run::new();
    assert_eq!(
        super::super::foothold::required(38, COUNTER.at),
        Some((ResourceKind::Actor, 36, Tile::Story(Offer)))
    );
    for (site, tile) in [
        ([4, 8], Tile::Wall),
        ([2, 10], Tile::Door(DoorColor::Red)),
        ([6, 8], Tile::Door(DoorColor::Yellow)),
        ([5, 9], Tile::Item(ItemKind::YellowKey)),
    ] {
        assert_eq!(r.tower.floor(38).get(site.into()), Some(&tile));
    }
    let cap = MAX_SAVED_STAT as u32;
    r.stats.gold = 200;
    for site in [
        COUNTER,
        loc(38, 4, 8),
        loc(38, 5, 9),
        loc(37, 4, 10),
        loc(38, 3, 10),
    ] {
        r.hero = site;
        assert!(r.confirm(Offer).is_none());
    }
    r.hero = loc(38, 4, 10);
    for (gold, yellow_keys) in [(199, 0), (200, cap - 2), (200, u32::MAX)] {
        r.stats.gold = gold;
        r.stats.yellow_keys = yellow_keys;
        let before = r.stats;
        assert_eq!(r.confirm(Offer), Some(vec![]));
        assert_eq!(r.stats, before);
        assert_eq!(r.tower.floor(38).get(COUNTER.at), Some(&Tile::Story(Offer)));
    }
    r.stats.yellow_keys = cap - 3;
    assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
    assert_eq!((r.stats.gold, r.stats.yellow_keys), (0, cap));
    r.hero = loc(38, 4, 8);
    assert!(matches!(r.step(Up), ActionResult::Bumped));
    assert!(r.confirm(Tip).is_none());
}
