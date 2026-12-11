use super::*;
use crate::game::{UpperThiefCue as Cue, tower::checkpoint::Checkpoint, upper_thief};
use serde_json::{Value, json};

fn snapshot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn resume(save: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(save)?.stage()?;
    Ok(Run { tower, hero, stats })
}

pub(super) fn at_thief() -> Run {
    let run = super::silver_shield::after_silver_shield();
    let mut prior = snapshot(&run);
    prior["content"] = "tower-f01-f12-v1".into();
    let mut run = resume(prior).unwrap();
    run.follow("D8 L D R3 U2 R7 D2");
    assert_eq!((run.hero, run.stats.yellow_keys), (loc(12, 9, 0), 8));
    run.follow("L9");
    assert_eq!(run.hero, loc(13, 1, 0));
    run.follow("R4 U");
    let before = run.stats;
    assert!(matches!(run.step(Up), ActionResult::Lava));
    assert_eq!((run.hero, run.stats), (loc(13, 5, 1), before));
    run.follow("D R5");
    assert_eq!((run.hero, run.stats.yellow_keys), (loc(14, 10, 1), 7));
    run.follow("L2 U2 L3");
    assert!(matches!(run.step(Down), ActionResult::RevealedPassage { at } if at == [5,2].into()));
    assert_eq!(run.hero, loc(14, 5, 3));
    run.follow("D2 L R D");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (loc(15, 5, 1), 862, 336, 5)
    );
    run.follow("R D R2 U7 R2 U3 L");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (loc(15, 9, 10), 790, 359, 1)
    );
    run
}

pub(super) fn open_passage(run: &mut Run) {
    assert!(matches!(
        run.step(Left),
        ActionResult::Dialogue(upper_thief::GREETING)
    ));
    for cue in Cue::ALL {
        run.confirm(cue.beat()).unwrap();
    }
    assert_eq!(upper_thief::tick(&mut run.tower, 2.), Some(loc(15, 8, 10)));
}

#[test]
fn normal_route_through_lava_floor_and_thief_bypass_survives_reload_and_return() {
    let mut run = at_thief();
    let before = run.stats;
    super::checkpoints::restore(&mut run);
    let actor = loc(15, 8, 10);
    let wall = loc(15, 7, 10);
    let closed = snapshot(&run);
    assert!(
        run.confirm(Cue::Greeting.beat()).is_none(),
        "an adjacent hero must bump first"
    );
    assert!(matches!(
        run.step(Left),
        ActionResult::Dialogue(upper_thief::GREETING)
    ));
    for cue in Cue::ALL {
        assert_eq!(run.tower.floor(15).get(wall.at), Some(&Tile::Wall));
        assert_eq!(
            run.tower.floor(15).get(actor.at),
            Some(&Tile::Story(upper_thief::GREETING))
        );
        assert!(run.confirm(StoryBeat::Tunnel).is_none());
        for stale in Cue::ALL.into_iter().filter(|other| other != &cue) {
            assert!(run.confirm(stale.beat()).is_none());
        }
        assert!(matches!(run.step(Down), ActionResult::Dialogue(beat) if beat == cue.beat()));
        assert!(Checkpoint::capture(&run.tower, run.hero, run.stats).is_err());
        let mut cold = resume(closed.clone()).unwrap();
        assert!(matches!(
            cold.step(Left),
            ActionResult::Dialogue(upper_thief::GREETING)
        ));
        let changes = run.confirm(cue.beat()).unwrap();
        if cue == Cue::Farewell {
            assert_eq!(changes, [wall, actor]);
        } else {
            assert!(changes.is_empty());
        }
    }
    for _ in 0..4 {
        assert!(Checkpoint::capture(&run.tower, run.hero, run.stats).is_err());
        assert!(matches!(run.step(Left), ActionResult::ThiefTravel));
        assert!(run.confirm(Cue::Farewell.beat()).is_none());
        assert!(run.tower.floor(15).get(wall.at).is_none());
        assert_eq!(
            run.tower.floor(15).get(actor.at),
            Some(&Tile::Story(upper_thief::GREETING))
        );
        assert!(run.tower.displayed_tile(actor).is_none());
        assert!(upper_thief::tick(&mut run.tower, 0.2).is_none());
    }
    assert_eq!(upper_thief::tick(&mut run.tower, 0.2), Some(actor));
    assert!(upper_thief::tick(&mut run.tower, 1.).is_none());
    assert_eq!((run.stats, run.hero), (before, loc(15, 9, 10)));
    assert!(run.confirm(Cue::Greeting.beat()).is_none());
    let mut expected = closed;
    let cells = expected["cells"].as_array_mut().unwrap();
    cells.extend([actor, wall].map(|site| json!({"site":site, "value":"empty"})));
    cells.sort_by_key(|v| serde_json::from_value::<Location>(v["site"].clone()).unwrap());
    assert_eq!(
        snapshot(&run),
        expected,
        "only the two authored cells differ"
    );
    run.follow("L3");
    assert_eq!(run.hero, loc(15, 6, 10));
    assert_eq!(run.tower.landing(loc(15, 5, 10)), Some(loc(16, 5, 9)));
    super::checkpoints::restore(&mut run);
    assert!(run.tower.floor(15).get([8, 10].into()).is_none());
    assert!(run.tower.floor(15).get([7, 10].into()).is_none());
    assert_eq!(
        run.tower.floor(15).get([5, 8].into()),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
    run.follow("R4 D3 L2 D7 L2 U L D");
    assert_eq!(run.hero, loc(14, 5, 1));
    run.follow("U2 R3 D2 R2 D");
    assert_eq!(run.hero, loc(13, 9, 0));
    run.follow("L9");
    assert_eq!(run.hero, loc(12, 1, 0));
    run.follow("R9");
    assert_eq!(run.hero, loc(11, 10, 1));
    assert_eq!(
        run.stats, before,
        "the return route must not duplicate combat or loot"
    );
}

#[test]
fn unreachable_rewards_never_mutate_the_board() {
    let mut run = Run::new();
    let before = run.stats;
    let start = loc(14, 0, 9);
    run.hero = start;
    assert!(matches!(
        run.step(Down),
        ActionResult::BlockedBy {
            blocker: Blocker::ConcealedRedKey
        }
    ));
    assert_eq!((run.hero, run.stats), (start, before));
    assert_eq!(
        run.tower.floor(14).get([0, 8].into()),
        Some(&Tile::Blocker(Blocker::ConcealedRedKey))
    );
    assert_eq!(
        run.tower.floor(15).get([5, 8].into()),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
    run.hero = loc(15, 9, 9);
    assert!(
        run.confirm(upper_thief::GREETING).is_none(),
        "diagonal confirmation"
    );
    run.hero = loc(14, 9, 10);
    assert!(
        run.confirm(upper_thief::GREETING).is_none(),
        "cross-floor confirmation"
    );
    run.hero = loc(15, 9, 10);
    run.tower.set(loc(15, 7, 10), Tile::SecretDoor);
    assert!(matches!(run.step(Left), ActionResult::Bumped));
    assert!(run.confirm(upper_thief::GREETING).is_none());
    assert_eq!(
        run.tower.floor(15).get([8, 10].into()),
        Some(&Tile::Story(upper_thief::GREETING)),
        "bad wall must not consume the thief"
    );
}

#[test]
fn octopus_first_keeps_its_own_gate_and_pickaxe_when_the_thief_leaves() {
    // Strong headless combat setup, not an assertion about first-visit economy.
    for collect in [false, true] {
        let mut r = at_thief();
        r.stats.attack = 3000;
        r.hero = loc(15, 5, 4);
        assert!(matches!(
            r.step(Up),
            ActionResult::Fought {
                opened_gate: Some(_),
                ..
            }
        ));
        if collect {
            r.follow("U");
            assert!(r.stats.has_pickaxe);
        }
        r.hero = loc(15, 9, 10);
        let before = r.stats;
        open_passage(&mut r);
        assert_eq!(r.stats, before);
        assert!(r.tower.floor(15).get([5, 8].into()).is_none());
        assert_eq!(
            r.tower.floor(15).get([5, 6].into()),
            (!collect).then_some(&Tile::Item(ItemKind::Pickaxe))
        );
    }
}

#[test]
fn older_revisions_and_unpaired_or_immovable_deltas_do_not_stage() {
    let run = at_thief();
    let base = snapshot(&run);
    for version in ["tower-f01-f11-v1", "tower-f01-f12-v1"] {
        let mut downgraded = base.clone();
        downgraded["content"] = version.into();
        assert!(resume(downgraded).is_err());
    }
    // Even without newer deltas a F12 slot cannot claim a hero on floor 13.
    let mut old = snapshot(&super::silver_shield::after_silver_shield());
    old["content"] = "tower-f01-f12-v1".into();
    old["hero"] = json!(loc(13, 1, 0));
    assert!(resume(old).is_err());
    let empty = |site: Location| json!({"site": site, "value":"empty"});
    for site in [
        loc(15, 7, 10),
        loc(15, 8, 10),
        loc(15, 7, 9),
        loc(15, 5, 6),
        loc(15, 5, 8),
        loc(14, 0, 8),
        loc(13, 5, 2),
        loc(13, 5, 6),
    ] {
        let mut forged = base.clone();
        let cells = forged["cells"].as_array_mut().unwrap();
        cells.push(empty(site));
        cells.sort_by_key(|v| serde_json::from_value::<Location>(v["site"].clone()).unwrap());
        assert!(resume(forged).is_err(), "accepted removed cell {site:?}");
    }
    // The exact two empties are valid; the route above proves the same state is reachable.
    let mut freed = run;
    open_passage(&mut freed);
    assert!(resume(snapshot(&freed)).is_ok());
}

#[test]
fn special_pairs_are_exact_and_regular_duplicate_walls_still_fail() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let properties = properties();
    let load = |floor, rows: &[MapResourceInfo]| {
        read_floor(
            floor,
            rows,
            &stats,
            &properties,
            PrisonBreak::bundled().unwrap().ambush,
            CaptainChapter::bundled().unwrap().trap(),
            ThiefPassage::bundled().unwrap().thief,
        )
    };
    for (f, pos, tile) in [
        (14, [0, 8], Tile::Blocker(Blocker::ConcealedRedKey)),
        (
            15,
            [5, 6],
            Tile::Enemy(EnemyTile {
                id: octopus::ID,
                stats: stats[&octopus::ID],
            }),
        ),
        (16, [10, 0], Tile::Blocker(Blocker::ConcealedHolyWater)),
        (19, [5, 8], Tile::ConcealedItem(ItemKind::Cross)),
    ] {
        let mut rows: Vec<_> = map.iter().copied().filter(|m| m.level == f).collect();
        rows.reverse();
        let at = TilePos::from(pos);
        assert_eq!(load(f, &rows).unwrap().0.get(at), Some(&tile));
        let matches =
            |m: &MapResourceInfo| TilePos::from_origin_centered(m.point.x, m.point.y) == at;
        let pair: Vec<_> = rows.iter().filter(|&m| matches(m)).copied().collect();
        assert_eq!(pair.len(), 2);
        for row in &pair {
            let mut missing = rows.clone();
            missing.retain(|m| !matches(m) || (m.kind, m.id) != (row.kind, row.id));
            assert!(load(f, &missing).is_err());
            let mut duplicate = rows.clone();
            duplicate.push(*row);
            assert!(load(f, &duplicate).is_err());
            let mut fractional = missing;
            fractional.push(MapResourceInfo {
                point: data::map_info::Point {
                    x: row.point.x + 0.1,
                    ..row.point
                },
                ..*row
            });
            assert!(load(f, &fractional).is_err());
        }
        rows.push(MapResourceInfo {
            kind: ResourceKind::Actor,
            id: 3,
            ..pair[0]
        });
        assert!(load(f, &rows).is_err());
    }
    let mut f13: Vec<_> = map.iter().copied().filter(|m| m.level == 13).collect();
    let wall = *f13
        .iter()
        .find(|m| m.kind == ResourceKind::Environment && m.id == 6)
        .unwrap();
    f13.push(wall);
    assert!(load(13, &f13).is_err());
}
