//! Real normal prison release from a campaign which has never visited F35.
//! Corrupt-save, cap, and developer scenarios are isolated negative fixtures.
use super::{
    guard_cache::floor34_slot,
    lower_magic_door::drop_delta,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    captives::{BOON, GOLD},
    late_thief::{BLUE, DOORS, GUARDS},
    stats::MAX_SAVED_STAT,
    story::StoryBeat::{CaptiveBoon, CaptiveGold},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn freed() -> Run {
    static CELL: OnceLock<Value> = OnceLock::new();
    load(
        CELL.get_or_init(|| {
            let mut r = load(floor34_slot()).unwrap();
            super::late_rescue::go_down(&mut r);
            super::late_rescue::guards(&mut r);
            r.follow("L D6 R4");
            assert_eq!(r.hero, loc(2, 10, 3));
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}
fn gold(r: &mut Run) {
    r.follow("L3 U3 R3");
    assert_eq!(r.hero, loc(2, 10, 6));
    assert!(matches!(r.step(Up), ActionResult::Dialogue(CaptiveGold)));
    assert_eq!(r.confirm(CaptiveGold), Some(vec![GOLD]));
    assert_eq!(r.confirm(CaptiveGold), None);
}
fn boon(r: &mut Run) {
    assert_eq!(r.hero, loc(2, 10, 3));
    assert!(matches!(r.step(Up), ActionResult::Dialogue(CaptiveBoon)));
    assert_eq!(r.confirm(CaptiveBoon), Some(vec![BOON]));
    assert_eq!(r.confirm(CaptiveBoon), None);
}

#[test]
fn both_rewards_are_independent_before_f35_and_never_repeat_on_restore() {
    for gold_first in [true, false] {
        let mut r = freed();
        let old = save(&r);
        let mut v15 = old.clone();
        v15["content"] = json!("tower-f01-f49-v15");
        assert_eq!(save(&load(v15).unwrap()), old);
        let original = r.stats;
        if gold_first {
            gold(&mut r);
            r = load(save(&r)).unwrap();
            r.follow("L3 D3 R3");
        }
        boon(&mut r);
        r = load(save(&r)).unwrap();
        if !gold_first {
            assert_eq!(r.stats.gold, original.gold);
            gold(&mut r);
        }
        assert_eq!(
            r.stats,
            PlayerStats {
                attack: 133,
                defense: 145,
                gold: original.gold + 1000,
                ..original
            }
        );
        let mut paid = save(&r);
        assert_eq!(paid["prison_blessing"], json!({"attack":130,"defense":141}));
        assert_eq!(save(&load(paid.clone()).unwrap()), paid);
        // Legitimate later expenses need not leave 1000 coins in the wallet;
        // another upgrade likewise doesn't turn the boon into a new percentage.
        paid["stats"]["gold"] = json!(0);
        paid["stats"]["attack"] = json!(140);
        assert_eq!(save(&load(paid.clone()).unwrap()), paid);
    }
}

#[test]
fn each_cap_refuses_atomically_and_no_remote_or_phased_confirmation() {
    let mut r = freed();
    let original = r.stats;
    assert!(r.confirm(CaptiveGold).is_none());
    let tools = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    // Adjacent to the merchant but inside the physical east-cell wall.
    r.hero = loc(2, 10, 5);
    assert!(r.tower.floor(2).get(r.hero.at).is_some());
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::BlockedBy { .. }
    ));
    assert!(r.confirm(CaptiveBoon).is_none());
    r.hero = loc(2, 10, 3);
    for (attack, defense) in [(MAX_SAVED_STAT, 141), (130, MAX_SAVED_STAT)] {
        r.stats = PlayerStats {
            attack,
            defense,
            ..original
        };
        let full = save(&r);
        assert_eq!(r.confirm(CaptiveBoon), Some(vec![]));
        assert_eq!(save(&r), full);
    }
    r.stats = PlayerStats {
        gold: MAX_SAVED_STAT - 999,
        ..original
    };
    r.follow("L3 U3 R3");
    let full = save(&r);
    assert_eq!(r.confirm(CaptiveGold), Some(vec![]));
    assert_eq!(save(&r), full);
    r.stats.gold -= 1;
    assert_eq!(r.confirm(CaptiveGold), Some(vec![GOLD]));
    assert_eq!(r.stats.gold, MAX_SAVED_STAT);
}

#[test]
fn closed_unpaid_or_partly_cleared_prison_and_corrupt_receipts_are_rejected() {
    let mut r = Run::new();
    for (site, beat) in [(GOLD, CaptiveGold), (BOON, CaptiveBoon)] {
        r.hero = loc(2, 10, site.at.row - 1);
        assert!(matches!(
            r.step_with(
                Up,
                TurnRules {
                    invulnerable: true,
                    no_clip: true
                }
            ),
            ActionResult::BlockedBy { .. }
        ));
        assert!(r.confirm(beat).is_none());
    }
    let mut r = freed();
    boon(&mut r);
    gold(&mut r);
    let paid = save(&r);
    for site in std::iter::once(BLUE)
        .chain(GUARDS)
        .chain(DOORS)
        .chain([BOON])
    {
        let mut fake = paid.clone();
        drop_delta(&mut fake, site);
        assert!(load(fake).is_err(), "{site:?}");
    }
    for before in [
        Value::Null,
        json!({"attack":110,"defense":141}),
        json!({"attack":131,"defense":141}),
        json!({"attack":130,"defense":142}),
        json!({"attack":130,"defense":-1}),
        json!({"attack":130,"defense":MAX_SAVED_STAT}),
        json!({"attack":130,"defense":141,"gold":false}),
    ] {
        let mut fake = paid.clone();
        fake["prison_blessing"] = before;
        assert!(load(fake).is_err());
    }
    for who in [GOLD, BOON] {
        let mut fake = save(&freed());
        fake["content"] = json!("tower-f01-f49-v15");
        append(&mut fake, who, "empty");
        assert!(load(fake).is_err());
    }
    let mut fake = paid;
    fake["content"] = json!("tower-f01-f49-v15");
    assert!(load(fake).is_err());
}

#[test]
fn passive_coin_does_not_double_captive_gold_or_fire_jar_gifts() {
    let mut r = freed();
    // Isolate non-combat transactions from the separate F0 ownership replay.
    r.stats.has_lucky_coin = true;
    let before = r.stats.gold;
    gold(&mut r);
    assert_eq!(r.stats.gold, before + 1000);
    crate::game::jar::replay_fire(&mut r.stats, 95, 100);
    assert_eq!(r.stats.gold, before + 1000 - 50 + 100);
}
