//! Both ordinary approaches originate at the F15 stair. The hidden keys are a rumor, not a reward.
use super::*;
use crate::game::{CombatOutcome, DoorColor, jar};
use serde_json::Value;
use std::sync::OnceLock;

const WEST: Elder = Elder::HiddenRedKeys;
const SITE: Location = WEST.site();
const TALK: StoryBeat = StoryBeat::NotepadClue(WEST);

fn main_path() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::super::silver_sword::after_silver_sword();
            r.follow("D9 R4");
            assert_eq!(r.hero, loc(16, 5, 1));
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}

fn hear_once(r: &mut Run, toward: Direction) {
    let before = save(r);
    // Even standing on a real berth cannot make assisted input a valid receipt.
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let mode = TurnRules {
            invulnerable,
            no_clip,
        };
        assert!(matches!(r.step_with(toward, mode), ActionResult::Bumped));
        assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, TALK, mode).is_none());
    }
    assert!(matches!(r.step(toward), ActionResult::Dialogue(TALK)));
    assert_eq!(save(r), before);
    assert_eq!(r.confirm(TALK), Some(vec![SITE]));
    assert!(r.confirm(TALK).is_none());
    let mut expected = before;
    append(&mut expected, SITE, "empty");
    if r.tower.has_notepad() {
        let notes = expected
            .as_object_mut()
            .unwrap()
            .entry("journal")
            .or_insert(json!([]));
        notes
            .as_array_mut()
            .unwrap()
            .push(json!("f16_hidden_red_keys"));
    }
    assert_eq!(save(r), expected);
    assert_eq!(save(&load(expected.clone()).unwrap()), expected);
}

#[test]
fn paid_yellow_approach_retires_only_the_west_elder_and_is_new_to_v15() {
    let mut r = main_path();
    r.step(Left);
    let keys = r.stats.yellow_keys;
    assert!(matches!(
        r.step(Left),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!(r.stats.yellow_keys, keys - 1);
    r.follow("L3");
    assert_eq!(r.hero, loc(16, 0, 1));
    let before = save(&r);
    let mut old = before.clone();
    old["content"] = json!("tower-f01-f50-v14");
    let mut migrated = load(old.clone()).unwrap();
    assert_eq!(save(&migrated), before);
    hear_once(&mut migrated, Down);
    append(&mut old, SITE, "empty");
    assert!(load(old).is_err());
    let after = save(&migrated);
    for (base, ids) in [
        (before, json!(["f16_hidden_red_keys"])),
        (after.clone(), json!(["f16_hidden_red_keys"])),
        (
            after.clone(),
            json!(["f16_hidden_red_keys", "f16_hidden_red_keys"]),
        ),
        (after, json!(["f16_hidden_keys"])),
    ] {
        let mut bad = base;
        bad["journal"] = ids;
        assert!(load(bad).is_err());
    }
}

#[test]
fn real_western_loose_wall_and_great_slime_allow_the_other_berth_without_the_southern_yellow() {
    let mut r = main_path();
    // One original paid Fire Jar attack outcome to defeat the western Stone Man.
    r.follow("U3 L U2 R U4 R U R4 D3 L2 D7 L2 U L D U2 R3 D2 R2 D L9 R4 U");
    assert_eq!(r.hero, loc(12, 5, 1));
    assert!(matches!(
        r.step(Up),
        ActionResult::Dialogue(StoryBeat::FireJarOffer)
    ));
    jar::replay_fire(&mut r.stats, 31, 16);
    // Hear an earlier clue with the actual Pad before recording the western rumor.
    r.follow("D R5 U L5 D2 L D L2 U3 L2 D3 R D R5 U7 L U3 L U L4 D4 R10 D5 U4 L10 U5 D R3 D2 L D L D3 R2");
    assert_eq!(r.hero, ITEM);
    assert!(r.tower.has_notepad());
    r.follow("L2 U3");
    assert!(matches!(
        r.step(Left),
        ActionResult::PickedUp {
            item: ItemKind::YellowKey,
            ..
        }
    ));
    r.follow("R D3 R2");
    r.follow("U L2 U3 R2 U2 L3 U2 D4 R5 D5 L5 U2 R3");
    assert_eq!(r.hero, loc(6, 3, 2));
    hear(&mut r);
    r.follow("L3 D2 R5 U5 D2 R5 D3");
    assert_eq!(r.hero, loc(7, 10, 1));
    r.follow(
        "U4 L10 U5 R U R4 D3 R D6 L6 U2 R2 D3 R3 U R5 D2 L9 R9 L2 U2 L3 D3 R D R2 U7 R2 U3 L5",
    );
    assert_eq!(r.hero, loc(16, 5, 9));
    r.follow("D3 L D L3 D");
    assert_eq!(r.hero, loc(16, 1, 4));
    assert!(matches!(r.step(Down), ActionResult::RevealedPassage { .. }));
    r.step(Down);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { .. },
            ..
        }
    ));
    r.follow("D2");
    assert_eq!(r.hero, loc(16, 1, 0));
    assert_eq!(
        r.tower.floor(16).get([3, 1].into()),
        Some(&Tile::Door(DoorColor::Yellow))
    );
    let had_pad = save(&r);
    assert_eq!(had_pad["journal"], json!(["f6_elder_trading"]));
    hear_once(&mut r, Left);
    assert_eq!(
        save(&r)["journal"],
        json!(["f6_elder_trading", "f16_hidden_red_keys"])
    );
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f50-v15");
    assert_eq!(save(&load(old).unwrap()), save(&r));
    let mut orphan = had_pad;
    orphan["journal"] = save(&r)["journal"].clone();
    assert!(load(orphan).is_err());
    // Neither the hero's position nor the departed actor's own square proves the approach.
    for closed in [loc(16, 1, 2), loc(16, 1, 3)] {
        let mut bad = save(&r);
        bad["hero"] = json!(loc(16, 5, 9));
        let cells = bad["cells"].as_array_mut().unwrap();
        let n = cells.len();
        cells.retain(|c| c["site"] != json!(closed));
        assert_eq!(cells.len() + 1, n);
        assert!(load(bad).is_err());
    }
}
