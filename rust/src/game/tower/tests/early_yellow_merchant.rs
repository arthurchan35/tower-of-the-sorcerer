//! Both merchant approaches are ordinary routes. The route tests start at F1;
//! only the refusal/cap and forged-checkpoint tests deliberately change data.
use super::{
    checkpoints::restore,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    stats::MAX_SAVED_STAT,
    story::{
        self, EARLY_YELLOW_MERCHANT as COUNTER,
        StoryBeat::{EarlyYellowKeyOffer as Offer, EarlyYellowKeyTip as Tip},
    },
};
use serde_json::json;

pub(super) fn at_counter(blue: bool) -> Run {
    let mut r = super::red_key::after_red_key();
    r.follow("D6 L3 U4 L U2 L U L4");
    assert_eq!(r.hero, loc(7, 0, 9));
    r.follow(if blue { "D4 R4 U4 R" } else { "D4 R6 U4 L" });
    assert_eq!(r.hero, loc(7, 5, 9));
    r
}

#[test]
fn ordinary_choice_five_keys_then_optional_advice_and_permanent_departure() {
    for blue in [true, false] {
        let mut r = at_counter(blue);
        let old_stats = r.stats;
        if blue {
            assert_eq!(
                (
                    old_stats.health,
                    old_stats.gold,
                    old_stats.yellow_keys,
                    old_stats.blue_keys
                ),
                (500, 132, 1, 0)
            );
        } else {
            assert_eq!((old_stats.yellow_keys, old_stats.blue_keys), (0, 1));
        }
        let before = save(&r);
        // A legacy player may already be beside this same, previously inert NPC.
        for old in ["tower-f01-f11-v1", "tower-f01-f50-v6", "tower-f01-f50-v7"] {
            let mut v = before.clone();
            let mut expected = before.clone();
            if old == "tower-f01-f11-v1" {
                // Stair-visit receipts did not exist in this release.
                v.as_object_mut().unwrap().remove("stair_visits");
                expected.as_object_mut().unwrap().remove("stair_visits");
            }
            v["content"] = json!(old);
            assert_eq!(save(&load(v).unwrap()), expected);
        }
        assert!(matches!(r.step(Up), ActionResult::Dialogue(Offer)));
        assert!(r.confirm(Tip).is_none());
        assert_eq!(save(&r), before); // Showing or declining the modal isn't a purchase.
        assert_eq!(r.confirm(Offer), Some(vec![COUNTER]));
        let paid = PlayerStats {
            gold: old_stats.gold - 50,
            yellow_keys: old_stats.yellow_keys + 5,
            ..old_stats
        };
        assert_eq!(r.stats, paid);
        restore(&mut r);
        assert!(r.confirm(Offer).is_none());
        assert!(matches!(r.step(Up), ActionResult::Dialogue(Tip)));
        assert_eq!(r.confirm(Tip), Some(vec![COUNTER]));
        assert!(r.confirm(Tip).is_none());
        assert_eq!(r.stats, paid);
        restore(&mut r);
        assert!(r.tower.floor(7).get(COUNTER.at).is_none());
        r.follow("U D");
        assert_eq!(r.stats, paid);
        if blue {
            // Spend a purchased key on the other original shop approach.
            r.follow("L D4 R2");
            assert!(matches!(
                r.step(Up),
                ActionResult::OpenedDoor {
                    color: DoorColor::Yellow,
                    ..
                }
            ));
            assert_eq!(r.stats.yellow_keys, 5);
            restore(&mut r);
            r.follow("D L6 U5");
        } else {
            r.follow("R D4 L6 U5");
        }
        assert_eq!(r.hero, loc(8, 0, 9));
        restore(&mut r);
    }
}

#[test]
fn refusal_boundaries_and_developer_powers_never_mutate_the_offer() {
    let mut r = super::shield::f7_arrival(false);
    r.follow("U4 L6 U4 R");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(7, 5, 9), 290, 39, 1, 0)
    );
    let poor = save(&r);
    assert!(matches!(r.step(Up), ActionResult::Dialogue(Offer)));
    assert_eq!(r.confirm(Offer), Some(vec![]));
    assert_eq!(save(&r), poor);

    let cap = MAX_SAVED_STAT as u32;
    for (g, y) in [(49, 0), (50, cap - 4), (50, u32::MAX)] {
        r.stats.gold = g;
        r.stats.yellow_keys = y;
        let before = r.stats;
        assert_eq!(r.confirm(Offer), Some(vec![]));
        assert_eq!(r.stats, before);
    }
    r.stats.gold = 50;
    r.stats.yellow_keys = cap - 5;
    for beat in [Offer, Tip] {
        let before = r.stats;
        for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
            let rules = TurnRules {
                invulnerable,
                no_clip,
            };
            assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
            assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, beat, rules).is_none());
            assert_eq!(r.stats, before);
        }
        assert_eq!(r.confirm(beat), Some(vec![COUNTER]));
        assert_eq!((r.stats.gold, r.stats.yellow_keys), (0, cap));
    }
}

#[test]
fn a_claim_needs_the_fixed_actor_revision_funded_keys_and_real_route_not_a_phased_hero() {
    let mut r = at_counter(true);
    let unpaid = save(&r);
    for site in [loc(6, 5, 9), loc(7, 5, 8), loc(7, 4, 9), COUNTER] {
        let original = r.hero;
        r.hero = site;
        assert!(r.confirm(Offer).is_none());
        r.hero = original;
    }
    for stage in ["early_yellow_key_tip", "empty"] {
        let mut paid = unpaid.clone();
        append(&mut paid, COUNTER, stage);
        paid["stats"]["yellow_keys"] = json!(6);
        paid["stats"]["gold"] = json!(0); // gold may already have been spent elsewhere.
        assert!(load(paid.clone()).is_ok());
        for header in [checkpoint::CONTENT, "tower-f01-f50-v7"] {
            let mut erased = paid.clone();
            erased["content"] = json!(header);
            erased["cells"]
                .as_array_mut()
                .unwrap()
                .retain(|d| d["site"] != json!(COUNTER));
            assert!(
                load(erased).is_err(),
                "unsold counter cannot keep the five keys"
            );
        }
        let mut free_blue = paid.clone();
        free_blue["stats"]["blue_keys"] = json!(1);
        assert!(
            load(free_blue).is_err(),
            "the blue approach really cost a blue key"
        );
        for value in [1, 5, 7, 11] {
            let mut bad = paid.clone();
            bad["stats"]["yellow_keys"] = json!(value);
            assert!(load(bad).is_err());
        }
        for old in ["tower-f01-f11-v1", "tower-f01-f49-v7", "tower-f01-f50-v7"] {
            let mut bad = paid.clone();
            bad["content"] = json!(old);
            assert!(load(bad).is_err());
        }
        for site in [loc(6, 2, 5), loc(7, 4, 6), loc(7, 4, 8)] {
            let mut bad = paid.clone();
            bad["cells"]
                .as_array_mut()
                .unwrap()
                .retain(|d| d["site"] != json!(site));
            for hero in [loc(7, 5, 9), loc(8, 0, 9), COUNTER] {
                bad["hero"] = json!(hero);
                assert!(
                    load(bad.clone()).is_err(),
                    "unpaid or unreachable: {site:?} from {hero:?}"
                );
            }
        }
        let mut occupied = paid.clone();
        occupied["hero"] = json!(COUNTER);
        assert_eq!(load(occupied).is_ok(), stage == "empty");
        append(&mut paid, COUNTER, stage);
        assert!(load(paid).is_err());
    }
    for (site, stage) in [
        (COUNTER, "yellow_key_tip"),
        (loc(38, 4, 9), "early_yellow_key_tip"),
        (loc(7, 4, 9), "early_yellow_key_tip"),
    ] {
        let mut bad = unpaid.clone();
        append(&mut bad, site, stage);
        assert!(load(bad).is_err());
    }
    // Disabling no-clip inside the unpaid room is not proof of a cleared approach.
    let mut closed = super::shield::f7_arrival(false);
    closed.hero = loc(7, 5, 9);
    closed.stats.gold = 100;
    assert!(matches!(closed.step(Up), ActionResult::Bumped));
    assert!(closed.confirm(Offer).is_none());
}

#[test]
fn the_fixed_source_actor_doors_and_entry_cannot_be_displaced() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let enemies =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let props = properties();
    let read = |rows: &[MapResourceInfo]| {
        let unused = loc(0, 0, 0);
        read_floor(7, rows, &enemies, &props, unused, unused, unused)
    };
    assert!(read(&map).is_ok());
    for at in [[5, 10], [4, 6], [6, 6], [10, 1]] {
        let index = map
            .iter()
            .position(|m| {
                m.level == 7 && TilePos::from_origin_centered(m.point.x, m.point.y) == at.into()
            })
            .unwrap();
        let mut changed = map.clone();
        changed[index].point.x = 0.;
        changed[index].point.y = 4.; // ordinarily empty (5,9)
        assert!(read(&changed).is_err(), "moved source row at {at:?}");
    }
}
