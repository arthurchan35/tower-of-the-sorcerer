use super::{
    checkpoints::restore,
    f47_treasury::start,
    upper_corridors::{load, save},
    *,
};
use crate::game::{tower::master_key as key, wizard};
use serde_json::json;

fn threshold() -> Run {
    let mut r = start();
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1831));
    r.follow("R D8 L D L3"); // genuine F45 stair and the paid symmetry door
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(46, 6, 0), 1631, 1, 2)
    );
    r
}
pub(super) fn held() -> Run {
    let mut r = threshold();
    r.step(Left);
    assert_eq!((r.hero, r.stats.blue_keys), (key::BLUE, 1));
    restore(&mut r);
    r.follow("L5 U5 R4 D3 L2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(46, 2, 2), 1572, 630)
    );
    restore(&mut r);
    r.step(Up);
    assert_eq!(r.hero, key::ITEM);
    assert!(r.tower.has_master_key());
    restore(&mut r);
    r
}
fn use_at(r: &mut Run) -> Result<Vec<Location>, key::Refusal> {
    key::use_key(&mut r.tower, r.hero, &r.stats, TurnRules::STANDARD)
}
#[test]
fn single_corridor_uses_the_eight_original_fighters_one_payment_and_return() {
    let mut r = held();
    assert_eq!(
        use_at(&mut r).ok(),
        Some(vec![wizard::north_room::SOUTH, loc(46, 6, 3)])
    ); // both ordinary connectors
    restore(&mut r);
    r.follow("D R2 U3 L4 D5 R9 U R U9");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (loc(45, 9, 10), 1372, 630, 1, 1)
    );
    restore(&mut r);
    assert!(r.tower.floor(46).get([6, 3].into()).is_none());
    assert!(
        r.tower
            .floor(46)
            .get(wizard::north_room::SOUTH.at)
            .is_none()
    );
}
#[test]
fn rooted_nonmoving_ward_use_is_not_a_yellow_payment_or_a_spell() {
    let mut r = held();
    r.follow("D R2 U3 L4 D5 R9 U R U4 L");
    assert_eq!(r.hero, loc(46, 9, 5));
    let s = r.stats;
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
        let before = save(&r);
        assert!(matches!(
            key::use_key(&mut r.tower, r.hero, &r.stats, rules),
            Err(key::Refusal::Ground)
        ));
        assert_eq!(save(&r), before);
    }
    assert_eq!(
        use_at(&mut r).ok(),
        Some(vec![
            wizard::north_room::SOUTH,
            loc(46, 6, 3),
            wizard::WARD_GATE
        ])
    );
    assert_eq!((r.hero, r.stats), (loc(46, 9, 5), s));
    assert!(!r.tower.has_master_key());
    restore(&mut r);
    assert!(matches!(use_at(&mut r), Err(key::Refusal::NoKey)));
    r.step(Left);
    assert_eq!((r.hero, r.stats.health), (wizard::WARD_GATE, s.health));
    r.step(Left);
    assert_eq!((r.hero, r.stats.health), (loc(46, 7, 5), s.health - 200));
    restore(&mut r);
}
#[test]
fn a_weak_or_assisted_contact_never_pays_the_treasury_blue() {
    let mut r = threshold();
    let old = r.stats;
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
        let before = save(&r);
        r.step_with(Left, rules);
        assert_eq!(save(&r), before);
    }
    r.stats.health = 200;
    assert!(matches!(
        r.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(r.stats.blue_keys, old.blue_keys);
    r.stats.health = 201;
    r.step(Left);
    assert_eq!(r.hero, key::BLUE);
    restore(&mut r);
    r.follow("R4 U R U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 1));
}
#[test]
fn ordinary_path_and_one_real_spend_survive_but_invented_histories_do_not() {
    let mut r = held();
    let now = save(&r);
    let mut old = now.clone();
    old["content"] = json!("tower-f01-f50-v47");
    assert!(load(old).is_err());
    let mut mid = now.clone();
    mid["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!({"floor":46,"at":[4,5]}));
    assert!(load(mid).is_err());
    r.follow("D R2 U3 L4 D5 R9 U R U4 L");
    assert!(use_at(&mut r).is_ok());
    let spent = save(&r);
    for bad in [
        json!([]),
        json!([[8, 5], [8, 5]]),
        json!([[7, 5]]),
        json!([[11, 5]]),
        json!([[8, 0]]),
        json!([[2, 7]]),
    ] {
        let mut v = spent.clone();
        v["master_key"]["doors"] = bad;
        assert!(load(v).is_err());
    }
    let mut wrong = spent.clone();
    wrong["master_key"]["origin"]["at"] = json!([7, 5]);
    assert!(load(wrong).is_err());
    let mut ground = spent;
    ground["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!({"floor":46,"at":[2,3]}));
    assert!(load(ground).is_err());
}

fn return_to_clock(r: &mut Run) {
    r.follow("D R2 U3 L4 D5 R9 U R U9");
    assert_eq!(r.hero, loc(45, 9, 10));
    r.follow("L9 U9 R2 D3 R3 D6");
    assert_eq!(r.hero, loc(41, 5, 1));
    r.follow("U9 D9 R5");
    assert_eq!(r.hero, loc(39, 9, 0));
}

#[test]
fn genuinely_carried_key_opens_only_two_hallways_then_both_real_clock_hands_still_work() {
    use crate::game::clock;
    let mut r = held();
    return_to_clock(&mut r);
    let before = r.stats;
    let hero = r.hero;
    let old = save(&r);
    let doors = vec![loc(39, 3, 1), loc(39, 7, 1)];
    assert_eq!(use_at(&mut r).ok(), Some(doors.clone()));
    assert_eq!((r.hero, r.stats), (hero, before));
    assert!(
        clock::FACE
            .iter()
            .all(|s| r.tower.floor(s.floor).get(s.at) == Some(&Tile::Door(DoorColor::Yellow)))
    );
    assert_eq!(
        r.tower.floor(39).get(clock::BLUE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    restore(&mut r);
    let spent = save(&r);
    assert_eq!(
        spent["master_key"],
        json!({"catalogue":"v50","origin":{"floor":39,"at":[9,0]},"doors":[[3,1],[7,1]]})
    );
    let mut noncanonical = spent.clone();
    noncanonical["master_key"]["doors"] = json!([[7, 1], [3, 1]]);
    assert!(load(noncanonical).is_err());
    // Reinsert a still-closed ordinary door into the snapshot, balancing the
    // wallet too. A partial batch still cannot be claimed.
    let mut partial = spent.clone();
    partial["master_key"]["doors"] = json!([[7, 1]]);
    partial["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!({"floor":39,"at":[3,1]}));
    assert!(load(partial).is_err());
    let mut clock_face = spent.clone();
    clock_face["master_key"]["doors"] = json!([[3, 1], [3, 9], [7, 1]]);
    assert!(load(clock_face).is_err());

    // Actual loose Yellow (2,0), the separate Blue entrance, two real payments.
    r.follow("U L3 D L2 U L2 D L U3");
    assert_eq!(r.hero, clock::BLUE);
    assert_eq!((r.stats.yellow_keys, r.stats.blue_keys), (2, 0));
    r.follow("U R U5 R");
    assert_eq!(save(&r)["clock"], json!({"paid":2}));
    restore(&mut r);
    r.follow("D R2 D");
    assert_eq!(save(&r)["clock"], json!({"paid":34,"mirror":"ground"}));
    assert_eq!(r.stats.yellow_keys, 0);
    restore(&mut r);
    assert!(load(old).unwrap().tower.has_master_key());
}

/// Test navigation uses only observed empty cells and real stair destinations,
/// then issues actual individual moves. No edited hero, money or inventory.
fn walk_cleared(r: &mut Run, target: Location) {
    use std::collections::{HashMap, VecDeque};
    let mut seen = HashMap::from([(r.hero, None)]);
    let mut todo = VecDeque::from([r.hero]);
    while let Some(p) = todo.pop_front() {
        if p == target {
            break;
        }
        for d in [Up, Down, Left, Right] {
            let at = p.at.step(d);
            if !at.in_bounds() {
                continue;
            }
            let n = Location { at, ..p };
            let dest = match r.tower.floor(p.floor).get(at) {
                None => n,
                Some(Tile::Stairs(_)) => match r.tower.landing(n) {
                    Some(q) => q,
                    None => continue,
                },
                _ => continue,
            };
            if let std::collections::hash_map::Entry::Vacant(slot) = seen.entry(dest) {
                slot.insert(Some((p, d)));
                todo.push_back(dest);
            }
        }
    }
    let mut rev = Vec::new();
    let mut at = target;
    while at != r.hero {
        let (p, d) = seen
            .get(&at)
            .and_then(|v| *v)
            .unwrap_or_else(|| panic!("no cleared route {:?} to {target:?}", r.hero));
        rev.push((d, at));
        at = p;
    }
    for (d, p) in rev.into_iter().rev() {
        let result = r.step(d);
        assert_eq!(r.hero, p, "blocked on cleared route: {result:?}");
    }
}
#[test]
fn f47_can_genuinely_precede_the_pocket_and_can_follow_a_portable_f43_use() {
    use crate::game::tower::f47_treasury as f;
    let mut first = start();
    first.follow("D4 R2 U2 R R R D3 R D L");
    assert_eq!(first.hero, f::ATTACK);
    let base = Tower::bundled().unwrap();
    let goal = f::Goal::new(&base, &first.tower, first.hero, false, false, 242);
    key::verify_cash_and_named_order(&first.tower, &base, &goal);
    first.follow("U4 L2 D2 L2 U4");
    assert_eq!(first.hero, loc(47, 0, 9));
    first.follow("R U R6 D5 R3 D2 L3 D3 R3 U9 R D8 L D L4 L5 U5 R4 D3 L2 U");
    assert!(first.tower.has_master_key());
    restore(&mut first);
    first.follow("D R2 U3 L4 D5 R9 U R U4 L");
    assert!(use_at(&mut first).is_ok());
    restore(&mut first);
    let mut second = held();
    second.follow("D R2 U3 L4 D5 R9 U R U9 L9");
    assert_eq!(second.hero, loc(43, 0, 1));
    let targets = use_at(&mut second).ok().unwrap();
    assert_eq!(targets, vec![loc(43, 6, 10), loc(43, 7, 10)]);
    restore(&mut second);
    walk_cleared(&mut second, f::MOUTH);
    second.follow("R R D2 R R R U L");
    assert_eq!(second.hero, f::BLUE_KEY);
    restore(&mut second);
}
#[test]
fn older_genuine_clock_phases_and_an_earned_zero_target_survive_the_other_quest() {
    use crate::game::clock;
    let mut r = super::clock_mirror::entrance();
    // Previously this real player had unlocked every hallway while walking
    // to the separate Blue. F46 does not retrospectively issue four keys.
    walk_cleared(&mut r, loc(46, 9, 0));
    r.follow("L4 L5 U5 R4 D3 L2 U");
    assert!(r.tower.has_master_key());
    restore(&mut r);
    walk_cleared(&mut r, clock::BLUE);
    let source = save(&r);
    for (route, paid) in [
        ("", 0),
        ("U R U5 R", 2),
        ("U3", 64),
        ("U R U5 R D R2 D", 34),
    ] {
        let mut branch = load(source.clone()).unwrap();
        branch.follow(route);
        let captured = save(&branch);
        assert_eq!(captured["clock"]["paid"].as_u64().unwrap_or(0), paid);
        assert!(matches!(use_at(&mut branch), Err(key::Refusal::NoDoors)));
        restore(&mut branch);
        assert_eq!(save(&branch), captured);
        assert!(branch.tower.has_master_key());
    }
}
#[test]
fn ordinary_melee_and_blue_refuse_without_leaking_spend_reward_or_needed_return_hp() {
    use crate::game::stats::MAX_SAVED_STAT;
    let mut r = threshold();
    let b = r.stats.blue_keys;
    r.stats.blue_keys = 0;
    let old = save(&r);
    assert!(matches!(r.step(Left), ActionResult::LockedDoor { .. }));
    assert_eq!(save(&r), old);
    r.stats.blue_keys = b;
    r.follow("L2");
    assert_eq!(r.hero, loc(46, 4, 0));
    let gold = r.stats.gold;
    r.stats.gold = MAX_SAVED_STAT;
    let old = save(&r);
    assert!(matches!(r.step(Left), ActionResult::CombatRewardLimit));
    assert_eq!(save(&r), old);
    r.stats.gold = gold;
    r.follow("L4 U5 R4 D");
    assert_eq!(r.hero, loc(46, 4, 4));
    r.stats.health = 259;
    let old = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), old);
    r.stats.health = 260;
    r.step(Down);
    assert_eq!((r.hero, r.stats.health), (loc(46, 4, 3), 201));
    restore(&mut r);
}
#[test]
fn one_fresh_playing_input_emits_one_unlock_and_cold_load_emits_none() {
    use crate::game::TurnSound;
    use bevy::prelude::KeyCode::{ArrowLeft, F5, F9, KeyY};
    let mut r = held();
    r.follow("D R2 U3 L4 D5 R9 U R U4 L");
    let held = save(&r);
    let mut t = super::boss_playback::Trial::new(&held);
    assert_eq!(t.frame(16, &[KeyY, ArrowLeft]), [TurnSound::Unlock]);
    assert!(t.frame(16, &[F5]).is_empty());
    assert!(!t.app.world().resource::<Tower>().has_master_key());
    let stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&t.path).unwrap()).unwrap();
    assert_eq!(stored["hero"], held["hero"]);
    assert_eq!(stored["stats"], held["stats"]);
    #[cfg(not(feature = "dev-tools"))]
    assert_eq!(
        stored["master_key"]["doors"],
        json!([[2, 7], [6, 3], [8, 5]])
    );
    #[cfg(feature = "dev-tools")]
    assert_eq!(stored, held, "developer builds cannot write F5");
    assert!(t.frame(16, &[KeyY]).is_empty());
    assert!(t.frame(16, &[F9, KeyY]).is_empty());
    assert_eq!(
        t.app.world().resource::<Tower>().has_master_key(),
        cfg!(feature = "dev-tools")
    );
    assert!(t.frame(16, &[F5]).is_empty());
    let reloaded: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&t.path).unwrap()).unwrap();
    assert_eq!(reloaded, stored);
}

#[test]
fn master_key_counts_old_unaffected_returns_but_never_behind_its_own_reclosed_door() {
    use crate::game::{guard_cache::REWARDS, tower::foothold::WEST_DOOR};
    let base = Tower::bundled().unwrap();
    let old = load(super::guard_cache::floor34_slot()).unwrap();
    let claimed = REWARDS[1..]
        .iter()
        .filter(|s| old.tower.floor(34).get(s.at).is_none())
        .count() as i64;
    assert!(claimed > 0);
    assert_eq!(
        key::old_ground_credits(&old.tower, &base, &REWARDS[1..]),
        claimed
    );
    let mut r = super::bottom_cache::mouth();
    r.follow("D2 R2");
    restore(&mut r);
    let sources = [loc(42, 0, 0), loc(42, 1, 0), loc(42, 1, 2), loc(42, 2, 2)];
    assert_eq!(key::old_ground_credits(&r.tower, &base, &sources), 4);
    r.tower.set(WEST_DOOR, Tile::Door(DoorColor::Yellow));
    assert_eq!(key::old_ground_credits(&r.tower, &base, &sources), 0);
}

#[test]
fn master_key_cannot_borrow_an_earlier_stair_from_its_own_later_batch() {
    let r = held();
    let mut v = save(&r);
    let base = Tower::bundled().unwrap();
    let f = base.start.floor;
    assert_eq!(f, 1);
    let mut doors = Vec::new();
    for (at, tile) in base.floor(f).iter() {
        if *tile != Tile::Door(DoorColor::Yellow) {
            continue;
        }
        let s = Location { floor: f, at };
        doors.push(at);
        if r.tower.floor(f).get(at).is_none() {
            let prior = v["stats"]["yellow_keys"].as_u64().unwrap();
            v["stats"]["yellow_keys"] = json!(prior + 1);
        } else {
            super::upper_corridors::append(&mut v, s, "empty");
        }
    }
    doors.sort_unstable();
    v["master_key"] = json!({"origin":base.start,"doors":doors});
    let message = load(v)
        .err()
        .expect("borrowed first-floor approach")
        .to_string();
    assert_eq!(
        message,
        "F46 treasury lacks an independently funded earlier route"
    );
}
