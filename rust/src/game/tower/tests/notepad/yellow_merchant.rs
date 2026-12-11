use super::*;
use crate::game::story::{
    EARLY_YELLOW_MERCHANT as SHOP,
    StoryBeat::{EarlyYellowKeyOffer as Offer, EarlyYellowKeyTip as Tip},
};

fn shop() -> Run {
    super::super::early_yellow_merchant::at_counter(true)
}

fn take_pad_and_return(r: &mut Run) {
    r.follow("L D4 R6 D5 U2 L5 U2 L5 U5 D R3 D2 L3 D R D3 L R2");
    collect(r);
    r.follow("L2 U3 L U R3 U2 L3 U2 D4 R5 D2 R5 D3 U4 L6 U4 R");
    assert_eq!(r.hero, loc(7, 5, 9));
}

fn confirm(r: &mut Run, beat: StoryBeat) {
    let before = save(r);
    assert!(matches!(r.step(Up), ActionResult::Dialogue(b) if b == beat));
    assert_eq!(save(r), before, "opening the dialogue is not hearing it");
    assert_eq!(r.confirm(beat), Some(vec![SHOP]));
    assert!(r.confirm(beat).is_none());
}

#[test]
fn receipt_is_made_only_by_the_separate_tip_while_the_pad_is_held() {
    for held_at_tip in [true, false] {
        let mut r = shop();
        let stats = r.stats;
        confirm(&mut r, Offer);
        assert_eq!(
            r.stats,
            PlayerStats {
                gold: stats.gold - 50,
                yellow_keys: stats.yellow_keys + 5,
                ..stats
            }
        );
        assert!(r.tower.notepad_entries().next().is_none());
        restore(&mut r);
        if held_at_tip {
            take_pad_and_return(&mut r);
        }
        let before = save(&r);
        for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
            let rules = TurnRules {
                invulnerable,
                no_clip,
            };
            assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
            assert!(story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, Tip, rules).is_none());
        }
        assert_eq!(save(&r), before);
        let (hero, paid) = (r.hero, r.stats);
        confirm(&mut r, Tip);
        assert_eq!((r.hero, r.stats), (hero, paid));
        if !held_at_tip {
            take_pad_and_return(&mut r);
        }
        restore(&mut r);
        assert!(r.tower.has_notepad());
        assert_eq!(
            r.tower.notepad_entries().next(),
            held_at_tip.then_some(Tip.dialogue())
        );
        assert!(r.confirm(Offer).is_none() && r.confirm(Tip).is_none());
    }
}

#[test]
fn older_departures_do_not_write_the_new_note_and_its_current_board_proof_is_required() {
    let mut r = shop();
    take_pad_and_return(&mut r);
    let unsold = save(&r);
    confirm(&mut r, Offer);
    let paid = save(&r);
    confirm(&mut r, Tip);
    let valid = save(&r);
    assert_eq!(valid["journal"], json!(["f7_merchant_defense"]));
    for old in [
        "tower-f01-f50-v11",
        "tower-f01-f50-v12",
        "tower-f01-f50-v13",
    ] {
        let mut legacy = valid.clone();
        legacy["content"] = json!(old);
        assert!(load(legacy.clone()).is_err(), "v14-only note on {old}");
        legacy.as_object_mut().unwrap().remove("journal");
        let mut old_run = load(legacy).unwrap();
        assert!(old_run.tower.notepad_entries().next().is_none());
        assert!(
            old_run.confirm(Tip).is_none(),
            "the old customer cannot reclaim missed advice"
        );
        let mut pending = paid.clone();
        pending["content"] = json!(old);
        let mut pending = load(pending).unwrap();
        confirm(&mut pending, Tip);
        assert_eq!(save(&pending)["journal"], valid["journal"]);
    }
    for mut bad in [unsold, paid] {
        bad["journal"] = valid["journal"].clone();
        assert!(load(bad).is_err(), "a purchase alone is not departure");
    }
    for site in [ITEM, SHOP, loc(7, 4, 6)] {
        let mut bad = valid.clone();
        let cells = bad["cells"].as_array_mut().unwrap();
        let old = cells.len();
        cells.retain(|c| c["site"] != json!(site));
        assert_eq!(cells.len(), old - 1);
        assert!(load(bad).is_err(), "missing {site:?}");
    }
    for ids in [
        json!(["f7_merchant_defense", "f7_merchant_defense"]),
        json!(["f7_merchant_defense", "not_advice"]),
        json!(["f7_merchant_defense", "f6_merchant_bosses"]),
    ] {
        let mut bad = valid.clone();
        bad["journal"] = ids;
        assert!(load(bad).is_err());
    }
    let mut bad = valid;
    bad["stats"]["yellow_keys"] = json!(r.stats.yellow_keys - 1);
    assert!(
        load(bad).is_err(),
        "the original five-key ledger still applies"
    );
}
