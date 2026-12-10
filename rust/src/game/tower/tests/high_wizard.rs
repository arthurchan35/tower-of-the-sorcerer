//! Ordinary replay from the F37 cache (with or without the Bomb), plus
//! deliberately varied inputs only for exact boundaries and invalid saves.
use super::checkpoints::restore;
use super::east_approach::{CacheRoute, entrance};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, Shield, pickaxe_cache, wizard::high};
use serde_json::{Value, json};

fn key(route: CacheRoute) -> Run {
    let mut r = entrance(route);
    r.follow("L2 U3 R3 U2 L3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(47, 7, 5), 1004, 3)
    );
    let mut v4 = save(&r);
    v4["content"] = json!("tower-f01-f47-v4");
    load(v4).unwrap()
}

fn bomb(r: &mut Run) -> bool {
    high::use_bomb(&mut r.tower, &mut r.stats, r.hero)
}

#[test]
fn earned_bomb_removes_only_the_pinned_high_without_reward_and_the_spur_pays_once() {
    let mut r = key(CacheRoute::CarryBomb);
    let safe = save(&r);
    assert!(!bomb(&mut r));
    assert_eq!(save(&r), safe);
    r.follow("U2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (high::GATE, 904, 2)
    );
    restore(&mut r);
    assert!(
        matches!(r.step(Up), ActionResult::WizardRetreated { hp_lost: 200, changes }
        if changes == [high::ANCHOR, high::PIN])
    );
    assert_eq!((r.hero, r.stats.health), (high::APPROACH, 704));
    assert!(r.tower.floor(47).get(high::ANCHOR.at).is_none());
    assert!(
        matches!(r.tower.floor(47).get(high::PIN.at), Some(Tile::Enemy(e)) if e.id == high::ID)
    );
    restore(&mut r);
    assert!(!bomb(&mut r), "not cardinally adjacent yet");
    r.follow("U");
    assert_eq!((r.hero, r.stats.health), (high::ANCHOR, 504));
    let ready = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 1099 },
            ..
        }
    ));
    assert_eq!(save(&r), ready);
    // A Bomb is not combat victory, even if a different route brought the Coin.
    let mut coin_probe = load(ready.clone()).unwrap();
    coin_probe.stats.has_lucky_coin = true;
    let purse = coin_probe.stats.gold;
    assert!(bomb(&mut coin_probe));
    assert_eq!(coin_probe.stats.gold, purse);
    assert!(bomb(&mut r));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.has_bomb),
        (high::ANCHOR, 504, 859, false)
    );
    assert!(r.tower.floor(47).get(high::PIN.at).is_none());
    assert!(matches!(
        r.tower.floor(47).get([8, 8].into()),
        Some(Tile::Blocker(Blocker::DormantEnemy(28)))
    ));
    restore(&mut r);
    let spent = save(&r);
    assert_eq!(spent["bomb_use"], "f47_east_high");
    assert!(!bomb(&mut r));
    assert_eq!(save(&r), spent);
    r.follow("U"); // Only now can the hero stand at the pin.
    assert_eq!(r.hero, high::PIN);
    r.follow("R3 D2");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(47, 10, 8), 504, 205, 859, 4, 1)
    );
    restore(&mut r);
    r.follow("L");
    assert!(matches!(
        r.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantEnemy(28)
        }
    ));
    r.follow("R U2 L3 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(45, 9, 10), 204, 4)
    );
    restore(&mut r);
}

#[test]
fn unclaimed_bomb_is_not_a_requirement_for_the_encounter_or_escape() {
    let mut r = key(CacheRoute::LeaveBomb);
    assert_eq!(
        r.tower.floor(37).get(pickaxe_cache::BOMB.at),
        Some(&Tile::Item(ItemKind::Bomb))
    );
    assert!(!r.stats.has_bomb);
    r.follow("U4");
    let ready = save(&r);
    assert_eq!((r.hero, r.stats.health), (high::ANCHOR, 504));
    assert!(!bomb(&mut r));
    assert_eq!(save(&r), ready);
    restore(&mut r);
    r.follow("D4 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 204));
    assert!(save(&r).get("bomb_use").is_none());
}

#[test]
fn all_three_north_refusals_keep_the_key_wizard_pose_and_real_retreat() {
    for (laps, climb, at, hp, end) in [
        (7, "U", loc(47, 7, 6), 204, 104),
        (5, "U2", high::GATE, 404, 204),
        (3, "U3", high::APPROACH, 404, 204),
    ] {
        let mut r = key(CacheRoute::CarryBomb);
        for _ in 0..laps {
            r.follow("U D");
        }
        r.follow(climb);
        assert_eq!((r.hero, r.stats.health), (at, hp));
        restore(&mut r);
        let before = save(&r);
        assert!(matches!(
            r.step(Up),
            ActionResult::WizardRefused { hp_needed: 97 }
        ));
        assert_eq!(save(&r), before);
        r.walk(Down, (at.at.row - 5) as usize);
        r.follow("R3 D2 L3 D3 R3");
        assert_eq!((r.hero, r.stats.health), (loc(46, 10, 1), end));
        restore(&mut r);
    }
}

#[test]
fn direct_melee_has_an_exact_escape_threshold_and_retains_the_bomb() {
    let mut r = key(CacheRoute::CarryBomb);
    r.follow("U4");
    // At this attack/defense the normal fight costs 1,602 HP. This test
    // isolates that exact threshold; the ordinary route above cannot pay.
    r.stats.health = 1902;
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health += 1;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 90,
                hp_lost: 1602
            },
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.has_bomb),
        (high::PIN, 301, 949, true)
    );
    restore(&mut r);
    assert!(save(&r).get("bomb_use").is_none());
    r.follow("D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
}

#[test]
fn shield_suppresses_the_spell_and_the_shift_but_not_normal_melee() {
    let mut r = key(CacheRoute::CarryBomb);
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.health = 1603;
    r.follow("U3");
    assert_eq!((r.hero, r.stats.health), (high::APPROACH, 1603));
    assert!(r.tower.floor(47).get(high::PIN.at).is_none());
    assert!(!bomb(&mut r));
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 90,
                hp_lost: 1602
            },
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.has_bomb),
        (high::ANCHOR, 1, true)
    );
}

fn remove(v: &mut Value, site: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn staging_authenticates_both_poses_gate_bomb_origin_and_revision() {
    let mut r = key(CacheRoute::CarryBomb);
    r.follow("U2");
    let paid = save(&r);
    let mut bad = paid.clone();
    bad["hero"] = json!(high::APPROACH);
    assert!(
        load(bad).is_err(),
        "without immunity an arrival here must shift the High"
    );
    r.follow("U");
    let shifted = save(&r);
    let mut bad = shifted.clone();
    bad["stats"]["health"] = json!(300);
    assert!(
        load(bad).is_err(),
        "upper approach still needs both local wards and F46"
    );
    let mut bad = shifted.clone();
    remove(&mut bad, high::ANCHOR);
    assert!(load(bad).is_err(), "duplicate wizard");
    let mut bad = shifted.clone();
    remove(&mut bad, high::GATE);
    bad["stats"]["yellow_keys"] = json!(3);
    assert!(
        load(bad).is_err(),
        "shift behind a closed, financially balanced gate"
    );
    for (site, id) in [(high::PIN, 26), (loc(47, 8, 10), 27), (loc(46, 7, 10), 27)] {
        let mut bad = shifted.clone();
        remove(&mut bad, high::PIN);
        append(&mut bad, site, "empty");
        bad["cells"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|d| d["site"] == json!(site))
            .unwrap()["value"] = json!({"enemy":id});
        assert!(load(bad).is_err(), "forged target {site:?} / {id}");
    }
    let mut bad = shifted.clone();
    bad["bomb_use"] = json!("f47_east_high");
    bad["stats"]["has_bomb"] = json!(false);
    assert!(load(bad).is_err(), "recorded use but wizard is alive");
    r.follow("U");
    assert!(bomb(&mut r));
    r.follow("U R3 D2");
    let claimed = save(&r);
    let mut bad = claimed.clone();
    remove(&mut bad, pickaxe_cache::BOMB);
    assert!(load(bad).is_err(), "cannot use the still-buried Bomb");
    let mut bad = claimed.clone();
    bad["stats"]["has_bomb"] = json!(true);
    assert!(load(bad).is_err(), "Bomb cannot be held and spent");
    let mut bad = claimed.clone();
    bad.as_object_mut().unwrap().remove("bomb_use");
    assert!(load(bad).is_err(), "cannot erase spent history");
    for old_board in [paid, shifted, claimed] {
        let mut bad = old_board;
        bad["content"] = json!("tower-f01-f47-v4");
        bad["hero"] = json!(loc(46, 10, 1));
        assert!(
            load(bad).is_err(),
            "new changes remain v5 only after leaving F47"
        );
    }
}

#[test]
fn gate_and_pulses_check_exact_hp_without_a_bomb_or_assumed_loot() {
    let mut r = key(CacheRoute::LeaveBomb);
    r.follow("U");
    r.stats.yellow_keys = 0;
    // Zero keys is always reported as a locked door, regardless of HP.
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert!(r.tower.floor(47).get(high::GATE.at).is_some());
    r.stats.yellow_keys = 3;
    r.stats.health = 300;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(r.stats.yellow_keys, 3);
    r.stats.health = 301;
    assert!(matches!(r.step(Up), ActionResult::OpenedDoor { .. }));
    for (from, to) in [(high::GATE, high::APPROACH), (high::APPROACH, high::ANCHOR)] {
        assert_eq!(r.hero, from);
        r.stats.health = 500;
        let before = save(&r);
        assert!(matches!(
            r.step(Up),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!(save(&r), before);
        r.stats.health = 501;
        r.step(Up);
        assert_eq!((r.hero, r.stats.health), (to, 301));
    }
    r.follow("D4 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
}

#[cfg(feature = "dev-tools")]
#[test]
fn development_moves_pay_for_the_gate_and_magic_and_cannot_bomb_a_different_enemy() {
    let rules = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = key(CacheRoute::CarryBomb);
    assert!(!bomb(&mut r));
    r.step_with(Up, rules);
    r.step_with(Up, rules);
    assert_eq!(
        (r.hero, r.stats.yellow_keys, r.stats.health),
        (high::GATE, 2, 904)
    );
    assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::WizardRetreated { hp_lost: 200, .. }
    ));
    assert!(matches!(
        r.step_with(Right, rules),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantEnemy(28)
        }
    ));
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 90
            },
            ..
        }
    ));
    assert!(r.stats.has_bomb);
    assert!(!bomb(&mut r));
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
}
