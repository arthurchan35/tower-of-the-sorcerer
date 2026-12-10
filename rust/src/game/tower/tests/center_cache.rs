//! Approach through the previously playable west aisle, not a seeded room.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::CombatOutcome::{Impossible, PlayerDies, PlayerWins};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn mouth() -> Run {
    static V13: OnceLock<Value> = OnceLock::new();
    load(
        V13.get_or_init(|| {
            let mut r = super::west_aisle::with_southern_potion();
            r.follow("L D3 R2"); // Pay the west blue door and defeat the west Slime King.
            assert_eq!(r.hero, loc(43, 2, 6));
            let mut old = save(&r);
            old["content"] = json!("tower-f01-f49-v13");
            old
        })
        .clone(),
    )
    .unwrap()
}

#[test]
fn door_guard_and_single_ground_potion_are_separate_persistent_actions() {
    let mut r = mouth();
    let before = r.stats;
    let mut expected = save(&r);
    assert_eq!(expected["schema"], 1);
    assert_eq!(expected["content"], checkpoint::CONTENT);
    let gate = loc(43, 2, 5);
    assert!(
        matches!(r.step(Down), ActionResult::OpenedDoor {at, color: DoorColor::Yellow} if at == gate.at)
    );
    expected["hero"] = json!(gate);
    append(&mut expected, gate, "empty");
    expected["stats"]["yellow_keys"] = json!(before.yellow_keys - 1);
    assert_eq!(save(&r), expected);
    restore(&mut r);

    r.follow("D R");
    let guard = loc(43, 4, 4);
    let Some(Tile::Enemy(e)) = r.tower.floor(43).get(guard.at) else {
        panic!("missing center Slime King")
    };
    assert_eq!(
        (
            e.id,
            e.stats.health,
            e.stats.attack,
            e.stats.defense,
            e.stats.gold
        ),
        (28, 360, 310, 20, 40)
    );
    assert!(
        matches!(r.step(Right), ActionResult::Fought { at, outcome:PlayerWins{hp_lost:234,gold_gained:40}, opened_gate:None, dialogue:None } if at==guard.at)
    );
    expected["hero"] = json!(guard);
    expected["stats"]["health"] = json!(before.health - 234);
    expected["stats"]["gold"] = json!(before.gold + 40);
    append(&mut expected, guard, "empty");
    assert_eq!(save(&r), expected);
    restore(&mut r);

    // Both dead ends are accessible without taking the vial. There is no
    // passage or Apprentice pulse from either side of the sealed yellow door.
    r.follow("R2 U");
    let corner = save(&r);
    assert_eq!(r.hero, loc(43, 6, 5));
    assert!(matches!(
        r.step(Right),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    assert_eq!(save(&r), corner);
    restore(&mut r);
    let vial = loc(43, 5, 5);
    assert!(
        matches!(r.step(Left), ActionResult::PickedUp {at,item:ItemKind::LARGE_POTION} if at==vial.at)
    );
    expected["hero"] = json!(vial);
    expected["stats"]["health"] = json!(before.health - 234 + 500);
    append(&mut expected, vial, "empty");
    assert_eq!(save(&r), expected);
    restore(&mut r);
    r.follow("R L D L3 U2 L2");
    expected["hero"] = json!(loc(43, 0, 6));
    assert_eq!(save(&r), expected);
    restore(&mut r);

    let mut east = super::east_rim::mouth();
    east.follow("D2 L2");
    let other = save(&east);
    assert_eq!(east.hero, loc(43, 8, 5));
    assert!(matches!(
        east.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    assert_eq!(save(&east), other);
}

#[test]
fn an_unfunded_door_and_unwinnable_slime_allow_retreat() {
    let mut r = mouth();
    let yellow = r.stats.yellow_keys;
    r.stats.yellow_keys = 0;
    let no_key = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), no_key);
    r.stats.yellow_keys = yellow;
    r.follow("D2 R");
    // Explicit armor and minimum-survival boundaries at the Jade equipment tier.
    r.stats.attack = 20;
    let no_hit = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: Impossible,
            ..
        }
    ));
    assert_eq!(save(&r), no_hit);
    r.stats.attack = 245;
    r.stats.defense = 307;
    r.stats.health = 3;
    let lethal = save(&r);
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: PlayerDies { hp_needed: 1 },
            ..
        }
    ));
    assert_eq!(save(&r), lethal);
    r.follow("L U2 L2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(43, 0, 6), 3, yellow - 1)
    );
    r.follow("R2 D2 R");
    r.stats.health = 4;
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: PlayerWins {
                hp_lost: 3,
                gold_gained: 40
            },
            ..
        }
    ));
    assert_eq!(r.stats.health, 1);
}

#[test]
fn old_revisions_keep_the_west_slime_but_never_claim_center_ground() {
    let r = mouth();
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f49-v13");
    assert_eq!(save(&load(old.clone()).unwrap()), save(&r));
    for [x, y] in [
        [2, 5],
        [2, 4],
        [3, 4],
        [4, 4],
        [5, 4],
        [6, 4],
        [5, 5],
        [6, 5],
    ] {
        let site = loc(43, x, y);
        let mut pose = old.clone();
        pose["hero"] = json!(site);
        let mut delta = old.clone();
        append(&mut delta, site, "empty");
        for bad in [pose, delta] {
            assert!(
                load(bad)
                    .err()
                    .unwrap()
                    .to_string()
                    .contains("F43 center cache was sealed"),
                "{site:?}"
            );
        }
    }
}

#[test]
fn valid_keys_and_reachable_guard_are_required_for_center_claims() {
    let mut r = mouth();
    r.follow("D2 R3 U");
    let full = save(&r);
    for site in [
        loc(43, 0, 7),
        loc(43, 2, 5),
        loc(43, 1, 6),
        loc(43, 4, 4),
        loc(43, 5, 5),
    ] {
        let mut bad = full.clone();
        drop_delta(&mut bad, site);
        if site == loc(43, 0, 7) {
            bad["stats"]["blue_keys"] = json!(r.stats.blue_keys + 1);
        }
        if site == loc(43, 2, 5) {
            bad["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        }
        assert!(
            load(bad).is_err(),
            "disconnected room or uncollected tile {site:?}"
        );
    }
    let mut refunded = full.clone();
    refunded["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
    assert!(load(refunded).is_err());
    let mut through = full;
    append(&mut through, loc(43, 7, 5), "empty");
    assert!(load(through).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_powers_do_not_pay_or_open_the_sealed_east_gate() {
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let mut r = mouth();
    let yellow = r.stats.yellow_keys;
    r.stats.yellow_keys = 0;
    let before = save(&r);
    assert!(matches!(
        r.step_with(Down, dev),
        ActionResult::LockedDoor {
            color: DoorColor::Yellow
        }
    ));
    assert_eq!(save(&r), before);
    r.stats.yellow_keys = yellow;
    r.follow("D2 R4 U");
    let face = save(&r);
    assert!(matches!(
        r.step_with(Right, dev),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Yellow)
        }
    ));
    assert_eq!(save(&r), face);
}
