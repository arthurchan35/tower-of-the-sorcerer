use super::*;
use crate::game::{CombatOutcome, Shield, Weapon, tower::checkpoint::Checkpoint};
use serde_json::{Value, json};

const OLD: &str = "tower-f01-f11-v1";
const NEW: &str = "tower-f01-f12-v1";

fn snapshot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn stage(slot: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(slot)?.stage()?;
    Ok(Run { tower, hero, stats })
}

fn victory_slot() -> Run {
    let mut run = super::captain::after_captain();
    run.follow("D U6 L3");
    assert_eq!(run.hero, loc(10, 2, 7));
    assert_eq!(
        (
            run.stats.health,
            run.stats.attack,
            run.stats.defense,
            run.stats.gold
        ),
        (831, 26, 23, 226)
    );
    assert_eq!(
        (
            run.stats.yellow_keys,
            run.stats.blue_keys,
            run.stats.red_keys
        ),
        (0, 0, 0)
    );
    let mut slot = snapshot(&run);
    slot["content"] = OLD.into(); // These F1–10 cells are identical in the published F11 revision.
    slot.as_object_mut().unwrap().remove("stair_visits"); // This revision never recorded visits.
    let resumed = stage(slot).unwrap();
    assert_eq!((resumed.hero, resumed.stats), (run.hero, run.stats));
    resumed
}

fn collect_captain_spoils(run: &mut Run) {
    run.follow("L2 U R2 D R8 U L2 D L3");
    assert_eq!(
        (
            run.stats.health,
            run.stats.attack,
            run.stats.defense,
            run.stats.yellow_keys
        ),
        (1831, 35, 32, 3)
    );
    run.follow("D6 R D R2 U5 R");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.attack,
            run.stats.yellow_keys
        ),
        (loc(10, 9, 5), 1821, 38, 2)
    );
    run.follow("L D5 L3");
    assert_eq!(run.hero, loc(11, 5, 1));
}

fn door_closed(run: &Run) -> bool {
    run.tower.floor(11).get([1, 7].into()) == Some(&Tile::Blocker(Blocker::MagicDoor))
}

fn has_shield(run: &Run) -> bool {
    matches!(
        run.tower.floor(11).get([1, 9].into()),
        Some(Tile::Item(ItemKind::Shield {
            kind: Shield::SilverShield,
            defense_bonus: 20
        }))
    )
}

pub(super) fn after_silver_shield() -> Run {
    let mut run = victory_slot();
    collect_captain_spoils(&mut run);
    assert!(door_closed(&run) && has_shield(&run));
    assert_eq!(run.stats.shield, Some(Shield::IronShield));
    run.follow("U R5 D2");
    assert_eq!(run.hero, loc(12, 9, 0));
    assert_eq!(run.stats.blue_keys, 0);
    run.follow("L3 U D L2 U D L2 U3 L");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.yellow_keys,
            run.stats.blue_keys
        ),
        (loc(12, 1, 3), 1850, 1, 1)
    );
    super::checkpoints::restore(&mut run);
    run.follow("L U R D R D3 R8");
    assert_eq!(run.hero, loc(11, 10, 1));
    run.follow("U L9 U2 L R U2");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.defense,
            run.stats.yellow_keys,
            run.stats.blue_keys
        ),
        (loc(11, 1, 6), 2198, 32, 3, 0)
    );
    assert!(matches!(
        run.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 756,
                gold_gained: 22
            },
            opened_gate: None,
            ..
        }
    ));
    super::checkpoints::restore(&mut run);
    assert!(door_closed(&run));
    run.step(Right);
    assert!(matches!(run.step(Right), ActionResult::Fought {
        outcome: CombatOutcome::PlayerWins { hp_lost: 756, gold_gained: 22 }, opened_gate: Some(GateOpening::One(door)), ..
    } if door == loc(11,1,7)));
    run.follow("L U3");
    assert_eq!(run.hero, loc(11, 1, 9));
    assert_eq!(
        (
            run.stats.health,
            run.stats.attack,
            run.stats.defense,
            run.stats.gold
        ),
        (686, 38, 52, 328)
    );
    assert_eq!(run.stats.weapon, Some(Weapon::IronSword));
    assert_eq!(run.stats.shield, Some(Shield::SilverShield));
    run
}

#[test]
fn unassisted_blue_key_detour_and_second_shield_resume_without_duplicate_rewards() {
    let mut run = after_silver_shield();
    let before = run.stats;
    super::checkpoints::restore(&mut run);
    run.follow("D U");
    assert_eq!(run.stats, before);
    assert!(!door_closed(&run) && !has_shield(&run));
    assert!(run.tower.floor(12).get([1, 3].into()).is_none());
    run.follow("D5 R");
    assert!(matches!(
        run.step(Right),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 48,
                gold_gained: 12
            },
            ..
        }
    ));
    assert_eq!((run.stats.health, run.stats.gold), (638, 340));
}

fn remove_door_delta(slot: &mut Value) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(loc(11, 1, 7)));
}

#[test]
fn old_guard_cells_migrate_only_after_validation_and_upgrade_on_next_capture() {
    for first in [Left, Right] {
        let second = if matches!(first, Left) { Right } else { Left };
        let mut run = victory_slot();
        collect_captain_spoils(&mut run);
        // Isolate the prior roster. No F12 cells or newly interactive pickups are used.
        let center = loc(11, 1, 6);
        run.hero = center;
        for wins in 0..=2 {
            let mut slot = snapshot(&run);
            slot["content"] = OLD.into();
            // In F01–11 the mages fought normally but neither could open the door.
            remove_door_delta(&mut slot);
            let old_cells = slot["cells"].as_array().unwrap().len();
            let mut migrated = stage(slot.clone()).unwrap();
            assert_eq!((migrated.hero, migrated.stats), (run.hero, run.stats));
            assert_eq!(door_closed(&migrated), wins < 2);
            assert!(has_shield(&migrated));
            let saved_again = snapshot(&migrated);
            assert_eq!(saved_again["schema"], 1);
            assert_eq!(saved_again["content"], checkpoint::CONTENT);
            assert_eq!(
                saved_again["cells"].as_array().unwrap().len(),
                old_cells + usize::from(wins == 2)
            );
            super::checkpoints::restore(&mut migrated);
            if wins == 2 {
                // A legacy hero cannot have stood on the still-solid door.
                slot["hero"] = json!(loc(11, 1, 7));
                assert!(stage(slot).is_err());
                migrated.hero = center;
                migrated.follow("U3");
                assert_eq!(migrated.stats.shield, Some(Shield::SilverShield));
            } else {
                let direction = if wins == 0 { first } else { second };
                migrated.hero = center;
                migrated.step(direction);
                assert_eq!(door_closed(&migrated), wins == 0);
                run = migrated;
            }
        }
    }
}

#[test]
fn checkpoints_reject_forged_floor_gate_or_shield_claims() {
    let mut base = victory_slot();
    collect_captain_spoils(&mut base);
    let complete = snapshot(&base);
    let empty = |floor, x, y| json!({"site":loc(floor,x,y),"value":"empty"});
    for (rev, delta) in [
        (OLD, empty(12, 1, 3)),
        (OLD, empty(11, 1, 9)),
        (OLD, empty(11, 1, 7)),
        (NEW, empty(11, 1, 7)),
        (NEW, empty(11, 1, 9)),
    ] {
        let mut forged = complete.clone();
        forged["content"] = rev.into();
        forged["cells"].as_array_mut().unwrap().push(delta);
        assert!(stage(forged).is_err());
    }
    let mut old_upper = complete.clone();
    old_upper["content"] = OLD.into();
    old_upper["hero"] = json!(loc(12, 9, 0));
    assert!(stage(old_upper).is_err());
    for rev in [OLD, NEW] {
        let mut forged = complete.clone();
        forged["content"] = rev.into();
        forged["stats"]["shield"] = "silver_shield".into();
        assert!(stage(forged).is_err());
    }
    base.hero = loc(11, 1, 6);
    base.follow("L R2");
    assert!(!door_closed(&base));
    let mut forged = snapshot(&base);
    forged["content"] = OLD.into();
    assert!(
        stage(forged).is_err(),
        "the old revision never wrote an open door"
    );
    let mut forged = snapshot(&base);
    remove_door_delta(&mut forged);
    assert!(
        stage(forged).is_err(),
        "a current slot must include the opened door"
    );
    let mut early = snapshot(&Run::new());
    early["hero"] = json!(loc(12, 9, 0));
    assert!(stage(early).is_err());
}

#[test]
fn the_third_high_mage_and_failed_attacks_do_not_open_the_silver_door() {
    let mut run = Run::new();
    run.hero = loc(11, 7, 5);
    assert!(matches!(
        run.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            opened_gate: None,
            ..
        }
    ));
    run.hero = loc(11, 1, 6);
    let old = run.stats;
    run.stats.attack = 30;
    assert!(matches!(
        run.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            opened_gate: None,
            ..
        }
    ));
    run.stats = PlayerStats {
        health: 756,
        attack: 38,
        defense: 32,
        ..old
    };
    assert!(matches!(
        run.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { .. },
            opened_gate: None,
            ..
        }
    ));
    run.stats = old;
    run.follow("R");
    assert!(door_closed(&run));
    run.follow("L2");
    assert!(!door_closed(&run));
}

#[test]
fn only_the_exact_f12_secret_wall_and_merchant_may_share_a_cell_in_either_order() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|m| m.level == 12).collect();
    let props = properties();
    let enemies =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let load = |rows: &[MapResourceInfo]| {
        read_floor(
            12,
            rows,
            &enemies,
            &props,
            PrisonBreak::bundled().unwrap().ambush,
            CaptainChapter::bundled().unwrap().trap(),
            ThiefPassage::bundled().unwrap().thief,
        )
    };
    let mut reversed = rows.clone();
    reversed.reverse();
    for src in [&rows, &reversed] {
        let (board, start) = load(src).unwrap();
        assert_eq!(start, [9, 0].into());
        assert_eq!(
            board.get([10, 10].into()),
            Some(&Tile::Blocker(Blocker::ConcealedMerchant))
        );
        assert_eq!(
            board.get([0, 10].into()),
            Some(&Tile::Story(StoryBeat::RedKeyOffer))
        );
        assert_eq!(
            board.get([5, 2].into()),
            Some(&Tile::Story(StoryBeat::FireJarOffer))
        );
    }
    // The standalone northwest counter and the loose wall beside it are not
    // the concealed northeast pair; neither row may disappear or migrate.
    for at in [[0, 10], [1, 10]] {
        let mut missing = rows.clone();
        missing.retain(|m| TilePos::from_origin_centered(m.point.x, m.point.y) != at.into());
        assert!(load(&missing).is_err());
    }
    let merchant = *rows
        .iter()
        .find(|m| m.kind == ResourceKind::Actor && m.id == 10)
        .unwrap();
    for (kind, id) in [(ResourceKind::Environment, 12), (ResourceKind::Actor, 10)] {
        let mut missing = rows.clone();
        missing.retain(|m| !(m.point.x == 5. && m.point.y == 5. && (m.kind, m.id) == (kind, id)));
        assert!(load(&missing).is_err());
    }
    for extra in [
        merchant,
        MapResourceInfo {
            kind: ResourceKind::Item,
            id: 1,
            ..merchant
        },
        MapResourceInfo {
            point: data::map_info::Point { x: 4., y: 5. },
            ..merchant
        },
    ] {
        let mut bad = rows.clone();
        bad.push(extra);
        assert!(load(&bad).is_err());
    }
    let mut run = Run::new();
    run.hero = loc(12, 9, 10);
    assert!(matches!(
        run.step(Right),
        ActionResult::BlockedBy {
            blocker: Blocker::ConcealedMerchant
        }
    ));
}
