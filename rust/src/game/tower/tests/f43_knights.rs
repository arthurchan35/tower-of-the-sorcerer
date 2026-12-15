//! Ordinary F42-rooted approaches, in both orders. Only tests explicitly
//! exercising refusal, a damaged slot or a resource boundary modify the state.
use super::{
    checkpoints::restore,
    jade_shield::entrance,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    CombatOutcome, Shield, action::step_with_melee, melee::Ending, stats::MAX_SAVED_STAT,
};
use serde_json::json;

const N: Location = super::super::f43_knights::KNIGHTS[0];
const E: Location = super::super::f43_knights::KNIGHTS[1];

fn north() -> Run {
    let mut r = entrance();
    r.follow("R U R4 D");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys
        ),
        (loc(43, 5, 9), 2133, 242, 251, 477, 2)
    );
    r
}

fn win(r: &mut Run, dir: Direction, target: Location) {
    let before = r.stats;
    let hit = before.attack - 210;
    let counter = 430 - before.defense;
    let mut transcript = None;
    let result = step_with_melee(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        dir,
        TurnRules::STANDARD,
        |p, end| {
            assert!(end == Ending::Field);
            transcript = Some(p)
        },
    );
    assert!(matches!(result,ActionResult::Fought {
        at, outcome:CombatOutcome::PlayerWins{hp_lost,gold_gained:120},opened_gate:None,dialogue:None,..}
        if at == target.at && hp_lost == 5 * counter));
    let plan = transcript.expect("ordinary per-strike presentation");
    assert_eq!((plan.initial_hp(), plan.len()), ((before.health, 180), 11));
    for i in 0..plan.len() {
        let b = plan.strike(i).unwrap();
        assert_eq!(
            (b.hero_attacks, b.damage),
            if i == 10 {
                (true, 180 - 5 * hit)
            } else if i % 2 == 0 {
                (true, hit)
            } else {
                (false, counter)
            }
        );
        assert_eq!(
            (b.hero_hp, b.foe_hp),
            (
                before.health - counter * i.div_ceil(2) as i32,
                (180 - hit * (1 + i / 2) as i32).max(0)
            )
        );
    }
    assert!(plan.strike(11).is_none());
    assert_eq!(
        (r.hero, r.stats),
        (
            target,
            PlayerStats {
                health: before.health - 5 * counter,
                gold: before.gold + 120,
                ..before
            }
        )
    );
    restore(r);
}

#[test]
fn north_fights_twice_but_only_the_separate_item_gives_jade() {
    let mut r = north();
    win(&mut r, Down, N);
    let mut partial = load(save(&r)).unwrap();
    partial.follow("U2 L4 D L U");
    assert_eq!((partial.hero, partial.stats.health), (loc(42, 0, 9), 1238));
    restore(&mut partial);
    r.follow("D");
    restore(&mut r);
    win(&mut r, Right, E);
    r.follow("R");
    assert_eq!((r.hero, r.stats.defense), (loc(43, 7, 7), 251));
    assert!(matches!(
        r.tower.floor(43).get([8, 7].into()),
        Some(Tile::Item(_))
    ));
    r.follow("R");
    restore(&mut r);
    assert_eq!(
        (
            r.stats.health,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.shield
        ),
        (343, 301, 717, 2, Some(Shield::JadeShield))
    );
    for x in [6, 7] {
        assert_eq!(
            r.tower.floor(43).get([x, 10].into()),
            Some(&Tile::Door(DoorColor::Yellow))
        );
    }
    assert!(matches!(r.tower.floor(43).get([8,10].into()),Some(Tile::Enemy(e)) if e.id==31));
    let mut guard = load(save(&r)).unwrap();
    guard.follow("U2");
    assert!(matches!(
        guard.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 100,
                ..
            },
            ..
        }
    ));
    assert_eq!((guard.hero, guard.stats.yellow_keys), (loc(43, 8, 10), 2));
    restore(&mut guard);
    r.follow("L3 U3 L4 D L U");
    assert_eq!((r.hero, r.stats.health), (loc(42, 0, 9), 343));
    restore(&mut r);
}

#[test]
fn old_paid_side_can_fight_east_first_without_collecting_the_shield() {
    let mut r = entrance();
    r.follow("R U R7 D2 L D");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(43, 7, 7), 1934, 577, 0)
    );
    win(&mut r, Left, E);
    let mut partial = load(save(&r)).unwrap();
    partial.follow("R U R U2 L7 D L U");
    assert_eq!((partial.hero, partial.stats.health), (loc(42, 0, 9), 1039));
    restore(&mut partial);
    r.follow("L");
    win(&mut r, Up, N);
    r.follow("U2 L4 D L U");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys
        ),
        (loc(42, 0, 9), 144, 251, 817, 0)
    );
    restore(&mut r);
}

#[test]
fn center_link_east_root_does_not_require_opening_the_three_northern_yellows() {
    let mut r = entrance();
    // Pay the center and shortcut, leave by the rim, fight its ordinary Guard
    // from the east and approach the shield berth without taking the shield.
    // Collect the old +500 center potion before paying the link.
    r.follow("D3 R2 D2 R4 U L R R4 U5 L2 D2 L D");
    assert_eq!(r.hero, loc(43, 7, 7));
    for x in [2, 6, 7] {
        assert_eq!(
            r.tower.floor(43).get([x, 10].into()),
            Some(&Tile::Door(DoorColor::Yellow))
        );
    }
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    assert_eq!(r.hero, E);
    restore(&mut r);
    // From this root alone the northern victory cannot precede the east one.
    let mut far = save(&r);
    drop_delta(&mut far, E);
    append(&mut far, N, "empty");
    far["hero"] = json!(loc(43, 7, 7));
    assert!(load(far).is_err());
    r.follow("L");
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    assert_eq!(r.hero, N);
    restore(&mut r);
}

#[test]
fn unearned_far_fight_wrong_cells_and_old_poses_never_stage() {
    let mut r = north();
    let before = save(&r);
    for pos in [N, loc(43, 5, 7), E] {
        let mut bad = before.clone();
        bad["hero"] = json!(pos);
        assert!(load(bad.clone()).is_err());
        bad["content"] = json!("tower-f01-f50-v40");
        assert!(load(bad).is_err());
    }
    let mut far = before.clone();
    append(&mut far, E, "empty");
    assert!(load(far).is_err());
    r.follow("D D R");
    let both = save(&r);
    for (p, refund) in [(loc(43, 2, 10), true), (loc(43, 4, 10), false)] {
        let mut missing = both.clone();
        drop_delta(&mut missing, p);
        missing["hero"] = json!(loc(43, 0, 9));
        if refund {
            missing["stats"]["yellow_keys"] = json!(3);
        }
        assert!(load(missing).is_err(), "{p:?}");
    }
    for (s, v) in [(loc(43, 5, 7), "empty"), (N, "empty"), (E, "up_stair")] {
        let mut bad = both.clone();
        if v != "empty" {
            drop_delta(&mut bad, s);
        }
        append(&mut bad, s, v);
        assert!(load(bad).is_err());
    }
    for tag in ["tower-f01-f50-v40", "tower-f01-f50-v39"] {
        let mut old = both.clone();
        old["hero"] = json!(loc(43, 0, 9));
        old["content"] = json!(tag);
        assert!(load(old).is_err());
    }
    let mut old = before.clone();
    old["content"] = json!("tower-f01-f50-v40");
    assert_eq!(save(&load(old).unwrap()), before);
    let mut minted = both.clone();
    minted["stats"]["yellow_keys"] = json!(3);
    assert!(load(minted).is_err());
    let mut no_damage = both;
    no_damage["stats"]["attack"] = json!(210);
    assert!(load(no_damage).is_err());
}

#[test]
fn impossible_exact_lethal_one_hp_and_both_gold_caps_preserve_real_costs() {
    let mut r = north();
    r.stats.attack = 210;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), before);
    // Explicit affordability fixture on the independently played 245/254 gear.
    r.stats.attack = 245;
    r.stats.defense = 254;
    r.stats.health = 880;
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 1 },
            ..
        }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 881;
    win(&mut r, Down, N);
    r.follow("U2 L4 D L U");
    assert_eq!((r.hero, r.stats.health), (loc(42, 0, 9), 1));
    restore(&mut r);
    for (coin, reward) in [(false, 120), (true, 240)] {
        // Focused reward boundary, not a historical Coin acquisition.
        let mut r = north();
        r.stats.has_lucky_coin = coin;
        r.stats.gold = MAX_SAVED_STAT - reward + 1;
        let from = r.hero;
        let stats = r.stats;
        assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
        assert_eq!((r.hero, r.stats), (from, stats));
        assert!(matches!(r.tower.floor(43).get(N.at), Some(Tile::Enemy(_))));
        r.stats.gold -= 1;
        assert!(
            matches!(r.step(Down),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{gold_gained,..},..} if gold_gained==reward)
        );
        assert_eq!(r.stats.gold, MAX_SAVED_STAT);
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn assisted_contact_or_a_phased_wall_cannot_earn_either_knight() {
    for (noclip, invin) in [(true, false), (false, true), (true, true)] {
        let mut r = north();
        let before = save(&r);
        let rules = TurnRules {
            no_clip: noclip,
            invulnerable: invin,
        };
        assert!(matches!(r.step_with(Down, rules), ActionResult::Bumped));
        assert_eq!(save(&r), before);
        r.follow("U R3 D2 L D");
        assert_eq!(r.hero, loc(43, 7, 7));
        let before = save(&r);
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert_eq!(save(&r), before);
    }
    let mut r = north();
    r.hero = loc(43, 6, 8);
    let before = r.stats;
    for dir in [Left, Down] {
        assert!(matches!(r.step(dir), ActionResult::Bumped));
    }
    assert_eq!((r.hero, r.stats), (loc(43, 6, 8), before));
}
