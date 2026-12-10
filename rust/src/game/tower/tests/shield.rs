use super::*;
use crate::game::{CombatOutcome, Shield, Weapon};

pub(super) fn f7_arrival(spent_blue_key: bool) -> Run {
    let mut run = super::sword::after_first_bat(spent_blue_key);
    // Bring back three yellow keys from floor 4 after the sword-alcove gate.
    run.follow("U2 D9 L5 U3 R3 D3 R D L2 R U4 L3 D4");
    assert_eq!(run.hero, loc(5, 1, 0));
    assert_eq!((run.stats.health, run.stats.yellow_keys), (534, 3));
    run.follow("R4 U10 L3 D2 L2 U2");
    assert_eq!(run.hero, loc(6, 0, 9));
    assert_eq!((run.stats.health, run.stats.yellow_keys), (458, 1));
    run.follow("D4 R5 U2 L2 U3 L D R D2 R2 D4 R5 D3");
    assert_eq!(run.hero, loc(7, 10, 1));
    assert_eq!((run.stats.health, run.stats.yellow_keys), (310, 2));
    run
}

fn climb_to_ninth_floor(spent_blue_key: bool) -> Run {
    let mut run = f7_arrival(spent_blue_key);
    run.follow("U4 L2 D5 U5");
    if spent_blue_key {
        // Two extra yellow keys and the small potion behind the skeleton.
        run.follow("U5 D5");
    }
    run.follow("L8 U5");
    assert_eq!(run.hero, loc(8, 0, 9));
    run.follow("R U R4");
    assert_eq!(run.hero, loc(9, 5, 9));
    let expected = if spent_blue_key {
        (322, 2, 0)
    } else {
        (218, 0, 1)
    };
    assert_eq!(
        (run.stats.health, run.stats.yellow_keys, run.stats.blue_keys),
        expected
    );
    run
}

pub(super) fn after_post_shield_slime() -> Run {
    let mut run = climb_to_ninth_floor(false);
    run.follow("D2 L R5 D");
    assert_eq!(run.hero, loc(9, 9, 7));
    assert!(run.tower.floor(9).get(TilePos::new(9, 6)).is_none()); // first bump
    run.follow("D2 L D");
    assert_eq!(run.hero, loc(9, 8, 4));
    assert_eq!(run.stats.shield, Some(Shield::IronShield));
    assert_eq!(run.stats.weapon, Some(Weapon::IronSword));
    assert_eq!((run.stats.defense, run.stats.attack), (20, 20));
    assert_eq!((run.stats.health, run.stats.gold), (218, 58));
    assert_eq!((run.stats.yellow_keys, run.stats.blue_keys), (0, 0));
    let equipped = run.stats;
    run.follow("U D");
    assert_eq!(run.stats, equipped, "revisiting must not stack the shield");
    run.follow("U R U2 L3 D");
    assert!(matches!(
        run.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 2
            },
            ..
        }
    ));
    assert_eq!(run.hero, loc(9, 6, 5));
    run
}

#[test]
fn ordinary_play_reaches_the_shield_and_its_defense_reduces_real_damage() {
    let mut run = after_post_shield_slime();
    // Return to floor 8 and climb back using only cleared tiles.
    run.follow("U2 L U3");
    assert_eq!(run.hero, loc(8, 5, 9));
    run.step(Up);
    assert_eq!(run.hero, loc(9, 5, 9));
    assert!(run.tower.floor(9).get(TilePos::new(8, 4)).is_none());
    assert!(run.tower.floor(9).get(TilePos::new(9, 6)).is_none());
    assert_eq!(run.stats.shield, Some(Shield::IronShield));
    assert_eq!(
        (run.stats.health, run.stats.defense, run.stats.gold),
        (218, 20, 60)
    );
}

#[test]
fn taking_the_prison_blue_door_does_not_lock_out_the_shield() {
    let mut run = climb_to_ninth_floor(true);
    run.follow("R U R3 D R D2 L D3 L D");
    assert_eq!(run.hero, loc(9, 8, 4));
    assert_eq!(run.stats.shield, Some(Shield::IronShield));
    assert_eq!(
        (run.stats.health, run.stats.gold, run.stats.defense),
        (306, 66, 20)
    );
    assert_eq!((run.stats.yellow_keys, run.stats.blue_keys), (1, 0));
    assert!(matches!(
        run.tower.floor(9).get(TilePos::new(5, 8)),
        Some(Tile::Door(DoorColor::Blue))
    ));
}

#[test]
fn stairs_return_to_authored_landings_and_restricted_tiles_start_blocked() {
    let mut run = Run::new();
    for (source, direction, landing) in [
        (loc(6, 0, 9), Up, loc(5, 0, 9)),
        (loc(7, 10, 1), Down, loc(6, 10, 1)),
        (loc(8, 0, 9), Up, loc(7, 0, 9)),
        (loc(9, 5, 9), Up, loc(8, 5, 9)),
    ] {
        run.hero = source;
        assert!(matches!(run.step(direction), ActionResult::ChangedFloor { to } if to == landing));
    }
    run.hero = loc(20, 5, 9);
    assert!(matches!(
        run.step(Up),
        ActionResult::UnlinkedStair { stair: Stair::Up }
    ));
    assert_eq!(run.hero, loc(20, 5, 9));
    let before = run.stats;
    for (site, blocker) in [
        (loc(6, 3, 3), Blocker::OldMan),
        (loc(6, 7, 7), Blocker::Merchant),
        (loc(8, 9, 7), Blocker::MagicDoor),
    ] {
        run.hero = loc(site.floor, site.at.col, site.at.row - 1);
        assert!(matches!(run.step(Up), ActionResult::BlockedBy { blocker: b } if b == blocker));
        assert!(
            matches!(run.tower.floor(site.floor).get(site.at), Some(Tile::Blocker(b)) if *b == blocker)
        );
        assert_ne!(run.hero, site);
        assert_eq!(run.stats, before);
    }
    for x in [8, 10] {
        assert!(matches!(
            run.tower.floor(8).get(TilePos::new(x, 6)),
            Some(Tile::Enemy(EnemyTile { id: 7, .. }))
        ));
    }
}
