//! From the real previous release: every key, stat, and fight is earned through
//! ordinary controls. No developer mode, shop randomness or synthetic upgrades.
use super::checkpoints::restore;
use super::knight_vault::{floor32, sword_slot};
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome,
    guard_cache::{ENTRY, GUARDS, REWARDS, WALL},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn ledger(r: &Run) -> (i32, i32, i32, i32, u32, u32, u32) {
    let p = r.stats;
    (
        p.health,
        p.attack,
        p.defense,
        p.gold,
        p.yellow_keys,
        p.blue_keys,
        p.red_keys,
    )
}

/// Ordinary F33-era backtracking route to the southwest merchant, still
/// before F34 and before the F2 blue prison door on this run.
pub(super) fn early_storefront() -> Run {
    let old = sword_slot();
    let mut r = load(old.clone()).unwrap();
    let mut modern = old;
    modern["content"] = json!(checkpoint::CONTENT);
    assert_eq!(save(&r), modern, "old F33 checkpoint imported losslessly");

    r.follow("U7 L2 U2 R3"); // leave the sword room for the previous floors
    assert_eq!(r.hero, loc(32, 10, 9));
    r.follow("L U L9 D R U R4 D2 R2 D2 R2 U R D"); // NW gems and eastern potion
    assert_eq!((r.hero, r.stats.health), (loc(32, 10, 6), 920));
    r.follow("L3 U2 L2 D7 L5 R U3 L R3 D"); // both Veterans and their keys
    assert_eq!((r.hero, r.stats.health), (loc(32, 3, 3), 500));
    r.follow("L2 D3 R3 U4 L5 U3 R U R U R D L2 D2 L D6 R D"); // F31 NW and SW
    assert_eq!((r.hero, r.stats.health), (loc(31, 1, 0), 430));
    r
}

fn entry_slot() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = early_storefront();
        r.follow("U L U4 R5 U5");
        // Retrace the real cleared stairs to the F17 east vault.
        for leg in [
            "D9",
            "U9 L4 D L D9",
            "R9",
            "L8 U",
            "L",
            "U",
            "L",
            "D4 L10 U5",
            "D4",
            "U9",
        ] {
            r.follow(leg);
        }
        assert_eq!(r.hero, loc(20, 5, 9));
        r.follow("D8 R D R4 U4 L U2 R L D2 R D4 L5"); // spare F20 yellow key
        r.follow("U2 L4 U L U6 D2 R L U2 R U R4"); // F18 west potion
        assert_eq!(r.hero, loc(17, 5, 9));
        r.follow("R D6 L D2 R D R3 U3 L R2 L U2 U L R2 L U2 L U2 R2 D2 U L");
        assert_eq!(ledger(&r), (1130, 130, 141, 1442, 10, 0, 0));
        r.follow("D9 L3 U L U2 L U7 R");
        for leg in [
            "L U L4",
            "D6 R5 D3",
            "U9",
            "D9",
            "U4",
            "D4 R5 U5 R5",
            "U",
            "L",
            "U",
            "R9",
            "L9",
            "U9 R4 D R D9",
            "U9",
            "D9",
            "U10 R5",
        ] {
            r.follow(leg);
        }
        assert_eq!(r.hero, loc(33, 9, 10));
        r.follow("L5 D2 R L U2 L4"); // F33 NW potion/key and stair
        assert_eq!(
            (r.hero, ledger(&r)),
            (ENTRY, (1330, 130, 141, 1502, 9, 0, 0))
        );
        save(&r)
    })
    .clone()
}

fn aisle() -> Run {
    let mut r = load(entry_slot()).unwrap();
    r.follow("R D L D D2 R D"); // +200 HP, the unrelated Ghost, and front yellow door
    assert_eq!(
        (r.hero, ledger(&r)),
        (loc(34, 2, 5), (1530, 130, 141, 1532, 8, 0, 0))
    );
    r
}

fn finish_booths(r: &mut Run, pairs_before_final: usize) {
    for _ in 0..pairs_before_final {
        r.follow("R2 U2 D4 U2");
    }
    r.follow("R2 U2 D3");
    assert_eq!(
        r.tower.floor(34).get(WALL.at),
        Some(&Tile::Blocker(Blocker::ConcealedRedKey))
    );
    assert!(matches!(r.step(Down), ActionResult::Fought {
        outcome: CombatOutcome::PlayerWins { hp_lost: 0, gold_gained: 3 },
        opened_gate: Some(GateOpening::KeyCache(cells)), ..
    } if cells == REWARDS));
    r.follow("U2");
    assert_eq!(ledger(r), (202, 130, 141, 1746, 0, 0, 0));
}

/// The exact prior-release slot, built entirely through ordinary gameplay.
pub(super) fn floor34_slot() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = aisle();
        finish_booths(&mut r, 3);
        r.follow("L8 U L2 D2 R2 U L D3 R D R3");
        assert_eq!(
            (r.hero, ledger(&r)),
            (loc(34, 5, 1), (124, 130, 141, 1781, 2, 0, 1))
        );
        let mut old = save(&r);
        old["content"] = json!("tower-f01-f34-v1");
        old
    })
    .clone()
}

#[test]
fn independent_booths_release_on_eighth_victory_and_keys_persist_separately() {
    let mut r = aisle();
    assert!(matches!(
        r.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::ConcealedRedKey
        }
    ));
    r.follow("R2 U2 D4 U2");
    restore(&mut r); // two wins, two yellow keys spent, no event yet
    assert!(matches!(
        r.tower.floor(34).get(WALL.at),
        Some(Tile::Blocker(_))
    ));
    assert!(
        REWARDS[1..]
            .iter()
            .all(|g| r.tower.floor(34).get(g.at).is_none())
    );
    finish_booths(&mut r, 2);
    restore(&mut r); // all five *pending*; new pickups temporarily block the route back
    for (i, g) in REWARDS.into_iter().enumerate() {
        assert_eq!(
            r.tower.floor(34).get(g.at),
            Some(&Tile::Item(if i == 0 {
                ItemKind::RedKey
            } else {
                ItemKind::YellowKey
            }))
        );
    }
    r.follow("L8 U");
    assert_eq!((r.stats.yellow_keys, r.stats.red_keys), (1, 0));
    restore(&mut r); // one formerly empty corner is already claimed
    r.follow("L2 D2 R2 U L");
    assert_eq!((r.hero, ledger(&r)), (WALL, (202, 130, 141, 1746, 4, 0, 1)));
    restore(&mut r);
    // Leave all guard booths open; the southern route spends its own two keys.
    r.follow("D3 R D R3");
    assert_eq!(
        (r.hero, ledger(&r)),
        (loc(34, 5, 1), (124, 130, 141, 1781, 2, 0, 1))
    );
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor {to} if to == loc(35,5,1)));
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor {to} if to == loc(34,5,1)));
    let won = r.stats;
    r.follow("L3 U L U8 L");
    assert_eq!(r.hero, loc(33, 1, 10));
    restore(&mut r);
    assert!(matches!(r.step(Left), ActionResult::ChangedFloor { to } if to == ENTRY));
    assert_eq!(r.stats, won);
    assert!(
        REWARDS
            .iter()
            .all(|g| r.tower.floor(34).get(g.at).is_none())
    );
}

fn omit(v: &mut Value, site: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

#[test]
fn checkpoint_rejects_retroactive_keys_unpaid_guards_or_leaving_the_unclaimed_cache_island() {
    let old = sword_slot();
    let mut bad = old.clone();
    bad["hero"] = json!(ENTRY);
    assert!(load(bad).is_err());
    let mut bad = old;
    append(&mut bad, GUARDS[2].0, "empty");
    assert!(
        load(bad).is_err(),
        "old F33 header cannot claim a F34 delta"
    );

    let mut r = aisle();
    let partial = save(&r);
    for (pos, cell) in [
        (WALL, "red_key"),
        (WALL, "empty"),
        (REWARDS[2], "yellow_key"),
        (GUARDS[0].0, "empty"),
    ] {
        let mut bad = partial.clone();
        append(&mut bad, pos, cell);
        assert!(load(bad).is_err(), "premature claim: {pos:?} {cell}");
    }
    finish_booths(&mut r, 3);
    let done = save(&r);
    assert!(load(done.clone()).is_ok());
    let mut bad = done.clone();
    bad["stats"]["attack"] = json!(105);
    assert!(
        load(bad).is_err(),
        "cannot defeat the Knight without piercing 105 defense"
    );
    for door in [loc(34, 4, 6), loc(34, 10, 4)] {
        let mut bad = done.clone();
        omit(&mut bad, door);
        bad["stats"]["yellow_keys"] = json!(1); // preserve net balance, not the paid booth
        assert!(load(bad).is_err());
    }
    let mut bad = done.clone();
    omit(&mut bad, GUARDS[1].0);
    assert!(
        load(bad).is_err(),
        "one surviving guard still seals all five keys"
    );
    let mut bad = done.clone();
    omit(&mut bad, REWARDS[2]); // reachable SE corner, but no corresponding inventory
    assert!(load(bad).is_err());
    let mut bad = done.clone();
    omit(&mut bad, REWARDS[3]); // NW corner is cut off by the still-pending near-side keys
    bad["stats"]["yellow_keys"] = json!(1);
    assert!(load(bad).is_err(), "balanced but unreachable pickup");
    let mut bad = done.clone();
    bad["hero"] = json!(loc(33, 1, 10));
    assert!(load(bad).is_err(), "cannot leave without collecting a key");
    let mut bad = done.clone();
    bad["stats"]["red_keys"] = json!(1);
    assert!(load(bad).is_err(), "visible key not yet collected");
    let mut bad = done;
    omit(&mut bad, WALL);
    assert!(
        load(bad).is_err(),
        "cannot omit the transformed central wall"
    );

    r.follow("L9"); // red key claimed by itself
    let mut bad = save(&r);
    assert_eq!((r.hero, r.stats.red_keys), (WALL, 1));
    assert!(load(bad.clone()).is_ok());
    // Restore the F14 key to its legitimate, revealed but uncollected state.
    // Numerically the red total balances, but F34 cannot fund F20's door.
    omit(&mut bad, loc(14, 0, 8));
    append(&mut bad, loc(14, 0, 8), "red_key");
    bad["stats"]["red_keys"] = json!(0);
    assert!(load(bad).is_err());
}

#[test]
fn the_f33_sword_is_not_a_toll_for_the_f34_stairs() {
    let mut r = load(floor32()).unwrap();
    r.follow("R L9");
    assert_eq!(r.hero, ENTRY);
    assert_ne!(r.stats.weapon, Some(crate::game::Weapon::KnightSword));
    assert!(matches!(
        r.tower.floor(33).get(crate::game::knight_vault::TRIGGER.at),
        Some(Tile::KnightVaultTrigger)
    ));
    restore(&mut r);
    assert!(matches!(r.step(Left),ActionResult::ChangedFloor {to} if to == loc(33,1,10)));
}

#[test]
fn stairs_are_optional_and_off_roster_ids_do_not_unlock_the_cache() {
    let mut r = load(entry_slot()).unwrap();
    let before = r.stats;
    r.step(Left);
    assert_eq!(r.hero, loc(33, 1, 10));
    r.step(Left);
    assert_eq!((r.hero, r.stats), (ENTRY, before));
    // The south stair is accessible without killing any booth guard.
    r.follow("D3 D L D2 R D3 R D R3");
    assert_eq!(r.hero, loc(34, 5, 1));
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor {to} if to == loc(35,5,1)));
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor {to} if to == loc(34,5,1)));
    assert!(
        GUARDS
            .iter()
            .all(|(g, _)| r.tower.floor(34).get(g.at).is_some())
    );
    restore(&mut r);

    // Pure encounter test: credit exact cell AND id, even if seven are gone.
    for (g, id) in GUARDS[1..].iter().rev() {
        assert_eq!(r.tower.defeat_enemy(*g, *id).0, None);
    }
    assert_eq!(r.tower.defeat_enemy(loc(34, 8, 1), 19).0, None);
    let (last, id) = GUARDS[0];
    assert_eq!(r.tower.defeat_enemy(last, 19).0, None);
    assert!(matches!(r.tower.floor(34).get(last.at),Some(Tile::Enemy(e)) if e.id==id));
    assert_eq!(
        r.tower.defeat_enemy(last, id).0,
        Some(GateOpening::KeyCache(REWARDS))
    );
    assert_eq!(r.tower.defeat_enemy(last, id).0, None);
}

#[cfg(feature = "dev-tools")]
#[test]
fn dev_phasing_cannot_fight_through_an_unpaid_booth_or_collect_the_sealed_key() {
    let mut r = aisle();
    let tools = TurnRules {
        invulnerable: true,
        no_clip: true,
    };
    let before = r.stats;
    assert!(matches!(
        r.step_with(Left, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::ConcealedRedKey
        }
    ));
    r.hero = loc(34, 3, 7); // F7 can enter ordinary masonry, even behind the booth
    for rules in [tools, TurnRules::STANDARD] {
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert_eq!(r.stats, before);
    }
    r.hero = loc(34, 4, 5);
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!(r.stats.yellow_keys + 1, before.yellow_keys);
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::Fought {
            opened_gate: None,
            ..
        }
    ));
    assert!(matches!(
        r.tower.floor(34).get(WALL.at),
        Some(Tile::Blocker(_))
    ));
}
