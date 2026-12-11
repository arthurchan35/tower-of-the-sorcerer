use super::*;

const GUARD: StoryBeat = StoryBeat::NotepadClue(Elder::GuardDoors);
const GUARD_SITE: Location = Elder::GuardDoors.site();

// From (2,2) on F5, take the regular downstairs and clear the F4 guard room's
// yellow entrance and skeleton. The room has its own large potion and key.
pub(super) fn to_guard(r: &mut Run) {
    r.follow("L U4 R2 U4 R2 D10 L5 U4 R2 U R7 U3");
    assert_eq!(r.hero, loc(4, 9, 9), "guard approach: {:?}", r.stats);
    r.follow("R L L R");
}
fn from_guard(r: &mut Run) {
    r.follow("D3 L7 D L2 D5 R4 U10 L2 D4 L2 D4 R");
    assert_eq!(r.hero, loc(5, 2, 2));
}
pub(super) fn hear_guard(r: &mut Run) {
    let pre = save(r);
    let (hero, stats) = (r.hero, r.stats);
    assert!(matches!(r.step(Up), ActionResult::Dialogue(GUARD)));
    assert_eq!(save(r), pre, "bumping is not confirmation");
    assert!(r.confirm(MERCHANT).is_none());
    assert_eq!(r.confirm(GUARD), Some(vec![GUARD_SITE]));
    assert!(r.confirm(GUARD).is_none());
    assert_eq!((r.hero, r.stats), (hero, stats));
    assert!(matches!(r.step(Up), ActionResult::Moved { .. }));
    r.step(Down);
}
fn notes(r: &Run) -> Vec<&'static str> {
    r.tower.notepad_entries().collect()
}

#[test]
fn the_guard_elder_remembers_discovery_order_but_never_backfills() {
    let guard = Elder::GuardDoors.line();
    for (take_pad_first, f6_first) in [(true, false), (true, true), (false, false)] {
        let mut r = if f6_first {
            // The two rooms cost more health in this order. Return with the earned
            // Iron Shield and keys from the original F7 market instead of minting stats.
            let mut r = super::early_yellow_merchant::at_counter(true);
            r.confirm(StoryBeat::EarlyYellowKeyOffer).unwrap();
            r.follow("L D4 R6 D5 U2 L5 U2 L5 U5 D R3 D2 L3 D R D3 L R2");
            assert_eq!(r.hero, loc(5, 2, 2), "shielded approach: {:?}", r.stats);
            r
        } else {
            approach()
        };
        if take_pad_first {
            collect(&mut r);
            r.step(Left);
        }
        if f6_first {
            elder(&mut r);
            hear(&mut r);
            r.follow("L3 D2 R5 U5 L5 U5 D R3 D2 L3 D R D3 L R2");
        }
        to_guard(&mut r);
        hear_guard(&mut r);
        restore(&mut r);
        let expected = match (take_pad_first, f6_first) {
            (false, _) => vec![],
            (_, true) => vec![CLUE, guard],
            _ => vec![guard],
        };
        assert_eq!(notes(&r), expected);
        if !f6_first {
            from_guard(&mut r);
            if !take_pad_first {
                collect(&mut r);
                r.step(Left);
                assert!(notes(&r).is_empty(), "no retroactive entry");
            }
            elder(&mut r);
            hear(&mut r);
            restore(&mut r);
            assert_eq!(
                notes(&r),
                if take_pad_first {
                    vec![guard, CLUE]
                } else {
                    vec![CLUE]
                }
            );
        }
    }
}

#[test]
fn checkpoint_requires_the_f4_approach_and_both_notes_actual_receipts() {
    let mut r = approach();
    collect(&mut r);
    r.step(Left);
    to_guard(&mut r);
    let plain = save(&r);
    let mut legacy = plain.clone();
    legacy["content"] = json!("tower-f01-f50-v11");
    let migrated = load(legacy.clone()).unwrap();
    assert_eq!(save(&migrated), plain);
    assert_eq!(
        migrated.tower.floor(4).get(GUARD_SITE.at),
        Some(&Elder::GuardDoors.tile())
    );
    for position in ["first", "after_f6", "another clue"] {
        let mut bad = legacy.clone();
        bad["content"] = json!("tower-f01-f50-v12");
        bad["f4_guard_note"] = json!(position);
        assert!(load(bad).is_err(), "note without departure");
    }
    append(&mut legacy, GUARD_SITE, "empty");
    assert!(load(legacy).is_err(), "v11 cannot retire the F4 elder");
    hear_guard(&mut r);
    let recorded = save(&r);
    assert_eq!(recorded["journal"], json!(["f4_guard_doors"]));
    let mut late = recorded.clone();
    late["content"] = json!("tower-f01-f50-v12");
    late.as_object_mut().unwrap().remove("journal");
    late["f4_guard_note"] = json!("after_f6");
    assert!(
        load(late).is_err(),
        "an unrecorded F6 note cannot precede F4"
    );
    for site in [GUARD_SITE, ITEM, loc(4, 9, 8), loc(4, 10, 3), loc(2, 2, 4)] {
        let mut bad = recorded.clone();
        let cells = bad["cells"].as_array_mut().unwrap();
        let count = cells.len();
        cells.retain(|d| d["site"] != json!(site));
        assert_eq!(count, cells.len() + 1, "test scar {site:?}");
        assert!(load(bad).is_err(), "forged without {site:?}");
    }
    let mut bad = recorded.clone();
    bad["journal"] = json!(["f4_guard_doors", "f4_guard_doors"]);
    assert!(load(bad).is_err(), "duplicate journal field content");
    let mut bad = plain;
    append(&mut bad, GUARD_SITE, "tunnel");
    assert!(load(bad).is_err());
    assert_eq!(save(&r), recorded);
}

#[test]
fn assisting_or_bypassing_the_f4_room_cannot_dismiss_its_elder() {
    let mut r = approach();
    to_guard(&mut r);
    let before = save(&r);
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable,
            no_clip,
        };
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, GUARD, rules).is_none());
    }
    assert_eq!(save(&r), before);
    // The reachable western F5 return stair cannot vouch for the sealed eastern F3 approach.
    r.tower.set(loc(4, 10, 3), Tile::Door(DoorColor::Yellow));
    assert!(matches!(r.step(Up), ActionResult::Bumped));
    assert!(r.confirm(GUARD).is_none());
    assert_eq!(
        r.tower.floor(4).get(GUARD_SITE.at),
        Some(&Elder::GuardDoors.tile())
    );
}
