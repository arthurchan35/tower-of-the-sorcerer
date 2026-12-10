use super::{
    checkpoints::restore,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::scepter::{self, ITEM, OLD_FOOTING};
use serde_json::json;

fn page(r: &mut Run, direction: Stair, rules: TurnRules) -> bool {
    let Ok(to) = scepter::travel(&r.tower, r.hero, direction, rules) else {
        return false;
    };
    r.hero = to;
    true
}

// No gifts/positions: walk from the prison/Sword run back to F1 with real
// keys for the three doors and enough attack for the western Skeleton Soldier.
fn item() -> Run {
    let mut r = super::sword::after_first_bat(false);
    r.follow("U2 D9 L5 U3 R3 D2 R D2 L2 R2 U2 L U2 R7 D4");
    assert_eq!(r.hero, loc(3, 9, 0));
    r.follow("L2 U6 L3 D6 L4 U9");
    assert_eq!(r.hero, loc(1, 1, 10));
    r.follow("R9 D7 L6 U5 L2 D L D6");
    assert_eq!(r.hero, OLD_FOOTING);
    assert!(matches!(
        r.step(Down),
        ActionResult::PickedUp {
            item: ItemKind::PharaohScepter,
            ..
        }
    ));
    assert_eq!(r.hero, ITEM);
    r
}

#[test]
fn earned_scepter_revisits_only_supported_floors_from_either_stair_after_restart() {
    let mut r = item();
    assert_eq!(save(&r)["stair_visits"], "through_f3");
    restore(&mut r);
    let item = save(&r);
    assert!(!page(&mut r, Stair::Up, TurnRules::STANDARD));
    assert_eq!(save(&r), item);
    r.follow("U8 R3 D5 R6 U7 L9");
    let f1 = save(&r);
    assert!(!page(&mut r, Stair::Down, TurnRules::STANDARD));
    for _ in 0..2 {
        for (dir, to) in [
            (Stair::Up, loc(2, 0, 9)),
            (Stair::Up, loc(3, 1, 0)),
            (Stair::Down, loc(2, 0, 1)),
            (Stair::Down, loc(1, 1, 10)),
        ] {
            assert!(page(&mut r, dir, TurnRules::STANDARD));
            assert_eq!(r.hero, to);
            if to.floor == 3 {
                assert!(!page(&mut r, Stair::Up, TurnRules::STANDARD));
            }
            restore(&mut r);
        }
        assert_eq!(save(&r), f1);
    }
}

#[test]
fn legacy_cosmetic_is_replaced_without_ownership_or_prior_visits_and_must_be_rediscovered() {
    let r = item();
    let mut v = save(&r);
    v["content"] = "tower-f01-f50-v4".into();
    assert!(load(v.clone()).is_err(), "v4 cannot carry stair receipts");
    v.as_object_mut().unwrap().remove("stair_visits");
    let mut old = load(v.clone()).unwrap();
    assert_eq!(old.hero, OLD_FOOTING);
    assert!(!old.tower.has_scepter());
    assert_eq!(old.stats, r.stats);
    assert_eq!(
        old.tower.floor(1).get(ITEM.at),
        Some(&Tile::Item(ItemKind::PharaohScepter))
    );
    v["hero"] = json!(OLD_FOOTING);
    assert_eq!(save(&old), save(&load(v).unwrap()));
    for rules in [
        TurnRules {
            no_clip: true,
            invulnerable: false,
        },
        TurnRules {
            no_clip: false,
            invulnerable: true,
        },
    ] {
        assert!(matches!(old.step_with(Down, rules), ActionResult::Bumped));
        assert_eq!(old.hero, OLD_FOOTING);
        assert!(!old.tower.has_scepter());
    }
    old.step(Down);
    old.follow("U8 R3 D5 R6 U7 L9");
    assert!(!page(&mut old, Stair::Up, TurnRules::STANDARD));
    old.step(Left);
    assert_eq!(save(&old)["stair_visits"], "through_f2");
    assert!(!page(&mut old, Stair::Up, TurnRules::STANDARD));
    old.follow("D9");
    assert_eq!(save(&old)["stair_visits"], "through_f3");
    assert!(page(&mut old, Stair::Down, TurnRules::STANDARD));
    assert!(page(&mut old, Stair::Up, TurnRules::STANDARD));
    let revisited = save(&old);
    let mut foreign = load(revisited.clone()).unwrap();
    foreign.hero = loc(4, 10, 1);
    assert!(!page(&mut foreign, Stair::Down, TurnRules::STANDARD));
    for rules in [
        TurnRules {
            no_clip: true,
            invulnerable: false,
        },
        TurnRules {
            no_clip: false,
            invulnerable: true,
        },
    ] {
        assert!(!page(&mut old, Stair::Down, rules));
        assert_eq!(save(&old), revisited);
    }
}

#[test]
fn forged_item_visit_disconnected_approach_assists_and_a_later_pose_are_not_proof() {
    let r = Run::new();
    for v in [
        json!("through_f2"),
        json!("through_f3"),
        json!("through_f50"),
        json!([1, 2, 3]),
    ] {
        let mut slot = save(&r);
        slot["stair_visits"] = v;
        assert!(load(slot).is_err());
    }
    for revision in [checkpoint::CONTENT, "tower-f01-f50-v4"] {
        let mut slot = save(&r);
        slot["content"] = revision.into();
        append(&mut slot, ITEM, "empty");
        assert!(load(slot.clone()).is_err());
        slot["hero"] = json!(ITEM);
        assert!(load(slot).is_err());
    }
    let mut r = Run::new();
    r.hero = OLD_FOOTING;
    assert!(matches!(r.step(Down), ActionResult::Bumped));
    r.hero = loc(1, 1, 10);
    r.step(Left); // Simulated phased approach with both powers switched off.
    assert!(r.tower.stair_visits.is_none());
    r.follow("D9");
    assert!(r.tower.stair_visits.is_none());
    let mut r = Run::new();
    r.follow("U L R U2 R5 U7 L9");
    for rules in [
        TurnRules {
            no_clip: true,
            invulnerable: false,
        },
        TurnRules {
            no_clip: false,
            invulnerable: true,
        },
    ] {
        r.step_with(Left, rules);
        assert_eq!(r.hero.floor, 2);
        assert!(r.tower.stair_visits.is_none());
        r.step(Up);
    }
    assert!(!page(&mut r, Stair::Up, TurnRules::STANDARD));
}

#[test]
fn earlier_physical_visits_survive_the_prison_scene_temporarily_blocking_the_west_corridor() {
    use crate::game::story::StoryBeat;
    let mut r = Run::new();
    r.follow("U L R U2 R5 U7 L10 D9 R3 U2");
    r.confirm(StoryBeat::Ambush).unwrap();
    restore(&mut r);
    r.confirm(StoryBeat::Tunnel).unwrap(); // The thief now occupies (0,2), once empty.
    restore(&mut r);
    assert_eq!(save(&r)["stair_visits"], "through_f3");
    let north = loc(2, 0, 9);
    let south = loc(2, 0, 1);
    assert!(r.tower.early_ground(north));
    assert!(!r.tower.early_ground(south));
    // Negative probe: even possession cannot promote the historical proof to
    // a live Page edge while the thief splits the western passage.
    r.tower.clear(ITEM);
    for (from, dir) in [(north, Stair::Up), (south, Stair::Down)] {
        assert_eq!(
            scepter::travel(&r.tower, from, dir, TurnRules::STANDARD),
            Err(scepter::Refusal::Approach)
        );
    }
}
