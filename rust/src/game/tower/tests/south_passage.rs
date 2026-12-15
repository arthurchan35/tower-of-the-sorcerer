//! Earn the F47 approach from the old F46 run. Only exact HP, immunity and
//! impossible checkpoint boundaries below use deliberately altered inputs.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, Shield};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn prepared() -> Run {
    static LEGACY: OnceLock<Value> = OnceLock::new();
    let slot = LEGACY.get_or_init(|| {
        let mut r = super::eastern_aisle::funded();
        r.follow("L9 U9 R2 D3 R3 D6 U4 L2 D3 L D2 R U U4 R2 D5");
        r.follow("U R U5 L3 U4 L2 D9 R9 D8");
        assert_eq!(r.hero, loc(46, 10, 1));
        assert_eq!(
            (
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold,
                r.stats.yellow_keys,
                r.stats.blue_keys
            ),
            (345, 151, 196, 569, 2, 1)
        );
        let mut old = save(&r);
        old["content"] = json!("tower-f01-f46-v2");
        old.as_object_mut().unwrap().remove("visited_f42");
        old
    });
    load(slot.clone()).unwrap()
}

fn refused(r: &mut Run, dir: Direction, extra: i32) {
    let before = save(r);
    assert!(matches!(r.step(dir), ActionResult::WizardRefused { hp_needed } if hp_needed == extra));
    assert_eq!(
        save(r),
        before,
        "refused turn changed board, hero or inventory"
    );
}

#[test]
fn one_paid_gate_and_two_pickups_leave_an_earned_walk_back_past_both_wizards() {
    let mut r = prepared();
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(47,9,0)));
    r.follow("L2");
    assert!(
        matches!(r.step(Left), ActionResult::OpenedDoor { at, color: DoorColor::Yellow } if at == [6,0].into())
    );
    assert_eq!(r.stats.yellow_keys, 1);
    restore(&mut r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert!(matches!(
        r.step(Up),
        ActionResult::PickedUp {
            item: ItemKind::AttackGem(3),
            ..
        }
    ));
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack),
        (loc(47, 4, 1), 145, 154)
    );
    restore(&mut r); // The only safe next step is the exact unclaimed potion.
    refused(&mut r, Right, 56);
    assert!(matches!(
        r.step(Left),
        ActionResult::PickedUp {
            item: ItemKind::Potion(200),
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.health), (loc(47, 3, 1), 345));
    restore(&mut r);
    refused(&mut r, Down, 56); // locally survivable, but then unable to leave F46
    r.follow("R2 D R5");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(46, 10, 1), 145, 154, 196, 569, 1, 1)
    );
    restore(&mut r);
    r.follow("D L3"); // Neither the door nor the hazards reset.
    assert_eq!(r.hero, loc(47, 6, 0));
    refused(&mut r, Left, 56);
    r.follow("R4 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(45, 9, 10), 45, 1)
    );
}

#[test]
fn a_missing_key_and_a_gem_refusal_do_not_take_anything() {
    let mut poor = super::eastern_aisle::funded();
    poor.follow("R D8");
    let mut old = save(&poor);
    old["content"] = json!("tower-f01-f46-v1");
    let mut r = load(old).unwrap();
    r.follow("D L2");
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 45));

    let mut r = prepared();
    r.follow("U D D L4"); // A real F46 pulse gives this visitor only 245 at the stair.
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack),
        (loc(47, 5, 0), 145, 151)
    );
    refused(&mut r, Up, 56);
    assert_eq!(
        r.tower.floor(47).get([5, 1].into()),
        Some(&Tile::Item(ItemKind::RED_GEM))
    );
    r.follow("R5 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 45));
}

#[test]
fn minimum_healing_route_and_old_or_unreachable_save_claims() {
    let mut r = prepared();
    r.stats.health = 301; // Exact threshold with both Apprentices still alive.
    r.follow("D L4 U L");
    assert_eq!((r.hero, r.stats.health), (loc(47, 4, 1), 101));
    restore(&mut r);
    let only_exit = save(&r);
    let mut bad = only_exit.clone();
    append(&mut bad, loc(47, 3, 1), "empty");
    assert!(
        load(bad).is_err(),
        "cannot borrow a potion already consumed"
    );
    r.step(Left);
    assert_eq!(r.stats.health, 301);
    restore(&mut r);
    let paid = save(&r);
    let mut bad = paid.clone();
    bad["stats"]["health"] = json!(300);
    assert!(
        load(bad).is_err(),
        "two local wards plus the next-floor ward"
    );
    for (x, y) in [(2, 0), (3, 3), (0, 2), (4, 9), (10, 3), (2, 10)] {
        let mut bad = paid.clone();
        append(&mut bad, loc(47, x, y), "empty");
        assert!(load(bad).is_err(), "forged dormant cell at {x},{y}");
    }
    let mut bad = paid.clone();
    bad["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(loc(47, 6, 0)));
    bad["stats"]["yellow_keys"] = json!(2);
    assert!(
        load(bad).is_err(),
        "balanced inventory cannot unlock a closed approach"
    );
    r.follow("R2 D R5");
    assert_eq!((r.hero, r.stats.health), (loc(46, 10, 1), 101));
    let returned = save(&r);
    for version in ["tower-f01-f46-v1", "tower-f01-f46-v2"] {
        let mut bad = returned.clone();
        bad["content"] = json!(version);
        assert!(
            load(bad).is_err(),
            "F47 deltas with an old header after leaving"
        );
    }
    let mut next_floor = returned.clone();
    next_floor["content"] = json!("tower-f01-f47-v6");
    next_floor["hero"] = json!(loc(48, 10, 1));
    assert!(
        load(next_floor).is_err(),
        "F48 is not part of this revision"
    );
    let mut bad = returned;
    bad["stats"]["blue_keys"] = json!(4);
    assert!(
        load(bad).is_err(),
        "the inherited F39 sale is credited once only"
    );
    r.follow("U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
}

#[test]
fn only_a_real_victory_removes_each_casters_share_of_the_retreat() {
    let mut r = prepared();
    r.follow("D L4");
    let gold = r.stats.gold;
    // Five 174-HP counters. Defeating F47's caster cannot erase F46's reserve.
    r.stats.health = 970;
    refused(&mut r, Left, 1);
    r.stats.health += 1;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 870,
                gold_gained: 80
            },
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(47, 4, 0), 101, gold + 80)
    );
    restore(&mut r);
    r.follow("R6 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(45, 9, 10), 1, gold + 80)
    );

    let mut r = prepared();
    r.step(Up);
    r.stats.health = 871;
    r.step(Left); // Kill only the F46 caster, then use its side of the up stair.
    r.follow("D2 R L3");
    assert_eq!((r.hero, r.stats.health), (loc(47, 6, 0), 1));
    refused(&mut r, Left, 100);
    r.stats.health = 101;
    r.step(Left);
    assert_eq!((r.hero, r.stats.health), (loc(47, 5, 0), 1));
    refused(&mut r, Up, 100); // The local F47 caster still has its own return ward.
    r.follow("R5 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));

    let mut r = prepared();
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.health = 1;
    r.follow("D L4 U L2 R2 D R5 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack),
        (loc(45, 9, 10), 201, 154)
    );
}

#[test]
fn all_73_original_placements_and_only_the_released_regions_are_playable() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|p| p.level == 47).collect();
    assert_eq!(rows.len(), 73);
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |rows: &[_]| {
        read_floor(
            47,
            rows,
            &stats,
            &properties(),
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (floor, start) = build(&rows).unwrap();
    assert_eq!((floor.iter().count(), start), (72, [9, 0].into()));
    assert_eq!(
        floor.get([2, 0].into()),
        Some(&Tile::Blocker(Blocker::SealedGate(DoorColor::Yellow)))
    );
    assert_eq!(
        floor.get([3, 7].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    assert!(matches!(floor.get([4, 7].into()), Some(Tile::Enemy(e)) if e.id == 27));
    assert_eq!(
        floor.get([1, 5].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    assert_eq!(floor.get([3, 3].into()), Some(&Tile::Door(DoorColor::Blue)));
    assert_eq!(
        floor.get([6, 10].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    assert_eq!(
        floor.get([2, 10].into()),
        Some(&Tile::Door(DoorColor::Blue))
    );
    assert_eq!(
        floor.get([0, 2].into()),
        Some(&Tile::Blocker(Blocker::DormantEnemy(27)))
    );
    assert_eq!(
        floor.get([4, 9].into()),
        Some(&Tile::Story(crate::game::story::StoryBeat::EarthquakeOffer))
    );
    assert_eq!(floor.get([0, 10].into()), Some(&Tile::Stairs(Stair::Up)));
    // A fresh tower would mask an accidentally linked stair behind F20’s
    // victory gate. Check with the genuine late-game tower instead.
    assert_eq!(
        prepared().tower.landing(loc(47, 0, 10)),
        Some(loc(48, 10, 1))
    );
    let mut seen = HashSet::new();
    let mut pending = vec![start];
    while let Some(at) = pending.pop() {
        if at.in_bounds()
            && matches!(
                floor.get(at),
                None | Some(Tile::Enemy(_) | Tile::Door(_) | Tile::Item(_))
            )
            && seen.insert(at)
        {
            pending.extend([Up, Right, Down, Left].map(|d| at.step(d)));
        }
    }
    let expected = (3..=9)
        .map(|x| [x, 0].into())
        .chain([3, 4, 5, 7, 9, 10].map(|x| [x, 1].into()))
        .chain([[7, 2], [10, 4]].map(Into::into))
        .chain((7..=10).flat_map(|x| [3, 5, 6, 10].map(|y| [x, y].into())))
        .chain([[7, 7], [7, 8], [7, 9], [9, 8], [10, 8], [10, 9]].map(Into::into))
        .chain((1..=6).map(|x| [x, 10].into()))
        .chain([1, 3, 5].map(|x| [x, 9].into()))
        .chain((3..=9).map(|y| [0, y].into()))
        .chain([[1, 5], [3, 3], [3, 7], [4, 7], [5, 7]].map(Into::into))
        .chain((3..=7).map(|y| [2, y].into()))
        .chain((4..=5).flat_map(|x| (3..=6).map(move |y| [x, y].into())))
        .collect();
    assert_eq!(seen, expected);
    let mut bad = rows.clone();
    bad.remove(0);
    assert!(build(&bad).is_err());
    let mut bad = rows.clone();
    bad[0].point.x += 0.2;
    assert!(build(&bad).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_and_invulnerability_do_not_waive_a_matching_key_or_spell() {
    let mut r = prepared();
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    for d in [Down, Left, Left] {
        r.step_with(d, rules);
    }
    r.stats.yellow_keys = 0;
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.stats.yellow_keys = 2;
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 80
            },
            ..
        }
    ));
    for d in [Left, Left] {
        r.step_with(d, rules);
    }
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(47, 3, 0), 245, 1)
    );
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    assert_eq!(r.stats.yellow_keys, 1);
}
