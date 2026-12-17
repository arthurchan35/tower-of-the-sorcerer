//! F49 is a temporary battle overlay on top of a permanently earned doorway.
//! Use a normally played campaign to earn that doorway, then vary the budget
//! explicitly. The native playthrough also covers unchanged older save slots.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome,
    demon::{BOSS, Cue, TRIGGER},
    guard_gate::{F49_LOWER, F49_UPPER},
    story::StoryBeat::Demon,
    tower::checkpoint::Checkpoint,
};
use serde_json::{Value, json};
use std::{
    collections::{HashSet, VecDeque},
    sync::OnceLock,
};

mod guard_playback;
mod playback;

fn entrance() -> Run {
    static ENTRANCE: OnceLock<Value> = OnceLock::new();
    let slot = ENTRANCE.get_or_init(|| {
        let mut r = super::upper_magic_door::chamber();
        r.follow("L R2 L U");
        assert_eq!(r.hero, F49_UPPER);
        r.stats.health = 2282;
        r.stats.attack = 245;
        r.stats.defense = 307;
        assert_eq!(
            crate::game::wizard::minimum_after(&r.tower, F49_UPPER, None),
            401
        );
        save(&r)
    });
    load(slot.clone()).unwrap()
}

fn tile(r: &Run, x: i32, y: i32) -> Option<&Tile> {
    r.tower.floor(49).get([x, y].into())
}

fn boss(r: &Run, weak: bool) {
    let Some(Tile::Enemy(enemy)) = tile(r, 5, 8) else {
        panic!("no boss")
    };
    let e = enemy.stats;
    assert_eq!(
        (enemy.id, e.health, e.attack, e.defense, e.gold),
        if weak {
            (33, 800, 500, 100, 500)
        } else {
            (33, 8000, 5000, 1000, 500)
        }
    );
}

fn open(r: &mut Run) {
    assert!(matches!(r.step(Up),ActionResult::Scene{beat,changes}
        if beat == Demon(Cue::Arrival) && changes.contains(&F49_UPPER) && changes.contains(&BOSS)));
    assert_eq!(r.hero, TRIGGER);
    for (x, y) in [
        (4, 7),
        (5, 7),
        (6, 7),
        (4, 8),
        (6, 8),
        (4, 9),
        (5, 9),
        (6, 9),
    ] {
        let Some(Tile::Enemy(e)) = tile(r, x, y) else {
            panic!("missing guard")
        };
        assert_eq!(
            (
                e.id,
                e.stats.health,
                e.stats.attack,
                e.stats.defense,
                e.stats.gold
            ),
            (31, 230, 450, 100, 100)
        );
    }
    boss(r, false);
    for cue in [Cue::Arrival, Cue::Waiting, Cue::Challenge] {
        modal(r, cue);
        assert_eq!(r.confirm(Demon(cue)).unwrap(), []);
    }
    assert_eq!(r.tower.demon.modal(), None);
}

fn modal(r: &mut Run, cue: Cue) {
    let before = (r.hero, r.stats);
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert!(matches!(r.step(Left),ActionResult::Dialogue(b) if b==Demon(cue)));
    assert_eq!(
        r.confirm(Demon(if cue == Cue::Farewell {
            Cue::Arrival
        } else {
            Cue::Farewell
        })),
        None
    );
    assert_eq!((r.hero, r.stats), before);
}

fn battle() -> Run {
    let mut r = entrance();
    open(&mut r);
    r
}

fn weak_court() -> Run {
    static WEAK: OnceLock<Value> = OnceLock::new();
    load(
        WEAK.get_or_init(|| {
            let mut r = battle();
            r.follow("U2 D R2 U2 L R U2 L2 D U L2 D2 R");
            assert_eq!(r.hero, loc(49, 4, 8));
            assert_eq!(r.confirm(Demon(Cue::Weakness)), Some(vec![BOSS]));
            boss(&r, true);
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}

fn release(r: &mut Run) {
    assert!(
        matches!(r.step(Right), ActionResult::Fought{ dialogue:Some(b),.. }
        if b==Demon(Cue::Laugh))
    );
    for cue in [Cue::Laugh, Cue::Farewell] {
        modal(r, cue);
        assert_eq!(tile(r, 5, 4), Some(&Tile::Blocker(Blocker::MagicDoor)));
        assert!(!matches!(tile(r, 4, 9), Some(Tile::Item(_))));
        r.confirm(Demon(cue)).unwrap();
    }
    assert_eq!(r.confirm(Demon(Cue::Farewell)), None);
    assert_eq!(tile(r, 5, 4), None);
    assert_eq!(tile(r, 5, 8), None);
}

#[test]
fn admission_reserves_both_mandatory_combat_and_the_actual_upstream_escape() {
    let mut r = entrance();
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f49-v14");
    old["stats"]["health"] = json!(401);
    let dormant = load(old).unwrap();
    assert_eq!(dormant.hero, F49_UPPER);
    assert!(save(&dormant).get("demon").is_none());

    for (hp, atk, shortage) in [
        (1937, 245, Some(1)),
        (1882, 245, Some(56)),
        (2300, 100, None),
    ] {
        r.stats.health = hp;
        r.stats.attack = atk;
        let before = save(&r);
        assert!(matches!(r.step(Up),ActionResult::DemonRefused{hp_needed} if hp_needed==shortage));
        assert_eq!(save(&r), before);
    }
    r.stats.attack = 245;
    r.stats.health = 1938;
    open(&mut r);
    assert_eq!(r.stats.health, 1938);
    let mut bad = save(&r);
    bad["stats"]["health"] = json!(1937);
    assert!(load(bad).is_err());
}

#[test]
fn the_active_side_aisles_are_inside_the_seal_even_below_the_trigger_row() {
    for path in ["L3 D3", "R3 D3"] {
        let mut r = battle();
        r.follow(path);
        assert!(r.hero == loc(49, 2, 2) || r.hero == loc(49, 8, 2));
        restore(&mut r);
    }
}

#[test]
fn cleared_return_route_needs_exactly_1538_hp_not_one_hp_more_or_less() {
    let mut r = entrance();
    // Focused comparison against the real 401-HP upstream configuration tested
    // above. Defeating these three specific casters removes all 400 return HP.
    for s in [loc(46, 9, 2), loc(47, 8, 6), loc(48, 9, 4)] {
        assert!(matches!(r.tower.floor(s.floor).get(s.at),Some(Tile::Enemy(e)) if e.id==26));
        r.tower.clear(s);
    }
    assert_eq!(
        crate::game::wizard::minimum_after(&r.tower, F49_UPPER, None),
        1
    );
    for (hp, need) in [(59, 1479), (1537, 1)] {
        r.stats.health = hp;
        assert!(matches!(r.step(Up),ActionResult::DemonRefused{hp_needed:Some(n)} if n==need));
        assert_eq!(r.hero, F49_UPPER);
    }
    r.stats.health = 1538;
    open(&mut r);
}

#[test]
fn ordinary_fights_weaken_once_and_reward_each_original_square_only_on_contact() {
    let mut r = battle();
    let base = r.stats;
    let playing = save(&r);
    assert_eq!(playing["demon"], json!({"active":{"fallen":0}}));
    assert!(
        playing["cells"]
            .as_array()
            .unwrap()
            .contains(&json!({"site":F49_UPPER,"value":"empty"}))
    );
    assert!(matches!(
        r.step(Down),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.follow("U L");
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::DemonFormation));
    assert_eq!(save(&r), before);
    r.follow("R U");
    assert_eq!(save(&r)["demon"], json!({"active":{"fallen":64}}));
    assert_eq!(r.stats.health, base.health - 143);
    restore(&mut r);
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::DemonFormation));
    assert_eq!(save(&r), before);
    r.follow("D R2 U2 L R U2 L2 D U L2 D2 R");
    modal(&mut r, Cue::Weakness);
    boss(&r, false);
    assert_eq!(r.confirm(Demon(Cue::Weakness)), Some(vec![BOSS]));
    assert_eq!(r.confirm(Demon(Cue::Weakness)), None);
    restore(&mut r);
    boss(&r, true);
    assert_eq!(r.stats.health, base.health - 4 * 143);
    release(&mut r);
    restore(&mut r); // All three vials still cut the boss square off from the entrance.
    assert_eq!(save(&r)["demon"], json!({"complete":{"claimed":0}}));
    assert_eq!(
        (
            r.stats.health,
            r.stats.gold,
            r.stats.red_keys,
            r.stats.has_dragon_dagger
        ),
        (base.health - 1537, base.gold + 900, base.red_keys, false)
    );

    let mut claimed = 0_u16;
    for (path, pos, item, bit) in [
        ("U L", (4, 9), ItemKind::RedKey, 9),
        ("R2", (6, 9), ItemKind::DragonDagger, 10),
        ("D3", (6, 6), ItemKind::LARGE_POTION, 5),
        ("L", (5, 6), ItemKind::LARGE_POTION, 4),
        ("L", (4, 6), ItemKind::LARGE_POTION, 3),
        ("U L", (3, 7), ItemKind::RED_GEM, 2),
        ("L", (2, 7), ItemKind::RED_GEM, 1),
        ("L", (1, 7), ItemKind::RED_GEM, 0),
        ("R6", (7, 7), ItemKind::BLUE_GEM, 6),
        ("R", (8, 7), ItemKind::BLUE_GEM, 7),
        ("R", (9, 7), ItemKind::BLUE_GEM, 8),
    ] {
        assert_eq!(tile(&r, pos.0, pos.1), Some(&Tile::Item(item)));
        r.follow(path);
        assert_eq!(r.hero, loc(49, pos.0, pos.1));
        claimed |= 1 << bit;
        assert_eq!(save(&r)["demon"], json!({"complete":{"claimed":claimed}}));
        restore(&mut r);
        assert_eq!(tile(&r, pos.0, pos.1), None);
    }
    assert_eq!(
        r.stats,
        PlayerStats {
            health: base.health - 1537 + 1500,
            gold: base.gold + 900,
            attack: base.attack + 9,
            defense: base.defense + 9,
            red_keys: base.red_keys + 1,
            has_dragon_dagger: true,
            ..base
        }
    );
    let final_stats = r.stats;
    r.follow("L4 D7 L5");
    assert_eq!(r.hero, loc(48, 0, 1));
    assert_eq!(r.stats, final_stats);
    restore(&mut r);
}

// Walk to a chosen cardinal from the real current hero; neither the helper nor
// the game steps through living guards, solid tiles, or the unreduced boss.
fn reach_guard(r: &mut Run, at: TilePos) -> ActionResult {
    let mut seen = HashSet::from([r.hero.at]);
    let mut q = VecDeque::from([(r.hero.at, Vec::new())]);
    while let Some((here, path)) = q.pop_front() {
        for d in [Up, Down, Left, Right] {
            let next = here.step(d);
            if next == at {
                for step in path {
                    r.step(step);
                }
                return r.step(d);
            }
            if !next.in_bounds() || r.tower.floor(49).get(next).is_some() || !seen.insert(next) {
                continue;
            }
            let mut p = path.clone();
            p.push(d);
            q.push_back((next, p));
        }
    }
    panic!("no ordinary approach to {at:?}");
}

#[test]
fn all_twenty_four_cardinal_orders_allow_the_exact_single_weakening() {
    let start = save(&battle());
    let cardinals = [[5, 9], [4, 8], [6, 8], [5, 7]];
    let mut orders = 0;
    for a in 0..4 {
        for b in 0..4 {
            for c in 0..4 {
                if a == b || a == c || b == c {
                    continue;
                }
                let d = 6 - a - b - c;
                let mut r = load(start.clone()).unwrap();
                for (i, k) in [a, b, c, d].into_iter().enumerate() {
                    assert!(matches!(reach_guard(&mut r,cardinals[k].into()),
                ActionResult::Fought{outcome:CombatOutcome::PlayerWins{gold_gained:100,hp_lost:143},dialogue,..}
                if dialogue == (i==3).then_some(Demon(Cue::Weakness))));
                }
                assert_eq!(r.confirm(Demon(Cue::Weakness)), Some(vec![BOSS]));
                assert_eq!(r.confirm(Demon(Cue::Weakness)), None);
                boss(&r, true);
                orders += 1;
            }
        }
    }
    assert_eq!(orders, 24);
}

#[test]
fn optional_post_weakness_corners_cannot_spend_boss_or_unpaid_retreat_hp() {
    let mut r = weak_court();
    let base = r.stats;
    r.follow("U D2 R");
    assert_eq!(
        (r.stats.gold, r.stats.health),
        (base.gold + 200, base.health - 286)
    );
    let before = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::DemonRefused {
            hp_needed: Some(85)
        }
    ));
    assert_eq!(save(&r), before);
    restore(&mut r);
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 965, .. },
            ..
        }
    ));
    r.confirm(Demon(Cue::Laugh)).unwrap();
    r.confirm(Demon(Cue::Farewell)).unwrap();
    assert_eq!((r.stats.health, r.stats.gold), (459, base.gold + 700));
    restore(&mut r);
}

#[test]
fn malformed_eras_masks_arena_overlays_and_unearned_static_entrances_are_rejected() {
    let r = battle();
    let active = save(&r);
    for (field, value) in [
        ("content", json!("tower-f01-f49-v14")),
        ("demon", json!({"active":{"fallen":1}})),
        ("demon", json!({"active":{"fallen":256}})),
        ("demon", json!({"active":{"fallen":0,"boss_health":1}})),
        ("demon", json!({"intro":{}})),
        ("hero", json!(F49_UPPER)),
        ("hero", json!(loc(49, 5, 3))),
        ("hero", json!(loc(49, 4, 9))),
        ("hero", json!(BOSS)),
    ] {
        let mut bad = active.clone();
        bad[field] = value;
        assert!(load(bad).is_err(), "{field}");
    }
    for site in [
        F49_UPPER,
        F49_LOWER,
        crate::game::wizard::RED_GATE,
        loc(49, 4, 3),
        loc(49, 6, 1),
        loc(48, 0, 2),
    ] {
        let mut bad = active.clone();
        drop_delta(&mut bad, site);
        assert!(load(bad).is_err(), "{site:?}");
    }
    for (site, v) in [
        (TRIGGER, "empty"),
        (BOSS, "magic_door"),
        (loc(49, 1, 7), "red_key"),
        (loc(49, 4, 9), "empty"),
    ] {
        let mut bad = active.clone();
        append(&mut bad, site, v);
        assert!(load(bad).is_err(), "{site:?}");
    }
    let mut bad = active.clone();
    append(&mut bad, BOSS, "empty");
    let injected_boss = bad["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|cell| cell["site"] == json!(BOSS))
        .unwrap();
    injected_boss["value"] = json!({"enemy":33}); // A valid static enemy wire type, but not at this phase-owned site.
    assert!(load(bad).is_err_and(|e| e.to_string().contains("Demon King cells")));
    let mut bad = active;
    bad["stats"]["has_dragon_dagger"] = json!(true);
    assert!(load(bad).is_err());
}

#[test]
fn victory_cannot_self_fund_the_first_red_door_or_the_earlier_black_knights() {
    let mut r = weak_court();
    release(&mut r);
    r.follow("U L R2");
    let partial = save(&r);
    assert_eq!(save(&load(partial.clone()).unwrap()), partial);
    for (field, value) in [
        ("content", json!("tower-f01-f49-v14")),
        ("demon", json!({"complete":{"claimed":512}})),
        ("demon", json!({"complete":{"claimed":3584}})),
        ("hero", json!(loc(49, 4, 4))),
    ] {
        let mut bad = partial.clone();
        bad[field] = value;
        assert!(load(bad).is_err(), "{field}");
    }
    let mut bad = partial.clone();
    drop_delta(&mut bad, loc(37, 6, 6)); // Historical NE Red, spent at the original F49 entrance.
    bad["stats"]["red_keys"] = json!(0);
    assert!(load(bad).is_err_and(|e| e.to_string().contains("unfunded red key")));
    let mut bad = partial.clone();
    drop_delta(&mut bad, loc(48, 0, 2)); // Not even a real outside approach.
    assert!(load(bad).is_err());
    let mut bad = partial;
    bad["stats"]["red_keys"] = json!(2);
    assert!(load(bad).is_err());
    r.follow("D3 L2 U L3");
    let mut bad = save(&r);
    bad["stats"]["attack"] = json!(219); // Nine of these attack points came AFTER DEF210 Knights.
    assert!(load(bad).is_err_and(|e| e.to_string().contains("undamageable chamber guard")));
}

#[cfg(feature = "dev-tools")]
#[test]
fn tools_do_not_bypass_admission_formation_or_temporary_seal() {
    let powers = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = entrance();
    r.stats.health = 1937;
    assert!(matches!(
        r.step_with(Up, powers),
        ActionResult::DemonRefused { hp_needed: Some(1) }
    ));
    r.stats.health = 2282;
    open(&mut r);
    assert!(matches!(
        r.step_with(Down, powers),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.follow("U L");
    let before = save(&r);
    assert!(matches!(
        r.step_with(Up, powers),
        ActionResult::DemonFormation
    ));
    assert_eq!(save(&r), before);
}

#[test]
fn v15_remains_a_demon_capable_revision_without_granting_any_captive_reward() {
    fn upgrade(r: &Run) {
        let current = save(r);
        let mut old = current.clone();
        old["content"] = json!("tower-f01-f49-v15");
        assert_eq!(save(&load(old).unwrap()), current);
    }
    let mut r = weak_court();
    upgrade(&r);
    release(&mut r);
    upgrade(&r);
    r.follow("U L R2");
    assert!(r.stats.has_dragon_dagger);
    upgrade(&r);
}

#[test]
fn one_actually_claimed_f49_red_can_later_pay_f25_but_a_ground_prize_cannot() {
    let mut r = weak_court();
    release(&mut r);
    let without_red = save(&r);
    assert_eq!(r.stats.red_keys, 0);
    r.follow("U L");
    assert_eq!(r.stats.red_keys, 1);
    r.hero = loc(25, 5, 0);
    restore(&mut r);
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    let paid = save(&r);
    assert_eq!(
        paid["archmage"],
        json!({"paid":"after_f49_prize","phase":"paid"})
    );
    assert_eq!(save(&load(paid.clone()).unwrap()), paid);
    let mut pre = paid.clone();
    pre["archmage"]["paid"] = json!("after_f49_gate");
    assert!(load(pre).is_err_and(|e| e.to_string().contains("unfunded red key")));
    let mut ground = paid;
    ground["demon"] = without_red["demon"].clone();
    assert!(load(ground).is_err());
}

#[test]
fn coin_purse_reserves_four_cardinals_and_the_weak_boss_not_four_optional_corners() {
    let mut r = entrance();
    r.stats.has_lucky_coin = true;
    r.stats.gold = crate::game::stats::MAX_SAVED_STAT - 1799; // 2×(4×100+500).
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::CombatRewardLimit));
    assert_eq!(save(&r), before);
    r.stats.gold -= 1;
    open(&mut r);
}
