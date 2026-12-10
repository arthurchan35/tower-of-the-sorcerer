//! Start with a real floor-32 revision, not an invented high-stat hero. The
//! alternate route pays a normal Ghost for an aggregate-refusal counterexample.
use super::checkpoints::restore;
use super::knight_supplies::supplies;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::knight_vault::{GUARDS, SEALS, SWORD, TRIGGER};
use crate::game::story::StoryBeat::{KnightCharge, KnightRetreat};
use crate::game::{CombatOutcome, Weapon};
use serde_json::{Value, json};
use std::sync::OnceLock;

const OLD: &str = "tower-f01-f32-v1";
pub(super) fn floor32() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = supplies();
        r.follow("R3 U2 L5 D5 U");
        r.confirm(KnightCharge).unwrap();
        r.confirm(KnightRetreat).unwrap();
        r.follow("U9 R4");
        assert_eq!(r.hero, loc(32, 9, 10));
        assert_eq!(
            (
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold
            ),
            (1794, 84, 135, 821)
        );
        let mut slot = save(&r);
        slot["content"] = json!(OLD);
        slot
    })
    .clone()
}

fn at_trigger() -> Run {
    let mut r = load(floor32()).unwrap();
    r.follow("R L2 D2 R3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.yellow_keys),
        (loc(33, 10, 8), 2294, 2)
    );
    r.follow("L D");
    assert_eq!(r.hero, SEALS[0]);
    r
}

fn sealed(r: &Run, closed: bool) {
    for s in SEALS {
        assert_eq!(
            r.tower.floor(33).get(s.at),
            closed.then_some(&Tile::Blocker(Blocker::MagicDoor))
        );
    }
}

fn enter(r: &mut Run) {
    let stats = r.stats;
    assert!(
        matches!(r.step(Down), ActionResult::VaultEntered { sealed:true,changes }
        if changes == [TRIGGER, SEALS[0], SEALS[1]])
    );
    assert_eq!((r.hero, r.stats), (TRIGGER, stats));
    sealed(r, true);
}

/// A genuine end-of-slice F33 slot, reconstructed from ordinary turns.
pub(super) fn sword_slot() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = at_trigger();
        r.follow("D L R2 L D2 L R2 L D3");
        assert_eq!(
            (
                r.hero,
                r.stats.health,
                r.stats.attack,
                r.stats.defense,
                r.stats.gold
            ),
            (SWORD, 504, 124, 135, 981)
        );
        assert_eq!((r.stats.yellow_keys, r.stats.blue_keys), (2, 1));
        let mut slot = save(&r);
        slot["content"] = json!("tower-f01-f33-v1");
        slot
    })
    .clone()
}

#[test]
fn two_doors_resume_the_exact_four_fights_and_award_one_cumulative_sword_upgrade() {
    let mut r = at_trigger();
    enter(&mut r);
    restore(&mut r);
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    r.follow("L R2 L");
    assert_eq!((r.hero, r.stats.health, r.stats.gold), (TRIGGER, 1934, 891));
    restore(&mut r);
    r.follow("D3");
    assert_eq!(r.hero, loc(33, 9, 4));
    r.follow("L R");
    restore(&mut r);
    assert!(matches!(
        r.step(Down),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert!(matches!(r.step(Right), ActionResult::Fought {
        opened_gate:Some(GateOpening::Pair(doors)),
        outcome:CombatOutcome::PlayerWins{hp_lost:715,gold_gained:45}, ..
    } if doors == SEALS));
    sealed(&r, false);
    assert_eq!((r.stats.health, r.stats.gold), (504, 981));
    restore(&mut r);
    let before = r.stats;
    r.follow("L D2");
    assert!(
        matches!(r.step(Down),ActionResult::PickedUp{at,item:ItemKind::Weapon{kind:Weapon::KnightSword,attack_bonus:40}} if at==SWORD.at)
    );
    assert_eq!(r.hero, SWORD);
    assert_eq!(
        r.stats,
        PlayerStats {
            weapon: Some(Weapon::KnightSword),
            attack: 124,
            ..before
        }
    );
    assert!(matches!(
        r.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::VaultSidePassage
        }
    ));
    restore(&mut r);
    r.follow("U D"); // no duplicate pickup, door closure, or extra gold
    assert_eq!(
        (r.hero, r.stats.health, r.stats.attack, r.stats.gold),
        (SWORD, 504, 124, 981)
    );
    r.follow("U7 L2 U2 L6");
    assert_eq!(r.hero, loc(33, 1, 10));
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(34, 1, 10)));
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == loc(33, 1, 10)));
    assert_eq!(
        (
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        (489, 1041, 0, 1)
    );
    r.follow("R9");
    assert_eq!(r.hero, loc(32, 10, 9));
    restore(&mut r);
    sealed(&r, false);
}

#[test]
fn collective_refusal_is_nonmutating_and_the_potion_rescues_the_same_run() {
    let mut r = load(floor32()).unwrap();
    r.follow("R L4 R2 D2 R2 D");
    assert_eq!((r.hero, r.stats.health), (SEALS[0], 1774));
    for (guard, _) in GUARDS {
        let Some(Tile::Enemy(e)) = r.tower.floor(33).get(guard.at) else {
            panic!("missing guard")
        };
        assert!(matches!(
            crate::game::resolve_combat(&r.stats, e, TurnRules::STANDARD),
            CombatOutcome::PlayerWins { .. }
        ));
    }
    let before = save(&r);
    assert!(matches!(
        r.step(Down),
        ActionResult::VaultRefused {
            hp_needed: Some(17)
        }
    ));
    assert_eq!(save(&r), before);
    sealed(&r, false);
    r.follow("U R L D");
    assert_eq!((r.hero, r.stats.health), (SEALS[0], 2274));
    enter(&mut r);
}

#[test]
fn threshold_is_strict_and_pre_entry_previews_do_not_resurrect_missing_guards() {
    let mut r = at_trigger();
    r.stats.health = 1790;
    assert!(matches!(
        r.step(Down),
        ActionResult::VaultRefused { hp_needed: Some(1) }
    ));
    r.stats.health = 1791;
    r.stats.attack = 60; // Warrior armor
    assert!(matches!(
        r.step(Down),
        ActionResult::VaultRefused { hp_needed: None }
    ));
    r.stats.attack = 84;
    // Source-controller unit fixture: only the surviving combatants count on
    // activation, including when the second (deferred) approach is later enabled.
    for (guard, _) in GUARDS.iter().take(3) {
        r.tower.clear(*guard);
    }
    r.stats.health = 715;
    assert!(matches!(
        r.step(Down),
        ActionResult::VaultRefused { hp_needed: Some(1) }
    ));
    r.stats.health = 716;
    enter(&mut r);
    r.follow("D2 R");
    sealed(&r, false);
    assert_eq!(r.stats.health, 1);

    let mut r = at_trigger();
    for (guard, _) in GUARDS {
        r.tower.clear(guard);
    }
    assert!(matches!(
        r.step(Down),
        ActionResult::VaultEntered { sealed: false, .. }
    ));
    sealed(&r, false);
    assert_eq!(r.hero, TRIGGER);
}

#[test]
fn old_revisions_and_modern_forged_states_never_create_an_unearned_sword_or_partial_seal() {
    let old = floor32();
    let mut baseline = old.clone();
    baseline["content"] = json!(checkpoint::CONTENT);
    let r = load(old.clone()).unwrap();
    assert_eq!(save(&r), baseline);
    // Old revisions can't claim a coordinate, a delta, or even equipment from F33.
    let mut bad = old.clone();
    bad["hero"] = json!(loc(33, 9, 10));
    assert!(load(bad).is_err());
    let mut bad = old.clone();
    append(&mut bad, loc(33, 10, 8), "empty");
    assert!(load(bad).is_err());
    let mut bad = old;
    bad["stats"]["weapon"] = json!("knight_sword");
    assert!(load(bad).is_err());

    let mut r = at_trigger();
    let before = save(&r);
    for site in [TRIGGER, GUARDS[0].0, SWORD, loc(33, 8, 1), loc(33, 0, 10)] {
        let mut bad = before.clone();
        append(&mut bad, site, "empty");
        assert!(load(bad).is_err(), "forged dormant claim at {site:?}");
    }
    let mut bad = before.clone();
    bad["stats"]["weapon"] = json!("knight_sword");
    assert!(load(bad).is_err());
    enter(&mut r);
    r.step(Left);
    let partial = save(&r);
    assert!(load(partial.clone()).is_ok());
    for site in SEALS {
        let mut bad = partial.clone();
        bad["cells"]
            .as_array_mut()
            .unwrap()
            .retain(|d| d["site"] != json!(site));
        assert!(load(bad).is_err(), "missing exact paired door");
    }
    for hero in [loc(33, 9, 10), loc(33, 9, 2), loc(32, 10, 9)] {
        let mut bad = partial.clone();
        bad["hero"] = json!(hero);
        assert!(load(bad).is_err(), "left the sealed chamber");
    }
    let mut bad = partial.clone();
    bad["stats"]["health"] = json!(1610);
    assert!(
        load(bad).is_err(),
        "cannot escape the remaining guards alive"
    );
    let mut bad = partial.clone();
    bad["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(loc(33, 7, 9)));
    assert!(
        load(bad).is_err(),
        "the internal flood fill must not mint outside access"
    );
    let mut bad = partial;
    append(&mut bad, SWORD, "empty");
    bad["stats"]["weapon"] = json!("knight_sword");
    assert!(load(bad).is_err(), "sword before the formation fell");
    r.follow("R2 L D2 L R2 L D3");
    assert_eq!(r.hero, SWORD);
    let done = save(&r);
    let mut bad = done.clone();
    bad["stats"]["attack"] = json!(84);
    assert!(
        load(bad).is_err(),
        "sword cannot retroactively defeat its own guards"
    );
    let mut bad = done;
    bad["stats"]["weapon"] = json!(null);
    assert!(load(bad).is_err());
}

#[cfg(feature = "dev-tools")]
#[test]
fn dev_tools_cannot_side_enter_the_sword_room_or_leave_an_active_vault() {
    let tools = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let mut r = at_trigger();
    for (pos, dir) in [([8, 8], Down), ([6, 5], Right), ([6, 0], Right)] {
        r.hero = loc(33, pos[0], pos[1]);
        assert!(matches!(r.step_with(dir, tools), ActionResult::Bumped));
    }
    r.hero = loc(33, 7, 1);
    assert!(matches!(
        r.step_with(Right, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::VaultSidePassage
        }
    ));
    r.hero = SEALS[0];
    r.stats.health = 1790;
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::VaultRefused { hp_needed: Some(1) }
    ));
    r.stats.health = 1791;
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::VaultEntered { sealed: true, .. }
    ));
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert!(matches!(
        r.step_with(Left, tools),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 35
            },
            ..
        }
    ));
    assert!(matches!(r.step_with(Left, tools), ActionResult::Bumped));
    r.follow("R D2");
    assert!(matches!(
        r.step_with(Down, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    // Outside the critical walls F7 can still pass ordinary masonry.
    r.hero = loc(33, 1, 9);
    assert!(matches!(
        r.step_with(Right, tools),
        ActionResult::Moved { .. }
    ));
}

#[test]
fn a_different_kill_order_wrong_id_and_identical_off_roster_warrior_cannot_release_the_pair_early()
{
    let mut r = at_trigger();
    enter(&mut r);
    r.follow("D2 R L2 R U2 R L"); // both Warriors and the eastern Ghost Warrior
    assert_eq!(r.hero, TRIGGER);
    sealed(&r, true);
    restore(&mut r);
    let last = GUARDS[0].0;
    let guard = *r.tower.floor(33).get(last.at).unwrap();
    assert_eq!(r.tower.defeat_enemy(loc(33, 5, 2), 19).0, None);
    sealed(&r, true);
    assert_eq!(
        r.tower.defeat_enemy(last, 19).0,
        None,
        "wrong ID on the fourth square"
    );
    sealed(&r, true);
    r.tower.set(last, guard);
    assert!(
        matches!(r.step(Left),ActionResult::Fought{opened_gate:Some(GateOpening::Pair(p)),..} if p==SEALS)
    );
    sealed(&r, false);
}

#[test]
fn coin_purse_needs_room_for_all_four_guards_before_both_exits_seal() {
    let mut r = at_trigger();
    r.stats.has_lucky_coin = true;
    r.stats.gold = crate::game::stats::MAX_SAVED_STAT - 319; // 2×(35+35+45+45)
    let before = save(&r);
    assert!(matches!(r.step(Down), ActionResult::CombatRewardLimit));
    assert_eq!(save(&r), before);
    r.stats.gold -= 1;
    assert!(matches!(
        r.step(Down),
        ActionResult::VaultEntered { sealed: true, .. }
    ));
}
