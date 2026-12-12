//! F46's optional room costs one blue key, not a free shop on the eastern path.
use super::{
    eastern_aisle::funded,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    jar::{GOLDEN, GOLDEN_GATE},
    story::{self, StoryBeat::GoldenJarOffer},
};
use serde_json::json;

fn threshold() -> Run {
    let mut r = funded();
    r.follow("R L U");
    assert_eq!((r.hero, r.stats.blue_keys), (loc(46, 9, 10), 2));
    r
}

fn pay(r: &mut Run) {
    let expected = PlayerStats {
        blue_keys: r.stats.blue_keys - 1,
        ..r.stats
    };
    assert!(
        matches!(r.step(Left), ActionResult::OpenedDoor { at, color: DoorColor::Blue } if at == GOLDEN_GATE.at)
    );
    assert_eq!((r.hero, r.stats), (GOLDEN_GATE, expected));
    r.follow("L2");
    assert_eq!(r.hero, loc(46, 6, 10));
}

#[test]
fn all_three_rooted_berths_reopen_after_one_blue_payment_and_refusal_is_atomic() {
    let mut r = threshold();
    pay(&mut r);
    for (path, stance, direction) in [
        ("", loc(46, 6, 10), Left),
        ("D L", loc(46, 5, 9), Up),
        ("L U", loc(46, 4, 10), Right),
    ] {
        r.follow(path);
        assert_eq!(r.hero, stance);
        let before = save(&r);
        assert!(matches!(
            r.step(direction),
            ActionResult::Dialogue(GoldenJarOffer)
        ));
        assert_eq!(save(&r), before);
        r = load(before).unwrap();
    }
    r.follow("D R2 U");
    r.stats.gold = 199; // exact no-draw boundary; the native poor route retains its genuine 67.
    let before = save(&r);
    let response = GOLDEN
        .confirm(&r.tower, r.hero, &mut r.stats, TurnRules::STANDARD)
        .unwrap();
    assert_eq!(response.status, "You need 200 gold for the Golden Jar.");
    assert!(response.changes.is_empty() && response.next.is_none());
    assert_eq!(save(&r), before);
    r.follow("R4");
    assert_eq!((r.hero, r.stats.blue_keys), (loc(45, 9, 10), 1));
    r.follow("R L U L3");
    assert_eq!(save(&r), before);
}

#[test]
fn invalid_actor_berth_or_assist_cannot_spend_or_pass_a_keyless_door() {
    let mut r = threshold();
    let outside = r.hero;
    r.hero = loc(46, 6, 10);
    assert!(matches!(r.step(Left), ActionResult::Bumped));
    assert!(r.confirm(GoldenJarOffer).is_none());
    r.hero = outside;
    r.stats.blue_keys = 0;
    for rules in [
        TurnRules::STANDARD,
        TurnRules {
            no_clip: true,
            invulnerable: false,
        },
    ] {
        let before = r.stats;
        assert!(matches!(
            r.step_with(Left, rules),
            ActionResult::LockedDoor {
                color: DoorColor::Blue
            }
        ));
        assert_eq!((r.hero, r.stats), (outside, before));
    }
    let mut r = threshold();
    pay(&mut r);
    let berth = r.hero;
    let before = r.stats;
    for (no_clip, invulnerable) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            no_clip,
            invulnerable,
        };
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert!(
            story::confirm(
                &mut r.tower,
                &mut r.stats,
                &mut r.hero,
                GoldenJarOffer,
                rules
            )
            .is_none()
        );
    }
    for bad in [GOLDEN.site, loc(45, 6, 10), loc(46, 7, 10), loc(46, 5, 11)] {
        r.hero = bad;
        assert!(r.confirm(GoldenJarOffer).is_none());
    }
    r.hero = berth;
    r.tower.set(berth, Tile::Wall);
    assert!(matches!(r.step(Left), ActionResult::Bumped));
    assert!(r.confirm(GoldenJarOffer).is_none());
    r.tower.clear(berth);
    r.tower.clear(GOLDEN.site);
    assert!(r.confirm(GoldenJarOffer).is_none());
    assert_eq!(r.stats, before);
}

#[test]
fn pre_v18_cannot_claim_a_room_or_payment_and_current_saves_require_the_funded_root() {
    let mut r = threshold();
    let closed = save(&r);
    pay(&mut r);
    let inside = save(&r);
    r.follow("R4");
    let outside_paid = save(&r);
    for input in [&inside, &outside_paid] {
        let recovered = load(input.clone()).unwrap();
        assert_eq!(&save(&recovered), input);
        // The F33 elder revision must not reseal a paid v18 Golden Jar room.
        let mut v18 = input.clone();
        v18["content"] = json!("tower-f01-f50-v18");
        assert_eq!(&save(&load(v18).unwrap()), input);
        let mut free = input.clone();
        free["stats"]["blue_keys"] = closed["stats"]["blue_keys"].clone();
        assert!(load(free).is_err());
    }
    for ver in ["tower-f01-f46-v1", "tower-f01-f50-v17"] {
        let mut migrated = closed.clone();
        migrated["content"] = json!(ver);
        assert_eq!(save(&load(migrated.clone()).unwrap()), closed);
        // Even a balanced payment, off the floor, could not exist at the older revision.
        let mut old = outside_paid.clone();
        old["content"] = json!(ver);
        assert!(load(old).is_err());
        for stance in [GOLDEN_GATE, loc(46, 6, 10), loc(46, 5, 9), loc(46, 3, 9)] {
            for mut bad in [closed.clone(), migrated.clone()] {
                bad["hero"] = json!(stance);
                assert!(load(bad).is_err());
            }
        }
    }
    for (site, kind) in [
        (GOLDEN.site, "empty"),
        (loc(46, 2, 10), "empty"),
        (loc(46, 5, 0), "empty"),
        (loc(46, 8, 9), "empty"),
        (GOLDEN_GATE, "revealed_wall"),
    ] {
        let mut bad = closed.clone();
        append(&mut bad, site, kind);
        assert!(load(bad).is_err());
    }
}
