//! Every move in the F15 resupply and F20 wing route uses ordinary controls.
//! Start before the F18 blue-key choice so the test resumes the previous release.
use super::*;
use crate::game::tower::checkpoint::Checkpoint;
use serde_json::{Value, json};

fn snapshot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn resume(slot: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(slot)?.stage()?;
    Ok(Run { tower, hero, stats })
}

fn previous_ne() -> Run {
    let mut old = snapshot(&super::supplies::at_northeast_key());
    old["content"] = "tower-f01-f18-v1".into();
    resume(old).unwrap()
}

fn assert_supply(run: &Run, site: Location, hp: i32, gold: i32, yellow: u32, blue: u32) {
    let s = run.stats;
    assert_eq!(
        (run.hero, s.health, s.gold, s.yellow_keys, s.blue_keys),
        (site, hp, gold, yellow, blue)
    );
}

pub(super) fn eastern_orc_route() -> Run {
    let mut run = previous_ne();
    assert_supply(&run, loc(18, 10, 8), 473, 557, 2, 1);
    run.follow("U2 L5 L D6 R D3 U3 L U2 R U4 R U R4 D7");
    assert_supply(&run, loc(15, 10, 3), 853, 579, 2, 1);
    run.follow("U7 L4 D L2 U L2 D L D L D8 R2 U6");
    assert_supply(&run, loc(15, 2, 6), 633, 633, 2, 2);
    run.follow("D6 L2 U8 R U R U R2 D R2 U L D3 L D2 R D4 U R U2 L U6 R U L U L4");
    assert_supply(&run, loc(19, 0, 9), 633, 633, 2, 1);
    run.follow("D6 R8 D R");
    assert_supply(&run, loc(19, 9, 2), 388, 686, 1, 1);
    run
}

#[test]
fn real_lower_floor_resupply_unlocks_the_outer_gems_and_not_the_boss() {
    let mut run = eastern_orc_route();
    run.follow("R D2 L4 U L2 R D");
    assert_supply(&run, loc(20, 5, 1), 343, 701, 2, 1);
    let at_entrance = run.stats;
    assert!(matches!(
        run.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::VampireSeal
        }
    ));
    assert_eq!((run.hero, run.stats), (loc(20, 5, 1), at_entrance));
    run.follow("L D L4 U4 R U3 L D");
    assert_supply(&run, loc(20, 0, 6), 423, 726, 2, 0);
    assert_eq!((run.stats.attack, run.stats.defense), (64, 58));
    super::checkpoints::restore(&mut run);
    run.follow("R D2 L D4 R4 U R D");
    assert_supply(&run, loc(19, 5, 1), 423, 726, 2, 0);
    // The outside F19 eastern gem is a legitimate optional investment of the two yellows.
    run.follow("R D R4 U7 L U2 R U");
    assert_supply(&run, loc(19, 10, 10), 269, 764, 0, 0);
    assert_eq!((run.stats.attack, run.stats.defense), (67, 58));
    super::checkpoints::restore(&mut run);
}

#[test]
fn return_stair_can_land_between_uncleared_keys_without_requiring_spurious_pickups() {
    let mut run = eastern_orc_route();
    run.follow("R D2 L5"); // straight onto the stair without the side key detour
    assert_eq!(run.hero, loc(20, 5, 1));
    assert!(matches!(run.step(Down), ActionResult::ChangedFloor {to} if to == loc(19,5,1)));
    for x in [4, 6] {
        assert_eq!(
            run.tower.floor(19).get([x, 1].into()),
            Some(&Tile::Item(ItemKind::YellowKey))
        );
    }
    super::checkpoints::restore(&mut run);
}

#[test]
fn deferred_encounters_refuse_funded_keys_and_do_not_pay_or_consume_anything() {
    let mut run = Run::new();
    run.stats.red_keys = 1;
    run.stats.blue_keys = 1;
    let initial = run.stats;
    for (at, dir, blocker) in [
        (loc(20, 5, 1), Up, Blocker::VampireSeal),
        (loc(20, 4, 3), Right, Blocker::VampireTrigger),
        (loc(20, 5, 7), Up, Blocker::MagicDoor),
        (loc(20, 5, 5), Left, Blocker::DormantBat),
    ] {
        run.hero = at;
        assert!(matches!(run.step(dir),ActionResult::BlockedBy {blocker:b} if b==blocker));
        assert_eq!((run.hero, run.stats), (at, initial));
        assert_eq!(
            run.tower.floor(at.floor).get(at.at.step(dir)),
            Some(&Tile::Blocker(blocker))
        );
    }
    assert_eq!(
        run.tower
            .floor(20)
            .iter()
            .filter(|(_, t)| **t == Tile::Blocker(Blocker::DormantBat))
            .count(),
        8
    );
    run.hero = loc(20, 5, 9);
    assert!(matches!(
        run.step(Up),
        ActionResult::UnlinkedStair { stair: Stair::Up }
    ));
}

#[test]
fn stale_revisions_and_disconnected_or_unreleased_cells_do_not_stage() {
    let mut run = eastern_orc_route();
    run.follow("R D2 L4 U L2 R D");
    let mut good = snapshot(&run);
    good["content"] = "tower-f01-f20-v1".into(); // the original foothold had no Cross chamber
    for version in [
        "tower-f01-f11-v1",
        "tower-f01-f12-v1",
        "tower-f01-f15-v1",
        "tower-f01-f17-v1",
        "tower-f01-f18-v1",
    ] {
        let mut old = good.clone();
        old["content"] = version.into();
        assert!(resume(old).is_err());
    }
    for site in [
        loc(19, 5, 4),
        loc(19, 5, 7),
        loc(19, 5, 8),
        loc(19, 4, 5),
        loc(20, 5, 2),
        loc(20, 5, 3),
        loc(20, 6, 6),
        loc(20, 5, 8),
        loc(20, 5, 10),
        loc(20, 0, 7),
        loc(20, 10, 7), // neither wing has been unlocked
    ] {
        let mut forged = good.clone();
        let cells = forged["cells"].as_array_mut().unwrap();
        cells.push(json!({"site":site,"value":"empty"}));
        cells.sort_by_key(|v| serde_json::from_value::<Location>(v["site"].clone()).unwrap());
        assert!(
            resume(forged).is_err(),
            "accepted a disconnected or reserved change at {site:?}"
        );
    }
    for site in [loc(19, 5, 5), loc(20, 5, 5), loc(20, 5, 9), loc(20, 1, 6)] {
        let mut forged = good.clone();
        forged["hero"] = json!(site);
        assert!(
            resume(forged).is_err(),
            "accepted unreachable hero {site:?}"
        );
    }
    let mut below = snapshot(&previous_ne());
    below["hero"] = json!(loc(19, 0, 9));
    assert!(resume(below).is_err(), "sealed F18 entrance");
    assert_eq!(
        (run.hero, run.stats),
        (loc(20, 5, 1), resume(good).unwrap().stats)
    );
}

#[test]
fn dormant_bat_roster_and_arena_markers_require_the_exact_authored_rows() {
    let original = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let mut rows: Vec<_> = original.into_iter().filter(|r| r.level == 20).collect();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let props = properties();
    let read = |rows: &[MapResourceInfo]| {
        read_floor(
            20,
            rows,
            &stats,
            &props,
            PrisonBreak::bundled().unwrap().ambush,
            CaptainChapter::bundled().unwrap().trap(),
            ThiefPassage::bundled().unwrap().thief,
        )
    };
    rows.reverse();
    assert!(read(&rows).is_ok());
    for at in [[5, 2], [5, 3], [5, 8], [4, 4], [6, 5]] {
        let index = rows
            .iter()
            .position(|r| TilePos::from_origin_centered(r.point.x, r.point.y) == at.into())
            .unwrap();
        let mut missing = rows.clone();
        missing.remove(index);
        assert!(read(&missing).is_err(), "missing {at:?}");
        let mut changed = rows.clone();
        changed[index].kind = ResourceKind::Environment;
        changed[index].id = 6;
        assert!(read(&changed).is_err(), "disguised {at:?}");
    }
}
