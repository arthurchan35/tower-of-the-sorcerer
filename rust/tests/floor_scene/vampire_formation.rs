use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, StatusMessage, save_slot::SaveSlot, story::StoryBeat},
};

#[test]
fn the_eight_original_sprites_converge_before_one_boss_and_a_fresh_confirm() {
    use TurnIntent::{Confirm, Move};
    let mut app = game();
    let slot = manual::Slot::new("f20-formation");
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_millis(150),
    ));
    let hero = singleton::<With<Player>>(app.world_mut());
    let center = TilePos::new(5, 5);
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
    app.world_mut().write_message(Move(Direction::Up));
    app.update();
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
