//! Ordinary routes keep the F15 tool instead of taking either F37 reward.
use super::checkpoints::restore;
use super::east_approach::{CacheRoute, entrance};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, Weapon,
    pickaxe_cache::{self, JADE, JADE_ITEM, NORTHEAST, NORTHWEST, SWORD},
    wizard,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn landing() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = entrance(CacheRoute::CarryToJade);
            r.follow("L2 U3 R3 U2 L3 U4");
            assert!(matches!(
                r.step(Up),
                ActionResult::Fought {
                    outcome: CombatOutcome::PlayerWins {
                        hp_lost: 396,
                        gold_gained: 90
                    },
                    ..
                }
            ));
            r.follow("R3 D2 U2 L10");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.defense,
                    r.stats.gold,
                    r.stats.yellow_keys,
                    r.stats.blue_keys,
                    r.stats.red_keys,
                    r.stats.has_pickaxe
                ),
                (JADE.approach, 2131, 192, 251, 387, 2, 2, 0, true)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}

fn use_tool(r: &mut Run) -> Option<Location> {
    pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero)
}

fn drop_delta(slot: &mut Value, site: Location) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn one_break_only_then_an_ordinary_pickup_and_a_paid_retreat() {
    let mut r = landing();
    let mut expected = save(&r);
    assert!(matches!(r.step(Left), ActionResult::Bumped));
    assert_eq!(save(&r), expected);
    r.follow("U");
    let other = save(&r);
    assert_eq!(use_tool(&mut r), None);
    assert_eq!(save(&r), other);
    r.follow("D");
    assert_eq!(use_tool(&mut r), Some(JADE.wall));
    append(&mut expected, JADE.wall, "empty");
    expected["stats"]
        .as_object_mut()
        .unwrap()
        .remove("has_pickaxe");
    assert_eq!(save(&r), expected);
    assert_eq!(use_tool(&mut r), None);
    assert_eq!(save(&r), expected);
    r.follow("L2");
    restore(&mut r);
    assert_eq!(r.hero, loc(48, 8, 1));
    assert!(
        matches!(r.step(Left), ActionResult::PickedUp {at, item} if at == SWORD.at && item == JADE_ITEM)
    );
    append(&mut expected, SWORD, "empty");
    expected["hero"] = json!(SWORD);
    expected["stats"]["attack"] = json!(242);
    expected["stats"]["weapon"] = json!("jade_sword");
    assert_eq!(save(&r), expected);
    restore(&mut r);
    assert_eq!(save(&r), expected);

    // Walk all nine room cells. Only the eastern wall was consumed.
    r.follow("D L U2 R");
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.follow("R D2 L U"); // moving back onto the sword never awards another +50
    assert_eq!((r.hero, r.stats.attack), (SWORD, 242));
    r.follow("R3 D");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 2131));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack),
        (loc(45, 9, 10), 1831, 242)
    );
    restore(&mut r);
}

#[test]
fn a_real_northeast_spend_can_visit_but_never_open_the_jade_wall() {
    let mut r = super::red_entry::strong_stair();
    r.follow("U5 R4 U4 R6 D9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.has_pickaxe),
        (JADE.approach, 2436, false)
    );
    let before = save(&r);
    for revision in [
        "tower-f01-f48-v6",
        "tower-f01-f49-v1",
        "tower-f01-f49-v2",
        "tower-f01-f49-v3",
        checkpoint::CONTENT,
    ] {
        let mut old = before.clone();
        old["content"] = json!(revision);
        let mut r = load(old).unwrap();
        assert_eq!(use_tool(&mut r), None);
        assert!(matches!(r.step(Left), ActionResult::Bumped));
        assert_eq!(save(&r), before);
    }
    // Even a stale in-memory inventory flag cannot consume another real wall.
    r.stats.has_pickaxe = true;
    assert_eq!(use_tool(&mut r), None);
}

#[test]
fn revision_tool_identity_and_actual_journey_are_independent_proofs() {
    let mut r = landing();
    let held = save(&r);
    for revision in ["tower-f01-f48-v6", "tower-f01-f49-v1", "tower-f01-f49-v2"] {
        let mut old = held.clone();
        old["content"] = json!(revision);
        assert_eq!(save(&load(old.clone()).unwrap()), held);
        for pos in [JADE.wall, loc(48, 6, 0), SWORD, loc(48, 8, 2)] {
            let mut bad = old.clone();
            bad["hero"] = json!(pos);
            assert!(load(bad).is_err());
        }
        for pos in [JADE.wall, SWORD] {
            let mut bad = old.clone();
            append(&mut bad, pos, "empty");
            assert!(load(bad).is_err());
        }
        old["stats"]["weapon"] = json!("jade_sword");
        assert!(load(old).is_err());
    }
    assert_eq!(use_tool(&mut r), Some(JADE.wall));
    let opened = save(&r);
    r.follow("L3");
    let owned = save(&r);
    assert_eq!(owned["schema"], 1);
    assert_eq!(owned["content"], checkpoint::CONTENT);
    let deny = |slot| assert!(load(slot).is_err());
    for source in [&opened, &owned] {
        for forbidden in [NORTHWEST.wall, NORTHEAST.wall, loc(48, 9, 2), loc(48, 7, 3)] {
            let mut bad = source.clone();
            append(&mut bad, forbidden, "empty");
            deny(bad);
        }
        for missing in [
            octopus::CENTER,
            octopus::SEAL,
            wizard::high::GATE,
            loc(14, 5, 2),
        ] {
            let mut bad = source.clone();
            drop_delta(&mut bad, missing);
            deny(bad);
        }
        let mut bad = source.clone();
        bad["stats"]["has_pickaxe"] = true.into();
        deny(bad);
        let mut bad = source.clone();
        drop_delta(&mut bad, JADE.wall);
        deny(bad);
    }
    let mut bad = opened.clone();
    bad["stats"]["weapon"] = json!("jade_sword");
    deny(bad);
    let mut bad = held.clone();
    append(&mut bad, SWORD, "empty");
    deny(bad);
    let mut bad = owned.clone();
    bad["stats"]["weapon"] = Value::Null;
    deny(bad);
    let mut bad = owned.clone();
    bad["stats"]["attack"] = 180.into();
    deny(bad);
    let mut bad = owned.clone();
    bad["stats"]["weapon"] = json!("iron_sword");
    drop_delta(&mut bad, loc(5, 10, 0));
    deny(bad);

    // Equipment records the last pickup, not a permanent Jade identity.
    for kind in [Weapon::IronSword, Weapon::SilverSword, Weapon::KnightSword] {
        let mut later = owned.clone();
        later["stats"]["weapon"] = json!(kind);
        assert!(load(later).is_ok());
    }
}

#[test]
fn the_jade_chamber_requires_the_exact_original_raw_and_typed_layout() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|m| m.level == 48).collect();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |rows: &[_], props: &_| {
        read_floor(
            48,
            rows,
            &stats,
            props,
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let props = properties();
    let (mut floor, spawn) = build(&rows, &props).unwrap();
    assert_eq!(spawn, JADE.approach.at);
    for at in [
        SWORD.at,
        JADE.wall.at,
        [5, 1].into(),
        [9, 2].into(),
        [7, 3].into(),
    ] {
        let index = rows
            .iter()
            .position(|r| TilePos::from_origin_centered(r.point.x, r.point.y) == at)
            .unwrap();
        let mut missing = rows.clone();
        missing.remove(index);
        assert!(build(&missing, &props).is_err());
        let mut wrong = rows.clone();
        wrong[index].id += 1;
        assert!(build(&wrong, &props).is_err());
    }
    let mut wrong = props.clone();
    wrong
        .get_mut(&(ResourceKind::Item, 30))
        .unwrap()
        .attack_bonus = Some(49);
    assert!(build(&rows, &wrong).is_err());
    for col in 6..=8 {
        for row in 0..=2 {
            let at = TilePos::new(col, row);
            let tile = (at == SWORD.at).then_some(Tile::Item(JADE_ITEM));
            assert_eq!(floor.get(at), tile.as_ref());
            floor.set(at, Tile::Wall);
            assert!(pickaxe_cache::validate_jade(&floor).is_err());
            if let Some(t) = tile {
                floor.set(at, t);
            } else {
                floor.remove(at);
            }
        }
    }
    assert_eq!(
        floor.get([7, 3].into()),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
    floor.remove([7, 3].into());
    assert!(pickaxe_cache::validate_jade(&floor).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_mine_jade_or_go_through_its_magic_door() {
    let mut r = landing();
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let before = save(&r);
    assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    assert_eq!(use_tool(&mut r), Some(JADE.wall));
    r.follow("L3 U");
    let claimed = save(&r);
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert_eq!(save(&r), claimed);
}
