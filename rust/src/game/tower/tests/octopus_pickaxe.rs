//! Replay the earlier Vampire-victory route back to F15. The thief bypass,
//! the Octopus victory, and stepping onto its tool are three independent events.
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, GateOpening,
    octopus::{CENTER, SEAL},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn ready() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::vampire_chapter::at_floor21();
            r.follow("U D9 U2 L5 U7 R U R4 L D6 R D3 U3 L U2 R U4");
            assert_eq!(r.hero, loc(15, 5, 9));
            let before = save(&r);
            assert!(matches!(
                r.step(Down),
                ActionResult::BlockedBy {
                    blocker: Blocker::MagicDoor
                }
            ));
            assert_eq!(save(&r), before);
            r.follow("R U R4 D3 L2 D7 L2 U L U3");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.defense,
                    r.stats.gold
                ),
                (loc(15, 5, 4), 1719, 84, 135, 569)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}

fn win(r: &mut Run) {
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 810,
                gold_gained: 100
            },
            opened_gate: Some(GateOpening::One(SEAL)),
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.has_pickaxe),
        (loc(15, 5, 5), 909, 669, false)
    );
    assert_eq!(
        r.tower.floor(15).get(CENTER.at),
        Some(&Tile::Item(ItemKind::Pickaxe))
    );
    assert!(r.tower.floor(15).get(SEAL.at).is_none());
}

#[test]
fn arm_victory_exposes_center_then_pickup_and_open_stair_survive_return_and_reload() {
    let mut r = ready();
    win(&mut r);
    let mut r = load(save(&r)).unwrap();
    assert!(!r.stats.has_pickaxe);
    r.follow("L U U R"); // Walk around the pending tool: neither arm nor seal awards it.
    assert_eq!(r.hero, loc(15, 5, 7));
    assert!(!r.stats.has_pickaxe);
    assert!(
        matches!(r.step(Down),ActionResult::PickedUp{item:ItemKind::Pickaxe,at} if at == CENTER.at)
    );
    assert!(r.stats.has_pickaxe);
    let mut r = load(save(&r)).unwrap();
    let final_stats = r.stats;
    r.follow("U4");
    assert_eq!(r.hero, loc(16, 5, 9));
    r.follow("U D3");
    assert_eq!((r.hero, r.stats), (CENTER, final_stats));
    assert!(matches!(r.step(Down), ActionResult::Moved { .. }));
    assert!(matches!(r.step(Up), ActionResult::Moved { .. }));
    assert_eq!(save(&load(save(&r)).unwrap()), save(&r));
}

#[test]
fn thresholds_and_flank_contact_use_one_real_combat_without_mutating_on_refusal() {
    let before = save(&ready());
    for (start, dir) in [
        (loc(15, 4, 4), Up),
        (loc(15, 5, 4), Up),
        (loc(15, 6, 4), Up),
    ] {
        let mut r = load(before.clone()).unwrap();
        r.hero = start;
        let reward_before = r.stats.gold;
        r.stats.attack = 20;
        let undamageable = save(&r);
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::Impossible,
                ..
            }
        ));
        assert_eq!(save(&r), undamageable);
        r.stats.attack = 84;
        r.stats.health = 810;
        let lethal = save(&r);
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
                ..
            }
        ));
        assert_eq!(save(&r), lethal);
        assert!(r.tower.floor(15).get(SEAL.at).is_some());
        r.stats.health = 811;
        assert!(matches!(
            r.step(dir),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { hp_lost: 810, .. },
                ..
            }
        ));
        assert_eq!(
            (r.hero.at, r.stats.health, r.stats.gold, r.stats.has_pickaxe),
            (start.at.step(dir), 1, reward_before + 100, false)
        );
        assert!(
            !r.tower
                .floor(15)
                .iter()
                .any(|(_, t)| matches!(t, Tile::Enemy(EnemyTile { id: 15, .. })))
        );
    }
}

#[test]
fn old_ring_footing_migrates_without_free_prize_and_new_slots_cannot_spawn_in_live_body() {
    let before = save(&ready());
    for col in 4..=6 {
        for row in 5..=7 {
            let site = loc(15, col, row);
            let mut slot = before.clone();
            slot["hero"] = json!(site);
            assert!(load(slot.clone()).is_err());
            slot["content"] = json!("tower-f01-f47-v2");
            assert!(
                load(slot.clone()).is_err(),
                "v2 already has the live footprint"
            );
            slot["content"] = json!("tower-f01-f47-v1");
            if site == CENTER {
                assert!(load(slot).is_err());
            } else {
                let r = load(slot).unwrap();
                assert_eq!(r.hero, loc(15, col, 4));
                assert!(!r.stats.has_pickaxe);
                assert_eq!(save(&r)["cells"], before["cells"]);
                assert_eq!(load(save(&r)).unwrap().hero, r.hero);
            }
        }
    }
}

#[test]
fn checkpoints_require_header_seal_defeated_enemy_and_matching_tool_state() {
    let base = save(&ready());
    for version in ["tower-f01-f47-v1", "tower-f01-f47-v2", checkpoint::CONTENT] {
        for center in [None, Some("pickaxe"), Some("empty")] {
            for opened in [false, true] {
                for held in [false, true] {
                    let mut slot = base.clone();
                    slot["content"] = version.into();
                    slot["stats"]["has_pickaxe"] = held.into();
                    if let Some(state) = center {
                        append(&mut slot, CENTER, state);
                    }
                    if opened {
                        append(&mut slot, SEAL, "empty");
                    }
                    let legal = match center {
                        None => !opened && !held,
                        Some(s) => {
                            version != "tower-f01-f47-v1" && opened && held == (s == "empty")
                        }
                    };
                    assert_eq!(
                        load(slot).is_ok(),
                        legal,
                        "{version} {center:?} {opened} {held}"
                    );
                }
            }
        }
    }
    let mut r = ready();
    win(&mut r);
    let mut corrupt = save(&r);
    corrupt["stats"]["attack"] = 20.into();
    assert!(load(corrupt).is_err());
    let mut pending_center = save(&r);
    pending_center["hero"] = json!(CENTER);
    assert!(load(pending_center).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_phasing_cannot_claim_the_seal_or_tool_and_invulnerability_still_needs_damage() {
    let mut r = ready();
    let phase = TurnRules {
        invulnerable: false,
        no_clip: true,
    };
    let both = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    r.hero = loc(15, 5, 9);
    assert!(matches!(
        r.step_with(Down, phase),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.hero = loc(15, 4, 9);
    assert!(matches!(r.step_with(Down, phase), ActionResult::Bumped));
    r.hero = loc(15, 5, 4);
    r.stats.health = 1;
    r.stats.attack = 20;
    let before = save(&r);
    assert!(matches!(
        r.step_with(Up, both),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), before);
    r.stats.attack = 84;
    assert!(matches!(
        r.step_with(Up, phase),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { .. },
            ..
        }
    ));
    assert!(matches!(
        r.step_with(Up, both),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 100
            },
            ..
        }
    ));
    assert!(!r.stats.has_pickaxe);
    assert!(matches!(
        r.step_with(Up, both),
        ActionResult::PickedUp {
            item: ItemKind::Pickaxe,
            ..
        }
    ));
    assert!(r.stats.has_pickaxe);
}

#[test]
fn only_an_unassisted_win_on_the_live_octopus_is_presented() {
    for (stats, rules) in [
        ((1719, 20), TurnRules::STANDARD), // No penetrating damage.
        ((810, 84), TurnRules::STANDARD),  // Exactly lethal.
        (
            (1719, 84),
            TurnRules {
                invulnerable: true,
                no_clip: false,
            },
        ),
        (
            (1719, 84),
            TurnRules {
                invulnerable: false,
                no_clip: true,
            },
        ),
    ] {
        let mut r = ready();
        (r.stats.health, r.stats.attack) = stats;
        let result = crate::game::action::step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Up,
            rules,
            |_, _| panic!("refused or assisted Octopus contact emitted a transcript"),
        );
        let ActionResult::Fought { outcome, .. } = result else {
            panic!("{result:?}");
        };
        assert_eq!(
            matches!(outcome, CombatOutcome::PlayerWins { .. }),
            rules.invulnerable || rules.no_clip
        );
    }
}
