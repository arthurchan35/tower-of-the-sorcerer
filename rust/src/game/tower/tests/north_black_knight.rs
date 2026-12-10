//! Play back the F48 Jade route, then return on foot through F43. Only the
//! explicit threshold and malformed-slot cases below inject state.
use super::super::foothold::{NORTH_KNIGHT as GUARD, NORTH_RED as KEY};
use super::checkpoints::restore;
use super::east_approach::{CacheRoute, entrance};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome::{Impossible, PlayerDies, PlayerWins},
    farewell, gauntlet, pickaxe_cache,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn approach() -> Run {
    static V3: OnceLock<Value> = OnceLock::new();
    load(
        V3.get_or_init(|| {
            let mut r = super::jade_sword::landing();
            assert_eq!(
                pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero),
                Some(pickaxe_cache::JADE.wall)
            );
            r.follow("L3 R3 D R U R6 D5 R3 D2 L3 D3 R3 U9 L9 U9 R2 D3 R3");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.defense,
                    r.stats.gold,
                    r.stats.red_keys
                ),
                (loc(42, 5, 6), 1831, 242, 251, 387, 0)
            );
            let mut old = save(&r);
            old["content"] = json!("tower-f01-f49-v3");
            old
        })
        .clone(),
    )
    .unwrap()
}

fn earlier_gear() -> Run {
    let mut r = entrance(CacheRoute::FundF49Highs);
    r.follow("R U9 L9 U9 R2 D3 R3");
    assert_eq!(
        (r.hero, r.stats.attack, r.stats.red_keys),
        (loc(42, 5, 6), 192, 1)
    );
    r
}

fn omit(slot: &mut Value, site: Location) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn six_strikes_only_clear_the_guard_then_an_independent_pickup_survives_restart_and_retreat() {
    let mut r = approach();
    let mut expected = save(&r);
    assert!(matches!(r.step(Up), ActionResult::Fought {
        at, outcome: PlayerWins { hp_lost: 895, gold_gained:120 }, opened_gate:None, dialogue:None
    } if at == GUARD.at));
    expected["hero"] = json!(GUARD);
    expected["stats"]["health"] = json!(936);
    expected["stats"]["gold"] = json!(507);
    append(&mut expected, GUARD, "empty");
    assert_eq!(save(&r), expected);
    restore(&mut r);
    assert_eq!(
        r.tower.floor(42).get(KEY.at),
        Some(&Tile::Item(ItemKind::RedKey))
    );
    // Walk the empty room, check both masonry boundaries, and approach the
    // key from the west. Nothing, including saving near it, grants it early.
    r.follow("U L3 U2 R");
    assert_eq!(r.hero, loc(42, 5, 10));
    assert_eq!((r.stats.health, r.stats.red_keys), (936, 0));
    restore(&mut r);
    assert!(
        matches!(r.step(Right), ActionResult::PickedUp {at,item:ItemKind::RedKey} if at == KEY.at)
    );
    expected["hero"] = json!(KEY);
    append(&mut expected, KEY, "empty");
    expected["stats"]["red_keys"] = json!(1);
    assert_eq!(save(&r), expected);
    restore(&mut r);
    r.follow("R L R L D4 L3 U3 L2 U");
    expected["hero"] = json!(loc(43, 0, 9));
    assert_eq!(save(&r), expected);
    restore(&mut r);
}

#[test]
fn armor_and_exact_lethal_threshold_leave_every_cell_and_counter_unchanged() {
    let mut r = earlier_gear();
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), before);
    // A preexisting Red does not bypass armor; Jade is not a special flag
    // either. Only actual attack, defense and survival matter.
    r.stats.attack = 210;
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), before);
    for (defense, loss) in [(251, 895), (250, 900)] {
        let mut r = approach();
        r.stats.defense = defense;
        r.stats.health = loss;
        let before = save(&r);
        assert!(matches!(
            r.step(Up),
            ActionResult::Fought {
                outcome: PlayerDies { hp_needed: 1 },
                ..
            }
        ));
        assert_eq!(save(&r), before);
        r.stats.health = loss + 1;
        r.step(Up);
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold, r.stats.red_keys),
            (GUARD, 1, 507, 0)
        );
        r.follow("U3 R L D4 L3 U3 L2 U");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.red_keys),
            (loc(43, 0, 9), 1, 1)
        );
        restore(&mut r);
    }
    r.stats.attack = 242;
    r.step(Up);
    assert_eq!((r.hero, r.stats.red_keys), (GUARD, 1));
    r.follow("U3 R");
    assert_eq!((r.hero, r.stats.red_keys), (KEY, 2));
    restore(&mut r);
}

#[test]
fn older_boards_preserve_real_custody_but_cannot_claim_any_north_cell() {
    let ordinary = save(&earlier_gear());
    for revision in ["tower-f01-f49-v1", "tower-f01-f49-v2", "tower-f01-f49-v3"] {
        let mut old = ordinary.clone();
        old["content"] = json!(revision);
        assert_eq!(save(&load(old.clone()).unwrap()), ordinary);
        for site in [GUARD, loc(42, 4, 8), loc(42, 5, 9), loc(42, 4, 10), KEY] {
            let mut hero = old.clone();
            hero["hero"] = json!(site);
            let mut cell = old.clone();
            append(&mut cell, site, "empty");
            for bad in [hero, cell] {
                assert!(
                    load(bad)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("F42 north room was sealed")
                );
            }
        }
    }
    let jade = save(&approach());
    assert_eq!(
        (jade["schema"].as_u64(), jade["content"].as_str()),
        (Some(1), Some(checkpoint::CONTENT))
    );
    let mut previous = jade.clone();
    previous["content"] = json!("tower-f01-f49-v3");
    assert_eq!(save(&load(previous).unwrap()), jade);
}

#[test]
fn current_north_claim_needs_the_stair_farewell_real_guard_and_reachable_approach() {
    let mut r = approach();
    let before = save(&r);
    let mut hero = before.clone();
    hero["hero"] = json!(loc(42, 5, 8));
    assert!(load(hero).is_err());
    let mut loose = before;
    append(&mut loose, KEY, "empty");
    loose["stats"]["red_keys"] = json!(1);
    assert!(load(loose).is_err());
    r.step(Up);
    r.follow("U3 R L D4 L3 U3 L2 U");
    let claimed = save(&r);
    assert!(load(claimed.clone()).is_ok());
    for site in [GUARD, gauntlet::CAPTAIN, farewell::PLATE, farewell::CAPTAIN] {
        let mut bad = claimed.clone();
        omit(&mut bad, site);
        assert!(load(bad).is_err(), "{site:?}");
    }
    let mut closed_route = claimed.clone();
    // Close the paid F41 center door on the only first journey to F42.
    omit(&mut closed_route, loc(41, 5, 4));
    closed_route["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(
        load(closed_route)
            .err()
            .unwrap()
            .to_string()
            .contains("unreachable foothold cell")
    );
    let mut underpowered = save(&earlier_gear());
    append(&mut underpowered, GUARD, "empty");
    underpowered["stats"]["attack"] = json!(210);
    assert!(
        load(underpowered)
            .err()
            .unwrap()
            .to_string()
            .contains("undamageable chamber guard")
    );
}

#[test]
fn the_f42_key_cannot_retroactively_pay_the_red_doors_before_it() {
    let mut r = approach();
    r.step(Up);
    r.follow("U3 R");
    let owned = save(&r);
    assert_eq!(owned["stats"]["red_keys"], 1);
    // Even after spending this key later (e.g. F49), each previous chapter
    // must have been funded with keys available before advancing.
    for stage in ["before_vampire_door", "after_vampire_door"] {
        let mut paid = owned.clone();
        paid["red_key_purchase"] = json!(stage);
        assert!(load(paid).is_ok());
    }
    let mut bad = owned.clone();
    omit(&mut bad, RED_KEY_MERCHANT);
    bad.as_object_mut().unwrap().remove("red_key_purchase");
    bad["stats"]["red_keys"] = json!(0);
    assert!(
        load(bad)
            .err()
            .unwrap()
            .to_string()
            .contains("unfunded red key")
    );
    let mut duplicate = owned;
    duplicate["stats"]["red_keys"] = json!(2);
    assert!(load(duplicate).is_err());
}

#[test]
fn the_actual_ground_key_pays_the_later_f49_gate_and_stays_spent_after_reload() {
    let mut r = approach();
    r.follow("U4 R L D4 L3 U3 L2 U D9 R9 D9");
    r.follow("L2 U3 R3 U2 L3 U5 L7 U9 L6 D4 L4 D5 D");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.red_keys),
        (loc(49, 1, 0), 719, 1)
    );
    assert!(matches!(
        r.step(Right),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.red_keys),
        (loc(49, 2, 0), 719, 0)
    );
    restore(&mut r);
    r.follow("L2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.red_keys),
        (loc(48, 0, 1), 719, 0)
    );
}

#[test]
fn exact_original_north_placements_use_the_shared_enemy_and_ground_item() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|m| m.level == 42).collect();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let props = properties();
    let build = |rows: &[_]| {
        read_floor(
            42,
            rows,
            &stats,
            &props,
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (floor, _) = build(&rows).unwrap();
    let Some(Tile::Enemy(e)) = floor.get(GUARD.at) else {
        panic!("missing Black Knight")
    };
    assert_eq!(
        (
            e.id,
            e.stats.health,
            e.stats.attack,
            e.stats.defense,
            e.stats.gold
        ),
        (30, 180, 430, 210, 120)
    );
    assert_eq!(floor.get(KEY.at), Some(&Tile::Item(ItemKind::RedKey)));
    for at in [
        GUARD.at,
        KEY.at,
        [4, 7].into(),
        [6, 7].into(),
        [3, 8].into(),
        [7, 10].into(),
    ] {
        let index = rows
            .iter()
            .position(|m| TilePos::from_origin_centered(m.point.x, m.point.y) == at)
            .unwrap();
        let mut missing = rows.clone();
        missing.remove(index);
        assert!(build(&missing).is_err(), "{at:?}");
        let mut wrong = rows.clone();
        wrong[index].id += 1;
        assert!(build(&wrong).is_err(), "{at:?}");
    }
    for at in [GUARD.at, KEY.at, [4, 7].into()] {
        let mut extra = *rows
            .iter()
            .find(|m| TilePos::from_origin_centered(m.point.x, m.point.y) == at)
            .unwrap();
        extra.point.x = 0.0;
        extra.point.y = 4.0;
        let mut duplicate = rows.clone();
        duplicate.push(extra);
        assert!(build(&duplicate).is_err());
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_enter_either_flank_or_phase_through_the_living_knight() {
    let mut r = earlier_gear();
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    for (side, back) in [(Left, Right), (Right, Left)] {
        r.step_with(side, rules);
        let flank = save(&r);
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert_eq!(save(&r), flank);
        r.step_with(back, rules);
    }
    let before = save(&r);
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::Fought {
            outcome: Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), before);
}
