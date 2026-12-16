//! The ordinary funded entrance is real; exact HP, caps and equipment below are models.
use super::{
    checkpoints::restore,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    CombatOutcome, Shield, jar::GOLDEN_GATE, stats::MAX_SAVED_STAT, wizard::north_room::*,
};
use serde_json::json;
mod second_entry;

fn mouth() -> Run {
    let mut r = super::eastern_aisle::funded();
    r.follow("R L U L3 D L3 U");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (BERTH, 245, 3, 1)
    );
    r
}
fn live() -> Run {
    let mut r = mouth();
    r.stats.health = 2155;
    r.stats.attack = 242;
    r.stats.defense = 254;
    r.follow("L L");
    assert_eq!((r.hero, r.stats.health), (GATE, 1955));
    r
}
fn assert_pin(r: &Run, at: Option<Location>) {
    let f = r.tower.floor(46);
    for s in [ANCHOR, PIN] {
        assert_eq!(
            matches!(f.get(s.at), Some(Tile::Enemy(e)) if e.id==27),
            Some(s) == at
        );
    }
}
#[test]
fn one_key_stays_outside_first_physical_entry_shifts_once_and_weak_can_leave() {
    let mut r = mouth();
    let closed = save(&r);
    assert_pin(&r, Some(ANCHOR));
    r.stats.health = 200;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats.yellow_keys), (BERTH, 3));
    r.stats.yellow_keys = 0;
    assert!(matches!(
        r.step(Left),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.stats.yellow_keys = 3;
    r.stats.health = 201;
    assert!(
        matches!(r.step(Left),ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==GATE.at)
    );
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (BERTH, 201, 2)
    );
    restore(&mut r);
    assert_pin(&r, Some(ANCHOR));
    assert!(
        matches!(r.step(Left),ActionResult::WizardRetreated{hp_lost:200,changes} if changes==[ANCHOR,PIN])
    );
    restore(&mut r);
    assert_pin(&r, Some(PIN));
    r.follow("R L");
    assert_eq!((r.hero, r.stats.health), (GATE, 1));
    let stable = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 200 }
    ));
    assert_eq!(save(&r), stable);
    r.follow("R D R3 U R4");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
    restore(&mut r);
    let mut old = closed.clone();
    old["content"] = json!("tower-f01-f50-v33");
    let migrated = load(old).unwrap();
    assert_eq!(save(&migrated), closed);
    assert_pin(&migrated, Some(ANCHOR));
}

#[test]
fn either_fight_order_or_south_contact_and_independent_prizes() {
    for (route, h) in [
        ("L L R D2 D L U2", 1613),
        ("L D2 D L U R U2 L D", 1413),
        ("L D L U D R D D L U2", 1413),
    ] {
        let mut r = live();
        let g = r.stats.gold;
        r.follow(route);
        assert_eq!(
            (r.hero, r.stats.health, r.stats.attack, r.stats.gold),
            (POTION, h, 245, g + 170),
            "{route}"
        );
        assert_pin(&r, None);
        restore(&mut r);
        assert!(r.tower.floor(46).get(APPRENTICE.at).is_none());
        r.follow("D R D");
        assert_eq!(r.hero, APPRENTICE);
        let before = r.stats.yellow_keys;
        let result = r.step(Right);
        if before > 0 {
            assert!(matches!(
                result,
                ActionResult::OpenedDoor {
                    color: DoorColor::Yellow,
                    ..
                }
            ));
            assert_eq!(r.stats.yellow_keys, before - 1);
        } else {
            assert!(matches!(
                result,
                ActionResult::LockedDoor {
                    color: DoorColor::Yellow
                }
            ));
        }
        assert_eq!(r.hero, APPRENTICE);
        r.follow("U U U R2 D R3 U R4");
        assert_eq!(r.hero, loc(45, 9, 10));
        restore(&mut r);
    }
}

#[test]
fn no_credit_thresholds_pinned_second_axis_and_pre_action_caps() {
    let mut r = live();
    r.follow("L D");
    let center = save(&r);
    for (dir, limit) in [(Left, 401), (Down, 301)] {
        r = load(center.clone()).unwrap();
        r.stats.health = limit - 1;
        let before = save(&r);
        assert!(matches!(
            r.step(dir),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!(save(&r), before);
        r.stats.health = limit;
        r.step(dir);
        restore(&mut r);
        assert_eq!(r.stats.health, if matches!(dir, Left) { 401 } else { 201 });
        assert_pin(&r, Some(PIN));
    }
    // A real 200-HP arrival pulse precedes the +200 potion. At the cap the
    // net result fits, unlike the same pickup after the High has fallen.
    let mut net_zero = load(center.clone()).unwrap();
    net_zero.stats.health = MAX_SAVED_STAT;
    assert!(matches!(
        net_zero.step(Left),
        ActionResult::PickedUp {
            item: ItemKind::Potion(200),
            ..
        }
    ));
    assert_eq!(
        (net_zero.hero, net_zero.stats.health),
        (POTION, MAX_SAVED_STAT)
    );
    assert_pin(&net_zero, Some(PIN));
    r = load(center).unwrap();
    r.follow("D");
    r.stats.health = 300;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    r.stats.health = 301;
    r.stats.attack = MAX_SAVED_STAT - 2;
    assert!(matches!(r.step(Left), ActionResult::SacredRoomLimit));
    r.stats.attack = MAX_SAVED_STAT - 3;
    r.follow("L");
    assert_eq!((r.hero, r.stats.attack), (GEM, MAX_SAVED_STAT));
    r.follow("R U U R R");
    assert_eq!((r.hero, r.stats.health), (BERTH, 1));
    let mut r = live();
    r.follow("L L R D"); // High dead, Apprentice still live; potion not spent.
    r.stats.health = MAX_SAVED_STAT - 199;
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.stats.health -= 1;
    r.follow("L");
    assert_eq!((r.hero, r.stats.health), (POTION, MAX_SAVED_STAT));
    r.follow("D");
    r.stats.health = 1;
    assert!(can_retreat(&r.tower, GEM, &r.stats));
    r.follow("U R U R2");
    assert_eq!((r.hero, r.stats.health), (BERTH, 1));
}

#[test]
fn no_assisted_mutations_sacred_anchor_and_exact_melee_gold_limits() {
    let toggles = [
        TurnRules {
            no_clip: true,
            invulnerable: false,
        },
        TurnRules {
            no_clip: false,
            invulnerable: true,
        },
        TurnRules {
            no_clip: true,
            invulnerable: true,
        },
    ];
    let mut r = mouth();
    for rule in toggles {
        let s = save(&r);
        assert!(matches!(r.step_with(Left, rule), ActionResult::Bumped));
        assert_eq!(save(&r), s);
    }
    r.stats.shield = Some(Shield::SacredShield);
    r.stats.health = 1;
    r.follow("L L");
    assert_eq!((r.hero, r.stats.health), (GATE, 1));
    assert_pin(&r, Some(ANCHOR));
    r.follow("R L");
    assert_pin(&r, Some(ANCHOR));
    r.stats.health = 2000;
    r.stats.attack = 242;
    r.stats.defense = 254;
    for rule in toggles {
        assert!(matches!(r.step_with(Left, rule), ActionResult::Bumped));
        assert_pin(&r, Some(ANCHOR));
    }
    for coin in [false, true] {
        r.stats.has_lucky_coin = coin;
        r.stats.gold = MAX_SAVED_STAT - if coin { 180 } else { 90 } + 1;
        assert!(matches!(r.step(Left), ActionResult::CombatRewardLimit));
        assert_pin(&r, Some(ANCHOR));
    }
    r.stats.gold -= 1;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 126,
                gold_gained: 180
            },
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.gold), (ANCHOR, MAX_SAVED_STAT));
    assert_pin(&r, None);
    r.follow("D");
    for rule in toggles {
        let s = r.stats;
        assert!(matches!(r.step_with(Left, rule), ActionResult::Bumped));
        assert_eq!(s, r.stats);
    }
    r.follow("D");
    for rule in toggles {
        assert!(matches!(r.step_with(Down, rule), ActionResult::Bumped));
    }
    r.stats.gold = MAX_SAVED_STAT - 159;
    assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
    r.stats.gold -= 1;
    r.follow("D");
    assert_eq!((r.hero, r.stats.gold), (APPRENTICE, MAX_SAVED_STAT));
}

#[test]
fn only_typed_motion_after_a_rooted_toll_and_current_reachable_receipts() {
    let mut r = mouth();
    let closed = save(&r);
    r.stats.health = 2000;
    r.follow("L");
    let paid = save(&r);
    let mut bad = paid.clone();
    bad["hero"] = json!(GATE);
    assert!(load(bad).is_err());
    for p in [POTION, GEM, APPRENTICE, loc(46, 0, 7), PIN, ANCHOR] {
        let mut b = paid.clone();
        append(&mut b, p, "empty");
        assert!(load(b).is_err());
        let mut b = paid.clone();
        b["hero"] = json!(p);
        assert!(load(b).is_err());
    }
    r.follow("L");
    let pinned = save(&r);
    assert_eq!(pinned["f46_northwest_high"], "pinned");
    for p in [PIN, ANCHOR] {
        assert!(
            !pinned["cells"]
                .as_array()
                .unwrap()
                .iter()
                .any(|d| d["site"] == json!(p))
        );
    }
    for (s, edit) in [
        (GATE, "empty"),
        (PIN, "empty"),
        (ANCHOR, "empty"),
        (loc(46, 1, 8), "empty"),
    ] {
        let mut b = pinned.clone();
        append(&mut b, s, edit);
        assert!(load(b).is_err());
    }
    for s in [GATE, GOLDEN_GATE] {
        let mut b = pinned.clone();
        drop_delta(&mut b, s);
        let key = if s == GATE {
            "yellow_keys"
        } else {
            "blue_keys"
        };
        b["stats"][key] = json!(b["stats"][key].as_i64().unwrap() + 1);
        assert!(load(b).is_err());
    }
    for ver in ["tower-f01-f50-v32", "tower-f01-f50-v33"] {
        for j in [&paid, &pinned] {
            let mut b = j.clone();
            b["content"] = json!(ver);
            assert!(load(b).is_err());
        }
        for p in [
            GATE,
            ANCHOR,
            PIN,
            loc(46, 1, 9),
            POTION,
            GEM,
            loc(46, 1, 8),
            loc(46, 0, 7),
            APPRENTICE,
        ] {
            let mut b = closed.clone();
            b["content"] = json!(ver);
            b["hero"] = json!(p);
            assert!(load(b).is_err());
        }
    }
    let mut b = closed.clone();
    b["f46_northwest_high"] = json!("defeated");
    assert!(load(b).is_err());
    let mut b = pinned.clone();
    b["f46_northwest_high"] = json!({"pinned":[0,9]});
    assert!(load(b).is_err());
    r.follow("L D");
    let mut b = save(&r);
    b["stats"]["health"] = json!(200);
    assert!(load(b).is_err());
    let mut b = closed;
    append(&mut b, loc(46, 2, 7), "empty");
    assert!(load(b).is_err());
}

// Independent finite oracle: relax the complete (hero, live/defeated body)
// graph to a fixed point. Unlike a simple static flood, a west-of-anchor
// modeled pose can sometimes push the High clear of the original checkout.
#[test]
fn every_room_pose_prices_only_actual_remaining_bodies_and_clear_ground() {
    const ALL: [(i32, i32); 22] = [
        (3, 10),
        (2, 10),
        (1, 10),
        (0, 10),
        (1, 9),
        (0, 9),
        (1, 8),
        (0, 8),
        (1, 7),
        (0, 7),
        // Past the old counter, x4/y9 is still next to a High parked at x4/y10.
        // Carry the graph to the genuine F45 landing, not the old x3 berth.
        (4, 10),
        (3, 9),
        (4, 9),
        (5, 9),
        (6, 9),
        (7, 9),
        (6, 10),
        (7, 10),
        (8, 10),
        (9, 10),
        (9, 9),
        (10, 9),
    ];
    let p = |i: usize| loc(46, ALL[i].0, ALL[i].1);
    fn distance(i: usize, j: usize) -> u32 {
        ALL[i].0.abs_diff(ALL[j].0) + ALL[i].1.abs_diff(ALL[j].1)
    }
    fn expected(i: usize, state: usize, mask: usize, immune: bool) -> Option<i32> {
        let body = [1, 0, 5][state]; // real x for an initial body, 5 means defeated
        let open = |j: usize| {
            [(8, 1), (5, 2), (7, 4)]
                .iter()
                .all(|&(cell, bit)| j != cell || mask & bit != 0)
        };
        let occupied = |j: usize, b: usize| b < 5 && ALL[j] == (b as i32, 10);
        if !open(i) || occupied(i, body) {
            return None;
        }
        let mut costs = [[i32::MAX; 6]; ALL.len()];
        costs[i][body] = 0;
        loop {
            let prior = costs;
            for (from, row) in prior.iter().enumerate() {
                for (b, &prefix) in row.iter().enumerate().filter(|(_, c)| **c != i32::MAX) {
                    for to in 0..ALL.len() {
                        if !open(to) || occupied(to, b) || distance(from, to) != 1 {
                            continue;
                        }
                        let (x, y) = ALL[to];
                        let cast = !immune && b < 5 && x.abs_diff(b as i32) + y.abs_diff(10) == 1;
                        let mut next = b;
                        if cast && y == 10 {
                            let away = 2 * b as i32 - x;
                            if (0..=4).contains(&away) {
                                next = away as usize
                            }
                        }
                        let app = !immune && mask & 1 == 0 && distance(to, 8) == 1;
                        let value = prefix + 200 * i32::from(cast) + 100 * i32::from(app);
                        costs[to][next] = costs[to][next].min(value);
                    }
                }
            }
            if prior == costs {
                break;
            }
        }
        costs[ALL.len() - 1]
            .iter()
            .copied()
            .filter(|&x| x != i32::MAX)
            .min()
    }
    for state in 0..3 {
        for mask in 0..8 {
            let mut r = mouth();
            r.tower.clear(GATE);
            let body = *r.tower.floor(46).get(ANCHOR.at).unwrap();
            if state != 0 {
                r.tower.clear(ANCHOR);
            }
            if state == 1 {
                r.tower.set(PIN, body);
            }
            for (bit, s) in [APPRENTICE, POTION, GEM].into_iter().enumerate() {
                if mask & (1 << bit) != 0 {
                    r.tower.clear(s);
                }
            }
            for shield in [false, true] {
                r.stats.shield = shield.then_some(Shield::SacredShield);
                for i in 0..10 {
                    if let Some(c) = expected(i, state, mask, shield) {
                        if c > 0 {
                            r.stats.health = c;
                            assert!(
                                !can_retreat(&r.tower, p(i), &r.stats),
                                "{state}/{mask}/{i}/{shield}"
                            );
                        }
                        r.stats.health = c + 1;
                        assert!(
                            can_retreat(&r.tower, p(i), &r.stats),
                            "{state}/{mask}/{i}/{shield}"
                        );
                    } else {
                        r.stats.health = MAX_SAVED_STAT;
                        assert!(
                            !can_retreat(&r.tower, p(i), &r.stats),
                            "{state}/{mask}/{i}/{shield}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn a_funded_hero_can_skip_both_and_fight_the_apprentice_from_its_west_berth() {
    let mut r = live();
    r.follow("L D L D D"); // Live pinned High at north, live Apprentice east of (0,7).
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack),
        (loc(46, 0, 7), 1655, 245)
    );
    let partial = save(&r);
    r = load(partial.clone()).unwrap();
    assert_eq!(save(&r), partial);
    assert_pin(&r, Some(PIN));
    let g = r.stats.gold;
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                gold_gained: 80,
                hp_lost: 116
            },
            ..
        }
    ));
    r.follow("U U U R2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (BERTH, 1339, g + 80)
    );
    restore(&mut r);
    assert_pin(&r, Some(PIN));
}
