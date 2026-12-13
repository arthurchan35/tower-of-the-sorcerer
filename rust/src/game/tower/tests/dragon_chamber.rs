//! Use the real F34 approach and cleared progression. The boosted stats in
//! these deterministic boundary tests model builds, not a campaign playtest.
use super::{
    guard_cache::floor34_slot,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{CombatOutcome, dragon::*, late_thief};
use serde_json::json;

fn mouth() -> Run {
    let mut r = load(floor34_slot()).unwrap();
    r.follow("D U2");
    assert_eq!(r.hero, MOUTH);
    r
}

#[test]
fn all_three_south_faces_resolve_one_actual_enemy_and_never_take_a_reward() {
    for col in 4..=6 {
        let mut r = mouth();
        r.follow(match col {
            4 => "L",
            5 => "",
            _ => "R",
        });
        r.stats.attack = 400;
        r.stats.defense = 450;
        r.stats.health = 1350;
        let gold = r.stats.gold;
        // No Dagger: ten hits, nine counters of 150.
        assert!(matches!(
            r.step(Up),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
                opened_gate: None,
                ..
            }
        ));
        assert_eq!((r.hero, r.stats.gold), (loc(35, col, 3), gold));
        r.stats.health += 1;
        assert!(matches!(r.step(Up), ActionResult::Fought {
            at, outcome: CombatOutcome::PlayerWins {hp_lost:1350, gold_gained:800},
            opened_gate:Some(gate @ GateOpening::Dragon), ..
        } if at==CENTER.at && gate.cells()==CHANGES));
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (loc(35, col, 4), 1, gold + 800)
        );
        assert!(!r.stats.has_freeze_charm);
        assert!(r.tower.floor(35).get(SEAL.at).is_none());
        assert!(
            PRIZES
                .iter()
                .all(|(s, k)| r.tower.floor(35).get(s.at) == Some(&Tile::Item(*k)))
        );
        let snapshot = save(&r);
        assert_eq!(snapshot["dragon"], json!({"claimed":0}));
        assert_eq!(save(&load(snapshot.clone()).unwrap()), snapshot);
    }
}

#[test]
fn separately_claim_every_prize_and_ascend_without_the_undug_thiefs_tunnel() {
    let mut r = mouth();
    r.stats.attack = 400;
    r.stats.defense = 600;
    r.step(Up);
    let gold = r.stats.gold;
    let hp = r.stats.health;
    for (route, mask, extra) in [("U", 1, 0), ("U", 5, 500), ("L", 7, 1000), ("R2", 15, 1500)] {
        r.follow(route);
        let snapshot = save(&r);
        assert_eq!(snapshot["dragon"], json!({"claimed":mask}));
        assert_eq!(snapshot["stats"]["has_freeze_charm"], true);
        assert_eq!((r.stats.gold, r.stats.health), (gold, hp + extra));
        assert!(
            snapshot["cells"]
                .as_array()
                .unwrap()
                .iter()
                .all(|d| !owns(serde_json::from_value(d["site"].clone()).unwrap()))
        );
        r = load(snapshot).unwrap();
    }
    r.follow("L U4 R5");
    assert_eq!(r.hero, loc(36, 10, 9));
    assert_eq!(
        r.tower.floor(35).get(late_thief::WALL.at),
        Some(&Tile::Blocker(Blocker::ThiefWall))
    );
    r = load(save(&r)).unwrap();
    r.follow("U L4 D10");
    assert_eq!(r.hero, loc(34, 5, 1));
    let result = load(save(&r)).unwrap();
    assert_eq!((result.stats.health, result.stats.gold), (hp + 1500, gold));
    // An early southern contact can later visit the new north exit; F15's
    // separate Bomb cannot remove this Explosionproof enemy on a fresh board.
    let mut unbeaten = mouth();
    unbeaten.stats.has_bomb = true;
    assert!(!crate::game::wizard::high::use_bomb(
        &mut unbeaten.tower,
        &mut unbeaten.stats,
        unbeaten.hero
    ));
    assert!(unbeaten.stats.has_bomb && live(&unbeaten.tower).is_some());
}

#[test]
fn save_projection_owns_the_entire_body_gate_and_four_bits_only() {
    let mut first_floor = save(&Run::new());
    first_floor["stats"]["attack"] = json!(400);
    first_floor["dragon"] = json!({"claimed":0});
    assert!(load(first_floor).is_err());
    let mut r = mouth();
    let original = save(&r);
    for era in ["tower-f01-f49-v15", "tower-f01-f49-v16"] {
        let mut old = original.clone();
        old["content"] = json!(era);
        assert!(load(old.clone()).is_ok());
        old["dragon"] = json!({"claimed":0});
        assert!(load(old).is_err());
    }
    for s in [CENTER, SEAL, loc(35, 4, 4), loc(35, 4, 6)] {
        let mut bad = original.clone();
        append(&mut bad, s, "empty");
        assert!(load(bad).is_err());
        let mut pose = original.clone();
        pose["hero"] = json!(s);
        assert!(load(pose).is_err());
    }
    r.stats.attack = 400;
    r.stats.defense = 600;
    r.step(Up);
    let won = save(&r);
    for (claimed, freeze, atk) in [
        (16, false, 400),
        (0, true, 400),
        (1, false, 400),
        (0, false, 250),
    ] {
        let mut bad = won.clone();
        bad["dragon"] = json!({"claimed":claimed});
        bad["stats"]["has_freeze_charm"] = json!(freeze);
        bad["stats"]["attack"] = json!(atk);
        assert!(load(bad).is_err());
    }
    // Unclaimed potions still divide the top of the chamber from the
    // southern victory tile. A forged win is not an extra northern root.
    let mut north = won;
    north["hero"] = json!(loc(35, 5, 9));
    assert!(load(north).is_err());
}

#[test]
fn dagger_only_doubles_penetration_and_exact_developer_refusal_pays_nothing() {
    let mut r = mouth();
    r.stats.attack = 400;
    r.stats.defense = 450;
    r.stats.health = 600;
    r.stats.has_dragon_dagger = true;
    let toggled = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let before = (r.stats, r.hero);
    assert!(matches!(
        r.step_with(Up, toggled),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
            ..
        }
    ));
    assert_eq!((r.stats, r.hero), before);
    for (x, y, d) in [(3, 5, Right), (7, 5, Left), (5, 7, Down)] {
        r.hero = loc(35, x, y);
        assert!(matches!(
            r.step_with(d, toggled),
            ActionResult::BlockedBy {
                blocker: Blocker::DragonBody
            }
        ));
        assert_eq!(r.stats, before.0);
    }
    r.stats.health = 601;
    r.hero = MOUTH;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 600,
                gold_gained: 800
            },
            ..
        }
    ));
    assert_eq!(r.stats.health, 1);
}

#[test]
fn reward_caps_are_atomic_and_the_exact_limit_is_still_collectible() {
    use crate::game::stats::MAX_SAVED_STAT as MAX;
    let mut r = mouth();
    r.stats.attack = 400;
    r.stats.defense = 600;
    r.stats.gold = MAX - 799;
    let before = (r.hero, r.stats);
    assert!(matches!(r.step(Up), ActionResult::DragonRewardLimit));
    assert_eq!((r.hero, r.stats), before);
    assert!(live(&r.tower).is_some());
    r.stats.gold -= 1;
    r.step(Up);
    assert_eq!(r.stats.gold, MAX);
    r.step(Up); // Freeze is separate and carries no HP.
    r.stats.health = MAX - 499;
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::DragonRewardLimit));
    assert_eq!(save(&r), before);
    r.stats.health -= 1;
    r.step(Up);
    assert_eq!((r.stats.health, r.stats.gold), (MAX, MAX));
    assert_eq!(save(&r)["dragon"], json!({"claimed":5}));
}

mod playback;
