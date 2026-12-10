//! The v22 fixture is an ordinary native F5 slot from before this feature:
//! F48 Jade already cost the Pickaxe, F49 and F25 were paid, and the F47/G4021
//! budget includes four F48 guards. Replay inputs, never inject a positive wallet.
use super::{
    checkpoints::restore,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    earthquake::{self as quake, Scroll},
    pickaxe_cache,
    story::StoryBeat::{EarthquakeOffer as Offer, EarthquakeTip as Tip},
    wizard,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn previous() -> Value {
    serde_json::from_str(include_str!(
        "../../../../tests/fixtures/f47-scroll-v22.json"
    ))
    .unwrap()
}
fn bought() -> Run {
    let mut r = load(previous()).unwrap();
    let original = r.stats;
    r.follow("L");
    assert!(matches!(r.step(Down), ActionResult::Dialogue(Offer)));
    assert!(r.confirm(Tip).is_none());
    assert_eq!(r.confirm(Offer), Some(vec![quake::COUNTER]));
    assert_eq!(
        r.stats,
        PlayerStats {
            gold: 21,
            ..original
        }
    );
    assert!(r.tower.has_earthquake() && r.confirm(Offer).is_none());
    r
}
pub(super) fn treasury() -> Run {
    static HELD: OnceLock<Value> = OnceLock::new();
    load(
        HELD.get_or_init(|| {
            let mut r = bought();
            r.confirm(Tip).unwrap();
            r.follow(
                "L3 D L R U R6 D5 R3 D2 L3 D3 R3 U9 L9 U9 R2 D3 R3 D6 U9 D9 R5 U4 R U2 L U4 R L9",
            );
            assert_eq!(r.hero, loc(37, 1, 10));
            assert_eq!(
                (r.stats.health, r.stats.gold, r.stats.red_keys),
                (1192, 21, 1)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}
fn use_scroll(r: &mut Run) -> Vec<Location> {
    quake::use_scroll(&mut r.tower, r.hero, TurnRules::STANDARD)
}
fn omit(v: &mut Value, at: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(at));
}

#[test]
fn real_v22_purchase_cold_scroll_all_source_walls_and_each_loose_pickup() {
    let mut old = previous();
    let r = load(old.clone()).unwrap();
    old["content"] = checkpoint::CONTENT.into();
    assert_eq!(
        save(&r),
        old,
        "retag only; no scroll, synthesized F37 cut or free gold"
    );
    let mut r = bought();
    let paid = save(&r);
    assert!(use_scroll(&mut r).is_empty());
    assert_eq!(save(&r), paid);
    restore(&mut r);
    assert!(matches!(r.step(Down), ActionResult::Dialogue(Tip)));
    assert_eq!(r.confirm(Tip), Some(vec![quake::COUNTER]));
    assert!(r.confirm(Tip).is_none() && r.confirm(Offer).is_none());
    assert_eq!(r.stats.gold, 21);

    let mut r = treasury();
    let before = r.stats;
    let source: Vec<_> = data::load_map(include_str!("../../../../assets/data/map.json"))
        .unwrap()
        .into_iter()
        .filter(|p| p.level == 37 && p.kind == ResourceKind::Environment && p.id == 6)
        .map(|m| TilePos::from_origin_centered(m.point.x, m.point.y))
        .collect();
    assert_eq!(source.len(), 47);
    let masonry: std::collections::BTreeSet<_> = source.iter().copied().collect();
    assert_eq!(masonry.len(), 45);
    assert_eq!(r.tower.earthquake_masonry, masonry);
    let before_board: Vec<_> = r
        .tower
        .floors
        .iter()
        .flat_map(|(&floor, f)| f.iter().map(move |(at, t)| (Location { floor, at }, *t)))
        .collect();
    assert_eq!(r.tower.pickaxe_breach, Some(pickaxe_cache::JADE));
    let mut opened = use_scroll(&mut r);
    opened.sort();
    assert_eq!(
        opened,
        masonry
            .iter()
            .map(|&at| Location { floor: 37, at })
            .collect::<Vec<_>>()
    );
    for (s, tile) in before_board {
        assert_eq!(
            r.tower.floor(s.floor).get(s.at),
            (!(s.floor == 37 && masonry.contains(&s.at))).then_some(&tile),
            "{s:?}"
        );
    }
    assert_eq!((r.hero, r.stats), (loc(37, 1, 10), before));
    restore(&mut r);
    assert!(use_scroll(&mut r).is_empty() && !r.tower.has_earthquake());
    assert_eq!(r.tower.pickaxe_breach, Some(pickaxe_cache::JADE));
    r.follow("R5 D");
    for (y, hp) in [(8, 1392), (7, 1592)] {
        assert!(matches!(
            r.step(Down),
            ActionResult::PickedUp {
                item: ItemKind::Potion(200),
                ..
            }
        ));
        assert_eq!((r.hero, r.stats.health), (loc(37, 6, y), hp));
    }
    assert!(matches!(
        r.step(Down),
        ActionResult::PickedUp {
            item: ItemKind::RedKey,
            ..
        }
    ));
    for count in [1, 2] {
        assert!(matches!(
            r.step(Right),
            ActionResult::PickedUp {
                item: ItemKind::YellowKey,
                ..
            }
        ));
        assert_eq!(r.stats.yellow_keys, count);
    }
    let finished = save(&r);
    assert_eq!(
        finished["earthquake"],
        json!({"spent_f37":{"red":{"epoch":"after_f49_prize","after_f25":true}}})
    );
    assert_eq!(
        (
            r.stats.health,
            r.stats.gold,
            r.stats.blue_keys,
            r.stats.red_keys
        ),
        (1592, 21, 0, 2)
    );
    restore(&mut r);
    assert_eq!(save(&r), finished);
    r.follow("L2 U4 L6");
    assert_eq!(r.hero, loc(38, 1, 10));
    restore(&mut r);
}

#[test]
fn no_early_or_replayed_sale_and_no_dev_spend() {
    let mut r = load(previous()).unwrap();
    assert!(r.confirm(Offer).is_none()); // diagonal
    r.follow("L");
    let before = save(&r);
    for rules in [
        TurnRules {
            invulnerable: true,
            no_clip: false,
        },
        TurnRules {
            invulnerable: false,
            no_clip: true,
        },
    ] {
        assert!(matches!(r.step_with(Down, rules), ActionResult::Bumped));
        assert!(
            crate::game::story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, Offer, rules)
                .is_none()
        );
    }
    assert_eq!(save(&r), before);
    let mut low = super::northwest::at_pin(super::east_approach::CacheRoute::CarryBomb, false);
    low.follow("L3");
    assert!(low.stats.gold < quake::PRICE);
    assert!(matches!(low.step(Down), ActionResult::Dialogue(Offer)));
    let poor = save(&low);
    assert_eq!(low.confirm(Offer), Some(vec![]));
    assert_eq!(save(&low), poor);
    let mut r = treasury();
    let held = save(&r);
    assert!(
        quake::use_scroll(
            &mut r.tower,
            r.hero,
            TurnRules {
                no_clip: true,
                invulnerable: true
            }
        )
        .is_empty()
    );
    assert_eq!(save(&r), held);

    for tag in ["tower-f01-f50-v1", "tower-f01-f49-v20"] {
        let mut bad = save(&bought());
        bad["content"] = json!(tag);
        assert!(load(bad).is_err());
    }
    let paid = save(&bought());
    for site in [
        quake::COUNTER,
        wizard::NW_YELLOW,
        wizard::high::GATE,
        wizard::high::ANCHOR,
    ] {
        let mut bad = paid.clone();
        omit(&mut bad, site);
        assert!(load(bad).is_err(), "{site:?}");
    }
    let mut bad = paid.clone();
    bad.as_object_mut().unwrap().remove("earthquake");
    assert!(load(bad).is_err());
    let mut bad = paid;
    omit(&mut bad, quake::COUNTER);
    append(&mut bad, quake::COUNTER, "healing_tip");
    assert!(load(bad).is_err());
}

#[test]
fn quake_is_a_projection_not_a_forged_pickaxe_or_an_early_red() {
    let mut r = treasury();
    use_scroll(&mut r);
    let open = save(&r);
    for fake in [
        pickaxe_cache::NORTHWEST.wall,
        pickaxe_cache::NORTHEAST.wall,
        loc(37, 5, 5),
        loc(38, 3, 3),
    ] {
        let mut bad = open.clone();
        append(&mut bad, fake, "empty");
        assert!(load(bad).is_err(), "{fake:?}");
    }
    let mut bad = open.clone();
    bad["earthquake"] = json!({"spent_f37":{"red":{"epoch":"after_f49_prize","after_f25":true}}});
    assert!(load(bad).is_err(), "uncollected Red can never be dated");
    r.follow("R5 D4");
    let taken = save(&r);
    for fake in [
        Value::Null,
        json!({"epoch":"before_f38","after_f25":false}),
        json!({"epoch":"before_f40","after_f25":false}),
        json!({"epoch":"before_f49","after_f25":true}),
    ] {
        let mut bad = taken.clone();
        bad["earthquake"]["spent_f37"]["red"] = fake;
        assert!(load(bad).is_err());
    }
    let mut bad = taken.clone();
    bad["stats"]["red_keys"] = json!(1);
    assert!(load(bad).is_err());
    let mut bad = taken;
    bad["earthquake"] = json!(Scroll::Held);
    assert!(load(bad).is_err());
}

#[test]
fn migrated_tool_branches_survive_the_same_masonry_projection() {
    use super::east_approach::{
        CacheRoute::{CarryBomb, FundF49Red},
        entrance,
    };
    for (route, cut) in [
        (CarryBomb, pickaxe_cache::NORTHWEST),
        (FundF49Red, pickaxe_cache::NORTHEAST),
    ] {
        // These routes earned different F15 Pickaxe spends in earlier releases.
        // Exercise the wall projector, not a pretend purchase on these poorer branches.
        let mut r = entrance(route);
        restore(&mut r);
        let stats = r.stats;
        assert_eq!(r.tower.pickaxe_breach, Some(cut));
        assert_eq!(quake::open_masonry(&mut r.tower).len(), 44);
        assert_eq!((r.tower.pickaxe_breach, r.stats), (Some(cut), stats));
        assert!(pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, cut.approach).is_none());
    }
    let mut held = super::jade_sword::landing();
    assert!(held.stats.has_pickaxe && held.tower.pickaxe_breach.is_none());
    assert_eq!(quake::open_masonry(&mut held.tower).len(), 45);
    assert_eq!(
        pickaxe_cache::use_pickaxe(&mut held.tower, &mut held.stats, held.hero),
        Some(pickaxe_cache::JADE.wall)
    );
    assert!(!held.stats.has_pickaxe);
}

#[test]
fn a_red_behind_the_quake_cannot_retroactively_fund_either_real_toll() {
    let mut r = treasury();
    use_scroll(&mut r);
    r.follow("R5 D4");
    let current = save(&r);
    // Remove the independently collected F42 Red. The wallet reconciles,
    // but the real Quake Red was collected after the first F49 entrance.
    let mut bad = current.clone();
    omit(&mut bad, super::super::foothold::NORTH_RED);
    bad["stats"]["red_keys"] = json!(1);
    assert!(load(bad.clone()).is_err_and(|e| e.to_string().contains("unfunded red key")));
    // In the distinct chronology with the key actually claimed before that
    // gate (and before F25), the same wallet would be solvent.
    bad["earthquake"]["spent_f37"]["red"] = json!({"epoch":"before_f49","after_f25":false});
    assert!(load(bad).is_ok());

    // A flat red balance cannot prove F25 admission either: take away F49's
    // loose prize, date the resulting history to the F49 gate (no prize),
    // and keep the true ordering: F25 was paid before the Quake key.
    let mut bad = current;
    bad["demon"]["complete"]["claimed"] = json!(2047 ^ (1 << 9));
    bad["archmage"]["paid"] = json!("after_f49_gate");
    bad["archmage"]["phase"]["defeated"]["claimed"] = json!([
        "after_f49_gate",
        "after_f49_gate",
        "after_f49_gate",
        "after_f49_gate"
    ]);
    bad["earthquake"]["spent_f37"]["red"]["epoch"] = json!("after_f49_gate");
    bad["stats"]["red_keys"] = json!(1);
    assert!(
        load(bad.clone())
            .is_err_and(|e| e.to_string().contains("unfunded red key for F25 admission"))
    );
    bad["earthquake"]["spent_f37"]["red"]["after_f25"] = json!(false);
    assert!(
        load(bad).is_ok(),
        "a genuine claim earlier in the same epoch could pay instead"
    );
}
