use super::*;
use crate::game::{CombatOutcome, Shield, Weapon, tower::checkpoint::Checkpoint};
use serde_json::{Value, json};

fn snapshot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn resume(slot: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(slot)?.stage()?;
    Ok(Run { tower, hero, stats })
}

fn at_bypass() -> Run {
    let mut run = super::thief_bypass::at_thief();
    run.confirm(StoryBeat::UpperPassage).unwrap();
    run.follow("L3");
    assert_eq!(
        (run.hero, run.stats.health, run.stats.yellow_keys),
        (loc(15, 6, 10), 790, 1)
    );
    let mut old = snapshot(&run);
    old["content"] = "tower-f01-f15-v1".into();
    resume(old).unwrap()
}

fn closed(run: &Run, x: i32, y: i32) -> bool {
    run.tower.floor(17).get([x, y].into()) == Some(&Tile::Blocker(Blocker::MagicDoor))
}

fn west_vestibule() -> Run {
    let mut run = at_bypass();
    run.follow("L");
    assert_eq!(run.hero, loc(16, 5, 9));
    run.follow("L3 U L2 D2 U2 R2 D R3");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (loc(16, 5, 9), 742, 371, 3)
    );
    run.follow("R D U R2 R2 D L D4 R");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys,
            run.stats.blue_keys
        ),
        (loc(16, 10, 4), 687, 397, 2, 1)
    );
    run.follow("L U5 L4 D3");
    assert!(matches!(
        run.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { .. },
            opened_gate: None,
            ..
        }
    ));
    assert_eq!((run.hero, run.stats.health), (loc(16, 5, 6), 687));
    run.follow("L D2 R2 L D4");
    assert_eq!(
        (run.hero, run.stats.health, run.stats.blue_keys),
        (loc(17, 4, 0), 887, 0)
    );
    run.follow("L4 R U3");
    assert_eq!(
        (
            run.hero,
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (loc(17, 1, 3), 1039, 409, 1)
    );
    run
}

pub(super) fn after_silver_sword() -> Run {
    let mut run = west_vestibule();
    for y in [3, 6] {
        assert_eq!(run.hero, loc(17, 1, y));
        for guard in [Left, Right] {
            assert!(matches!(
                run.step(Up),
                ActionResult::BlockedBy {
                    blocker: Blocker::MagicDoor
                }
            ));
            let expected_door = matches!(guard, Right).then_some(loc(17, 1, y + 1));
            assert!(matches!(run.step(guard), ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins {hp_lost:0, gold_gained:12},
                opened_gate, ..
            } if opened_gate == expected_door.map(GateOpening::One)));
            super::checkpoints::restore(&mut run);
            run.step(if matches!(guard, Left) { Right } else { Left });
        }
        assert!(!closed(&run, 1, y + 1) && closed(&run, 9, y + 1));
        run.follow("U3");
    }
    assert_eq!(run.hero, loc(17, 1, 9));
    let equipped = run.stats;
    assert_eq!(
        (
            equipped.health,
            equipped.attack,
            equipped.defense,
            equipped.gold
        ),
        (1039, 58, 52, 457)
    );
    assert_eq!(
        (equipped.weapon, equipped.shield),
        (Some(Weapon::SilverSword), Some(Shield::SilverShield))
    );
    run
}

#[test]
fn previous_thief_slot_reaches_silver_sword_and_improves_the_next_warrior_fight() {
    let mut run = after_silver_sword();
    let equipped = run.stats;
    super::checkpoints::restore(&mut run);
    run.follow("D U");
    assert_eq!(
        run.stats, equipped,
        "revisiting must not add the bonus twice"
    );
    run.follow("D9 R4");
    assert_eq!(run.hero, loc(16, 5, 1));
    run.follow("U3");
    assert!(matches!(
        run.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 476,
                gold_gained: 30
            },
            ..
        }
    ));
    assert_eq!((run.stats.health, run.stats.gold), (563, 487));
    run.follow("U5");
    assert_eq!(run.hero, loc(15, 5, 9));
}

#[test]
fn east_and_west_guard_pairs_are_independent_in_both_victory_orders() {
    for (col, row, id) in [(1, 3, 7), (1, 6, 7), (9, 3, 12), (9, 6, 13)] {
        for (first, second) in [(Left, Right), (Right, Left)] {
            let mut run = Run::new();
            let center = loc(17, col, row);
            for (guard, expected) in [(first, None), (second, Some(loc(17, col, row + 1)))] {
                run.hero = center;
                assert!(matches!(run.tower.floor(17).get(center.at.step(guard)),
                                Some(Tile::Enemy(e)) if e.id == id));
                assert!(
                    matches!(run.step(guard), ActionResult::Fought { opened_gate,.. } if opened_gate == expected.map(GateOpening::One))
                );
                assert_eq!(closed(&run, col, row + 1), expected.is_none());
            }
            for (x, y) in [(1, 4), (1, 7), (9, 4), (9, 7)] {
                assert_eq!(closed(&run, x, y), (x, y) != (col, row + 1));
            }
        }
    }
}

fn push_empty(slot: &mut Value, site: Location) {
    let cells = slot["cells"].as_array_mut().unwrap();
    cells.push(json!({"site":site, "value":"empty"}));
    cells.sort_by_key(|v| serde_json::from_value::<Location>(v["site"].clone()).unwrap());
}

#[test]
fn save_rejects_forged_tiers_legacy_floor_claims_and_inconsistent_new_gates() {
    for version in ["tower-f01-f11-v1", "tower-f01-f12-v1", "tower-f01-f15-v1"] {
        let mut old = snapshot(&Run::new());
        old["content"] = version.into();
        old["stats"]["weapon"] = "silver_sword".into();
        assert!(resume(old).is_err());
    }
    let bypass = snapshot(&at_bypass());
    let mut old = bypass.clone();
    old["content"] = "tower-f01-f15-v1".into();
    let mut fake_floor = old.clone();
    fake_floor["hero"] = json!(loc(16, 5, 9));
    assert!(resume(fake_floor).is_err());
    push_empty(&mut old, loc(16, 6, 8));
    assert!(resume(old).is_err());

    let mut before = west_vestibule();
    let base = snapshot(&before);
    for site in [
        loc(17, 1, 4),
        loc(17, 9, 4),
        loc(17, 0, 6),
        loc(17, 8, 6),
        loc(17, 1, 9),
        loc(16, 10, 0),
        loc(16, 0, 0),
    ] {
        let mut forged = base.clone();
        push_empty(&mut forged, site);
        assert!(
            resume(forged).is_err(),
            "admitted impossible clearing {site:?}"
        );
    }
    let mut fake_sword = base;
    fake_sword["stats"]["weapon"] = "silver_sword".into();
    assert!(resume(fake_sword).is_err());
    before.follow("L R2");
    let mut missing_gate = snapshot(&before);
    missing_gate["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(loc(17, 1, 4)));
    assert!(
        resume(missing_gate).is_err(),
        "complete roster without cleared gate"
    );
}

#[test]
fn f16_solid_placeholders_and_ordinary_optional_enemies_keep_their_identity() {
    let mut run = Run::new();
    let old = run.stats;
    for (from, dir, blocker) in [
        (loc(16, 0, 1), Down, Blocker::OldMan),
        (loc(16, 9, 0), Right, Blocker::ConcealedHolyWater),
    ] {
        run.hero = from;
        assert!(matches!(run.step(dir),ActionResult::BlockedBy {blocker:b} if b==blocker));
        assert_eq!((run.hero, run.stats), (from, old));
    }
    for (x, y, id) in [(2, 5, 14), (8, 0, 20)] {
        assert!(matches!(run.tower.floor(16).get([x,y].into()),Some(Tile::Enemy(e)) if e.id==id));
    }
}

#[test]
fn two_gate_definitions_cannot_claim_the_same_door_or_credit_the_same_guard() {
    let raw = include_str!("../../../../assets/data/guard_gates.json");
    let tower = Tower::bundled().unwrap();
    let base: Value = serde_json::from_str(raw).unwrap();
    for key in ["guards", "door"] {
        let mut config = base.clone();
        config["silver_sword"][1][key] = config["silver_sword"][0][key].clone();
        let gates: GuardGates = serde_json::from_value(config).unwrap();
        assert!(
            gates.validate(&tower.floors).is_err(),
            "accepted reused {key}"
        );
    }
}
