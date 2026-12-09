use super::*;
use crate::game::CombatOutcome;

const NO_CLIP: TurnRules = TurnRules {
    no_clip: true,
    ..TurnRules::STANDARD
};
const INVULNERABLE: TurnRules = TurnRules {
    invulnerable: true,
    ..TurnRules::STANDARD
};

#[test]
fn phasing_keeps_all_door_colors_and_blockers_intact_and_cannot_leave_the_board() {
    let mut run = Run::new();
    let start = run.hero;
    let at = start.at.step(Up);
    run.stats.yellow_keys = 1;
    run.stats.blue_keys = 1;
    run.stats.red_keys = 1;
    let stats = run.stats;

    for obstacle in [
        Tile::Wall,
        Tile::SecretDoor,
        Tile::Door(DoorColor::Yellow),
        Tile::Door(DoorColor::Blue),
        Tile::Door(DoorColor::Red),
        Tile::Blocker(Blocker::IronDoor),
        Tile::Blocker(Blocker::MagicDoor),
        Tile::Blocker(Blocker::Thief),
        Tile::Blocker(Blocker::OldMan),
        Tile::Blocker(Blocker::Merchant),
    ] {
        run.tower.floors.get_mut(&1).unwrap().set(at, obstacle);
        assert!(matches!(run.step_with(Up, NO_CLIP), ActionResult::Moved { to } if to == at));
        assert_eq!(run.hero.at, at);
        assert_eq!(run.stats, stats);
        match (obstacle, run.tower.floor(1).get(at)) {
            (Tile::Wall, Some(Tile::Wall)) | (Tile::SecretDoor, Some(Tile::SecretDoor)) => {}
            (Tile::Door(want), Some(Tile::Door(got))) => assert_eq!(want, *got),
            (Tile::Blocker(want), Some(Tile::Blocker(got))) => assert_eq!(want, *got),
            pair => panic!("phasing changed the tile: {pair:?}"),
        }
        run.step_with(Down, NO_CLIP);
        assert_eq!(run.hero, start);
    }
    assert!(matches!(run.step_with(Down, NO_CLIP), ActionResult::Bumped));
    assert_eq!(run.hero, start);
}

#[test]
fn no_clip_does_not_skip_pickups_or_stair_rules() {
    let mut run = Run::new();
    run.step_with(Up, NO_CLIP);
    assert!(matches!(
        run.step_with(Left, NO_CLIP),
        ActionResult::PickedUp {
            item: ItemKind::YellowKey,
            ..
        }
    ));
    assert_eq!(run.stats.yellow_keys, 1);
    run.hero = loc(1, 1, 10);
    assert!(matches!(
        run.step_with(Left, NO_CLIP),
        ActionResult::ChangedFloor { .. }
    ));
    assert_eq!(run.hero, loc(2, 0, 9));
    run.hero = loc(15, 6, 10);
    assert!(matches!(
        run.step_with(Left, NO_CLIP),
        ActionResult::UnlinkedStair { .. }
    ));
    assert_eq!(run.hero, loc(15, 6, 10));
    run.hero = loc(11, 1, 6);
    assert!(matches!(
        run.step_with(Up, NO_CLIP),
        ActionResult::Moved { .. }
    ));
    assert_eq!(
        run.tower.floor(11).get(run.hero.at),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
    run.step_with(Down, NO_CLIP);
    assert!(matches!(
        run.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
}

#[test]
fn invulnerability_waives_only_counter_damage_and_pays_the_normal_reward_once() {
    // Three hits to win, two counters of 10. HP=20 makes the same fight lethal.
    for (hp, rules, expected_hp) in [
        (25, TurnRules::STANDARD, 5),
        (25, INVULNERABLE, 25),
        (20, INVULNERABLE, 20),
    ] {
        let mut run = fight_fixture(hp);
        let start = run.stats;
        let result = run.step_with(Up, rules);
        assert!(matches!(result, ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { gold_gained: 3, hp_lost }, ..
        } if hp_lost == hp - expected_hp));
        assert_eq!(
            run.stats,
            PlayerStats {
                health: expected_hp,
                gold: start.gold + 3,
                ..start
            }
        );
        let paid = run.stats;
        assert!(run.tower.floor(1).get(run.hero.at).is_none());
        run.step_with(Down, rules);
        assert!(matches!(
            run.step_with(Up, rules),
            ActionResult::Moved { .. }
        ));
        assert_eq!(run.stats, paid);
    }

    let mut run = fight_fixture(20);
    let start = run.hero;
    assert!(matches!(
        run.step_with(Up, NO_CLIP),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { .. },
            ..
        }
    ));
    assert_eq!(run.hero, start);
    assert_eq!(run.stats.health, 20);
    for attack in [5, 4] {
        run.stats.attack = attack;
        let unchanged = run.stats;
        assert!(matches!(
            run.step_with(Up, INVULNERABLE),
            ActionResult::Fought {
                outcome: CombatOutcome::Impossible,
                ..
            }
        ));
        assert_eq!(run.stats, unchanged);
        assert_eq!(run.hero, start);
        assert!(matches!(
            run.tower.floor(1).get(start.at.step(Up)),
            Some(Tile::Enemy(_))
        ));
    }
}

fn fight_fixture(hp: i32) -> Run {
    let mut run = Run::new();
    run.stats = PlayerStats {
        health: hp,
        attack: 20,
        defense: 0,
        ..run.stats
    };
    run.tower.floors.get_mut(&1).unwrap().set(
        run.hero.at.step(Up),
        Tile::Enemy(EnemyTile {
            id: 1,
            stats: EnemyStats {
                health: 35,
                attack: 10,
                defense: 5,
                gold: 3,
            },
        }),
    );
    run
}

#[test]
fn no_clip_does_not_thaw_lava_or_consume_deferred_sword_and_octopus() {
    let mut run = Run::new();
    let before = run.stats;
    for (floor, at, tile) in [
        (13, [5, 2], Tile::Lava),
        (13, [5, 6], Tile::Blocker(Blocker::SacredSword)),
        (15, [5, 6], Tile::Blocker(Blocker::GiantOctopus)),
    ] {
        let site = Location {
            floor,
            at: at.into(),
        };
        let start = Location {
            at: site.at.step(Down),
            ..site
        };
        run.hero = start;
        run.step_with(Up, NO_CLIP);
        assert_eq!((run.hero, run.stats), (start, before));
        assert_eq!(run.tower.floor(floor).get(site.at), Some(&tile));
    }
}
