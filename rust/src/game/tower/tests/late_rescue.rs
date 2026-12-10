//! Play both halves from the previous release, including the long walk down
//! for an actual blue key and HP. The encounter awards neither.
use super::checkpoints::restore;
use super::guard_cache::floor34_slot;
use super::upper_corridors::{append, load, save};
use super::*;
use crate::game::{
    CombatOutcome,
    late_thief::*,
    story::StoryBeat::{DragonFarewell, JailedAgain},
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn tile(r: &Run, s: Location) -> Option<Tile> {
    r.tower.floor(s.floor).get(s.at).copied()
}
fn doors(r: &Run, closed: bool) {
    for s in DOORS {
        assert_eq!(
            tile(r, s),
            closed.then_some(Tile::Blocker(Blocker::IronDoor))
        );
    }
}
fn stats(r: &Run) -> (i32, i32, i32, i32, u32, u32, u32) {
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
fn omit(v: &mut Value, site: Location) {
    v["cells"]
        .as_array_mut()
        .unwrap()
        .retain(|d| d["site"] != json!(site));
}

// Climb/descend at most one floor per leg; detect any stale direction list.
const DOWN: [&str; 32] = [
    "L3 U L U8 L",
    "R9",
    "L U L4 D10 L",
    "U9",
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
    "D9",
    "U2 L4 U L U6",
    "R U R4",
    "L D6 R D3",
    "U9",
    "R U R2 D R2 D3 L2 D6 L3",
    "U2 R3 D3 R2",
    "L9",
    "R9",
    "U L5 D2",
    "L D L2 U3 L2 D3",
    "R D R5 U7 L U3",
    "L U L4",
    "D4 R10 D5",
    "U4 L10 U5",
    "D R2 U2 R3 D10 L5",
    "U4 R U5 D L R2 L D5 R9 D4",
    "L2 U6 L3 U3 L U R D10 L4",
];
const UP: [&str; 32] = [
    "R3 U6 R3 D6 R3",
    "U3 L10 D4",
    "R4 U10 L2 D2 L3 U2",
    "D4 R5 D2 R5 D3",
    "U4 L10 U5",
    "R U R4",
    "D3 R D6 L6",
    "U2 R2 D3 R3",
    "U R5 D2",
    "L9",
    "R9",
    "L2 U2 L3 D3",
    "R D R2 U7 R2 U3 L5",
    "D9",
    "U R U2 L U7 R",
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
    "L9",
    "D8 R D R2 D R",
];
pub(super) fn go_down(r: &mut Run) {
    for (i, leg) in DOWN.iter().enumerate() {
        r.follow(leg);
        assert_eq!(r.hero.floor, 33 - i as i32, "descending via {leg}");
    }
    assert_eq!(
        (r.hero, stats(r)),
        (loc(2, 0, 1), (1524, 130, 141, 1842, 3, 1, 1))
    );
}
fn go_up(r: &mut Run) {
    r.follow("R4 U10 L5 D L D9");
    climb_from_three(r);
}
fn climb_from_three(r: &mut Run) {
    assert_eq!(r.hero, loc(3, 1, 0));
    for (i, leg) in UP.iter().enumerate() {
        r.follow(leg);
        assert_eq!(r.hero.floor, 4 + i as i32, "ascending via {leg}");
    }
    assert_eq!(r.hero, ENTRY);
}
fn visit(r: &mut Run) {
    let earned = r.stats;
    assert!(matches!(r.step(Down),ActionResult::ChangedFloor{to} if to==ENTRY));
    assert_eq!(r.stats, earned);
    assert_eq!(tile(r, JAIL), Some(Tile::Story(JailedAgain)));
    assert_eq!(tile(r, FRIEND), None);
    assert_eq!(tile(r, WALL), Some(Tile::Blocker(Blocker::ThiefWall)));
}
pub(super) fn guards(r: &mut Run) {
    r.follow("U8 R U R4");
    assert_eq!(r.hero, loc(2, 5, 10));
    assert_eq!(r.stats.blue_keys, 0);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 156,
                gold_gained: 100
            },
            opened_gate: None,
            ..
        }
    ));
    doors(r, true);
    restore(r);
    r.follow("R");
    assert!(
        matches!(r.step(Right),ActionResult::Fought{outcome:CombatOutcome::PlayerWins{hp_lost:156,gold_gained:100},opened_gate:Some(GateOpening::Prison(s)),..} if s==DOORS)
    );
    doors(r, false);
    assert_eq!(stats(r), (1212, 130, 141, 2042, 3, 0, 1));
    restore(r);
}
fn pen(r: &mut Run) {
    r.follow("L D9 R2");
    assert_eq!(r.hero, loc(2, 8, 0));
}
fn rescued_slot() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let old = floor34_slot();
        let mut r = load(old.clone()).unwrap();
        let mut modern = old;
        modern["content"] = json!(checkpoint::CONTENT);
        assert_eq!(save(&r), modern);
        visit(&mut r);
        restore(&mut r);
        r.follow("U L");
        assert!(matches!(
            r.step(Left),
            ActionResult::BlockedBy {
                blocker: Blocker::ThiefWall
            }
        ));
        r.follow("R U");
        let earned = r.stats;
        let bestiary =
            data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json"))
                .unwrap();
        let dragon = EnemyTile {
            id: 23,
            stats: bestiary[&23],
        };
        assert_eq!((dragon.stats.health, dragon.stats.defense), (1500, 250));
        assert!(matches!(
            crate::game::resolve_combat(&r.stats, &dragon, TurnRules::STANDARD),
            CombatOutcome::Impossible
        ));
        assert!(matches!(
            r.step(Up),
            ActionResult::Fought {
                outcome: CombatOutcome::Impossible,
                ..
            }
        ));
        assert_eq!((r.hero, r.stats), (loc(35, 5, 3), earned));
        r.follow("D3");
        assert_eq!(r.hero, loc(34, 5, 1));
        assert!(r.confirm(JailedAgain).is_none());
        go_down(&mut r);
        guards(&mut r);
        pen(&mut r);
        let earned = (r.hero, r.stats);
        assert!(matches!(r.step(Right), ActionResult::Dialogue(JailedAgain)));
        assert_eq!(tile(&r, JAIL), Some(Tile::Story(JailedAgain)));
        assert_eq!(r.confirm(JailedAgain), Some(vec![JAIL, FRIEND]));
        assert_eq!((r.hero, r.stats), earned, "rescue does not warp or pay");
        assert!(r.confirm(JailedAgain).is_none());
        r.follow("L U3 R3");
        assert!(matches!(
            r.step(Up),
            ActionResult::Dialogue(StoryBeat::CaptiveBoon)
        ));
        r.follow("L3 U3 R3");
        assert!(matches!(
            r.step(Up),
            ActionResult::Dialogue(StoryBeat::CaptiveGold)
        ));
        r.follow("L3 D6 R");
        assert_eq!(
            (r.hero, r.stats),
            earned,
            "other prisoners grant no automatic rewards"
        );
        assert_eq!(tile(&r, JAIL), None);
        assert_eq!(tile(&r, FRIEND), Some(Tile::Story(DragonFarewell)));
        assert_eq!(tile(&r, WALL), Some(Tile::Blocker(Blocker::ThiefWall)));
        restore(&mut r);
        save(&r)
    })
    .clone()
}

/// Ordinary pre-farewell run at the previous release's northeast stair.
pub(super) fn floor35_slot() -> Value {
    static SLOT: OnceLock<Value> = OnceLock::new();
    SLOT.get_or_init(|| {
        let mut r = load(rescued_slot()).unwrap();
        r.follow("L5 U L D");
        assert_eq!(
            (r.hero, stats(&r)),
            (loc(2, 2, 0), (2712, 130, 141, 2042, 3, 0, 1))
        );
        restore(&mut r);
        go_up(&mut r);
        assert_eq!(tile(&r, WALL), None, "wall clears on arrival, not dialogue");
        assert_eq!(tile(&r, FRIEND), Some(Tile::Story(DragonFarewell)));
        restore(&mut r);
        let earned = r.stats;
        let secret_count = |r: &Run| {
            r.tower
                .floor(35)
                .iter()
                .filter(|(_, t)| **t == Tile::SecretDoor)
                .count()
        };
        assert_eq!(secret_count(&r), 17);
        r.follow("U L2");
        assert_eq!(r.hero, WALL);
        assert!(matches!(r.step(Left),ActionResult::RevealedPassage{at} if at==[2,2].into()));
        assert_eq!(r.hero, WALL);
        restore(&mut r);
        r.follow("L D4 L4 U18 R7 U R5");
        assert_eq!((r.hero, r.stats), (loc(35, 9, 10), earned));
        assert_eq!(secret_count(&r), 0);
        let mut old = save(&r);
        old["content"] = json!("tower-f01-f35-v1");
        old
    })
    .clone()
}

#[test]
fn a_real_round_trip_opens_the_seventeen_loose_stones_before_the_optional_farewell() {
    let mut r = load(floor35_slot()).unwrap();
    let earned = r.stats;
    restore(&mut r);
    r.follow("L5 D L4 D9 R2 U2 R3 D");
    assert_eq!(r.hero, ENTRY);
    assert!(matches!(
        r.step(Left),
        ActionResult::Dialogue(DragonFarewell)
    ));
    assert_eq!(r.confirm(DragonFarewell), Some(vec![FRIEND]));
    assert_eq!((r.hero, r.stats), (ENTRY, earned));
    assert!(r.confirm(DragonFarewell).is_none());
    r.follow("D D");
    assert_eq!((r.hero, r.stats), (ENTRY, earned));
    assert!(tile(&r, JAIL).is_none() && tile(&r, FRIEND).is_none() && tile(&r, WALL).is_none());
    restore(&mut r);
}

#[test]
fn gates_can_be_precleared_and_old_inert_doors_migrate_only_after_validating_the_old_board() {
    let mut r = load(floor34_slot()).unwrap();
    go_down(&mut r); // Never entered F35. Early tunnel is open but the late cell is vacant.
    assert_eq!(tile(&r, JAIL), None);
    r.follow("U8 R U R4");
    r.step(Down);
    let mut partial = save(&r);
    partial["content"] = json!("tower-f01-f34-v1");
    let mut r = load(partial).unwrap();
    doors(&r, true);
    r.follow("R2");
    doors(&r, false);
    assert_eq!(tile(&r, JAIL), None);
    let mut old = save(&r);
    old["content"] = json!("tower-f01-f34-v1");
    assert!(
        load(old.clone()).is_err(),
        "old wire cannot claim doors already open"
    );
    for s in DOORS {
        omit(&mut old, s);
    }
    let mut fake = old.clone();
    fake["hero"] = json!(JAIL);
    assert!(
        load(fake).is_err(),
        "validate an old hero before opening the cell on migration"
    );
    let mut fake = old.clone();
    append(&mut fake, loc(2, 2, 0), "empty");
    assert!(
        load(fake).is_err(),
        "old hero couldn't collect west cell potions"
    );
    let earned = r.stats;
    let mut r = load(old).unwrap();
    assert_eq!(r.stats, earned);
    doors(&r, false);
    pen(&mut r);
    assert!(matches!(r.step(Right), ActionResult::Moved { .. })); // no late actor yet
    restore(&mut r); // Modern pre-clear can stand here without prematurely spawning a thief.
    r.follow("L6 U L D");
    assert_eq!(r.hero, loc(2, 2, 0));
    go_up(&mut r);
    assert_eq!(tile(&r, JAIL), Some(Tile::Story(JailedAgain)));
    doors(&r, false);
    assert_eq!(tile(&r, WALL), Some(Tile::Blocker(Blocker::ThiefWall)));
    restore(&mut r);
}

#[test]
fn rejects_a_thief_before_arrival_contradictory_stages_unpaid_cells_and_fake_dragon_rewards() {
    let old = floor34_slot();
    let mut fake = old.clone();
    append(&mut fake, JAIL, "jailed_again");
    assert!(load(fake).is_err()); // only a lower-floor delta, but old-header access is still forbidden
    let mut fake = save(&Run::new());
    append(&mut fake, BLUE, "empty");
    assert!(
        load(fake).is_err(),
        "unfunded prison entrance even before the first guard"
    );
    let mut fake = save(&Run::new());
    append(&mut fake, JAIL, "jailed_again");
    assert!(load(fake).is_err(), "must actually reach F35");
    let mut r = load(old).unwrap();
    visit(&mut r);
    let waiting = save(&r);
    let mut fake = waiting.clone();
    omit(&mut fake, JAIL);
    assert!(load(fake).is_err(), "no escape from first-arrival spawn");
    for (site, cell) in [
        (WALL, "empty"),
        (FRIEND, "dragon_farewell"),
        (DOORS[1], "empty"),
        (DRAGON, "empty"),
        (loc(35, 4, 6), "empty"),
        (loc(35, 5, 8), "empty"),
        (loc(35, 0, 0), "empty"),
    ] {
        let mut fake = waiting.clone();
        append(&mut fake, site, cell);
        assert!(load(fake).is_err(), "{site:?}");
    }
    for hero in [
        loc(35, 4, 6),
        loc(35, 5, 7),
        loc(35, 9, 10),
        JAIL,
        loc(2, 10, 0),
    ] {
        let mut fake = waiting.clone();
        fake["hero"] = json!(hero);
        assert!(load(fake).is_err(), "{hero:?}");
    }
    let rescue = rescued_slot();
    for s in [GUARDS[1], BLUE, DOORS[3]] {
        let mut fake = rescue.clone();
        omit(&mut fake, s);
        assert!(load(fake).is_err(), "{s:?}");
    }
    let mut fake = rescue.clone();
    fake["stats"]["blue_keys"] = json!(1);
    assert!(load(fake).is_err(), "no free/spent blue key replay");
    let mut fake = rescue.clone();
    fake["hero"] = json!(ENTRY);
    assert!(load(fake).is_err(), "rescued but undug on F35");
    let mut fake = rescue.clone();
    append(&mut fake, JAIL, "jailed_again");
    assert!(load(fake).is_err(), "same thief on two floors");
    let mut fake = rescue;
    fake["stats"]["attack"] = json!(110);
    assert!(load(fake).is_err(), "guards not penetrable");
}

#[test]
fn a_prepaid_blue_door_costs_nothing_on_the_rescue_trip_and_guard_order_is_free() {
    let mut r = load(floor34_slot()).unwrap();
    go_down(&mut r); // bank the paid blue entrance a whole climb before the late quest begins
    r.follow("U8 R U R");
    assert_eq!((r.hero, r.stats.blue_keys), (BLUE, 0));
    restore(&mut r);
    r.follow("L D L D9");
    climb_from_three(&mut r);
    assert_eq!(tile(&r, JAIL), Some(Tile::Story(JailedAgain)));
    let earned = r.stats;
    r.step(Down);
    for leg in DOWN {
        r.follow(leg);
    }
    assert_eq!(
        (r.hero, r.stats),
        (loc(2, 0, 1), earned),
        "first trip already collected the supplies"
    );
    r.follow("U8 R U R6");
    assert_eq!((r.hero, r.stats.blue_keys), (loc(2, 7, 10), 0));
    assert_eq!(r.tower.defeat_enemy(GUARDS[0], 20).0, None);
    assert!(matches!(
        r.step(Down),
        ActionResult::Fought {
            opened_gate: None,
            ..
        }
    ));
    doors(&r, true);
    r.step(Left);
    assert!(
        matches!(r.step(Left),ActionResult::Fought{opened_gate:Some(GateOpening::Prison(s)),..} if s==DOORS)
    );
    doors(&r, false);
    assert_eq!(r.tower.defeat_enemy(GUARDS[0], 21).0, None);
    assert_eq!(
        (r.stats.gold, r.stats.health, r.stats.blue_keys),
        (2042, 1212, 0)
    );
    r.follow("R D9 R2");
    assert!(matches!(r.step(Right), ActionResult::Dialogue(JailedAgain)));
    assert!(r.confirm(JailedAgain).is_some());
    restore(&mut r);
}

#[cfg(feature = "dev-tools")]
#[test]
fn developer_controls_cannot_free_the_actor_through_a_wall_or_claim_covered_dragon_loot() {
    let tools = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let mut r = load(floor34_slot()).unwrap();
    visit(&mut r);
    r.follow("U L");
    assert!(matches!(
        r.step_with(Left, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::ThiefWall
        }
    ));
    r.follow("R U");
    for (x, from, dir) in [
        (4, 3, Up),
        (5, 3, Up),
        (6, 3, Up),
        (4, 7, Down),
        (5, 7, Down),
        (6, 7, Down),
    ] {
        r.hero = loc(35, x, from);
        let earned = (r.hero, r.stats);
        let result = r.step_with(dir, tools);
        assert!(match from {
            3 => matches!(
                result,
                ActionResult::Fought {
                    outcome: CombatOutcome::Impossible,
                    ..
                }
            ),
            _ => matches!(
                result,
                ActionResult::BlockedBy {
                    blocker: Blocker::DragonBody
                }
            ),
        });
        assert_eq!((r.hero, r.stats), earned);
    }
    r.hero = loc(35, 5, 7);
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::DragonSeal
        }
    ));
    r.hero = loc(2, 7, 0);
    assert!(matches!(
        r.step_with(Right, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::IronDoor
        }
    ));
    r.hero = loc(2, 9, 1);
    assert!(r.confirm(JailedAgain).is_none());
    assert_eq!(tile(&r, JAIL), Some(Tile::Story(JailedAgain)));
    assert_eq!(tile(&r, FRIEND), None);
}
