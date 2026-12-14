//! The successful route starts with the F38 shield run, pays the late F12
//! merchant, and brings genuine F10/F11 potion reserves back up to F39.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    GauntletCue as Cue,
    gauntlet::{self, CAPTAIN, DOOR, PLATE, ROSTER},
    story::StoryBeat::{Gauntlet, RedKeyOffer, RedKeyTip},
    tower::checkpoint::Checkpoint,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn old_stair() -> Run {
    let mut r = load(super::clock_corridors::ready()).unwrap();
    r.step(Right);
    r.follow(super::clock_corridors::OUT);
    r
}

pub(super) fn ready() -> Run {
    prepared(true)
}
fn prepared(buy: bool) -> Run {
    static NO_RED: OnceLock<Value> = OnceLock::new();
    static PREPARED: OnceLock<Value> = OnceLock::new();
    let slot = (if buy { &PREPARED } else { &NO_RED }).get_or_init(|| {
        let mut r = old_stair();
        super::red_merchant::descend_to_counter(&mut r);
        if buy {
            r.confirm(RedKeyOffer).unwrap();
            r.confirm(RedKeyTip).unwrap();
        }
        // Collect reserves, reascend through the already-cleared route. No
        // teleport, RNG, synthetic stat, or granted key.
        for segment in [
            "R D2 L2 D2 R6 D R4 D3 L D2 R U L2 D2 L R U2 L7 U2 R6 U R",
            "L D L6 D2 R4 D2 R D R2 U3 R2 D3 U3 L2 D3 L3 U R5 D2 L9 R9 L2 U2 L3 D3",
            "R D R2 U7 R2 U3 L5 D9 U R U2 L U7 R L U L4 D6 R5 D3 U9 D9",
            "U4 D4 R5 U5 R5 U L U R9 L9 U9 R4 D R D9 U9 D9 U10 R5 L9",
            "D8 R D R2 D R U L3 D2 L2 U9 R4 U R6 L U L4 D10 R5 L D L8 U L U9 R9 D L D2 R D2 L D3 R",
        ] {
            r.follow(segment);
        }
        assert_eq!(
            (
                r.hero,
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold,
                r.stats.yellow_keys,
                r.stats.red_keys
            ),
            (
                loc(39, 10, 1),
                2464,
                136,
                181,
                if buy { 1454 } else { 2254 },
                2,
                u32::from(buy)
            )
        );
        let mut s = save(&r);
        s["content"] = json!("tower-f01-f39-v2");
        s
    });
    let r = load(slot.clone()).unwrap();
    let mut modern = slot.clone();
    modern["content"] = json!(checkpoint::CONTENT);
    assert_eq!(save(&r), modern);
    r
}

fn omit(s: &mut Value, site: Location) {
    s["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|c| c["site"] != json!(site));
}
fn entered() -> Run {
    let mut r = ready();
    assert!(matches!(r.step(Down),ActionResult::ChangedFloor{to} if to==loc(40,9,0)));
    r.follow("U L U D2 L3 U3");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.gold,
            r.stats.red_keys,
            r.stats.yellow_keys
        ),
        (DOOR, 2626, 1499, 0, 1)
    );
    restore(&mut r);
    assert!(matches!(
        r.step(Up),
        ActionResult::Scene {
            beat: Gauntlet(Cue::Ghosts),
            ..
        }
    ));
    r
}

fn finish(r: &mut Run) {
    use Cue::*;
    for (cue, first, last, health, gold) in [
        (Ghosts, 0, 3, 2626, 1604),
        (Warriors, 3, 6, 2512, 1739),
        (Swordsmen, 6, 9, 1015, 1904),
        (Knights, 9, 12, 280, 2099),
        (Captain, 12, 13, 280, 2199),
    ] {
        assert_eq!(r.tower.gauntlet, Some(gauntlet::Active::Cue(cue)));
        assert!(r.confirm(Gauntlet(Victory)).is_none());
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(matches!(r.step(Down), ActionResult::Dialogue(b) if b==Gauntlet(cue)));
        r.confirm(Gauntlet(cue)).unwrap();
        for (i, (s, _)) in ROSTER.iter().enumerate().take(last).skip(first) {
            assert_eq!(r.tower.gauntlet, Some(gauntlet::Active::Charging(i)));
            assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
            assert!(matches!(r.step(Down), ActionResult::Bumped));
            assert!(r.confirm(Gauntlet(cue)).is_none());
            let contact = gauntlet::arrive(&mut r.tower, r.hero, &mut r.stats).unwrap();
            assert_eq!(contact.actor, *s);
            assert_eq!(r.tower.floor(40).get(s.at), None);
            assert_eq!(r.hero, PLATE);
        }
        assert_eq!((r.stats.health, r.stats.gold), (health, gold));
    }
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    r.confirm(Gauntlet(Victory)).unwrap();
    assert!(r.confirm(Gauntlet(Victory)).is_none());
    let mut clock = 0.;
    let paid_stats = r.stats;
    for (dt, progress) in [(0., 0.), (0.15625, 0.25), (0.15625, 0.5), (8., 1.)] {
        assert!(gauntlet::tick(&mut r.tower, r.hero, &mut r.stats, &mut clock, dt).is_none());
        assert_eq!(
            gauntlet::retreat_pose(&r.tower, 40, clock),
            Some((TilePos::new(5, 5), CAPTAIN.at, progress))
        );
        assert_eq!(gauntlet::retreat_pose(&r.tower, 41, clock), None);
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(matches!(r.step(Up), ActionResult::Bumped));
        assert!(
            ROSTER
                .iter()
                .all(|(s, _)| r.tower.floor(40).get(s.at).is_none())
        );
        assert!(r.tower.landing(CAPTAIN).is_none());
    }
    let Some(gauntlet::Event::Released(changes)) =
        gauntlet::tick(&mut r.tower, r.hero, &mut r.stats, &mut clock, 0.)
    else {
        panic!("retreat must release the prizes")
    };
    assert_eq!(clock, 0.);
    assert_eq!(changes.len(), ROSTER.len() + 1); // original projection includes the plate
    assert_eq!(r.stats, paid_stats);
    assert!(gauntlet::tick(&mut r.tower, r.hero, &mut r.stats, &mut clock, 10.).is_none());
    assert!(gauntlet::complete(&r.tower));
    for (s, _) in ROSTER.iter().take(12) {
        assert_eq!(
            r.tower.floor(40).get(s.at),
            Some(&Tile::Item(gauntlet::prize(*s).unwrap()))
        )
    }
    assert_eq!(
        r.tower.floor(40).get(CAPTAIN.at),
        Some(&Tile::Stairs(Stair::Up))
    );
}

/// Replay the genuine merchant/formation route and collect every earned prize.
pub(super) fn at_upstairs() -> Run {
    let mut r = entered();
    finish(&mut r);
    restore(&mut r);
    r.follow("U3 L");
    assert_eq!(r.stats.health, 780);
    restore(&mut r);
    r.follow("L2 R6 U2 R L8");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys
        ),
        (loc(40, 1, 9), 1780, 145, 190, 2199, 4)
    );
    restore(&mut r);
    r.follow("R4");
    r
}

#[test]
fn thirteen_real_contacts_then_twelve_individual_spoils_and_no_replay() {
    let mut r = at_upstairs();
    assert!(matches!(r.step(Up), ActionResult::ChangedFloor { to } if to == loc(41, 5, 9)));
    assert!(matches!(r.step(Up), ActionResult::ChangedFloor { to } if to == loc(40, 5, 9)));
    r.follow("D9 R5");
    assert_eq!(r.hero, loc(39, 9, 0));
    r.step(Right);
    assert_eq!(r.hero, loc(40, 9, 0));
    r.follow("L4 U9");
    assert_eq!(r.hero, loc(40, 5, 9));
    assert!(r.tower.gauntlet.is_none());
    restore(&mut r);
}

#[test]
fn no_red_and_insufficient_formation_hp_refuse_with_retreat_before_or_after_payment() {
    let mut old = prepared(false); // legitimately skipped the late merchant
    old.follow("D L4 U2");
    let before = old.stats;
    assert!(matches!(
        old.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    assert_eq!((old.hero, old.stats), (loc(40, 5, 2), before));
    old.follow("D2 R5");
    assert_eq!(old.hero, loc(39, 9, 0));
    for paid in [false, true] {
        let mut r = ready();
        r.step(Down);
        if paid {
            r.follow("L4 U3");
            assert_eq!(r.hero, DOOR);
            restore(&mut r);
            r.follow("D3 R4");
        }
        r.follow("U2 D2 L4 U2");
        if paid {
            r.step(Up);
        }
        let before = save(&r);
        assert!(matches!(
            r.step(Up),
            ActionResult::GauntletRefused {
                hp_needed: Some(382)
            }
        ));
        assert_eq!(save(&r), before);
        restore(&mut r);
        assert_eq!(r.stats.red_keys, u32::from(!paid));
        r.follow(if paid { "D3 R5" } else { "D2 R5" });
        assert_eq!(r.hero, loc(39, 9, 0));
    }
}

#[test]
fn staged_f40_requires_paid_access_every_roster_delta_and_exact_reward_cells() {
    let mut r = ready();
    r.follow("D U L U D2 L3 U3");
    let paid = save(&r);
    for (s, value) in [
        (PLATE, "empty"),
        (CAPTAIN, "up_stair"),
        (ROSTER[0].0, "empty"),
        (ROSTER[0].0, "large_potion"),
    ] {
        let mut bad = paid.clone();
        append(&mut bad, s, value);
        assert!(load(bad).is_err(), "{s:?}: {value}");
    }
    for old in ["tower-f01-f39-v2", "tower-f01-f39-v1"] {
        let mut bad = paid.clone();
        bad["content"] = json!(old);
        assert!(load(bad).is_err());
    }
    r.step(Up);
    finish(&mut r);
    let won = save(&r);
    for (s, _) in ROSTER {
        let mut bad = won.clone();
        omit(&mut bad, s);
        assert!(load(bad).is_err(), "{s:?}");
    }
    for s in [
        DOOR,
        PLATE,
        shield_trap::PLATE,
        shield_trap::WALL,
        shield_trap::SHIELD,
        BUNDLE_MERCHANT,
        RED_KEY_MERCHANT,
    ] {
        let mut bad = won.clone();
        omit(&mut bad, s);
        assert!(load(bad).is_err(), "absent {s:?}");
    }
    for (s, value) in [
        (ROSTER[0].0, "blue_gem"),
        (loc(40, 0, 9), "yellow_key"),
        (loc(40, 5, 8), "up_stair"),
    ] {
        let mut bad = won.clone();
        omit(&mut bad, s);
        append(&mut bad, s, value);
        assert!(load(bad).is_err());
    }
    let mut bad = won.clone();
    bad["stats"]["yellow_keys"] = json!(4);
    assert!(load(bad).is_err());
    let mut bad = won.clone();
    bad["stats"]["red_keys"] = json!(1);
    assert!(load(bad).is_err());
    // Corrupt just the historical prefix of a genuine pre-admission run.
    // No F40 mutation can hide it: whole balance is zero with the F14 key
    // still on its cache, but the F12 key wasn't bought until after F20.
    let mut r = ready();
    r.step(Down);
    let mut bad = save(&r);
    omit(&mut bad, loc(14, 0, 8));
    append(&mut bad, loc(14, 0, 8), "red_key");
    bad["stats"]["red_keys"] = json!(0);
    assert!(
        load(bad)
            .err()
            .unwrap()
            .to_string()
            .contains("unfunded red key")
    );
}

#[cfg(feature = "dev-tools")]
#[test]
fn phasing_preserves_the_arena_and_invulnerability_never_buys_admission() {
    let mut r = ready();
    r.follow("D U2 D2 L4 U2");
    let powers = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let before = r.stats;
    assert!(matches!(
        r.step_with(Up, powers),
        ActionResult::GauntletRefused {
            hp_needed: Some(382)
        }
    ));
    assert_eq!(r.stats, before);
    for x in 0..=10 {
        if x == 5 {
            continue;
        }
        r.hero = loc(40, x, 2);
        assert!(matches!(r.step_with(Up, powers), ActionResult::Bumped));
    }
}

#[test]
fn formation_admission_checks_exact_survival_penetration_and_coin_headroom() {
    let mut r = ready();
    r.follow("D U L U D2 L3 U2");
    assert_eq!(r.hero, loc(40, 5, 2));
    r.stats.health = 2346;
    assert!(matches!(
        r.step(Up),
        ActionResult::GauntletRefused { hp_needed: Some(1) }
    ));
    assert_eq!(r.stats.red_keys, 1);
    r.stats.health += 1;
    r.stats.attack = 105;
    assert!(matches!(
        r.step(Up),
        ActionResult::GauntletRefused { hp_needed: None }
    ));
    r.stats.attack = 136;
    // Arithmetic boundary on a synthetic Coin holder, not a pre-F40 Coin route.
    r.stats.has_lucky_coin = true;
    r.stats.gold = crate::game::stats::MAX_SAVED_STAT - 1399;
    assert!(matches!(r.step(Up), ActionResult::CombatRewardLimit));
    r.stats.gold -= 1;
    assert!(gauntlet::refusal(&r.tower, &r.stats).is_none());
    r.stats.has_lucky_coin = false;
    r.stats.gold = 1499;
    r.step(Up);
    assert_eq!((r.hero, r.stats.red_keys), (DOOR, 0));
    r.step(Up);
    for cue in [
        Cue::Ghosts,
        Cue::Warriors,
        Cue::Swordsmen,
        Cue::Knights,
        Cue::Captain,
    ] {
        r.confirm(Gauntlet(cue)).unwrap();
        while matches!(r.tower.gauntlet, Some(gauntlet::Active::Charging(_))) {
            gauntlet::arrive(&mut r.tower, r.hero, &mut r.stats).unwrap();
        }
    }
    assert_eq!((r.stats.health, r.stats.gold), (1, 2199));
}
