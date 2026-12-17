//! The ordinary replay earns the F37 northeast Red instead of the Bomb.
//! Only the explicitly marked threshold and corrupt-file tests alter state.
use super::checkpoints::restore;
use super::east_approach::{CacheRoute, entrance};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, guard_gate::F49_LOWER, wizard};
use serde_json::{Value, json};
use std::{cmp::Reverse, collections::BinaryHeap, sync::OnceLock};

fn funded_stair() -> Run {
    stair(false)
}

pub(super) fn strong_stair() -> Run {
    stair(true)
}

fn stair(strong: bool) -> Run {
    static RED: OnceLock<Value> = OnceLock::new();
    static HIGHS: OnceLock<Value> = OnceLock::new();
    let v6 = (if strong { &HIGHS } else { &RED }).get_or_init(|| {
        let route = if strong {
            CacheRoute::FundF49Highs
        } else {
            CacheRoute::FundF49Red
        };
        let mut r = entrance(route);
        r.follow("L2 U3 R3 U2 L3 U4");
        assert!(!r.stats.has_bomb);
        assert!(matches!(r.step(Up), ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost, gold_gained: 90 }, ..
        } if hp_lost == if strong { 396 } else { 994 }));
        r.follow("R3 D2 U2 L10 U9 L6 D4 L4 D5");
        assert_eq!(r.hero, loc(48, 0, 1));
        assert_eq!(
            (
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold,
                r.stats.yellow_keys,
                r.stats.blue_keys,
                r.stats.red_keys
            ),
            if strong {
                (2536, 192, 251, 553, 1, 0, 1)
            } else {
                (787, 157, 241, 1053, 1, 0, 1)
            }
        );
        let mut slot = save(&r);
        slot["content"] = json!("tower-f01-f48-v6");
        slot
    });
    load(v6.clone()).unwrap()
}

#[test]
fn a_real_red_opens_exactly_one_door_then_the_live_west_ward_charges_only_on_arrival() {
    let mut r = funded_stair();
    let entry = r.stats;
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(49,1,0)));
    assert_eq!(r.stats, entry);
    let mut expected = save(&r);
    assert!(
        matches!(r.step(Right), ActionResult::OpenedDoor {color: DoorColor::Red, at} if at == [2,0].into())
    );
    append(&mut expected, wizard::RED_GATE, "empty");
    expected["stats"]["red_keys"] = json!(0);
    expected["hero"] = json!(loc(49, 2, 0));
    assert_eq!(save(&r), expected);
    r.follow("R");
    restore(&mut r);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    let ward = save(&r);
    assert_eq!((r.hero, r.stats.health), (loc(49, 4, 0), 587));
    restore(&mut r);
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 14 }
    ));
    assert_eq!(save(&r), ward);
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerDies { hp_needed: 387 },
            ..
        }
    ));
    assert_eq!(save(&r), ward);
    r.follow("L4");
    assert_eq!((r.hero, r.stats.health), (loc(48, 0, 1), 587));
    r.follow("D R L2");
    assert_eq!((r.hero, r.stats.red_keys), (loc(48, 0, 1), 0));
    r.follow("U5 R4 U4 R6 D10 R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(45, 9, 10), 187, 1053)
    );
    restore(&mut r);
}

// Independent oracle: walk only already-open cells, never fight, and pay the
// cardinal spell on each actual step. The starting tile is not charged again.
fn walk_home(floor: &Floor, from: TilePos) -> i32 {
    let mut queue = BinaryHeap::from([Reverse((0, from))]);
    let mut seen = HashSet::new();
    while let Some(Reverse((loss, at))) = queue.pop() {
        if at == [1, 0].into() {
            return loss;
        }
        if !seen.insert(at) {
            continue;
        }
        for dir in [Up, Down, Left, Right] {
            let next = at.step(dir);
            if next.in_bounds() && floor.get(next).is_none() {
                queue.push(Reverse((loss + incoming(floor, next), next)));
            }
        }
    }
    panic!("no return from {from:?}")
}

fn incoming(floor: &Floor, at: TilePos) -> i32 {
    200 * [Up, Down, Left, Right]
        .into_iter()
        .filter(|&dir| matches!(floor.get(at.step(dir)),Some(Tile::Enemy(e)) if e.id == 27))
        .count() as i32
}

#[test]
fn every_open_cell_and_high_pair_state_preserves_the_exact_walk_home() {
    let mut r = Run::new(); // Geometry/HP thresholds only.
    super::super::f47_passage::open_eastern_test_route(&mut r.tower);
    r.tower.clear(wizard::RED_GATE);
    let west = loc(49, 4, 1);
    let east = loc(49, 6, 1);
    let high = *r.tower.floor(49).get(west.at).unwrap();
    for (w, e) in [(true, true), (true, false), (false, true), (false, false)] {
        for (site, alive) in [(west, w), (east, e)] {
            if alive {
                r.tower.set(site, high);
            } else {
                r.tower.clear(site);
            }
        }
        let floor = r.tower.floor(49);
        let squares = (1..=10)
            .map(|x| loc(49, x, 0))
            .chain((4..=6).map(|x| loc(49, x, 1)))
            .filter(|s| floor.get(s.at).is_none());
        for s in squares {
            // With the F48 guards still live, both supply doors shut and
            // all earlier casters live, this real return pad needs 2*(400+1).
            let standing = 802 + walk_home(floor, s.at);
            let hit = incoming(floor, s.at);
            r.stats.health = standing - 1;
            assert!(!wizard::can_retreat(&r.tower, s, &r.stats));
            r.stats.health += 1;
            assert!(wizard::can_retreat(&r.tower, s, &r.stats));
            r.stats.health = standing + hit - 1;
            assert_eq!(
                wizard::arrival(&r.tower, s, &r.stats, 0, None),
                Err(1),
                "{s:?} w={w} e={e}"
            );
            r.stats.health += 1;
            assert_eq!(wizard::arrival(&r.tower, s, &r.stats, 0, None), Ok(hit));
        }
    }
}

#[test]
fn a_melee_kill_changes_only_its_own_spell_and_cannot_start_the_later_event() {
    for first in [4, 6] {
        let mut r = funded_stair();
        r.follow("D R"); // The gate has actually been paid.
        let mut gold = r.stats.gold;
        // Boundary fixture: both Highs live; this is not native combat evidence.
        let other = 10 - first;
        for x in [first, other] {
            r.hero = loc(49, x, 0);
            let west_lives = x == 6 && first == 6;
            let reserve = if west_lives { 601 } else { 401 };
            r.stats.health = reserve + 973 - 1;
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
                        hp_lost: 973,
                        gold_gained: 90
                    },
                    opened_gate,
                    dialogue: None,
                    ..
                } if opened_gate == (x == other).then_some(GateOpening::One(F49_LOWER))
            ));
            gold += 90;
            assert_eq!(
                (r.hero, r.stats.health, r.stats.gold),
                (loc(49, x, 1), reserve, gold)
            );
            restore(&mut r);
        }
        r.step(if other == 4 { Right } else { Left });
        assert_eq!((r.hero, r.stats.health), (loc(49, 5, 1), 401));
        r.follow("U2"); // The released lower seal, then the two Knights' vestibule.
        assert_eq!(r.hero, loc(49, 5, 3));
        assert!(matches!(
            r.step(Up),
            ActionResult::BlockedBy {
                blocker: Blocker::MagicDoor
            }
        ));
        r.follow("D3 L5");
        assert_eq!((r.hero, r.stats.health), (loc(48, 0, 1), 401));
        restore(&mut r);
    }
}

#[test]
fn f49_is_rooted_in_the_old_stair_not_just_a_balanced_looking_key_or_a_fresh_floor_seed() {
    let mut r = funded_stair();
    let old = save(&r);
    r.follow("D");
    let closed = save(&r);
    r.follow("R2");
    let paid = save(&r);
    #[track_caller]
    fn deny(slot: Value) {
        assert!(load(slot).is_err());
    }
    for (x, y) in [(3, 0), (5, 1), (4, 3), (5, 5), (5, 7)] {
        let mut forged = closed.clone();
        forged["hero"] = json!(loc(49, x, y));
        deny(forged);
    }
    for s in [
        loc(49, 5, 2),
        loc(49, 4, 3),
        loc(49, 5, 4),
        loc(49, 5, 5),
        loc(49, 0, 0),
        loc(50, 1, 0),
    ] {
        let mut forged = paid.clone();
        append(&mut forged, s, "empty");
        deny(forged);
    }
    let mut isolated = paid.clone();
    isolated["hero"] = old["hero"].clone();
    isolated["hero"]["at"] = json!([0, 3]); // back on F48, a living Apprentice severs the F49 approach.
    isolated["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(loc(48, 0, 2)));
    deny(isolated);
    for (rev, mut slot) in [(6, closed.clone()), (6, paid.clone()), (5, closed.clone())] {
        slot["content"] = json!(format!("tower-f01-f48-v{rev}"));
        if slot["stats"]["red_keys"] == 0 {
            slot["hero"] = old["hero"].clone();
        }
        deny(slot);
    }
    let mut refund = paid.clone();
    refund["stats"]["red_keys"] = json!(1);
    deny(refund);
    let mut no_key = paid.clone();
    no_key["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(loc(37, 6, 6)));
    // Removing the actual only spare key must invalidate the paid F49 door.
    deny(no_key);
    let mut stranded = paid;
    stranded["hero"] = json!(loc(49, 5, 0));
    stranded["stats"]["health"] = json!(600);
    deny(stranded.clone());
    stranded["stats"]["health"] = json!(601);
    assert!(load(stranded).is_ok());
    let mut impossible = closed;
    append(&mut impossible, loc(49, 4, 1), "empty");
    deny(impossible);
}

#[test]
fn both_stairs_and_all_48_source_rows_are_literal_and_the_center_is_not_the_entrance() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let rows: Vec<_> = map.into_iter().filter(|m| m.level == 49).collect();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let build = |rows: &[_]| {
        read_floor(
            49,
            rows,
            &stats,
            &properties(),
            loc(3, 0, 0),
            loc(10, 0, 0),
            loc(15, 0, 0),
        )
    };
    let (mut floor, at) = build(&rows).unwrap();
    assert_eq!(
        (rows.len(), floor.iter().count(), at),
        (48, 47, [1, 0].into())
    );
    for i in 0..rows.len() {
        let mut missing = rows.clone();
        missing.remove(i);
        assert!(build(&missing).is_err());
        let mut moved = rows.clone();
        moved[i].point.x += 0.5;
        assert!(build(&moved).is_err());
    }
    let mut swapped = rows.clone();
    swapped.iter_mut().find(|r| r.id == 35).unwrap().id = 4;
    assert!(build(&swapped).is_err());
    let mut dupe = rows.clone();
    dupe.push(rows[0]);
    assert!(build(&dupe).is_err());
    assert_eq!(floor.get([0, 0].into()), Some(&Tile::Stairs(Stair::Down)));
    assert_eq!(floor.get([2, 0].into()), Some(&Tile::Door(DoorColor::Red)));
    for y in [2, 4] {
        assert_eq!(
            floor.get([5, y].into()),
            Some(&Tile::Blocker(Blocker::MagicDoor))
        );
    }
    for x in [4, 6] {
        assert!(matches!(floor.get([x,3].into()),Some(Tile::Enemy(e)) if e.id==30));
        assert!(matches!(floor.get([x,1].into()),Some(Tile::Enemy(e)) if e.id==27));
    }
    assert_eq!(
        floor.get([5, 5].into()),
        Some(&Tile::Blocker(Blocker::SorcererTrigger))
    );
    for p in [[2, 0], [4, 1], [6, 1], [5, 2]] {
        floor.remove(p.into());
    }
    let mut seen = HashSet::new();
    let mut todo = vec![at];
    while let Some(p) = todo.pop() {
        if !p.in_bounds() || floor.get(p).is_some() || !seen.insert(p) {
            continue;
        }
        todo.extend([Up, Down, Left, Right].map(|d| p.step(d)));
    }
    let expected = (1..=10)
        .map(|x| TilePos::new(x, 0))
        .chain((4..=6).map(|x| TilePos::new(x, 1)))
        .chain([[5, 2].into(), [5, 3].into()])
        .collect();
    assert_eq!(seen, expected);
    let t = &funded_stair().tower;
    assert_eq!(t.landing(loc(48, 0, 0)), Some(loc(49, 1, 0)));
    assert_eq!(t.landing(loc(49, 0, 0)), Some(loc(48, 0, 1)));
    // The final chamber is a one-way F24 event, never a new F49 stair.
    assert!(t.links.values().all(|dest| dest.floor != 50));
}

#[test]
fn both_landing_directions_and_red_payment_check_the_whole_return_before_mutating() {
    let mut r = funded_stair();
    for (from, dest, dir, red) in [
        (loc(48, 0, 1), loc(49, 1, 0), Down, false),
        (loc(49, 1, 0), loc(48, 0, 1), Left, false),
        (loc(49, 1, 0), wizard::RED_GATE, Right, true),
    ] {
        // Boundary fixture: 400 cannot walk home, 401 can.
        r.hero = from;
        r.stats.health = 400;
        let before = r.stats;
        assert!(matches!(
            r.step(dir),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats), (from, before));
        assert_eq!(
            r.tower.floor(49).get(wizard::RED_GATE.at),
            Some(&Tile::Door(DoorColor::Red))
        );
        r.stats.health += 1;
        let action = r.step(dir);
        assert!(if red {
            matches!(
                action,
                ActionResult::OpenedDoor {
                    color: DoorColor::Red,
                    ..
                }
            )
        } else {
            matches!(action, ActionResult::ChangedFloor { .. })
        });
        assert_eq!(
            (r.hero, r.stats.health, r.stats.red_keys),
            (dest, 401, u32::from(!red))
        );
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_cannot_phase_the_red_gate_or_either_row_of_courtyard_masonry() {
    let mut r = funded_stair();
    let powers = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    r.follow("D");
    r.stats.red_keys = 0; // Deliberate boundary on the earned-key replay.
    assert!(matches!(
        r.step_with(Right, powers),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    assert!(matches!(r.step_with(Up, powers), ActionResult::Bumped));
    assert_eq!(r.hero, loc(49, 1, 0));
    r.stats.red_keys = 1;
    r.stats.health = 5000;
    for _ in 0..2 {
        r.step_with(Right, powers);
    }
    assert_eq!(r.stats.red_keys, 0);
    assert!(matches!(r.step_with(Up, powers), ActionResult::Bumped));
    r.step_with(Right, powers);
    r.step_with(Right, powers);
    assert!(matches!(
        r.step_with(Up, powers),
        ActionResult::WizardPulse { hp_lost: 400 }
    ));
    assert!(matches!(
        r.step_with(Up, powers),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert_eq!(r.hero, loc(49, 5, 1));
}
