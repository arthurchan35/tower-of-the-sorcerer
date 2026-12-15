//! Both payers approach by ordinary replay. Only resource boundaries and
//! malformed-save checks below deliberately change values.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, Shield};
use serde_json::json;

const LINK: Location = super::super::f43_link::LINK;

fn west() -> Run {
    let mut r = super::jade_shield::entrance();
    r.follow("D3 R2 D2 R4 U");
    assert_eq!(r.hero, loc(43, 6, 5));
    r
}

fn east() -> Run {
    let mut r = super::east_rim::mouth();
    r.follow("D2 L2");
    assert_eq!(r.hero, loc(43, 8, 5));
    r
}

fn pay(r: &mut Run, dir: Direction) {
    let before = r.stats;
    assert!(
        matches!(r.step(dir),ActionResult::OpenedDoor{at,color:DoorColor::Yellow} if at==LINK.at)
    );
    assert_eq!(
        r.stats,
        PlayerStats {
            yellow_keys: before.yellow_keys - 1,
            ..before
        }
    );
    assert_eq!(r.hero, LINK);
    restore(r);
}

#[test]
fn west_pays_once_and_reaches_jade_from_the_guarded_back_without_north_debits() {
    let mut r = west();
    pay(&mut r, Right);
    let debit = r.stats;
    r.follow("R2");
    restore(&mut r);
    assert_eq!(r.hero, loc(43, 9, 5));
    assert!(matches!(
        r.tower.floor(43).get([10, 6].into()),
        Some(Tile::Door(_))
    ));
    r.follow("R U5 L2 D3");
    assert_eq!(r.hero, loc(43, 8, 7));
    assert_eq!(r.stats.shield, Some(Shield::JadeShield));
    assert_eq!(r.stats.yellow_keys, debit.yellow_keys - 1);
    for x in [2, 6, 7] {
        assert!(matches!(
            r.tower.floor(43).get([x, 10].into()),
            Some(Tile::Door(DoorColor::Yellow))
        ));
    }
    assert!(matches!(
        r.tower.floor(43).get([5, 5].into()),
        Some(Tile::Item(ItemKind::LARGE_POTION))
    ));
    restore(&mut r);
    r.follow("U3 R2 D5 L4 D L4 U2 L2 U4");
    assert_eq!(r.hero, loc(42, 0, 9));
    restore(&mut r);
}

#[test]
fn east_pays_once_and_can_take_center_vial_without_the_west_slime_or_gate() {
    let mut r = east();
    // This replay has not taken the existing loose eastern Yellow; keep a second
    // real key to demonstrate the optional westward payment after collecting the vial.
    r.follow("R D2 U2 L");
    assert!(r.stats.yellow_keys >= 2);
    pay(&mut r, Left);
    let paid = r.stats;
    r.follow("L2");
    assert_eq!(r.stats.health, paid.health + 500);
    assert_eq!(r.hero, loc(43, 5, 5));
    for (x, y) in [(2, 5), (4, 4)] {
        assert!(r.tower.floor(43).get([x, y].into()).is_some());
    }
    restore(&mut r);
    let center = save(&r);
    r.follow("R5 U5 L10");
    assert_eq!(r.hero, loc(42, 0, 9));
    assert_eq!(
        r.stats,
        PlayerStats {
            health: paid.health + 400,
            ..paid
        }
    );
    restore(&mut r);
    let mut back = load(center).unwrap();
    back.follow("D L3 U");
    assert_eq!(back.hero, loc(43, 2, 5));
    assert_eq!(back.stats.yellow_keys, paid.yellow_keys - 1);
    restore(&mut back);
}

#[test]
fn current_tile_is_not_an_outbound_pulse_and_missing_ground_is_not_an_exit() {
    let mut e = east();
    e.stats.health = 100;
    let yellow = e.stats.yellow_keys;
    assert!(matches!(
        e.step(Left),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((e.hero, e.stats.yellow_keys), (loc(43, 8, 5), yellow));
    e.stats.health = 101;
    pay(&mut e, Left);
    assert!(matches!(
        e.step(Right),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    e.follow("R2 U2");
    assert_eq!((e.hero, e.stats.health), (loc(43, 10, 7), 1));
    let mut w = west();
    pay(&mut w, Right);
    w.stats.health = 101;
    assert!(matches!(
        w.step(Right),
        ActionResult::WizardPulse { hp_lost: 100 }
    ));
    assert!(matches!(
        w.step(Right),
        ActionResult::WizardRefused { hp_needed: 100 }
    ));
    assert!(matches!(w.step(Left), ActionResult::Moved { .. }));
    let mut forged = save(&w);
    forged["hero"] = json!(loc(43, 9, 5));
    assert!(load(forged.clone()).is_err());
    forged["stats"]["health"] = 101.into();
    let mut reopened = load(forged).unwrap();
    reopened.follow("L3");
    assert_eq!((reopened.hero, reopened.stats.health), (loc(43, 6, 5), 1));
    let mut e = east();
    e.stats.shield = Some(Shield::SacredShield);
    e.stats.health = 1;
    assert!(matches!(e.step(Left), ActionResult::OpenedDoor { .. }));
    e.follow("R2");
    assert_eq!((e.hero, e.stats.health), (loc(43, 9, 5), 1));
    assert_eq!(
        super::super::f43_link::return_cost(&e.tower, [3, 7].into(), None, None, true),
        None
    );
}

#[test]
fn no_wallet_no_other_old_gate_no_current_pose_or_header_can_certify_a_payment() {
    for (mut r, dir, original, berth, victim) in [
        (west(), Right, loc(43, 2, 5), loc(43, 6, 5), loc(43, 4, 4)),
        (east(), Left, loc(43, 10, 6), loc(43, 8, 5), loc(43, 8, 10)),
    ] {
        let starting = r.stats;
        assert!(matches!(
            r.tower.floor(43).get([9, 3].into()),
            Some(Tile::Item(ItemKind::YellowKey))
        ));
        r.stats.yellow_keys = 0;
        assert!(matches!(
            r.step(dir),
            ActionResult::LockedDoor {
                color: DoorColor::Yellow
            }
        ));
        assert_eq!(r.hero, berth);
        r.stats = starting;
        let unpaid = save(&r);
        pay(&mut r, dir);
        let paid = save(&r);
        for p in [LINK, berth] {
            let mut old = paid.clone();
            old["content"] = json!("tower-f01-f50-v30");
            old["hero"] = json!(p);
            assert!(load(old).is_err());
        }
        let mut old_pose = unpaid.clone();
        old_pose["content"] = json!("tower-f01-f50-v30");
        old_pose["hero"] = json!(LINK);
        assert!(load(old_pose).is_err());
        let mut no_entry = paid.clone();
        drop_delta(&mut no_entry, original);
        no_entry["stats"]["yellow_keys"] = json!(starting.yellow_keys);
        assert!(load(no_entry).is_err());
        let mut disconnected = paid.clone();
        drop_delta(&mut disconnected, victim);
        assert!(load(disconnected).is_err());
        let mut unpaid_wallet = paid.clone();
        unpaid_wallet["stats"]["yellow_keys"] = json!(starting.yellow_keys);
        assert!(load(unpaid_wallet).is_err());
        let mut duplicate = paid;
        append(&mut duplicate, LINK, "empty");
        assert!(load(duplicate).is_err());
    }
}

#[test]
fn live_caster_cost_disappears_only_after_its_own_defeat_or_a_real_unwarded_exit() {
    let mut r = west();
    pay(&mut r, Right);
    r.follow("R");
    assert_eq!(r.hero, loc(43, 8, 5));
    assert_eq!(
        super::super::f43_link::return_cost(&r.tower, [9, 5].into(), None, None, false),
        Some(100)
    );
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    assert_eq!(
        super::super::f43_link::return_cost(&r.tower, [9, 5].into(), None, None, false),
        Some(0)
    );
    r.stats.health = 1;
    r.follow("U R");
    assert_eq!((r.hero, r.stats.health), (loc(43, 9, 5), 1));
    restore(&mut r);

    let mut rim = east();
    pay(&mut rim, Left);
    // This original northern exit is unwarded, even with the live caster.
    assert!(matches!(rim.tower.floor(43).get([8,4].into()), Some(Tile::Enemy(e)) if e.id == 26));
    assert_eq!(
        super::super::f43_link::return_cost(&rim.tower, [9, 5].into(), None, None, false),
        Some(0)
    );
}

#[test]
fn a_real_key_potion_or_guard_cannot_overflow_a_save_after_opening_the_link() {
    let mut r = east();
    pay(&mut r, Left);
    r.follow("L");
    r.stats.health = crate::game::stats::MAX_SAVED_STAT - 499;
    assert!(matches!(r.step(Left), ActionResult::SacredRoomLimit));
    assert!(matches!(
        r.tower.floor(43).get([5, 5].into()),
        Some(Tile::Item(_))
    ));
    r.stats.health -= 1;
    r.step(Left);
    assert_eq!(r.stats.health, crate::game::stats::MAX_SAVED_STAT);
    r.follow("D");
    r.stats.gold = crate::game::stats::MAX_SAVED_STAT - 39;
    assert!(matches!(r.step(Left), ActionResult::CombatRewardLimit));
    assert!(matches!(
        r.tower.floor(43).get([4, 4].into()),
        Some(Tile::Enemy(_))
    ));
    r.follow("R U R3 D");
    assert_eq!(r.hero, loc(43, 9, 4));
    r.stats.yellow_keys = crate::game::stats::MAX_SAVED_STAT as u32;
    assert!(matches!(r.step(Down), ActionResult::KeyLimit));
    assert!(matches!(
        r.tower.floor(43).get([9, 3].into()),
        Some(Tile::Item(ItemKind::YellowKey))
    ));
}

#[cfg(feature = "dev-tools")]
#[test]
fn either_assist_alone_or_a_phased_wall_cannot_pay_even_with_reserves() {
    for (mut r, d) in [(west(), Right), (east(), Left)] {
        let before = save(&r);
        for rules in [
            TurnRules {
                no_clip: true,
                invulnerable: false,
            },
            TurnRules {
                no_clip: false,
                invulnerable: true,
            },
        ] {
            assert!(matches!(r.step_with(d, rules), ActionResult::Bumped));
            assert_eq!(save(&r), before);
        }
        for (from, dir) in [(loc(43, 7, 4), Up), (loc(43, 7, 6), Down)] {
            r.hero = from;
            assert!(matches!(r.step(dir), ActionResult::Bumped));
            assert!(matches!(
                r.tower.floor(43).get(LINK.at),
                Some(Tile::Door(DoorColor::Yellow))
            ));
        }
    }
}
