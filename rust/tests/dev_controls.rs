// Actual input, game, and optional tools schedules, without a display.
use bevy::{prelude::*, state::app::StatesPlugin};
use tower_of_the_sorcerer::{
    game::{GamePlugin, Player, TilePos},
    input::InputPlugin,
};

fn game() -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((GamePlugin, InputPlugin));
    #[cfg(feature = "dev-tools")]
    app.add_plugins(tower_of_the_sorcerer::dev_tools::DevToolsPlugin);
    app.update();
    app
}

fn press(app: &mut App, keys: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    input.reset_all();
    for &key in keys {
        input.press(key);
    }
    app.update();
}

fn player(app: &mut App) -> TilePos {
    let world = app.world_mut();
    *world
        .query_filtered::<&TilePos, With<Player>>()
        .single(world)
        .unwrap()
}

fn badge(app: &mut App) -> Option<String> {
    let world = app.world_mut();
    world
        .query::<&Text>()
        .iter(world)
        .find(|text| text.0.starts_with("DEV "))
        .map(|text| text.0.clone())
}

#[cfg(not(feature = "dev-tools"))]
#[test]
fn default_build_ignores_developer_hotkeys() {
    use KeyCode::{ArrowLeft, F6, F7};
    let mut app = game();
    press(&mut app, &[ArrowLeft]);
    press(&mut app, &[F6, F7, ArrowLeft]);
    assert_eq!(player(&mut app), TilePos::new(4, 0), "walked into a wall");
    assert!(badge(&mut app).is_none());
}

#[cfg(feature = "dev-tools")]
#[test]
fn toggles_precede_movement_and_cannot_disable_no_clip_inside_a_wall() {
    use KeyCode::{ArrowLeft, ArrowRight, F6, F7};
    use tower_of_the_sorcerer::{app_state::AppState, game::StatusMessage};

    let mut app = game();
    let initial = badge(&mut app).unwrap();
    assert!(initial.contains("Invulnerability: OFF") && initial.contains("No-clip: OFF"));
    press(&mut app, &[ArrowLeft]);
    press(&mut app, &[F6, ArrowLeft]);
    assert_eq!(
        player(&mut app),
        TilePos::new(4, 0),
        "invulnerability must not enable phasing"
    );
    press(&mut app, &[F7, ArrowLeft]);
    assert_eq!(player(&mut app), TilePos::new(3, 0));
    let both_on = badge(&mut app).unwrap();
    assert!(both_on.contains("Invulnerability: ON") && both_on.contains("No-clip: ON"));
    // Key remains held, but no new edge or move occurred.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    app.update();
    assert_eq!(player(&mut app), TilePos::new(3, 0));
    assert_eq!(badge(&mut app).unwrap(), both_on);
    press(&mut app, &[F7]);
    assert_eq!(badge(&mut app).unwrap(), both_on);
    assert_eq!(
        app.world().resource::<StatusMessage>().0,
        "Step onto open ground first."
    );
    press(&mut app, &[ArrowRight]);
    press(&mut app, &[F7, ArrowLeft]);
    assert_eq!(player(&mut app), TilePos::new(4, 0));
    assert!(badge(&mut app).unwrap().contains("No-clip: OFF"));

    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::GameOver);
    press(&mut app, &[F6, F7]);
    let stopped = badge(&mut app).unwrap();
    assert!(stopped.contains("Invulnerability: ON") && stopped.contains("No-clip: OFF"));
}

#[cfg(feature = "dev-tools")]
#[path = "support/manual.rs"]
mod manual;

#[cfg(feature = "dev-tools")]
#[test]
fn dev_build_never_writes_and_loading_a_normal_slot_resets_both_tools() {
    use KeyCode::*;
    use std::fs;
    use tower_of_the_sorcerer::game::{StatusMessage, save_slot::SaveSlot};
    let slot = manual::Slot::new("dev");
    let mut app = game();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    press(&mut app, &[F5]);
    assert!(!slot.0.exists());
    fs::write(&slot.0, manual::V1).unwrap();
    for _ in 0..3 {
        press(&mut app, &[F6, F7]);
        press(&mut app, &[F5]);
        assert_eq!(
            app.world().resource::<StatusMessage>().0,
            "Save disabled in dev-tools builds."
        );
        assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
    }
    assert!(badge(&mut app).unwrap().contains("No-clip: ON"));
    press(&mut app, &[F9, ArrowDown]);
    assert_eq!(player(&mut app), [5, 1].into());
    let after = badge(&mut app).unwrap();
    assert!(after.contains("Invulnerability: OFF") && after.contains("No-clip: OFF"));
    assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
}
