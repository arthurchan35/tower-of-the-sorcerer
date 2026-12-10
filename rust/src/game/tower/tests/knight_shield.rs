//! Replay both real F37 itineraries, including the optional F31 key purchase.
use super::checkpoints::restore;
use super::key_bundle::{at_counter, back_to_floor36, previous_floor36};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, Shield,
    shield_trap::{PLATE, SHIELD, SOUTH, WALL},
    story::StoryBeat::{EarthquakeHint, KeyBundleOffer, KeyBundleTip},
};
use serde_json::{Value, json};

pub(super) fn at_stair(west: bool) -> Run {
    let mut r = if west {
        let mut r = bought_bundle();
        r.follow("R L D L8");
        r.step(Left);
        r.confirm(EarthquakeHint).unwrap();
        r.follow("U L U8 R U R9 L9");
        r
    } else {
        let mut r = load(previous_floor36()).unwrap();
        r.follow("R U9 L9");
        r
    };
    assert_eq!(r.hero, loc(37, 1, 10));
    assert_eq!(r.stats.health, if west { 2152 } else { 600 });
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f37-v1");
    r = load(old.clone()).unwrap();
    old["content"] = json!(checkpoint::CONTENT);
    assert_eq!(save(&r), old);
    r
}

fn bought_bundle() -> Run {
    let mut r = at_counter();
    r.confirm(KeyBundleOffer).unwrap();
    r.confirm(KeyBundleTip).unwrap();
    back_to_floor36(&mut r);
    r
}

fn omit(slot: &mut Value, at: Location) {
    slot["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(at));
}

fn tile(r: &Run, at: Location) -> Option<Tile> {
    r.tower.floor(at.floor).get(at.at).copied()
}

#[test]
fn earned_red_funds_the_southern_route_and_either_guard_order_opens_one_gate() {
    let mut r = at_stair(true);
    let mut unfunded = save(&r);
    omit(&mut unfunded, loc(8, 9, 9));
    unfunded["stats"]["red_keys"] = json!(0);
    assert!(load(unfunded).is_err(), "F34 cannot retroactively fund F20");
    r.follow("L R4 D U R4");
    let before = save(&r);
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(39, 10, 9)));
    assert!(matches!(r.step(Up), ActionResult::ChangedFloor { to } if to == loc(38, 9, 10)));
    assert_eq!(save(&r), before);
    r.follow("D R D9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(38, 10, 0), 2496, 1587, 3)
    );
    r.follow("L9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
        (loc(38, 1, 0), 1780, 1705, 1)
    );
    let south = save(&r);
    for (first, across, back) in [(Left, Right, Left), (Right, Left, Right)] {
        r = load(south.clone()).unwrap();
        r.step(first);
        assert!(matches!(
            r.step(Up),
            ActionResult::Fought {
                opened_gate: None,
                ..
            }
        ));
        restore(&mut r);
        assert_eq!(tile(&r, SOUTH), Some(Tile::Blocker(Blocker::MagicDoor)));
        r.step(across);
        assert!(matches!(r.step(across), ActionResult::Fought {
            opened_gate: Some(GateOpening::One(s)), .. } if s == SOUTH));
        restore(&mut r);
        r.step(back);
        r.follow("U2");
        assert!(matches!(
            r.step(Up),
            ActionResult::PickedUp {
                item: ItemKind::Shield {
                    kind: Shield::KnightShield,
                    defense_bonus: 40
                },
                ..
            }
        ));
        assert_eq!(r.hero, SHIELD);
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
            (1468, 130, 181, 1905, 1, 0, 0)
        );
        restore(&mut r);
        let before = save(&r);
        assert!(matches!(r.step(Up), ActionResult::ShieldTrapSprung));
        let mut expected = before;
        expected["hero"] = json!(PLATE);
        append(&mut expected, PLATE, "empty");
        append(&mut expected, WALL, "wall");
        assert_eq!(save(&r), expected, "exactly the authored pressure pair");
        restore(&mut r);
        assert!(matches!(r.step(Up), ActionResult::Bumped));
        let earned = r.stats;
        r.follow("D5 R9 U9 L U L9");
        assert_eq!((r.hero, r.stats), (loc(37, 1, 10), earned));
        restore(&mut r);
        r.step(Left);
        assert_eq!(tile(&r, WALL), Some(Tile::Wall));
        assert_eq!(tile(&r, SHIELD), None);
    }
}

#[test]
fn northern_refusal_is_atomic_and_old_or_forged_cells_cannot_open_the_prize_room() {
    let mut r = at_stair(false);
    let old = save(&r);
    r.follow("L D L D2 R D");
    assert_eq!((r.hero, r.stats.health, r.stats.gold), (WALL, 522, 2567));
    let before = save(&r);
    assert!(matches!(r.step(Down), ActionResult::ShieldTrapNeedsKeys(3)));
    assert_eq!(save(&r), before);
    for pair in [
        vec![(PLATE, "empty")],
        vec![(WALL, "wall")],
        vec![(PLATE, "empty"), (WALL, "wall")],
        vec![
            (loc(38, 0, 1), "empty"),
            (loc(38, 2, 1), "empty"),
            (SOUTH, "empty"),
        ],
    ] {
        let mut bad = before.clone();
        bad["hero"] = json!(PLATE);
        for (site, value) in pair {
            append(&mut bad, site, value);
        }
        assert!(load(bad).is_err());
    }
    let mut fake_shield = before.clone();
    fake_shield["stats"]["shield"] = json!("knight_shield");
    assert!(
        load(fake_shield.clone()).is_err(),
        "equipped an uncollected shield"
    );
    append(&mut fake_shield, SHIELD, "empty");
    assert!(
        load(fake_shield).is_err(),
        "collected through an untriggered plate"
    );
    for header in ["tower-f01-f37-v1", "tower-f01-f36-v2", "tower-f01-f36-v1"] {
        let mut bad = old.clone();
        bad["hero"] = json!(loc(1, 5, 0));
        bad["content"] = json!(header);
        bad["stats"]["shield"] = json!("knight_shield");
        assert!(load(bad).is_err());
        let mut bad = before.clone();
        bad["content"] = json!(header);
        assert!(load(bad).is_err());
    }
    r.follow("U L U2 R U L");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(37, 1, 10), 522, 2567)
    );
    restore(&mut r);
}

// Focused stockpile fixture: leave both optional F20 blue side chambers
// unlooted (even their yellow keys), and buy the real F31 bundle. All three
// blue keys are accounted for by the normal checkpoint ledger, not free keys.
fn at_north_with_three() -> Run {
    let mut r = bought_bundle();
    r.follow("R U9 L9 L D L D2 R D");
    assert_eq!((r.hero, r.stats.blue_keys), (WALL, 1));
    let mut v = save(&r);
    v["cells"].as_array_mut().unwrap().retain(|d| {
        let site: Location = serde_json::from_value(d["site"].clone()).unwrap();
        site.floor != 20 || site.at.row < 5 || (2..=8).contains(&site.at.col)
    });
    v["stats"]["blue_keys"] = json!(3);
    v["stats"]["yellow_keys"] = json!(r.stats.yellow_keys - 2);
    load(v).unwrap()
}

#[test]
fn a_funded_northern_route_restarts_between_payments_and_both_warriors() {
    let mut r = at_north_with_three();
    r.stats.health = 114; // the shield leaves 57 damage per Warrior
    let before = save(&r);
    assert!(matches!(r.step(Down), ActionResult::ShieldTrapUnsafeFight));
    assert_eq!(save(&r), before);
    r.stats.health += 1;
    assert!(matches!(r.step(Down), ActionResult::ShieldTrapSprung));
    restore(&mut r);
    let committed = save(&r);
    let mut outside = committed.clone();
    outside["hero"] = json!(loc(37, 1, 10));
    assert!(
        load(outside).is_err(),
        "cannot leave a closed pocket without opening a way out"
    );
    let mut forged = committed;
    // A disconnected hero cannot seed the pocket without first traversing the Ghost.
    omit(&mut forged, loc(38, 0, 8));
    assert!(load(forged).is_err());
    r.step(Down);
    assert_eq!(
        (r.stats.defense, r.stats.shield),
        (181, Some(Shield::KnightShield))
    );
    r.follow("U R");
    for (dir, balance) in [(Right, 2), (Right, 1), (Up, 0)] {
        assert!(matches!(
            r.step(dir),
            ActionResult::OpenedDoor {
                color: DoorColor::Blue,
                ..
            }
        ));
        assert_eq!(r.stats.blue_keys, balance);
        restore(&mut r);
    }
    r.step(Up);
    for hp in [58, 1] {
        assert!(matches!(
            r.step(Left),
            ActionResult::Fought {
                outcome: CombatOutcome::PlayerWins { hp_lost: 57, .. },
                ..
            }
        ));
        assert_eq!(r.stats.health, hp);
        restore(&mut r);
    }
    r.follow("L2 U2 R U L");
    assert_eq!(r.hero, loc(37, 1, 10));
    restore(&mut r);
}

#[test]
fn an_unarmored_victory_cannot_spend_the_only_remaining_way_out() {
    let mut r = at_north_with_three();
    r.stats.health = 200; // unarmored first win costs 177; the last needs 57 with the shield
    r.follow("D R3 U2");
    assert_eq!(r.hero, loc(38, 4, 7));
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::ShieldTrapNeedsShield));
    assert_eq!(save(&r), before);
    r.follow("D2 L3 D U R3 U2 L3");
    assert_eq!((r.hero, r.stats.health), (loc(38, 1, 7), 86));
    restore(&mut r);
}

#[test]
fn the_east_passage_can_be_prepaid_and_the_shield_does_not_require_the_plate() {
    let mut r = at_north_with_three();
    r.follow("U R3 D2 L2"); // fight from outside, then open all three blue doors
    assert_eq!((r.hero, r.stats.blue_keys), (loc(38, 2, 5), 0));
    let hp = r.stats.health;
    r.follow("D L");
    assert_eq!(r.hero, SHIELD);
    assert_eq!(tile(&r, PLATE), Some(Tile::ShieldPlate));
    assert_eq!(tile(&r, SOUTH), Some(Tile::Blocker(Blocker::MagicDoor)));
    restore(&mut r);
    r.follow("R U");
    assert!(matches!(r.step(Left), ActionResult::ShieldTrapSprung));
    restore(&mut r);
    r.follow("R3 U2 L3");
    assert_eq!((r.hero, r.stats.health), (loc(38, 1, 7), hp));
    restore(&mut r);
}

#[cfg(feature = "dev-tools")]
#[test]
fn debug_toggles_do_not_phase_the_prize_or_relax_escape_preview() {
    let tools = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = at_north_with_three();
    r.stats.health = 114;
    let old = save(&r);
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::ShieldTrapUnsafeFight
    ));
    assert!(matches!(r.step_with(Left, tools), ActionResult::Bumped));
    assert_eq!(save(&r), old);
    r.stats.health += 1;
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::ShieldTrapSprung
    ));
    assert!(matches!(r.step_with(Up, tools), ActionResult::Bumped));
    r.follow("R");
    assert!(matches!(
        r.step_with(Right, tools),
        ActionResult::OpenedDoor {
            color: DoorColor::Blue,
            ..
        }
    ));
    assert_eq!(r.stats.blue_keys, 2);
    r.hero = loc(38, 1, 1);
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.hero = loc(38, 9, 9); // non-chamber scenery keeps ordinary F7 behavior
    assert!(matches!(
        r.step_with(Left, tools),
        ActionResult::Moved { .. }
    ));
}

#[test]
fn coin_purse_reserves_the_two_eastern_guards_before_the_pressure_wall_rises() {
    let mut r = at_north_with_three();
    r.stats.has_lucky_coin = true;
    r.stats.gold = crate::game::stats::MAX_SAVED_STAT - 179; // Two 45-gold Warriors, doubled.
    let before = save(&r);
    assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
    assert_eq!(save(&r), before);
    r.stats.gold -= 1;
    assert!(matches!(r.step(Down), ActionResult::ShieldTrapSprung));
}
