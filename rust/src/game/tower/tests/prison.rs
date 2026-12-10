use super::*;
use crate::game::story::{self, StoryBeat};

impl Run {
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
    assert!(matches!(
        run.step(Up),
        ActionResult::Dialogue(StoryBeat::Ambush)
    ));
    assert_eq!(run.hero, loc(3, 4, 2));
    assert_eq!(run.stats.health, 1000, "capture is not committed yet");

    assert!(run.confirm(StoryBeat::Ambush).is_some());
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
        ActionResult::Dialogue(StoryBeat::Tunnel)
    ));
    assert_eq!(run.hero, loc(2, 2, 3), "a bump does not enter the NPC");
    assert!(matches!(
        run.tower.floor(2).get(TilePos::new(1, 4)),
        Some(Tile::Wall)
    ));
    assert_eq!(
        run.confirm(StoryBeat::Tunnel).unwrap(),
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
        ActionResult::Dialogue(StoryBeat::Farewell)
    ));
    assert_eq!(run.hero, loc(2, 0, 3));
    assert!(run.confirm(StoryBeat::Farewell).is_some());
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
        has_cross: false,
        has_pickaxe: false,
        has_bomb: false,
        has_holy_water: false,
        has_dragon_dagger: false,
        has_freeze_charm: false,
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
        ActionResult::Dialogue(StoryBeat::Ambush)
    ));
    assert!(run.confirm(StoryBeat::Ambush).is_some());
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
