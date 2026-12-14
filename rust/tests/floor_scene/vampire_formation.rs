use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, StatusMessage, save_slot::SaveSlot, story::StoryBeat},
};

fn pay_red_door(tag: &str, playback: bool) -> (App, manual::Slot, Entity) {
    let mut app = game_with_melee(playback);
    let slot = manual::Slot::new(tag);
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_millis(150),
    ));
    let hero = singleton::<With<Player>>(app.world_mut());
    let stats = PlayerStats {
        health: 1971,
        attack: 75,
        defense: 126,
        gold: 395,
        red_keys: 1,
        has_cross: true,
        ..default()
    };
    app.insert_resource(CurrentFloor(20));
    app.world_mut()
        .entity_mut(hero)
        .insert((TilePos::new(5, 1), stats));
    app.update();
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    (app, slot, hero)
}

#[test]
fn the_eight_original_sprites_converge_before_one_boss_and_a_fresh_confirm() {
    use TurnIntent::{Confirm, Move};
    let (mut app, slot, hero) = pay_red_door("f20-formation", false);
    let center = TilePos::new(5, 5);
    let ring = tile_entities(app.world_mut());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 2)));
    let paid = *app.world().get::<PlayerStats>(hero).unwrap();
    let key = |app: &mut App, k| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(k)
    };
    let release = |app: &mut App| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all()
    };
    let state = |app: &App| **app.world().resource::<State<AppState>>();
    for intent in [Move(Direction::Up), Confirm, Move(Direction::Down)] {
        app.world_mut().write_message(intent);
    }
    app.update();
    for frame in 1..=3 {
        if frame == 2 {
            key(&mut app, KeyCode::F5);
        }
        if frame == 3 {
            key(&mut app, KeyCode::F9);
        }
        for intent in [
            Confirm,
            Move(Direction::Down),
            TurnIntent::UseMirror,
            TurnIntent::DrinkHolyWater,
        ] {
            app.world_mut().write_message(intent);
        }
        app.update();
        if frame > 1 {
            assert!(
                app.world()
                    .resource::<StatusMessage>()
                    .0
                    .starts_with("Finish the current scene")
            );
            assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
        }
        release(&mut app);
        assert_eq!(state(&app), AppState::VampireFormation);
        assert_eq!(tile_entities(app.world_mut()), ring);
        for x in 4..=6 {
            for y in 4..=6 {
                let at = TilePos::new(x, y);
                if at == center {
                    continue;
                }
                let actor = ring[&at];
                assert!(app.world().get::<SpriteAnimation>(actor).is_some());
                let frames = if x == 5 || y == 5 { 2.0 } else { 4.0 };
                let p =
                    tile_to_world(at).lerp(tile_to_world(center), (frame as f32 / frames).min(1.0));
                let actual = app
                    .world()
                    .get::<Transform>(actor)
                    .unwrap()
                    .translation
                    .truncate();
                assert!(actual.abs_diff_eq(p.truncate(), 1e-4));
            }
        }
        assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 3)));
        assert_eq!(app.world().get::<PlayerStats>(hero), Some(&paid));
    }
    // Press on the terminal frame and keep holding into the intro (no second edge).
    key(&mut app, KeyCode::Enter);
    app.world_mut().write_message(Confirm);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    app.update();
    let intro = AppState::Dialogue(StoryBeat::VampireIntro);
    assert_eq!(state(&app), intro);
    let after = tile_entities(app.world_mut());
    assert!(after.contains_key(&center) && after.contains_key(&TilePos::new(5, 2)));
    for (&at, &id) in &ring {
        if (4..=6).contains(&at.col) && (4..=6).contains(&at.row) && at != center {
            assert!(app.world().get_entity(id).is_err() && !after.contains_key(&at));
        }
    }
    for k in [KeyCode::F5, KeyCode::F9] {
        key(&mut app, k);
        app.world_mut().write_message(Move(Direction::Down));
        app.update();
        release(&mut app);
        assert_eq!(state(&app), intro);
        assert!(
            app.world()
                .resource::<StatusMessage>()
                .0
                .starts_with("Finish the current scene")
        );
        assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
    }
    key(&mut app, KeyCode::Enter);
    app.update();
    release(&mut app);
    app.update();
    assert_eq!(state(&app), AppState::Playing);
    app.world_mut().write_message(Move(Direction::Down));
    app.update();
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 3)));
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&paid));
    assert_eq!(tile_entities(app.world_mut()), after);
}

#[test]
fn both_gate_sprites_open_once_without_releasing_a_turn_or_checkpoint() {
    use TurnIntent::{Confirm, Move};
    use tower_of_the_sorcerer::{
        game::{
            Blocker, Tile,
            VampireVictoryCue::{Disbelief, Warning},
        },
        render::hud::DialogueLabel,
    };
    for (tag, dt, playback) in [
        ("f20-victory", 84, false),
        ("f20-rapid-confirm", 8, false),
        ("f20-shown-strikes", 84, true),
    ] {
        let (mut app, slot, hero) = pay_red_door(tag, playback);
        let intent = |app: &mut App, i| {
            app.world_mut().write_message(i);
        };
        let up = Move(Direction::Up);
        intent(&mut app, up);
        app.update();
        for _ in 0..6 {
            app.update();
        }
        assert_eq!(
            **app.world().resource::<State<AppState>>(),
            AppState::Dialogue(StoryBeat::VampireIntro)
        );
        intent(&mut app, Confirm);
        app.update();
        intent(&mut app, up);
        app.update();
        let before = tile_entities(app.world_mut());
        let gates = [TilePos::new(5, 2), TilePos::new(5, 8)];
        let label = singleton::<With<DialogueLabel>>(app.world_mut());
        let line = |app: &App, cue| {
            assert_eq!(
                app.world().get::<Visibility>(label),
                Some(&Visibility::Visible)
            );
            assert!(shows_spoken(
                app.world().get::<Text>(label).unwrap(),
                StoryBeat::VampireVictory(cue)
            ));
        };
        let check = |app: &App, frame: Option<usize>| {
            let world = app.world();
            assert_eq!(world.get::<TilePos>(hero), Some(&TilePos::new(5, 5)));
            let stats = world.get::<PlayerStats>(hero).unwrap();
            assert_eq!((stats.health, stats.gold, stats.yellow_keys), (219, 539, 0));
            let board = world.resource::<Tower>().floor(20);
            for at in gates {
                assert_eq!(board.get(at), Some(&Tile::Blocker(Blocker::MagicDoor)));
                let e = before[&at];
                assert_eq!(
                    *world.get::<Visibility>(e).unwrap() == Visibility::Hidden,
                    frame.is_none()
                );
                if let Some(i) = frame {
                    assert_eq!(
                        world
                            .get::<Sprite>(e)
                            .unwrap()
                            .texture_atlas
                            .as_ref()
                            .unwrap()
                            .index,
                        i
                    );
                }
            }
            assert!(board.get(TilePos::new(5, 5)).is_none());
            for x in 4..=6 {
                for at in [
                    TilePos::new(x, 3),
                    TilePos::new(x, 7),
                    TilePos::new(3, x),
                    TilePos::new(7, x),
                ] {
                    assert!(board.get(at).is_none());
                }
            }
        };
        let press = |app: &mut App, key| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key)
        };
        let reset = |app: &mut App| {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all()
        };
        let blocked_io = |app: &mut App, key| {
            press(app, key);
            for i in [Confirm, Move(Direction::Down), TurnIntent::UseMirror] {
                intent(app, i);
            }
            app.update();
            reset(app);
            assert!(
                app.world()
                    .resource::<StatusMessage>()
                    .0
                    .starts_with("Finish the current scene")
            );
            assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
        };
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(dt),
        ));
        for i in [up, Confirm, Move(Direction::Down)] {
            intent(&mut app, i);
        }
        app.update(); // Real combat, including the contact frame before StateTransition.
        if playback {
            let closed = app
                .world()
                .get::<Sprite>(before[&gates[0]])
                .unwrap()
                .texture_atlas
                .as_ref()
                .unwrap()
                .index;
            // Ready, every strike and the terminal hold keep BOTH gate sprites closed.
            for ms in std::iter::once(240).chain([160; 48]).chain([299, 1]) {
                check(&app, Some(closed));
                assert_eq!(
                    app.world().get::<Visibility>(label),
                    Some(&Visibility::Hidden)
                );
                app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                    Duration::from_millis(ms),
                ));
                app.update();
            }
            app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
                Duration::from_millis(dt),
            ));
        }
        line(&app, Disbelief);
        check(&app, Some(3));
        if dt == 84 {
            blocked_io(&mut app, KeyCode::F5);
            check(&app, Some(7));
            blocked_io(&mut app, KeyCode::F9);
            check(&app, Some(11));
        }
        press(&mut app, KeyCode::Enter);
        intent(&mut app, Confirm);
        intent(&mut app, Move(Direction::Left));
        app.update();
        line(&app, Warning);
        check(&app, Some(if dt == 84 { 15 } else { 3 }));
        // Keep pressing the same Enter, removing its edge but not its held state.
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
        app.update();
        line(&app, Warning);
        check(&app, if dt == 84 { None } else { Some(3) });
        reset(&mut app);
        if dt == 84 {
            for k in [KeyCode::F5, KeyCode::F9] {
                blocked_io(&mut app, k);
                line(&app, Warning);
                check(&app, None);
            }
        }
        // Two fresh confirmations suffice even when the cosmetic clip has hardly started.
        press(&mut app, KeyCode::Enter);
        intent(&mut app, Confirm);
        intent(&mut app, Move(Direction::Down));
        app.update();
        assert_eq!(
            app.world().get::<Visibility>(label),
            Some(&Visibility::Hidden)
        );
        reset(&mut app);
        app.update();
        assert_eq!(
            **app.world().resource::<State<AppState>>(),
            AppState::Playing
        );
        assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 5)));
        let tiles = tile_entities(app.world_mut());
        assert!(gates.iter().all(|p| !tiles.contains_key(p)));
        for x in 4..=6 {
            assert!(
                [
                    TilePos::new(x, 3),
                    TilePos::new(x, 7),
                    TilePos::new(3, x),
                    TilePos::new(7, x)
                ]
                .iter()
                .all(|p| tiles.contains_key(p))
            );
        }
    }
}
