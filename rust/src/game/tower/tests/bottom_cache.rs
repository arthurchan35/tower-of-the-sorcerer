//! Start with the ordinary pre-northern-Knight run and take the western corridor.
//! Neither the northern fight nor its red key funds this optional cache.
use super::super::foothold::{BOTTOM_BAT, NORTH_KNIGHT, NORTH_RED, WEST_BAT, WEST_DOOR};
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, farewell, gauntlet};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn mouth() -> Run {
    static V9: OnceLock<Value> = OnceLock::new();
    load(
        V9.get_or_init(|| {
            let mut r = super::north_black_knight::approach();
            r.follow("L5 D2 R2 D2 L2");
            assert_eq!(r.hero, loc(42, 0, 2));
            assert!(
                matches!(r.tower.floor(42).get(NORTH_KNIGHT.at), Some(Tile::Enemy(e)) if e.id == 30)
            );
            assert_eq!(
                r.tower.floor(42).get(NORTH_RED.at),
                Some(&Tile::Item(ItemKind::RedKey))
            );
            let mut v = save(&r);
            v["content"] = json!("tower-f01-f49-v9");
            v
        })
        .clone(),
    )
    .unwrap()
}

fn omit(v: &mut Value, site: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn one_bat_and_three_ground_items_restore_and_retrace_independently() {
    let mut r = mouth();
    let base = r.stats;
    let mut expected = save(&r);
    assert_eq!(expected["content"], checkpoint::CONTENT);
    assert!(matches!(r.step(Down), ActionResult::Fought {
        at, outcome: CombatOutcome::PlayerWins { hp_lost: 139, gold_gained: 50 },
        opened_gate: None, dialogue: None
    } if at == BOTTOM_BAT.at));
    append(&mut expected, BOTTOM_BAT, "empty");
    expected["hero"] = json!(BOTTOM_BAT);
    expected["stats"]["health"] = json!(base.health - 139);
    expected["stats"]["gold"] = json!(base.gold + 50);
    assert_eq!(save(&r), expected);
    restore(&mut r); // kill only: no automatic prize
    for (dir, x, item, counter, value) in [
        (
            Down,
            0,
            ItemKind::YellowKey,
            "yellow_keys",
            base.yellow_keys as i32 + 1,
        ),
        (
            Right,
            1,
            ItemKind::YellowKey,
            "yellow_keys",
            base.yellow_keys as i32 + 2,
        ),
        (Right, 2, ItemKind::BLUE_GEM, "defense", base.defense + 3),
    ] {
        let site = loc(42, x, 0);
        assert!(
            matches!(r.step(dir), ActionResult::PickedUp { at, item: got } if at == site.at && got == item)
        );
        append(&mut expected, site, "empty");
        expected["hero"] = json!(site);
        expected["stats"][counter] = json!(value);
        assert_eq!(save(&r), expected);
        restore(&mut r);
    }
    r.follow("L2 U2");
    expected["hero"] = json!(loc(42, 0, 2));
    assert_eq!(save(&r), expected);
    r.follow("D2 R2 L2 U2");
    assert_eq!(save(&r), expected);
    let mut v10 = expected.clone();
    v10["content"] = json!("tower-f01-f49-v10");
    assert_eq!(save(&load(v10).unwrap()), expected, "keep all v10 pickups");
}

#[test]
fn synthetic_native_stat_threshold_refuses_at_136_wins_and_retreats_at_137() {
    let mut r = mouth();
    r.stats.defense = 254;
    r.stats.health = 136;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
            ..
        }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 137;
    let start = r.stats;
    r.step(Down);
    assert_eq!(
        (r.hero, r.stats),
        (
            BOTTOM_BAT,
            PlayerStats {
                health: 1,
                gold: start.gold + 50,
                ..start
            }
        )
    );
    r.follow("U R2 U2 L2 U2");
    assert_eq!((r.hero, r.stats.health), (loc(42, 0, 6), 1));
    restore(&mut r);
}

#[test]
fn earlier_revisions_cannot_place_a_hero_or_delta_in_the_bottom_four_cells() {
    let base = save(&mouth());
    for rev in 1..=9 {
        for at in [[0, 1], [0, 0], [1, 0], [2, 0]] {
            let site = loc(42, at[0], at[1]);
            let mut old = base.clone();
            old["content"] = json!(format!("tower-f01-f49-v{rev}"));
            let mut bad_pose = old.clone();
            bad_pose["hero"] = json!(site);
            append(&mut old, site, "empty");
            for bad in [bad_pose, old] {
                assert!(
                    load(bad)
                        .err()
                        .unwrap()
                        .to_string()
                        .contains("F42 bottom cache was sealed")
                );
            }
        }
    }
}

#[test]
fn bottom_requires_both_fights_real_gate_and_every_intervening_pickup() {
    let mut r = mouth();
    let before = save(&r);
    let mut living_bat_pose = before.clone();
    living_bat_pose["hero"] = json!(BOTTOM_BAT);
    assert!(load(living_bat_pose).is_err());
    for x in 0..=2 {
        let site = loc(42, x, 0);
        let mut fake = before.clone();
        fake["hero"] = json!(site);
        assert!(load(fake).is_err());
        let mut fake = before.clone();
        append(&mut fake, site, "empty");
        if x < 2 {
            fake["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        }
        assert!(load(fake).is_err(), "prize behind living second Bat");
    }
    r.follow("D2 R2 L2 U2");
    let after = save(&r);
    for site in [
        WEST_DOOR,
        WEST_BAT,
        loc(42, 2, 2),
        loc(42, 1, 2),
        loc(42, 0, 2),
        BOTTOM_BAT,
        farewell::PLATE,
        farewell::CAPTAIN,
        gauntlet::CAPTAIN,
    ] {
        let mut fake = after.clone();
        omit(&mut fake, site);
        if site == WEST_DOOR {
            fake["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        }
        if site.at.row == 2 && site.at.col > 0 {
            fake["stats"]["yellow_keys"] = json!(r.stats.yellow_keys - 1);
        }
        assert!(load(fake).is_err(), "missing predecessor {site:?}");
    }
    for x in 0..=1 {
        let mut gap = after.clone();
        omit(&mut gap, loc(42, x, 0));
        gap["stats"]["yellow_keys"] = json!(r.stats.yellow_keys - 1);
        assert!(
            load(gap)
                .err()
                .unwrap()
                .to_string()
                .contains("unreachable foothold cell"),
            "a later pickup cannot cross the unclaimed key at x={x}"
        );
    }
    let mut duplicate = after.clone();
    duplicate["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(
        load(duplicate)
            .err()
            .unwrap()
            .to_string()
            .contains("do not balance")
    );
    let mut unrooted = after.clone();
    omit(&mut unrooted, loc(41, 5, 4));
    unrooted["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(
        load(unrooted)
            .err()
            .unwrap()
            .to_string()
            .contains("unreachable foothold cell")
    );
    let mut wrong = after;
    omit(&mut wrong, BOTTOM_BAT);
    append(&mut wrong, BOTTOM_BAT, "up_stair");
    assert!(load(wrong).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_does_not_create_a_side_or_east_entrance() {
    let mut r = mouth();
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    r.step(Right);
    let before = save(&r);
    assert!(matches!(r.step_with(Down, dev), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    r.follow("L D");
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped));
    r.follow("D R2");
    let before = save(&r);
    for dir in [Up, Right, Down] {
        assert!(matches!(r.step_with(dir, dev), ActionResult::Bumped));
    }
    assert_eq!(save(&r), before);
}
