//! Deterministic board/history tests. The Dragon and charm are earned by
//! actual contacts; the focused F13 fixtures start at its ordinary stair.
use std::{collections::HashSet, sync::OnceLock};

use super::{
    guard_cache::floor34_slot,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{Weapon, freeze, stats::MAX_SAVED_STAT};
use serde_json::{Value, json};

fn entry() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = load(floor34_slot()).unwrap();
            r.stats.attack = 400;
            r.stats.defense = 600;
            r.follow("D U4");
            assert_eq!((r.hero, r.stats.has_freeze_charm), (loc(35, 5, 5), true));
            r.hero = loc(13, 9, 0);
            let mut old = save(&r);
            old["content"] = json!("tower-f01-f49-v17");
            old
        })
        .clone(),
    )
    .unwrap()
}

fn thaw(r: &mut Run) -> Vec<Location> {
    freeze::use_charm(&mut r.tower, &r.stats, r.hero)
}

fn approach() -> Run {
    let mut r = entry();
    r.follow("L4 U");
    let old = r.stats;
    let batches: &[&[[i32; 2]]] = &[
        &[[5, 2]],
        &[[4, 2], [5, 3], [6, 2]],
        &[[4, 3], [5, 4], [6, 3]],
        &[[5, 5]],
    ];
    for (i, batch) in batches.iter().enumerate() {
        let from = r.hero;
        assert!(matches!(r.step(Up), ActionResult::Lava));
        let actual: HashSet<_> = thaw(&mut r).into_iter().map(|s| s.at).collect();
        assert_eq!(actual, batch.iter().copied().map(TilePos::from).collect());
        assert_eq!(
            (r.hero, r.stats),
            (from, old),
            "use never steps or takes equipment"
        );
        assert!(thaw(&mut r).is_empty());
        r.step(Up);
        assert_eq!(r.hero, loc(13, 5, i as i32 + 2));
        r = load(save(&r)).unwrap();
    }
    assert_eq!(
        r.tower.floor(13).get(freeze::SWORD.at),
        Some(&Tile::Item(freeze::ITEM))
    );
    r
}

#[test]
fn four_reusable_casts_then_separate_equipment_and_both_exits_survive_restart() {
    let mut r = approach();
    let expected = PlayerStats {
        attack: r.stats.attack + 100,
        weapon: Some(Weapon::SacredSword),
        ..r.stats
    };
    assert!(matches!(
        r.step(Up),
        ActionResult::PickedUp {
            item: freeze::ITEM,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats), (freeze::SWORD, expected));
    let snapshot = save(&r);
    let mut r = load(snapshot.clone()).unwrap();
    r.follow("D U");
    assert_eq!(save(&r), snapshot);
    r.follow("D6 L5");
    assert_eq!((r.hero, r.stats), (loc(12, 1, 0), expected));
    assert!(thaw(&mut r).is_empty());
    r.follow("L R9");
    assert_eq!(r.hero, loc(14, 10, 1));
    assert_eq!(load(save(&r)).unwrap().stats, expected);
}

#[test]
fn branching_thaws_from_ordinary_steps_can_reach_all_eighty_lava_cells() {
    fn explore(r: &mut Run, visited: &mut HashSet<TilePos>) {
        let from = r.hero;
        visited.insert(from.at);
        thaw(r);
        for (d, back) in [(Left, Right), (Up, Down), (Right, Left), (Down, Up)] {
            let next = from.at.step(d);
            if next.in_bounds() && !visited.contains(&next) && r.tower.floor(13).get(next).is_none()
            {
                r.step(d);
                assert_eq!(r.hero.at, next);
                explore(r, visited);
                r.step(back);
                assert_eq!(r.hero, from);
            }
        }
    }
    let mut r = entry();
    r.follow("L4 U");
    let start = (r.stats, r.hero);
    assert_eq!(
        r.tower
            .floor(13)
            .iter()
            .filter(|(_, t)| **t == Tile::Lava)
            .count(),
        80
    );
    explore(&mut r, &mut HashSet::new());
    assert_eq!((r.stats, r.hero), start);
    assert!(r.tower.floor(13).iter().all(|(_, t)| *t != Tile::Lava));
    // All lateral, perimeter and corner batches are admissible without claiming the sword.
    let r = load(save(&r)).unwrap();
    assert_eq!(
        r.tower.floor(13).get(freeze::SWORD.at),
        Some(&Tile::Item(freeze::ITEM))
    );
}

#[test]
fn cold_projection_rejects_unwitnessed_batches_wrong_eras_invalid_poses_and_sword_credit() {
    let mut r = entry();
    r.follow("L4 U");
    let base = save(&r);
    let raw = |cells: &[[i32; 2]]| {
        let mut bad = base.clone();
        for &[x, y] in cells {
            append(&mut bad, loc(13, x, y), "empty");
        }
        bad
    };
    for impossible in [
        &[[5, 2], [5, 3]][..],
        &[[4, 2]],
        &[[0, 10]],
        &[[5, 6]],
        &[[5, 2], [4, 2], [6, 2], [5, 3], [5, 6]],
        &[[4, 1]],
        &[[0, 0]],
    ] {
        assert!(load(raw(impossible)).is_err(), "accepted {impossible:?}");
    }
    let first = raw(&[[5, 2]]);
    assert!(load(first.clone()).is_ok());
    let mut unpaid = first.clone();
    unpaid["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(loc(13, 5, 1)));
    unpaid["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(unpaid).is_err());
    let mut bad = first.clone();
    bad["hero"] = json!(freeze::SWORD);
    assert!(load(bad).is_err());
    let mut bad = first.clone();
    append(&mut bad, loc(26, 4, 3), "empty");
    assert!(load(bad).is_err());
    let mut bad = first.clone();
    bad["dragon"] = json!({"claimed":0});
    bad["stats"]["has_freeze_charm"] = json!(false);
    assert!(load(bad).is_err());
    for old in [
        "tower-f01-f49-v17",
        "tower-f01-f49-v16",
        "tower-f01-f49-v15",
    ] {
        let mut bad = first.clone();
        bad["content"] = json!(old);
        assert!(load(bad).is_err());
    }
    let mut unearned = base;
    unearned["stats"]["weapon"] = json!("sacred_sword");
    assert!(load(unearned).is_err());

    let mut r = approach();
    r.step(Up);
    let earned = save(&r);
    let mut retroactive = earned.clone();
    retroactive["stats"]["attack"] = json!(250 + 100);
    assert_eq!(
        load(retroactive).err().unwrap().to_string(),
        "undamageable Dragon victory"
    );
    let mut old = earned.clone();
    old["content"] = json!("tower-f01-f49-v17");
    assert!(load(old).is_err());
    let mut missing = earned;
    missing["stats"]["weapon"] = Value::Null;
    assert!(load(missing).is_err());
}

#[test]
fn dev_phasing_and_false_artifact_possession_cannot_create_a_thaw_or_claim() {
    let mut r = entry();
    let gear = r.stats;
    let phase = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    r.tower.set(loc(13, 5, 1), Tile::Door(DoorColor::Yellow));
    r.stats.yellow_keys = 0;
    r.follow("L4");
    assert!(matches!(
        r.step_with(Up, phase),
        ActionResult::LockedDoor { .. }
    ));
    assert!(thaw(&mut r).is_empty());
    r.step(Left);
    let side = r.hero;
    assert!(matches!(r.step_with(Up, phase), ActionResult::Bumped));
    assert_eq!(r.hero, side);
    for at in [
        loc(13, 4, 1),
        loc(13, -1, 2),
        loc(13, 11, 2),
        loc(13, 5, 5),
        loc(26, 4, 2),
    ] {
        r.hero = at;
        assert!(thaw(&mut r).is_empty());
    }
    r.hero = loc(13, 5, 5);
    assert!(matches!(r.step_with(Up, phase), ActionResult::Bumped));
    // Even a fabricated live empty island is not an ordinary approach.
    r.tower.clear(r.hero);
    assert!(thaw(&mut r).is_empty());
    assert!(matches!(r.step_with(Up, phase), ActionResult::Bumped));
    let mut fake = Run::new();
    fake.stats = gear;
    fake.hero = loc(13, 5, 1);
    fake.tower.clear(fake.hero);
    assert!(
        thaw(&mut fake).is_empty(),
        "unearned charm with a live Dragon"
    );
    let mut valid = entry();
    valid.follow("L4 U");
    valid.stats.has_freeze_charm = false;
    assert!(thaw(&mut valid).is_empty());
}

#[test]
fn sacred_sword_never_commits_a_partial_bonus_above_the_save_cap() {
    let mut r = approach();
    r.stats.attack = MAX_SAVED_STAT - 99;
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::SacredSwordLimit));
    assert_eq!(save(&r), before);
    r.stats.attack -= 1;
    assert!(matches!(
        r.step(Up),
        ActionResult::PickedUp {
            item: freeze::ITEM,
            ..
        }
    ));
    assert_eq!(load(save(&r)).unwrap().stats.attack, MAX_SAVED_STAT);
}
