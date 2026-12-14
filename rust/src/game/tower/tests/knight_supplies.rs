//! Inputs start in a normally earned F30 slot. The reserves on F31 are a choice,
//! not an entry tax for the first confrontation with the Knight Captain.
use super::checkpoints::restore;
use super::slime_gate::floor30_slot;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome,
    knight_captain::{LANDING, LOOKOUT, TRIGGER},
    story::StoryBeat::{KnightCharge, KnightRetreat, SwordsmanHint},
    tower::checkpoint::Checkpoint,
};
use serde_json::json;

fn ledger(r: &Run, hp: i32, gold: i32, yellow: u32, blue: u32) {
    assert_eq!(
        (
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (hp, gold, yellow, blue)
    );
    assert_eq!(
        (
            r.stats.attack,
            r.stats.defense,
            r.stats.red_keys,
            r.stats.has_cross
        ),
        (84, 135, 0, true)
    );
}

pub(super) fn supplies() -> Run {
    let mut r = load(floor30_slot()).unwrap();
    ledger(&r, 1719, 561, 3, 0);
    assert!(matches!(r.step(Up),ActionResult::ChangedFloor{to} if to == loc(31,5,9)));
    r.follow("D4 L5 U2 R3");
    assert_eq!(r.hero, loc(31, 3, 7));
    ledger(&r, 1539, 596, 1, 1);
    restore(&mut r);
    r.follow("L3 D2 R10 D3 L D L2 D R");
    ledger(&r, 1339, 661, 4, 1);
    r.follow("U R U2 L2");
    assert_eq!(r.hero, loc(31, 7, 3));
    ledger(&r, 1839, 661, 3, 1);
    r
}

// Let the same bounded clock that GameTurn uses reach its next input boundary.
pub(super) fn wait_for_knight(r: &mut Run) {
    for _ in 0..4 {
        if !r.tower.knight_captain.active() || r.tower.knight_captain.modal().is_some() {
            return;
        }
        crate::game::knight_captain::tick(&mut r.tower, &mut r.stats, std::time::Duration::MAX);
    }
    assert!(!r.tower.knight_captain.active() || r.tower.knight_captain.modal().is_some());
}
pub(super) fn finish_knight(r: &mut Run) {
    wait_for_knight(r);
    r.confirm(KnightCharge).unwrap();
    wait_for_knight(r);
    r.confirm(KnightRetreat).unwrap();
    wait_for_knight(r);
}

#[test]
fn normal_supplies_pay_real_fights_and_the_captain_charges_once_without_moving_the_hero() {
    let mut r = supplies();
    r.follow("R3 U2 L5 D5");
    ledger(&r, 1839, 721, 3, 1);
    assert_eq!(r.hero, LANDING);
    restore(&mut r);
    assert!(matches!(r.step(Left),ActionResult::ChangedFloor{to} if to == loc(31,5,1)));
    assert!(matches!(r.step(Down),ActionResult::ChangedFloor{to} if to == LANDING));
    let before = r.stats;
    let pristine = save(&r);
    assert!(r.confirm(KnightCharge).is_none());
    assert!(matches!(r.step(Up), ActionResult::KnightApproach));
    assert!(matches!(r.step(Down), ActionResult::Bumped));
    assert!(r.confirm(KnightCharge).is_none());
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    wait_for_knight(&mut r);
    assert_eq!((r.hero, r.stats), (TRIGGER, before));
    assert!(r.tower.floor(32).get(LOOKOUT.at).is_none());
    assert!(r.confirm(KnightRetreat).is_none());
    assert!(matches!(r.step(Up), ActionResult::Dialogue(KnightCharge)));
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert_eq!(r.confirm(KnightCharge), Some(vec![]));
    assert_eq!(r.stats, before, "no payout before contact");
    assert!(r.confirm(KnightRetreat).is_none());
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    wait_for_knight(&mut r);
    assert_eq!(r.hero, TRIGGER);
    ledger(&r, 1794, 821, 3, 1);
    assert!(r.confirm(KnightCharge).is_none(), "no duplicate payout");
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert!(matches!(
        r.step(Down),
        ActionResult::Dialogue(KnightRetreat)
    ));
    assert_eq!(r.confirm(KnightRetreat), Some(vec![]));
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    wait_for_knight(&mut r);
    assert!(r.confirm(KnightRetreat).is_none());
    let done = save(&r);
    let mut expected = pristine;
    expected["hero"] = json!(TRIGGER);
    expected["stats"]["health"] = json!(1794);
    expected["stats"]["gold"] = json!(821);
    append(&mut expected, TRIGGER, "empty");
    assert_eq!(done, expected, "no extra loot or gate was touched");
    r = load(done).unwrap();
    r.follow("D U U9 R4");
    assert_eq!(r.hero, loc(32, 9, 10));
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(33,9,10)));
    assert!(matches!(r.step(Right), ActionResult::ChangedFloor { to } if to == loc(32,10,9)));
    r.follow("L U L4 D10 L U9");
    assert_eq!(r.hero, loc(30, 5, 9));
    ledger(&r, 1794, 821, 3, 1);
    restore(&mut r);
    r.follow("U D9 U");
    assert_eq!(r.hero, TRIGGER);
    assert!(r.confirm(KnightCharge).is_none());
    ledger(&r, 1794, 821, 3, 1);
}

#[test]
fn optional_sage_and_side_fights_are_not_tolls_or_free_stat_upgrades() {
    let mut r = supplies();
    r.follow("R3 U6 L U");
    let before = r.stats;
    assert!(matches!(
        r.step(Right),
        ActionResult::Dialogue(SwordsmanHint)
    ));
    assert_eq!(r.confirm(SwordsmanHint), Some(vec![loc(31, 10, 10)]));
    assert_eq!(r.stats, before);
    restore(&mut r);
    assert!(r.confirm(SwordsmanHint).is_none());
    r.follow("D R D4 L5 D5");
    assert_eq!(r.hero, LANDING);
    ledger(&r, 1859, 756, 2, 1);

    // Separate contact fixtures exercise authored side fights that were NOT part
    // of the real route above. The swordsman's attack is 680, not a double hit.
    r.hero = loc(31, 2, 1);
    assert!(matches!(
        r.step(Right),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!(r.hero, loc(31, 2, 1));
    r.hero = loc(31, 1, 9);
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 1090,
                gold_gained: 55
            },
            ..
        }
    ));
    r.hero = loc(32, 3, 1);
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!(
        r.tower.floor(32).get([1, 2].into()),
        Some(&Tile::Blocker(Blocker::MagicDoor))
    );
    r.stats.attack = 210;
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            opened_gate: None,
            ..
        }
    ));
    r.step(Left);
    assert!(
        matches!(r.step(Left),ActionResult::Fought{opened_gate:Some(GateOpening::One(s)),..} if s == loc(32,1,2))
    );
}

#[test]
fn refusal_preserves_the_entire_landing_and_down_stair() {
    let mut r = load(floor30_slot()).unwrap();
    r.follow("U D9"); // central stair alone is sufficient; no supply toll
    assert_eq!(r.hero, LANDING);
    ledger(&r, 1719, 621, 3, 0);
    for (attack, hp, needed) in [(84, 45, Some(1)), (50, 1719, None)] {
        r.stats.attack = attack;
        r.stats.health = hp;
        let before = save(&r);
        assert!(matches!(r.step(Up),ActionResult::KnightRefused{hp_needed} if hp_needed == needed));
        assert_eq!(save(&r), before);
        assert!(r.confirm(KnightCharge).is_none());
    }
    assert!(matches!(r.step(Left),ActionResult::ChangedFloor{to} if to == loc(31,5,1)));
}

#[test]
fn revisions_and_reachability_reject_forged_wings_side_victories_and_scripted_captains() {
    let old = floor30_slot();
    let mut far = old.clone();
    far["hero"] = json!(loc(31, 5, 9));
    assert!(load(far).is_err());
    let mut far = old.clone();
    append(&mut far, loc(31, 5, 3), "empty");
    assert!(load(far).is_err());
    let mut r = load(old).unwrap();
    r.step(Up);
    let before = save(&r);
    for (site, val) in [
        (loc(31, 3, 7), "empty"),
        (loc(31, 3, 1), "empty"),
        (loc(31, 0, 0), "empty"),
        (TRIGGER, "empty"),
    ] {
        let mut forged = before.clone();
        append(&mut forged, site, val);
        assert!(load(forged).is_err(), "unreachable or immutable {site:?}");
    }
    r.follow("D9");
    assert_eq!(r.hero, LANDING);
    let before = save(&r);
    for site in [
        loc(32, 0, 1),
        loc(32, 2, 1),
        loc(32, 1, 2),
        loc(32, 9, 1),
        loc(32, 10, 10),
    ] {
        let mut forged = before.clone();
        append(&mut forged, site, "empty");
        assert!(load(forged).is_err(), "forged before Captain: {site:?}");
    }
    let mut beyond = before.clone();
    beyond["hero"] = json!(loc(32, 5, 2));
    assert!(load(beyond).is_err(), "walked through a dormant trigger");
    let mut temporary = before;
    temporary["cells"]
        .as_array_mut()
        .unwrap()
        .push(json!({"site": LOOKOUT, "value": {"enemy":25}}));
    assert!(
        load(temporary).is_err(),
        "a transient Captain cannot be restored"
    );
    r.step(Up);
    finish_knight(&mut r);
    let done = save(&r);
    for site in [loc(32, 2, 1), loc(32, 1, 2)] {
        let mut forged = done.clone();
        append(&mut forged, site, "empty");
        assert!(
            load(forged).is_err(),
            "captain didn't defeat a veteran or grant access: {site:?}"
        );
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn phasing_and_invulnerability_do_not_waive_admission_or_the_side_seal() {
    use crate::game::story;
    let cheats = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let mut r = load(floor30_slot()).unwrap();
    r.follow("U D9");
    r.stats.health = 45;
    assert!(matches!(r.step_with(Right, cheats), ActionResult::Bumped));
    assert!(matches!(
        r.step_with(Up, cheats),
        ActionResult::KnightRefused { hp_needed: Some(1) }
    ));
    assert_eq!(r.hero, LANDING);
    r.stats.health = 46;
    assert!(matches!(
        r.step_with(Up, cheats),
        ActionResult::KnightApproach
    ));
    wait_for_knight(&mut r);
    assert_eq!(r.confirm(SwordsmanHint), None);
    assert!(
        story::confirm(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            KnightCharge,
            cheats
        )
        .is_some()
    );
    wait_for_knight(&mut r);
    assert_eq!((r.stats.health, r.stats.gold), (46, 721));
    assert!(matches!(
        r.step_with(Right, cheats),
        ActionResult::Dialogue(KnightRetreat)
    ));
    r.confirm(KnightRetreat).unwrap();
    wait_for_knight(&mut r);
    r.follow("L2");
    assert!(matches!(r.step_with(Up, cheats), ActionResult::Bumped)); // blocked side wall
    r.hero = loc(32, 1, 1);
    assert!(matches!(
        r.step_with(Up, cheats),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
}

#[test]
fn exact_leg_clocks_hold_their_endpoints_without_spending_or_skipping_the_corner() {
    use super::super::knight_captain::{pose, tick};
    use std::time::Duration;
    let mut r = supplies();
    r.follow("R3 U2 L5 D5 U");
    let old = r.stats;
    let stage = |r: &Run| pose(&r.tower, 32, None).unwrap();
    let time = |r: &mut Run, ms: u64| tick(&mut r.tower, &mut r.stats, Duration::from_millis(ms));
    assert_eq!(stage(&r), ([10, 10].into(), LOOKOUT.at, 0.));
    assert!(time(&mut r, 1249).is_none());
    assert!(stage(&r).2 < 1.);
    assert!(time(&mut r, 1).is_none());
    assert_eq!(stage(&r).2, 1.);
    assert_eq!(time(&mut r, 0).unwrap().next, Some(KnightCharge));
    assert_eq!(r.stats, old);
    r.confirm(KnightCharge).unwrap();
    assert!(time(&mut r, 2024).is_none());
    assert!(stage(&r).2 < 1.);
    assert!(time(&mut r, 1).is_none());
    assert_eq!(r.stats, old);
    assert_eq!(time(&mut r, 0).unwrap().next, Some(KnightRetreat));
    assert_eq!((r.stats.health, r.stats.gold), (1794, 821));
    r.confirm(KnightRetreat).unwrap();
    assert_eq!(stage(&r), ([5, 2].into(), LOOKOUT.at, 0.));
    assert!(time(&mut r, 1599).is_none());
    assert!(stage(&r).2 < 1.);
    assert!(time(&mut r, 1).is_none());
    assert_eq!(stage(&r).2, 1.);
    assert!(time(&mut r, u64::MAX).is_none());
    assert_eq!(stage(&r), (LOOKOUT.at, [10, 10].into(), 0.));
    assert!(time(&mut r, 624).is_none());
    assert!(stage(&r).2 < 1.);
    assert!(time(&mut r, 1).is_none());
    assert_eq!(stage(&r).2, 1.);
    assert_eq!(time(&mut r, 0).unwrap().next, None);
    assert!(pose(&r.tower, 32, None).is_none());
    assert!(time(&mut r, 0).is_none());
    assert_eq!((r.stats.health, r.stats.gold), (1794, 821));
}

#[test]
fn scheduled_contact_uses_actual_hit_count_even_for_one_blow_or_harmless_counters() {
    use crate::game::knight_captain::tick;
    use std::time::Duration;
    for (attack, defense, health, hits, after) in [
        (84, 135, 46, 7, 1),
        (84, 150, 46, 7, 46),
        (170, 135, 1, 1, 1),
    ] {
        let mut r = load(floor30_slot()).unwrap();
        r.follow("U D9");
        (r.stats.attack, r.stats.defense, r.stats.health) = (attack, defense, health);
        let gold = r.stats.gold;
        assert!(matches!(r.step(Up), ActionResult::KnightApproach));
        wait_for_knight(&mut r);
        r.confirm(KnightCharge).unwrap();
        assert!(tick(&mut r.tower, &mut r.stats, Duration::MAX).is_none());
        let event = tick(&mut r.tower, &mut r.stats, Duration::MAX).unwrap();
        let plan = event.duel.unwrap();
        assert_eq!(event.next, Some(KnightRetreat));
        assert_eq!(plan.initial_hp(), (health, 120));
        assert_eq!(plan.len(), hits);
        let last = plan.strike(hits - 1).unwrap();
        assert_eq!((last.hero_hp, last.foe_hp), (after, 0));
        assert!(tick(&mut r.tower, &mut r.stats, Duration::MAX).is_none());
        assert_eq!((r.stats.health, r.stats.gold), (after, gold + 100));
    }
}
