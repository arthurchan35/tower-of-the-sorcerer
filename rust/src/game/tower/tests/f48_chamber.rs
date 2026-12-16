//! Live actions start from an ordinary, earned F48 arrival. Mutated slots in
//! the refusal tests below are deliberately negative, never gameplay evidence.
use super::checkpoints::restore;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome, NotepadElder, Shield, pickaxe_cache,
    stats::MAX_SAVED_STAT,
    story::StoryBeat,
    tower::f48_chamber::{DOOR, ELDER, HIGH, MOUTH, POTION},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

const CLUE: StoryBeat = StoryBeat::NotepadClue(NotepadElder::DiceSeal);

// Preserve the canonical wire order so an invalid placement is actually
// tested against the encounter owner, not rejected by the generic decoder.
fn put_high(slot: &mut Value, at: Location) {
    let cells = slot["cells"].as_array_mut().unwrap();
    cells.retain(|d| d["site"] != json!(at));
    cells.push(json!({"site":at, "value":{"enemy":27}}));
    cells.sort_by_key(|d| serde_json::from_value::<Location>(d["site"].clone()).unwrap());
}

fn mouth() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = super::jade_sword::landing();
            assert!(pickaxe_cache::use_pickaxe(&mut r.tower, &mut r.stats, r.hero).is_some());
            r.follow("L3 R3 U9 L4 R4 D3 L4 D U L2 D L3");
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.defense,
                    r.stats.gold,
                    r.stats.yellow_keys,
                    r.stats.blue_keys
                ),
                (MOUTH, 1057, 242, 251, 527, 2, 1)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}
fn pay(r: &mut Run) {
    let st = r.stats;
    assert!(
        matches!(r.step(Up), ActionResult::OpenedDoor {color: DoorColor::Blue, at} if at==DOOR.at)
    );
    assert_eq!(r.hero, MOUTH);
    assert_eq!(
        r.stats,
        PlayerStats {
            blue_keys: st.blue_keys - 1,
            ..st
        }
    );
}
fn at_elder(r: &mut Run) {
    pay(r);
    restore(r);
    assert!(
        matches!(r.step(Up), ActionResult::WizardRetreated {hp_lost:200,changes} if changes == [HIGH,loc(48,1,9)])
    );
    assert_eq!((r.hero, r.stats.health), (DOOR, 857));
    restore(r);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardPulse { hp_lost: 200 }
    ));
    assert_eq!((r.hero, r.stats.health), (HIGH, 657));
    r.step(Right);
    assert_eq!(r.hero, loc(48, 2, 8));
}
#[test]
fn normal_paid_mobile_high_speaker_potion_and_real_lower_stairs() {
    let mut r = mouth();
    at_elder(&mut r);
    let before = save(&r);
    assert!(matches!(r.step(Up), ActionResult::Dialogue(CLUE)));
    assert_eq!(save(&r), before);
    assert_eq!(r.confirm(CLUE), Some(vec![ELDER]));
    assert!(r.confirm(CLUE).is_none());
    assert_eq!(r.tower.notepad_entries().count(), 0);
    restore(&mut r);
    assert!(
        matches!(r.step(Up),ActionResult::WizardRetreated {hp_lost:200,changes} if changes==[loc(48,1,9),loc(48,0,9)])
    );
    assert_eq!((r.hero, r.stats.health), (ELDER, 457));
    restore(&mut r);
    r.step(Up);
    assert!(
        matches!(r.step(Left),ActionResult::PickedUp{at,item:ItemKind::LARGE_POTION} if at==POTION.at)
    );
    assert_eq!((r.stats.health, r.stats.gold), (957, 527));
    restore(&mut r);
    r.follow("R D2 L D2");
    assert_eq!(r.hero, MOUTH);
    r.follow("R3 U R6 D7");
    assert_eq!((r.hero, r.stats.health), (loc(47, 0, 9), 857));
    r.follow("R U R6 D5 R3 D2 L3 D3 R3 U9");
    assert_eq!((r.hero, r.stats.health), (loc(45, 9, 10), 557));
    restore(&mut r);
}
#[test]
fn doors_use_real_blue_first_and_each_later_spell_prices_the_actual_return() {
    let mut r = super::jade_sword::landing();
    r.follow("U6 L6 D L3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack, r.stats.gold),
        (MOUTH, 897, 192, 427)
    );
    pay(&mut r);
    let before = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 105 }
    ));
    assert_eq!(save(&r), before);
    restore(&mut r);
    r.follow("R3 U R6 D7");
    assert_eq!(r.hero, loc(47, 0, 9));

    let mut r = mouth();
    r.stats.health = 400;
    r.stats.blue_keys = 0;
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    r.stats.blue_keys = 1;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats.blue_keys), (MOUTH, 1));
    r.stats.health = 401;
    pay(&mut r);
    r.stats.health = 600;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!((r.hero, r.stats.health), (MOUTH, 600));
    r.stats.health = 601;
    assert!(matches!(
        r.step(Up),
        ActionResult::WizardRetreated { hp_lost: 200, .. }
    ));
    assert_eq!((r.hero, r.stats.health), (DOOR, 401));
    restore(&mut r);
}
#[test]
fn shield_suppresses_both_effects_and_only_an_ordinary_win_pays_gold() {
    for (shield, has_coin, multiplier) in [
        (None, false, 1),
        (Some(Shield::SacredShield), false, 1),
        (Some(Shield::SacredShield), true, 2),
    ] {
        let mut r = mouth();
        // Engine boundary tests on earned ground; these variants do not
        // purport to be original saves that earned this equipment or coin.
        r.stats.shield = shield.or(r.stats.shield);
        r.stats.has_lucky_coin = has_coin;
        pay(&mut r);
        r.step(Up);
        if shield.is_none() {
            r.step(Up);
        } else {
            assert_eq!((r.hero, r.stats.health), (DOOR, 1057));
        }
        let st = r.stats;
        r.stats.gold = MAX_SAVED_STAT - 90 * multiplier + 1;
        assert!(matches!(r.step(Up), ActionResult::CombatRewardLimit));
        assert_eq!(r.stats.health, st.health);
        r.stats = st;
        assert!(
            matches!(r.step(Up),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{hp_lost:129,gold_gained},..} if gold_gained==90*multiplier)
        );
        assert_eq!(
            (r.stats.health, r.stats.gold),
            (st.health - 129, st.gold + 90 * multiplier)
        );
        assert!(
            !r.tower
                .floor(48)
                .iter()
                .any(
                    |(at, t)| crate::game::tower::f48_chamber::inside(Location { at, floor: 48 })
                        && matches!(t,Tile::Enemy(e) if e.id==27)
                )
        );
        if shield.is_none() {
            restore(&mut r);
        }
    }
}
#[test]
fn new_sparse_claims_need_their_epoch_single_caster_and_earned_entry() {
    let mut r = mouth();
    let unopened = save(&r);
    for tag in [
        "tower-f01-f50-v43",
        "tower-f01-f50-v44",
        "tower-f01-f50-v45",
    ] {
        let mut historical = unopened.clone();
        historical["content"] = json!(tag);
        assert_eq!(save(&load(historical.clone()).unwrap()), unopened);
        historical["hero"] = json!(DOOR);
        assert!(load(historical).is_err());
    }
    at_elder(&mut r);
    let real = save(&r);
    let reject = |v: Value| assert!(load(v).is_err(), "accepted malformed pocket");
    for s in [
        DOOR,
        HIGH,
        crate::game::wizard::NW_BLUE,
        crate::game::wizard::high::GATE,
    ] {
        let mut v = real.clone();
        v["cells"]
            .as_array_mut()
            .unwrap()
            .retain(|d| d["site"] != json!(s));
        reject(v);
    }
    for tag in [
        "tower-f01-f50-v43",
        "tower-f01-f50-v44",
        "tower-f01-f50-v45",
    ] {
        let mut v = real.clone();
        v["content"] = json!(tag);
        reject(v);
    }
    let mut v = real.clone();
    v["stats"]["blue_keys"] = json!(1);
    reject(v);
    let mut v = real.clone();
    v["journal"] = json!(["f48_dice_seal"]);
    reject(v);
    let mut v = real.clone();
    v["hero"] = json!(loc(48, 1, 9));
    reject(v);
    let mut v = unopened.clone();
    append(&mut v, POTION, "empty");
    reject(v);
    for s in [loc(48, 0, 8), DOOR, MOUTH, loc(48, 3, 10), ELDER] {
        let mut v = real.clone();
        put_high(&mut v, s);
        let error = load(v).err().expect("forbidden F48 High placement");
        assert!(!error.to_string().contains("duplicate or unsorted cell"));
        if s == loc(48, 0, 8) {
            assert!(
                error.to_string().contains("F48 High duplication"),
                "{error}"
            );
        }
    }
    let mut v = unopened;
    put_high(&mut v, loc(48, 0, 10));
    reject(v);
}
#[test]
fn dev_powers_cannot_establish_payment_spell_speech_or_rewards() {
    let mut r = mouth();
    for powers in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable: powers.0,
            no_clip: powers.1,
        };
        let before = save(&r);
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert_eq!(before, save(&r));
    }
    at_elder(&mut r);
    for powers in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable: powers.0,
            no_clip: powers.1,
        };
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert!(
            crate::game::story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, CLUE, rules)
                .is_none()
        );
    }
}

#[test]
fn potion_does_not_fund_its_own_spell_or_a_move_that_traps_the_high_in_the_neck() {
    let mut r = mouth();
    // Focus two HP thresholds on the same earned layout. The unboosted
    // 1,057-HP route above instead needs the eastern elder approach.
    r.stats.health = 2000;
    pay(&mut r);
    r.follow("U2 L U2");
    assert_eq!((r.hero, r.stats.health), (loc(48, 0, 10), 1400));
    r.stats.health = 1000;
    let before = save(&r);
    restore(&mut r);
    // The +500 cannot fund the 200 incoming spell, 400 local escape and
    // 401 lower journey. No clear, shift, healing or damage on refusal.
    assert!(matches!(
        r.step(Right),
        ActionResult::WizardRefused { hp_needed: 1 }
    ));
    assert_eq!(save(&r), before);
    r.stats.health = 1001;
    assert!(
        matches!(r.step(Right),ActionResult::WardedPickup{item:ItemKind::LARGE_POTION,hp_lost:200,shift:Some(changes),..} if changes==[loc(48,1,9),HIGH])
    );
    assert_eq!((r.hero, r.stats.health), (POTION, 1301));
    restore(&mut r);
    let held = save(&r);
    // The original away-step would send the High onto the one-cell exit.
    // Even unlimited HP cannot make that a no-future-fight journey home.
    assert!(matches!(r.step(Down), ActionResult::Bumped));
    assert_eq!(save(&r), held);
    // No global cap change: only this optional room's own capped reward.
    let mut r = load(before).unwrap();
    r.stats.health = MAX_SAVED_STAT - 299; // +500, minus the 200 spell
    assert!(matches!(r.step(Right), ActionResult::SacredRoomLimit));
    assert_eq!(r.hero, loc(48, 0, 10));
    assert_eq!(r.stats.health, MAX_SAVED_STAT - 299);
}

#[test]
fn loose_top_row_supplies_are_not_an_open_route_around_the_central_pair() {
    let mut r = super::jade_sword::landing();
    r.follow("U6 L6 D L3");
    let quote =
        |r: &Run| crate::game::tower::f48_chamber::admit(&r.tower, MOUTH, &r.stats, 0, None, false);
    r.stats.health = 401;
    assert!(matches!(
        quote(&r),
        Err(ActionResult::WizardRefused { hp_needed: 401 })
    ));
    // Exercise independent cost branches without inventing a funded save.
    // Neither paying both Blues nor removing some of the potions opens it.
    for s in [
        loc(48, 4, 9),
        loc(48, 10, 9),
        loc(48, 6, 10),
        loc(48, 7, 10),
    ] {
        r.tower.clear(s);
        assert!(matches!(
            quote(&r),
            Err(ActionResult::WizardRefused { hp_needed: 401 })
        ));
    }
    r.tower.clear(loc(48, 8, 10));
    assert!(matches!(quote(&r), Ok(0)));
    r.stats.health = 400;
    assert!(matches!(
        quote(&r),
        Err(ActionResult::WizardRefused { hp_needed: 1 })
    ));
}
#[test]
fn an_unobstructed_caster_sprite_is_not_itself_a_displacement_history() {
    let mut r = mouth();
    pay(&mut r);
    let real = save(&r);
    for dest in [
        loc(48, 0, 8),
        loc(48, 0, 9),
        loc(48, 0, 10),
        loc(48, 2, 8),
        loc(48, 2, 10),
    ] {
        let mut bad = real.clone();
        append(&mut bad, HIGH, "empty");
        put_high(&mut bad, dest);
        let error = load(bad).err().expect("impossible sole High");
        assert!(
            error.to_string().contains("impossible F48 chamber history"),
            "canonical displacement at {dest:?} failed for the wrong reason: {error}"
        );
    }
    // The same canonical representation is accepted for a genuine move.
    r.follow("U D");
    let actual = save(&r);
    let mut same = actual.clone();
    put_high(&mut same, loc(48, 1, 9));
    assert_eq!(same, actual);
    assert_eq!(save(&load(same).unwrap()), actual);
}
#[test]
fn actual_pickup_and_dismissal_record_only_a_held_pad_and_validate_the_speaker_receipt() {
    // Isolate journal timing on the earned full tower. Reposition only the
    // test hero to the already-open lower berth, not a forged Pad or note.
    // Native keyboard play separately covers the actual inter-floor journey.
    let collect = |r: &mut Run| {
        let home = r.hero;
        r.hero = loc(5, 2, 2);
        assert!(matches!(
            r.step(Right),
            ActionResult::PickedUp {
                item: ItemKind::Notepad,
                ..
            }
        ));
        r.hero = home;
    };
    for early in [false, true] {
        let mut r = mouth();
        if early {
            collect(&mut r);
        }
        at_elder(&mut r);
        let alive = save(&r);
        assert!(matches!(r.step(Up), ActionResult::Dialogue(CLUE)));
        assert_eq!(r.confirm(CLUE), Some(vec![ELDER]));
        if !early {
            collect(&mut r);
        }
        let done = save(&r);
        if early {
            assert_eq!(done["journal"], json!(["f48_dice_seal"]));
            assert_eq!(
                r.tower.notepad_entries().next(),
                Some(NotepadElder::DiceSeal.line())
            );
        } else {
            assert!(done.get("journal").is_none());
        }
        restore(&mut r);
        assert!(r.confirm(CLUE).is_none());
        assert_eq!(save(&r), done);
        for (source, entries) in [
            (&alive, json!(["f48_dice_seal"])),
            (&done, json!(["f48_dice_seal", "f48_dice_seal"])),
            (&done, json!(["f48_wrong_guide"])),
        ] {
            let mut bad = source.clone();
            bad["journal"] = entries;
            assert!(load(bad).is_err());
        }
        let mut old = done;
        old["content"] = json!("tower-f01-f50-v45");
        assert!(load(old).is_err());
    }
}
