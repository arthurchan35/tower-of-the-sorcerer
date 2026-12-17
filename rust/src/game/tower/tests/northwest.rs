//! Start with earned keys and the real F37 Bomb. Only exact HP boundaries
//! and corrupt-file inputs below alter state outside the turn resolver.
use super::checkpoints::restore;
use super::east_approach::{CacheRoute, entrance};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::wizard::{NW_BLUE, NW_YELLOW, high};
use serde_json::json;

pub(super) fn at_pin(route: CacheRoute, revisit: bool) -> Run {
    let mut r = entrance(route);
    r.follow("L2 U3 R3 U2 L3 U4");
    if revisit {
        r.follow("D U"); // Pay the pinned High Wizard's spell again.
    }
    assert!(high::use_bomb(&mut r.tower, &mut r.stats, r.hero));
    r.follow("U");
    assert_eq!(r.hero, high::PIN);
    r
}

fn funded(revisit: bool) -> Run {
    let mut r = at_pin(CacheRoute::CarryBomb, revisit);
    r.follow("R3 D2 U2 L3"); // Both original yellow keys and the defense gem.
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.defense,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (high::PIN, if revisit { 304 } else { 504 }, 205, 4, 1)
    );
    let mut v5 = save(&r);
    v5["content"] = json!("tower-f01-f47-v5");
    load(v5).unwrap()
}

#[test]
fn both_gates_persist_and_the_west_column_is_not_a_shortcut() {
    for tight_hp in [false, true] {
        let mut r = funded(tight_hp);
        let starting_hp = r.stats.health;
        assert!(matches!(
            r.step(Left),
            ActionResult::OpenedDoor {
                color: DoorColor::Yellow,
                ..
            }
        ));
        assert_eq!(
            (r.hero, r.stats.yellow_keys, r.stats.blue_keys),
            (NW_YELLOW, 3, 1)
        );
        restore(&mut r);
        r.follow("L D");
        assert!(matches!(
            r.step(Left),
            ActionResult::Dialogue(crate::game::story::StoryBeat::EarthquakeOffer)
        ));
        r.follow("U L2 D U"); // Both empty bays on opposite sides of the merchant.
        assert!(matches!(
            r.step(Left),
            ActionResult::OpenedDoor {
                color: DoorColor::Blue,
                ..
            }
        ));
        assert_eq!(
            (r.hero, r.stats.yellow_keys, r.stats.blue_keys),
            (NW_BLUE, 3, 0)
        );
        restore(&mut r);
        r.follow("L");
        assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(48, 10, 1)));
        assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(47, 0, 9)));
        assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), starting_hp));
        restore(&mut r);
        r.follow("D4");
        // The independent west treasury is optional: leave its Yellow unpaid.
        assert_eq!(
            r.tower.floor(47).get([1, 5].into()),
            Some(&Tile::Door(DoorColor::Yellow))
        );
        // Moving toward the now-live western High would be a new 200-HP
        // arrival. Preserve this eastern route's old, deliberately low HP.
        r.follow("D");
        assert_eq!(r.hero, loc(47, 0, 4));
        assert!(matches!(r.tower.floor(47).get([0,2].into()),Some(Tile::Enemy(e)) if e.id==27));
        r.follow("U5 R U R6");
        assert_eq!(
            (
                r.hero,
                r.stats.health,
                r.stats.yellow_keys,
                r.stats.blue_keys
            ),
            (high::PIN, starting_hp, 3, 0)
        );
        r.follow("D5 R3 D2 L3 D3 R3 U9");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (loc(45, 9, 10), starting_hp - 300, 859)
        );
        restore(&mut r);
    }
}

#[test]
fn keys_spent_in_earlier_optional_rooms_are_not_available_or_refunded_here() {
    let mut r = at_pin(CacheRoute::SpendSpareKeys, false);
    assert_eq!(
        (r.stats.yellow_keys, r.stats.blue_keys, r.stats.health),
        (0, 0, 504)
    );
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("R3 L3 L4"); // Get an actual NE yellow key, not a free passage.
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(47, 3, 10), 0));
    restore(&mut r);
    let before = save(&r);
    assert!(matches!(
        r.step(Left),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(save(&r), before);
    r.follow("R4 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.blue_keys),
        (loc(45, 9, 10), 204, 0)
    );
    assert!(r.tower.floor(47).get(NW_YELLOW.at).is_none());
    assert_eq!(
        r.tower.floor(47).get(NW_BLUE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    restore(&mut r);
}

#[test]
fn checkpoint_requires_the_supported_revision_a_defeated_high_and_each_paid_gate() {
    let mut r = funded(false);
    let original = save(&r);
    for tile in [loc(47, 5, 9), loc(47, 0, 9)] {
        let mut bad = original.clone();
        bad["hero"] = json!(tile);
        assert!(load(bad).is_err(), "unpaid region {tile:?}");
    }
    r.follow("L");
    let paid_yellow = save(&r);
    let mut bad = paid_yellow.clone();
    bad["hero"] = json!(loc(47, 1, 9));
    assert!(
        load(bad).is_err(),
        "blue room behind a still shut blue door"
    );
    r.follow("L4");
    let paid_both = save(&r);
    for board in [paid_yellow.clone(), paid_both.clone()] {
        let mut old = board;
        old["content"] = json!("tower-f01-f47-v5");
        old["hero"] = json!(loc(46, 10, 1));
        assert!(
            load(old).is_err(),
            "old header cannot carry a payment back downstairs"
        );
    }
    let mut bad = paid_both;
    bad["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(NW_YELLOW));
    bad["stats"]["yellow_keys"] = json!(4);
    assert!(
        load(bad).is_err(),
        "balanced blue-only payment bypasses the first gate"
    );
    let mut bad = paid_yellow;
    bad["hero"] = json!(loc(46, 10, 1));
    bad.as_object_mut().unwrap().remove("bomb_use");
    bad["stats"]["has_bomb"] = json!(true);
    append(&mut bad, high::PIN, "empty");
    bad["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["site"] == json!(high::PIN))
        .unwrap()["value"] = json!({"enemy":27});
    assert!(
        load(bad).is_err(),
        "northwest paid while the High still occupies the pin"
    );
}

#[test]
fn escaping_from_each_new_tile_reserves_the_actual_live_casts_on_both_floors() {
    let mut r = funded(false);
    r.follow("L6 D L");
    let state = save(&r);
    for at in (1..=6)
        .map(|x| [x, 10])
        .chain([1, 3, 5].map(|x| [x, 9]))
        .chain((3..=9).map(|y| [0, y]))
    {
        let mut boundary = state.clone();
        boundary["hero"] = json!(loc(47, at[0], at[1]));
        boundary["stats"]["health"] = json!(300);
        assert!(
            load(boundary.clone()).is_err(),
            "no way to escape at {at:?}"
        );
        boundary["stats"]["health"] = json!(301);
        assert!(load(boundary).is_ok(), "minimum escape at {at:?}");
    }
    // Check exact reductions, independent of the depleted key balances.
    for f46_dead in [false, true] {
        for f47_dead in [false, true] {
            let mut staged = load(state.clone()).unwrap();
            if f46_dead {
                staged.tower.clear(loc(46, 9, 2));
            }
            if f47_dead {
                staged.tower.clear(loc(47, 8, 6));
            }
            let cost = 100 * i32::from(!f46_dead) + 200 * i32::from(!f47_dead);
            staged.stats.health = cost;
            assert!(!crate::game::wizard::can_retreat(
                &staged.tower,
                staged.hero,
                &staged.stats
            ));
            staged.stats.health += 1;
            assert!(crate::game::wizard::can_retreat(
                &staged.tower,
                staged.hero,
                &staged.stats
            ));
        }
    }
}

#[test]
fn neither_paid_door_spends_a_key_at_the_unsafe_hp_boundary() {
    let mut r = funded(false);
    for (door, color) in [(NW_YELLOW, DoorColor::Yellow), (NW_BLUE, DoorColor::Blue)] {
        r.stats.health = 300; // Exact arithmetic, not an ordinary reachable starting slot.
        let before = (r.hero, r.stats);
        assert!(matches!(
            r.step(Left),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!((r.hero, r.stats), before);
        assert_eq!(r.tower.floor(47).get(door.at), Some(&Tile::Door(color)));
        r.stats.health = 301;
        assert!(matches!(r.step(Left), ActionResult::OpenedDoor { color:c, .. } if c==color));
        if door == NW_YELLOW {
            r.follow("L3");
        }
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_movement_cannot_cross_an_unpaid_northwest_gate_or_adjacent_masonry() {
    let mut r = at_pin(CacheRoute::SpendSpareKeys, false);
    let rules = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    r.follow("R3 L3");
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert!(matches!(r.step_with(Down, rules), ActionResult::Bumped));
    r.follow("L3");
    assert!(matches!(
        r.step_with(Left, rules),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(
        (r.hero, r.stats.yellow_keys, r.stats.blue_keys),
        (loc(47, 3, 10), 0, 0)
    );
}
