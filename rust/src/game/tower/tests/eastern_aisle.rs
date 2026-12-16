//! Ordinary routes from the F45 releases; synthetic stats only for the
//! exact kill, reserve and equipment boundaries that those routes cannot pay.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, Shield,
    story::StoryBeat::{LateBlueKeyOffer, LateBlueKeyTip},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn funded() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    let slot = SLOT.get_or_init(|| {
        let mut r = load(super::late_blue_merchant::previous()).unwrap();
        assert!(matches!(
            r.step(Left),
            ActionResult::Dialogue(LateBlueKeyOffer)
        ));
        r.confirm(LateBlueKeyOffer).unwrap();
        assert!(matches!(
            r.step(Left),
            ActionResult::Dialogue(LateBlueKeyTip)
        ));
        r.confirm(LateBlueKeyTip).unwrap();
        // Spend one of the bought blue keys in F40, then take the last
        // reachable F38 yellow. The living pair on F41 still halves our HP.
        r.follow("R D L D2 R D2 L D3 R D L9 U2 R D2 R9");
        r.follow("U4 R U2 L U2 R U2 D R D8 L2 U D R2 U9");
        r.follow("D L D2 R D2 L D3 R D L4 U10 D9 U R U5 L3 U4 L2 D9 R8");
        assert_eq!(r.hero, loc(45, 9, 10));
        assert_eq!(
            (
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold
            ),
            (245, 148, 196, 569)
        );
        assert_eq!(
            (r.stats.yellow_keys, r.stats.blue_keys, r.stats.red_keys),
            (3, 2, 0)
        );
        let mut slot = save(&r);
        slot["content"] = json!("tower-f01-f45-v2");
        slot.as_object_mut().unwrap().remove("visited_f42");
        slot
    });
    load(slot.clone()).unwrap()
}

#[test]
fn three_keys_and_two_crossings_fund_the_south_stair_approach_and_return() {
    let mut r = funded();
    let mut expected = r.stats;
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(46,10,9)));
    for y in (2..=8).rev() {
        match (y, r.step(Down)) {
            (
                8 | 6 | 3,
                ActionResult::OpenedDoor {
                    at,
                    color: DoorColor::Yellow,
                },
            ) => {
                assert_eq!(at, [10, y].into());
                expected.yellow_keys -= 1;
            }
            (2, ActionResult::WizardPulse { hp_lost: 100 }) => expected.health -= 100,
            (7 | 5 | 4, ActionResult::Moved { .. }) => {}
            (_, result) => panic!("unexpected step to row {y}: {result:?}"),
        }
        assert_eq!((r.hero, r.stats), (loc(46, 10, y), expected));
    }
    let before_fight = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 726 },
            ..
        }
    ));
    assert_eq!(save(&r), before_fight);
    r.step(Down);
    assert_eq!(r.hero, loc(46, 10, 1));
    restore(&mut r); // Being beside a caster is not another arrival.
    let before = save(&r);
    let mut stranded = before.clone();
    stranded["stats"]["health"] = json!(100);
    assert!(
        load(stranded).is_err(),
        "south of the live Wizard a 100-HP retreat is fatal"
    );
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(47, 9, 0)));
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(46, 10, 1)));
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 56 }
    ));
    assert_eq!(save(&r), before);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    expected.health -= 100;
    r.follow("U8");
    assert_eq!((r.hero, r.stats), (loc(45, 9, 10), expected));
    restore(&mut r);
    r.follow("R D6");
    let paid = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 56 }
    ));
    assert_eq!(save(&r), paid); // All three gates still paid; no fourth key or spell.
    r.follow("U7");
    assert_eq!((r.hero, r.stats), (loc(45, 9, 10), expected));
}

#[test]
fn one_key_or_a_repeated_pulse_leaves_an_open_northern_retreat() {
    let mut older = super::west_aisle::previous(true);
    older.follow("L D9 R8");
    let mut v1 = save(&older);
    v1["content"] = json!("tower-f01-f45-v1");
    let mut r = load(v1).unwrap();
    r.follow("R D2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(46, 10, 7), 406, 0)
    );
    let before = save(&r);
    let mut wrong_era = before.clone(); // No F39 sale on this route, so only F46 is out of era.
    wrong_era["content"] = json!("tower-f01-f45-v1");
    assert!(load(wrong_era).is_err());
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    restore(&mut r);
    r.follow("U3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(45, 9, 10), 406, 0)
    );

    let mut r = funded();
    r.follow("R D7 U D");
    assert_eq!((r.hero, r.stats.health), (loc(46, 10, 2), 45));
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 56 }
    ));
    r.follow("U8");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 45));
}

#[test]
fn the_corner_reserves_each_actual_reentry_and_the_survivor_can_spend_its_last_hit() {
    let mut r = funded();
    r.follow("R D8"); // (10,1); (9,1) takes 100 now plus a later return via (10,2).
    r.stats.health = 300;
    r.step(Left);
    assert_eq!((r.hero, r.stats.health), (loc(46, 9, 1), 200));
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    r.stats.health += 1;
    r.step(Down);
    assert_eq!((r.hero, r.stats.health), (loc(46, 9, 0), 201));
    restore(&mut r);
    let mut trapped = save(&r);
    trapped["stats"]["health"] = json!(200);
    assert!(load(trapped).is_err());
    r.follow("U R U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
}

#[test]
fn a_normal_victory_pays_once_and_only_the_equipped_sacred_shield_prevents_live_magic() {
    let mut r = funded();
    r.follow("R D7");
    let gold = r.stats.gold;
    // 220 HP / (148-110) requires six strikes. Five counters deal 5*(370-196).
    r.stats.health = 870;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
            ..
        }
    ));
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
    restore(&mut r);
    r.follow("D D U R U9"); // No spell or reserve remains on either side.
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(45, 9, 10), 1, gold + 80)
    );
    r.follow("R D7 L");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(46, 9, 2), 1, gold + 80)
    );

    for (shield, immune) in [
        (None, false),
        (Some(Shield::KnightShield), false),
        (Some(Shield::JadeShield), false),
        (Some(Shield::SacredShield), true),
    ] {
        let mut r = funded();
        r.follow("R D6");
        r.stats.health = 1;
        r.stats.shield = shield;
        r.follow("D2 L D");
        assert_eq!(r.stats.health, 1);
        assert_eq!(
            r.hero,
            if immune {
                loc(46, 9, 0)
            } else {
                loc(46, 10, 3)
            }
        );
    }
}

#[test]
fn both_older_headers_stop_at_45_and_balanced_deltas_still_need_a_real_approach() {
    let mut r = funded();
    r.follow("R D7 U8"); // F45 again; F46 gate deltas must still establish the era.
    let paid = save(&r);
    for version in ["tower-f01-f45-v2", "tower-f01-f45-v1", "tower-f01-f43-v1"] {
        let mut bad = paid.clone();
        bad["content"] = json!(version);
        assert!(load(bad).is_err(), "{version} claimed an F46 payment");
    }
    for at in [
        [8, 0],
        [6, 3],
        [5, 10],
        [7, 2],
        [2, 3],
        [6, 5],
        [2, 7], // the far gate is still sealed, unlike the ordinary Bat
        [9, 3],
    ] {
        let mut bad = paid.clone();
        append(&mut bad, loc(46, at[0], at[1]), "empty");
        assert!(load(bad).is_err(), "cleared deferred tile {at:?}");
    }
    for hero in [loc(44, 0, 0), loc(46, 5, 9), loc(46, 7, 1)] {
        let mut bad = paid.clone();
        bad["hero"] = json!(hero);
        assert!(load(bad).is_err());
    }
    let mut skipped = paid.clone();
    skipped["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(loc(46, 10, 6)));
    skipped["stats"]["yellow_keys"] = json!(1);
    assert!(
        load(skipped).is_err(),
        "an affordable third gate is not a reachable third gate"
    );
    let mut bad = paid;
    bad["stats"]["blue_keys"] = json!(5);
    assert!(load(bad).is_err(), "the F39 sale cannot be credited twice");
}

#[test]
fn the_73_authored_rows_open_the_restored_aisles_and_both_real_treasuries() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|r| r.level == 46).collect();
    assert_eq!(rows.len(), 73);
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |rows: &[_]| {
        read_floor(
            46,
            rows,
            &stats,
            &properties(),
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (floor, start) = build(&rows).unwrap();
    assert_eq!(start, [10, 9].into());
    assert_eq!(floor.iter().count(), 72);
    assert_eq!(floor.get([9, 3].into()), Some(&Tile::Wall));
    assert_eq!(floor.get([8, 2].into()), Some(&Tile::Wall));
    assert_eq!(
        floor.get([9, 2].into()).unwrap(),
        &Tile::Enemy(EnemyTile {
            id: 26,
            stats: stats[&26]
        })
    );
    let live: HashSet<_> = floor
        .iter()
        .filter_map(|(at, t)| match t {
            Tile::Enemy(e) => Some((at, e.id)),
            _ => None,
        })
        .collect();
    assert_eq!(
        live,
        HashSet::from([
            ([9, 2].into(), 26),
            ([8, 7].into(), 29),
            ([7, 4].into(), 27),
            ([1, 7].into(), 26),
            ([1, 10].into(), 27),
            ([3, 0].into(), 2),
            ([1, 0].into(), 5),
            ([0, 1].into(), 10),
            ([0, 3].into(), 12),
            ([0, 5].into(), 19),
            ([2, 5].into(), 22),
            ([4, 5].into(), 24),
            ([4, 3].into(), 28),
        ])
    );
    assert_eq!(floor.get([5, 0].into()), Some(&Tile::Door(DoorColor::Blue)));
    assert_eq!(
        floor.get([2, 3].into()),
        Some(&Tile::Item(ItemKind::MasterKey))
    );
    assert_eq!(floor.get([2, 4].into()), Some(&Tile::Wall));
    assert_eq!(
        floor.get([6, 3].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    assert_eq!(
        floor.get([2, 7].into()),
        Some(&Tile::Blocker(Blocker::SealedGate(DoorColor::Yellow)))
    );
    let mut open = HashSet::new();
    let mut pending = vec![start];
    while let Some(at) = pending.pop() {
        if at.in_bounds()
            && matches!(
                floor.get(at),
                None | Some(
                    Tile::Door(_)
                        | Tile::Enemy(_)
                        | Tile::Item(
                            ItemKind::Potion(200) | ItemKind::AttackGem(3) | ItemKind::MasterKey
                        )
                )
            )
            && open.insert(at)
        {
            pending.extend([Up, Down, Left, Right].map(|d| at.step(d)));
        }
    }
    let expected = (1..=9)
        .map(|y| [10, y].into())
        .chain([0, 1, 2, 4, 5, 7, 9, 10].map(|y| [9, y].into()))
        .chain([[8, 5], [7, 5], [6, 5], [6, 4], [7, 4], [6, 3]].map(TilePos::from))
        .chain([[8, 0], [7, 0], [7, 1], [6, 0], [6, 1], [6, 2]].map(TilePos::from))
        .chain((0..=5).map(|x| [x, 0].into()))
        .chain((1..=5).map(|y| [0, y].into()))
        .chain((1..=4).map(|x| [x, 5].into()))
        .chain([[4, 4], [4, 3], [4, 2], [3, 2], [2, 2], [2, 3]].map(TilePos::from))
        .chain((3..=8).map(|x| [x, 7].into()))
        .chain((3..=7).map(|x| [x, 9].into()))
        .chain([3, 4, 6, 7, 8].map(|x| [x, 10].into()))
        .chain([[2, 10].into()])
        .chain((7..=10).flat_map(|y| [0, 1].map(|x| [x, y].into())))
        .collect();
    assert_eq!(open, expected);
    let wall = rows
        .iter()
        .position(|r| (r.point.x, r.point.y) == (4., -2.))
        .unwrap();
    let mut bad = rows.clone();
    bad.remove(wall);
    assert!(build(&bad).is_err());
    let mut bad = rows.clone();
    bad[wall].id = 1;
    assert!(build(&bad).is_err());
    let mut bad = rows.clone();
    bad[wall].point.x += 0.25;
    assert!(build(&bad).is_err());
    let mut bad = rows.clone();
    bad.push(rows[wall]);
    assert!(build(&bad).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn dev_collision_keeps_the_source_masonry_real_and_f6_does_not_disable_magic() {
    let mut r = funded();
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    r.step_with(Right, dev);
    r.step_with(Left, dev);
    r.step_with(Up, dev);
    assert!(matches!(
        r.step_with(Left, dev),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.blue_keys), (loc(46, 8, 10), 1)); // Paid, not phased.
    r.step_with(Right, dev);
    r.step_with(Down, dev);
    r.step_with(Right, dev);
    for _ in 0..7 {
        r.step_with(Down, dev);
    }
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(46, 10, 2), 145, 0)
    );
    assert!(matches!(
        r.step_with(Left, dev),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 80
            },
            ..
        }
    ));
    assert!(matches!(r.step_with(Up, dev), ActionResult::Bumped));
    assert!(matches!(r.step_with(Left, dev), ActionResult::Bumped));
    r.step_with(Down, dev);
    r.step_with(Down, dev);
    r.stats.yellow_keys = 1;
    let before = r.stats;
    assert!(matches!(r.step_with(Left, dev), ActionResult::Bumped));
    assert_eq!((r.hero, r.stats), (loc(46, 9, 0), before));
}
