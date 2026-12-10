use super::*;
use crate::game::{CombatOutcome, guard_gate::GuardGate};

fn gate_present(run: &Run) -> bool {
    matches!(
        run.tower.floor(8).get(TilePos::new(9, 7)),
        Some(Tile::Blocker(Blocker::MagicDoor))
    )
}

pub(super) fn after_red_key() -> Run {
    let mut run = super::shield::after_post_shield_slime();
    run.follow("U L U R5 U3 D3 L5 U3 L U L4");
    assert_eq!(run.hero, loc(7, 0, 9));
    assert_eq!((run.stats.health, run.stats.attack), (418, 23));
    run.follow("D4 R8 U5 D5 L6 U5 D5 R2 D5 U5 R2 D5 U5 L6 U5");
    assert_eq!(run.hero, loc(8, 0, 9));
    assert_eq!(
        (
            run.stats.health,
            run.stats.attack,
            run.stats.gold,
            run.stats.yellow_keys
        ),
        (1202, 26, 79, 1)
    );

    run.follow("R U R3 D R D2 L3 R4 D4 R4");
    run.follow("D3 L3 U L D R4 U3");
    assert_eq!(run.hero, loc(8, 10, 3));
    assert_eq!(
        (run.stats.health, run.stats.yellow_keys, run.stats.blue_keys),
        (1172, 2, 1)
    );
    run.follow("L U3");
    assert!(matches!(
        run.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 336, .. },
            opened_gate: None,
            ..
        }
    ));
    run.step(Right);
    let before = run.hero;
    assert!(matches!(
        run.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert_eq!(run.hero, before);
    assert!(matches!(run.step(Right), ActionResult::Fought {
        outcome: CombatOutcome::PlayerWins { hp_lost: 336, .. }, opened_gate: Some(GateOpening::One(site)), ..
    } if site == loc(8, 9, 7)));
    assert!(!gate_present(&run));
    run.follow("L U2");
    assert!(matches!(
        run.step(Up),
        ActionResult::PickedUp {
            item: ItemKind::RedKey,
            ..
        }
    ));
    assert_eq!(run.hero, loc(8, 9, 9));
    assert_eq!((run.stats.health, run.stats.red_keys), (500, 1));
    run
}

pub(super) fn after_red_key_supplies() -> Run {
    let mut run = after_red_key();
    run.follow("D L R2 U2 L2");
    assert_eq!(run.hero, loc(8, 8, 10));
    assert_eq!(
        (
            run.stats.health,
            run.stats.gold,
            run.stats.yellow_keys,
            run.stats.blue_keys,
            run.stats.red_keys
        ),
        (1200, 130, 3, 1, 1)
    );

    run
}

#[test]
fn ordinary_play_collects_the_guarded_red_key_and_keeps_it_on_revisits() {
    let mut run = after_red_key_supplies();
    // Re-enter through a real floor link: no replay of the gate or key.
    run.hero = loc(8, 5, 9);
    run.step(Up);
    assert_eq!(run.hero, loc(9, 5, 9));
    run.step(Up);
    assert_eq!(run.hero, loc(8, 5, 9));
    for at in [[8, 6], [10, 6], [9, 7], [9, 9]] {
        assert!(run.tower.floor(8).get(at.into()).is_none());
    }
    let before = run.stats;
    run.hero = loc(8, 9, 8);
    assert!(matches!(run.step(Up), ActionResult::Moved { .. }));
    assert_eq!(run.stats, before);
}

#[test]
fn only_wins_against_both_authored_guards_count_in_either_order() {
    for (first, second) in [(Left, Right), (Right, Left)] {
        let mut run = Run::new();
        let center = loc(8, 9, 6);
        run.hero = center;
        run.stats.attack = 22;
        assert!(matches!(
            run.step(first),
            ActionResult::Fought {
                outcome: CombatOutcome::Impossible,
                opened_gate: None,
                ..
            }
        ));
        run.stats.attack = 26;
        run.stats.defense = 20;
        run.stats.health = 336;
        assert!(matches!(
            run.step(second),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerDies { .. },
                opened_gate: None,
                ..
            }
        ));
        assert!(gate_present(&run));

        run.stats.health = 1200;
        let second_pos = center.at.step(second);
        let real_guard = *run.tower.floor(8).get(second_pos).unwrap();

        // Same enemy and coordinates on another floor do not belong to this room.
        run.hero = loc(7, 9, 6);
        run.tower.set(
            Location {
                floor: 7,
                at: second_pos,
            },
            real_guard,
        );
        assert!(matches!(
            run.step(second),
            ActionResult::Fought {
                opened_gate: None,
                ..
            }
        ));

        // A different enemy on a guard's tile is not the named guard either.
        let wrong_enemy = *run.tower.floor(1).get(TilePos::new(2, 10)).unwrap();
        let second_site = Location {
            floor: 8,
            at: second_pos,
        };
        run.tower.set(second_site, wrong_enemy);
        run.hero = center;
        assert!(matches!(
            run.step(second),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { .. },
                opened_gate: None,
                ..
            }
        ));
        run.hero = center;
        assert!(matches!(
            run.step(first),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { .. },
                opened_gate: None,
                ..
            }
        ));
        assert!(
            gate_present(&run),
            "merely empty guard tiles must not count"
        );

        run.tower.set(second_site, real_guard);
        run.hero = center;
        assert!(
            matches!(run.step(second), ActionResult::Fought { opened_gate: Some(GateOpening::One(site)), .. } if site == loc(8, 9, 7))
        );
        assert!(!gate_present(&run));
    }
}

#[test]
fn gate_data_rejects_duplicate_or_mismatched_guards_and_wrong_door() {
    let tower = Tower::bundled().unwrap();
    for (door, guards) in [
        ("[9,7]", "[[8,6],[8,6]]"),
        ("[9,7]", "[[8,6],[9,6]]"),
        ("[9,7]", "[]"),
        ("[9,9]", "[[8,6],[10,6]]"),
    ] {
        let positions: Vec<TilePos> = serde_json::from_str(guards).unwrap();
        let roster: Vec<_> = positions
            .iter()
            .map(|at| serde_json::json!({"at":at,"enemy_id":7}))
            .collect();
        let raw = format!(
            r#"{{"door":{{"floor":8,"at":{door}}},"guards":{}}}"#,
            serde_json::json!(roster)
        );
        let gate: GuardGate = serde_json::from_str(&raw).unwrap();
        assert!(gate.validate(&tower.floors).is_err());
    }
}
