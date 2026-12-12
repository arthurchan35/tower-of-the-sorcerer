use super::{
    checkpoints::restore,
    prison::after_escape,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    handbook::{self, ACTOR, Cue::*, GIVER},
    story::{self, StoryBeat::Handbook},
};
use serde_json::json;

fn approach() -> Run {
    let mut r = after_escape();
    r.follow("R3 U6 R6");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(3, 10, 6), 376, 5)
    );
    r
}

#[test]
fn the_old_man_finishes_three_distinct_cues_without_moving_or_charging_the_hero() {
    for (path, contact) in [("", Up), ("L U", Right)] {
        let mut r = approach();
        r.follow(path);
        let unchanged = (r.stats, r.hero);
        let before = save(&r);
        assert!(r.confirm(Handbook(Farewell)).is_none());
        assert!(matches!(
            r.step(contact),
            ActionResult::Dialogue(Handbook(Gift))
        ));
        assert!(r.confirm(Handbook(Farewell)).is_none());
        for (cue, next) in [
            (Gift, Some(Instructions)),
            (Instructions, Some(Farewell)),
            (Farewell, None),
        ] {
            assert!(!r.tower.has_handbook());
            assert!(matches!(r.step(Left),ActionResult::Dialogue(Handbook(actual)) if actual==cue));
            assert!(checkpoint::Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
            let reply = story::confirm(
                &mut r.tower,
                &mut r.stats,
                &mut r.hero,
                Handbook(cue),
                TurnRules::STANDARD,
            )
            .unwrap();
            assert_eq!(reply.next, next.map(Handbook));
            assert_eq!(
                reply.changes,
                if next.is_none() { vec![GIVER] } else { vec![] }
            );
            assert!(r.confirm(Handbook(cue)).is_none(), "replayed cue");
        }
        assert_eq!((r.stats, r.hero), unchanged);
        let mut expected = before;
        append(&mut expected, GIVER, "empty");
        assert_eq!(save(&r), expected);
        restore(&mut r);
        assert!(r.tower.has_handbook());
        assert!(matches!(r.step(contact), ActionResult::Moved { .. }));
        assert_eq!(r.hero, GIVER);
        assert!(r.confirm(Handbook(Farewell)).is_none());
    }
}

#[test]
fn handbook_contact_is_grounded_adjacent_and_never_awarded_by_an_assist() {
    let mut r = approach();
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable,
            no_clip,
        };
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert!(matches!(r.step(Up), ActionResult::Dialogue(Handbook(Gift))));
        for cue in [Gift, Instructions, Farewell] {
            assert!(handbook::confirm(&mut r.tower, r.hero, cue, rules).is_none());
            if cue != Farewell {
                assert!(r.confirm(Handbook(cue)).is_some());
            }
        }
        assert!(!r.tower.has_handbook());
        r.tower.handbook_cue = None;
    }
    for hero in [loc(3, 10, 8), loc(3, 9, 6), loc(2, 10, 6), GIVER] {
        assert!(matches!(
            handbook::speak(&mut r.tower, hero, TurnRules::STANDARD),
            ActionResult::Bumped
        ));
    }
    let mut fresh = Run::new();
    fresh.hero = loc(3, 10, 6);
    assert!(matches!(fresh.step(Up), ActionResult::Bumped));
}

#[test]
fn only_the_v10_giver_empty_delta_with_real_escape_and_rooted_approach_grants_ownership() {
    let before = save(&approach());
    for version in ["tower-f01-f50-v7", "tower-f01-f50-v8", "tower-f01-f50-v9"] {
        let mut old = before.clone();
        old["content"] = json!(version);
        let resumed = load(old.clone()).unwrap();
        assert_eq!(resumed.tower.floor(3).get(GIVER.at), Some(&ACTOR));
        assert_eq!(save(&resumed), before);
        append(&mut old, GIVER, "empty");
        assert!(load(old).is_err());
    }
    for wrong in [
        "tunnel",
        "farewell",
        "blue_key_tip",
        "early_blue_key_tip",
        "wall",
    ] {
        let mut bad = before.clone();
        append(&mut bad, GIVER, wrong);
        assert!(load(bad).is_err());
    }
    let mut good = before.clone();
    append(&mut good, GIVER, "empty");
    assert!(load(good.clone()).unwrap().tower.has_handbook());
    // Each is actual evidence of capture, tunnel or access (incl. the F1 route).
    for scar in [
        loc(3, 4, 2),
        loc(2, 2, 4),
        loc(2, 1, 4),
        loc(3, 6, 6),
        loc(1, 5, 2),
    ] {
        let mut bad = good.clone();
        let cells = bad["cells"].as_array_mut().unwrap();
        let len = cells.len();
        cells.retain(|c| c["site"] != json!(scar));
        assert_eq!(cells.len() + 1, len, "absent fixture {scar:?}");
        assert!(load(bad).is_err(), "receipt without {scar:?}");
    }
    let mut partial = good;
    // Farewell is an introduced actor; an unchanged empty exit represents the finished exchange.
    append(&mut partial, loc(2, 0, 2), "farewell");
    assert!(load(partial).is_err());
    let mut minted = save(&Run::new());
    append(&mut minted, GIVER, "empty");
    assert!(load(minted).is_err());
}

#[test]
fn bare_f3_red_slime_forecast_matches_actual_combat_then_live_row_disappears() {
    let mut r = approach();
    r.step(Up);
    for c in [Gift, Instructions, Farewell] {
        r.confirm(Handbook(c)).unwrap();
    }
    let snapshot = handbook::Book::open(&r.tower, r.hero.floor, &r.stats);
    let red = snapshot.entries().iter().find(|e| e.enemy.id == 2).unwrap();
    assert_eq!(
        (&*red.name, red.count, red.gold, red.loss),
        ("Red Slime", 1, 2, handbook::Loss::Survive(50))
    );
    assert!(snapshot.entries().iter().any(|e| e.count > 1));
    r.follow("L3 D4 D");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(3, 7, 1), 326, 7)
    );
    assert!(
        !handbook::Book::open(&r.tower, 3, &r.stats)
            .entries()
            .iter()
            .any(|e| e.enemy.id == 2)
    );
    r.follow("U5 L3 D6 L4");
    assert_eq!(r.hero, loc(2, 0, 1));
    let other = handbook::Book::open(&r.tower, 2, &r.stats);
    assert!(other.entries().iter().any(|e| e.enemy.id == 21));
    assert!(!other.entries().iter().any(|e| e.enemy.id == 2));
}
