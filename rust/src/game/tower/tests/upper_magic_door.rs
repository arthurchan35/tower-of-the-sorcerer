//! The static F49 upper seal listens to two local Black Knights, independently
//! of the Highs below and the Demon King's separate, temporary seal above.
use super::checkpoints::restore;
use super::lower_magic_door::drop_delta;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, guard_gate::F49_UPPER};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(super) fn chamber() -> Run {
    static ENTRY: OnceLock<Value> = OnceLock::new();
    let slot = ENTRY.get_or_init(|| {
        let mut r = super::red_entry::strong_stair();
        r.follow("D R3 U D R2 U L U2");
        assert_eq!(r.hero, loc(49, 5, 3));
        // Explicit threshold fixture over an ordinary campaign: at A255/D251
        // each Knight takes three counters of 179; its real F48 return needs 401.
        r.stats.attack = 255;
        r.stats.health = 401 + 2 * 537;
        save(&r)
    });
    load(slot.clone()).unwrap()
}

fn old(mut slot: Value, revision: u8) -> Value {
    slot["content"] = json!(format!("tower-f01-f49-v{revision}"));
    drop_delta(&mut slot, F49_UPPER);
    slot
}

fn defeat(r: &mut Run, dir: Direction, last: bool) {
    assert!(matches!(r.step(dir), ActionResult::Fought {
        outcome: CombatOutcome::PlayerWins { hp_lost: 537, gold_gained: 120 },
        opened_gate, dialogue: None, ..
    } if opened_gate == last.then_some(GateOpening::One(F49_UPPER))));
}

fn blocked(r: &mut Run, rules: TurnRules, blocker: Blocker) {
    let before = save(r);
    assert!(
        matches!(r.step_with(Up, rules), ActionResult::BlockedBy { blocker: hit } if hit == blocker)
    );
    assert_eq!(save(r), before);
}

fn underfunded_demon(r: &mut Run, rules: TurnRules) {
    let before = save(r);
    assert!(matches!(
        r.step_with(Up, rules),
        ActionResult::DemonRefused {
            hp_needed: Some(2041)
        }
    ));
    assert_eq!(save(r), before);
}

#[test]
fn legacy_zero_one_and_two_kills_restore_the_exact_remaining_roster_in_both_orders() {
    for (first, second) in [(Left, Right), (Right, Left)] {
        let mut r = chamber();
        let entrance = save(&r);
        r.stats.health = 937;
        let refused = save(&r);
        assert!(matches!(
            r.step(first),
            ActionResult::WizardRefused { hp_needed: 1 }
        ));
        assert_eq!(save(&r), refused);
        r = load(old(entrance.clone(), 10)).unwrap();
        assert_eq!(save(&r), entrance);
        blocked(&mut r, TurnRules::STANDARD, Blocker::MagicDoor);
        let base = r.stats;
        defeat(&mut r, first, false);
        let one = save(&r);
        r = load(old(one.clone(), 10)).unwrap();
        assert_eq!(save(&r), one);
        r.step(second);
        blocked(&mut r, TurnRules::STANDARD, Blocker::MagicDoor);
        defeat(&mut r, second, true);
        assert_eq!(
            r.stats,
            PlayerStats {
                health: 401,
                gold: base.gold + 240,
                ..base
            }
        );
        r.step(first);
        let both = save(&r);
        for rev in 2..=10 {
            // Loading adds only the earned door delta and current header; no
            // gold, stat change, new trigger, or replay of the last victory.
            assert_eq!(save(&load(old(both.clone(), rev)).unwrap()), both);
        }
        r = load(old(both, 10)).unwrap();
        assert!(matches!(r.step(Up), ActionResult::Moved { to } if to == F49_UPPER.at));
        restore(&mut r);
        underfunded_demon(&mut r, TurnRules::STANDARD);
        assert!(matches!(r.step(Left), ActionResult::Bumped));
        assert!(matches!(r.step(Right), ActionResult::Bumped));
        let mut stranded = save(&r);
        stranded["stats"]["health"] = json!(400);
        assert!(load(stranded).is_err());
        r.follow("D4 L5");
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold),
            (loc(48, 0, 1), 401, base.gold + 240)
        );
    }
}

#[test]
fn legacy_upper_claims_and_noncanonical_or_unreachable_modern_histories_are_rejected() {
    let mut r = chamber();
    defeat(&mut r, Left, false);
    let one = save(&r);
    for v in [one.clone(), old(one.clone(), 10)] {
        let mut bad = v.clone();
        bad["hero"] = json!(F49_UPPER);
        assert!(load(bad).is_err());
        let mut bad = v;
        append(&mut bad, F49_UPPER, "empty");
        assert!(load(bad).is_err());
    }
    r.step(Right);
    defeat(&mut r, Right, true);
    let earned = save(&r);
    for version in ["tower-f01-f49-v11", checkpoint::CONTENT] {
        let mut canonical = earned.clone();
        canonical["content"] = json!(version);
        assert_eq!(save(&load(canonical.clone()).unwrap()), earned);
        drop_delta(&mut canonical, F49_UPPER);
        assert!(load(canonical).is_err(), "missing earned gate in {version}");
    }
    for rev in [2, 10] {
        let mut bad = earned.clone();
        bad["content"] = json!(format!("tower-f01-f49-v{rev}"));
        assert!(load(bad).is_err(), "old receipt for previously sealed door");
        let mut bad = old(earned.clone(), rev);
        bad["hero"] = json!(F49_UPPER);
        assert!(load(bad).is_err(), "old pose on previously sealed door");
    }
    for site in [loc(49, 4, 3), loc(49, 6, 3)] {
        let mut bad = earned.clone();
        drop_delta(&mut bad, site);
        assert!(load(bad).is_err(), "open upper seal with a revived Knight");
    }
    for v in [earned.clone(), old(earned, 10)] {
        // Resurrect the F48 stair Apprentice or undo both Highs and their
        // lower seal. The F49 receipt cannot act as its own reachability seed.
        for missing in [
            vec![loc(48, 0, 2)],
            vec![loc(49, 4, 1), loc(49, 6, 1), loc(49, 5, 2)],
        ] {
            let mut bad = v.clone();
            for site in missing {
                drop_delta(&mut bad, site);
            }
            assert!(load(bad).is_err(), "disconnected F49 history");
        }
        for site in [loc(49, 4, 4), loc(49, 6, 4), loc(49, 5, 5), loc(49, 5, 6)] {
            let mut bad = v.clone();
            bad["hero"] = json!(site);
            assert!(load(bad).is_err(), "upper gate does not open {site:?}");
            let mut bad = v.clone();
            append(&mut bad, site, "empty");
            assert!(load(bad).is_err());
        }
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_cannot_credit_a_guard_or_cross_the_later_center_or_side_walls() {
    let mut r = chamber();
    let powers = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    blocked(&mut r, powers, Blocker::MagicDoor);
    defeat(&mut r, Left, false);
    assert!(matches!(r.step_with(Up, powers), ActionResult::Bumped));
    r.step(Right);
    blocked(&mut r, powers, Blocker::MagicDoor);
    defeat(&mut r, Right, true);
    r.follow("L U");
    assert_eq!(r.hero, F49_UPPER);
    for dir in [Left, Right] {
        assert!(matches!(r.step_with(dir, powers), ActionResult::Bumped));
    }
    underfunded_demon(&mut r, powers);
}
