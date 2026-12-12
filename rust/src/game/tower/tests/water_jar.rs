//! Start on the normal F31 supplies route; the Captain's completed scene, not a
//! purchase receipt or an inventory item, makes the F32 counter approachable.
use super::{
    knight_supplies::supplies,
    upper_corridors::{append, load, save},
    *,
};
use crate::game::{
    jar::WATER,
    knight_captain::TRIGGER,
    story::{
        self,
        StoryBeat::{KnightCharge, KnightRetreat, WaterJarOffer},
    },
};
use serde_json::json;

fn arrival() -> Run {
    let mut r = supplies();
    r.follow("R3 U2 L5 D5");
    assert_eq!(r.hero, loc(32, 5, 0));
    r
}

fn counter() -> Run {
    let mut r = arrival();
    r.step(Up);
    super::knight_supplies::finish_knight(&mut r);
    r.follow("R3");
    assert_eq!(
        (r.hero, r.stats.health, r.stats.gold),
        (loc(32, 8, 1), 1794, 821)
    );
    assert!(!r.tower.has_notepad());
    r
}

#[test]
fn water_offer_requires_the_completed_captain_and_a_solid_actor_on_grounded_contact() {
    let mut r = arrival();
    let west = loc(32, 8, 1);
    let no_offer = |r: &mut Run| {
        let stats = r.stats;
        assert!(
            story::confirm(
                &mut r.tower,
                &mut r.stats,
                &mut r.hero,
                WaterJarOffer,
                TurnRules::STANDARD
            )
            .is_none()
        );
        assert_eq!(r.stats, stats);
    };
    let original = r.hero;
    r.hero = west;
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    no_offer(&mut r);
    r.hero = original;
    r.step(Up);
    // Even with the trigger temporarily empty during the Taunt, an injected stale offer cannot spend.
    r.hero = west;
    no_offer(&mut r);
    r.hero = TRIGGER;
    super::knight_supplies::wait_for_knight(&mut r);
    r.confirm(KnightCharge).unwrap();
    super::knight_supplies::wait_for_knight(&mut r);
    r.hero = west;
    no_offer(&mut r);
    r.hero = TRIGGER;
    r.confirm(KnightRetreat).unwrap();
    super::knight_supplies::wait_for_knight(&mut r);
    r.follow("R3");
    for (invulnerable, no_clip) in [(true, false), (false, true), (true, true)] {
        let rules = TurnRules {
            invulnerable,
            no_clip,
        };
        let before = r.stats;
        assert!(matches!(r.step_with(Right, rules), ActionResult::Bumped));
        assert!(
            story::confirm(
                &mut r.tower,
                &mut r.stats,
                &mut r.hero,
                WaterJarOffer,
                rules
            )
            .is_none()
        );
        assert_eq!((r.hero, r.stats), (west, before));
    }
    for (berth, dir) in [(west, Right), (loc(32, 9, 0), Up), (loc(32, 10, 1), Left)] {
        r.hero = berth;
        assert!(matches!(r.step(dir), ActionResult::Dialogue(WaterJarOffer)));
    }
    for not_ground in [
        WATER.site,
        loc(32, 9, 2),
        loc(31, 8, 1),
        loc(32, 7, 1),
        loc(32, 12, 1),
    ] {
        r.hero = not_ground;
        no_offer(&mut r);
    }
    r.hero = west;
    r.tower.set(r.hero, Tile::Wall);
    assert!(matches!(r.step(Right), ActionResult::Bumped));
    no_offer(&mut r);
    r.tower.clear(r.hero);
    r.tower.clear(WATER.site);
    no_offer(&mut r);
}

#[test]
fn the_water_jar_survives_old_and_current_saves_and_cannot_be_removed_or_double_charged_on_load() {
    let r = counter();
    let pre = save(&r);
    for content in ["tower-f01-f32-v1", checkpoint::CONTENT] {
        let mut v = pre.clone();
        v["content"] = json!(content);
        let mut r = load(v.clone()).unwrap();
        assert_eq!(save(&r), pre);
        append(&mut v, WATER.site, "empty");
        assert!(load(v).is_err());
        for _ in 0..2 {
            assert!(matches!(
                r.step(Right),
                ActionResult::Dialogue(WaterJarOffer)
            ));
            let before = save(&r);
            let reply = story::confirm(
                &mut r.tower,
                &mut r.stats,
                &mut r.hero,
                WaterJarOffer,
                TurnRules::STANDARD,
            )
            .unwrap();
            assert!(reply.changes.is_empty() && reply.next.is_none());
            assert!(
                reply.status.starts_with("Spent 100 gold:") || reply.status.starts_with("Won ")
            );
            let post = save(&r);
            let mut expected = before;
            expected["stats"] = post["stats"].clone();
            assert_eq!(post, expected);
            r = load(post.clone()).unwrap();
            assert_eq!(save(&r), post);
            assert_eq!(
                r.tower.floor(32).get(WATER.site.at),
                Some(&Tile::Story(WaterJarOffer))
            );
        }
        r.follow("L3 U9 R5");
        assert_eq!(r.hero, loc(33, 9, 10));
    }
}

#[test]
fn water_modal_decline_confirm_and_movement_share_one_input_boundary() {
    use crate::{
        app_state::AppState,
        game::{CurrentFloor, GamePlugin, Player, StatusMessage},
        input::{
            InputPlugin,
            TurnIntent::{self, *},
        },
    };
    use bevy::{prelude::*, state::app::StatesPlugin};
    let r = counter();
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
        .insert_resource(CurrentFloor(32));
    let send = |app: &mut App, inputs: &[TurnIntent]| {
        for &input in inputs {
            app.world_mut().write_message(input);
        }
        app.update();
        app.update();
    };
    let stats = |app: &App| *app.world().get::<PlayerStats>(hero).unwrap();
    let state = |app: &App| *app.world().resource::<State<AppState>>().get();
    for decline in [true, false] {
        send(&mut app, &[Move(Right), Confirm]);
        assert_eq!(state(&app), AppState::Dialogue(WaterJarOffer));
        assert_eq!(stats(&app), r.stats);
        if decline {
            send(&mut app, &[Decline, Confirm, Move(Left)]);
            assert_eq!(stats(&app), r.stats);
        } else {
            send(&mut app, &[Confirm, Confirm, Move(Left)]);
            let after = stats(&app);
            let msg = &app.world().resource::<StatusMessage>().0;
            let mut expected = r.stats;
            expected.gold -= 100;
            if msg.starts_with("Won ") {
                let gross = after.gold - expected.gold;
                assert!((80..400).contains(&gross));
                assert_eq!(
                    msg,
                    &format!("Won {gross} gold ({:+} after fee).", gross - 100)
                );
                expected.gold += gross;
            } else {
                let (kind, value, dst, range) = if after.health != r.stats.health {
                    (
                        "HP",
                        after.health - r.stats.health,
                        &mut expected.health,
                        200..800,
                    )
                } else if after.attack != r.stats.attack {
                    (
                        "ATK",
                        after.attack - r.stats.attack,
                        &mut expected.attack,
                        8..40,
                    )
                } else {
                    (
                        "DEF",
                        after.defense - r.stats.defense,
                        &mut expected.defense,
                        8..40,
                    )
                };
                assert!(range.contains(&value));
                assert_eq!(msg, &format!("Spent 100 gold: +{value} {kind}."));
                *dst += value;
            }
            assert_eq!(after, expected);
            send(&mut app, &[Confirm]);
            assert_eq!(stats(&app), after);
        }
        assert_eq!(state(&app), AppState::Playing);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&r.hero.at));
    }
}
