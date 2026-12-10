//! Ordinary controls from the previous release's Vampire victory, not a
//! hero teleported into a test room. No items, keys or stat buffs on F21–24.
use super::checkpoints::restore;
use super::*;
use crate::game::{
    LetterWall::{Hidden, Revealed},
    story::LETTER_GUIDE,
    story::StoryBeat::{ArchmageHint, LetterHint},
    tower::checkpoint::Checkpoint,
};
use serde_json::{Value, json};

pub(super) fn save(r: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&r.tower, r.hero, r.stats).unwrap()).unwrap()
}

pub(super) fn load(v: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(v)?.stage()?;
    Ok(Run { tower, hero, stats })
}

fn letters(r: &Run, state: crate::game::LetterWall) -> usize {
    r.tower
        .floor(23)
        .iter()
        .filter(|(_, t)| **t == Tile::LetterWall(state))
        .count()
}

pub(super) fn to_letters() -> Run {
    let mut r = super::vampire_chapter::at_floor21();
    let earned = r.stats;
    r.follow("D4");
    r.confirm(ArchmageHint).unwrap();
    r.follow("D6");
    assert_eq!(r.hero, loc(22, 5, 1));
    restore(&mut r);
    r.step(Up);
    assert!(matches!(r.step(Right), ActionResult::Bumped)); // two identical Env6 rows, one solid wall
    assert_eq!(r.hero, loc(22, 5, 2));
    r.follow("U3");
    assert_eq!((r.hero, r.stats), (loc(23, 0, 9), earned));
    assert_eq!((letters(&r, Hidden), letters(&r, Revealed)), (43, 0));
    r
}

pub(super) fn at_floor24() -> Run {
    let mut r = to_letters();
    let earned = r.stats;
    assert!(matches!(r.step(Right), ActionResult::RevealedWall { at } if at == [1,9].into()));
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    assert_eq!((r.hero, r.stats), (loc(23, 0, 9), earned));
    assert_eq!((letters(&r, Hidden), letters(&r, Revealed)), (42, 1));
    restore(&mut r);
    // Each wall is bumped from reachable ground. No warp, no-clip, or reveal-all event.
    r.follow("R D R D R D R D R D R D U R D U R D U R2 D R D U R D U R D U R U2 L U L U L2 D L D L D2 R L2 U L U L U L D U L U R3 D6 R L D R L D R L D R L2 U L U L U L U2 R U R U2 R10 D3 L2 D L2 U");
    assert_eq!((r.hero, r.stats), (loc(23, 7, 1), earned));
    assert_eq!((letters(&r, Hidden), letters(&r, Revealed)), (0, 43));
    assert!(r.confirm(LetterHint).is_none()); // no remote confirmation
    r.follow("R3");
    assert!(matches!(r.step(Down), ActionResult::Dialogue(LetterHint)));
    let before = save(&r);
    assert_eq!(r.confirm(LetterHint), Some(vec![LETTER_GUIDE]));
    assert!(r.confirm(LetterHint).is_none());
    assert_eq!(r.stats, earned);
    restore(&mut r);
    assert_eq!(r.tower.floor(23).get(LETTER_GUIDE.at), None);
    assert_eq!(
        load(before).unwrap().tower.floor(23).get(LETTER_GUIDE.at),
        Some(&Tile::Story(LetterHint))
    );
    r.follow("U9");
    assert_eq!((r.hero, r.stats), (loc(24, 1, 0), earned));
    restore(&mut r);
    r
}

#[test]
fn all_forty_three_strokes_solidify_in_place_and_survive_reloads() {
    let mut r = at_floor24();
    let earned = r.stats;
    r.follow("R4 U2");
    assert!(matches!(
        r.step(Up),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Red)
        }
    ));
    assert_eq!(r.hero, loc(24, 5, 2));
    r.follow("D2 R5 U10 L4"); // around the outside, not through the red gate
    assert!(matches!(
        r.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantPortal
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(24, 6, 10), earned));
    restore(&mut r);
    r.follow("R4 D10 L10");
    assert_eq!(r.hero, loc(23, 10, 9));
    r.follow("D4 L10 U5");
    assert_eq!((r.hero, r.stats), (loc(22, 5, 4), earned));
    assert_eq!((letters(&r, Hidden), letters(&r, Revealed)), (0, 43));
    r.follow("D4");
    assert_eq!((r.hero, r.stats), (loc(21, 5, 1), earned));
    restore(&mut r);
}

#[test]
fn neither_the_letters_nor_the_old_man_is_a_toll_for_the_stairs() {
    let mut r = to_letters();
    r.follow("D4 R10 U5");
    assert_eq!(r.hero, loc(24, 1, 0));
    assert_eq!(letters(&r, Hidden), 43);
    assert_eq!(
        r.tower.floor(23).get(LETTER_GUIDE.at),
        Some(&Tile::Story(LetterHint))
    );
    restore(&mut r);
    // A real key cannot pay an unimplemented story gate. This isolated input
    // check is intentionally NOT used to produce a normal-save route.
    r.stats.red_keys = 1;
    let before = r.stats;
    r.follow("R4 U3");
    assert_eq!((r.hero, r.stats), (loc(24, 5, 2), before));
    assert_eq!(
        r.tower.floor(24).get([5, 3].into()),
        Some(&Tile::Blocker(Blocker::SealedGate(DoorColor::Red)))
    );
}

pub(super) fn append(v: &mut Value, site: Location, val: &str) {
    let cells = v["cells"].as_array_mut().unwrap();
    cells.push(json!({"site":site, "value":val}));
    cells.sort_by_key(|c| serde_json::from_value::<Location>(c["site"].clone()).unwrap());
}

#[test]
fn checkpoints_prove_reveal_kind_reachability_and_old_floor_limits() {
    let mut r = to_letters();
    let mut old = save(&super::vampire_chapter::at_floor21());
    old["content"] = json!("tower-f01-f21-v1");
    assert!(load(old.clone()).is_ok());
    for hero in [loc(22, 5, 1), loc(23, 0, 9), loc(24, 1, 0)] {
        let mut forged = old.clone();
        forged["hero"] = json!(hero);
        assert!(load(forged).is_err());
    }
    append(&mut old, loc(23, 1, 9), "revealed_wall");
    assert!(load(old).is_err());
    let before = save(&r);
    for (site, val) in [
        (loc(22, 6, 2), "empty"),         // duplicate wall is not a secret door
        (loc(22, 6, 2), "revealed_wall"), // an ordinary wall is not a stroke
        (loc(23, 1, 9), "empty"),         // hidden walls never disappear
        (loc(23, 0, 9), "revealed_wall"), // no writing on empty ground
        (loc(23, 1, 9), "large_potion"),  // no loot hidden in the letter
        (LETTER_GUIDE, "revealed_wall"),
        (loc(24, 5, 3), "empty"), // no opening/spending on the sealed red gate
        (loc(24, 5, 10), "empty"), // no Princess event
    ] {
        let mut forged = before.clone();
        append(&mut forged, site, val);
        assert!(load(forged).is_err(), "accepted {site:?} {val}");
    }
    r.step(Right);
    let after = save(&r);
    for hero in [
        loc(23, 1, 9),
        loc(23, 1, 8),
        loc(24, 5, 3),
        loc(24, 5, 5),
        loc(24, 5, 10),
        loc(31, 1, 0),
    ] {
        let mut forged = after.clone();
        forged["hero"] = json!(hero);
        assert!(load(forged).is_err(), "accepted {hero:?}");
    }
    let mut early = save(&super::foothold::eastern_orc_route());
    append(&mut early, loc(23, 1, 9), "revealed_wall");
    assert!(
        load(early).is_err(),
        "can't reveal a letter before clearing the Vampire"
    );
}

#[test]
fn import_only_normalizes_the_exact_f22_pair_and_exact_source_letters_and_markers() {
    let map = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    let stats =
        data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json")).unwrap();
    let props = properties();
    let read = |id, rows: &[MapResourceInfo]| {
        read_floor(
            id,
            rows,
            &stats,
            &props,
            PrisonBreak::bundled().unwrap().ambush,
            CaptainChapter::bundled().unwrap().trap(),
            ThiefPassage::bundled().unwrap().thief,
        )
    };
    let at = |m: &MapResourceInfo| TilePos::from_origin_centered(m.point.x, m.point.y);
    for (id, pos) in [
        (22, [6, 2]),
        (22, [5, 5]),
        (23, [1, 9]),
        (23, [10, 0]),
        (24, [5, 3]),
        (24, [5, 10]),
        (25, [0, 0]),
        (25, [1, 1]),
        (25, [5, 1]),
        (25, [5, 2]),
        (25, [5, 5]),
        (26, [0, 0]),
        (26, [1, 1]),
        (26, [5, 1]),
        (26, [5, 2]),
        (26, [5, 3]),
        (26, [5, 4]),
        (26, [5, 5]),
        (27, [1, 1]),
        (27, [10, 0]),
        (27, [5, 10]),
        (28, [0, 0]),
        (28, [10, 0]),
        (28, [7, 7]),
        (29, [0, 0]),
        (29, [5, 0]),
        (29, [5, 8]),
        (29, [5, 9]),
        (30, [5, 0]),
        (30, [5, 7]),
        (30, [5, 10]),
        (31, [5, 10]),
        (31, [5, 0]),
        (31, [0, 0]),
        (31, [10, 10]),
        (32, [5, 1]),
        (32, [1, 2]),
        (32, [10, 10]),
        (32, [4, 0]),
        (32, [9, 1]),
        (33, [10, 10]),
        (33, [0, 10]),
        (33, [3, 8]),
        (33, [7, 9]),
        (33, [10, 8]),
        (33, [9, 6]),
        (33, [8, 6]),
        (33, [10, 6]),
        (33, [8, 4]),
        (33, [10, 4]),
        (33, [8, 1]),
        (33, [9, 1]),
        (34, [0, 10]),
        (34, [5, 0]),
        (34, [1, 5]),
        (34, [4, 7]),
        (34, [6, 3]),
        (34, [8, 4]),
        (34, [10, 6]),
        (2, [5, 9]),
        (2, [7, 9]),
        (2, [4, 0]),
        (2, [8, 6]),
        (35, [3, 2]),
        (35, [5, 8]),
        (35, [5, 5]),
        (35, [5, 0]),
        (35, [10, 10]),
        (43, [2, 5]),
        (43, [4, 4]),
        (43, [5, 5]),
        (43, [4, 5]),
        (43, [6, 6]),
        (43, [2, 3]),
        (43, [7, 1]),
        (43, [5, 2]),
        (43, [3, 0]),
        (43, [3, 1]),
        (43, [3, 2]),
        (43, [5, 1]),
        (43, [6, 3]),
        (43, [10, 6]),
        (43, [10, 2]),
        (43, [10, 4]),
        (43, [9, 3]),
        (43, [10, 0]),
        (43, [8, 4]),
        (43, [7, 4]),
        (43, [8, 2]),
        (39, [10, 10]),
        (39, [10, 0]),
        (39, [0, 0]),
        (39, [8, 9]),
        (39, [5, 1]),
        (39, [1, 3]),
        (39, [5, 7]),
        (39, [7, 8]),
        (39, [9, 7]),
        (38, [0, 10]),
        (38, [10, 10]),
        (38, [1, 5]),
        (38, [1, 2]),
        (38, [1, 4]),
        (38, [3, 5]),
        (38, [2, 7]),
        (38, [4, 9]),
        (38, [2, 10]),
        (38, [3, 6]),
        (37, [0, 10]),
        (37, [10, 0]),
        (37, [0, 0]),
        (37, [0, 5]),
        (37, [10, 10]),
        (37, [0, 8]),
        (37, [2, 10]),
        (37, [4, 6]),
        (37, [5, 3]), // two identical source walls, not one or three
        (37, [9, 3]),
        (37, [1, 5]), // missing or displaced perimeter wall
        (37, [10, 8]),
        (36, [10, 10]),
        (36, [10, 0]),
        (36, [0, 10]),
        (36, [4, 0]),
        (36, [0, 0]),
        (36, [5, 9]),
        (36, [5, 6]),
        (36, [10, 4]),
        (35, [4, 6]),
        (35, [1, 4]),
    ] {
        let mut rows: Vec<_> = map.iter().copied().filter(|r| r.level == id).collect();
        rows.reverse(); // source order does not matter
        assert!(read(id, &rows).is_ok());
        let i = rows.iter().position(|r| at(r) == pos.into()).unwrap();
        let mut broken = rows.clone();
        broken.remove(i);
        assert!(read(id, &broken).is_err(), "lost {id}/{pos:?}");
        let mut broken = rows.clone();
        broken.push(rows[i]);
        assert!(read(id, &broken).is_err(), "extra {id}/{pos:?}");
        let mut broken = rows.clone();
        broken[i].kind = ResourceKind::Environment;
        broken[i].id = 12;
        assert!(read(id, &broken).is_err(), "replaced {id}/{pos:?}");
        let mut broken = rows.clone();
        broken[i].point.x += 0.15;
        assert!(read(id, &broken).is_err(), "off-grid {id}/{pos:?}");
    }
    // Move one stroke without changing the total count (still 43).
    let mut rows: Vec<_> = map.iter().copied().filter(|r| r.level == 23).collect();
    let i = rows.iter().position(|r| at(r) == [1, 9].into()).unwrap();
    rows[i].point.x += 1.0;
    assert!(read(23, &rows).is_err());
    for floor in 22..=39 {
        let mut rows: Vec<_> = map.iter().copied().filter(|r| r.level == floor).collect();
        let i = rows
            .iter()
            .position(|m| m.kind == ResourceKind::Actor && m.id == 1)
            .unwrap();
        rows[i].point.x += 1.;
        assert!(read(floor, &rows).is_err(), "invalid landing on {floor}");
    }
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_does_not_complete_letters_charge_the_red_gate_or_activate_an_exit() {
    let tools = TurnRules {
        no_clip: true,
        invulnerable: true,
    };
    let mut r = to_letters();
    assert!(matches!(
        r.step_with(Right, tools),
        ActionResult::Moved { .. }
    ));
    assert_eq!(r.hero, loc(23, 1, 9));
    assert_eq!(letters(&r, Hidden), 43);
    r.step_with(Left, tools);
    r.follow("D4 R10 U5");
    assert_eq!(r.hero, loc(24, 1, 0));
    r.stats.red_keys = 1;
    let before = r.stats;
    r.follow("R4 U2");
    assert!(matches!(
        r.step_with(Up, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::SealedGate(DoorColor::Red)
        }
    ));
    r.follow("D2 R5 U10 L4");
    assert!(matches!(
        r.step_with(Left, tools),
        ActionResult::BlockedBy {
            blocker: Blocker::DormantPortal
        }
    ));
    assert_eq!((r.hero, r.stats), (loc(24, 6, 10), before));
    let mut early = Run::new();
    early.hero = loc(21, 5, 1);
    assert!(matches!(
        early.step_with(Down, tools),
        ActionResult::UnlinkedStair { .. }
    ));
}
