use super::*;
use crate::game::CombatOutcome;
#[test]
fn rejected_or_bypassed_guard_contacts_do_not_publish_a_transcript() {
    let start = loc(8, 9, 6);
    let stats = PlayerStats {
        health: 1172,
        attack: 26,
        defense: 20,
        ..Default::default()
    };
    for (p, rules, expected) in [
        (
            PlayerStats {
                attack: 22,
                ..stats
            },
            TurnRules::STANDARD,
            "impossible",
        ),
        (
            PlayerStats {
                health: 336,
                ..stats
            },
            TurnRules::STANDARD,
            "lethal",
        ),
        (
            PlayerStats {
                gold: 1_000_000,
                has_lucky_coin: true,
                ..stats
            },
            TurnRules::STANDARD,
            "cap",
        ),
        (
            stats,
            TurnRules {
                invulnerable: true,
                no_clip: false,
            },
            "won",
        ),
        (
            stats,
            TurnRules {
                invulnerable: false,
                no_clip: true,
            },
            "won",
        ),
    ] {
        let mut r = Run::new();
        r.hero = start;
        r.stats = p;
        let result = crate::game::action::step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Left,
            rules,
            |_, _| panic!("{expected} emitted a transcript"),
        );
        match expected {
            "impossible" => assert!(matches!(
                result,
                ActionResult::Fought {
                    outcome: CombatOutcome::Impossible,
                    ..
                }
            )),
            "lethal" => assert!(matches!(
                result,
                ActionResult::Fought {
                    outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
                    ..
                }
            )),
            "cap" => assert!(matches!(result, ActionResult::CombatRewardLimit)),
            "won" => assert!(matches!(
                result,
                ActionResult::Fought {
                    outcome: CombatOutcome::PlayerWins { .. },
                    ..
                }
            )),
            _ => unreachable!(),
        }
        if expected != "won" {
            assert_eq!(r.hero, start);
            assert_eq!(r.stats, p);
            assert!(r.tower.floor(8).get([8, 6].into()).is_some());
        }
    }
}

#[test]
fn post_contact_magic_never_impersonates_a_physical_strike() {
    // Put a weak ordinary target on each real ward to exercise the two
    // different accepted-result paths without changing the authored map.
    for (floor, y) in [(41, 7), (46, 2)] {
        let mut r = Run::new();
        let x = if floor == 41 { 5 } else { 10 };
        r.hero = loc(floor, x, y + 1);
        let weak = r
            .tower
            .floor(1)
            .iter()
            .find_map(|(_, tile)| match tile {
                Tile::Enemy(foe) if foe.id == 1 => Some(*tile),
                _ => None,
            })
            .expect("ordinary slime");
        let Tile::Enemy(foe) = &weak else {
            unreachable!()
        };
        let gold = foe.stats.gold;
        r.tower.set(loc(floor, x, y), weak);
        let result = crate::game::action::step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Down,
            TurnRules::STANDARD,
            |_, _| panic!("warded fight published ordinary melee"),
        );
        assert_eq!(r.stats.gold, gold);
        assert_eq!(r.hero, loc(floor, x, y));
        if floor == 41 {
            assert!(matches!(result, ActionResult::GuardPulse { hp_lost: 500 }));
        } else {
            assert!(matches!(
                result,
                ActionResult::Fought {
                    outcome: CombatOutcome::PlayerWins { hp_lost: 100, .. },
                    ..
                }
            ));
        }
    }
}
