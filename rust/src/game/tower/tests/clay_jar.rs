//! Both approaches begin with ordinary play. No developer control can buy a jar.
use super::{
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    jar::{CLAY, CLAY_DOOR},
    story::{self, StoryBeat::ClayJarOffer},
};
use serde_json::json;

fn counter(with_sword: bool) -> Run {
    let mut r = if with_sword {
        let mut r = super::sword::after_first_bat(false);
        // Beyond the Bat, take a yellow key on F5 before backtracking.
        r.follow("U2 D9 L5");
        r
    } else {
        let mut r = super::prison::after_escape();
        r.follow("R3 U8 L R2 U2 D L D3 R3 D6 R3 U3 L10 D4 L");
        r
    };
    assert_eq!(r.hero, loc(4, 0, 1));
    // Cross the west approach, pay the yellow door, clear the Red Slime
    // and the Skeleton to its east, return and pay the jar room's blue door.
    r.follow("U4 R2 U R6 L3 U3");
    assert_eq!(r.hero, loc(4, 5, 9));
    assert_eq!(
        (
            r.stats.health,
            r.stats.gold,
            r.stats.yellow_keys,
            r.stats.blue_keys
        ),
        if with_sword {
            (482, 25, 0, 0)
        } else {
            (318, 18, 0, 0)
        }
    );
    r
}

#[test]
fn an_ordinary_sword_route_pays_once_and_a_poor_route_can_retreat() {
    for paid in [false, true] {
        let mut r = counter(paid);
        let pre = save(&r);
        assert!(matches!(r.step(Up), ActionResult::Dialogue(ClayJarOffer)));
        assert_eq!(save(&r), pre);
        let c = story::confirm(
            &mut r.tower,
            &mut r.stats,
            &mut r.hero,
            ClayJarOffer,
            TurnRules::STANDARD,
        )
        .unwrap();
        assert!(c.changes.is_empty() && c.next.is_none());
        let post = save(&r);
        if paid {
            assert!(
                c.status.starts_with("Spent 25 gold:") || c.status.starts_with("Won "),
                "{}",
                c.status
            );
            let mut only_stats = pre.clone();
            only_stats["stats"] = post["stats"].clone();
            assert_eq!(post, only_stats);
        } else {
            assert_eq!(c.status, "You need 25 gold for the Clay Jar.");
            assert_eq!(post, pre);
        }
        r = load(post.clone()).unwrap();
        assert_eq!(save(&r), post);
        assert!(matches!(r.step(Up), ActionResult::Dialogue(ClayJarOffer)));
        assert_eq!(save(&r), post, "reopening the counter cannot charge");
        r.follow("D3 L3 D L2 D5");
        assert_eq!(r.hero, loc(5, 1, 0));
    }
}

#[test]
fn clay_cannot_be_confirmed_through_a_wall_a_closed_door_or_an_assist() {
    let mut r = counter(true);
    let before = save(&r);
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable,
            no_clip,
        };
        assert!(matches!(r.step_with(Up, rules), ActionResult::Bumped));
        assert!(
            story::confirm(&mut r.tower, &mut r.stats, &mut r.hero, ClayJarOffer, rules).is_none()
        );
    }
    assert_eq!(save(&r), before);
    let stats = r.stats;
    for false_berth in [CLAY.site, loc(12, 5, 9), loc(4, 5, 8), loc(4, 5, 11)] {
        r.hero = false_berth;
        assert!(r.confirm(ClayJarOffer).is_none());
    }
    r.hero = loc(4, 5, 9);
    r.tower.set(r.hero, Tile::Wall);
    assert!(matches!(r.step(Up), ActionResult::Bumped));
    assert!(r.confirm(ClayJarOffer).is_none());
    r.tower.clear(r.hero);
    let door = Location {
        floor: 4,
        at: CLAY_DOOR,
    };
    r.tower.set(door, Tile::Door(DoorColor::Blue));
    assert!(matches!(r.step(Up), ActionResult::Bumped));
    assert!(r.confirm(ClayJarOffer).is_none());
    r.tower.clear(door);
    // Paying the door isn't enough if the enclosing room has no walkable
    // path from the historic F3->F4 landing.
    r.tower.set(loc(4, 5, 8), Tile::Wall);
    r.tower.set(loc(4, 4, 8), Tile::Wall);
    r.tower.set(loc(4, 6, 8), Tile::Wall);
    assert!(matches!(r.step(Up), ActionResult::Bumped));
    assert!(r.confirm(ClayJarOffer).is_none());
    r.tower.clear(CLAY.site);
    assert!(r.confirm(ClayJarOffer).is_none());
    assert_eq!(r.stats, stats);
}

#[test]
fn a_passive_shop_needs_no_new_save_field_and_cannot_be_forged_away() {
    let r = counter(true);
    let original = save(&r);
    assert_eq!(original["content"], "tower-f01-f50-v11");
    for version in [
        "tower-f01-f50-v5",
        "tower-f01-f50-v6",
        "tower-f01-f50-v10",
        "tower-f01-f50-v11",
    ] {
        let mut legacy = original.clone();
        legacy["content"] = json!(version);
        let mut upgraded = load(legacy.clone()).unwrap();
        assert_eq!(save(&upgraded), original);
        assert!(matches!(
            upgraded.step(Up),
            ActionResult::Dialogue(ClayJarOffer)
        ));
        append(&mut legacy, CLAY.site, "empty");
        assert!(load(legacy).is_err(), "forged shop removal in {version}");
    }
}

#[test]
fn a_decline_or_a_second_queued_confirmation_is_not_another_purchase() {
    use crate::{
        app_state::AppState,
        game::{CurrentFloor, GamePlugin, Player, StatusMessage},
        input::{InputPlugin, TurnIntent},
    };
    use bevy::{prelude::*, state::app::StatesPlugin};
    let r = counter(true);
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin, InputPlugin))
        .init_resource::<ButtonInput<KeyCode>>();
    app.update();
    let world = app.world_mut();
    let hero = world
        .query_filtered::<Entity, With<Player>>()
        .single(world)
        .unwrap();
    world.entity_mut(hero).insert((r.hero.at, r.stats));
    app.insert_resource(r.tower)
        .insert_resource(CurrentFloor(4));
    let send = |app: &mut App, inputs: &[TurnIntent]| {
        for &input in inputs {
            app.world_mut().write_message(input);
        }
        app.update();
        app.update();
    };
    let stats = |app: &App| *app.world().get::<PlayerStats>(hero).unwrap();
    for inputs in [
        [TurnIntent::Decline, TurnIntent::Confirm],
        [TurnIntent::Confirm, TurnIntent::Confirm],
    ] {
        send(&mut app, &[TurnIntent::Move(Up)]);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Dialogue(ClayJarOffer)
        );
        assert_eq!(stats(&app), r.stats);
        send(&mut app, &inputs);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        let status = &app.world().resource::<StatusMessage>().0;
        let after = stats(&app);
        if matches!(inputs[0], TurnIntent::Decline) {
            assert_eq!(after, r.stats);
        } else {
            let mut expected = PlayerStats {
                gold: r.stats.gold - 25,
                ..r.stats
            };
            if status.starts_with("Won ") {
                let won = after.gold - expected.gold;
                assert!((20..100).contains(&won));
                assert_eq!(
                    status,
                    &format!("Won {won} gold ({:+} after fee).", won - 25)
                );
                expected.gold += won;
            } else {
                let (which, delta, target, range) = if after.health > r.stats.health {
                    (
                        "HP",
                        after.health - r.stats.health,
                        &mut expected.health,
                        50..200,
                    )
                } else if after.attack > r.stats.attack {
                    (
                        "ATK",
                        after.attack - r.stats.attack,
                        &mut expected.attack,
                        2..10,
                    )
                } else {
                    (
                        "DEF",
                        after.defense - r.stats.defense,
                        &mut expected.defense,
                        2..10,
                    )
                };
                assert!(range.contains(&delta));
                assert_eq!(status, &format!("Spent 25 gold: +{delta} {which}."));
                *target += delta;
            }
            assert_eq!(after, expected);
            send(&mut app, &[TurnIntent::Confirm]);
            assert_eq!(stats(&app), after);
        }
        assert_eq!(app.world().get::<TilePos>(hero), Some(&r.hero.at));
    }
}
