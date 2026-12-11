//! Replay the real prior victory and a reserve-key detour. The scene never
//! asks the player to defeat or pay for a Knight Captain.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    ExecutionCue::{self, *},
    farewell,
    story::StoryBeat::{Execution, WizardHint},
};
use serde_json::{Value, json};
use std::{sync::OnceLock, time::Duration};

pub(super) fn previous(extra_key: bool) -> Run {
    static POOR: OnceLock<Value> = OnceLock::new();
    static PREPARED: OnceLock<Value> = OnceLock::new();
    let slot = (if extra_key { &PREPARED } else { &POOR }).get_or_init(|| {
        let mut r = super::final_gauntlet::at_upstairs();
        if extra_key {
            // F40 to F38: unopened key behind the eastern Knight, then back.
            r.follow("D9 R5 U4 R U2 L U2 R U2 D R D8 L2 U");
            assert_eq!(
                (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
                (loc(38, 8, 2), 1660, 2264, 5)
            );
            r.follow("D R2 U9 D L D2 R D2 L D3 R D L4 U10");
        } else {
            r.step(Up);
        }
        r.follow("D8");
        assert_eq!(r.hero, loc(41, 5, 1));
        let mut s = save(&r);
        s["content"] = json!("tower-f01-f41-v1");
        s
    });
    load(slot.clone()).unwrap()
}

fn advance_hold(r: &mut Run, after: ExecutionCue) {
    let (duration, next) = match after {
        Flight => (Duration::from_millis(200), Question),
        LastPlea => (Duration::from_secs(1), Goodbye),
        _ => return,
    };
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    assert!(r.confirm(Execution(next)).is_none());
    assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert!(farewell::tick(&mut r.tower, duration / 2).is_none());
    if after == Flight {
        assert!(matches!(
            farewell::visual(&r.tower, 42),
            Some(farewell::Visual::Flight { fraction: 0.5, .. })
        ));
        assert!(farewell::tick(&mut r.tower, Duration::MAX).is_none());
        assert!(matches!(
            farewell::visual(&r.tower, 42),
            Some(farewell::Visual::Flight { fraction: 1.0, .. })
        ));
    } else {
        assert!(farewell::tick(&mut r.tower, Duration::from_millis(499)).is_none());
        assert!(
            matches!(farewell::visual(&r.tower, 42), Some(farewell::Visual::Spell { at }) if at == TilePos::new(5,3))
        );
    }
    assert_eq!(
        farewell::tick(&mut r.tower, Duration::from_millis(1))
            .unwrap()
            .next,
        Some(Execution(next))
    );
    assert!(farewell::tick(&mut r.tower, Duration::MAX).is_none());
    assert!(farewell::visual(&r.tower, 42).is_none());
}

pub(super) fn encounter(r: &mut Run) {
    let before = r.stats;
    assert!(matches!(r.step(Down),ActionResult::ChangedFloor{to} if to==farewell::ENTRY));
    restore(r);
    assert!(matches!(
        r.step(Up),
        ActionResult::Scene {
            beat: Execution(Flight),
            ..
        }
    ));
    for cue in [Flight, Question, Mercy, Sentence, LastPlea, Goodbye] {
        let input = Execution(cue);
        assert_eq!(
            r.tower.farewell.and_then(farewell::Phase::dialogue),
            Some(input)
        );
        assert_eq!(r.stats, before);
        assert_eq!(r.hero, farewell::PLATE);
        assert!(matches!(r.step(Right),ActionResult::Dialogue(beat) if beat==input));
        assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(r.confirm(WizardHint).is_none());
        if cue != Goodbye {
            assert!(r.confirm(Execution(Goodbye)).is_none());
        }
        assert!(r.confirm(input).is_some());
        assert!(r.confirm(input).is_none());
        advance_hold(r, cue);
    }
    assert_eq!(r.stats, before);
    assert_eq!(r.hero, farewell::PLATE);
    for s in [farewell::PLATE, farewell::CAPTAIN] {
        assert!(r.tower.floor(42).get(s.at).is_none());
    }
    restore(r);
}

#[test]
fn ordinary_reversible_west_route_is_two_slimes_two_keys_and_no_captain_gold() {
    let mut r = previous(true);
    assert_eq!(
        (r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (830, 2264, 2)
    );
    encounter(&mut r);
    r.follow("R U5 L3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(42, 2, 6), 590, 2304, 1)
    );
    r.follow("L U");
    assert!(matches!(r.step(Left), ActionResult::Dialogue(WizardHint)));
    let wallet = r.stats;
    r.confirm(WizardHint).unwrap();
    restore(&mut r);
    assert_eq!(r.stats, wallet);
    r.follow("D R U4 L");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(42, 1, 10), 350, 2344, 0)
    );
    // The next landing is safe even when this route has left no keys.
    r.step(Left);
    assert_eq!(r.hero, loc(43, 0, 9));
    r.step(Down);
    let snapshot = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), snapshot);
    r.follow("U2");
    assert_eq!(r.hero, loc(42, 0, 9));
    restore(&mut r);
    r.follow("R U");
    r.follow("R D4 R3 D6");
    assert_eq!(r.hero, loc(41, 5, 1));
    r.follow("D U");
    assert!(r.tower.farewell.is_none());
    assert_eq!(r.hero, farewell::PLATE);
    restore(&mut r);
}

#[test]
fn one_key_can_reach_the_guide_refuse_the_second_door_and_retrace() {
    let mut r = previous(false);
    encounter(&mut r);
    r.follow("R U5 L3 U");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(42, 2, 7), 650, 2239, 0)
    );
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("D R3 D6");
    assert_eq!(r.hero, loc(41, 5, 1));
}

#[test]
fn reject_partial_captain_retreat_temp_figures_and_unvisited_wings() {
    let mut r = previous(true);
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f41-v1");
    assert!(load(old.clone()).is_ok());
    old["hero"] = json!(farewell::ENTRY);
    assert!(load(old).is_err());
    r.step(Down);
    let before = save(&r);
    for s in [farewell::PLATE, farewell::CAPTAIN] {
        let mut forged = before.clone();
        append(&mut forged, s, "empty");
        assert!(load(forged).is_err());
    }
    let mut bypass = before.clone();
    bypass["hero"] = json!(loc(42, 5, 3));
    assert!(load(bypass).is_err());
    r.step(Up);
    for cue in [Flight, Question, Mercy, Sentence, LastPlea, Goodbye] {
        r.confirm(Execution(cue)).unwrap();
        advance_hold(&mut r, cue);
    }
    let done = save(&r);
    for s in [loc(42, 5, 7), loc(42, 0, 5), loc(42, 7, 6), loc(42, 10, 1)] {
        let mut hacked = done.clone();
        append(&mut hacked, s, "empty");
        assert!(load(hacked).is_err(), "{s:?}");
    }
    let mut actor = done.clone();
    actor["cells"]
        .as_array_mut()
        .unwrap()
        .push(json!({"site":loc(42,5,5),"value":{"enemy":33}}));
    actor["cells"]
        .as_array_mut()
        .unwrap()
        .sort_by_key(|c| serde_json::from_value::<Location>(c["site"].clone()).unwrap());
    assert!(load(actor).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_cannot_skip_scene_or_pay_for_closed_side_wings() {
    let mut r = Run::new();
    r.hero = farewell::ENTRY;
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    assert!(matches!(r.step_with(Left, dev), ActionResult::Bumped));
    assert!(matches!(
        r.step_with(Up, dev),
        ActionResult::Scene {
            beat: Execution(Flight),
            ..
        }
    ));
    assert!(matches!(
        r.step_with(Right, dev),
        ActionResult::Dialogue(Execution(Flight))
    ));
    for cue in [Flight, Question, Mercy, Sentence, LastPlea, Goodbye] {
        r.confirm(Execution(cue)).unwrap();
        advance_hold(&mut r, cue);
    }
    r.stats.yellow_keys = 3;
    r.hero = loc(42, 6, 6);
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped));
    assert_eq!((r.stats.yellow_keys, r.hero), (3, loc(42, 6, 6)));
    r.hero = loc(42, 5, 6);
    let before = r.stats;
    assert!(matches!(
        r.step_with(Up, dev),
        ActionResult::Fought {
            outcome: crate::game::CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(42, 5, 6), before));
}
