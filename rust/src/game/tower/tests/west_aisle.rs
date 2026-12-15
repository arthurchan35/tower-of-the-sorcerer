//! Climb from an earned F40 victory, collecting the spare blue key on F32.
//! Taking or skipping the F34 yellow reserves proves both exits without cheats.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::CombatOutcome;
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn previous(extra_yellows: bool) -> Run {
    reserve_run(extra_yellows, false)
}

pub(super) fn with_southern_potion() -> Run {
    reserve_run(true, true)
}

fn reserve_run(extra_yellows: bool, take_potion: bool) -> Run {
    static ALL: OnceLock<Value> = OnceLock::new();
    static BLUE_ONLY: OnceLock<Value> = OnceLock::new();
    static POTION: OnceLock<Value> = OnceLock::new();
    let cache = if take_potion {
        &POTION
    } else if extra_yellows {
        &ALL
    } else {
        &BLUE_ONLY
    };
    let slot = cache.get_or_init(|| {
        let mut r = super::final_gauntlet::at_upstairs();
        r.follow("D9 R5 U4 R U2 L U2 R U2"); // F40 → F38 → F34
        r.follow("D R D5 L2 U3 D3 R2 U5 L U L9 D L D8 R D R9 L D L4 U10 R5 L5 D L4 D9 R2 U2 R3 D2 R5 D L U L4");
        assert_eq!(r.hero, loc(34, 5, 1));
        r.follow("L3 U L U7");
        if extra_yellows {
            r.follow("R4 U D R4 U L R2 D L10"); // take the NE reserve and retrace
        } else {
            r.step(Left); // head directly for the down stair
        }
        r.follow("U R9"); // F33 → F32
        assert_eq!(r.hero, loc(32, 10, 9));
        r.follow("L U L4 D2 R2 D5 R3 U L"); // blue key at (10,4)
        assert_eq!((r.hero, r.stats.blue_keys), (loc(32, 9, 4), 1));
        r.follow("D L2 U5 L2 U2 R5 L9 D8 R D R2 D R"); // back to F35
        if take_potion {
            let before = r.stats;
            r.follow("D L3 D L2 R2 U R3 D"); // From F35, visit F34's Warrior (1,0) and large potion (0,0).
            assert_eq!(r.hero, loc(35,5,1));
            assert_eq!((r.stats.health - before.health, r.stats.gold - before.gold), (486,45));
        }
        r.follow("U L3 D2 L2 U9 R4 U R6 L U L4 D10 R5 L D L8 U L U9 R9 D L D2 R D2 L D3 R D L4 U10 D8");
        super::captain_farewell::encounter(&mut r);
        r.follow("R U5 L3 U4 L");
        assert_eq!(r.hero, loc(42, 1, 10));
        assert_eq!(r.stats.blue_keys, 1);
        assert_eq!(r.stats.yellow_keys, if extra_yellows { 2 } else { 0 });
        if extra_yellows && !take_potion {
            assert_eq!((r.stats.health, r.stats.attack, r.stats.defense, r.stats.gold), (406,145,193,2439));
        }
        let mut old = save(&r);
        old.as_object_mut().unwrap().remove("visited_f42"); // Not recorded by this historical release.
        old["content"] = json!("tower-f01-f42-v1");
        old
    });
    load(slot.clone()).unwrap()
}

#[test]
fn both_paid_doors_persist_and_the_real_down_stair_returns_to_f42() {
    let mut r = previous(true);
    let mut wallet = r.stats;
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor{to} if to == loc(43,0,9)));
    r.step(Down);
    assert!(
        matches!(r.step(Down), ActionResult::OpenedDoor { at, color: DoorColor::Blue } if at == [0,7].into())
    );
    wallet.blue_keys -= 1;
    assert_eq!(r.stats, wallet);
    restore(&mut r);
    r.follow("D3");
    assert!(
        matches!(r.step(Down), ActionResult::OpenedDoor { at, color: DoorColor::Yellow } if at == [0,3].into())
    );
    wallet.yellow_keys -= 1;
    assert_eq!(r.stats, wallet);
    r.step(Down);
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 186 },
            ..
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(43, 0, 2), wallet));
    r.step(Down);
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(45, 1, 10)));
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(43, 0, 1)));
    assert_eq!(r.stats, wallet);
    restore(&mut r);
    r.follow("U9");
    assert_eq!((r.hero, r.stats), (loc(42, 0, 9), wallet));
    restore(&mut r);
    r.follow("U D8");
    assert_eq!((r.hero, r.stats), (loc(43, 0, 1), wallet));
}

#[test]
fn only_a_blue_key_buys_a_partial_trip_and_an_uncharged_retreat() {
    let mut r = previous(false);
    let mut wallet = r.stats;
    r.follow("L D5");
    assert_eq!(r.hero, loc(43, 0, 4));
    wallet.blue_keys -= 1;
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(43, 0, 4), wallet));
    restore(&mut r);
    r.follow("U6");
    assert_eq!((r.hero, r.stats), (loc(42, 0, 9), wallet));
}

#[test]
fn optional_slime_uses_normal_combat_and_does_not_unlock_the_high_wizard() {
    let mut r = previous(true);
    r.follow("L D3");
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 234,
                gold_gained: 40
            },
            opened_gate: None,
            ..
        }
    ));
    r.follow("R2");
    let stats = r.stats;
    assert_eq!((stats.health, stats.gold), (172, 2479));
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantEnemy(27)
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(43, 3, 6), stats));
    restore(&mut r);
    r.follow("L3 D5 U9");
    assert_eq!(r.hero, loc(42, 0, 9));
    assert!(r.tower.floor(43).get([1, 6].into()).is_none());
    assert_eq!((r.stats.health, r.stats.gold), (172, 2479));
}

#[test]
fn reject_out_of_era_transitions_unearned_spends_and_deferred_wings() {
    let mut r = previous(true);
    r.step(Left);
    let entry = save(&r);
    let mut old = entry.clone();
    old["content"] = json!("tower-f01-f42-v1");
    assert!(load(old).is_err());
    for site in [loc(43, 0, 1), loc(43, 8, 8), loc(44, 0, 9), loc(45, 1, 10)] {
        let mut bad = entry.clone();
        bad["hero"] = json!(site);
        assert!(load(bad).is_err(), "{site:?}");
    }
    // Debiting yellow does not make the yellow door reachable through a closed blue door.
    let mut out_of_order = entry.clone();
    append(&mut out_of_order, loc(43, 0, 3), "empty");
    out_of_order["stats"]["yellow_keys"] = json!(1);
    assert!(load(out_of_order).is_err());
    r.follow("D8");
    let paid = save(&r);
    for (key, amount) in [("yellow_keys", 2), ("blue_keys", 1)] {
        let mut refund = paid.clone();
        refund["stats"][key] = json!(amount);
        assert!(load(refund).is_err(), "{key}");
    }
    for site in [
        loc(43, 2, 5),
        loc(43, 5, 0),
        loc(43, 3, 7),
        loc(43, 8, 7),
        loc(43, 3, 2),
    ] {
        let mut forged = paid.clone();
        append(&mut forged, site, "empty");
        assert!(load(forged).is_err(), "{site:?}");
    }
}

#[test]
fn walkable_f43_geometry_exposes_only_the_signed_pickups() {
    let tower = Tower::bundled().unwrap();
    let floor = tower.floor(43);
    let mut reached = HashSet::new();
    let mut pending = vec![TilePos::new(0, 9)];
    while let Some(at) = pending.pop() {
        if !at.in_bounds() || reached.contains(&at) {
            continue;
        }
        match floor.get(at) {
            None | Some(Tile::Door(_) | Tile::Enemy(_)) => {}
            Some(Tile::Item(ItemKind::Shield {
                kind: crate::game::Shield::JadeShield,
                defense_bonus: 50,
            })) if at == [8, 7].into() => {}
            Some(Tile::Item(ItemKind::Potion(200))) if at == [10, 4].into() => {}
            Some(Tile::Item(ItemKind::YellowKey)) if at == [9, 3].into() => {}
            Some(Tile::Item(ItemKind::BlueKey)) if at == [10, 0].into() => {}
            Some(Tile::Item(ItemKind::LARGE_POTION))
                if (at.col == 3 && (0..=2).contains(&at.row)) || at == [5, 5].into() => {}
            Some(Tile::Item(_)) => panic!("unintended accessible pickup at {at:?}"),
            _ => continue,
        }
        reached.insert(at);
        pending.extend([Left, Right, Up, Down].map(|d| at.step(d)));
    }
    let expected = (1..=9)
        .map(|y| TilePos::new(0, y))
        .chain([0, 1, 2, 6, 8, 9, 10].map(|y| TilePos::new(1, y)))
        .chain([[2, 6].into(), [3, 6].into()])
        .chain((2..=10).map(|x| TilePos::new(x, 10)))
        .chain((2..=6).map(|x| TilePos::new(x, 4)))
        .chain([2, 5, 6, 7].map(|x| TilePos::new(x, 5)))
        .chain([5, 8, 10].map(|x| TilePos::new(x, 9)))
        .chain(
            [7, 8, 10]
                .into_iter()
                .flat_map(|x| [7, 8].map(|y| TilePos::new(x, y))),
        )
        .chain([[5, 8], [5, 7], [6, 7]].map(TilePos::from))
        .chain([TilePos::new(10, 6), TilePos::new(10, 2)])
        .chain((8..=10).flat_map(|x| (3..=5).map(move |y| TilePos::new(x, y))))
        .chain((8..=10).flat_map(|x| (0..=1).map(move |y| TilePos::new(x, y))))
        .chain(
            [
                [7, 1],
                [6, 2],
                [6, 1],
                [6, 0],
                [5, 2],
                [4, 2],
                [3, 2],
                [3, 1],
                [3, 0],
                [4, 0],
                [5, 0],
            ]
            .map(TilePos::from),
        )
        .filter(|at| *at != TilePos::new(9, 1)) // dormant Bat, not a fight
        .collect();
    assert_eq!(reached, expected);
    assert_eq!(
        floor.get([8, 7].into()),
        Some(&Tile::Item(ItemKind::Shield {
            kind: crate::game::Shield::JadeShield,
            defense_bonus: 50
        }))
    );
    assert!(!tower.links.values().any(|to| to.floor == 44)); // The one-use Flyer, never a stair.
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_bypass_either_door_the_wizard_or_a_sealed_side_wing() {
    let mut r = previous(false);
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    r.follow("L R");
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped)); // wall (2,9)
    r.step(Down);
    assert!(matches!(
        r.step_with(Right, dev),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    r.step(Left);
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!(r.stats.blue_keys, 0);
    r.follow("D3");
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.follow("U2 R3");
    let stats = r.stats;
    assert!(matches!(
        r.step_with(Up, dev),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantEnemy(27)
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(43, 3, 6), stats));
}
