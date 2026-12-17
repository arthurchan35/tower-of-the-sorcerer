use super::*;
use crate::game::{CombatOutcome, captain::CaptainBeat::*};

mod playback;

fn is_gate(run: &Run, at: [i32; 2]) -> bool {
    matches!(
        run.tower.floor(10).get(at.into()),
        Some(Tile::Blocker(Blocker::MagicDoor))
    )
}

fn tile(run: &Run, at: [i32; 2]) -> Option<&Tile> {
    run.tower.floor(10).get(at.into())
}

fn roster(run: &Run, at: [i32; 2], id: u32) -> bool {
    matches!(tile(run, at), Some(Tile::Enemy(enemy)) if enemy.id == id)
}

fn ready_for_outro() -> Run {
    let mut run = super::red_key::after_red_key_supplies();
    run.follow("R D7 L3 U4 L U3 D3 R D6 L6");
    assert_eq!((run.hero, run.stats.health), (loc(10, 0, 1), 1182));
    run.follow("U4 R");
    assert_eq!((run.stats.health, run.stats.defense), (1138, 23));
    run.follow("L D2 R2 D3 R3 U5");
    assert_eq!(run.stats.red_keys, 0);
    assert!(matches!(
        run.step(Up),
        ActionResult::Dialogue(StoryBeat::Captain(Muster))
    ));
    assert_eq!((run.hero, run.stats.health), (loc(10, 5, 6), 1111));
    assert!(run.confirm(StoryBeat::Captain(Muster)).is_some());
    assert!(run.confirm(StoryBeat::Captain(Muster)).is_none());
    assert!(is_gate(&run, [5, 4]) && is_gate(&run, [5, 8]));
    assert!(tile(&run, [3, 7]).is_none() && tile(&run, [7, 7]).is_none());
    assert!(roster(&run, [5, 7], 6) && roster(&run, [5, 10], 8));
    for p in [[4, 5], [4, 6], [4, 7], [6, 5], [6, 6], [6, 7]] {
        assert!(roster(&run, p, 5));
    }
    run.follow("L U R R D D L");
    assert!(is_gate(&run, [5, 8]));
    assert!(
        matches!(run.step(Left), ActionResult::Fought { opened_gate: Some(GateOpening::One(site)), .. } if site == loc(10,5,8))
    );
    assert!(!is_gate(&run, [5, 8]) && is_gate(&run, [5, 4]));
    assert_eq!((run.stats.health, run.stats.gold), (709, 196));
    run.follow("R U4");
    assert!(matches!(
        run.step(Up),
        ActionResult::Dialogue(StoryBeat::Captain(Challenge))
    ));
    assert_eq!(run.hero, loc(10, 5, 9));
    assert!(run.confirm(StoryBeat::Captain(Challenge)).is_some());
    assert!(matches!(
        run.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            dialogue: Some(StoryBeat::Captain(Victory)),
            ..
        }
    ));
    assert_eq!(
        (run.hero, run.stats.health, run.stats.gold),
        (loc(10, 5, 10), 331, 226)
    );
    assert!(tile(&run, [5, 0]).is_none());
    assert!(is_gate(&run, [5, 4]));
    assert!(run.confirm(StoryBeat::Captain(Victory)).is_some());
    assert!(run.confirm(StoryBeat::Captain(Victory)).is_none());
    assert!(!is_gate(&run, [5, 4]));
    for x in 0..=2 {
        assert!(matches!(
            tile(&run, [x, 7]),
            Some(Tile::Item(ItemKind::Potion(500)))
        ));
        assert!(matches!(
            tile(&run, [x, 8]),
            Some(Tile::Item(ItemKind::AttackGem(3)))
        ));
        assert!(matches!(
            tile(&run, [x + 8, 7]),
            Some(Tile::Item(ItemKind::YellowKey))
        ));
        assert!(matches!(
            tile(&run, [x + 8, 8]),
            Some(Tile::Item(ItemKind::DefenseGem(3)))
        ));
    }
    assert!(
        run.tower.landing(loc(10, 5, 0)).is_none(),
        "no bypass of the thief outro"
    );
    run
}

pub(super) fn finish_thief_scene(run: &mut Run) {
    use crate::game::captain::{
        ThiefCue,
        thief::{Milestone, tick},
    };
    assert!(matches!(
        tick(&mut run.tower, run.hero, 5.0),
        Some(Milestone::Greet)
    ));
    for cue in ThiefCue::ALL {
        run.confirm(cue.beat()).unwrap();
    }
    assert!(
        matches!(tick(&mut run.tower, run.hero, 1.0), Some(Milestone::Departed(p)) if p == run.hero)
    );
}

pub(super) fn after_captain() -> Run {
    let mut run = ready_for_outro();
    run.follow("D7");
    assert!(matches!(run.step(Down), ActionResult::ThiefTravel));
    finish_thief_scene(&mut run);
    run.follow("D2");
    assert_eq!(run.hero, loc(11, 5, 1));
    run
}

#[test]
fn unassisted_first_chapter_ends_on_floor_eleven_and_all_rewards_persist() {
    let mut run = after_captain();
    run.step(Down);
    assert_eq!(run.hero, loc(10, 5, 1));
    assert!(tile(&run, [5, 2]).is_none() && tile(&run, [5, 10]).is_none());
    assert!(matches!(tile(&run, [5, 0]), Some(Tile::Stairs(Stair::Up))));
    run.follow("U6 L5");
    assert_eq!(run.hero, loc(10, 0, 7));
    let collected = run.stats;
    run.follow("R L");
    assert_eq!(run.stats, collected);
    assert_eq!(collected.health, 331 + 3 * 500);
    assert!(run.confirm(StoryBeat::Captain(Victory)).is_none());
}

#[test]
fn precleared_guards_stay_dead_and_captain_cannot_be_shortcut() {
    let mut run = Run::new();
    run.hero = loc(10, 5, 6);
    let dev = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    assert!(matches!(
        run.step_with(Up, dev),
        ActionResult::CaptainProtected
    ));
    // Kill a guard in its original pen before the formation changes.
    run.hero = loc(10, 0, 7);
    run.step(Up);
    assert!(tile(&run, [0, 8]).is_none());
    run.hero = loc(10, 5, 6);
    run.confirm(StoryBeat::Captain(Muster)).unwrap();
    assert!(tile(&run, [4, 7]).is_none());
    assert!(is_gate(&run, [5, 8]));
    run.hero = loc(10, 5, 9);
    assert!(matches!(
        run.step_with(Up, dev),
        ActionResult::CaptainProtected
    ));
    assert!(run.confirm(StoryBeat::Captain(Challenge)).is_none());
    // A real floor cut neither resets the guard list nor resurrects the one cleared.
    run.hero = loc(10, 0, 1);
    assert!(matches!(run.step(Down),ActionResult::ChangedFloor{to} if to == loc(9,0,1)));
    run.step(Down);
    assert_eq!(run.hero, loc(10, 0, 1));
    assert!(tile(&run, [4, 7]).is_none() && is_gate(&run, [5, 8]));
    // Lower wing contains the same enemy types but isn't part of this roster.
    run.hero = loc(10, 1, 3);
    assert!(matches!(
        run.step(Up),
        ActionResult::Fought {
            opened_gate: None,
            ..
        }
    ));
    assert!(is_gate(&run, [5, 8]));
    run.hero = loc(10, 5, 6);
    run.follow("L U R R D D L L");
    assert!(!is_gate(&run, [5, 8]));
    run.hero = loc(10, 5, 9);
    assert!(matches!(
        run.step(Up),
        ActionResult::Dialogue(StoryBeat::Captain(Challenge))
    ));
    run.confirm(StoryBeat::Captain(Challenge)).unwrap();
    // A losing attempt keeps the captain, lower gate, and undispensed rewards.
    run.stats.health = 1;
    run.stats.attack = 26;
    run.stats.defense = 23;
    assert!(matches!(
        run.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { .. },
            dialogue: None,
            ..
        }
    ));
    assert!(roster(&run, [5, 10], 8) && is_gate(&run, [5, 4]));
    assert!(tile(&run, [5, 0]).is_none());
}

#[test]
fn empty_roster_unlocks_immediately_and_inconsistent_relocation_is_atomic() {
    let mut run = Run::new();
    run.hero = loc(10, 5, 6);
    let trap = StoryBeat::Captain(Muster);
    run.tower
        .set(loc(10, 6, 6), Tile::Item(ItemKind::YellowKey));
    assert!(run.confirm(trap).is_none());
    assert!(roster(&run, [5, 7], 8) && roster(&run, [1, 7], 6));
    assert!(is_gate(&run, [3, 7]) && is_gate(&run, [7, 7]));
    assert!(matches!(tile(&run, [5, 6]), Some(Tile::Story(_))));
    run.tower.clear(loc(10, 6, 6));
    for p in [
        [1, 7],
        [9, 7],
        [0, 8],
        [1, 8],
        [2, 8],
        [8, 8],
        [9, 8],
        [10, 8],
    ] {
        run.tower.clear(loc(10, p[0], p[1]));
    }
    run.confirm(trap).unwrap();
    assert!(is_gate(&run, [5, 4]) && !is_gate(&run, [5, 8]));
    assert!(roster(&run, [5, 10], 8) && tile(&run, [5, 7]).is_none());
}

#[test]
fn captain_layout_rejects_missing_members_blocked_destinations_and_occupied_landings() {
    for (at, replacement) in [
        (loc(10, 5, 7), None),
        (loc(10, 5, 10), Some(Tile::Wall)),
        (loc(11, 5, 1), Some(Tile::Item(ItemKind::YellowKey))),
    ] {
        let mut run = Run::new();
        if let Some(tile) = replacement {
            run.tower.set(at, tile);
        } else {
            run.tower.clear(at);
        }
        assert!(run.tower.captain.validate(&run.tower.floors).is_err());
    }
}

#[test]
fn thief_crosses_unchanged_cells_and_no_transient_step_is_a_save_or_a_shortcut() {
    use crate::game::{
        captain::{
            ThiefCue,
            thief::{self, Milestone},
        },
        tower::checkpoint::Checkpoint,
    };
    use std::collections::BTreeMap;
    let mut run = ready_for_outro();
    run.follow("D7");
    let board = |r: &Run| {
        r.tower
            .floor(10)
            .iter()
            .map(|(at, t)| (at, *t))
            .collect::<BTreeMap<_, _>>()
    };
    let before = board(&run);
    let stats = run.stats;
    assert!(matches!(run.step(Down), ActionResult::ThiefTravel));
    let transient = |run: &Run| {
        assert_eq!((run.hero, run.stats), (loc(10, 5, 2), stats));
        assert!(Checkpoint::capture(&run.tower, run.hero, run.stats).is_err());
        assert!(run.tower.landing(loc(10, 5, 0)).is_none());
        assert_eq!(board(run), before);
    };
    transient(&run);
    assert!(run.confirm(ThiefCue::Reunion.beat()).is_none());
    for (dt, a, b, t) in [
        (0.0, [0, 0], [0, 3], 0.0),
        (0.35, [0, 0], [0, 3], 2.5 / 3.0),
        (0.14 * 3.0, [2, 3], [2, 0], 0.5 / 3.0),
    ] {
        assert!(thief::tick(&mut run.tower, run.hero, dt).is_none());
        let (from, to, progress) = thief::pose(&run.tower, 10).unwrap();
        assert_eq!((from, to), (a.into(), b.into()));
        assert!((progress - t).abs() < 0.001);
        assert!(matches!(run.step(Down), ActionResult::ThiefTravel));
    }
    assert!(matches!(
        thief::tick(&mut run.tower, run.hero, 10.),
        Some(Milestone::Greet)
    ));
    for cue in ThiefCue::ALL {
        assert!(matches!(run.step(Left), ActionResult::Dialogue(b) if b == cue.beat()));
        assert!(run.confirm(StoryBeat::Captain(Victory)).is_none());
        assert!(thief::tick(&mut run.tower, run.hero, 10.).is_none());
        transient(&run);
        assert!(run.confirm(cue.beat()).unwrap().is_empty());
        assert!(run.confirm(cue.beat()).is_none());
    }
    transient(&run);
    assert!(thief::tick(&mut run.tower, run.hero, 0.15).is_none());
    assert_eq!(
        thief::pose(&run.tower, 10),
        Some(([5, 1].into(), [5, 0].into(), 0.5))
    );
    assert!(
        matches!(thief::tick(&mut run.tower,run.hero,0.2), Some(Milestone::Departed(at)) if at == run.hero)
    );
    assert!(thief::pose(&run.tower, 10).is_none());
    let mut after = before;
    assert_eq!(after.remove(&run.hero.at), Some(thief::MARKER));
    assert_eq!(board(&run), after);
    assert_eq!(run.stats, stats);
    super::checkpoints::restore(&mut run);
    assert_eq!(run.tower.landing(loc(10, 5, 0)), Some(loc(11, 5, 1)));
}
