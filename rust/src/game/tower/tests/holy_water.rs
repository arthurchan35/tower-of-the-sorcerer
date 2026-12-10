//! The original thief bypass suffices: no Octopus victory, Pickaxe or developer powers.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    holy_water::{BERTH, SITE, drink},
    stats::MAX_SAVED_STAT,
    story::StoryBeat::HolyWaterGift,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn beside() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::vampire_chapter::at_floor21();
            r.follow("U D9 U2 L5 U7 R U R4 L D6 R D3 U3 L U2 R U4");
            assert_eq!(r.hero, loc(15, 5, 9));
            r.follow("U D8 R3 D");
            assert_eq!(r.hero, loc(16, 8, 0));
            assert!(!r.stats.has_pickaxe && r.tower.floor(15).get(octopus::CENTER.at).is_some());
            let before = r.stats;
            assert!(
                matches!(r.step(Right), ActionResult::RevealedPassage { at } if at == BERTH.at)
            );
            assert_eq!((r.hero, r.stats), (loc(16, 8, 0), before));
            r.step(Right);
            assert_eq!(r.hero, BERTH);
            let mut old = save(&r);
            old["content"] = json!("tower-f01-f49-v5");
            old
        })
        .clone(),
    )
    .unwrap()
}

#[test]
fn ordinary_gift_is_revealed_banked_carried_and_only_then_drunk() {
    let mut r = beside();
    // Every stable giver stage remains loadable from the revision that introduced it.
    let check_v6 = |r: &Run| {
        let current = save(r);
        let mut v6 = current.clone();
        v6["content"] = json!("tower-f01-f49-v6");
        assert_eq!(save(&load(v6).unwrap()), current);
    };
    let initial = r.stats;
    assert!(r.confirm(HolyWaterGift).is_none());
    assert_eq!(drink(&mut r.stats), None);
    let mut expected = save(&r);
    assert_eq!(expected["content"], checkpoint::CONTENT);
    assert!(matches!(r.step(Right), ActionResult::RevealedGiver { at } if at == SITE.at));
    assert_eq!((r.hero, r.stats), (BERTH, initial));
    append(&mut expected, SITE, "holy_water_gift");
    assert_eq!(save(&r), expected);
    check_v6(&r);
    restore(&mut r);
    r.follow("L R"); // Seeing the giver never obliges an immediate conversation.
    assert_eq!(save(&r), expected);
    assert!(matches!(
        r.step(Right),
        ActionResult::Dialogue(HolyWaterGift)
    ));
    assert_eq!(save(&r), expected);
    assert_eq!(r.confirm(HolyWaterGift), Some(vec![SITE]));
    assert!(r.confirm(HolyWaterGift).is_none());
    assert_eq!(
        (r.hero, r.stats),
        (
            BERTH,
            PlayerStats {
                has_holy_water: true,
                ..initial
            }
        )
    );
    restore(&mut r);
    check_v6(&r);
    r.follow("L U L3 D");
    assert_eq!(r.hero, loc(17, 4, 0));
    restore(&mut r);
    let mut after = r.stats;
    after.health += after.attack + after.defense;
    after.has_holy_water = false;
    assert_eq!(drink(&mut r.stats), Some(after.attack + after.defense));
    assert_eq!(r.stats, after);
    restore(&mut r);
    check_v6(&r);
    assert_eq!(drink(&mut r.stats), None);
    assert_eq!(r.stats, after);
    assert!(r.tower.floor(16).get(SITE.at).is_none());
}

#[test]
fn stage_requires_an_open_route_from_the_real_entrance_and_an_exact_authored_stage() {
    let r = beside();
    let old = save(&r);
    for version in [
        "tower-f01-f49-v1",
        "tower-f01-f49-v2",
        "tower-f01-f49-v3",
        "tower-f01-f49-v4",
        "tower-f01-f49-v5",
    ] {
        let mut plain = old.clone();
        plain["content"] = json!(version);
        assert!(
            load(plain.clone()).is_ok(),
            "unchanged loose wall history under {version}"
        );
        for value in ["holy_water_gift", "empty"] {
            let mut forged = plain.clone();
            append(&mut forged, SITE, value);
            for held in [false, true] {
                forged["stats"]["has_holy_water"] = json!(held);
                assert!(load(forged.clone()).is_err(), "{version}/{value}/{held}");
            }
        }
    }
    let mut intact = old.clone();
    intact["stats"]["has_holy_water"] = json!(true);
    assert!(load(intact).is_err());
    for value in ["holy_water_gift", "empty"] {
        let mut stage = old.clone();
        append(&mut stage, SITE, value);
        assert!(load(stage.clone()).is_ok());
        let mut held = stage.clone();
        held["stats"]["has_holy_water"] = json!(true);
        assert_eq!(load(held).is_ok(), value == "empty");
        // A hero position in the pocket is not a seed. Reinstate the Ghost to
        // cut off the open berth, or reinstate the berth's own loose wall.
        for closed in [loc(16, 8, 0), BERTH] {
            let mut forged = stage.clone();
            forged["hero"] = json!(loc(16, 5, 1));
            forged["cells"]
                .as_array_mut()
                .unwrap()
                .retain(|c| c["site"] != json!(closed));
            assert!(load(forged).is_err(), "{value}/{closed:?}");
        }
    }
    for (site, value) in [(SITE, "merchant_tip"), (loc(16, 0, 0), "holy_water_gift")] {
        let mut forged = old.clone();
        append(&mut forged, site, value);
        assert!(load(forged).is_err());
    }
}

#[test]
fn drink_uses_current_equipped_stats_once_and_refuses_unrepresentable_health() {
    let held = PlayerStats {
        health: MAX_SAVED_STAT - 400,
        attack: 180,
        defense: 220,
        has_holy_water: true,
        ..PlayerStats::default()
    };
    let mut allowed = held;
    assert_eq!(drink(&mut allowed), Some(400));
    assert_eq!(
        allowed,
        PlayerStats {
            health: MAX_SAVED_STAT,
            has_holy_water: false,
            ..held
        }
    );
    for before in [
        PlayerStats {
            health: held.health + 1,
            ..held
        },
        PlayerStats {
            attack: i32::MAX,
            ..held
        },
        PlayerStats {
            health: i32::MAX,
            ..held
        },
        PlayerStats {
            has_holy_water: false,
            ..held
        },
    ] {
        let mut after = before;
        assert_eq!(drink(&mut after), None);
        assert_eq!(after, before);
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_touch_either_stage_from_north_or_inside_the_uncleared_west_wall() {
    let rules = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = Run::new();
    r.hero = loc(16, 8, 0);
    let before = r.stats;
    // Ordinary wall phasing on F16 is unchanged: the hero can enter x9
    // without removing its solid door, but cannot use that stance to reveal.
    r.step_with(Right, rules);
    assert_eq!(r.hero, BERTH);
    assert_eq!(r.tower.floor(16).get(BERTH.at), Some(&Tile::SecretDoor));
    assert!(matches!(
        r.step_with(Right, rules),
        ActionResult::BlockedBy {
            blocker: Blocker::ConcealedHolyWater
        }
    ));
    assert!(r.confirm(HolyWaterGift).is_none());
    let north = loc(16, 10, 1);
    r.hero = north;
    assert!(matches!(
        r.step_with(Down, rules),
        ActionResult::BlockedBy {
            blocker: Blocker::ConcealedHolyWater
        }
    ));
    assert_eq!((r.hero, r.stats), (north, before));
    r.hero = loc(16, 8, 0);
    r.follow("R R R");
    assert_eq!(
        r.tower.floor(16).get(SITE.at),
        Some(&Tile::Story(HolyWaterGift))
    );
    r.hero = north;
    assert!(matches!(r.step_with(Down, rules), ActionResult::Bumped));
    assert!(r.confirm(HolyWaterGift).is_none());
    r.hero = BERTH;
    r.tower.set(BERTH, Tile::SecretDoor); // stale exposed stage with a still-physical wall.
    assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
    assert!(r.confirm(HolyWaterGift).is_none());
    assert_eq!(r.stats, before);
}
