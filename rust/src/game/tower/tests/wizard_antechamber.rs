//! Real route from the previously released west aisle plus focused resolver
//! edge cases. No extra HP, keys or altered tiles are needed by the main route.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, Shield};
use serde_json::json;

fn old_approach() -> Run {
    let mut r = super::west_aisle::previous(true);
    r.follow("L D8");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(43, 0, 1), 406, 1)
    );
    let mut slot = save(&r);
    slot["content"] = json!("tower-f01-f43-v1");
    load(slot).unwrap()
}

#[test]
fn old_earned_aisle_reaches_wizards_once_per_arrival_and_retreats_without_refunds() {
    let mut r = old_approach();
    let mut expected = r.stats;
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor{to} if to == loc(45,1,10)));
    r.follow("R8");
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(46,10,9)));
    assert!(matches!(r.step(Up), ActionResult::ChangedFloor { to } if to == loc(45,9,10)));
    assert_eq!((r.hero, r.stats), (loc(45, 9, 10), expected));
    r.follow("L4");
    assert!(
        matches!(r.step(Down), ActionResult::OpenedDoor{at, color: DoorColor::Yellow} if at == [5,9].into())
    );
    expected.yellow_keys -= 1;
    assert_eq!((r.hero, r.stats), (loc(45, 5, 9), expected));
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardPulse { hp_lost: 300 }
    ));
    expected.health -= 300;
    assert_eq!((r.hero, r.stats), (loc(45, 5, 8), expected));
    restore(&mut r);
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 195 }
    ));
    assert_eq!(save(&r), before); // A safe square south would strand this run.
    assert!(matches!(r.step(Up), ActionResult::Moved { .. }));
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 195 }
    ));
    assert_eq!((r.hero, r.stats), (loc(45, 5, 9), expected));
    r.follow("U L5");
    restore(&mut r);
    assert_eq!((r.hero, r.stats), (loc(43, 0, 1), expected));
    r.follow("D R4 D"); // The paid door stays open; entering it does not pulse.
    assert_eq!((r.hero, r.stats), (loc(45, 5, 9), expected));
}

#[test]
fn an_earned_floor34_potion_funds_the_return_through_both_living_wizards() {
    let mut r = super::west_aisle::with_southern_potion();
    r.follow("L D9 R4 D2 D");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(45, 5, 7), 349, 2484, 0)
    );
    restore(&mut r); // A fully funded pocket is a valid stable savestate.
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardPulse { hp_lost: 300 }
    ));
    r.follow("U2 L5");
    assert_eq!((r.hero, r.stats.health), (loc(43, 0, 1), 49));
}

#[test]
fn every_cardinal_arrival_counts_only_living_casters_and_equipped_sacred_armor() {
    for (kill_left, kill_right, shield, damage) in [
        (false, false, None, 300),
        (false, false, Some(Shield::KnightShield), 300),
        (false, false, Some(Shield::JadeShield), 300),
        (true, false, None, 200),
        (false, true, None, 100),
        (true, true, None, 0),
        (false, false, Some(Shield::SacredShield), 0),
    ] {
        let mut r = Run::new();
        r.hero = loc(45, 5, 10);
        r.stats.yellow_keys = 1;
        r.stats.health = 2500;
        r.stats.shield = shield;
        for (kill, x) in [(kill_left, 4), (kill_right, 6)] {
            if kill {
                r.tower.clear(loc(45, x, 8));
            }
        }
        r.step(Down);
        for i in 1..=2 {
            let result = r.step(Down);
            assert!(match result {
                ActionResult::WizardPulse { hp_lost } => hp_lost == damage && damage > 0,
                ActionResult::Moved { .. } => damage == 0,
                _ => false,
            });
            assert_eq!((r.hero, r.stats.health), (loc(45, 5, 8), 2500 - i * damage));
            r.step(Up);
        }
        r.follow("D D"); // The four corner casters are diagonal from (5,7).
        assert_eq!((r.hero, r.stats.health), (loc(45, 5, 7), 2500 - 3 * damage));
    }
}

#[test]
fn chamber_fights_use_the_post_kill_return_cost_and_only_award_on_success() {
    let mut r = old_approach();
    r.follow("D R4 D2");
    // At the earned A145/D193, this Apprentice takes six counters of 177 HP.
    // A win that leaves exactly the surviving High Wizard's 200 HP cost is refused.
    r.stats.health = 1062 + 200;
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health += 1;
    let gold = r.stats.gold;
    match r.step(Left) {
        ActionResult::Fought {
            outcome:
                CombatOutcome::PlayerWins {
                    hp_lost: 1062,
                    gold_gained: 80,
                },
            ..
        } => {
            assert_eq!((r.stats.health, r.stats.gold), (201, gold + 80));
        }
        result => panic!("expected a legal wizard fight, got {result:?}"),
    }
    assert_eq!(r.hero, loc(45, 4, 8));
    restore(&mut r);
    assert!(r.tower.floor(45).get([4, 8].into()).is_none());
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert_eq!(r.stats.health, 1);
    r.follow("U2 L5");
    assert_eq!(r.hero, loc(43, 0, 1));
}

#[test]
fn lower_clearings_can_retreat_via_either_side_of_their_corner() {
    for (cleared, cost, route) in [
        (None, 400, "R U U"),         // either via (5,6) or (4,7)
        (Some([6, 6]), 300, "R U U"), // only the way through (5,6) is this cheap
        (Some([4, 8]), 200, "U R U"), // only the way through (4,7) is this cheap
    ] {
        let mut r = Run::new();
        r.hero = loc(45, 5, 6);
        if let Some([x, y]) = cleared {
            r.tower.clear(loc(45, x, y));
        }
        r.stats.attack = 1000;
        r.stats.defense = 1000;
        r.stats.health = cost;
        assert!(matches!(
            r.step(Left),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!(r.hero, loc(45, 5, 6));
        r.stats.health += 1;
        assert!(matches!(
            r.step(Left),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { .. },
                ..
            }
        ));
        r.follow(route);
        assert_eq!((r.hero, r.stats.health), (loc(45, 5, 8), 1));
    }
}

#[test]
fn refuse_forged_eras_unearned_payments_side_wings_and_trapped_restores() {
    let mut r = old_approach();
    r.step(Down);
    let before = save(&r);
    let mut old = before.clone();
    old["content"] = json!("tower-f01-f43-v1");
    assert!(load(old).is_err());
    for xy in [[5, 9], [5, 8], [5, 7], [8, 8], [7, 4]] {
        let mut bad = before.clone();
        bad["hero"] = json!(loc(45, xy[0], xy[1]));
        assert!(load(bad).is_err(), "{xy:?}");
    }
    r.follow("R4 D2");
    let paid = save(&r);
    let mut trapped = paid.clone();
    trapped["hero"] = json!(loc(45, 5, 7));
    assert!(load(trapped).is_err());
    let mut invalid = paid.clone();
    invalid["stats"]["yellow_keys"] = json!(1);
    assert!(load(invalid).is_err());
    let mut forged = paid.clone();
    forged["hero"] = json!(loc(44, 1, 10));
    assert!(load(forged).is_err());
    let mut old_delta = paid.clone();
    old_delta["content"] = json!("tower-f01-f43-v1");
    old_delta["hero"] = json!(loc(43, 0, 1));
    assert!(load(old_delta).is_err());
    for xy in [
        [5, 5],
        [0, 7],
        [1, 3],
        [9, 3],
        [8, 8],
        [8, 5],
        [1, 1],
        [3, 1],
        [6, 1],
        [1, 8],
        [6, 9],
    ] {
        let mut bad = paid.clone();
        append(&mut bad, loc(45, xy[0], xy[1]), "empty");
        assert!(load(bad).is_err(), "{xy:?}");
    }
}

#[test]
fn map_preserves_all_76_source_rows_and_real_high_wizard_retreat_walls() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|p| p.level == 45).collect();
    assert_eq!(rows.len(), 76);
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |placements: &[_]| {
        read_floor(
            45,
            placements,
            &stats,
            &properties(),
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (floor, start) = build(&rows).unwrap();
    assert_eq!(start, [1, 10].into());
    assert_eq!(floor.iter().count(), 75);
    for (high, approach, wall) in [
        ([6, 8], [5, 8], [7, 8]),
        ([6, 8], [6, 7], [6, 9]),
        ([4, 6], [5, 6], [3, 6]),
        ([4, 6], [4, 7], [4, 5]),
        ([9, 3], [9, 4], [9, 2]),
        ([9, 3], [10, 3], [8, 3]),
    ] {
        assert!(matches!(floor.get(high.into()),Some(Tile::Enemy(e)) if e.id==27));
        assert!(floor.get(approach.into()).is_none());
        assert_eq!(wall, [2 * high[0] - approach[0], 2 * high[1] - approach[1]]);
        assert_eq!(floor.get(wall.into()), Some(&Tile::Wall));
    }
    let elder = crate::game::notepad::Elder::HiddenFloor;
    assert_eq!(floor.get([8, 5].into()), Some(&elder.tile()));
    assert!(floor.get([8, 4].into()).is_none());
    for at in [[7, 5], [9, 5], [8, 6]] {
        assert_eq!(floor.get(at.into()), Some(&Tile::Wall));
    }
    let actor = rows
        .iter()
        .position(|p| p.kind == ResourceKind::Actor && p.id == 40)
        .unwrap();
    let mut wrong = rows.clone();
    wrong[actor].id = 41; // Not the healing seller.
    assert!(build(&wrong).is_err());
    wrong[actor] = rows[actor];
    wrong[actor].point.y += 0.25;
    assert!(build(&wrong).is_err());
    // Missing even one rear wall would silently change the High Wizard's rule.
    let wall = rows
        .iter()
        .position(|p| (p.point.x, p.point.y) == (2.0, 3.0))
        .unwrap();
    let mut wrong = rows.clone();
    wrong.remove(wall);
    assert!(build(&wrong).is_err());
    wrong = rows.clone();
    wrong[wall].id = 1;
    assert!(build(&wrong).is_err());
    wrong = rows.clone();
    wrong[wall].point.x += 0.25;
    assert!(build(&wrong).is_err());
    wrong = rows.clone();
    wrong.push(rows[wall]);
    assert!(build(&wrong).is_err());
    let mut reached = HashSet::new();
    let mut todo = vec![start];
    while let Some(at) = todo.pop() {
        if !at.in_bounds()
            || !matches!(
                floor.get(at),
                None | Some(
                    Tile::Door(_)
                        | Tile::Enemy(_)
                        | Tile::Item(
                            ItemKind::YellowKey
                                | ItemKind::UpFlyer
                                | ItemKind::LARGE_POTION
                                | ItemKind::AttackGem(3)
                                | ItemKind::DefenseGem(3)
                        )
                )
            )
            || !reached.insert(at)
        {
            continue;
        }
        todo.extend([Up, Down, Left, Right].map(|d| at.step(d)));
    }
    let expected = (1..10)
        .map(|x| TilePos::new(x, 10))
        .chain([
            [5, 9].into(),
            [5, 5].into(),
            [9, 3].into(),
            [10, 3].into(),
            // Both paid Blue shelves and their optional Black Knight crossing.
            [2, 7].into(),
            [0, 7].into(),
            [0, 8].into(),
            [1, 8].into(),
            [2, 8].into(),
            [0, 5].into(),
            [2, 5].into(), // The live lower Black Knight, opposite the Blue door.
            [0, 6].into(),
            [1, 6].into(),
            [2, 6].into(),
            // The separately paid southeast corner.
            [10, 2].into(),
            [10, 1].into(),
            [10, 0].into(),
            [9, 1].into(),
            [9, 0].into(),
            // Both ID31s can be fought from the paid east plate. This initial
            // geometry survey does not project the guard seal's victory yet.
            [8, 1].into(),
            [7, 1].into(),
            [7, 0].into(),
            [7, 2].into(),
            [10, 5].into(),
            [10, 6].into(),
        ])
        .chain((0..=10).map(|x| TilePos::new(x, 4)))
        .chain([TilePos::new(1, 3)])
        .chain((0..=2).flat_map(|x| (0..=2).map(move |y| TilePos::new(x, y))))
        .chain((8..=10).map(|x| TilePos::new(x, 7)))
        .chain((9..=10).map(|x| TilePos::new(x, 8)))
        .chain((4..=6).flat_map(|x| (6..=8).map(move |y| TilePos::new(x, y))))
        .collect();
    assert_eq!(reached, expected);
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_bypass_the_paid_mouth_or_deferred_doors_and_magic_is_not_combat() {
    let mut r = Run::new();
    r.stats.health = 2500;
    let dev = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    r.hero = loc(45, 4, 10);
    assert!(matches!(r.step_with(Down, dev), ActionResult::Bumped));
    r.step_with(Right, dev);
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.stats.yellow_keys = 2;
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::OpenedDoor { .. }
    ));
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::WizardPulse { hp_lost: 300 }
    ));
    r.step_with(Down, dev);
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::WizardPulse { hp_lost: 300 }
    ));
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(45, 5, 5), 1900, 0)
    );
}
