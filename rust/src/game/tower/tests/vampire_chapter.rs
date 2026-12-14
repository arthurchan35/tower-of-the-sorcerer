//! Reproduce the authentic red-key/Cross route, the east-wing resupply and the
//! eleven gifts observed in a native playthrough. Only the random draws are
//! replayed; combat, payment, pickups, projections and travel use the game code.
use super::*;
use crate::game::{
    CombatOutcome,
    VampireVictoryCue::{Disbelief, Warning},
    jar,
    story::StoryBeat::{ArchmageHint, VampireIntro, VampireVictory},
    tower::checkpoint::Checkpoint,
};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn save(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}
fn load(v: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(v)?.stage()?;
    Ok(Run { tower, hero, stats })
}
fn resume(run: &mut Run) {
    let before = save(run);
    *run = load(before.clone()).unwrap();
    assert_eq!(
        save(run),
        before,
        "restart must not mint a key, boss, reward or hint"
    );
}
fn tile(run: &Run, s: Location) -> Option<Tile> {
    run.tower.floor(s.floor).get(s.at).copied()
}
fn weak() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(SLOT.get_or_init(|| {
        let mut r = super::red_cache::after_red_cache();
        r.follow("D R D R4 U2 L U L4 U2 L U2 R L2 U3 D3 R4 U3 D3 L3 D2 R D2 R4 D R D2 L4 U L D R D R4 U4 L U3 R");
        assert_eq!(r.hero, loc(20, 10, 7));
        r.follow("L D3 R D4 L4 U L");
        assert_eq!((r.hero,r.stats.health,r.stats.attack,r.stats.defense,r.stats.gold,r.stats.red_keys,r.stats.has_cross),
                  (vampire::MOUTH,977,70,61,945,1,true));
        save(&r)
    }).clone()).unwrap()
}
fn prepared() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = weak();
            r.follow(super::fire_jar::FROM_F20);
            assert_eq!(r.hero, loc(12, 5, 1));
            // Every amount was observed in the native game. A representative
            // category value reproduces the same gift without a random test.
            for (category, amount) in [
                (0, 319),
                (61, 4),
                (61, 9),
                (0, 135),
                (61, 18),
                (0, 223),
                (61, 4),
                (0, 317),
                (61, 14),
                (61, 16),
                (31, 5),
            ] {
                assert!(matches!(
                    r.step(Up),
                    ActionResult::Dialogue(StoryBeat::FireJarOffer)
                ));
                jar::replay_fire(&mut r.stats, category, amount);
            }
            r.follow(super::fire_jar::BACK_TO_F20);
            assert_eq!(
                (
                    r.hero,
                    r.stats.health,
                    r.stats.attack,
                    r.stats.defense,
                    r.stats.gold,
                    r.stats.red_keys
                ),
                (vampire::MOUTH, 1971, 75, 126, 395, 1)
            );
            save(&r)
        })
        .clone(),
    )
    .unwrap()
}
fn fight_ready() -> Run {
    let mut r = prepared();
    assert!(matches!(
        r.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.red_keys), (vampire::DOOR, 0));
    resume(&mut r);
    let before = r.stats;
    assert!(matches!(r.step(Up), ActionResult::VampireFormation));
    assert_eq!(
        vampire::tick(&mut r.tower, std::time::Duration::MAX)
            .unwrap()
            .len(),
        11
    );
    assert_eq!((r.hero, r.stats), (vampire::TRIGGER, before));
    for x in 4..=6 {
        for y in 4..=6 {
            if (x, y) != (5, 5) {
                assert_eq!(tile(&r, loc(20, x, y)), None);
            }
        }
    }
    assert!(
        matches!(tile(&r,vampire::BOSS),Some(Tile::Enemy(e)) if e.id==16 && e.stats.health==444 && e.stats.attack==199 && e.stats.defense==66 && e.stats.gold==144)
    );
    assert!(matches!(
        r.step(Right),
        ActionResult::Dialogue(VampireIntro)
    ));
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert!(r.confirm(VampireVictory(Disbelief)).is_none());
    assert!(r.confirm(VampireIntro).is_some());
    assert!(r.confirm(VampireIntro).is_none());
    resume(&mut r);
    r
}
fn victory() -> Run {
    let mut r = fight_ready();
    for s in [vampire::DOOR, vampire::UPPER] {
        assert_eq!(tile(&r, s), Some(Tile::Blocker(Blocker::MagicDoor)));
    }
    assert!(matches!(
        r.step(Down),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert!(matches!(r.step(Up), ActionResult::Moved { .. }));
    assert!(matches!(
        r.step(Up),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 1752,
                gold_gained: 144
            },
            dialogue: Some(VampireVictory(Disbelief)),
            ..
        }
    ));
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (vampire::BOSS, 219, 539)
    );
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert_eq!(tile(&r, loc(20, 3, 4)), None);
    assert!(r.tower.landing(vampire::EXIT).is_none());
    assert!(matches!(
        r.step(Up),
        ActionResult::Dialogue(VampireVictory(Disbelief))
    ));
    let stats = r.stats;
    assert!(r.confirm(VampireVictory(Warning)).is_none());
    assert_eq!(r.confirm(VampireVictory(Disbelief)).unwrap(), vec![]);
    assert!(r.confirm(VampireVictory(Disbelief)).is_none());
    assert!(matches!(
        r.step(Down),
        ActionResult::Dialogue(VampireVictory(Warning))
    ));
    assert_eq!(r.hero, vampire::BOSS);
    assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
    assert!(r.tower.landing(vampire::EXIT).is_none());
    assert_eq!(r.stats, stats);
    assert_eq!(r.confirm(VampireVictory(Warning)).unwrap().len(), 14);
    assert!(r.confirm(VampireVictory(Warning)).is_none());
    assert_eq!(r.stats, stats);
    resume(&mut r);
    r
}

#[test]
fn preflight_before_payment_and_again_before_trap_never_strands_a_weak_hero() {
    let mut r = weak();
    let same = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::VampireRefused {
            hp_needed: Some(6614)
        }
    ));
    assert_eq!(save(&r), same);
    r.stats.attack = 66;
    assert!(matches!(
        r.step(Up),
        ActionResult::VampireRefused { hp_needed: None }
    ));
    assert_eq!((r.hero, r.stats.red_keys), (vampire::MOUTH, 1));
    let mut r = prepared();
    r.stats.red_keys = 0;
    assert!(matches!(
        r.step(Up),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    let mut r = prepared();
    r.step(Up);
    r.step(Down); // A paid door stays open even if a subsequent fight leaves the hero weaker.
    r.stats.health = 1;
    resume(&mut r);
    r.step(Up);
    let same = save(&r);
    assert!(matches!(
        r.step(Up),
        ActionResult::VampireRefused {
            hp_needed: Some(1752)
        }
    ));
    assert_eq!(save(&r), same);
    r.step(Down);
    assert_eq!(r.hero, vampire::MOUTH);
}

fn collect_spoils_and_exit(r: &mut Run) {
    r.follow("D2 L R2"); // include collected trigger-cell potion and collected baseline-empty rewards.
    resume(r);
    r.follow("L3 U3 R4 D2 U3 L3 R U3");
    assert_eq!(
        (
            r.hero,
            r.stats.health,
            r.stats.attack,
            r.stats.defense,
            r.stats.gold,
            r.stats.yellow_keys
        ),
        (loc(21, 5, 9), 1719, 84, 135, 539, 3)
    );
}

pub(super) fn at_floor21() -> Run {
    static SLOT: OnceLock<Value> = OnceLock::new();
    load(
        SLOT.get_or_init(|| {
            let mut r = victory();
            collect_spoils_and_exit(&mut r);
            let mut v = save(&r);
            v["content"] = json!("tower-f01-f21-v1");
            v
        })
        .clone(),
    )
    .unwrap()
}

#[test]
fn authentic_victory_places_twelve_individual_one_time_prizes_and_a_reversible_exit() {
    let mut r = victory();
    for x in 4..=6 {
        assert_eq!(
            tile(&r, loc(20, x, 3)),
            Some(Tile::Item(ItemKind::LARGE_POTION))
        );
        assert_eq!(
            tile(&r, loc(20, x, 7)),
            Some(Tile::Item(ItemKind::YellowKey))
        );
    }
    for y in 4..=6 {
        assert_eq!(tile(&r, loc(20, 3, y)), Some(Tile::Item(ItemKind::RED_GEM)));
        assert_eq!(
            tile(&r, loc(20, 7, y)),
            Some(Tile::Item(ItemKind::BLUE_GEM))
        );
    }
    for s in [vampire::UPPER, vampire::DOOR] {
        assert_eq!(tile(&r, s), None);
    }
    collect_spoils_and_exit(&mut r);
    let earned = r.stats;
    resume(&mut r);
    r.follow("D3");
    assert!(matches!(r.step(Down), ActionResult::Dialogue(ArchmageHint)));
    assert_eq!(r.confirm(ArchmageHint), Some(vec![vampire::HINT]));
    assert!(r.confirm(ArchmageHint).is_none());
    r.follow("D5");
    assert!(matches!(
        r.step(Down),
        ActionResult::ChangedFloor { to } if to == loc(22, 5, 1)
    ));
    assert!(matches!(r.step(Down), ActionResult::ChangedFloor { to } if to == loc(21, 5, 1)));
    resume(&mut r);
    r.follow("U9");
    assert_eq!((r.hero, r.stats), (loc(20, 5, 9), earned));
    r.follow("D6");
    assert_eq!((r.hero, r.stats), (loc(20, 5, 3), earned));
    assert!(r.confirm(VampireIntro).is_none());
}

fn change(s: &mut Value, site: Location, value: Option<Value>) {
    let cells = s["cells"].as_array_mut().unwrap();
    cells.retain(|c| c["site"] != json!(site));
    if let Some(value) = value {
        cells.push(json!({"site":site,"value":value}));
    }
    cells.sort_by_key(|c| serde_json::from_value::<Location>(c["site"].clone()).unwrap());
}

#[test]
fn legacy_and_corrupt_slots_cannot_forge_a_chapter_or_escape_the_arena() {
    for version in ["tower-f01-f20-v1", "tower-f01-f20-v2", "tower-f01-f20-v3"] {
        let mut v = save(&prepared());
        v["content"] = json!(version);
        for phase in ["dormant", "unlocked", "active", "complete"] {
            v["vampire"] = json!(phase);
            assert!(load(v.clone()).is_err());
        }
    }
    let mut prev = save(&prepared());
    prev["content"] = json!("tower-f01-f20-v3");
    assert_eq!(
        load(prev.clone()).unwrap().tower.vampire,
        vampire::Phase::Dormant
    );
    change(&mut prev, vampire::DOOR, Some(json!("empty")));
    assert!(load(prev).is_err());
    let active = save(&fight_ready());
    let mut old_active = active.clone();
    old_active["content"] = json!("tower-f01-f21-v1");
    assert_eq!(save(&load(old_active).unwrap()), active);
    for s in [vampire::MOUTH, loc(19, 5, 1), loc(21, 5, 9), vampire::BOSS] {
        let mut v = active.clone();
        v["hero"] = json!(s);
        assert!(load(v).is_err(), "hero {s:?}");
    }
    for (field, value) in [
        ("health", 1),
        ("health", -2147483648),
        ("attack", 66),
        ("defense", -2147483648),
        ("red_keys", 1),
    ] {
        let mut v = active.clone();
        v["stats"][field] = json!(value);
        assert!(load(v).is_err(), "{field}");
    }
    for (site, value) in [
        (vampire::BOSS, None),
        (vampire::BOSS, Some(json!({"enemy":10}))),
        (vampire::DOOR, Some(json!("empty"))),
        (vampire::UPPER, Some(json!("empty"))),
        (loc(20, 4, 4), None),
        (loc(20, 4, 3), Some(json!("large_potion"))),
        (loc(14, 0, 8), Some(json!("red_key"))),
    ] {
        let mut v = active.clone();
        change(&mut v, site, value);
        assert!(load(v).is_err(), "forgery {site:?}");
    }
    for tag in ["dormant", "unlocked", "intro", "victory", "complete"] {
        let mut v = active.clone();
        v["vampire"] = json!(tag);
        assert!(load(v).is_err(), "{tag}");
    }
    let finished = save(&victory());
    for (site, value) in [
        (vampire::TRIGGER, Some(json!("yellow_key"))),
        (loc(20, 8, 6), Some(json!("red_gem"))),
        (vampire::DOOR, Some(json!("magic_door"))),
        (vampire::BOSS, Some(json!({"enemy":16}))),
    ] {
        let mut v = finished.clone();
        change(&mut v, site, value);
        assert!(load(v).is_err(), "forgery {site:?}");
    }
}

#[cfg(feature = "dev-tools")]
const INVULNERABLE: TurnRules = TurnRules {
    invulnerable: true,
    ..TurnRules::STANDARD
};

#[cfg(feature = "dev-tools")]
const NO_CLIP: TurnRules = TurnRules {
    no_clip: true,
    ..TurnRules::STANDARD
};

#[cfg(feature = "dev-tools")]
#[test]
fn invulnerability_cannot_spend_the_key_or_spring_a_normally_lethal_trap() {
    let mut r = weak();
    let original = save(&r);
    assert!(matches!(
        r.step_with(Up, INVULNERABLE),
        ActionResult::VampireRefused {
            hp_needed: Some(6614)
        }
    ));
    assert_eq!(save(&r), original);
    r.stats.attack = 66;
    assert!(matches!(
        r.step_with(Up, INVULNERABLE),
        ActionResult::VampireRefused { hp_needed: None }
    ));

    let mut r = prepared();
    assert!(matches!(
        r.step_with(Up, INVULNERABLE),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    r.step(Down); // Backtrack as a paid hero, who may legitimately return with less HP.
    r.stats.health = 1752; // Equality is lethal: the win must leave at least 1 HP.
    r.step(Up);
    let original = save(&r);
    assert!(matches!(
        r.step_with(Up, INVULNERABLE),
        ActionResult::VampireRefused { hp_needed: Some(1) }
    ));
    assert_eq!(save(&r), original);

    r.stats.health += 1;
    assert!(matches!(
        r.step_with(Up, INVULNERABLE),
        ActionResult::VampireFormation
    ));
    vampire::tick(&mut r.tower, std::time::Duration::MAX).unwrap();
    r.confirm(VampireIntro).unwrap();
    resume(&mut r); // Active dev runs still pass the normal checkpoint proof.
    r.step(Up);
    assert!(matches!(
        r.step(Up), // F6 switched off before approaching the boss.
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 1752,
                gold_gained: 144
            },
            ..
        }
    ));
    assert_eq!(r.stats.health, 1);
}

#[cfg(feature = "dev-tools")]
#[test]
fn invulnerability_can_still_cancel_damage_in_an_admitted_fight() {
    let mut r = fight_ready();
    let before = r.stats;
    r.step(Up);
    assert!(matches!(
        r.step_with(Up, INVULNERABLE),
        ActionResult::Fought {
            outcome: CombatOutcome::PlayerWins {
                hp_lost: 0,
                gold_gained: 144
            },
            dialogue: Some(VampireVictory(Disbelief)),
            ..
        }
    ));
    assert_eq!(
        (r.stats.health, r.stats.gold),
        (before.health, before.gold + 144)
    );
}

#[cfg(feature = "dev-tools")]
#[test]
fn no_clip_does_not_bypass_vampire_gates_but_keeps_ordinary_phasing() {
    let mut r = weak();
    let original = save(&r);
    assert!(matches!(
        r.step_with(Up, NO_CLIP),
        ActionResult::VampireRefused {
            hp_needed: Some(6614)
        }
    ));
    assert_eq!(save(&r), original);

    // Off to the side, normal phasing toward the chamber still works for
    // testing. It neither pays the red door nor authorizes the dormant trigger.
    r.step(Left);
    assert!(matches!(r.step_with(Up, NO_CLIP), ActionResult::Moved { to } if to == [4,2].into()));
    r.step_with(Up, NO_CLIP);
    assert!(matches!(
        r.step_with(Right, NO_CLIP),
        ActionResult::LockedDoor {
            color: DoorColor::Red
        }
    ));
    assert_eq!(
        (r.hero, r.stats.red_keys, r.tower.vampire),
        (loc(20, 4, 3), 1, vampire::Phase::Dormant)
    );
    assert_eq!(tile(&r, vampire::DOOR), Some(Tile::Door(DoorColor::Red)));

    // Reach the outer stair approach by phasing the scenery; neither
    // the dormant upper seal nor the unearned F21 link opens.
    r.step(Left);
    for _ in 0..6 {
        r.step_with(Up, NO_CLIP);
    }
    r.follow("R2");
    assert_eq!(r.hero, loc(20, 5, 9));
    assert!(matches!(
        r.step_with(Down, NO_CLIP),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert!(matches!(
        r.step_with(Up, NO_CLIP),
        ActionResult::UnlinkedStair { .. }
    ));
    assert_eq!(r.hero, loc(20, 5, 9));

    // The reverse link cannot lead into the chapter early either.
    r.hero = loc(21, 5, 9);
    assert!(matches!(
        r.step_with(Up, NO_CLIP),
        ActionResult::UnlinkedStair { .. }
    ));

    // An ordinary locked door on this same floor keeps the old behavior.
    let mut corridor = Run::new();
    corridor.hero = loc(20, 0, 1);
    corridor.stats.yellow_keys = 1;
    let side_door = loc(20, 0, 2);
    let keys = corridor.stats;
    assert!(
        matches!(corridor.step_with(Up, NO_CLIP),ActionResult::Moved {to} if to == side_door.at)
    );
    assert_eq!(
        tile(&corridor, side_door),
        Some(Tile::Door(DoorColor::Yellow))
    );
    assert_eq!(corridor.stats, keys);

    let mut r = prepared();
    assert!(matches!(
        r.step_with(Up, NO_CLIP),
        ActionResult::OpenedDoor {
            color: DoorColor::Red,
            ..
        }
    ));
    assert_eq!((r.hero, r.stats.red_keys), (vampire::DOOR, 0));
    r.step_with(Up, NO_CLIP);
    vampire::tick(&mut r.tower, std::time::Duration::MAX).unwrap();
    r.confirm(VampireIntro).unwrap();
    assert!(matches!(
        r.step_with(Down, NO_CLIP),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert_eq!(r.hero, vampire::TRIGGER);

    r.follow("L2");
    assert!(matches!(r.step_with(Left, NO_CLIP), ActionResult::Bumped));
    assert_eq!(r.hero, loc(20, 3, 3));
    r.follow("U4 R2");
    assert!(matches!(
        r.step_with(Up, NO_CLIP),
        ActionResult::BlockedBy {
            blocker: Blocker::MagicDoor
        }
    ));
    assert_eq!(r.hero, loc(20, 5, 7));
    assert!(r.tower.landing(vampire::EXIT).is_none());
    resume(&mut r);
}

#[test]
fn eight_bats_move_only_in_projection_until_one_atomic_summon() {
    use std::time::Duration;

    let mut r = prepared();
    r.step(Up);
    let paid = save(&r);
    let board = |r: &Run| {
        (0..11)
            .flat_map(|x| (0..11).map(move |y| tile(r, loc(20, x, y))))
            .collect::<Vec<_>>()
    };
    let before = board(&r);
    let stats = r.stats;
    assert!(matches!(r.step(Up), ActionResult::VampireFormation));
    for (dt, cardinal, diagonal) in [
        (0, 0., 0.),
        (150, 0.5, 0.25),
        (150, 1., 0.5),
        (150, 1., 0.75),
    ] {
        assert!(vampire::tick(&mut r.tower, Duration::from_millis(dt)).is_none());
        assert_eq!(board(&r), before);
        assert_eq!((r.hero, r.stats), (vampire::TRIGGER, stats));
        assert!(matches!(r.step(Down), ActionResult::VampireFormation));
        assert!(r.confirm(VampireIntro).is_none());
        assert!(Checkpoint::capture(&r.tower, r.hero, r.stats).is_err());
        for x in 4..=6 {
            for y in 4..=6 {
                let expected = match (x == 5, y == 5) {
                    (true, true) => None,
                    (false, false) => Some((vampire::BOSS.at, diagonal)),
                    _ => Some((vampire::BOSS.at, cardinal)),
                };
                let actual = vampire::bat_flight(&r.tower, loc(20, x, y));
                assert_eq!(actual.map(|(to, _)| to), expected.map(|(to, _)| to));
                if let (Some((_, t)), Some((_, expected_t))) = (actual, expected) {
                    assert!((t - expected_t).abs() < 1e-6);
                }
                assert!(vampire::bat_flight(&r.tower, loc(19, x, y)).is_none());
            }
        }
    }
    assert!(vampire::tick(&mut r.tower, Duration::from_micros(149_999)).is_none());
    assert_eq!(board(&r), before);
    let changed = vampire::tick(&mut r.tower, Duration::from_micros(1)).unwrap();
    assert_eq!(changed.len(), 11);
    assert!(vampire::tick(&mut r.tower, Duration::MAX).is_none());
    assert_eq!(
        tile(&r, vampire::DOOR),
        Some(Tile::Blocker(Blocker::MagicDoor))
    );
    assert!(matches!(tile(&r, vampire::BOSS), Some(Tile::Enemy(e)) if e.id == 16));
    assert_eq!((r.hero, r.stats), (vampire::TRIGGER, stats));
    for bad in ["forming", "intro"] {
        let mut forged = paid.clone();
        forged["vampire"] = json!(bad);
        assert!(load(forged).is_err());
    }
}

#[test]
fn presented_vampire_waits_for_all_strikes_and_two_fresh_confirmations() {
    use super::boss_playback::Trial;
    use crate::{
        app_state::AppState,
        game::{StatusMessage, TileChanged, TurnSound},
    };
    use bevy::prelude::{
        KeyCode::{ArrowDown, ArrowUp, Enter, F5, F9},
        Messages,
    };
    use std::fs;

    let mut r = fight_ready();
    r.follow("U");
    let input = save(&r);
    for skip in [false, true] {
        let mut t = Trial::new(&input);
        assert!(t.frame(0, &[ArrowUp]).is_empty());
        assert_eq!(t.display(), Some((1971, 444)));
        fs::write(&t.path, b"not a save: neither read nor replace").unwrap();
        let dirty = |t: &mut Trial| {
            t.app
                .world_mut()
                .resource_mut::<Messages<TileChanged>>()
                .drain()
                .map(|m| m.0)
                .collect::<Vec<_>>()
        };
        let refused = |t: &mut Trial, ms, k| {
            let before = t.display();
            assert!(t.frame(ms, &[k, Enter, ArrowDown]).is_empty());
            assert_eq!(t.display(), before);
            assert_eq!(
                t.app.world().resource::<StatusMessage>().0,
                "Finish the current scene before saving or loading."
            );
            assert_eq!(
                fs::read(&t.path).unwrap(),
                b"not a save: neither read nor replace"
            );
        };

        assert!(t.frame(239, &[]).is_empty());
        refused(&mut t, 1, F9); // Refusal wins even on the first strike deadline.
        for i in 0..if skip { 2 } else { 49 } {
            assert_eq!(
                t.frame(if i == 0 { 0 } else { 160 }, &[]),
                [TurnSound::PresentedStrike]
            );
            assert_eq!(
                t.display(),
                Some((
                    1971 - 73 * ((i + 1) / 2),
                    (444_i32 - 18 * (i / 2 + 1)).max(0)
                ))
            );
            assert_eq!(t.state(), AppState::Playing);
            assert!(dirty(&mut t).is_empty());
        }
        if skip {
            assert!(t.frame(0, &[Enter, ArrowDown]).is_empty());
        } else {
            refused(&mut t, 300, F5); // The terminal hold cannot be saved or skipped by slot input.
            assert!(t.frame(0, &[]).is_empty());
        }
        assert_eq!(t.display(), None);
        assert_eq!(dirty(&mut t), [vampire::BOSS]);
        for cue in [Disbelief, Warning] {
            assert!(t.frame(0, &[Enter]).is_empty()); // No confirm on the first applied frame.
            assert_eq!(t.state(), AppState::Dialogue(VampireVictory(cue)));
            assert_eq!(
                t.app.world().resource::<Tower>().vampire,
                vampire::Phase::Victory(cue)
            );
            for k in [F5, F9] {
                refused(&mut t, 0, k);
            }
            assert!(dirty(&mut t).is_empty());
            t.frame(0, &[Enter]);
        }
        assert_eq!(dirty(&mut t).len(), 14); // Two gates and twelve individually collectible prizes.
        t.frame(0, &[]);
        assert_eq!(t.state(), AppState::Playing);
        assert!(dirty(&mut t).is_empty());
    }
}
