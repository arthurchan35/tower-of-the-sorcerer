use super::*;

#[test]
fn manual_load_restores_door_on_same_floor_or_across_a_restart_and_keeps_the_scene_singletons() {
    use bevy::prelude::KeyCode::{ArrowLeft, ArrowRight, ArrowUp, F5, F9};
    use std::fs;
    use tower_of_the_sorcerer::game::{
        Location, PlayerStats, StatusMessage, TileChanged, save_slot::SaveSlot,
    };
    let slot = manual::Slot::new("scene");
    let app_with_slot = || {
        let mut app = game();
        app.insert_resource(SaveSlot::at(slot.0.clone()));
        app
    };
    let press = |app: &mut App, key| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        app.update();
    };
    let mut app = app_with_slot();
    press(&mut app, F9);
    assert_eq!(app.world().resource::<StatusMessage>().0, "No saved game.");
    for key in [ArrowUp, ArrowLeft, ArrowRight] {
        press(&mut app, key);
    }
    press(&mut app, F5);
    #[cfg(not(feature = "dev-tools"))]
    {
        assert_eq!(app.world().resource::<StatusMessage>().0, "Game saved.");
        let json = |s: &[u8]| serde_json::from_slice::<serde_json::Value>(s).unwrap();
        let mut expected = json(manual::V1);
        expected["content"] = "tower-f01-f50-v18".into();
        assert_eq!(json(&fs::read(&slot.0).unwrap()), expected);
    }
    #[cfg(feature = "dev-tools")]
    {
        assert!(!slot.0.exists());
    }
    // Test upgrading the actual previous revision through the bound F9 input.
    fs::write(&slot.0, manual::V1).unwrap();

    let hero = singleton::<With<Player>>(app.world_mut());
    let fixed = |w: &mut World| {
        [
            singleton::<With<Camera2d>>(w),
            singleton::<With<StatsLabel>>(w),
            singleton::<With<StatusLabel>>(w),
        ]
    };
    let fixed_ids = fixed(app.world_mut());
    let door: TilePos = [5, 2].into();
    press(&mut app, ArrowUp);
    let open = tile_entities(app.world_mut());
    assert!(!open.contains_key(&door));
    assert!(app.world().get::<TileTransition>(hero).is_some());
    // Neither stale movement nor view messages should be applied after this cut.
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.world_mut()
        .write_message(TileChanged(Location { floor: 1, at: door }));
    press(&mut app, F9);
    assert_eq!(
        fs::read(&slot.0).unwrap(),
        manual::V1,
        "loading must not rewrite the slot"
    );
    let loaded = tile_entities(app.world_mut());
    assert!(loaded.contains_key(&door));
    assert!(!loaded.contains_key(&[4, 1].into()));
    assert!(
        loaded
            .values()
            .all(|id| !open.values().any(|old| old == id))
    );
    assert_eq!(fixed(app.world_mut()), fixed_ids);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().yellow_keys, 1);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 1].into()));
    assert_eq!(
        app.world().get::<Transform>(hero).unwrap().translation,
        tile_to_world([5, 1].into()).with_z(1.)
    );
    assert!(
        app.world().get::<TileTransition>(hero).is_none()
            && app.world().get::<SpriteAnimation>(hero).is_none()
    );
    press(&mut app, ArrowUp);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().yellow_keys, 0);
    drop(app);

    let mut app = app_with_slot();
    let hero = singleton::<With<Player>>(app.world_mut());
    let fixed_ids = fixed(app.world_mut());
    app.insert_resource(CurrentFloor(2));
    app.world_mut().entity_mut(hero).insert(TilePos::new(0, 9));
    app.update();
    press(&mut app, F9);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 1);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().yellow_keys, 1);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 1].into()));
    assert_eq!(fixed(app.world_mut()), fixed_ids);
    assert!(tile_entities(app.world_mut()).contains_key(&door));

    for corrupt in [
        b"truncated".to_vec(),
        vec![b' '; 1024 * 1024 + 1],
        String::from_utf8(manual::V1.to_vec())
            .unwrap()
            .replace("dormant", "guards")
            .into_bytes(),
    ] {
        fs::write(&slot.0, &corrupt).unwrap();
        let tiles = tile_entities(app.world_mut());
        press(&mut app, F9);
        assert!(
            app.world()
                .resource::<StatusMessage>()
                .0
                .starts_with("Load failed:")
        );
        assert_eq!(fs::read(&slot.0).unwrap(), corrupt);
        assert_eq!(tile_entities(app.world_mut()), tiles);
        assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().yellow_keys, 1);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 1].into()));
    }
}

#[test]
fn modal_and_game_over_do_not_read_or_replace_the_slot() {
    use std::fs;
    use tower_of_the_sorcerer::{
        app_state::AppState,
        game::{StatusMessage, save_slot::SaveSlot, story::StoryBeat},
    };
    let slot = manual::Slot::new("modal");
    let mut app = game();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    fs::write(&slot.0, manual::V1).unwrap();
    for state in [AppState::Dialogue(StoryBeat::Ambush), AppState::GameOver] {
        app.world_mut()
            .resource_mut::<NextState<AppState>>()
            .set(state);
        for key in [KeyCode::F5, KeyCode::F9] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            app.update();
            assert_eq!(app.world().resource::<State<AppState>>().get(), &state);
            let hero = singleton::<With<Player>>(app.world_mut());
            assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 0].into()));
            assert!(
                app.world()
                    .resource::<StatusMessage>()
                    .0
                    .contains("Finish the current scene")
            );
            assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
        }
    }
}
