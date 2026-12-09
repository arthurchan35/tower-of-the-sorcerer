//! A single blue key affords two real choices. Begin with the ordinary F17
//! sword route and exercise the same serialized state as the previous release.
use super::*;
use crate::game::{CombatOutcome, tower::checkpoint::Checkpoint};
use serde_json::{Value, json};

fn snapshot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn resume(slot: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(slot)?.stage()?;
    Ok(Run { tower, hero, stats })
}

fn previous_sword_slot() -> Value {
    let mut slot = snapshot(&super::silver_sword::after_silver_sword());
    slot["content"] = "tower-f01-f17-v1".into();
    slot
}

pub(super) fn at_northeast_key() -> Run {
    let mut run = resume(previous_sword_slot()).unwrap();
    run.follow("D9 R4 L4 U4 L U2 R");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.attack,
            run.stats.defense,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (loc(16, 1, 6), 1223, 61, 55, 465, 2)
    );
    run.follow("L D2 R D3 R4 D U R U2 L U6 R U");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (loc(18, 5, 9), 593, 535, 1)
    );
    run.follow("R U R4 D2");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys,
            run.stats.blue_keys
        ),
        (loc(18, 10, 8), 473, 557, 2, 1)
    );
    run
}

fn at_choice() -> Run {
    let mut run = at_northeast_key();
    run.follow("U2 L4 D L");
    assert_eq!(run.hero, loc(18, 5, 9));
    run
}

#[test]
fn central_blue_door_reaches_supplies_stone_man_and_the_yellow_route_to_the_guide() {
    let mut run = at_choice();
    let before = run.stats;
    assert!(matches!(run.step(Down), ActionResult::RevealedPassage{at} if at == [5,8].into()));
    assert_eq!((run.hero, run.stats), (loc(18, 5, 9), before));
    run.follow("D5 L5 D4 R U");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.attack,
            run.stats.gold,
            run.stats.yellow_keys,
            run.stats.blue_keys
        ),
        (loc(18, 1, 1), 433, 64, 597, 2, 0)
    );
    run.follow("L U3 R5 R3");
    let before = run.stats;
    assert!(matches!(
        run.step(Right),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!((run.hero, run.stats), (loc(18, 8, 4), before));
    assert!(matches!(run.tower.floor(18).get([9,4].into()),Some(Tile::Enemy(e)) if e.id==14));
    run.follow("L3 U2 L U L4 U2");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.defense,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (loc(18, 0, 9), 243, 55, 627, 0)
    );
    assert_eq!(
        run.tower.floor(18).get([3, 10].into()),
        Some(&Tile::Door(DoorColor::Blue))
    );
    assert!(
        run.confirm(StoryBeat::StoneManHint).is_none(),
        "must be adjacent"
    );
    run.follow("R");
    let before = run.stats;
    assert!(matches!(
        run.step(Right),
        ActionResult::Dialogue(StoryBeat::StoneManHint)
    ));
    assert_eq!(
        run.confirm(StoryBeat::StoneManHint).unwrap(),
        [loc(18, 2, 9)]
    );
    assert_eq!((run.hero, run.stats), (loc(18, 1, 9), before));
    run.follow("L");
    assert!(matches!(run.step(Up), ActionResult::ChangedFloor { to } if to == loc(19,0,9)));
    assert!(matches!(run.step(Up), ActionResult::ChangedFloor { to } if to == loc(18,0,9)));
    super::checkpoints::restore(&mut run);
    run.follow("R2"); // the guide does not replay after resuming
    assert_eq!(run.hero, loc(18, 2, 9));
    assert!(run.confirm(StoryBeat::StoneManHint).is_none());
    run.follow("L2 D2 R4 D R U4");
    assert_eq!((run.hero, run.stats), (loc(17, 5, 9), before));
}

#[test]
fn northwest_blue_door_reaches_the_guide_without_the_center_door_or_yellow_gates() {
    let mut run = at_choice();
    run.follow("L U L2");
    assert_eq!(run.hero, loc(18, 2, 10));
    assert!(matches!(
        run.step(Down),
        ActionResult::Dialogue(StoryBeat::StoneManHint)
    ));
    run.confirm(StoryBeat::StoneManHint).unwrap();
    super::checkpoints::restore(&mut run);
    run.follow("D L2");
    assert!(matches!(run.step(Up), ActionResult::ChangedFloor { to } if to == loc(19,0,9)));
    assert!(matches!(run.step(Up), ActionResult::ChangedFloor { to } if to == loc(18,0,9)));
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.attack,
            run.stats.yellow_keys,
            run.stats.blue_keys
        ),
        (loc(18, 0, 9), 473, 61, 2, 0)
    );
    for (xy, color) in [([5, 5], DoorColor::Blue), ([0, 8], DoorColor::Yellow)] {
        assert_eq!(run.tower.floor(18).get(xy.into()), Some(&Tile::Door(color)));
    }
}

#[test]
fn prior_revisions_cannot_smuggle_dismissal_and_other_tiles_do_not_become_dismissible() {
    let base = previous_sword_slot();
    let with_empty = |content: &str, site: Location| {
        let mut slot = base.clone();
        slot["content"] = content.into();
        slot["cells"]
            .as_array_mut()
            .unwrap()
            .push(json!({"site":site,"value":"empty"}));
        slot
    };
    for version in [
        "tower-f01-f11-v1",
        "tower-f01-f12-v1",
        "tower-f01-f15-v1",
        "tower-f01-f17-v1",
    ] {
        assert!(resume(with_empty(version, STONE_MAN_GUIDE)).is_err());
    }
    assert!(
        resume(with_empty(checkpoint::CONTENT, STONE_MAN_GUIDE)).is_err(),
        "both entrances still shut"
    );
    assert!(
        resume(with_empty(checkpoint::CONTENT, loc(18, 3, 9))).is_err(),
        "plain wall is not the guide"
    );
    let mut claimed = base;
    claimed["hero"] = json!(loc(18, 5, 9));
    assert!(
        resume(claimed).is_err(),
        "F17 content cannot claim an F18 hero"
    );
}
