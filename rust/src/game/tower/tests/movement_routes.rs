//! Neither route needs dev mode, a gifted stat, or a farewell to the F35 thief.
use super::checkpoints::restore;
use super::late_rescue::floor35_slot;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    late_thief::{FRIEND, JAIL, WALL},
    story::{
        MOVEMENT_GUIDE,
        StoryBeat::{DragonFarewell, MovementHint},
    },
};
use serde_json::json;

fn ledger(r: &Run, pos: [i32; 2], hp: i32, gold: i32, yellows: u32) {
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(36, pos[0], pos[1]), hp, gold, yellows)
    );
    assert_eq!(
        (
            r.stats.attack,
            r.stats.defense,
            r.stats.blue_keys,
            r.stats.red_keys,
            r.stats.has_cross
        ),
        (130, 141, 0, 1, true)
    );
}

fn enter() -> Run {
    let old = floor35_slot();
    let mut r = load(old.clone()).unwrap();
    let mut expected = old;
    expected["content"] = json!(checkpoint::CONTENT);
    assert_eq!(
        save(&r),
        expected,
        "the original F35 board migrates without changes"
    );
    assert_eq!(r.tower.floor(35).get([10, 9].into()), Some(&Tile::Wall));
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(36,10,9)));
    ledger(&r, [10, 9], 2712, 2042, 3);
    assert_eq!(
        r.tower.floor(35).get(FRIEND.at),
        Some(&Tile::Story(DragonFarewell))
    );
    assert_eq!(r.tower.floor(2).get(JAIL.at), None);
    assert_eq!(r.tower.floor(35).get(WALL.at), None);
    restore(&mut r);
    r
}

#[test]
fn two_paid_doors_reach_the_southern_hall_and_earned_supplies_stay_collected() {
    let mut r = enter();
    r.follow("L U L4");
    ledger(&r, [5, 10], 2712, 2072, 3);
    r.follow("D4"); // first door + Ghost Warrior
    ledger(&r, [5, 6], 2634, 2107, 2);
    restore(&mut r);
    r.follow("D6"); // Knight + second door
    ledger(&r, [5, 0], 2100, 2172, 1);
    assert!(matches!(
        r.step(Left),
        ActionResult::PickedUp {
            item: ItemKind::YellowKey,
            ..
        }
    ));
    r.follow("L3");
    ledger(&r, [1, 0], 1923, 2217, 2);
    assert!(matches!(
        r.step(Left),
        ActionResult::PickedUp {
            item: ItemKind::LARGE_POTION,
            ..
        }
    ));
    ledger(&r, [0, 0], 2423, 2217, 2);
    restore(&mut r);
    r.follow("R9");
    ledger(&r, [9, 0], 1884, 2302, 2);
    assert_eq!(r.tower.landing(loc(36, 10, 0)), Some(loc(37, 10, 1)));
    ledger(&r, [9, 0], 1884, 2302, 2);
    r.follow("L4 U10 R5");
    assert_eq!(r.hero, loc(35, 9, 10)); // source landing (10,9) is solid
    assert_eq!(
        r.tower.floor(35).get(FRIEND.at),
        Some(&Tile::Story(DragonFarewell))
    );
    r.step(Right);
    ledger(&r, [10, 9], 1884, 2302, 2);
    restore(&mut r);
    for at in [[5, 9], [5, 6], [5, 4], [5, 1], [4, 0], [0, 0]] {
        assert_eq!(r.tower.floor(36).get(at.into()), None, "respawn at {at:?}");
    }
    assert_eq!(
        r.tower.floor(36).get(MOVEMENT_GUIDE.at),
        Some(&Tile::Story(MovementHint))
    );
}

#[test]
fn eastern_fights_need_no_keys_and_the_old_man_leaves_only_when_confirmed() {
    let mut r = enter();
    r.follow("D3");
    ledger(&r, [10, 6], 2173, 2127, 3); // ordinary Ghost and Two-Handed Swordsman
    r.follow("D5");
    ledger(&r, [10, 1], 1639, 2192, 3);
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(37, 10, 1)));
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(36, 10, 1)));
    ledger(&r, [10, 1], 1639, 2192, 3);
    for at in [[5, 9], [5, 1], [1, 5], [9, 5]] {
        assert_eq!(
            r.tower.floor(36).get(at.into()),
            Some(&Tile::Door(DoorColor::Yellow))
        );
    }
    restore(&mut r);

    let mut r = enter();
    assert!(r.confirm(MovementHint).is_none());
    r.follow("L U L8");
    ledger(&r, [1, 10], 2535, 2117, 3);
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::Dialogue(MovementHint)));
    assert_eq!(
        save(&r),
        before,
        "bumping the guide does not claim a reward or dismiss him"
    );
    assert_eq!(r.confirm(MovementHint), Some(vec![MOVEMENT_GUIDE]));
    assert!(r.confirm(MovementHint).is_none());
    ledger(&r, [1, 10], 2535, 2117, 3);
    restore(&mut r);
    assert!(matches!(r.step(Left), ActionResult::Moved { .. }));
    assert_eq!(
        load(before).unwrap().tower.floor(36).get(MOVEMENT_GUIDE.at),
        Some(&Tile::Story(MovementHint))
    );
}

#[test]
fn departure_already_recorded_in_a_floor35_save_is_not_reversed_on_either_stair() {
    let mut r = load(floor35_slot()).unwrap();
    r.follow("L5 D L4 D9 R2 U2 R3 D");
    assert_eq!(r.confirm(DragonFarewell), Some(vec![FRIEND]));
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f35-v1");
    let mut r = load(old).unwrap();
    r.follow("U L3 D2 L2 U9 R4 U R6"); // already-open F35 perimeter, then the stair
    ledger(&r, [10, 9], 2712, 2042, 3);
    r.step(Up);
    assert_eq!(r.hero, loc(35, 9, 10));
    assert_eq!(r.tower.floor(35).get(FRIEND.at), None);
    assert_eq!(r.tower.floor(2).get(JAIL.at), None);
    restore(&mut r);
}

#[test]
fn old_floor_limits_unreached_cells_wrong_routes_and_false_quest_stages_are_rejected() {
    let r = enter();
    let fresh = save(&r);
    let mut bad = fresh.clone();
    bad["content"] = json!("tower-f01-f35-v1");
    assert!(
        load(bad).is_err(),
        "F36 hero alone is too high even with no F36 deltas"
    );
    for s in [loc(36, 0, 0), loc(36, 4, 0), loc(36, 5, 4), MOVEMENT_GUIDE] {
        let mut bad = fresh.clone();
        append(&mut bad, s, "empty");
        assert!(load(bad).is_err(), "unreachable or unfunded removal {s:?}");
    }
    for hero in [loc(35, 10, 9), loc(36, 5, 5), loc(36, 10, 0), loc(37, 9, 0)] {
        let mut bad = fresh.clone();
        bad["hero"] = json!(hero);
        assert!(load(bad).is_err(), "unreachable hero {hero:?}");
    }
    let mut bad = fresh.clone();
    append(&mut bad, JAIL, "jailed_again");
    assert!(
        load(bad).is_err(),
        "same late thief in the prison and upstairs"
    );
    let mut bad = fresh.clone();
    bad["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(WALL));
    assert!(
        load(bad).is_err(),
        "cannot visit F36 without the F35 passage"
    );
    let mut bad = fresh.clone();
    bad["stats"]["red_keys"] = json!(0);
    assert!(load(bad).is_err(), "unexplained red-key charge");

    let mut r = load(fresh).unwrap();
    r.follow("L U L4 D10");
    let paid = save(&r);
    let mut bad = paid.clone();
    bad["stats"]["yellow_keys"] = json!(2);
    assert!(load(bad).is_err(), "only one key charged for two doors");
    let mut bad = paid;
    bad["content"] = json!("tower-f01-f35-v1");
    bad["hero"] = json!(loc(35, 9, 10));
    assert!(
        load(bad).is_err(),
        "legacy hero cannot smuggle modern board deltas"
    );
}
