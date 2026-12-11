//! The same ordinary inputs that reach F27 continue through the secret passage
//! and the six guards. No spawned keys, synthetic fights or developer toggles.
use super::checkpoints::restore;
use super::upper_corridors::{append, at_floor24, load, save, to_letters};
use super::*;
use crate::game::CombatOutcome;
use crate::game::story::StoryBeat::{FindLetters, ReadinessHint};
use crate::game::{
    letter_thief::{self, Cue, GREETING},
    tower::checkpoint::Checkpoint,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn floor27_slot(complete: bool) -> Value {
    static FULL: OnceLock<Value> = OnceLock::new();
    static PARTIAL: OnceLock<Value> = OnceLock::new();
    let slot = if complete { &FULL } else { &PARTIAL };
    slot.get_or_init(|| {
        let mut r = if complete {
            at_floor24()
        } else {
            let mut r = to_letters();
            assert!(matches!(r.step(Right), ActionResult::RevealedWall { .. }));
            r.follow("D4 R10 U5");
            r
        };
        assert_eq!(r.hero, loc(24, 1, 0));
        r.follow("U L U R4 U9");
        assert!(matches!(r.step(Up), ActionResult::Dialogue(ReadinessHint)));
        r.confirm(ReadinessHint).unwrap();
        r.follow("D9 R4");
        assert_eq!(r.hero, loc(27, 9, 0));
        let mut slot = save(&r);
        slot["content"] = json!("tower-f01-f27-v1");
        slot
    })
    .clone()
}

fn approach(r: &mut Run) {
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(28,9,0)));
    r.follow("L9");
    assert_eq!(r.hero, loc(29, 0, 1));
    r.follow("U9 R5");
    assert_eq!(r.hero, loc(29, 5, 10));
}

fn open(r: &mut Run) {
    assert!(matches!(r.step(Down), ActionResult::Dialogue(GREETING)));
    for cue in Cue::ALL {
        r.confirm(cue.beat()).unwrap();
    }
    assert_eq!(letter_thief::tick(&mut r.tower, 2.1), Some(loc(29, 5, 9)));
    assert!(r.confirm(GREETING).is_none());
    r.follow("D10");
    assert_eq!(r.hero, loc(30, 5, 1));
}

/// A slot earned through the same lower-floor story, letters and six real slime fights.
pub(super) fn floor30_slot() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = load(floor27_slot(true)).unwrap();
        approach(&mut r);
        open(&mut r);
        r.follow("U5 L3 R6 L3 U3");
        assert_eq!(r.hero, loc(30, 5, 9));
        let mut v = save(&r);
        v["content"] = json!("tower-f01-f30-v1");
        v
    })
    .clone()
}

fn drop_delta(v: &mut Value, site: Location) {
    let cells = v["cells"].as_array_mut().unwrap();
    let n = cells.len();
    cells.retain(|c| c["site"] != json!(site));
    assert_eq!(cells.len() + 1, n);
}

#[test]
fn incomplete_letters_leave_a_repeatable_hint_and_all_stats_and_cells_unchanged() {
    let mut r = load(floor27_slot(false)).unwrap();
    let stats = r.stats;
    assert!(r.confirm(FindLetters).is_none());
    r.step(Right);
    r.follow("L2 U6");
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::Merchant
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(28, 7, 6), stats));
    r.follow("D6 R3");
    approach(&mut r);
    let before = save(&r);
    for _ in 0..2 {
        assert!(matches!(r.step(Down), ActionResult::Dialogue(FindLetters)));
        assert!(r.confirm(GREETING).is_none());
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert_eq!(r.confirm(FindLetters), Some(vec![]));
        assert_eq!(before, save(&r));
        restore(&mut r);
    }
    assert!(r.tower.landing(loc(29, 5, 0)).is_none());
    r.follow("L5 D10");
    assert_eq!(r.hero, loc(28, 1, 0));
    r.follow("R9");
    assert_eq!((r.hero, r.stats), (loc(27, 9, 0), stats));

    // 42 is not enough either. Reveals change visibility, never walkability.
    let mut almost = floor27_slot(true);
    drop_delta(&mut almost, loc(23, 1, 9));
    let mut r = load(almost).unwrap();
    approach(&mut r);
    assert!(matches!(r.step(Down), ActionResult::Dialogue(FindLetters)));
    assert!(r.confirm(GREETING).is_none());
}

#[test]
fn confirmed_message_opens_only_its_wall_and_six_real_victories_open_the_seal() {
    let mut r = load(floor27_slot(true)).unwrap();
    let before = r.stats;
    assert_eq!(
        (
            before.health,
            before.attack,
            before.defense,
            before.gold,
            before.yellow_keys,
            before.has_cross
        ),
        (1719, 84, 135, 539, 3, true)
    );
    assert!(r.confirm(GREETING).is_none()); // not on this floor
    approach(&mut r);
    assert!(r.confirm(FindLetters).is_none());
    let closed = save(&r);
    assert!(matches!(r.step(Down), ActionResult::Dialogue(GREETING)));
    let actor = loc(29, 5, 9);
    let wall = loc(29, 5, 8);
    let stair = loc(29, 5, 0);
    for cue in Cue::ALL {
        assert_eq!(r.tower.floor(29).get(wall.at), Some(&Tile::Wall));
        assert_eq!(
            r.tower.floor(29).get(actor.at),
            Some(&Tile::Story(GREETING))
        );
        assert!(r.tower.landing(stair).is_none());
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        for wrong in Cue::ALL.into_iter().filter(|other| *other != cue) {
            assert!(r.confirm(wrong.beat()).is_none());
        }
        assert!(r.confirm(FindLetters).is_none());
        assert!(matches!(r.step(Down), ActionResult::Dialogue(beat) if beat == cue.beat()));
        assert!(matches!(
            load(closed.clone()).unwrap().step(Down),
            ActionResult::Dialogue(GREETING)
        ));
        let changes = r.confirm(cue.beat()).unwrap();
        if cue == Cue::Farewell {
            assert_eq!(changes, [wall, actor]);
        } else {
            assert!(changes.is_empty());
        }
    }
    for _ in 0..9 {
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        assert!(matches!(r.step(Down), ActionResult::ThiefTravel));
        assert!(r.confirm(Cue::Farewell.beat()).is_none());
        assert!(r.tower.landing(stair).is_none());
        assert!(r.tower.floor(29).get(wall.at).is_none());
        assert_eq!(
            r.tower.floor(29).get(actor.at),
            Some(&Tile::Story(GREETING))
        );
        assert!(r.tower.displayed_tile(actor).is_none());
        assert!(letter_thief::tick(&mut r.tower, 0.2).is_none());
    }
    assert_eq!(letter_thief::tick(&mut r.tower, 0.21), Some(actor));
    assert!(letter_thief::tick(&mut r.tower, 1.).is_none());
    assert_eq!((r.hero, r.stats), (loc(29, 5, 10), before));
    let mut complete = closed;
    append(&mut complete, actor, "empty");
    append(&mut complete, wall, "empty");
    assert_eq!(
        save(&r),
        complete,
        "only the paired cells change, not the strokes or stats"
    );
    restore(&mut r);
    r.follow("D10");
    assert_eq!(r.hero, loc(30, 5, 1));
    r.follow("D U9");
    assert_eq!(r.hero, loc(29, 5, 10));
    r.follow("D10");
    assert_eq!(r.hero, loc(30, 5, 1));
    restore(&mut r);
    assert_eq!(r.stats, before);

    r.follow("U5");
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.follow("L3 R5 L2");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(30, 5, 6), 1719, 553)
    );
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    restore(&mut r);
    r.follow("R2");
    assert!(matches!(r.step(Right), ActionResult::Fought {
        outcome: CombatOutcome::PlayerWins {hp_lost:0,gold_gained:8},
        opened_gate: Some(GateOpening::One(site)), dialogue:None, ..
    } if site == loc(30,5,7)));
    let after = PlayerStats {
        gold: before.gold + 22,
        ..before
    };
    assert_eq!(r.stats, after);
    restore(&mut r);
    r.follow("L3 U3");
    assert!(matches!(r.step(Up), ActionResult::ChangedFloor {to} if to == loc(31,5,9)));
    assert!(matches!(r.step(Up), ActionResult::ChangedFloor {to} if to == loc(30,5,9)));
    assert_eq!(r.hero, loc(30, 5, 9));
    r.follow("D9");
    assert_eq!(r.hero, loc(29, 5, 1));
    r.follow("U9 L5 D10 R9");
    assert_eq!((r.hero, r.stats), (loc(27, 9, 0), after));
    restore(&mut r);
    approach(&mut r);
    r.follow("D10 U5 L3 R6");
    assert_eq!((r.hero, r.stats), (loc(30, 8, 6), after));
}

#[test]
fn old_headers_partial_passages_forged_slime_victories_and_dangling_seals_are_rejected() {
    let old = floor27_slot(true);
    for site in [loc(28, 9, 0), loc(29, 0, 1), loc(30, 5, 1)] {
        let mut forged = old.clone();
        forged["hero"] = json!(site);
        assert!(load(forged).is_err());
    }
    let mut forged = old.clone();
    append(&mut forged, loc(30, 3, 6), "empty");
    assert!(load(forged).is_err());

    let mut r = load(old).unwrap();
    approach(&mut r);
    let intact = save(&r);
    for site in [loc(29, 5, 8), loc(29, 5, 9), loc(28, 7, 7), loc(30, 2, 6)] {
        let mut forged = intact.clone();
        append(&mut forged, site, "empty");
        assert!(load(forged).is_err(), "removed {site:?}");
    }
    for site in [loc(29, 5, 1), loc(30, 5, 1)] {
        let mut forged = intact.clone();
        forged["hero"] = json!(site);
        assert!(load(forged).is_err(), "unearned passage {site:?}");
    }
    open(&mut r);
    let mut forged = save(&r);
    drop_delta(&mut forged, loc(23, 1, 9));
    assert!(
        load(forged).is_err(),
        "thief left with an incomplete message"
    );
    r.follow("U5 L3 R5 L2");
    let five = save(&r);
    let mut forged = five.clone();
    append(&mut forged, loc(30, 5, 7), "empty");
    assert!(load(forged).is_err(), "early seal");
    let mut forged = five.clone();
    forged["hero"] = json!(loc(30, 5, 9));
    assert!(load(forged).is_err(), "hero behind seal");
    let mut forged = five.clone();
    append(&mut forged, loc(30, 8, 6), "empty");
    assert!(
        load(forged).is_err(),
        "six victories without opening the seal"
    );
    let mut forged = five;
    forged["cells"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|c| c["site"] == json!(loc(30, 2, 6)))
        .unwrap()["value"] = json!({"enemy":1});
    assert!(
        load(forged).is_err(),
        "restored a different species in a guard's place"
    );
    r.follow("R3");
    let mut forged = save(&r);
    drop_delta(&mut forged, loc(30, 4, 6));
    assert!(load(forged).is_err(), "open seal with a revived guard");
}

#[test]
fn mixed_roster_requires_each_exact_enemy_and_rejects_configuration_drift() {
    let mut r = Run::new();
    let base: Value =
        serde_json::from_str(include_str!("../../../../assets/data/guard_gates.json")).unwrap();
    for change in 0..3 {
        let mut bad = base.clone();
        let six = bad["slime_gate"]["guards"].as_array_mut().unwrap();
        match change {
            0 => {
                six.pop();
            }
            1 => six[0]["enemy_id"] = json!(1),
            _ => six[0] = six[1].clone(),
        }
        assert!(
            serde_json::from_value::<GuardGates>(bad)
                .unwrap()
                .validate(&r.tower.floors)
                .is_err()
        );
    }
    // Test credits directly, independently from the normal route above.
    let gate = &mut r.tower.guard_gates.slime_gate;
    let mut credit = |site, id| gate.record_victory(&mut r.tower.floors, site, id);
    for (site, id) in [(loc(30, 2, 6), 1), (loc(29, 2, 6), 9), (loc(30, 1, 6), 9)] {
        assert_eq!(credit(site, id), None);
    }
    for (x, id) in [(8, 9), (7, 2), (6, 1), (4, 1), (3, 2)] {
        assert_eq!(credit(loc(30, x, 6), id), None);
        assert_eq!(credit(loc(30, x, 6), id), None);
    }
    assert_eq!(credit(loc(30, 2, 6), 9), Some(loc(30, 5, 7)));
    assert_eq!(credit(loc(30, 2, 6), 9), None);
}

#[cfg(feature = "dev-tools")]
#[test]
fn phasing_cannot_access_either_sealed_room_and_a_failed_fight_does_not_credit_a_guard() {
    let dev = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let mut r = load(floor27_slot(true)).unwrap();
    approach(&mut r);
    r.follow("L");
    assert!(matches!(r.step_with(Down, dev), ActionResult::Moved { .. }));
    assert!(
        matches!(r.step_with(Down, dev), ActionResult::Bumped),
        "cannot phase into the passage from the north"
    );
    assert!(matches!(r.step_with(Right, dev), ActionResult::Bumped));
    assert_eq!(r.hero, loc(29, 4, 9));
    let mut from_wall = load(floor27_slot(true)).unwrap();
    from_wall.hero = loc(29, 5, 8);
    assert!(
        from_wall.confirm(GREETING).is_none(),
        "no triggering the passage from inside its solid wall"
    );
    r.follow("U R");
    open(&mut r);
    r.follow("U5");
    let stats = r.stats;
    assert!(matches!(
        r.step_with(Up, dev),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.step(Down);
    r.step(Right);
    r.stats.attack = 1;
    assert!(matches!(
        r.step_with(Up, dev),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            opened_gate: None,
            ..
        }
    ));
    assert_eq!(r.stats.gold, stats.gold);
    r.stats = stats;
    r.step(Right);
    r.step(Right);
    r.step(Right);
    assert!(matches!(r.step_with(Up, dev), ActionResult::Moved { .. }));
    assert!(
        matches!(r.step_with(Up, dev), ActionResult::Bumped),
        "no sideways bypass; the whole dividing wall remains solid"
    );
    assert_eq!(r.hero, loc(30, 9, 6));
    assert_eq!(
        r.tower.floor(30).get([5, 7].into()),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
}
