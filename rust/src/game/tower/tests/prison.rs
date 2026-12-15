use super::*;
use crate::game::story::{self, StoryBeat};

impl Run {
    /// Run the same in-memory sequence as ordinary play, never a synthetic capture.
    pub(super) fn finish_ambush(&mut self) {
        use crate::game::{
            AmbushCue::{Challenge, Hey, Reply, Wake, Welcome},
            ambush,
        };
        let advance = |run: &mut Self, count| {
            for _ in 0..count {
                ambush::tick(
                    &mut run.tower,
                    &mut run.hero,
                    &mut run.stats,
                    std::time::Duration::from_millis(10),
                );
            }
        };
        assert!(self.confirm(StoryBeat::Ambush).is_none());
        advance(self, 100);
        for cue in [Welcome, Challenge, Reply] {
            self.confirm(StoryBeat::AmbushLine(cue)).unwrap();
        }
        advance(self, 167);
        for cue in [Hey, Wake] {
            self.confirm(StoryBeat::AmbushLine(cue)).unwrap();
        }
    }

    pub(super) fn finish_tunnel(&mut self) -> Vec<Location> {
        use crate::game::{
            TunnelCue::{Awake, Captured, Passage},
            tunnel,
        };
        for cue in [Awake, Captured, Passage] {
            assert!(self.confirm(StoryBeat::TunnelLine(cue)).unwrap().is_empty());
        }
        let changes = (0..120)
            .find_map(|_| tunnel::tick(&mut self.tower, std::time::Duration::from_millis(10)))
            .unwrap();
        assert!(matches!(
            self.tower.tunnel.take(),
            Some(tunnel::Scene::Arrived)
        ));
        changes.1
    }

    pub(super) fn finish_farewell(&mut self) -> Vec<Location> {
        use crate::game::{
            TunnelCue::{Escaped, Goodbye, Replacements, StolenGear},
            tunnel,
        };
        for cue in [Escaped, StolenGear, Replacements, Goodbye] {
            assert!(self.confirm(StoryBeat::TunnelLine(cue)).unwrap().is_empty());
        }
        let (beat, changes) = (0..90)
            .find_map(|_| tunnel::tick(&mut self.tower, std::time::Duration::from_millis(10)))
            .unwrap();
        assert_eq!(beat, StoryBeat::Farewell);
        assert!(matches!(
            self.tower.tunnel.take(),
            Some(tunnel::Scene::Arrived)
        ));
        changes
    }

    pub(super) fn confirm(&mut self, beat: StoryBeat) -> Option<Vec<Location>> {
        story::confirm(
            &mut self.tower,
            &mut self.stats,
            &mut self.hero,
            beat,
            TurnRules::STANDARD,
        )
        .map(|c| c.changes)
    }
}

/// Fresh, normally played save immediately after the escape (no dev controls).
pub(super) fn after_escape() -> Run {
    let mut run = Run::new();
    for (dir, steps) in [
        (Up, 1),
        (Left, 1),
        (Right, 1),
        (Up, 2),
        (Right, 5),
        (Up, 7),
        (Left, 10),
        (Down, 9),
    ] {
        run.walk(dir, steps);
    }
    assert_eq!(run.hero, loc(3, 1, 0));
    assert_eq!(run.stats.gold, 4);
    assert_eq!(run.stats.blue_keys, 0);
    run.walk(Right, 3);
    run.step(Up);
    assert!(matches!(run.step(Up), ActionResult::AmbushMotion));
    assert_eq!(run.hero, loc(3, 4, 2));
    assert_eq!(run.stats.health, 1000, "capture is not committed yet");

    run.finish_ambush();
    assert_eq!(run.hero, loc(2, 2, 3));
    assert_eq!(
        (run.stats.health, run.stats.attack, run.stats.defense),
        (400, 10, 10)
    );
    assert_eq!(run.stats.gold, 4);
    assert_eq!(run.stats.blue_keys, 0);
    assert!(run.confirm(StoryBeat::Ambush).is_none());
    assert!(matches!(
        run.step(Up),
        ActionResult::Dialogue(StoryBeat::TunnelLine(crate::game::TunnelCue::Awake))
    ));
    assert_eq!(run.hero, loc(2, 2, 3), "a bump does not enter the NPC");
    assert!(matches!(
        run.tower.floor(2).get(TilePos::new(1, 4)),
        Some(Tile::Wall)
    ));
    assert_eq!(
        run.finish_tunnel(),
        [loc(2, 2, 4), loc(2, 1, 4), loc(2, 0, 2)]
    );
    assert!(run.confirm(StoryBeat::Tunnel).is_none());
    assert!(run.tower.floor(2).get(TilePos::new(2, 4)).is_none());
    assert!(run.tower.floor(2).get(TilePos::new(1, 4)).is_none());
    assert!(matches!(
        run.tower.floor(2).get(TilePos::new(0, 2)),
        Some(Tile::Story(StoryBeat::Farewell))
    ));
    run.step(Up);
    run.walk(Left, 2);
    run.step(Down);
    assert!(matches!(
        run.step(Down),
        ActionResult::Dialogue(StoryBeat::TunnelLine(crate::game::TunnelCue::Escaped))
    ));
    assert_eq!(run.hero, loc(2, 0, 3));
    assert_eq!(run.finish_farewell(), [loc(2, 0, 2)]);
    assert!(run.confirm(StoryBeat::Farewell).is_none());
    assert!(run.tower.floor(2).get(TilePos::new(0, 2)).is_none());
    assert_eq!(
        run.tower
            .floor(2)
            .iter()
            .filter(|(_, t)| matches!(t, Tile::Blocker(Blocker::IronDoor)))
            .count(),
        6
    );

    run.walk(Down, 3);
    assert_eq!(run.hero, loc(3, 1, 0));
    run
}

#[test]
fn an_ordinary_run_can_escape_the_prison_and_unlock_the_blue_door() {
    let mut run = after_escape();
    run.walk(Right, 3);
    run.walk(Up, 7);
    assert!(matches!(
        run.step(Up),
        ActionResult::PickedUp {
            item: ItemKind::BlueKey,
            ..
        }
    ));
    assert_eq!(run.hero, loc(3, 4, 8));
    assert_eq!(run.stats.blue_keys, 1);
    run.walk(Down, 8);
    run.walk(Left, 4);
    assert_eq!(run.hero, loc(2, 0, 1));
    run.walk(Up, 8);
    run.step(Right);
    run.step(Up);
    assert!(matches!(
        run.step(Right),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!(run.hero, loc(2, 2, 10));
    assert_eq!(run.stats.blue_keys, 0);
    assert!(run.tower.floor(3).get(TilePos::new(4, 2)).is_none());
    assert!(run.tower.floor(3).get(TilePos::new(4, 8)).is_none());
}

#[test]
fn capture_only_replaces_battle_stats_and_requires_a_live_encounter() {
    let mut run = Run::new();
    run.stats = PlayerStats {
        health: 89,
        attack: 120,
        weapon: Some(crate::game::Weapon::IronSword),
        defense: 180,
        shield: Some(crate::game::Shield::IronShield),
        gold: 12,
        yellow_keys: 2,
        blue_keys: 1,
        red_keys: 3,
        ..PlayerStats::default()
    };
    let before = run.stats;
    assert!(run.confirm(StoryBeat::Ambush).is_none());
    run.hero = loc(3, 4, 1);
    // The ambush is a story encounter, even when combat damage and solid tiles are bypassed.
    let rules = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    assert!(matches!(
        run.step_with(Up, rules),
        ActionResult::AmbushMotion
    ));
    run.finish_ambush();
    assert_eq!(
        run.stats,
        PlayerStats {
            health: 400,
            attack: 10,
            defense: 10,
            weapon: None,
            shield: None,
            ..before
        }
    );
    run.hero = loc(3, 4, 1);
    assert!(matches!(
        run.step_with(Up, rules),
        ActionResult::Moved { .. }
    ));
}

#[test]
fn an_extra_event_marker_cannot_open_an_unfinishable_dialogue() {
    let mut map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    map.push(MapResourceInfo {
        level: 3,
        port_status: Default::default(),
        kind: ResourceKind::Environment,
        id: 10,
        point: data::map_info::Point { x: -3.0, y: -5.0 },
    });
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let links =
        serde_json::from_str(include_str!("../../../../assets/data/floor_links.json")).unwrap();
    let err = Tower::load(
        links,
        &map,
        &stats,
        &properties(),
        PrisonBreak::bundled().unwrap(),
        GuardGates::bundled().unwrap(),
    )
    .err()
    .expect("stray ambush accepted");
    assert!(format!("{err:#}").contains("unhandled Environment 10"));
}

#[test]
fn only_the_timed_cut_changes_the_run_and_early_or_duplicate_commands_do_not_advance_it() {
    use crate::game::{
        AmbushCue::{Challenge, Hey, Reply, Wake, Welcome},
        ambush,
        tower::checkpoint::Checkpoint,
    };
    use std::time::Duration;
    let mut r = Run::new();
    r.hero = loc(3, 4, 1);
    let before = r.stats;
    assert!(matches!(r.step(Up), ActionResult::AmbushMotion));
    let plate = r.hero;
    let tick = |r: &mut Run, ms| {
        ambush::tick(
            &mut r.tower,
            &mut r.hero,
            &mut r.stats,
            Duration::from_millis(ms),
        )
    };
    let phase = |r: &Run| ambush::pose(&r.tower, 3).unwrap();
    assert_eq!(phase(&r).devil, 0.);
    assert!(phase(&r).guards.is_none());
    assert!(ambush::pose(&r.tower, 2).is_none());
    // A delayed frame can't skip the stationary fade or either burst.
    assert!(tick(&mut r, 20_000).is_none());
    assert!((phase(&r).devil - 0.083).abs() < 0.001);
    for _ in 0..11 {
        assert!(tick(&mut r, 83).is_none());
    }
    assert!(r.confirm(StoryBeat::AmbushLine(Welcome)).is_none());
    assert!(matches!(r.step(Down), ActionResult::Bumped));
    assert_eq!(
        tick(&mut r, 4).unwrap().next,
        Some(StoryBeat::AmbushLine(Welcome))
    );
    for cue in [Welcome, Challenge, Reply] {
        assert_eq!(r.stats, before);
        assert_eq!(r.hero, plate);
        assert_eq!(phase(&r).devil, 1.);
        assert!(phase(&r).guards.is_none() && phase(&r).spell.is_none());
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(r.confirm(StoryBeat::Ambush).is_none());
        assert!(r.confirm(StoryBeat::Tunnel).is_none());
        assert!(r.confirm(StoryBeat::AmbushLine(Wake)).is_none());
        assert!(
            matches!(r.step(Right),ActionResult::Dialogue(StoryBeat::AmbushLine(current)) if current==cue)
        );
        r.confirm(StoryBeat::AmbushLine(cue)).unwrap();
    }
    for ms in 1..1667 {
        assert!(tick(&mut r, 1).is_none());
        let pose = phase(&r);
        assert_eq!(pose.origin, plate.at);
        assert_eq!(pose.devil, 1.);
        assert!((pose.guards.unwrap() - (ms as f32 / 1000.).min(1.)).abs() < 0.00001);
        assert_eq!(
            pose.spell.is_some(),
            (1000..=1166).contains(&ms) || (1334..1500).contains(&ms)
        );
    }
    assert_eq!((r.hero, r.stats), (plate, before));
    let landed = tick(&mut r, 1).unwrap();
    assert_eq!(landed.changes, [plate, loc(2, 2, 4)]);
    assert_eq!(landed.next, Some(StoryBeat::AmbushLine(Hey)));
    let assigned = r.stats;
    for cue in [Hey, Wake] {
        assert!(ambush::pose(&r.tower, 2).is_none() && ambush::pose(&r.tower, 3).is_none());
        assert!(r.tower.floor(3).get(plate.at).is_none());
        assert_eq!(
            r.tower.floor(2).get(TilePos::new(2, 4)),
            Some(&Tile::Story(StoryBeat::Tunnel))
        );
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(r.confirm(StoryBeat::Tunnel).is_none());
        assert!(r.confirm(StoryBeat::AmbushLine(Reply)).is_none());
        assert!(tick(&mut r, 30_000).is_none());
        assert!(r.confirm(StoryBeat::AmbushLine(cue)).unwrap().is_empty());
    }
    assert_eq!((r.hero, r.stats), (loc(2, 2, 3), assigned));
    assert!(r.confirm(StoryBeat::AmbushLine(Wake)).is_none());
}

#[test]
fn tunnel_keeps_closed_journal_until_the_last_leg_and_never_replays() {
    use crate::game::{
        TunnelCue::{Awake, Captured, Passage},
        tower::checkpoint::Checkpoint,
        tunnel,
    };
    use std::time::Duration;
    let mut r = Run::new();
    r.follow("U L R U2 R5 U7 L10 D9 R3 U2");
    r.finish_ambush();
    let here = r.hero;
    let stats = r.stats;
    let [actor, wall, exit] = r.tower.prison.tunnel_sites();
    let old = Checkpoint::capture(&r.tower, here, stats).unwrap();
    assert!(matches!(
        r.step(Up),
        ActionResult::Dialogue(StoryBeat::TunnelLine(Awake))
    ));
    let closed = |r: &Run| {
        assert_eq!(r.hero, here);
        assert_eq!(r.stats, stats);
        assert_eq!(
            r.tower.floor(2).get(actor.at),
            Some(&Tile::Story(StoryBeat::Tunnel))
        );
        assert_eq!(r.tower.floor(2).get(wall.at), Some(&Tile::Wall));
        assert_eq!(r.tower.floor(2).get(exit.at), None);
        assert!(Checkpoint::capture(&r.tower, here, stats).is_err());
        assert!(tunnel::pose(&r.tower, 3).is_none());
    };
    for (cue, wrong) in [(Awake, Passage), (Captured, Awake), (Passage, Captured)] {
        closed(&r);
        assert!(matches!(r.step(Left),ActionResult::Dialogue(StoryBeat::TunnelLine(c)) if c==cue));
        assert!(r.confirm(StoryBeat::Farewell).is_none());
        assert!(r.confirm(StoryBeat::Tunnel).is_none());
        assert!(r.confirm(StoryBeat::TunnelLine(wrong)).is_none());
        assert!(r.confirm(StoryBeat::TunnelLine(cue)).unwrap().is_empty());
    }
    let mut elapsed = 0;
    let mut advance = |r: &mut Run, target: u64| {
        let mut arrival = None;
        while elapsed < target {
            let n = (target - elapsed).min(50_000_000u64);
            arrival = tunnel::tick(&mut r.tower, Duration::from_nanos(n));
            elapsed += n;
        }
        arrival
    };
    let corner = TilePos::new(0, 4);
    for (ns, frame, from, to, p) in [
        (0, Some(0), actor.at, actor.at, 0.),
        (83_333_334, Some(1), actor.at, actor.at, 0.),
        (166_666_667, Some(2), actor.at, actor.at, 0.),
        (250_000_000, Some(3), actor.at, actor.at, 0.),
        (333_333_333, None, actor.at, corner, 0.),
        (533_333_333, None, actor.at, corner, 0.5),
        (733_333_333, None, corner, exit.at, 0.),
        (933_333_333, None, corner, exit.at, 0.5),
        (1_133_333_332, None, corner, exit.at, 1.),
    ] {
        assert!(advance(&mut r, ns).is_none());
        closed(&r);
        assert!(matches!(r.step(Down), ActionResult::Bumped));
        assert!(r.confirm(StoryBeat::TunnelLine(Passage)).is_none());
        let view = tunnel::pose(&r.tower, 2).unwrap();
        assert_eq!((view.wall, view.actor), (Some(wall.at), actor.at));
        assert_eq!((view.frame, view.from, view.to), (frame, from, to));
        assert!((view.progress - p).abs() < 0.0001);
    }
    assert_eq!(
        advance(&mut r, 1_133_333_333).unwrap().1,
        [actor, wall, exit]
    );
    assert!(tunnel::tick(&mut r.tower, Duration::from_secs(1)).is_none());
    assert!(tunnel::pose(&r.tower, 2).is_none());
    assert!(
        Checkpoint::capture(&r.tower, here, stats).is_err(),
        "arrival handoff is still modal"
    );
    assert!(matches!(
        r.tower.tunnel.take(),
        Some(tunnel::Scene::Arrived)
    ));
    assert_eq!(r.hero, here);
    assert_eq!(r.stats, stats);
    let (cold_closed, _, _) = old.stage().unwrap();
    assert!(cold_closed.tunnel.is_none());
    assert_eq!(
        cold_closed.floor(2).get(actor.at),
        Some(&Tile::Story(StoryBeat::Tunnel))
    );
    let (cold_open, _, _) = Checkpoint::capture(&r.tower, here, stats)
        .unwrap()
        .stage()
        .unwrap();
    assert!(cold_open.tunnel.is_none());
    assert_eq!(
        cold_open.floor(2).get(exit.at),
        Some(&Tile::Story(StoryBeat::Farewell))
    );
    assert_eq!(cold_open.floor(2).get(wall.at), None);
    assert_eq!(cold_open.floor(2).get(actor.at), None);
}

#[test]
fn farewell_keeps_the_actor_and_stair_until_the_terminal_fade_callback() {
    use crate::game::{TunnelCue::*, tower::checkpoint::Checkpoint, tunnel};
    use std::time::Duration;
    let mut r = Run::new();
    r.follow("U L R U2 R5 U7 L10 D9 R3 U2");
    r.finish_ambush();
    r.step(Up);
    r.finish_tunnel();
    r.follow("U L2 D");
    let [old, wall, actor] = r.tower.prison.tunnel_sites();
    let stair = loc(2, 0, 0);
    let hero = r.hero;
    let stats = r.stats;
    assert_eq!(hero, loc(2, 0, 3));
    let stable = Checkpoint::capture(&r.tower, hero, stats).unwrap();
    for stale in [StoryBeat::Farewell, StoryBeat::TunnelLine(Goodbye)] {
        assert!(r.confirm(stale).is_none());
    }
    assert!(matches!(
        r.step(Down),
        ActionResult::Dialogue(StoryBeat::TunnelLine(Escaped))
    ));
    for cue in [Escaped, StolenGear, Replacements, Goodbye] {
        assert!(Checkpoint::capture(&r.tower, hero, stats).is_err());
        assert!(r.confirm(StoryBeat::TunnelLine(Passage)).is_none());
        assert!(matches!(r.step(Up), ActionResult::Dialogue(StoryBeat::TunnelLine(c)) if c == cue));
        assert!(r.confirm(StoryBeat::TunnelLine(cue)).unwrap().is_empty());
    }
    let mut elapsed = 0;
    for (ms, progress, alpha) in [
        (0, 0., 1.),
        (200, 0.5, 1.),
        (400, 1., 1.),
        (525, 1., 0.84375),
        (650, 1., 0.5),
        (775, 1., 0.15625),
        (899, 1., 0.),
    ] {
        while elapsed < ms {
            let delta = (ms - elapsed).min(50);
            assert!(tunnel::tick(&mut r.tower, Duration::from_millis(delta)).is_none());
            elapsed += delta;
        }
        let pose = tunnel::pose(&r.tower, 2).unwrap();
        assert_eq!(
            (pose.wall, pose.actor, pose.from, pose.to),
            (None, actor.at, actor.at, stair.at)
        );
        assert!((pose.progress - progress).abs() < 0.0001 && (pose.alpha - alpha).abs() < 0.0001);
        assert!(tunnel::pose(&r.tower, 3).is_none());
        assert_eq!(
            r.tower.floor(2).get(actor.at),
            Some(&Tile::Story(StoryBeat::Farewell))
        );
        assert!(r.tower.floor(2).get(old.at).is_none() && r.tower.floor(2).get(wall.at).is_none());
        assert!(matches!(
            r.tower.floor(2).get(stair.at),
            Some(Tile::Stairs(_))
        ));
        assert!(!r.tower.prison.escaped(&r.tower));
        assert!(matches!(r.step(Down), ActionResult::Bumped));
        assert_eq!((r.hero, r.stats), (hero, stats));
        assert!(Checkpoint::capture(&r.tower, hero, stats).is_err());
    }
    assert_eq!(
        tunnel::tick(&mut r.tower, Duration::from_millis(1)),
        Some((StoryBeat::Farewell, vec![actor]))
    );
    assert!(r.tower.prison.escaped(&r.tower));
    assert!(tunnel::pose(&r.tower, 2).is_none());
    assert!(tunnel::tick(&mut r.tower, Duration::from_secs(1)).is_none());
    assert!(Checkpoint::capture(&r.tower, hero, stats).is_err());
    assert!(matches!(
        r.tower.tunnel.take(),
        Some(tunnel::Scene::Arrived)
    ));
    let (live, _, _) = stable.stage().unwrap();
    assert_eq!(
        live.floor(2).get(actor.at),
        Some(&Tile::Story(StoryBeat::Farewell))
    );
    let (gone, _, _) = Checkpoint::capture(&r.tower, hero, stats)
        .unwrap()
        .stage()
        .unwrap();
    assert!(gone.floor(2).get(actor.at).is_none() && gone.tunnel.is_none());
    assert!(r.confirm(StoryBeat::TunnelLine(Goodbye)).is_none());
    r.walk(Down, 3);
    assert_eq!(r.hero, loc(3, 1, 0));
}
