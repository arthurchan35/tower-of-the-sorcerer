//! F45's advice is not a shop transaction, a Flyer, or a new way into F44.
use super::*;
use crate::game::{flyer, story::HEALING_MERCHANT};
use serde_json::Value;

const ELDER: Elder = Elder::HiddenFloor;
const SITE: Location = ELDER.site();
const TALK: StoryBeat = StoryBeat::NotepadClue(ELDER);
const NOTE: &str = "f45_hidden_floor";

fn ground() -> Run {
    let mut r = super::super::healing_merchant::approach();
    assert!(r.tower.ordinary_berths(SITE).next().is_none());
    r.follow("D2 R D2 L2 R D2 R3");
    assert_eq!(r.hero, loc(45, 8, 4));
    assert_eq!(r.tower.ordinary_berths(SITE).collect::<Vec<_>>(), [r.hero]);
    r
}

fn dismiss(r: &mut Run) -> Value {
    let before = save(r);
    assert!(matches!(r.step(Up), ActionResult::Dialogue(TALK)));
    assert_eq!(save(r), before);
    assert_eq!(r.confirm(TALK), Some(vec![SITE]));
    assert!(r.confirm(TALK).is_none());
    let mut expected = before;
    append(&mut expected, SITE, "empty");
    if r.tower.has_notepad() {
        expected
            .as_object_mut()
            .unwrap()
            .entry("journal")
            .or_insert(json!([]))
            .as_array_mut()
            .unwrap()
            .push(json!(NOTE));
    }
    assert_eq!(
        save(r),
        expected,
        "no stats, trade, shield, Flyer or F44 change"
    );
    assert_eq!(save(&load(expected.clone()).unwrap()), expected);
    expected
}

#[test]
fn only_the_physical_f43_stair_and_cleared_center_certify_the_one_real_berth() {
    let mut r = ground();
    assert_eq!(
        r.tower.floor(48).get([2, 9].into()),
        Some(&Tile::Blocker(Blocker::OldMan))
    );
    assert_eq!(
        r.tower.floor(45).get(HEALING_MERCHANT.at),
        Some(&Tile::Story(StoryBeat::HealingOffer))
    );
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable,
            no_clip,
        };
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, TALK, rules).is_none());
    }
    for pose in [
        SITE,
        loc(45, 8, 6),
        loc(45, 7, 5),
        loc(45, 9, 5),
        HEALING_MERCHANT,
        flyer::ENTRY,
    ] {
        assert!(!notepad::can_touch(
            &r.tower,
            pose,
            SITE,
            TurnRules::STANDARD
        ));
    }
    assert!(!notepad::can_touch(
        &Run::new().tower,
        r.hero,
        SITE,
        TurnRules::STANDARD
    ));
    let original = save(&r);
    for tag in [
        "tower-f01-f50-v17",
        "tower-f01-f50-v18",
        "tower-f01-f50-v19",
    ] {
        let mut old = original.clone();
        old["content"] = json!(tag);
        assert_eq!(save(&load(old).unwrap()), original);
    }
    let gone = dismiss(&mut r);
    assert!(r.tower.early_landing(44, 45).is_some());
    assert!(r.tower.early_landing(46, 45).is_some());
    assert_eq!(r.tower.links.remove(&loc(43, 0, 0)), Some(loc(45, 1, 10)));
    assert!(r.tower.ordinary_berths(SITE).next().is_none());
    // Neither a balanced refund nor standing in the alcove proves the paid hall.
    for pose in [SITE, loc(45, 8, 4), loc(45, 9, 10)] {
        let mut bad = gone.clone();
        bad["hero"] = json!(pose);
        let gate = loc(45, 5, 5);
        let cells = bad["cells"].as_array_mut().unwrap();
        let n = cells.len();
        cells.retain(|c| c["site"] != json!(gate));
        assert_eq!(cells.len() + 1, n);
        bad["stats"]["yellow_keys"] = json!(r.stats.yellow_keys + 1);
        assert!(load(bad).is_err());
    }
    for tag in [
        "tower-f01-f50-v17",
        "tower-f01-f50-v18",
        "tower-f01-f50-v19",
    ] {
        let mut bad = gone.clone();
        bad["content"] = json!(tag);
        assert!(load(bad).is_err());
    }
    for (site, value) in [
        (SITE, "healing_tip"),
        (loc(45, 7, 5), "empty"),
        (loc(48, 2, 9), "empty"),
    ] {
        let mut bad = original.clone();
        append(&mut bad, site, value);
        assert!(load(bad).is_err());
    }
    let mut no_pad = gone;
    no_pad["journal"] = json!([NOTE]);
    assert!(load(no_pad).is_err());
}

#[test]
fn the_vacated_dead_end_reserves_the_same_two_wards_on_arrival_and_on_restore() {
    let mut r = ground();
    let gone = dismiss(&mut r);
    // Isolate the two adjacent integer boundaries on the earned cleared board.
    let original = r.stats;
    r.stats.health = 100;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(
        (r.hero, r.stats),
        (
            loc(45, 8, 4),
            PlayerStats {
                health: 100,
                ..original
            }
        )
    );
    r.stats = original;
    assert_eq!(save(&r), gone);
    r.stats.health = 101;
    assert!(matches!(r.step(Up), ActionResult::Moved { .. }));
    let stable = save(&r);
    assert_eq!(r.hero, SITE);
    let mut bad = stable.clone();
    bad["stats"]["health"] = json!(100);
    assert!(load(bad).is_err());
    let mut cold = load(stable).unwrap();
    cold.follow("D L3 U6");
    assert_eq!(
        (cold.hero, cold.stats),
        (
            loc(45, 5, 10),
            PlayerStats {
                health: 1,
                ..original
            }
        )
    );
}

pub(super) fn from_f45_to_pad_and_back(r: &mut Run) {
    r.follow("L U9 R2 D3 R3 D6 U9 D9 R5 U4 R U2 L U4 R"); // 45 to 38
    r.follow("L9 D L D9 R10 U9 L3 D L6 D9 R2 U2 R3 D2 L3 U L U8 L R9"); // 38 to 32
    r.follow("L U L4 D10 L U9 D9 U9 L4 D L D9 R9 L8 U"); // 32 to 26
    r.follow("L U L D4 L10 U5 D4 U9"); // 26 to 20
    r.follow("D9 U2 L4 U L U6 R U R4 L D6 R D3 U9 D9"); // 20 to 14
    r.follow("U2 R3 D3 R2 L9 R9 U L5 D2 L D L2 U3 L2 D3 R D R5 U7 L U3"); // 14 to 8
    r.follow("L U L4 D4 R10 D5 U4 L10 U5 D R3 D2 L D L D3 R2"); // 8 to 5
    assert_eq!(r.hero, ITEM);
    assert!(r.tower.has_notepad());
    r.follow("U L2 U3 R2 U2 L3 U2 D4 R5 D2 R5 D3 U4 L10 U5 R U R4 D3 R D6 L6 U2 R2 D3 R3"); // 5 to 11
    r.follow("U R5 D2 L9 R9 L2 U2 L3 D3 U9 D9"); // 11 to 17
    r.follow("U R U2 L U7 R L U L4 D6 R5 D3 U9 D9 U4"); // 17 to 23
    r.follow("D4 R5 U5 R5 U L U R9 L9"); // 23 to 29
    r.follow("U9 R4 D R D9 U9 D9 U10 R5 L9 D8 R D R2 D R"); // 29 to 35
    r.follow("U L3 D2 L2 U9 R4 U R6 D9 L D L8 U L U9 R9 D L D2 R D2 L D4 R L3 U2 L U8"); // 35 to 41
    r.follow("D9 U R U5 L3 U4 L2 D9 R4 D6 R3"); // 41 to 45
    assert_eq!(r.hero, loc(45, 8, 4));
}

#[test]
fn pad_timing_and_v20_receipts_agree_after_a_real_lower_tower_round_trip() {
    let mut start = super::super::sacred_shield::berth();
    start.step(Down);
    assert_eq!(start.hero, loc(45, 1, 10));
    let origin = save(&start);
    for early in [true, false] {
        let mut r = load(origin.clone()).unwrap();
        if early {
            r.follow("R4 D6 R3");
            dismiss(&mut r);
            r.follow("L3 U6 L4");
            assert_eq!(r.hero, loc(45, 1, 10));
        }
        from_f45_to_pad_and_back(&mut r);
        assert_eq!(r.tower.notepad_entries().len(), 0);
        if early {
            assert!(matches!(r.step(Up), ActionResult::Moved { .. }));
            assert!(r.confirm(TALK).is_none());
            assert_eq!(load(save(&r)).unwrap().tower.notepad_entries().len(), 0);
            continue;
        }
        let live = save(&r);
        let gone = dismiss(&mut r);
        assert_eq!(gone["journal"], json!([NOTE]));
        assert_eq!(r.tower.notepad_entries().next(), Some(ELDER.line()));
        for (mut bad, notes) in [
            (live.clone(), json!([NOTE])),
            (gone.clone(), json!([NOTE, NOTE])),
            (gone.clone(), json!(["f45_flyer"])),
        ] {
            bad["journal"] = notes;
            assert!(load(bad).is_err());
        }
        for mut bad in [live, gone] {
            bad["journal"] = json!([NOTE]);
            bad["content"] = json!("tower-f01-f50-v19");
            assert!(load(bad).is_err());
        }
    }
}
