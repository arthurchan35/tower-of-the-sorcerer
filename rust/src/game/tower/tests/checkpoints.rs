//! Resume real game logic after replacing *the entire run* at each checkpoint.
use super::*;
use crate::game::{captain::CaptainBeat::*, tower::checkpoint::Checkpoint};

fn bytes(run: &Run) -> Vec<u8> {
    let save = Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap();
    serde_json::to_vec(&save).unwrap()
}

pub(super) fn restore(run: &mut Run) {
    let before = bytes(run);
    let save: Checkpoint = serde_json::from_slice(&before).unwrap();
    let (tower, hero, stats) = save.stage().unwrap();
    assert_eq!((hero, stats), (run.hero, run.stats));
    *run = Run { tower, hero, stats };
    assert_eq!(bytes(run), before, "non-deterministic or lossy save");
}

#[test]
fn partial_prison_and_red_key_rosters_resume_without_replaying_or_relocking() {
    let mut run = Run::new();
    run.hero = loc(3, 4, 2);
    run.confirm(StoryBeat::Ambush).unwrap();
    restore(&mut run);
    run.confirm(StoryBeat::Tunnel).unwrap();
    restore(&mut run);
    run.follow("U L2 D");
    run.confirm(StoryBeat::Farewell).unwrap();
    restore(&mut run);
    assert!(run.confirm(StoryBeat::Farewell).is_none());

    // A fresh hero is strong enough for this focused arena fixture.
    let mut run = Run::new();
    run.hero = loc(8, 9, 6);
    run.step(Left);
    restore(&mut run);
    assert!(matches!(
        run.tower.floor(8).get([9, 7].into()),
        Some(Tile::Blocker(Blocker::MagicDoor))
    ));
    run.follow("R R");
    assert!(run.tower.floor(8).get([9, 7].into()).is_none());
    restore(&mut run);
    assert!(run.tower.floor(8).get([9, 7].into()).is_none());
}

#[test]
fn unassisted_chapter_resumes_each_stable_phase_and_partly_collected_spoils() {
    let mut run = super::red_key::after_red_key_supplies();
    restore(&mut run); // sword, shield, keys, prior-floor puzzle progress
    run.follow("R D7 L3 U4 L U3 D3 R D6 L6 U4 R L D2 R2 D3 R3 U5 U");
    run.confirm(StoryBeat::Captain(Muster)).unwrap();
    run.follow("L U R");
    restore(&mut run); // partially defeated relocated guard roster
    run.follow("R D D L L");
    assert!(run.tower.floor(10).get([5, 8].into()).is_none());
    restore(&mut run); // Challenge: captain still requires dialogue
    run.follow("R U4");
    assert!(matches!(
        run.step(Up),
        ActionResult::Dialogue(StoryBeat::Captain(Challenge))
    ));
    run.confirm(StoryBeat::Captain(Challenge)).unwrap();
    restore(&mut run); // Duel: next contact must fight, not replay the challenge
    assert!(matches!(
        run.step(Up),
        ActionResult::Fought {
            dialogue: Some(StoryBeat::Captain(Victory)),
            ..
        }
    ));
    assert!(Checkpoint::capture(&run.tower, run.hero, run.stats).is_err());
    run.confirm(StoryBeat::Captain(Victory)).unwrap();
    restore(&mut run); // Outro: new stair present, exit still blocked
    assert!(run.tower.landing(loc(10, 5, 0)).is_none());
    run.follow("D7 D");
    super::captain::finish_thief_scene(&mut run);
    run.follow("D2");
    assert_eq!(run.hero, loc(11, 5, 1));
    restore(&mut run);
    run.follow("D U6 L3");
    assert_eq!(
        (run.hero, run.stats.health, run.stats.gold),
        (loc(10, 2, 7), 831, 226)
    );
    let on_disk = bytes(&run);
    run.step(Left);
    assert_eq!(run.stats.health, 1331);
    let (tower, hero, stats) = serde_json::from_slice::<Checkpoint>(&on_disk)
        .unwrap()
        .stage()
        .unwrap();
    run = Run { tower, hero, stats };
    assert_eq!((run.hero, run.stats.health), (loc(10, 2, 7), 831));
    run.follow("L R L");
    assert_eq!(run.stats.health, 1331);
    run.follow("R4 D7");
    assert_eq!(run.hero, loc(11, 5, 1));
    run.step(Down);
    assert_eq!(run.hero, loc(10, 5, 1));
    assert!(
        run.confirm(crate::game::captain::ThiefCue::Reunion.beat())
            .is_none()
    );
}

#[test]
fn incompatible_coordinates_chapter_tiles_and_unsafe_stats_do_not_stage() {
    use serde_json::{Value, json};
    let fresh: Value = serde_json::from_slice(&bytes(&Run::new())).unwrap();
    let d = |f, x, y, value: Value| json!({"site":{"floor":f,"at":[x,y]},"value":value});
    for (field, value) in [
        ("schema", json!(999)),
        ("content", json!("future-tower")),
        ("captain", json!("guards")),
        ("captain", json!("victory")),
        ("captain", json!("complete")),
        ("hero", json!({"floor":-4,"at":[5,1]})),
        ("hero", json!({"floor":1,"at":[11,1]})),
        ("hero", json!({"floor":1,"at":[5,2]})),
        ("hero", json!({"floor":11,"at":[5,1]})),
        ("cells", json!([d(8, 9, 7, json!("empty"))])), // sealed door without guard credits
        ("cells", json!([d(10, 5, 7, json!("empty"))])), // cannot remove dormant captain
        ("cells", json!([d(2, 1, 4, json!("empty"))])), // prison wall without escaped thief
        ("cells", json!([d(3, 4, 2, json!("empty"))])), // missing captive thief after ambush
        ("cells", json!([d(1, 4, 1, json!({"enemy":999}))])),
        ("cells", json!([d(1, 5, 2, json!({"enemy":1}))])), // even known enemies cannot move into arbitrary cells
        (
            "cells",
            json!([d(1, 4, 1, json!("empty")), d(1, 4, 1, json!("empty"))]),
        ),
        (
            "cells",
            json!([d(1, 5, 2, json!("empty")), d(1, 4, 1, json!("empty"))]),
        ),
        ("cells", json!([d(1, 50, 1, json!("empty"))])),
    ] {
        let mut bad = fresh.clone();
        bad[field] = value;
        assert!(
            serde_json::from_value::<Checkpoint>(bad.clone())
                .ok()
                .and_then(|s| s.stage().ok())
                .is_none(),
            "incorrectly staged: {bad}"
        );
    }
    for (field, value) in [
        ("health", 0),
        ("attack", i32::MAX),
        ("gold", -1),
        ("yellow_keys", -1),
    ] {
        let mut bad = fresh.clone();
        bad["stats"][field] = json!(value);
        assert!(
            serde_json::from_value::<Checkpoint>(bad)
                .ok()
                .and_then(|s| s.stage().ok())
                .is_none()
        );
    }
}
