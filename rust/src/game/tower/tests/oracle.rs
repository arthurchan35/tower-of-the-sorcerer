//! Continue the real F24 route through the two sealed chambers' outer halls.
use super::checkpoints::restore;
use super::upper_corridors::{append, at_floor24, load, save};
use super::*;
use crate::game::story::{READINESS_GUIDE, StoryBeat::ReadinessHint};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn previous_slot() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut v = save(&at_floor24());
        v["content"] = json!("tower-f01-f24-v1");
        v
    })
    .clone()
}

#[test]
fn outer_stairs_work_in_both_directions_oracle_is_optional_costless_and_once_only() {
    let mut r = load(previous_slot()).unwrap();
    let stats = r.stats;
    assert_eq!(
        (
            r.hero,
            stats.health,
            stats.attack,
            stats.defense,
            stats.gold
        ),
        (loc(24, 1, 0), 1719, 84, 135, 539)
    );
    assert_eq!(
        (
            stats.yellow_keys,
            stats.blue_keys,
            stats.red_keys,
            stats.has_cross
        ),
        (3, 0, 0, true)
    );
    assert!(r.confirm(ReadinessHint).is_none());

    for (entry, ascent) in [(25, Up), (26, Left)] {
        assert!(
            matches!(r.step(ascent), ActionResult::ChangedFloor { to } if to == loc(entry, 1, 0))
        );
        r.follow("R4");
        let contact = r.step(Up);
        if entry == 25 {
            assert!(matches!(
                contact,
                ActionResult::LockedDoor {
                    color: DoorColor::Red
                }
            ));
        } else {
            assert!(matches!(
                contact,
                ActionResult::BlockedBy {
                    blocker: Blocker::SealedGate(DoorColor::Red)
                }
            ));
        }
        assert_eq!((r.hero, r.stats), (loc(entry, 5, 0), stats));
        restore(&mut r);
        r.follow("L4");
    }
    r.step(Up);
    assert_eq!(r.hero, loc(27, 1, 0));
    // F28 is reachable without a conversation or any keys; take its eastern stair back.
    r.follow("R8");
    assert!(matches!(
        r.step(Right),
        ActionResult::ChangedFloor { to } if to == loc(28, 9, 0)
    ));
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(27, 9, 0)));
    r.follow("L4 U9");
    assert_eq!(r.hero, loc(27, 5, 9));
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::Dialogue(ReadinessHint)));
    assert_eq!(save(&r), before);
    assert_eq!(r.confirm(ReadinessHint), Some(vec![READINESS_GUIDE]));
    assert!(r.confirm(ReadinessHint).is_none());
    assert_eq!(r.stats, stats);
    restore(&mut r);
    assert!(matches!(r.step(Up), ActionResult::Moved { to } if to == READINESS_GUIDE.at));
    restore(&mut r);
    assert_eq!(
        load(before)
            .unwrap()
            .tower
            .floor(27)
            .get(READINESS_GUIDE.at),
        Some(&Tile::Story(ReadinessHint))
    );

    r.follow("D10 R4");
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(28,9,0)));
    r.step(Right);
    r.follow("L8");
    for (floor, descent) in [(26, Up), (25, Left), (24, Up)] {
        assert!(
            matches!(r.step(descent), ActionResult::ChangedFloor { to } if to == loc(floor, 1, 0))
        );
    }
    assert_eq!(r.stats, stats);
    restore(&mut r);
    assert_eq!(
        r.tower
            .floor(23)
            .iter()
            .filter(|(_, t)| matches!(t, Tile::LetterWall(crate::game::LetterWall::Revealed)))
            .count(),
        43
    );
    r.follow("U L U R4 U10");
    assert_eq!(r.hero, READINESS_GUIDE);
    assert!(r.confirm(ReadinessHint).is_none());
}

#[test]
fn older_revisions_cannot_claim_new_floors_and_sealed_rooms_cannot_be_forged() {
    let old = previous_slot();
    for site in [loc(25, 1, 0), loc(26, 1, 0), loc(27, 1, 0)] {
        let mut forged = old.clone();
        forged["hero"] = json!(site);
        assert!(load(forged).is_err());
    }
    let mut forged = old.clone();
    append(&mut forged, READINESS_GUIDE, "empty");
    assert!(load(forged).is_err());

    let baseline = save(&load(old).unwrap());
    for site in [
        loc(25, 5, 1),
        loc(25, 5, 2),
        loc(25, 5, 5),
        loc(26, 5, 1),
        loc(26, 5, 2),
        loc(26, 5, 3),
        loc(26, 5, 4),
        loc(26, 5, 5),
    ] {
        let mut forged = baseline.clone();
        append(&mut forged, site, "empty");
        assert!(load(forged).is_err(), "removed {site:?}");
    }
    for x in [3, 4, 6, 7] {
        let mut forged = baseline.clone();
        append(&mut forged, loc(25, x, 3), "red_key");
        assert!(load(forged).is_err(), "invented a future Archmage prize");
    }
    for site in [loc(25, 4, 5), loc(26, 5, 4), READINESS_GUIDE, loc(31, 1, 0)] {
        let mut forged = baseline.clone();
        forged["hero"] = json!(site);
        assert!(
            load(forged).is_err(),
            "hero reached sealed or occupied {site:?}"
        );
    }
    let mut before_vampire = save(&super::foothold::eastern_orc_route());
    append(&mut before_vampire, READINESS_GUIDE, "empty");
    assert!(load(before_vampire).is_err());
}

// Isolate contact with all deferred tiles (even from inside locked rooms).
// These deliberately unreachable fixtures do not supply the normal route above.
fn check_dormant_contacts(rules: TurnRules) {
    let mut r = load(previous_slot()).unwrap();
    r.stats.red_keys = 3;
    r.stats.attack = 1000;
    let stats = r.stats;
    for (site, blocker) in [
        (loc(26, 5, 1), Blocker::SealedGate(DoorColor::Red)),
        (loc(26, 5, 2), Blocker::SealedGate(DoorColor::Red)),
        (loc(26, 5, 3), Blocker::SealedGate(DoorColor::Red)),
        (loc(26, 5, 5), Blocker::Princess),
    ] {
        let from = Location {
            at: site.at.step(Down),
            ..site
        };
        r.hero = from;
        assert!(
            matches!(r.step_with(Up, rules), ActionResult::BlockedBy { blocker: b } if b == blocker)
        );
        assert_eq!((r.hero, r.stats), (from, stats));
        assert_eq!(
            r.tower.floor(site.floor).get(site.at),
            Some(&Tile::Blocker(blocker))
        );
    }
    let lava: Vec<_> = r
        .tower
        .floor(26)
        .iter()
        .filter_map(|(at, t)| (*t == Tile::Lava).then_some(at))
        .collect();
    assert_eq!(lava.len(), 19);
    for at in lava {
        let from = Location {
            floor: 26,
            at: at.step(Down),
        };
        r.hero = from;
        assert!(matches!(r.step_with(Up, rules), ActionResult::Lava));
        assert_eq!((r.hero, r.stats), (from, stats));
    }
    r.hero = loc(27, 9, 0);
    assert!(matches!(
        r.step_with(Right, rules),
        ActionResult::ChangedFloor { to } if to == loc(28,9,0)
    ));
    assert_eq!((r.hero, r.stats), (loc(28, 9, 0), stats));
}

#[test]
fn spare_keys_and_strength_do_not_spend_or_trigger_future_encounters() {
    check_dormant_contacts(TurnRules::STANDARD);
}

#[cfg(feature = "dev-tools")]
#[test]
fn dev_controls_neither_defeat_the_archmage_nor_start_the_princess_plot() {
    check_dormant_contacts(TurnRules {
        no_clip: true,
        invulnerable: true,
    });
}
