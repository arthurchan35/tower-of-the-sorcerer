//! Both tiers use ordinary keyed doors, melee and pickups. Check their shared
//! topology independently of the snapshot pose and of any unearned reward.
use super::{
    checkpoints::restore,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    west_defense_cache::mouth,
    *,
};
use crate::game::{
    CombatOutcome, Shield,
    action::step_with_melee,
    flyer,
    stats::MAX_SAVED_STAT,
    wizard::{
        self, WEST_DEFENSE_GATE,
        west_attack::{self, DEFENSE, GATE, GEMS, KNIGHT, LOWER_KNIGHT},
    },
};
use serde_json::json;

#[test]
fn lower_melee_runs_in_either_direction_without_spending_or_claiming_for_the_hero() {
    for inside in [false, true] {
        let mut r = mouth();
        r.follow(if inside { "U2 R2" } else { "R2" });
        let before = r.stats;
        let dir = if inside { Down } else { Up };
        let loss = 5 * (430 - before.defense);
        let mut shown = false;
        let result = step_with_melee(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            dir,
            TurnRules::STANDARD,
            |p, _| {
                assert_eq!((p.initial_hp(), p.len()), ((before.health, 180), 11));
                assert!((0..11).all(|i| p.strike(i).unwrap().hero_attacks == (i % 2 == 0)));
                shown = true;
            },
        );
        assert!(
            shown
                && matches!(result,ActionResult::Fought {at, outcome: CombatOutcome::PlayerWins{hp_lost,gold_gained:120},opened_gate:None,dialogue:None} if at==LOWER_KNIGHT.at && hp_lost==loss)
        );
        assert_eq!(
            r.stats,
            PlayerStats {
                health: before.health - loss,
                gold: before.gold + 120,
                ..before
            }
        );
        assert_eq!(r.hero, LOWER_KNIGHT);
        restore(&mut r);
        if inside {
            // Real reverse exit after approaching from the paid defense shelf.
            r.follow("D R3 U6 L5");
        } else {
            // Neither loose defense stone is needed to approach the second fight.
            r.step(Up);
            assert!(west_attack::may_touch(
                &r.tower,
                r.hero,
                KNIGHT,
                TurnRules::STANDARD
            ));
            assert!(
                DEFENSE
                    .into_iter()
                    .all(|s| matches!(r.tower.floor(45).get(s.at), Some(Tile::Item(_))))
            );
            r.step(Left);
            restore(&mut r);
            assert_eq!(r.hero, DEFENSE[1]);
            r.follow("R D2 R3 U6 L5");
        }
        assert_eq!(r.hero, loc(43, 0, 1));
        assert_eq!(
            (r.stats.health, r.stats.gold, r.stats.blue_keys),
            (
                before.health - loss - 100,
                before.gold + 120,
                before.blue_keys
            )
        );
        restore(&mut r);
    }
}

#[test]
fn lower_retreat_reserves_gold_cap_and_assisted_turns_are_atomic() {
    let mut r = mouth();
    r.follow("R2");
    let real = save(&r);
    for rule in [
        TurnRules {
            no_clip: true,
            ..TurnRules::STANDARD
        },
        TurnRules {
            invulnerable: true,
            ..TurnRules::STANDARD
        },
    ] {
        assert!(matches!(r.step_with(Up, rule), ActionResult::Bumped));
        assert_eq!(save(&r), real);
    }
    for coin in [false, true] {
        let mut r = load(real.clone()).unwrap();
        r.stats.defense = 260;
        r.stats.has_lucky_coin = coin;
        r.stats.health = 950;
        let receipt = if coin { 240 } else { 120 };
        let before = (r.hero, r.stats);
        assert!(matches!(
            r.step(Up),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats), before);
        r.stats.health += 1;
        r.stats.gold = MAX_SAVED_STAT - receipt + 1;
        let before = (r.hero, r.stats);
        assert!(matches!(r.step(Up), ActionResult::CombatRewardLimit));
        assert_eq!((r.hero, r.stats), before);
        assert!(matches!(r.tower.floor(45).get(LOWER_KNIGHT.at),Some(Tile::Enemy(e)) if e.id==30));
        r.stats.gold -= 1;
        assert!(
            matches!(r.step(Up),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{hp_lost:850,gold_gained},..} if gold_gained==receipt)
        );
        r.follow("D R3 U6 L5");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (loc(43, 0, 1), 1, MAX_SAVED_STAT)
        );
    }
    // Sacred suppresses ward HP only; it doesn't fight or pay in our place.
    let mut r = load(real).unwrap();
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.defense = 260;
    r.stats.health = 851;
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 850, .. },
            ..
        }
    ));
}

#[test]
fn earlier_epoch_wrong_room_root_and_future_attack_cannot_create_a_lower_kill() {
    let mut r = mouth();
    let prior = save(&r);
    r.follow("R2 U");
    assert_eq!(r.hero, LOWER_KNIGHT);
    let dead = save(&r);
    for pose in [LOWER_KNIGHT, loc(43, 0, 1)] {
        let mut old = dead.clone();
        old["content"] = json!("tower-f01-f50-v43");
        old["hero"] = json!(pose);
        assert!(load(old).is_err());
    }
    let mut old = prior;
    old["content"] = json!("tower-f01-f50-v43");
    old["hero"] = json!(LOWER_KNIGHT);
    assert!(load(old).is_err());
    let mut no_root = dead.clone();
    drop_delta(&mut no_root, flyer::YELLOW);
    no_root["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    no_root["hero"] = json!(loc(43, 0, 1));
    assert!(load(no_root).is_err());
    // Saved HP need not cover an already completed fight: HP may have been spent later.
    let mut spent = dead;
    spent["stats"]["health"] = json!(101);
    assert!(load(spent).is_ok());
    for (start, claims, threshold) in [
        ("", vec![LOWER_KNIGHT, KNIGHT, GEMS[1], GEMS[0]], 216),
        ("U4 R", vec![LOWER_KNIGHT, KNIGHT], 210),
    ] {
        let mut r = mouth();
        r.follow(start);
        for (power, ok) in [(threshold, false), (threshold + 1, true)] {
            let mut t = load(save(&r)).unwrap().tower;
            assert_eq!(
                west_attack::restore(&mut t, |p| claims.contains(&p), power).is_ok(),
                ok
            );
        }
    }
    // You can't claim a right-hand gem next to your recorded pose when both entrances are shut.
    let mut fake = save(&mouth());
    fake["hero"] = json!(loc(45, 2, 6));
    append(&mut fake, DEFENSE[1], "empty");
    assert!(load(fake).is_err());
}

#[test]
fn lower_reverse_pay_and_predecessor_seals_require_real_paths() {
    let mut r = mouth();
    r.follow("R2 U U L2");
    assert_eq!(r.hero, DEFENSE[0]);
    let old = save(&r);
    for rule in [
        TurnRules {
            no_clip: true,
            ..TurnRules::STANDARD
        },
        TurnRules {
            invulnerable: true,
            ..TurnRules::STANDARD
        },
    ] {
        assert!(matches!(r.step_with(Down, rule), ActionResult::Bumped));
        assert_eq!(save(&r), old);
    }
    assert!(
        matches!(r.step(Down),ActionResult::OpenedDoor{at,color:DoorColor::Blue} if at==WEST_DEFENSE_GATE.at)
    );
    assert_eq!(
        r.stats.blue_keys,
        old["stats"]["blue_keys"].as_u64().unwrap() as u32 - 1
    );
    restore(&mut r);
    // Start from the independent F43-rooted seal route, never from the saved shelf pose.
    let mut r = super::sacred_shield::previous();
    r.follow("R4 D6 R5 D3 L3 U D2 U L3 U D D U");
    assert_eq!(r.hero, loc(45, 4, 1));
    assert_eq!(
        wizard::west_seal::ingress(&r.tower),
        Some(wizard::west_seal::Ingress::ClearedSeals)
    );
    let hypothetical = |s| s == LOWER_KNIGHT;
    assert!(west_attack::restore(&mut r.tower, hypothetical, r.stats.attack).is_err());
    assert!(!west_attack::may_touch(
        &r.tower,
        loc(45, 2, 4),
        LOWER_KNIGHT,
        TurnRules::STANDARD
    ));
    r.follow("L2 U L U U R"); // around, not through, the loose Flyer at (1,1)
    assert_eq!(r.hero, loc(45, 2, 4));
    let b = r.stats;
    r.follow("U U L2");
    restore(&mut r);
    assert_eq!(
        (r.hero, r.stats.defense, r.stats.gold, r.stats.blue_keys),
        (DEFENSE[0], b.defense + 6, b.gold + 120, 0)
    );
    assert_eq!(
        r.tower.floor(45).get(flyer::ITEM.at),
        Some(&Tile::Item(ItemKind::UpFlyer))
    );
    assert_eq!(
        r.tower.floor(45).get(flyer::YELLOW.at),
        Some(&Tile::Door(DoorColor::Yellow))
    );
}

#[test]
fn every_claim_subset_has_a_physical_walk_and_attainable_pre_fight_power() {
    // Independent player-side model: walk one grid edge at a time, solid
    // unclaimed loot included. Outside row 4 connects both lower entrances.
    let targets = [
        WEST_DEFENSE_GATE,
        LOWER_KNIGHT,
        DEFENSE[0],
        DEFENSE[1],
        GATE,
        KNIGHT,
        GEMS[0],
        GEMS[1],
    ];
    let mut r = mouth();
    let original = targets.map(|s| *r.tower.floor(45).get(s.at).unwrap());
    for base_attack in [204, 207, 210, 211] {
        let mut witnessed = std::collections::HashSet::new();
        let mut visited = std::collections::HashSet::new();
        let mut queue = vec![(0u8, loc(45, 0, 4))];
        while let Some((mask, at)) = queue.pop() {
            if !visited.insert((mask, at)) {
                continue;
            }
            witnessed.insert(mask);
            for dir in [Up, Down, Left, Right] {
                let next = Location {
                    at: at.at.step(dir),
                    ..at
                };
                if !(0..=2).contains(&next.at.col)
                    || !(4..=8).contains(&next.at.row)
                    || (next.at.col == 1 && [5, 7].contains(&next.at.row))
                {
                    continue;
                }
                let mut m = mask;
                if let Some(i) = targets.iter().position(|&s| s == next) {
                    if m & (1 << i) == 0
                        && [1, 5].contains(&i)
                        && base_attack + 3 * ((m >> 6).count_ones() as i32) <= 210
                    {
                        continue;
                    }
                    m |= 1 << i;
                }
                queue.push((m, next));
            }
        }
        for mask in 1..=u8::MAX {
            for (s, tile) in targets.into_iter().zip(original) {
                r.tower.set(s, tile);
            }
            let claimed = |s| {
                targets
                    .iter()
                    .position(|&p| p == s)
                    .is_some_and(|i| mask & (1 << i) != 0)
            };
            let attack = base_attack + 3 * (mask >> 6).count_ones() as i32;
            assert_eq!(
                west_attack::restore(&mut r.tower, claimed, attack).is_ok(),
                witnessed.contains(&mask),
                "mask={mask:08b}, original attack={base_attack}"
            );
        }
    }
}

#[test]
fn reverse_upper_blue_and_one_defense_do_not_force_a_second_defense_pickup() {
    // Buy the actual healer's 2,000 HP with the earlier release's funded
    // 1,067G east-pocket save; do not grant HP, keys or a checkpoint pose.
    let mut r = load(
        serde_json::from_str(include_str!(
            "../../../../tests/fixtures/f45-east-approach-v25.json"
        ))
        .unwrap(),
    )
    .unwrap();
    r.follow("U7 L U");
    let ActionResult::Dialogue(offer @ crate::game::story::StoryBeat::HealingOffer) = r.step(Left)
    else {
        panic!("expected F45 healer");
    };
    assert!(r.confirm(offer).is_some());
    r.follow("D R D3 L10");
    assert_eq!(r.hero, loc(45, 0, 4));
    r.follow("R2 U2 U2 L2"); // both Knight crossings, neither defense gem
    assert_eq!(r.hero, GEMS[0]);
    let both = r.stats.blue_keys;
    assert!(matches!(
        r.step(Down),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    restore(&mut r);
    assert!(
        DEFENSE
            .into_iter()
            .all(|s| r.tower.floor(45).get(s.at).is_some())
    );
    r.step(Down);
    r.step(Down);
    assert_eq!(r.hero, WEST_DEFENSE_GATE);
    assert_eq!(r.stats.blue_keys, both - 2);
    assert!(r.tower.floor(45).get(DEFENSE[1].at).is_some());
    r.follow("D R5 U6 L5");
    assert_eq!(r.hero, loc(43, 0, 1));
    restore(&mut r);
}
