//! Two purchases buy peace; the same source Knight also allows an earned crossing.
use super::{
    checkpoints::restore,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    west_defense_cache::mouth,
    *,
};
use crate::game::{
    CombatOutcome,
    action::step_with_melee,
    melee::Ending,
    stats::MAX_SAVED_STAT,
    wizard::west_attack::{self, GATE, GEMS, KNIGHT},
};
use serde_json::json;

fn approach(top: bool) -> Run {
    let mut r = mouth();
    r.follow(if top { "U4 R2" } else { "U2 R2" });
    assert_eq!(r.hero, loc(45, 2, if top { 8 } else { 6 }));
    restore(&mut r);
    r
}

fn fight(r: &mut Run, top: bool) {
    // This F1-derived route has one fewer +3 defense gem than the GUI receipts.
    let (d, hits, loss, attack, defense) = if top {
        (Down, 9, 704, 248, 254)
    } else {
        (Up, 11, 865, 242, 257)
    };
    let s = r.stats;
    assert_eq!((s.attack, s.defense), (attack, defense));
    let mut want = save(r);
    let mut shown = false;
    let result = step_with_melee(
        &mut r.tower,
        &mut r.stats,
        &mut r.hero,
        d,
        TurnRules::STANDARD,
        |p, end| {
            shown = true;
            assert!(matches!(end, Ending::Field));
            assert_eq!((p.initial_hp(), p.len()), ((s.health, 180), hits));
            for i in 0..hits {
                let beat = p.strike(i).unwrap();
                assert_eq!(beat.hero_attacks, i % 2 == 0);
                let damage = if i % 2 == 1 {
                    430 - defense
                } else {
                    (attack - 210).min(180 - (i / 2) as i32 * (attack - 210))
                };
                assert_eq!(beat.damage, damage);
            }
        },
    );
    assert!(
        shown
            && matches!(result,ActionResult::Fought{at,outcome:CombatOutcome::PlayerWins{hp_lost,gold_gained:120},opened_gate:None,dialogue:None} if at==KNIGHT.at && hp_lost==loss)
    );
    want["hero"] = json!(KNIGHT);
    want["stats"]["health"] = json!(s.health - loss);
    want["stats"]["gold"] = json!(s.gold + 120);
    append(&mut want, KNIGHT, "empty");
    assert_eq!(save(r), want);
    restore(r);
}

#[test]
fn fight_from_below_then_leave_with_zero_one_or_two_attack_gems_and_an_unspent_blue() {
    let mut r = approach(false);
    let s = r.stats;
    fight(&mut r, false);
    let victory = save(&r);
    // Revisiting the Knight in either direction gives no money, HP loss, key or loot.
    r.follow("U D D U");
    assert_eq!(save(&r), victory);
    for (steps, retreat, n) in [
        ("", "D L2 D2 R5 U6 L5", 0),
        ("U L", "R D2 L2 D2 R5 U6 L5", 1),
        ("U L2", "R2 D2 L2 D2 R5 U6 L5", 2),
    ] {
        let mut r = load(victory.clone()).unwrap();
        r.follow(steps);
        restore(&mut r);
        assert_eq!(
            r.tower.floor(45).get(GATE.at),
            Some(&Tile::Door(DoorColor::Blue))
        );
        assert_eq!(r.tower.floor(45).get(GEMS[0].at).is_none(), n == 2);
        assert_eq!(r.tower.floor(45).get(GEMS[1].at).is_none(), n >= 1);
        r.follow(retreat);
        assert_eq!(
            (r.hero, r.stats),
            (
                loc(43, 0, 1),
                PlayerStats {
                    health: s.health - 965,
                    gold: s.gold + 120,
                    attack: s.attack + 3 * n,
                    ..s
                }
            )
        );
        restore(&mut r);
    }
    let mut r = load(victory).unwrap();
    r.follow("U L2");
    assert!(
        matches!(r.step(Down),ActionResult::OpenedDoor{color:DoorColor::Blue,at} if at==GATE.at)
    );
    restore(&mut r);
    r.follow("D3 R5 U6 L5");
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(43, 0, 1),
            PlayerStats {
                health: s.health - 965,
                blue_keys: s.blue_keys - 1,
                attack: s.attack + 6,
                gold: s.gold + 120,
                ..s
            }
        )
    );
    restore(&mut r);
}

#[test]
fn fight_from_already_paid_top_does_not_collect_lower_gem_or_pay_again() {
    let mut r = approach(true);
    let s = r.stats;
    fight(&mut r, true);
    assert_eq!(
        r.tower.floor(45).get([1, 6].into()),
        Some(&Tile::Item(ItemKind::DefenseGem(3)))
    );
    r.follow("U L2 D4 R5 U6 L5");
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(43, 0, 1),
            PlayerStats {
                health: s.health - 804,
                gold: s.gold + 120,
                ..s
            }
        )
    );
    restore(&mut r);
}

#[test]
fn lethal_armor_return_reserve_and_coin_aware_gold_limit_are_transactional() {
    let r = approach(false);
    let real = save(&r);
    for (a, h, expected) in [(210, 9999, 0), (242, 773, 1), (242, 950, 2)] {
        let mut r = load(real.clone()).unwrap();
        // Isolated boundaries use the native south route's D260.
        r.stats.defense = 260;
        r.stats.attack = a;
        r.stats.health = h;
        let before = save(&r);
        let result = step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            Up,
            TurnRules::STANDARD,
            |_, _| panic!("refusal has no playback"),
        );
        assert!(
            match expected {
                0 => matches!(
                    result,
                    ActionResult::Fought {
                        outcome: CombatOutcome::Impossible,
                        ..
                    }
                ),
                1 => matches!(
                    result,
                    ActionResult::Fought {
                        outcome: CombatOutcome::PlayerDies { hp_needed: 78 },
                        ..
                    }
                ),
                _ => matches!(result, ActionResult::WizardRefused { hp_needed: 1 }),
            },
            "{result:?}"
        );
        assert_eq!(save(&r), before);
    }
    let mut r = load(real.clone()).unwrap();
    r.stats.attack = 211;
    r.stats.defense = 430;
    r.stats.health = 101;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 0, .. },
            ..
        }
    ));
    for coin in [false, true] {
        let mut r = load(real.clone()).unwrap();
        r.stats.defense = 260;
        r.stats.has_lucky_coin = coin;
        r.stats.health = 951;
        let g = if coin { 240 } else { 120 };
        r.stats.gold = MAX_SAVED_STAT - g + 1;
        let before = save(&r);
        assert!(matches!(r.step(Up), ActionResult::CombatRewardLimit));
        assert_eq!(save(&r), before);
        r.stats.gold -= 1;
        assert!(
            matches!(r.step(Up),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{hp_lost:850,gold_gained},..} if gold_gained==g)
        );
        assert_eq!((r.stats.health, r.stats.gold), (101, MAX_SAVED_STAT));
        r.follow("D L2 D2 R5 U6 L5");
        assert_eq!((r.hero, r.stats.health), (loc(43, 0, 1), 1));
    }
}

#[test]
fn reload_needs_grounded_faces_true_payments_and_the_right_era() {
    let mut r = approach(false);
    let lower = save(&r);
    r.step(Up);
    let dead = save(&r);
    for v in ["tower-f01-f50-v38", "tower-f01-f50-v37"] {
        let mut old = dead.clone();
        old["content"] = json!(v);
        old["hero"] = json!(loc(43, 0, 1));
        assert!(load(old).is_err());
        let mut old = lower.clone();
        old["content"] = json!(v);
        old["hero"] = json!(KNIGHT);
        assert!(load(old).is_err());
    }
    for (site, wallet) in [(loc(45, 0, 5), "blue_keys"), (loc(45, 3, 4), "yellow_keys")] {
        let mut bad = dead.clone();
        drop_delta(&mut bad, site);
        bad["stats"][wallet] = json!(bad["stats"][wallet].as_i64().unwrap() + 1);
        bad["hero"] = json!(loc(43, 0, 1));
        assert!(load(bad).is_err());
    }
    let mut no_face = dead.clone();
    drop_delta(&mut no_face, loc(45, 1, 6));
    no_face["stats"]["defense"] = json!(r.stats.defense - 3);
    no_face["hero"] = json!(loc(43, 0, 1));
    assert!(load(no_face).is_err());
    let mut west_only = dead.clone();
    append(&mut west_only, GEMS[0], "empty");
    west_only["stats"]["attack"] = json!(r.stats.attack + 3);
    assert!(load(west_only).is_err());
    for site in [loc(45, 2, 5), loc(45, 3, 1), loc(45, 4, 0), loc(45, 4, 2)] {
        let mut bad = dead.clone();
        if site == west_attack::LOWER_KNIGHT {
            bad["content"] = json!("tower-f01-f50-v43");
        }
        append(&mut bad, site, "empty");
        assert!(load(bad).is_err(), "{site:?}");
    }
}

#[test]
fn only_pre_fight_reachable_attack_gems_can_pay_for_piercing_the_knight() {
    // Local witness boundary independent of any older fight elsewhere on the same route.
    for (paid, claimed, stop) in [
        (false, [false, true], 213),
        (false, [true, true], 216),
        (true, [false, true], 213),
        (true, [true, true], 210),
    ] {
        for (a, accepted) in [(stop, false), (stop + 1, true)] {
            let mut r = approach(false);
            let takes = |s: Location| {
                s == KNIGHT
                    || (paid && s == GATE)
                    || GEMS.iter().zip(claimed).any(|(&p, c)| c && p == s)
            };
            assert_eq!(
                west_attack::restore(&mut r.tower, takes, a).is_ok(),
                accepted,
                "paid={paid}, gems={claimed:?}, atk={a}"
            );
        }
    }
}

#[test]
fn assist_cannot_start_the_fight_collect_in_reverse_or_pay_the_reverse_face() {
    for (top, dir) in [(false, Up), (true, Down)] {
        let mut r = approach(top);
        let old = save(&r);
        for rules in [
            TurnRules {
                invulnerable: true,
                ..TurnRules::STANDARD
            },
            TurnRules {
                no_clip: true,
                ..TurnRules::STANDARD
            },
        ] {
            assert!(matches!(r.step_with(dir, rules), ActionResult::Bumped));
            assert_eq!(save(&r), old);
        }
    }
    let mut r = approach(false);
    r.follow("U2");
    for dir in [Left, Left, Down] {
        let old = save(&r);
        for rules in [
            TurnRules {
                invulnerable: true,
                ..TurnRules::STANDARD
            },
            TurnRules {
                no_clip: true,
                ..TurnRules::STANDARD
            },
        ] {
            assert!(matches!(r.step_with(dir, rules), ActionResult::Bumped));
            assert_eq!(save(&r), old);
        }
        r.step(dir);
    }
    restore(&mut r);
}
