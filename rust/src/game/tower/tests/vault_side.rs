//! Both entrances are walked from the same unmodified pre-F33 campaign.
use super::checkpoints::restore;
use super::knight_vault::{floor32, sword_slot};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{CombatOutcome, LetterWall, knight_vault as vault};
use serde_json::{Value, json};
use std::sync::OnceLock;

const WEST: &str = "L4 D L D3 R2 D2 L6 D2 R2 D2 R4 U R";
const POOR: &str = "L4 D2 L D2 L D2 L3 D2 R2 D2 R2 U D R2 U R";
const WEAK: &str = "L4 D2 L U D3 L D2 L3 D2 R2 D2 R2 U2 R2 D R";
const OLD: &str = "tower-f01-f50-v16";

fn west_lip() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = load(floor32()).unwrap();
            r.follow("L4 D10 L U4 L5 U3 R U R2 U L L D2 L D3 R5 D5 U10 R5");
            assert_eq!(r.hero, vault::ENTRY);
            r.follow(WEST);
            assert_eq!(
                (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
                (vault::REAR, 1039, 1051, 1)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}

fn rear(r: &Run) -> Option<&Tile> {
    r.tower.floor(33).get(vault::REAR.at)
}

#[test]
fn original_west_approach_equips_first_and_spends_the_last_yellow_only_at_the_north_exit() {
    let mut r = west_lip();
    let mut old = save(&r);
    old["content"] = json!(OLD);
    r = load(old).unwrap(); // v16 legally stood on the future wall.
    r.follow("L R");
    assert_eq!(r.hero, vault::REAR);
    assert!(rear(&r).is_none());
    let before = r.stats;
    assert!(matches!(r.step(Right), ActionResult::VaultSideEntered));
    assert_eq!((r.hero, r.stats), (vault::SIDE, before));
    assert_eq!(rear(&r), Some(&Tile::LetterWall(LetterWall::Hidden)));
    let modern = save(&r);
    let mut v17 = modern.clone();
    v17["content"] = json!("tower-f01-f50-v17");
    assert_eq!(save(&load(v17).unwrap()), modern);
    restore(&mut r);
    assert!(matches!(r.step(Left), ActionResult::RevealedWall { .. }));
    assert_eq!(rear(&r), Some(&Tile::LetterWall(LetterWall::Revealed)));
    assert!(matches!(r.step(Left), ActionResult::Bumped));
    restore(&mut r);
    r.follow("R");
    assert_eq!(
        (r.hero, r.stats.attack, r.stats.yellow_keys),
        (vault::SWORD, 124, 1)
    );
    restore(&mut r);
    r.follow("U5 L");
    assert!(vault::active(&r.tower));
    restore(&mut r);
    r.follow("R2 L D2 L R2 L");
    assert!(!vault::active(&r.tower));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(33, 9, 4), 469, 1211)
    );
    r.follow("U4 L2");
    assert_eq!((r.hero, r.stats.yellow_keys), (loc(33, 7, 8), 1));
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!(r.stats.yellow_keys, 0);
    r.follow("U R3");
    assert_eq!(r.hero, loc(32, 10, 9));
    restore(&mut r);
}

#[test]
fn missing_exit_key_and_collective_hp_each_leave_an_ordinary_western_retreat() {
    for (path, hp, gold, keys) in [(POOR, 644, 996, 0), (WEAK, 129, 1041, 1)] {
        let mut r = load(floor32()).unwrap();
        r.follow("R");
        r.follow(path);
        assert_eq!(
            (r.hero, r.stats.health, r.stats.gold, r.stats.yellow_keys),
            (vault::REAR, hp, gold, keys)
        );
        let before = save(&r);
        for _ in 0..2 {
            match (keys, r.step(Right)) {
                (0, ActionResult::VaultExitKey)
                | (
                    1,
                    ActionResult::VaultRefused {
                        hp_needed: Some(442),
                    },
                ) => {}
                other => panic!("unexpected refusal {other:?}"),
            }
            assert_eq!(save(&r), before);
        }
        for leg in path.split_whitespace().rev() {
            let (letter, n) = leg.split_at(1);
            r.walk(
                match letter {
                    "U" => Down,
                    "D" => Up,
                    "L" => Right,
                    "R" => Left,
                    _ => unreachable!(),
                },
                n.parse().unwrap_or(1),
            );
        }
        assert_eq!(r.hero, vault::ENTRY);
        r.follow("R");
        assert_eq!(r.hero, loc(32, 10, 9));
        restore(&mut r);
    }
}

#[test]
fn an_early_fight_and_the_north_trigger_do_not_count_a_sword_across_closed_seals() {
    let mut r = west_lip();
    r.follow("R U R U2"); // (9,4), no sword yet
    assert_eq!(r.hero, loc(33, 9, 4));
    let before = save(&r);
    assert!(matches!(r.step(Left), ActionResult::VaultUnsafeFight));
    assert_eq!(save(&r), before);
    r.follow("U");
    assert!(matches!(
        r.step(Up),
        ActionResult::VaultRefused {
            hp_needed: Some(752)
        }
    ));
    assert_eq!(r.hero, loc(33, 9, 5));
    assert!(!vault::active(&r.tower));
    r.follow("D4");
    assert_eq!((r.hero, r.stats.attack), (vault::SWORD, 124));
    r.follow("U3");
    assert!(matches!(
        r.step(Left),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins { hp_lost: 195, .. },
            ..
        }
    ));
    restore(&mut r); // real pre-trigger kill does not respawn
    r.follow("R U2");
    assert!(vault::active(&r.tower));
    restore(&mut r);
}

#[test]
fn side_receipts_are_a_versioned_pair_proven_from_outside_not_self_authenticating() {
    let mut r = west_lip();
    r.follow("R");
    let side = save(&r);
    for at in [vault::REAR, vault::SIDE, loc(33, 3, 0)] {
        let mut bad = side.clone();
        bad["cells"]
            .as_array_mut()
            .unwrap()
            .retain(|d| d["site"] != json!(at));
        assert!(load(bad).is_err(), "missing {at:?}");
    }
    for (k, v) in [
        ("content", json!(OLD)),
        ("hero", json!(vault::WEST)),
        ("hero", json!(loc(1, 5, 0))),
    ] {
        let mut bad = side.clone();
        bad[k] = v;
        assert!(load(bad).is_err());
    }
    for tag in ["wall", "empty", "magic_door"] {
        let mut bad = side.clone();
        bad["cells"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|d| d["site"] == json!(vault::REAR))
            .unwrap()["value"] = json!(tag);
        assert!(load(bad).is_err());
    }
    let mut bad = side.clone();
    bad["stats"]["yellow_keys"] = 0.into();
    assert!(load(bad).is_err());
    let mut bad = side.clone();
    bad["stats"]["health"] = 570.into();
    assert!(
        load(bad).is_err(),
        "positive HP alone cannot fund the return"
    );
    r.follow("R");
    let mut bad = save(&r);
    bad["stats"]["attack"] = 60.into(); // 20 before the promised +40: cannot beat the western Orc.
    assert!(
        load(bad).is_err(),
        "Sword cannot pay for its own western approach"
    );
    let mut r = load(sword_slot()).unwrap(); // authentic originally northern complete/east stance
    let before = r.stats;
    assert!(matches!(r.step(Left), ActionResult::VaultSideEntered));
    restore(&mut r);
    r.follow("L R");
    assert_eq!((r.hero, r.stats), (vault::SWORD, before));
    let mut bad = save(&r);
    bad["stats"]["attack"] = 84.into();
    assert!(
        load(bad).is_err(),
        "east contact cannot retroactively equip for the north-only battles"
    );
    let mut bad = sword_slot();
    append(&mut bad, vault::REAR, "hidden_wall");
    assert!(load(bad).is_err());
}

#[test]
fn side_entry_requires_room_for_the_whole_payout_with_or_without_the_coin() {
    for (coin, total) in [(false, 160), (true, 320)] {
        let mut r = west_lip();
        r.stats.has_lucky_coin = coin;
        r.stats.gold = crate::game::stats::MAX_SAVED_STAT - total + 1;
        let hp = r.stats.health;
        assert!(matches!(r.step(Right), ActionResult::CombatRewardLimit));
        assert_eq!((r.hero, r.stats.health), (vault::REAR, hp));
        assert!(rear(&r).is_none());
        r.stats.gold -= 1;
        assert!(matches!(r.step(Right), ActionResult::VaultSideEntered));
    }
}

#[test]
fn genuine_v16_f42_east_deltas_are_still_accepted_without_inventing_a_side_receipt() {
    let mut r = super::north_black_knight::approach();
    r.follow("R4 U3 L U R2 D");
    let expected = save(&r);
    let mut old = expected.clone();
    old["content"] = json!(OLD);
    assert_eq!(save(&load(old).unwrap()), expected);
}

#[cfg(feature = "dev-tools")]
#[test]
fn assists_do_not_create_or_credit_side_vault_progress() {
    let mut r = west_lip();
    let before = save(&r);
    let inv = TurnRules {
        invulnerable: true,
        no_clip: false,
    };
    let clip = TurnRules {
        invulnerable: false,
        no_clip: true,
    };
    for rules in [inv, clip] {
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!(save(&r), before);
    }
    r.follow("R");
    let committed = save(&r);
    for rules in [inv, clip] {
        assert!(matches!(r.step_with(Left, rules), ActionResult::Bumped));
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!(save(&r), committed);
    }
}
