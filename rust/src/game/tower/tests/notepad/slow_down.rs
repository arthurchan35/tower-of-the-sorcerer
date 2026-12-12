//! F33's elder retires once, whether or not his original advice can be recorded.
use super::*;
use crate::game::knight_vault::ENTRY;
use serde_json::Value;

const ELDER: Elder = Elder::SlowDown;
const SITE: Location = ELDER.site();
const TALK: StoryBeat = StoryBeat::NotepadClue(ELDER);
const NOTE: &str = "f33_slow_down";

fn approach33() -> Run {
    let mut r = load(super::super::knight_vault::floor32()).unwrap();
    r.follow("R L5 D2");
    assert_eq!(r.hero, loc(33, 4, 8), "{:?}", r.stats);
    r
}

fn dismiss(r: &mut Run) -> Value {
    let before = save(r);
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable,
            no_clip,
        };
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, TALK, rules).is_none());
    }
    assert!(matches!(r.step(Left), ActionResult::Dialogue(TALK)));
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
    assert_eq!(save(r), expected);
    let mut cold = load(expected.clone()).unwrap();
    assert_eq!(save(&cold), expected);
    assert!(matches!(cold.step(Left), ActionResult::Moved { .. }));
    assert_eq!(cold.hero, SITE);
    assert!(cold.confirm(TALK).is_none());
    expected
}

#[test]
fn v18_keeps_an_unheard_elder_and_confirmation_changes_only_his_square_without_a_pad() {
    let r = approach33();
    assert!(!r.tower.has_notepad());
    let original = save(&r);
    let mut old = original.clone();
    old["content"] = json!("tower-f01-f50-v18");
    let mut migrated = load(old).unwrap();
    assert_eq!(save(&migrated), original);
    dismiss(&mut migrated);
}

#[test]
fn retirement_requires_the_lower_hall_not_its_own_square_or_the_claimed_floor() {
    let mut r = approach33();
    let original = save(&r);
    let gone = dismiss(&mut r);
    for tag in ["tower-f01-f50-v17", "tower-f01-f50-v18"] {
        for mut bad in [original.clone(), gone.clone()] {
            bad["content"] = json!(tag);
            bad["journal"] = json!([NOTE]);
            assert!(load(bad).is_err());
        }
        let mut bad = gone.clone();
        bad["content"] = json!(tag);
        assert!(load(bad).is_err());
    }
    // Reclosing a paid hall door + refunding its key preserves the key ledger.
    // The enemy is a separate obstruction. Neither may use the retired tile as a seed.
    for (obstruction, yellow) in [(loc(33, 6, 10), true), (loc(33, 5, 10), false)] {
        for pose in [ENTRY, SITE] {
            let mut bad = gone.clone();
            bad["hero"] = json!(pose);
            let cells = bad["cells"].as_array_mut().unwrap();
            let before = cells.len();
            cells.retain(|delta| delta["site"] != json!(obstruction));
            assert_eq!(cells.len() + 1, before);
            if yellow {
                bad["stats"]["yellow_keys"] =
                    json!(1 + bad["stats"]["yellow_keys"].as_u64().unwrap());
            }
            assert!(load(bad).is_err());
        }
    }
    // An earned Knight Sword proves the east vault route, not the elder’s north hall.
    let vault = load(super::super::knight_vault::sword_slot()).unwrap();
    assert!(vault.tower.ordinary_berths(SITE).next().is_none());
    let mut unauthored = save(&vault);
    append(&mut unauthored, SITE, "empty");
    assert!(load(unauthored).is_err());
    for (site, value) in [(SITE, "tunnel"), (loc(33, 3, 7), "empty")] {
        let mut bad = original.clone();
        append(&mut bad, site, value);
        assert!(load(bad).is_err());
    }
    let mut no_pad = gone;
    no_pad["journal"] = json!([NOTE]);
    assert!(load(no_pad).is_err());
    let mut unknown = original;
    unknown["f33_elder"] = json!(true);
    assert!(load(unknown).is_err());
}

/// Backtrack the earned F32 campaign: pick up the spare hall key, collect the
/// real F5 Notepad, then take the ordinary stair chain back to the same berth.
fn fetch_pad(r: &mut Run) {
    r.follow("R L");
    r.follow("U2 R6 L U L4 D10 L U9 D9 U9 L4 D L D9 R9 L8 U");
    r.follow("L U L D4 L10 U5 D4 U9 D9");
    r.follow("R D R4 U2 L U L8 U L U6 R U R4 L D6 R D3 U3 L U2 R U4 R U R2 D R2 D2 L2 D7 L3 U2 R3 D3 R2 L9");
    r.follow("R9 U L5 D2 L D L2 U3 L2 D3 R D R5 U7 L U3 L U L4 D4 R10 D5 U4 L10 U5");
    r.follow("D R3 D3 L2 D3 R2");
    assert_eq!(r.hero, ITEM);
    assert!(r.tower.has_notepad());
    r.follow("U L2 U3 R2 U2 L3 U2 D4 R5 D2 R5 D3 U4 L10 U5 R U R4 D3 R D6 L6 U2 R2 D3 R3 U R5 D2");
    r.follow("L9 R9 L2 U2 L3 D3 R D R2 U7 R2 U3 L5 D3 L D2 R D4 U R U2 L U7 R L U L4");
    r.follow("D6 R8 D R2 D2 L5 U9 D9 U4 D4 R5 U5 R5 U L");
    r.follow("U R9 L9 U9 R4 D R D9 U9 D9 U10 R5");
    r.follow("L4 D2 L");

    assert_eq!(r.hero, loc(33, 4, 8));
}

#[test]
fn an_ordinary_pad_pickup_after_dismissal_never_backfills_the_missed_advice() {
    for heard_first in [true, false] {
        let mut r = approach33();
        if heard_first {
            dismiss(&mut r);
        }
        fetch_pad(&mut r);
        assert_eq!(r.tower.notepad_entries().len(), 0);
        if heard_first {
            assert!(r.confirm(TALK).is_none());
            assert!(matches!(r.step(Left), ActionResult::Moved { .. }));
            assert_eq!(r.hero, SITE);
            assert_eq!(load(save(&r)).unwrap().tower.notepad_entries().len(), 0);
        } else {
            let live = save(&r);
            let gone = dismiss(&mut r);
            assert_eq!(gone["journal"], json!([NOTE]));
            assert_eq!(
                r.tower.notepad_entries().next(),
                Some("F33 ELDER\nDon't rush. Slow down.")
            );
            for (base, ids) in [
                (live, json!([NOTE])),
                (gone.clone(), json!([NOTE, NOTE])),
                (gone.clone(), json!(["f33_rush"])),
            ] {
                let mut bad = base;
                bad["journal"] = ids;
                assert!(load(bad).is_err());
            }
            let mut old = gone.clone();
            old["content"] = json!("tower-f01-f50-v19");
            assert_eq!(save(&load(old.clone()).unwrap()), gone);
            old["content"] = json!("tower-f01-f50-v18");
            assert!(load(old).is_err());
        }
    }
}
