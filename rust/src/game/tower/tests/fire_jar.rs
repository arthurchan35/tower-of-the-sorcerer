use super::*;
use crate::game::{
    jar::{CLAY, FIRE},
    tower::checkpoint::Checkpoint,
};
use serde_json::{Value, json};

const SITE: Location = FIRE.site;

pub(super) const FROM_F20: &str = "D R D R4 U2 L U L9 U7 R U R3 D R U L D6 R D3 U3 L U2 R U4 R U R4 D3 L2 D7 L2 U L D U2 R3 D2 R2 D L9 R4 U";
pub(super) const BACK_TO_F20: &str = "D L5 R9 L2 U2 L3 D3 R D R2 U7 R2 U3 L5 D3 L D2 R D4 U R U2 L U6 R U L U L4 D6 R9 D R D2 L4 U L D";

fn snapshot(run: &Run) -> Value {
    serde_json::to_value(Checkpoint::capture(&run.tower, run.hero, run.stats).unwrap()).unwrap()
}

fn stage(slot: Value) -> anyhow::Result<Run> {
    let (tower, hero, stats) = serde_json::from_value::<Checkpoint>(slot)?.stage()?;
    Ok(Run { tower, hero, stats })
}

#[test]
fn upgraded_f20_route_visits_repeatable_jar_and_returns_to_the_still_locked_seal() {
    let mut run = super::red_cache::after_red_cache();
    let mut prep = snapshot(&run);
    prep["content"] = "tower-f01-f20-v3".into(); // last revision before the Vampire
    run = stage(prep).unwrap();
    let initial = run.stats;
    run.follow(FROM_F20);
    assert_eq!((run.hero, run.stats), (loc(12, 5, 1), initial));
    let board = snapshot(&run)["cells"].clone();
    for _ in 0..2 {
        let before = run.stats;
        assert!(matches!(
            run.step(Up),
            ActionResult::Dialogue(StoryBeat::FireJarOffer)
        ));
        assert_eq!((run.hero, run.stats), (loc(12, 5, 1), before));
        assert!(run.confirm(StoryBeat::FireJarOffer).unwrap().is_empty());
        let save = snapshot(&run);
        assert_eq!(
            save["cells"], board,
            "a purchase must not create quest or tile state"
        );
        let purchased = run.stats;
        run = stage(save).unwrap();
        assert_eq!(
            run.stats, purchased,
            "restart must not reroll or erase the gift"
        );
        assert_eq!(
            run.tower.floor(12).get(SITE.at),
            Some(&Tile::Story(StoryBeat::FireJarOffer))
        );
    }
    let paid = run.stats;
    run.follow(BACK_TO_F20);
    assert_eq!((run.hero, run.stats), (loc(20, 5, 1), paid));
    assert!(matches!(run.step(Up), ActionResult::VampireRefused { .. }));
    assert_eq!(run.stats.red_keys, 1);
    let mut forged = snapshot(&run);
    forged["cells"]
        .as_array_mut()
        .unwrap()
        .push(json!({ "site": SITE, "value": "empty" }));
    assert!(stage(forged).is_err(), "a shop cannot be removed by a save");
}

#[test]
fn only_the_exact_floor12_actor_can_open_a_jar_offer() {
    let mut run = Run::new();
    let before = run.stats;
    for invalid in [loc(4, 5, 1), loc(12, 4, 1), SITE] {
        run.hero = invalid;
        assert!(run.confirm(StoryBeat::FireJarOffer).is_none());
    }
    assert_eq!(
        run.tower.floor(4).get(CLAY.site.at),
        Some(&Tile::Story(StoryBeat::ClayJarOffer))
    );
    assert_eq!(
        run.tower.floor(12).get([10, 10].into()),
        Some(&Tile::Blocker(Blocker::ConcealedMerchant))
    );
    assert_eq!(run.stats, before);
    run.hero = loc(12, 5, 1);
    run.tower.clear(SITE);
    assert!(run.confirm(StoryBeat::FireJarOffer).is_none());
}

#[test]
fn missing_displaced_fractional_or_colliding_jar_source_rows_are_rejected() {
    let placements = data::load_map(include_str!("../../../../assets/data/map.json")).unwrap();
    for (id, expected_actor, site, wrong_actor) in [(4, 15, CLAY.site, 16), (12, 16, SITE, 15)] {
        let original: Vec<_> = placements
            .iter()
            .copied()
            .filter(|m| m.level == id)
            .collect();
        let index = original
            .iter()
            .position(|m| {
                m.kind == ResourceKind::Actor
                    && m.id == expected_actor
                    && TilePos::from_origin_centered(m.point.x, m.point.y) == site.at
            })
            .unwrap();
        let jar = original[index];
        let properties = properties();
        let enemies =
            data::load_enemy_stats(include_str!("../../../../assets/data/enemy_stats.json"))
                .unwrap();
        let load = |rows: &[MapResourceInfo]| {
            read_floor(
                id,
                rows,
                &enemies,
                &properties,
                PrisonBreak::bundled().unwrap().ambush,
                CaptainChapter::bundled().unwrap().trap(),
                ThiefPassage::bundled().unwrap().thief,
            )
        };
        assert!(load(&original).is_ok());
        for row in [
            None,
            Some(MapResourceInfo {
                id: wrong_actor,
                ..jar
            }),
            Some(MapResourceInfo {
                kind: ResourceKind::Item,
                ..jar
            }),
            Some(MapResourceInfo {
                point: data::map_info::Point {
                    x: jar.point.x + 0.2,
                    ..jar.point
                },
                ..jar
            }),
            Some(MapResourceInfo {
                point: data::map_info::Point {
                    y: jar.point.y - 1.0,
                    ..jar.point
                },
                ..jar
            }),
        ] {
            let mut altered = original.clone();
            altered.remove(index);
            altered.extend(row);
            assert!(load(&altered).is_err());
        }
        if id == 4 {
            let d = original
                .iter()
                .position(|m| {
                    m.kind == ResourceKind::Environment
                        && m.id == 2
                        && TilePos::from_origin_centered(m.point.x, m.point.y) == [5, 7].into()
                })
                .unwrap();
            let mut wrong = original.clone();
            wrong[d].id = 1; // the clay room costs a blue key, not a yellow one
            assert!(load(&wrong).is_err());
            wrong.remove(d);
            assert!(load(&wrong).is_err());
            let mut fractional = original.clone();
            fractional[d].point.x += 0.2;
            assert!(load(&fractional).is_err());
        }
        let mut duplicate = original;
        duplicate.push(jar);
        assert!(load(&duplicate).is_err());
    }
}
