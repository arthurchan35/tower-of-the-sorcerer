//! The blue-key merchant and guarded cache are independent: a spare blue key
//! from elsewhere is just as valid, and no one is required to own the Cross.
use super::*;
use crate::game::{CombatOutcome, tower::checkpoint::Checkpoint};
use serde_json::{Value, json};

fn slot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn stage(save: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(save)?.stage()?;
    Ok(Run { tower, hero, stats })
}

fn delta(save: &mut Value, site: Location, value: Option<&str>) {
    let cells = save["cells"].as_array_mut().unwrap();
    cells.retain(|d| d["site"] != json!(site));
    if let Some(value) = value {
        cells.push(json!({ "site": site, "value": value }));
    }
    cells.sort_by_key(|d| serde_json::from_value::<Location>(d["site"].clone()).unwrap());
}

fn cross_save() -> Run {
    let mut run = super::cross::at_blue_door();
    super::cross::reveal(&mut run);
    run.step(Up);
    let mut old = slot(&run);
    old["content"] = "tower-f01-f20-v2".into();
    stage(old).unwrap()
}

fn at_merchant() -> Run {
    let mut run = cross_save();
    run.follow("D L D2 R D2 L5 U7 R U R3 D R U L D6 R D2 R D R4");
    assert_eq!(
        (run.hero, run.stats.health, run.stats.gold),
        (loc(17, 10, 0), 535, 970)
    );
    run.follow("L5 U3 L U2 R U4 R U R4 D3 L2 D7 R");
    assert_eq!(run.hero, loc(15, 9, 0));
    run
}

fn at_guard_room() -> Run {
    let mut run = at_merchant();
    let before = run.stats;
    assert!(matches!(
        run.step(Right),
        ActionResult::Dialogue(StoryBeat::BlueKeyOffer)
    ));
    assert_eq!((run.hero, run.stats), (loc(15, 9, 0), before));
    assert_eq!(
        run.confirm(StoryBeat::BlueKeyOffer).unwrap(),
        [BLUE_KEY_MERCHANT]
    );
    assert!(
        run.confirm(StoryBeat::BlueKeyOffer).is_none(),
        "cannot buy twice"
    );
    assert_eq!((run.stats.gold, run.stats.blue_keys), (770, 1));
    let mut run = stage(slot(&run)).unwrap();
    assert!(matches!(
        run.step(Right),
        ActionResult::Dialogue(StoryBeat::BlueKeyTip)
    ));
    assert_eq!(
        run.confirm(StoryBeat::BlueKeyTip).unwrap(),
        [BLUE_KEY_MERCHANT]
    );
    assert!(run.confirm(StoryBeat::BlueKeyTip).is_none());
    assert_eq!((run.stats.gold, run.stats.blue_keys), (770, 1));
    run.follow("L3 U L D U2 L3 U3 L U2");
    assert_eq!((run.hero, run.stats.blue_keys), (loc(14, 1, 8), 0));
    run
}

pub(super) fn after_red_cache() -> Run {
    let mut run = at_guard_room();
    let cache = loc(14, 0, 8);
    assert!(matches!(
        run.step(Left),
        ActionResult::BlockedBy {
            blocker: Blocker::ConcealedRedKey
        }
    ));
    run.follow("U D L U L U"); // the wall persists after the first kill
    assert_eq!(
        (run.hero, run.stats.health, run.stats.gold),
        (loc(14, 0, 10), 299, 830)
    );
    assert_eq!(
        run.tower.floor(14).get(cache.at),
        Some(&Tile::Blocker(Blocker::ConcealedRedKey))
    );
    let mut run = stage(slot(&run)).unwrap();
    run.step(Right);
    assert!(
        matches!(run.step(Right),ActionResult::Fought { opened_gate:Some(GateOpening::One(s)), outcome:CombatOutcome::PlayerWins {hp_lost:118,gold_gained:30},.. } if s==cache)
    );
    assert_eq!((run.stats.health, run.stats.red_keys), (181, 0));
    assert_eq!(
        run.tower.floor(14).get(cache.at),
        Some(&Tile::Item(ItemKind::RedKey))
    );
    let mut run = stage(slot(&run)).unwrap();
    run.follow("L2 D");
    assert!(matches!(
        run.step(Down),
        ActionResult::PickedUp {
            item: ItemKind::RedKey,
            ..
        }
    ));
    assert_eq!((run.hero, run.stats.red_keys), (cache, 1));
    let mut run = stage(slot(&run)).unwrap();
    assert!(run.tower.floor(14).get(cache.at).is_none());
    assert!(run.tower.floor(15).get(BLUE_KEY_MERCHANT.at).is_none());
    run.follow("R D2 R D3 R3 D3 R D R2 U7 R2 U3 L5 D3 L D2 R D4 U R U2 L U6 R U L U L4 D6 R9 D R D2 L4 U L D");
    let before = run.stats;
    assert!(matches!(run.step(Up), ActionResult::VampireRefused { .. }));
    assert_eq!((run.hero, run.stats), (loc(20, 5, 1), before));
    assert_eq!((before.health, before.gold, before.red_keys), (181, 860, 1));
    run
}

#[test]
fn real_merchant_and_cache_reward_survive_each_stage_and_do_not_unlock_an_unwinnable_boss() {
    after_red_cache();
}

#[test]
fn merchant_guards_range_price_and_exactly_one_sale() {
    let mut run = Run::new();
    run.stats.gold = 199;
    for invalid in [loc(15, 9, 1), loc(14, 9, 0), loc(15, 10, 0)] {
        run.hero = invalid;
        assert!(run.confirm(StoryBeat::BlueKeyOffer).is_none());
    }
    run.hero = loc(15, 9, 0);
    let before = run.stats;
    assert!(run.confirm(StoryBeat::BlueKeyOffer).unwrap().is_empty());
    assert_eq!(before, run.stats);
    assert_eq!(
        run.tower.floor(15).get(BLUE_KEY_MERCHANT.at),
        Some(&Tile::Story(StoryBeat::BlueKeyOffer))
    );
    run.stats.gold = 200;
    assert!(run.confirm(StoryBeat::BlueKeyTip).is_none());
    run.confirm(StoryBeat::BlueKeyOffer).unwrap();
    assert_eq!((run.stats.gold, run.stats.blue_keys), (0, 1));
    assert!(run.confirm(StoryBeat::BlueKeyOffer).is_none());
    run.confirm(StoryBeat::BlueKeyTip).unwrap();
    assert!(run.confirm(StoryBeat::BlueKeyOffer).is_none());
    assert_eq!((run.stats.gold, run.stats.blue_keys), (0, 1));
}

#[test]
fn legacy_inert_cache_validates_then_reveals_or_resumes_remaining_roster() {
    let source = slot(&cross_save());
    let gate = loc(14, 1, 7);
    let cache = loc(14, 0, 8);
    let guards = [loc(14, 1, 9), loc(14, 0, 10), loc(14, 2, 10)];
    // The F15 blue-key seller was inactive. Walk the old route, take the real
    // southwest blue key, then spend it on the guard room's own blue door.
    let mut paid = super::silver_shield::after_silver_shield();
    paid.follow("D8 L D R3 U2 R7 D2 L9 R4 U D R5");
    assert_eq!(paid.hero, loc(14, 10, 1));
    paid.follow("L2 U2 L3 D3 L R U2 L3 U2 L2 U D6");
    assert_eq!((paid.hero, paid.stats.blue_keys), (loc(14, 0, 0), 1));
    paid.follow("U6 R U");
    assert_eq!((paid.hero, paid.stats.blue_keys), (gate, 0));
    for old_content in [
        "tower-f01-f15-v1",
        "tower-f01-f17-v1",
        "tower-f01-f18-v1",
        "tower-f01-f20-v1",
        "tower-f01-f20-v2",
    ] {
        let mut base = slot(&paid);
        base["content"] = old_content.into();
        base["hero"] = json!(loc(14, 1, 10));
        for (count, guard) in guards.iter().enumerate() {
            delta(&mut base, *guard, Some("empty"));
            let mut run = stage(base.clone()).unwrap();
            if count < 2 {
                assert_eq!(
                    run.tower.floor(14).get(cache.at),
                    Some(&Tile::Blocker(Blocker::ConcealedRedKey))
                );
                if count == 1 {
                    run.stats.attack = 999;
                    assert!(
                        matches!(run.step(Right),ActionResult::Fought{opened_gate:Some(GateOpening::One(s)),..} if s==cache)
                    );
                }
            } else {
                assert_eq!(
                    run.tower.floor(14).get(cache.at),
                    Some(&Tile::Item(ItemKind::RedKey))
                );
                assert_eq!(
                    run.stats.red_keys,
                    base["stats"]["red_keys"].as_u64().unwrap() as u32
                );
                assert!(stage(slot(&run)).is_ok()); // migration is canonical in the new save
                let mut invalid = base.clone();
                invalid["hero"] = json!(cache);
                assert!(stage(invalid).is_err(), "old wall was not floor");
            }
        }
        for (at, value) in [
            (cache, "red_key"),
            (cache, "empty"),
            (BLUE_KEY_MERCHANT, "merchant_tip"),
            (BLUE_KEY_MERCHANT, "empty"),
        ] {
            let mut invalid = base.clone();
            delta(&mut invalid, at, Some(value));
            assert!(stage(invalid).is_err());
        }
    }
    assert!(stage(source).is_ok());
}

#[test]
fn invalid_guard_or_merchant_progress_rejected_but_spent_blue_key_is_valid() {
    let mut base = slot(&at_guard_room());
    assert!(stage(base.clone()).is_ok());
    for v in ["red_key", "empty", "merchant_tip"] {
        let mut bad = base.clone();
        delta(&mut bad, loc(14, 0, 8), Some(v));
        assert!(stage(bad).is_err());
    }
    delta(&mut base, loc(14, 1, 7), None);
    assert!(
        stage(base.clone()).is_err(),
        "hero inside without blue door"
    );
    base["hero"] = json!(loc(14, 5, 1));
    delta(&mut base, loc(14, 1, 9), Some("empty"));
    assert!(stage(base).is_err(), "guard kill inside a sealed room");
    let mut base = slot(&at_merchant());
    for at in [loc(15, 7, 0), loc(15, 8, 2)] {
        delta(&mut base, at, None);
    }
    delta(&mut base, BLUE_KEY_MERCHANT, Some("merchant_tip"));
    assert!(stage(base).is_err());
}
