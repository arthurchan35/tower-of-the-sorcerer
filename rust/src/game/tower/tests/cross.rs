//! Reproduce the relic route using the same ordinary foothold as the preceding revision.
use super::*;
use crate::game::{CombatOutcome, tower::checkpoint::Checkpoint};
use serde_json::{Value, json};

fn snapshot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn resume(value: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(value)?.stage()?;
    Ok(Run { tower, hero, stats })
}

fn previous_foothold() -> Run {
    let mut run = super::foothold::eastern_orc_route();
    run.follow("R D2 L4 U L2 R D L D L4 U4 R U3 L D");
    assert_eq!(
        (run.hero, run.stats.health, run.stats.attack),
        (loc(20, 0, 6), 423, 64)
    );
    let mut old = snapshot(&run);
    old["content"] = "tower-f01-f20-v1".into();
    assert!(old["stats"].get("has_cross").is_none());
    resume(old).unwrap()
}

pub(super) fn at_blue_door() -> Run {
    let mut run = previous_foothold();
    run.follow("R D2 L D4 R4 U R D R D R4 U2 L U L9 U7 R U R3 D R U L D6 R D3 U3 L U2 R U4 R U R4 D3 L2 D7 L2 U L D");
    assert_eq!(run.hero, loc(14, 5, 1));
    run.follow("U2 R5 U3 L2 D U R U3 R U L2 R D4 R D3 L8 U3 L2 D6");
    assert_eq!(
        (run.hero, run.stats.blue_keys, run.stats.health),
        (loc(14, 0, 0), 1, 157)
    );
    run.follow("U6 R2 D3 R6 D2 R2 D L9 R8 U2 R U2 L2 U R U L D L2 L D U U3 L U2 R2");
    assert_eq!(
        (run.stats.health, run.stats.attack, run.stats.defense),
        (621, 67, 61)
    );
    run.follow("L2 D2 R D3 R5 D3 L D2 R U9 L D2 L2 U2 L3");
    assert_eq!(
        (run.stats.health, run.stats.attack, run.stats.gold),
        (686, 70, 930)
    );
    run.follow("R3 D2 R2 U2 R D10 L9 R9 L2 U2 L3 D3 R D R2 U7 R2 U3 L5 D3 L D2 R D4 U R U2 L U6 R U L U L4 D6 R5");
    assert_eq!((run.hero, run.stats.blue_keys), (loc(19, 5, 3), 1));
    run
}

pub(super) fn reveal(run: &mut Run) {
    assert!(matches!(
        run.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!((run.hero, run.stats.blue_keys), (loc(19, 5, 4), 0));
    run.step(Up);
    assert!(matches!(
        run.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 351,
                gold_gained: 28
            },
            ..
        }
    ));
    run.follow("U2");
    assert!(matches!(run.step(Right),ActionResult::RevealedPassage{at} if at==[5,7].into()));
    assert_eq!(run.hero, loc(19, 4, 7));
    run.step(Right);
    assert!(matches!(run.step(Up),ActionResult::RevealedPassage{at} if at==[5,8].into()));
    assert_eq!(run.hero, loc(19, 5, 7));
    assert_eq!(
        run.tower.floor(19).get([5, 8].into()),
        Some(&Tile::Item(ItemKind::Cross))
    );
    assert!(!run.stats.has_cross);
}

#[test]
fn normal_supply_route_reveals_and_collects_cross_then_wins_after_restart() {
    let mut run = at_blue_door();
    reveal(&mut run);
    let before = run.stats;
    super::checkpoints::restore(&mut run); // Revealing is its own turn, not ownership.
    assert!(matches!(
        run.step(Up),
        ActionResult::PickedUp {
            item: ItemKind::Cross,
            ..
        }
    ));
    assert_eq!(
        (run.hero, run.stats),
        (
            loc(19, 5, 8),
            PlayerStats {
                has_cross: true,
                ..before
            }
        )
    );
    run.follow("D U");
    assert_eq!(
        run.stats,
        PlayerStats {
            has_cross: true,
            ..before
        }
    );
    super::checkpoints::restore(&mut run);
    assert_eq!(
        (run.stats.health, run.stats.attack, run.stats.gold),
        (335, 70, 958)
    );
    run.follow("D L D2 R D2");
    assert!(matches!(
        run.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 118,
                gold_gained: 30
            },
            ..
        }
    ));
    assert_eq!(
        (run.hero, run.stats.health, run.stats.gold),
        (loc(19, 5, 2), 217, 988)
    );
}

#[test]
fn cross_save_validates_revision_ownership_reveal_and_access() {
    let mut run = at_blue_door();
    let pre = snapshot(&run);
    reveal(&mut run);
    let revealed = snapshot(&run);
    run.step(Up);
    let picked = snapshot(&run);
    let too_old = |mut v: Value| {
        v["content"] = "tower-f01-f20-v1".into();
        assert!(resume(v).is_err());
    };
    let mut old_entrance = pre.clone();
    old_entrance["content"] = "tower-f01-f20-v1".into();
    assert!(resume(old_entrance).is_ok());
    for (name, state) in [("revealed", &revealed), ("picked", &picked)] {
        too_old(state.clone());
        for at in [[5, 4], [4, 5], [5, 7]] {
            let mut invalid = state.clone();
            invalid["cells"]
                .as_array_mut()
                .unwrap()
                .retain(|d| d["site"] != json!(loc(19, at[0], at[1])));
            assert!(resume(invalid).is_err(), "{name} behind unopened {at:?}");
        }
    }
    for mut wrong in [pre, revealed.clone(), picked.clone()] {
        wrong["stats"]["has_cross"] =
            (!wrong["stats"]["has_cross"].as_bool().unwrap_or(false)).into();
        assert!(resume(wrong).is_err());
    }
    let mut impossible = picked.clone();
    impossible["stats"]["attack"] = 68.into();
    assert!(resume(impossible).is_err());
    let mut standing_on_item = revealed;
    standing_on_item["hero"] = json!(loc(19, 5, 8));
    assert!(resume(standing_on_item).is_err());
    let mut misplaced = picked.clone();
    let cell = misplaced["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|d| d["site"] == json!(loc(19, 4, 5)))
        .unwrap();
    cell["value"] = "cross".into();
    assert!(resume(misplaced).is_err());
    assert!(resume(picked).unwrap().stats.has_cross);
}

#[test]
fn phasing_past_the_concealed_cross_does_not_claim_or_reveal_it() {
    let mut run = Run::new();
    run.hero = loc(19, 5, 7);
    let before = run.stats;
    let rules = TurnRules {
        no_clip: true,
        ..TurnRules::STANDARD
    };
    assert!(matches!(
        run.step_with(Up, rules),
        ActionResult::Moved { .. }
    ));
    assert_eq!((run.hero, run.stats), (loc(19, 5, 8), before));
    assert_eq!(
        run.tower.floor(19).get(run.hero.at),
        Some(&Tile::ConcealedItem(ItemKind::Cross))
    );
    run.step_with(Down, rules);
    run.step(Up); // ordinary bump reveals the relic
    assert!(matches!(
        run.step_with(Up, rules),
        ActionResult::PickedUp {
            item: ItemKind::Cross,
            ..
        }
    ));
}

#[test]
fn cross_entrance_passage_and_guards_must_use_the_authored_cells() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|m| m.level == 19).collect();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let props = properties();
    let read = |rows: &[MapResourceInfo]| {
        read_floor(
            19,
            rows,
            &stats,
            &props,
            PrisonBreak::bundled().unwrap().ambush,
            CaptainChapter::bundled().unwrap().trap(),
            ThiefPassage::bundled().unwrap().thief,
        )
    };
    for at in [[5, 4], [5, 7], [4, 5], [6, 5]] {
        let i = rows
            .iter()
            .position(|m| TilePos::from_origin_centered(m.point.x, m.point.y) == at.into())
            .unwrap();
        let mut missing = rows.clone();
        missing.remove(i);
        assert!(read(&missing).is_err());
        let mut substituted = rows.clone();
        substituted[i].kind = ResourceKind::Environment;
        substituted[i].id = 6;
        assert!(read(&substituted).is_err());
        if at[0] == 5 {
            let mut fractional = rows.clone();
            fractional[i].point.x += 0.1;
            assert!(read(&fractional).is_err());
        }
    }
}
