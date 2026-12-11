//! Ordinary Jade route, independent retreat oracle, and pre-release receipts.
use super::checkpoints::restore;
use super::north_black_knight::approach;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::Shield;
use crate::game::{CombatOutcome, east_wing as east, wizard};
use serde_json::json;

const ENEMIES: [[i32; 2]; 5] = [[8, 7], [10, 7], [10, 5], [8, 3], [10, 3]];

#[test]
fn two_caches_keep_every_enemy_and_return_on_seven_hp() {
    let mut r = approach();
    let origin = save(&r);
    r.follow("R4 U3 L U R2 D");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(42, 10, 9), 1431, 6, 3)
    );
    restore(&mut r);
    r.follow("L D3 L4");
    assert_eq!(r.stats.health, 1031);
    r.follow("R4 D2");
    assert_eq!((r.hero, r.stats.health), (loc(42, 9, 4), 831));
    assert!(matches!(
        r.step(Down),
        ActionResult::GuardPulse { hp_lost: 416 }
    ));
    restore(&mut r);
    assert_eq!(r.stats.health, 415);
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 199,
                gold_gained: 100
            },
            ..
        }
    ));
    assert_eq!((r.stats.health, r.stats.gold), (216, 487));
    restore(&mut r);
    r.follow("L U3 L4");
    assert_eq!((r.hero, r.stats.health), (loc(42, 5, 6), 16));

    let mut r = load(origin.clone()).unwrap();
    r.follow("R4 U3 L U R2 D L D3 L4 R4 D6 L U R2 D");
    let south = save(&r);
    assert_eq!(south["hero"], json!(loc(42, 10, 0)));
    assert_eq!(r.stats.health, 415);
    restore(&mut r);
    r.follow("L U2");
    assert!(matches!(
        r.step(Up),
        ActionResult::GuardPulse { hp_lost: 208 }
    ));
    r.follow("U3 L4");
    assert_eq!(
        (
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys,
            r.stats.gold
        ),
        (7, 11, 4, 387)
    );
    assert!(
        ENEMIES
            .into_iter()
            .all(|xy| matches!(r.tower.floor(42).get(xy.into()), Some(Tile::Enemy(_))))
    );
    // Only one door and twelve independently collected keys, never the five monsters.
    assert_eq!(
        south["cells"].as_array().unwrap().len() - origin["cells"].as_array().unwrap().len(),
        13
    );
    r.follow("D5 L D R");
    restore(&mut r);
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 1), 7));
}

#[test]
fn weak_refusal_is_preflight_and_sacred_immunity_is_not_a_melee_reward() {
    let mut r = approach();
    r.stats.health = 245;
    r.follow("R4");
    assert_eq!(r.stats.health, 145);
    let before = save(&r);
    for _ in 0..2 {
        assert!(matches!(
            r.step(Up),
            ActionResult::WizardRefused { hp_needed: 256 }
        ));
        assert_eq!(save(&r), before);
    }
    r.follow("L4 D5 L D R");
    assert_eq!((r.hero, r.stats.health), (loc(41, 5, 1), 45));

    let mut r = approach();
    r.stats.shield = Some(Shield::SacredShield);
    r.follow("R4 U3 L U R2 D L D3 L4 R4 D6 L U R2 D L U6 L4");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(42, 5, 6), 1831, 387, 11, 4)
    );
}

#[test]
fn isolated_receipts_legacy_headers_and_unsafe_poses_are_rejected() {
    let mut r = approach();
    let before = save(&r);
    let mut legacy = before.clone();
    legacy["content"] = json!("tower-f01-f50-v15");
    assert_eq!(save(&load(legacy).unwrap()), before);
    for (at, val) in [
        ([9, 0], "empty"),
        ([8, 9], "empty"),
        ([10, 7], "empty"),
        ([9, 3], "empty"),
    ] {
        let mut bad = before.clone();
        append(&mut bad, loc(42, at[0], at[1]), val);
        assert!(load(bad).is_err());
    }
    r.follow("R4 D6 L U R2 D");
    let south = save(&r);
    for forgery in [
        "legacy", "gate", "captain", "f40", "wall", "hp", "blue", "yellow", "f44", "isolated",
    ] {
        let mut bad = south.clone();
        let omit = |v: &mut serde_json::Value, site: Location| {
            v["cells"]
                .as_array_mut()
                .unwrap()
                .retain(|d| d["site"] != json!(site))
        };
        match forgery {
            "legacy" => bad["content"] = json!("tower-f01-f50-v15"),
            "gate" => {
                omit(&mut bad, east::GATE);
                bad["stats"]["yellow_keys"] = json!(8);
            }
            "captain" => omit(&mut bad, crate::game::farewell::CAPTAIN),
            "f40" => omit(&mut bad, crate::game::gauntlet::CAPTAIN),
            "wall" => append(&mut bad, loc(42, 8, 4), "empty"),
            "hp" => bad["stats"]["health"] = json!(401), // needs 2 * (100+100+1)
            "blue" => bad["stats"]["blue_keys"] = json!(0),
            "yellow" => bad["stats"]["yellow_keys"] = json!(0),
            "f44" => bad["hero"] = json!(crate::game::flyer::ENTRY),
            "isolated" => {
                // The (8,0) corner cannot have been visited through two still-loose keys.
                omit(&mut bad, loc(42, 8, 1));
                omit(&mut bad, loc(42, 9, 0));
                bad["stats"]["yellow_keys"] = json!(5);
                bad["stats"]["blue_keys"] = json!(2);
            }
            _ => unreachable!(),
        }
        assert!(load(bad).is_err(), "{forgery}");
    }
    let mut cap = south.clone();
    cap["stats"]["health"] = json!(402);
    assert!(load(cap).is_ok());
}

#[test]
fn exact_return_threshold_matches_reverse_walk_on_all_32_live_rosters() {
    // Oracle independent of the constant-time local policy: reverse all legal
    // walks to the west lip, paying an arrival's own flat spell/half exactly once.
    for dead in 0u32..32 {
        let mut t = Tower::bundled().unwrap();
        t.clear(east::GATE);
        for (i, [x, y]) in ENEMIES.into_iter().enumerate() {
            if dead & (1 << i) != 0 {
                t.clear(loc(42, x, y));
            }
        }
        let f = t.floor(42);
        let min = |s| wizard::minimum_after(&t, s, None);
        let mut req = std::collections::HashMap::from([(east::GATE.at, 1)]);
        let pass = |p: TilePos| {
            east::inside(Location { floor: 42, at: p })
                && matches!(f.get(p), None | Some(Tile::Item(_)))
        };
        let cells: Vec<_> = (0..11)
            .flat_map(|y| (7..11).map(move |x| TilePos::new(x, y)))
            .filter(|&p| pass(p))
            .collect();
        for _ in 0..cells.len() {
            let mut any = false;
            for &p in &cells {
                for dir in [Up, Down, Left, Right] {
                    let n = p.step(dir);
                    let Some(&tail) = req.get(&n) else { continue };
                    let flat = [(8, 7, 100, 0), (10, 7, 200, 1), (10, 5, 100, 2)]
                        .into_iter()
                        .filter(|&(x, y, _, i)| {
                            dead & (1 << i) == 0 && (n.col - x).abs() + (n.row - y).abs() == 1
                        })
                        .map(|(_, _, v, _)| v)
                        .sum::<i32>();
                    let half = n == east::MIDPOINT && dead & 24 == 0;
                    let need = flat + tail * if half { 2 } else { 1 };
                    if req.get(&p).is_none_or(|&h| need < h) {
                        req.insert(p, need);
                        any = true;
                    }
                }
            }
            if !any {
                break;
            }
        }
        for p in cells {
            let s = Location { floor: 42, at: p };
            let expected = req[&p];
            assert_eq!(min(s), expected, "dead={dead} {p:?}");
            // Every prospective kill must see the same board as the committed kill.
            for (i, enemy) in ENEMIES.into_iter().enumerate() {
                if dead & (1 << i) == 0 {
                    continue;
                }
                let e: TilePos = enemy.into();
                if p != e {
                    continue;
                }
                let mut prior = Tower::bundled().unwrap();
                for (j, [x, y]) in ENEMIES.into_iter().enumerate() {
                    if i != j && dead & (1 << j) != 0 {
                        prior.clear(loc(42, x, y));
                    }
                }
                assert_eq!(
                    wizard::minimum_after(&prior, s, Some(e)),
                    expected,
                    "prospective #{i}"
                );
            }
        }
    }
}

#[test]
fn caps_and_assisted_mutations_leave_the_board_and_player_unchanged() {
    let mut r = approach();
    r.follow("R");
    let dev = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let before = save(&r);
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    r.follow("R3 U2");
    let addr = r.hero;
    let orig = r.stats;
    r.stats.yellow_keys = crate::game::stats::MAX_SAVED_STAT as u32;
    assert!(matches!(r.step(Up), ActionResult::KeyLimit));
    assert_eq!(r.hero, addr);
    assert!(matches!(
        r.tower.floor(42).get([9, 9].into()),
        Some(Tile::Item(ItemKind::YellowKey))
    ));
    r.stats = orig;
    assert!(matches!(r.step_with(Up, dev), ActionResult::Bumped));
    r.step(Up);
    r.stats.blue_keys = crate::game::stats::MAX_SAVED_STAT as u32;
    assert!(matches!(r.step(Up), ActionResult::KeyLimit));
    assert!(matches!(
        r.tower.floor(42).get([9, 10].into()),
        Some(Tile::Item(ItemKind::BlueKey))
    ));
    let mut r = approach();
    r.follow("R4 D3");
    let before = save(&r);
    assert!(matches!(r.step_with(Left, dev), ActionResult::Bumped));
    assert_eq!(save(&r), before);
    r.stats.gold = crate::game::stats::MAX_SAVED_STAT;
    assert!(matches!(r.step(Left), ActionResult::CombatRewardLimit));
    assert!(matches!(
        r.tower.floor(42).get([8, 3].into()),
        Some(Tile::Enemy(_))
    ));
}
