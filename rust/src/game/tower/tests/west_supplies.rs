//! The return from F45 comes from the earned F39 trade and F40 treasury,
//! not an invented late-game wallet. No midpoint crossing on this detour.
use super::checkpoints::restore;
use super::eastern_aisle::funded;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::CombatOutcome;
use serde_json::json;

fn west_junction(mut r: Run) -> Run {
    assert_eq!(r.hero, loc(45, 9, 10));
    let stats = r.stats;
    r.follow("L9 U9 R2 D3 R3 D6");
    assert_eq!((r.hero, r.stats), (loc(41, 5, 1), stats));
    r.follow("U4");
    assert_eq!((r.hero, r.stats), (loc(41, 5, 5), stats));
    r
}

#[test]
fn paid_southwest_supplies_and_return_to_f46_each_apply_once() {
    let mut r = west_junction(funded());
    let mut expected = r.stats;
    assert!(matches!(
        r.step(Left),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    expected.blue_keys -= 1;
    assert_eq!((r.hero, r.stats), (loc(41, 4, 5), expected));
    r.follow("L D");
    assert!(matches!(
        r.step(Down),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    expected.yellow_keys -= 1;
    assert_eq!((r.hero, r.stats), (loc(41, 3, 3), expected));
    restore(&mut r);
    r.step(Down);
    for (direction, item, xy) in [
        (Left, ItemKind::Potion(200), [2, 2]),
        (Down, ItemKind::YellowKey, [2, 1]),
        (Down, ItemKind::YellowKey, [2, 0]),
        (Right, ItemKind::RED_GEM, [3, 0]),
        (Up, ItemKind::YellowKey, [3, 1]),
    ] {
        assert!(
            matches!(r.step(direction), ActionResult::PickedUp { at, item: got } if at == xy.into() && got == item)
        );
        match item {
            ItemKind::Potion(n) => expected.health += n,
            ItemKind::YellowKey => expected.yellow_keys += 1,
            ItemKind::AttackGem(n) => expected.attack += n,
            _ => unreachable!(),
        }
        assert_eq!(r.stats, expected);
        restore(&mut r); // Cross-check each partially collected pocket.
    }
    assert_eq!(
        (
            r.stats.health,
            r.stats.attack,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (445, 151, 5, 1)
    );
    let empty = save(&r);
    r.follow("D L U2 R D");
    assert_eq!(save(&r), empty);
    r.follow("U4 R2 D5");
    assert_eq!((r.hero, r.stats), (loc(42, 4, 0), expected));
    r.follow("U R U5 L3 U4 L2 D9 R9 D8");
    expected.yellow_keys -= 3;
    expected.health -= 100;
    assert_eq!((r.hero, r.stats), (loc(46, 10, 1), expected));
    restore(&mut r);
}

#[test]
fn old_paid_f46_route_has_blue_but_no_yellow_and_can_still_walk_away() {
    let mut r = funded();
    r.follow("R D8 U9");
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f46-v1");
    let mut r = west_junction(load(old).unwrap());
    assert_eq!(
        (r.stats.health, r.stats.yellow_keys, r.stats.blue_keys),
        (45, 0, 2)
    );
    r.follow("L2 D");
    assert_eq!((r.hero, r.stats.blue_keys), (loc(41, 3, 4), 1));
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    restore(&mut r);
    r.follow("U R2 D5");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(42, 4, 0), 45, 0, 1)
    );
}

#[test]
fn old_headers_balances_and_blocked_approaches_cannot_claim_the_pocket() {
    // A real F41-only run loads without demanding that its old west door
    // was paid. Later headers can also describe this same unopened board.
    let mut early = super::final_gauntlet::at_upstairs();
    early.follow("U D4");
    assert_eq!(early.hero, loc(41, 5, 5));
    let early = save(&early);
    for version in [
        "tower-f01-f41-v1",
        "tower-f01-f42-v1",
        "tower-f01-f43-v1",
        "tower-f01-f45-v1",
        "tower-f01-f45-v2",
        "tower-f01-f46-v1",
    ] {
        let mut slot = early.clone();
        slot["content"] = json!(version);
        let migrated = load(slot.clone()).unwrap();
        assert_eq!(
            migrated.tower.floor(41).get([4, 5].into()),
            Some(&Tile::Door(DoorColor::Blue))
        );
        slot["hero"] = json!(loc(41, 3, 5));
        assert!(
            load(slot).is_err(),
            "{version} allowed a hero beyond the former seal"
        );
    }
    let mut r = west_junction(funded());
    let old = save(&r);
    for version in ["tower-f01-f45-v2", "tower-f01-f46-v1"] {
        let mut legal = old.clone();
        legal["content"] = json!(version);
        assert!(load(legal).is_ok(), "old funded run must load: {version}");
    }
    r.follow("L2 D3 L D2 R U U4 R2"); // back to the old center after claiming the pocket
    let claimed = save(&r);
    for version in [
        "tower-f01-f41-v1",
        "tower-f01-f42-v1",
        "tower-f01-f43-v1",
        "tower-f01-f45-v1",
        "tower-f01-f45-v2",
        "tower-f01-f46-v1",
    ] {
        let mut bad = claimed.clone();
        bad["content"] = json!(version);
        assert!(
            load(bad).is_err(),
            "{version} claimed a post-release pocket"
        );
    }
    for (xy, wallet, refund) in [([4, 5], "blue_keys", 2), ([3, 3], "yellow_keys", 6)] {
        let mut bad = claimed.clone();
        bad["cells"]
            .as_array_mut()
            .unwrap()
            .retain(|d| d["site"] != json!(loc(41, xy[0], xy[1])));
        bad["stats"][wallet] = json!(refund);
        assert!(
            load(bad).is_err(),
            "balanced but unreachable without {xy:?}"
        );
    }
    for (k, n) in [("blue_keys", 2), ("yellow_keys", 6)] {
        let mut bad = claimed.clone();
        bad["stats"][k] = json!(n);
        assert!(load(bad).is_err(), "extra {k}");
    }
    for (x, y) in [
        (6, 5),
        (2, 7),
        (0, 7),
        (0, 3),
        (7, 3),
        (1, 10),
        (1, 9),
        (8, 6),
        (3, 10),
        (0, 0),
    ] {
        let mut bad = claimed.clone();
        append(&mut bad, loc(41, x, y), "empty");
        assert!(load(bad).is_err(), "altered unreleased cell {x},{y}");
    }
}

#[test]
fn a_genuine_245hp_run_cannot_strand_itself_west_of_the_apprentice() {
    let mut r = west_junction(funded());
    r.follow("L4");
    assert_eq!((r.hero, r.stats.health), (loc(41, 1, 5), 145));
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 56 }
    ));
    assert_eq!(save(&r), before);
    let mut stranded = before;
    stranded["stats"]["health"] = json!(100);
    assert!(load(stranded).is_err());
    r.follow("R4");
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), 45));
    restore(&mut r);
}

#[test]
fn the_funded_spur_round_trip_pays_all_four_pulses() {
    let mut r = west_junction(funded());
    r.follow("L2 D3 L D2 R U U4 R2"); // Claim the 200 HP potion the ordinary way.
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), 445));
    r.follow("L4 U L");
    assert_eq!((r.hero, r.stats.health), (loc(41, 0, 6), 245));
    restore(&mut r);
    let mut stranded = save(&r);
    stranded["stats"]["health"] = json!(200);
    assert!(
        load(stranded).is_err(),
        "the corner has two unavoidable return pulses"
    );
    r.follow("R D R4");
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), 45));
    restore(&mut r);
}

#[test]
fn each_defeated_west_enemy_removes_only_the_retreat_cost_it_actually_opens() {
    let mut r = west_junction(funded());
    r.follow("L2 D");
    r.stats.health = 10000; // Isolate each combat/reserve boundary.
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    assert_eq!(r.hero, loc(41, 2, 4)); // Lower Slime King cleared; lower bat still blocks.
    let Some(Tile::Enemy(bat)) = r.tower.floor(41).get([1, 4].into()) else {
        panic!("missing west bat")
    };
    let CombatOutcome::PlayerWins { hp_lost, .. } =
        crate::game::resolve_combat(&r.stats, bat, TurnRules::STANDARD)
    else {
        panic!("unreachable bat fight")
    };
    r.stats.health = hp_lost + 1;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.health), (loc(41, 1, 4), 1)); // This very attack opened the cost-free bypass.
    restore(&mut r);
    r.follow("U D R R");
    assert_eq!((r.hero, r.stats.health), (loc(41, 3, 4), 1));
    r.follow("L L U");
    r.stats.health = 101;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert_eq!((r.hero, r.stats.health), (loc(41, 1, 6), 1));
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 100 }
    )); // Outer bat still live.
    r.step(Down);
    r.stats.health = 10000;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    r.stats.health = 1;
    r.step(Up);
    assert_eq!((r.hero, r.stats.health), (loc(41, 0, 6), 1));
    restore(&mut r);
    r.follow("D R D R R");
    assert_eq!((r.hero, r.stats.health), (loc(41, 3, 4), 1));
    // Killing the caster instead removes both wards with all three enemies live.
    let mut r = west_junction(funded());
    r.follow("L3");
    r.stats.health = 871;
    let gold = r.stats.gold;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 870,
                gold_gained: 80
            },
            ..
        }
    ));
    r.follow("L L");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(41, 0, 6), 1, gold + 80)
    );
    restore(&mut r);
    r.follow("R D R4");
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 5), 1));
}

#[test]
fn the_92_source_rows_preserve_the_initial_routes_and_both_loose_blue_keys() {
    let rows: Vec<_> = data::load_map(include_str!("../../../../assets/data/map.json"))
        .unwrap()
        .into_iter()
        .filter(|r| r.level == 41)
        .collect();
    assert_eq!(rows.len(), 92);
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |rs: &[_]| {
        read_floor(
            41,
            rs,
            &stats,
            &properties(),
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (floor, start) = build(&rows).unwrap();
    assert_eq!(start, [5, 9].into());
    assert_eq!(floor.iter().count(), 91);
    let mut seen = HashSet::new();
    let mut work = vec![start];
    while let Some(pos) = work.pop() {
        if pos.in_bounds()
            && matches!(
                floor.get(pos),
                None | Some(Tile::Door(_) | Tile::Enemy(_) | Tile::Item(_))
            )
            && seen.insert(pos)
        {
            work.extend([Up, Down, Left, Right].map(|dir| pos.step(dir)));
        }
    }
    assert_eq!(
        floor.get([3, 10].into()),
        Some(&Tile::Item(ItemKind::BlueKey))
    );
    assert_eq!(
        floor.get([7, 10].into()),
        Some(&Tile::Item(ItemKind::BlueKey))
    );
    assert_eq!(
        floor.get([10, 10].into()),
        Some(&Tile::Item(ItemKind::Potion(200)))
    );
    assert_eq!(
        floor.get([0, 9].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    assert_eq!(
        floor.get([0, 10].into()),
        Some(&Tile::Item(ItemKind::Potion(200)))
    );
    let expected = (1..=9)
        .map(|y| TilePos::new(5, y))
        .chain([[4, 7], [6, 7], [4, 5]].map(Into::into))
        .chain((0..=2).flat_map(|x| (4..=6).map(move |y| TilePos::new(x, y))))
        .chain((0..=3).map(|y| TilePos::new(0, y))) // far southwest Yellow stack and large potion
        .chain((0..=2).map(|y| TilePos::new(2, y)))
        .chain((0..=5).map(|y| TilePos::new(3, y)))
        .chain((7..=10).map(|y| TilePos::new(2, y)))
        .chain((7..=10).map(|y| TilePos::new(0, y))) // three original west Yellow connectors and potion
        .chain((6..=9).map(|x| TilePos::new(x, 5)))
        .chain([[9, 4], [10, 4], [10, 5]].map(Into::into)) // both original southeast Bats
        .chain((0..=4).map(|y| TilePos::new(7, y))) // Slime, Yellow, landing, key, gem
        .chain((0..=2).map(|y| TilePos::new(8, y))) // two more keys and small potion
        .chain((0..=3).map(|y| TilePos::new(10, y)))
        .chain((7..=10).map(|y| TilePos::new(10, y))) // old east rim and small potion
        // The lower Yellow now also connects the ordinary east lane to its loose Blue.
        // This static flood treats enemies, doors and items as passable, not the shutter.
        .chain((7..=10).map(|y| TilePos::new(8, y)))
        .chain((9..=10).map(|y| TilePos::new(7, y)))
        .chain([[1, 9], [3, 9], [3, 10], [8, 4], [8, 6], [9, 6], [10, 6]].map(Into::into))
        .collect();
    assert_eq!(seen, expected);
    for xy in [
        [4, 5],
        [3, 3],
        [2, 6],
        [1, 10],
        [4, 4],
        [2, 2],
        [3, 0],
        [3, 10],
        [7, 10],
        [10, 10],
        [0, 10],
        [0, 9],
        [9, 4],
        [10, 5],
        [7, 4],
        [7, 3],
        [7, 1],
        [7, 0],
        [8, 2],
        [8, 1],
        [8, 0],
        [10, 3],
        [10, 2],
        [10, 1],
        [10, 0],
        [0, 8],
        [0, 7],
        [8, 7],
        [0, 3],
        [0, 2],
        [0, 1],
        [0, 0],
    ] {
        let i = rows
            .iter()
            .position(|r| (r.point.x, r.point.y) == ((xy[0] - 5) as f32, (xy[1] - 5) as f32))
            .unwrap();
        let mut missing = rows.clone();
        missing.remove(i);
        assert!(build(&missing).is_err(), "missing authored {xy:?}");
        let mut moved = rows.clone();
        moved[i].point.x += 0.25;
        assert!(build(&moved).is_err(), "off-grid placement {xy:?}");
        let mut swapped = rows.clone();
        swapped[i].id += 1;
        assert!(build(&swapped).is_err(), "replacement at {xy:?}");
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_skip_a_matching_key_or_reach_other_pockets() {
    let mut r = west_junction(funded());
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let origin = r.stats;
    assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
    assert_eq!(r.stats, origin);
    r.stats.blue_keys = 0;
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    r.stats.blue_keys = 2;
    r.step_with(Left, rules);
    assert_eq!(r.stats.blue_keys, 1);
    for dir in [Up, Down] {
        assert!(matches!(r.step_with(dir, rules), ActionResult::Bumped));
    }
    r.step_with(Left, rules);
    r.step_with(Down, rules);
    r.stats.yellow_keys = 0;
    assert!(matches!(
        r.step_with(Down, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.step_with(Up, rules);
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    r.step_with(Up, rules); // Ordinary dev fight defeats the west Apprentice.
    assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(41, 2, 6), origin.health - 100, 0, 1)
    );
}
