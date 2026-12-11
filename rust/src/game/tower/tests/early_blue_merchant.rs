//! Ordinary walks from F1. Only the cap and forgery tests edit stats or board evidence.
use super::{
    checkpoints::restore,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    stats::MAX_SAVED_STAT,
    story::{
        self, EARLY_BLUE_MERCHANT as SELLER, EARLY_YELLOW_MERCHANT as F7,
        StoryBeat::{
            EarlyBlueKeyOffer as Offer, EarlyBlueKeyTip as Tip, EarlyYellowKeyOffer,
            EarlyYellowKeyTip,
        },
    },
};
use serde_json::{Value, json};

pub(super) fn approach(funded: bool) -> Run {
    let mut r = if funded {
        let mut r = super::early_yellow_merchant::at_counter(true);
        assert_eq!(r.confirm(EarlyYellowKeyOffer), Some(vec![F7]));
        r
    } else {
        let mut r = super::shield::f7_arrival(false);
        r.follow("U4 L6 U4 R");
        r
    };
    r.follow("L D4 R6 D5");
    assert_eq!(r.hero, loc(6, 10, 1));
    // Previously opened lower doors, central spine, mage, loose yellow, slime,
    // original northeast yellow door, bat. The east wall is not a shortcut.
    r.follow("U2 L5 U7 R5 D3 L2");
    assert_eq!(r.hero, loc(6, 8, 7));
    assert_eq!(
        (r.stats.health, r.stats.gold),
        if funded { (446, 91) } else { (138, 48) }
    );
    r
}

#[test]
fn one_blue_key_separate_boss_hint_and_a_real_later_spend_survive_restart() {
    let mut r = approach(true);
    let unsold = save(&r);
    assert_eq!((r.stats.yellow_keys, r.stats.blue_keys), (6, 0));
    assert!(matches!(r.step(Left), ActionResult::Dialogue(Offer)));
    assert!(r.confirm(Tip).is_none());
    assert_eq!(save(&r), unsold);
    let old = r.stats;
    assert_eq!(r.confirm(Offer), Some(vec![SELLER]));
    let paid = PlayerStats {
        gold: old.gold - 50,
        blue_keys: 1,
        ..old
    };
    assert_eq!(r.stats, paid);
    restore(&mut r);
    assert!(r.confirm(Offer).is_none());
    assert!(matches!(r.step(Left), ActionResult::Dialogue(Tip)));
    assert!(Tip.dialogue().contains("Every ten floors"));
    assert_eq!(r.confirm(Tip), Some(vec![SELLER]));
    assert!(r.confirm(Tip).is_none());
    restore(&mut r);
    r.follow("L R");
    assert_eq!(r.stats, paid);
    assert_eq!(
        r.tower.floor(6).get([3, 3].into()),
        Some(&crate::game::NotepadElder::MerchantAdvice.tile())
    );
    r.follow("R2 U3 L5 D7 R5 D3");
    assert_eq!(r.hero, loc(7, 10, 1));
    assert_eq!(
        r.tower.floor(7).get(F7.at),
        Some(&Tile::Story(EarlyYellowKeyTip))
    );
    r.follow("U4 L10 U5");
    assert_eq!(r.hero, loc(8, 0, 9));
    r.follow("D4 R4 D2 L4 D3 R");
    assert_eq!(r.hero, loc(8, 1, 0));
    assert!(matches!(
        r.step(Right),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!(r.stats.blue_keys, 0);
    let expected = save(&r);
    let mut v9 = expected.clone();
    v9["content"] = json!("tower-f01-f50-v9");
    assert_eq!(
        save(&load(v9.clone()).unwrap()),
        expected,
        "v9 blue purchased then spent"
    );
    v9["stats"]["blue_keys"] = json!(1);
    assert!(load(v9).is_err(), "v9 still validates the spent blue");
    restore(&mut r);
    assert!(r.tower.floor(6).get(SELLER.at).is_none());
    assert!(r.tower.floor(8).get([2, 0].into()).is_none());
}
#[test]
fn refusal_cancel_capacity_and_each_power_change_nothing() {
    let mut r = approach(false);
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::Dialogue(Offer)));
    assert_eq!(r.confirm(Offer), Some(vec![]));
    assert_eq!(save(&r), before);
    for rev in ["tower-f01-f11-v1", "tower-f01-f50-v7", "tower-f01-f50-v8"] {
        let mut old = before.clone();
        let mut expected = before.clone();
        old["content"] = rev.into();
        if rev == "tower-f01-f11-v1" {
            old.as_object_mut().unwrap().remove("stair_visits");
            expected.as_object_mut().unwrap().remove("stair_visits");
        }
        assert_eq!(save(&load(old).unwrap()), expected);
    }
    let cap = MAX_SAVED_STAT as u32;
    for (gold, keys) in [(49, 0), (50, cap), (50, u32::MAX)] {
        r.stats.gold = gold;
        r.stats.blue_keys = keys;
        let stats = r.stats;
        assert_eq!(r.confirm(Offer), Some(vec![]));
        assert_eq!(r.stats, stats);
        assert_eq!(r.tower.floor(6).get(SELLER.at), Some(&Tile::Story(Offer)));
    }
    r.stats.blue_keys = cap - 1;
    for beat in [Offer, Tip] {
        for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
            let rules = TurnRules {
                invulnerable,
                no_clip,
            };
            let stats = r.stats;
            assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
            assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, beat, rules).is_none());
            assert_eq!(r.stats, stats);
        }
        assert_eq!(r.confirm(beat), Some(vec![SELLER]));
        assert_eq!((r.stats.gold, r.stats.blue_keys), (0, cap));
    }
}
fn omit(slot: &mut Value, site: Location) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|v| v["site"] != json!(site));
}
#[test]
fn an_independent_f6_sale_cannot_be_erased_or_counterfeited_without_any_other_market() {
    let mut r = approach(false);
    // Neither merchant sold anything yet. The alcove potion and skeleton put
    // this real hero above 50 G and open the northern berth.
    r.follow("U L R R L L");
    assert_eq!(
        (r.hero, r.stats.gold, r.stats.blue_keys),
        (loc(6, 7, 8), 54, 0)
    );
    assert_eq!(
        r.tower.floor(7).get(F7.at),
        Some(&Tile::Story(EarlyYellowKeyOffer))
    );
    let mut mint = save(&r);
    mint["stats"]["blue_keys"] = json!(1);
    assert!(load(mint).is_err(), "v9 checks even with no sale receipt");
    for beat in [Offer, Tip] {
        assert!(matches!(r.step(Down),ActionResult::Dialogue(b) if b==beat));
        assert_eq!(r.confirm(beat), Some(vec![SELLER]));
        assert_eq!((r.stats.gold, r.stats.blue_keys), (4, 1));
        let good = save(&r);
        for rev in ["tower-f01-f11-v1", "tower-f01-f50-v7", "tower-f01-f50-v8"] {
            let mut old = good.clone();
            old["content"] = rev.into();
            if rev == "tower-f01-f11-v1" {
                old.as_object_mut().unwrap().remove("stair_visits");
            }
            assert!(load(old).is_err());
        }
        let mut erased = good;
        omit(&mut erased, SELLER);
        assert!(load(erased).is_err());
        restore(&mut r);
    }
}
#[test]
fn both_stages_require_the_fixed_actor_rooted_paid_route_and_exact_blue_wallet() {
    let mut r = approach(true);
    let before = save(&r);
    for site in [loc(7, 8, 7), loc(6, 6, 7), loc(6, 8, 8), SELLER] {
        r.hero = site;
        assert!(r.confirm(Offer).is_none());
    }
    r.hero = loc(6, 8, 7);
    for (site, stage) in [
        (SELLER, "early_yellow_key_tip"),
        (F7, "early_blue_key_tip"),
        (loc(6, 3, 3), "early_blue_key_tip"),
    ] {
        let mut bad = before.clone();
        omit(&mut bad, site);
        append(&mut bad, site, stage);
        assert!(load(bad).is_err());
    }
    for beat in [Offer, Tip] {
        assert_eq!(r.confirm(beat), Some(vec![SELLER]));
        let good = save(&r);
        for value in [0, 2] {
            let mut bad = good.clone();
            bad["stats"]["blue_keys"] = json!(value);
            assert!(load(bad).is_err());
        }
        let mut erased = good.clone();
        omit(&mut erased, SELLER);
        assert!(load(erased).is_err());
        let mut duplicate = good.clone();
        append(
            &mut duplicate,
            SELLER,
            if beat == Offer {
                "early_blue_key_tip"
            } else {
                "empty"
            },
        );
        assert!(load(duplicate).is_err());
        for site in [loc(6, 2, 5), loc(6, 10, 9), loc(6, 10, 7)] {
            let mut bad = good.clone();
            omit(&mut bad, site);
            // Balance the yellow wallet for this corruption: the absent door
            // payment must still sever the route, regardless of the saved pose.
            if site == loc(6, 10, 9) {
                bad["stats"]["yellow_keys"] = json!(7);
            }
            for pose in [loc(6, 8, 7), SELLER, loc(7, 10, 1), loc(8, 0, 9)] {
                bad["hero"] = json!(pose);
                assert!(
                    load(bad.clone()).is_err(),
                    "forged approach {site:?} / {pose:?}"
                );
            }
        }
        let mut stand = good;
        stand["hero"] = json!(SELLER);
        assert_eq!(load(stand).is_ok(), beat == Tip);
    }
    let mut trapped = super::shield::f7_arrival(false);
    trapped.hero = loc(6, 8, 7);
    trapped.stats.gold = 50;
    assert!(matches!(trapped.step(Left), ActionResult::Bumped));
    assert!(trapped.confirm(Offer).is_none());
}
#[test]
fn original_actor_door_and_entry_must_remain_at_their_source_positions() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let enemies =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let props = properties();
    let read = |rows: &[MapResourceInfo]| {
        let unused = loc(0, 0, 0);
        read_floor(6, rows, &enemies, &props, unused, unused, unused)
    };
    assert!(read(&map).is_ok());
    for at in [[7, 7], [10, 9], [0, 9]] {
        let i = map
            .iter()
            .position(|m| {
                m.level == 6 && TilePos::from_origin_centered(m.point.x, m.point.y) == at.into()
            })
            .unwrap();
        let mut changed = map.clone();
        changed[i].point.x = 3.;
        changed[i].point.y = 2.;
        assert!(read(&changed).is_err());
        let mut wrong = map.clone();
        wrong[i].id = 42;
        assert!(read(&wrong).is_err());
    }
}
