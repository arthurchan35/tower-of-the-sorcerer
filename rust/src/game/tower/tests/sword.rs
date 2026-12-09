use super::*;
use crate::game::{CombatOutcome, Weapon};

#[test]
fn the_thiefs_sword_hint_pays_off_on_an_ordinary_run() {
    let mut run = super::prison::after_escape();
    let route = |run: &mut Run, steps: &[(Direction, usize)]| {
        for &(dir, count) in steps {
            run.walk(dir, count);
        }
    };

    // Four yellow keys, one blue key, and one large potion on F3.
    route(
        &mut run,
        &[
            (Right, 3),
            (Up, 8),
            (Left, 1),
            (Right, 2),
            (Up, 2),
            (Down, 1),
            (Left, 1),
        ],
    );
    assert_eq!(
        (run.stats.health, run.stats.yellow_keys, run.stats.blue_keys),
        (900, 4, 1)
    );

    route(&mut run, &[(Down, 3), (Right, 3), (Down, 6), (Right, 3)]);
    assert_eq!(run.hero, loc(4, 10, 1));
    assert_eq!((run.stats.health, run.stats.yellow_keys), (826, 3));
    route(&mut run, &[(Up, 3), (Left, 10), (Down, 4)]);
    assert_eq!(run.hero, loc(5, 1, 0));
    assert_eq!((run.stats.health, run.stats.yellow_keys), (752, 1));

    route(
        &mut run,
        &[
            (Right, 4),
            (Up, 5),
            (Right, 5),
            (Down, 2),
            (Left, 3),
            (Down, 3),
        ],
    );
    assert_eq!(run.hero, loc(5, 7, 0));
    let before = run.stats;
    assert_eq!(
        (
            before.health,
            before.attack,
            before.gold,
            before.yellow_keys
        ),
        (654, 10, 14, 0)
    );
    assert!(
        matches!(run.step(Right), ActionResult::RevealedPassage { at } if at == TilePos::new(8, 0))
    );
    assert_eq!(run.hero, loc(5, 7, 0), "opening the passage costs a turn");
    assert_eq!(run.stats, before, "no key used");
    assert!(run.tower.floor(5).get(TilePos::new(8, 0)).is_none());
    run.walk(Right, 2);
    assert!(matches!(
        run.step(Right),
        ActionResult::PickedUp {
            item: ItemKind::Weapon {
                kind: Weapon::IronSword,
                ..
            },
            ..
        }
    ));
    assert_eq!(run.hero, loc(5, 10, 0));
    let equipped = PlayerStats {
        attack: 20,
        weapon: Some(Weapon::IronSword),
        ..before
    };
    assert_eq!(run.stats, equipped);
    run.step(Left);
    assert!(matches!(run.step(Right), ActionResult::Moved { .. }));
    assert_eq!(run.stats, equipped);

    // The increased attack actually changes a subsequent fight: the bat
    // (35 HP / 38 ATK / 3 DEF) lands two counterattacks, rather than four.
    route(
        &mut run,
        &[(Left, 3), (Up, 3), (Right, 3), (Up, 2), (Left, 5), (Up, 1)],
    );
    assert!(matches!(
        run.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 56,
                gold_gained: 3
            },
            ..
        }
    ));
    assert_eq!((run.stats.health, run.stats.gold), (598, 17));
    assert_eq!(run.hero, loc(5, 5, 7));

    // Revisit through both new return links without respawning the secret or sword.
    run.hero = loc(5, 1, 0);
    run.step(Left);
    assert_eq!(run.hero, loc(4, 0, 1));
    run.hero = loc(4, 10, 1);
    run.step(Down);
    assert_eq!(run.hero, loc(3, 9, 0));
    run.step(Right);
    assert_eq!(run.hero, loc(4, 10, 1));
    run.hero = loc(4, 0, 1);
    run.step(Down);
    assert_eq!(run.hero, loc(5, 1, 0));
    for x in [8, 10] {
        assert!(run.tower.floor(5).get(TilePos::new(x, 0)).is_none());
    }
    assert_eq!(run.stats.weapon, Some(Weapon::IronSword));
    assert_eq!(run.stats.attack, 20);
}

#[test]
fn ordinary_walls_and_deferred_encounters_stay_on_the_board() {
    let mut run = Run::new();
    assert_eq!(
        run.tower
            .floor(5)
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::SecretDoor))
            .count(),
        1
    );
    for (site, dir) in [(loc(4, 9, 9), Up), (loc(4, 5, 9), Up), (loc(5, 3, 3), Down)] {
        run.hero = site;
        let at = site.at.step(dir);
        assert!(matches!(
            run.tower.floor(site.floor).get(at),
            Some(Tile::Blocker(_))
        ));
        assert!(matches!(run.step(dir), ActionResult::BlockedBy { .. }));
        assert_eq!(run.hero, site);
        assert!(matches!(
            run.tower.floor(site.floor).get(at),
            Some(Tile::Blocker(_))
        ));
    }
    run.hero = loc(5, 7, 0);
    assert!(matches!(
        run.tower.floor(5).get(TilePos::new(6, 0)),
        Some(Tile::Wall)
    ));
    assert!(matches!(run.step(Left), ActionResult::Bumped));
    assert!(matches!(
        run.tower.floor(5).get(TilePos::new(6, 0)),
        Some(Tile::Wall)
    ));
    assert_eq!(run.hero, loc(5, 7, 0));
}
