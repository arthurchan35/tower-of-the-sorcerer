//! Start with authentic old boards: a keyed Jade hero returning after the
//! northern Knight, or the ordinary one-key route to the Captain's guide.
use super::super::foothold::{WEST_BAT as BAT, WEST_DOOR as DOOR};
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, farewell, gauntlet};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn mouth() -> Run {
    static OLD: OnceLock<Value> = OnceLock::new();
    load(
        OLD.get_or_init(|| {
            let mut r = super::north_black_knight::approach();
            r.follow("U4 R L D4 L5");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.gold,
                    r.stats.yellow_keys,
                    r.stats.red_keys
                ),
                (loc(42, 0, 6), 936, 507, 2, 1)
            );
            let mut v = save(&r);
            v["content"] = json!("tower-f01-f49-v4");
            v
        })
        .clone(),
    )
    .unwrap()
}

fn omit(slot: &mut Value, site: Location) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn ordinary_yellow_bat_and_three_loose_supplies_resume_one_turn_at_a_time() {
    let mut r = mouth();
    let mut expected = save(&r);
    assert_eq!(expected["content"], checkpoint::CONTENT);
    assert!(
        matches!(r.step(Down), ActionResult::OpenedDoor { at, color: DoorColor::Yellow } if at == DOOR.at)
    );
    append(&mut expected, DOOR, "empty");
    expected["hero"] = json!(DOOR);
    expected["stats"]["yellow_keys"] = json!(1);
    assert_eq!(save(&r), expected);
    restore(&mut r);
    r.follow("D R2");
    assert!(
        matches!(r.step(Down), ActionResult::Fought { at, outcome: CombatOutcome::PlayerWins {
        hp_lost:139, gold_gained:50 }, opened_gate:None, dialogue: None } if at == BAT.at)
    );
    append(&mut expected, BAT, "empty");
    expected["hero"] = json!(BAT);
    expected["stats"]["health"] = json!(797);
    expected["stats"]["gold"] = json!(557);
    assert_eq!(save(&r), expected);
    restore(&mut r);
    for (dir, x, item, counter, value) in [
        (Down, 2, ItemKind::YellowKey, "yellow_keys", 2),
        (Left, 1, ItemKind::YellowKey, "yellow_keys", 3),
        (Left, 0, ItemKind::LARGE_POTION, "health", 1297),
    ] {
        let site = loc(42, x, 2);
        assert!(
            matches!(r.step(dir), ActionResult::PickedUp { at, item: got } if at == site.at && got == item)
        );
        append(&mut expected, site, "empty");
        expected["hero"] = json!(site);
        expected["stats"][counter] = json!(value);
        assert_eq!(save(&r), expected);
        let mut old = expected.clone();
        old["content"] = json!("tower-f01-f49-v9");
        assert_eq!(save(&load(old).unwrap()), expected);
        restore(&mut r);
    }
    // The optional second Bat has not been fought or paid out.
    assert!(matches!(r.tower.floor(42).get([0, 1].into()), Some(Tile::Enemy(e)) if e.id == 29));
    r.follow("R2 U2 L2 U2");
    expected["hero"] = json!(loc(42, 0, 6));
    assert_eq!(save(&r), expected);
    restore(&mut r);

    // Spend two yellows on earlier floors *after* earning these supplies.
    // A valid wallet need not still hold both keys when the player reloads.
    r.follow("R5 D6 U4 L2 D2 U2 R2 U5 D9 R5 U L2");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(39, 7, 1), 1));
    restore(&mut r);
}

#[test]
fn zero_keys_or_lethal_combat_never_spend_future_supplies() {
    let mut poor = super::captain_farewell::previous(false);
    super::captain_farewell::encounter(&mut poor);
    poor.follow("R U5 L5");
    assert_eq!((poor.hero, poor.stats.yellow_keys), (loc(42, 0, 6), 0));
    let before = save(&poor);
    assert!(matches!(
        poor.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&poor), before);
    poor.follow("R5 D6");
    assert_eq!(poor.hero, loc(41, 5, 1));

    let mut r = mouth();
    r.follow("D2 R2");
    // Isolate the death boundary; the ordinary seeded run above uses real HP.
    r.stats.health = 139;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
            ..
        }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 140;
    r.step(Down);
    assert_eq!((r.hero, r.stats.health, r.stats.gold), (BAT, 1, 557));
    r.follow("U L2 U2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(42, 0, 6), 1, 1)
    );
    restore(&mut r);
}

#[test]
fn old_boards_keep_jade_and_north_but_cannot_claim_any_west_coordinate() {
    let current = save(&mouth());
    let mut v4 = current.clone();
    v4["content"] = json!("tower-f01-f49-v4");
    assert_eq!(save(&load(v4).unwrap()), current);
    for rev in [
        "tower-f01-f49-v1",
        "tower-f01-f49-v2",
        "tower-f01-f49-v3",
        "tower-f01-f49-v4",
    ] {
        for (x, y) in [
            (0, 5),
            (0, 4),
            (1, 4),
            (2, 4),
            (2, 3),
            (2, 2),
            (1, 2),
            (0, 2),
        ] {
            let site = loc(42, x, y);
            let mut v = current.clone();
            v["content"] = json!(rev);
            let mut hero = v.clone();
            hero["hero"] = json!(site);
            append(&mut v, site, "empty");
            for bad in [v, hero] {
                assert!(
                    load(bad)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("F42 west supplies were sealed")
                );
            }
        }
    }
}

#[test]
fn v5_requires_payment_the_won_fight_and_a_connected_approach_not_a_reward_projection() {
    let mut r = mouth();
    let before = save(&r);
    for xy in [[0, 5], [1, 4], [2, 3], [0, 2]] {
        let mut bad = before.clone();
        bad["hero"] = json!(loc(42, xy[0], xy[1]));
        assert!(load(bad).is_err());
    }
    r.follow("D2 R2");
    let paid = save(&r);
    for x in 0..=2 {
        let site = loc(42, x, 2);
        let mut hero = paid.clone();
        hero["hero"] = json!(site);
        let mut prize = paid.clone();
        append(&mut prize, site, "empty");
        prize["stats"][if x == 0 { "health" } else { "yellow_keys" }] =
            json!(if x == 0 { 1436 } else { 2 });
        for bad in [hero, prize] {
            assert!(load(bad).is_err(), "bypassed living Bat at {site:?}");
        }
    }
    r.follow("D2 L2");
    let claimed = save(&r);
    // The last pre-bottle release already supported West, North and Jade.
    let mut v5 = claimed.clone();
    v5["content"] = json!("tower-f01-f49-v5");
    assert_eq!(save(&load(v5).unwrap()), claimed);
    for site in [
        DOOR,
        BAT,
        farewell::PLATE,
        farewell::CAPTAIN,
        gauntlet::CAPTAIN,
    ] {
        let mut bad = claimed.clone();
        omit(&mut bad, site);
        if site == DOOR {
            bad["stats"]["yellow_keys"] = json!(4);
        }
        assert!(load(bad).is_err(), "missing {site:?}");
    }
    let mut unrooted = claimed.clone();
    omit(&mut unrooted, loc(41, 5, 4));
    unrooted["stats"]["yellow_keys"] = json!(4);
    assert!(
        load(unrooted)
            .err()
            .unwrap()
            .to_string()
            .contains("unreachable foothold cell")
    );
    let mut duplicate = claimed.clone();
    duplicate["stats"]["yellow_keys"] = json!(4);
    assert!(
        load(duplicate)
            .err()
            .unwrap()
            .to_string()
            .contains("do not balance")
    );
    let mut fake = claimed;
    fake["content"] = json!("tower-f01-f49-v5");
    append(&mut fake, loc(42, 0, 1), "empty");
    assert!(load(fake).is_err(), "the next Bat was sealed in v5");
}

#[test]
fn map_preserves_the_exact_door_fight_supplies_boundary_and_masonry() {
    let rows: Vec<_> = data::load_map(include_str!("../../../../assets/data/map.json"))
        .unwrap()
        .into_iter()
        .filter(|r| r.level == 42)
        .collect();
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
    let Some(Tile::Enemy(e)) = floor.get(BAT.at) else {
        panic!("missing live Bat")
    };
    assert_eq!(
        (
            e.id,
            e.stats.health,
            e.stats.attack,
            e.stats.defense,
            e.stats.gold
        ),
        (29, 200, 390, 90, 50)
    );
    assert!(matches!(floor.get([0, 1].into()), Some(Tile::Enemy(e)) if e.id == 29));
    for (x, y) in [
        (0, 5),
        (2, 3),
        (0, 2),
        (1, 2),
        (2, 2),
        (0, 1),
        (0, 0),
        (1, 0),
        (2, 0),
        (3, 0),
        (3, 1),
        (1, 1),
        (2, 1),
        (0, 3),
        (1, 3),
        (3, 2),
        (3, 3),
        (3, 4),
        (3, 5),
    ] {
        let i = rows
            .iter()
            .position(|r| TilePos::from_origin_centered(r.point.x, r.point.y) == [x, y].into())
            .unwrap();
        let mut missing = rows.clone();
        missing.remove(i);
        assert!(build(&missing).is_err(), "missing ({x},{y})");
        let mut wrong = rows.clone();
        wrong[i].id += 1;
        assert!(build(&wrong).is_err(), "wrong type at ({x},{y})");
    }
    for x in 0..=2 {
        let mut extra = *rows
            .iter()
            .find(|r| TilePos::from_origin_centered(r.point.x, r.point.y) == BAT.at)
            .unwrap();
        extra.point.x = (x - 5) as f32;
        extra.point.y = -1.;
        let mut wrong = rows.clone();
        wrong.push(extra);
        assert!(build(&wrong).is_err(), "occupied approach ({x},4)");
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_waive_payment_or_cross_the_western_masonry() {
    let mut r = mouth();
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.yellow_keys), (DOOR, 1));
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped));
    r.follow("D R2 D2 L");
    let before = save(&r);
    assert!(matches!(r.step_with(Down, dev), ActionResult::Bumped));
    assert_eq!(save(&r), before);
}
