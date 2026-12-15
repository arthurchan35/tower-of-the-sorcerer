//! The lower F45 west Blue unlocks the defense shelf. Its pickups neither pay for
//! their own door nor replace HP on the walk out through the central Wizards.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    Shield,
    stats::MAX_SAVED_STAT,
    wizard::{self, WEST_DEFENSE_GATE as GATE},
};
use serde_json::json;

pub(super) fn mouth() -> Run {
    let mut r = super::healing_merchant::approach();
    r.follow("D2 R D2 L2 R D2 L5"); // leave the upper Apprentice alive, pay the old west Yellow
    assert_eq!(r.hero, loc(45, 0, 4));
    assert!(r.stats.blue_keys > 0);
    restore(&mut r);
    r
}

fn pay(r: &mut Run) {
    let before = r.stats;
    assert!(
        matches!(r.step(Up), ActionResult::OpenedDoor { at, color: DoorColor::Blue } if at == GATE.at)
    );
    assert_eq!(
        (r.hero, r.stats),
        (
            GATE,
            PlayerStats {
                blue_keys: before.blue_keys - 1,
                ..before
            }
        )
    );
    restore(r);
}

#[test]
fn lower_blue_and_both_loose_gems_are_three_separate_persistent_turns() {
    let mut r = mouth();
    let mut expected = save(&r);
    let before = r.stats;
    pay(&mut r);
    append(&mut expected, GATE, "empty");
    expected["hero"] = json!(GATE);
    expected["stats"]["blue_keys"] = json!(before.blue_keys - 1);
    assert_eq!(save(&r), expected);
    // Pay and turn back without taking either, or return later without paying again.
    r.follow("D U");
    assert_eq!(save(&r), expected);
    for (i, (x, dir)) in [(0, Up), (1, Right)].into_iter().enumerate() {
        let site = loc(45, x, 6);
        assert!(
            matches!(r.step(dir),ActionResult::PickedUp {at,item: ItemKind::DefenseGem(3)} if at==site.at)
        );
        expected["hero"] = json!(site);
        expected["stats"]["defense"] = json!(before.defense + 3 * (i + 1) as i32);
        append(&mut expected, site, "empty");
        assert_eq!(save(&r), expected);
        restore(&mut r);
    }
    r.follow("R");
    // The lower Knight still cannot bypass this paid shelf.
    let before_bump = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantEnemy(30)
        }
    ));
    assert_eq!(save(&r), before_bump);
    r.follow("L2");
    // Neither the lower payment nor either defense pickup opens the next Blue.
    assert_eq!(
        r.tower.floor(45).get([0, 7].into()),
        Some(&Tile::Door(DoorColor::Blue))
    );
    r.follow("D2 R5 U6 L5");
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(43, 0, 1),
            PlayerStats {
                health: before.health - 100,
                defense: before.defense + 6,
                blue_keys: before.blue_keys - 1,
                ..before
            }
        )
    );
    assert_eq!(
        r.tower.floor(45).get(crate::game::flyer::RED.at),
        Some(&Tile::Door(DoorColor::Red))
    );
    restore(&mut r);
}

#[test]
fn cache_matches_the_old_west_berth_for_every_caster_subset_and_sacred() {
    let casters = [(4, 8, 100), (6, 8, 200), (4, 6, 200), (6, 6, 100)];
    for mask in 0..16 {
        let mut r = Run::new();
        let mut need = 1;
        for (i, (x, y, damage)) in casters.into_iter().enumerate() {
            if mask & (1 << i) == 0 {
                r.tower.clear(loc(45, x, y));
            } else {
                need += damage;
            }
        }
        assert_eq!(wizard::minimum_after(&r.tower, loc(45, 0, 4), None), need);
        for y in 0..11 {
            for x in 0..11 {
                let site = loc(45, x, y);
                assert_eq!(
                    wizard::west_defense_cache(site),
                    [(0, 5), (0, 6), (1, 6), (2, 6)].contains(&(x, y))
                );
                if !wizard::west_defense_cache(site) {
                    continue;
                }
                assert_eq!(wizard::minimum_after(&r.tower, site, None), need);
                r.stats.health = need;
                r.stats.shield = None;
                assert_eq!(
                    wizard::arrival(&r.tower, site, &r.stats, 0, Some(site.at)),
                    Ok(0)
                );
                r.stats.health = need - 1;
                assert!(!wizard::can_retreat(&r.tower, site, &r.stats));
                r.stats.health = 1;
                r.stats.shield = Some(Shield::SacredShield);
                assert_eq!(wizard::arrival(&r.tower, site, &r.stats, 0, None), Ok(0));
                assert!(wizard::can_retreat(&r.tower, site, &r.stats));
            }
        }
    }
    let mut r = mouth();
    let phase = TurnRules {
        no_clip: true,
        ..TurnRules::STANDARD
    };
    r.stats.health = 100;
    // This shortfall is resolver-only: the existing berth already rejects a save at 100 HP.
    let before = (r.hero, r.stats);
    assert!(matches!(
        r.step_with(Up, phase),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats), before);
    assert_eq!(
        r.tower.floor(45).get(GATE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    let blue = r.stats.blue_keys;
    r.stats.blue_keys = 0;
    let dry = (r.hero, r.stats);
    assert!(matches!(
        r.step_with(Up, phase),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!((r.hero, r.stats), dry);
    assert_eq!(
        r.tower.floor(45).get(GATE.at),
        Some(&Tile::Door(DoorColor::Blue))
    );
    r.stats.health = 101;
    r.stats.blue_keys = blue;
    pay(&mut r);
    r.follow("D R5 U6 L5");
    assert_eq!((r.hero, r.stats.health), (loc(43, 0, 1), 1));
    for x in 0..=1 {
        assert_eq!(
            r.tower.floor(45).get(loc(45, x, 6).at),
            Some(&Tile::Item(ItemKind::DefenseGem(3)))
        );
    }
    restore(&mut r);
}

#[test]
fn each_pickup_obeys_the_local_defense_cap_without_trapping_or_charging_again() {
    let mut r = mouth();
    r.stats.defense = MAX_SAVED_STAT - 2;
    pay(&mut r);
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.stats.defense = MAX_SAVED_STAT - 3;
    r.follow("U");
    assert_eq!(r.stats.defense, MAX_SAVED_STAT);
    let before = save(&r);
    assert!(matches!(r.step(Right), ActionResult::SacredRoomLimit));
    assert_eq!(save(&r), before);
    r.follow("D2");
    restore(&mut r);
    assert_eq!(r.hero, loc(45, 0, 4));
    assert_eq!(
        r.tower.floor(45).get(loc(45, 1, 6).at),
        Some(&Tile::Item(ItemKind::DefenseGem(3)))
    );
}

#[test]
fn old_eras_no_blue_false_roots_and_noncanonical_deltas_cannot_certify_the_room() {
    let mut r = mouth();
    let before = save(&r);
    let mut old = before.clone();
    old["content"] = json!("tower-f01-f50-v26");
    assert_eq!(save(&load(old).unwrap()), before);
    pay(&mut r);
    let paid = save(&r);
    let mut minted = paid.clone();
    minted["stats"]["blue_keys"] = before["stats"]["blue_keys"].clone();
    assert!(load(minted).is_err());
    for site in [GATE, loc(45, 0, 6), loc(45, 1, 6), loc(45, 2, 6)] {
        let mut old = before.clone();
        old["content"] = json!("tower-f01-f50-v26");
        old["hero"] = json!(site);
        assert!(load(old).is_err());
        let mut unpaid = before.clone();
        unpaid["hero"] = json!(site);
        assert!(load(unpaid).is_err());
        if site != GATE {
            unpaid = before.clone();
            append(&mut unpaid, site, "empty");
            assert!(load(unpaid).is_err());
        }
    }
    r.follow("U R");
    let both = save(&r);
    for stage in [&paid, &both] {
        let mut old = stage.clone();
        old["content"] = json!("tower-f01-f50-v26");
        old["hero"] = before["hero"].clone();
        assert!(load(old).is_err());
        for gate in [(3, 4), (5, 9), (5, 5)] {
            let mut fake = stage.clone();
            drop_delta(&mut fake, loc(45, gate.0, gate.1));
            fake["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
            fake["hero"] = json!(loc(45, 1, 10));
            assert!(load(fake).is_err());
        }
        let mut weak = stage.clone();
        weak["stats"]["health"] = json!(100);
        assert!(load(weak).is_err());
        let mut dup = stage.clone();
        append(&mut dup, GATE, "empty");
        assert!(load(dup).is_err());
    }
    let mut beyond = paid.clone();
    beyond["hero"] = json!(loc(45, 2, 6));
    assert!(load(beyond).is_err());
    let mut skipped = paid.clone();
    append(&mut skipped, loc(45, 1, 6), "empty");
    assert!(load(skipped).is_err());
    for (site, kind) in [
        (loc(45, 2, 6), "empty"),
        (loc(45, 0, 7), "empty"),
        (loc(45, 2, 5), "empty"),
        (loc(45, 0, 6), "yellow_key_tip"),
    ] {
        let mut fake = paid.clone();
        append(&mut fake, site, kind);
        assert!(load(fake).is_err());
    }
}
