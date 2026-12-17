//! The F48 entry and cache fixtures replay earlier ordinary inputs, including
//! the F4/F38 detour for one spare blue. Synthetic HP is only for rule bounds.
use super::checkpoints::restore;
use super::east_approach::CacheRoute;
use super::northwest::at_pin;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, Shield, wizard};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn stair(spare_blue: bool) -> Run {
    static SPARE: OnceLock<Value> = OnceLock::new();
    static EMPTY: OnceLock<Value> = OnceLock::new();
    let slot = if spare_blue { &SPARE } else { &EMPTY }.get_or_init(|| {
        let route = if spare_blue {
            CacheRoute::SaveBlueForF48
        } else {
            CacheRoute::CarryBomb
        };
        let mut r = at_pin(route, false);
        r.follow("R3 D2 U2 L9");
        let stats = r.stats;
        assert_eq!(
            (
                r.hero,
                stats.health,
                stats.attack,
                stats.defense,
                stats.gold,
                stats.yellow_keys,
                stats.blue_keys
            ),
            if spare_blue {
                (loc(47, 1, 10), 554, 148, 205, 875, 1, 1)
            } else {
                (loc(47, 1, 10), 504, 151, 205, 859, 3, 0)
            }
        );
        let mut v6 = save(&r);
        v6["content"] = json!("tower-f01-f47-v6");
        v6
    });
    load(slot.clone()).unwrap()
}

#[test]
fn paid_cache_and_partial_loot_survive_the_real_stair_trip_without_free_keys() {
    let mut r = stair(true);
    let start = r.stats;
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(48,10,1)));
    assert_eq!(r.stats, start);
    restore(&mut r);
    r.follow("U3");
    assert_eq!(r.stats.health, 454);
    restore(&mut r); // No cast on resuming on the ward itself.
    r.follow("U3");
    assert_eq!(r.hero, loc(48, 10, 7));
    r.follow("L R"); // The central approach is open, but not a second spell.
    assert_eq!((r.hero, r.stats.health), (loc(48, 10, 7), 454));
    r.follow("U");
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.blue_keys), (wizard::POTION_GATE, 0));
    restore(&mut r);
    r.follow("U L");
    for (x, hp) in [(8, 654), (7, 854), (6, 1054)] {
        assert!(
            matches!(r.step(Left), ActionResult::PickedUp { at, item: ItemKind::Potion(200) } if at == [x,10].into())
        );
        assert_eq!(r.stats.health, hp);
        restore(&mut r);
    }
    r.follow("L2"); // The optional shortcut needs a second blue.
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("R6 D10");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(47, 0, 9), 954, 875, 1, 0)
    );
    restore(&mut r);
    r.follow("U U9 L4");
    assert_eq!((r.hero, r.stats.health), (loc(48, 6, 10), 854)); // No second payout.
}

#[test]
fn no_blue_and_weak_routes_refuse_atomically_and_can_walk_back() {
    let mut r = stair(false);
    r.follow("L U7");
    assert_eq!((r.hero, r.stats.health), (loc(48, 10, 8), 404));
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("D8");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 304));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 4));

    for (hp, y) in [(304, 3), (404, 4)] {
        let mut r = stair(false);
        r.stats.health = hp;
        r.follow("L");
        r.walk(Up, (y - 1) as usize);
        assert_eq!((r.hero, r.stats.health), (loc(48, 10, y), 304));
        let before = save(&r);
        assert!(matches!(
            r.step(Up),
            ActionResult::WizardRefused { hp_needed: 97 }
        ));
        assert_eq!(save(&r), before);
        r.walk(Down, y as usize);
        assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 304));
    }
}

#[test]
fn all_three_casters_contribute_only_their_actual_hits_to_arrival_and_retreat() {
    for live46 in [false, true] {
        for live47 in [false, true] {
            for live48 in [false, true] {
                let mut r = Run::new();
                super::super::f47_passage::open_eastern_test_route(&mut r.tower);
                for (live, site) in [
                    (live46, loc(46, 9, 2)),
                    (live47, loc(47, 8, 6)),
                    (live48, loc(48, 9, 4)),
                ] {
                    if !live {
                        r.tower.clear(site);
                    }
                }
                let base = 100 * i32::from(live46) + 200 * i32::from(live47);
                let local = 100 * i32::from(live48);
                for (at, hit, reserve) in (1..=10)
                    .map(|y| {
                        (
                            loc(48, 10, y),
                            if y == 4 { local } else { 0 },
                            base + if y > 4 { local } else { 0 },
                        )
                    })
                    // The southern Jade chamber and its single opening have
                    // no local spell. The two earlier floors still charge.
                    .chain((6..=8).flat_map(|x| (0..=2).map(move |y| (loc(48, x, y), 0, base))))
                    .chain([(loc(48, 9, 1), 0, base)])
                    .chain((4..=9).map(|x| (loc(48, x, 10), 0, base + local)))
                    .chain(
                        (6..=9)
                            .filter(|_| !live48)
                            .map(|x| (loc(48, x, 4), 0, base)),
                    )
                {
                    r.stats.health = reserve;
                    assert!(!wizard::can_retreat(&r.tower, at, &r.stats));
                    r.stats.health += 1;
                    assert!(wizard::can_retreat(&r.tower, at, &r.stats));
                    r.stats.health = reserve + hit;
                    assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Err(1));
                    r.stats.health += 1;
                    assert_eq!(wizard::arrival(&r.tower, at, &r.stats, 0, None), Ok(hit));
                }
            }
        }
    }
    let mut r = stair(true);
    for (dir, dest) in [(Left, loc(48, 10, 1)), (Down, loc(47, 0, 9))] {
        r.stats.health = 300;
        let before = (r.hero, r.stats);
        assert!(matches!(
            r.step(dir),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats), before);
        r.stats.health = 301;
        assert!(matches!(r.step(dir), ActionResult::ChangedFloor { to } if to == dest));
        assert_eq!(r.stats.health, 301);
    }
}

#[test]
fn gate_pickup_and_melee_preflight_use_the_prospective_board_before_committing() {
    let mut r = stair(true);
    r.follow("L U7");
    // Boundary fixture: with no potions left to credit, the real gate
    // still requires enough HP for all the living casters on the way home.
    for x in 6..=8 {
        r.tower.clear(loc(48, x, 10));
    }
    r.stats.health = 400;
    let before = (r.hero, r.stats);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), before);
    assert_eq!(
        r.tower.floor(48).get(wizard::POTION_GATE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    r.stats.health = 401;
    r.follow("U");
    assert_eq!(r.hero, wizard::POTION_GATE);
    let mut r = stair(true);
    r.follow("L U7");
    r.stats.health = 1; // Buying this gate makes the full cache available now.
    r.follow("U");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (wizard::POTION_GATE, 1, 0)
    );
    r.follow("U L3"); // Only the third potion is still available.
    r.stats.health = 200;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats.health), (loc(48, 7, 10), 200));
    r.stats.health = 201;
    assert!(matches!(
        r.step(Left),
        ActionResult::PickedUp {
            item: ItemKind::Potion(200),
            ..
        }
    ));
    assert_eq!(r.stats.health, 401);

    let mut r = stair(true);
    r.follow("L U3");
    r.stats.health = 1125; // 825 melee + 300 for the surviving earlier casters.
    let before = save(&r);
    assert!(matches!(
        crate::game::action::step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Left,
            TurnRules::STANDARD,
            |_, _| panic!("refusal must not animate")
        ),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 1126;
    let mut trace = None;
    assert!(matches!(
        crate::game::action::step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Left,
            TurnRules::STANDARD,
            |p, _| trace = Some(p)
        ),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 825,
                gold_gained: 80
            },
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(48, 9, 4), 301, 955)
    );
    let trace = trace.expect("accepted pure melee");
    assert_eq!(trace.len(), 11);
    for (i, expected) in [38, 165, 38, 165, 38, 165, 38, 165, 38, 165, 30]
        .into_iter()
        .enumerate()
    {
        let hit = trace.strike(i as u32).unwrap();
        assert_eq!((hit.hero_attacks, hit.damage), (i % 2 == 0, expected));
    }
    assert_eq!(trace.strike(10).unwrap().hero_hp, 301);
    assert_eq!(trace.strike(10).unwrap().damage, 30); // Not the 300 HP retreat reserve.
    r.follow("L2");
    assert!(matches!(
        r.step(Down),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.follow("L R4 U3");
    assert_eq!((r.hero, r.stats.health), (loc(48, 10, 7), 301));
    restore(&mut r);
    r.follow("D7");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 301));

    let mut r = stair(true);
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.health = 1;
    r.follow("L U9 L4 R4 D10");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 601));
}

#[test]
fn checkpoints_prove_the_floor_cap_funded_gate_gallery_and_live_guard_cells() {
    let mut r = stair(true);
    let start = save(&r);
    r.follow("L U7");
    let lower = save(&r);
    for (x, y) in [(6, 6), (8, 8), (4, 7), (9, 4), (6, 4), (4, 10), (9, 10)] {
        let mut bad = lower.clone();
        bad["hero"] = json!(loc(48, x, y));
        assert!(load(bad).is_err(), "unearned or unreleased hero ({x},{y})");
    }
    for (x, y) in [
        (6, 10),
        (7, 10),
        (8, 10),
        (5, 6),
        (7, 3),
        (7, 1),
        (4, 9),
        (1, 7),
    ] {
        let mut bad = start.clone(); // Even after heading downstairs.
        append(&mut bad, loc(48, x, y), "empty");
        assert!(load(bad).is_err(), "unfunded or unreleased delta ({x},{y})");
    }
    for (y, min) in [(3, 301), (4, 301), (5, 401), (8, 401)] {
        let mut exact = lower.clone();
        exact["hero"] = json!(loc(48, 10, y));
        exact["stats"]["health"] = json!(min - 1);
        assert!(load(exact.clone()).is_err());
        exact["stats"]["health"] = json!(min);
        assert!(load(exact).is_ok());
    }
    let mut shield = lower.clone();
    shield["stats"]["shield"] = json!(Shield::SacredShield);
    assert!(load(shield).is_err());
    r.follow("U2 L2 R2 D10");
    let paid = save(&r);
    let mut bad = paid.clone();
    bad["stats"]["blue_keys"] = json!(1);
    assert!(
        load(bad).is_err(),
        "the spent blue cannot stay in the wallet"
    );
    let mut bad = paid.clone();
    bad["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(wizard::POTION_GATE));
    bad["stats"]["blue_keys"] = json!(1);
    assert!(
        load(bad).is_err(),
        "even paid-looking loot requires a real open path"
    );
    for release in 1..=6 {
        for slot in [&lower, &paid] {
            let mut bad = slot.clone();
            bad["content"] = json!(format!("tower-f01-f47-v{release}"));
            assert!(
                load(bad).is_err(),
                "F47 v{release} must not admit F48 even from the F47 return pad"
            );
        }
    }
}

#[test]
fn every_original_placement_and_only_the_released_footprint_is_walkable() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|r| r.level == 48).collect();
    assert_eq!(rows.len(), 73);
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |rows: &[_]| {
        read_floor(
            48,
            rows,
            &stats,
            &properties(),
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (floor, entry) = build(&rows).unwrap();
    assert_eq!((floor.iter().count(), entry), (72, [10, 1].into()));
    for (x, y) in [(6, 6), (8, 6), (6, 8), (8, 8)] {
        assert!(matches!(floor.get([x, y].into()), Some(Tile::Enemy(e)) if e.id == 31));
    }
    for (y, id) in [(4, 29), (2, 26)] {
        assert!(matches!(floor.get([0, y].into()), Some(Tile::Enemy(e)) if e.id == id));
    }
    assert!(floor.get([9, 7].into()).is_none() && floor.get([10, 7].into()).is_none());
    assert_eq!(floor.get([4, 9].into()), Some(&Tile::Door(DoorColor::Blue)));
    assert_eq!(floor.get([1, 7].into()), Some(&Tile::Door(DoorColor::Blue)));
    let mut seen = HashSet::new();
    let mut pending = vec![entry];
    while let Some(at) = pending.pop() {
        if !seen.insert(at) {
            continue;
        }
        for d in [Up, Down, Left, Right] {
            let next = at.step(d);
            if next.in_bounds()
                && matches!(
                    floor.get(next),
                    None | Some(Tile::Door(_) | Tile::Enemy(_) | Tile::Item(_))
                )
            {
                pending.push(next);
            }
        }
    }
    let expected = (1..=10)
        .map(|y| [10, y].into())
        .chain((4..10).map(|x| [x, 10].into()))
        .chain((6..10).map(|x| [x, 4].into()))
        .chain((4..10).map(|x| [x, 7].into()))
        .chain(
            [
                [3, 6],
                [4, 6],
                [4, 8],
                [4, 9],
                [6, 6],
                [6, 8],
                [8, 6],
                [8, 8],
            ]
            .map(Into::into),
        )
        // The northwest door and eight traversable tiles are now live. The
        // original elder remains solid until the separate, stationary cue.
        .chain([[1, 7]].map(Into::into))
        .chain(
            (0..=2)
                .flat_map(|x| (8..=10).map(move |y| [x, y]))
                .filter(|p| *p != [2, 9])
                .map(Into::into),
        )
        .chain([[0, 6], [1, 6], [2, 6], [0, 5], [3, 5]].map(Into::into))
        .chain((1..=4).map(|y| [0, y].into()))
        .chain((2..=4).flat_map(|x| (3..=4).map(move |y| [x, y].into())))
        .chain([[3, 2]].map(Into::into))
        .chain((2..=4).flat_map(|x| (0..=1).map(move |y| [x, y].into())))
        .collect();
    assert_eq!(seen, expected);
    let mut bad = rows.clone();
    bad.remove(0);
    assert!(build(&bad).is_err());
    let mut bad = rows.clone();
    bad[0].point.x += 0.25;
    assert!(build(&bad).is_err());
    let mut bad = rows;
    let wizard = bad
        .iter_mut()
        .find(|r| r.kind == ResourceKind::Enemy && r.id == 26)
        .unwrap();
    wizard.id = 27;
    assert!(build(&bad).is_err());
    let r = stair(false);
    assert_eq!(r.tower.landing(loc(48, 10, 0)), Some(loc(47, 0, 9)));
    assert_eq!(r.tower.landing(loc(48, 0, 0)), Some(loc(49, 1, 0)));
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_controls_cannot_phase_through_masonry_or_waive_a_key_or_ward() {
    let rules = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = stair(false);
    r.follow("L U2");
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert!(matches!(r.step_with(Up, rules), ActionResult::Moved { .. }));
    assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
    r.follow("U2");
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::Moved { .. }
    ));
    assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
    r.follow("R U");
    let before = save(&r);
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), before);
}
