use super::*;
use crate::game::{Direction, GamePlugin, StatusMessage, save_slot::SaveSlot};
use crate::input::{InputPlugin, TurnIntent};
use bevy::{state::app::StatesPlugin, time::TimeUpdateStrategy};

#[path = "../../tests/support/manual.rs"]
mod manual;

// Real game schedule, no audio device/plugin. Register only asset handles for the consumer.
fn app() -> App {
    let mut assets = Assets::<AudioSource>::default();
    let mut clip = || {
        assets.add(AudioSource {
            bytes: Vec::new().into(),
        })
    };
    let clips = Clips {
        unlock: clip(),
        pickup: clip(),
        melee: clip(),
    };
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin, InputPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            16,
        )))
        .insert_resource(clips)
        .insert_resource(assets)
        .init_resource::<ButtonInput<KeyCode>>()
        .add_systems(Update, play_committed.after(GameTurn));
    app.update();
    app
}

fn voices(app: &mut App) -> usize {
    let w = app.world_mut();
    w.query_filtered::<Entity, With<Voice>>().iter(w).count()
}

fn step(app: &mut App, direction: Direction) -> Vec<TurnSound> {
    app.world_mut().write_message(TurnIntent::Move(direction));
    app.update();
    app.world_mut()
        .resource_mut::<Messages<TurnSound>>()
        .drain()
        .collect()
}

#[test]
fn blank_game_accepts_only_real_turns_and_same_floor_f9_discards_audio() {
    use Direction::{Down, Left, Right, Up};
    let mut app = app();
    assert!(step(&mut app, Down).is_empty()); // outside the board
    assert!(step(&mut app, Up).is_empty());
    assert!(step(&mut app, Up).is_empty()); // locked yellow
    assert_eq!(step(&mut app, Left), [TurnSound::Pickup]);
    assert!(step(&mut app, Right).is_empty());
    assert_eq!(step(&mut app, Up), [TurnSound::Unlock]);
    assert_eq!(voices(&mut app), 2);

    // Accepted same-F1 v1 slot has a collected key; restoration must never play it again.
    let slot = manual::Slot::new("turn-sound-cut");
    std::fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F9);
    app.world_mut().write_message(TurnSound::Melee); // stale cue in the discarded scene
    app.world_mut().write_message(TurnIntent::Move(Up)); // old input must not reopen the door
    app.update();
    assert_eq!(app.world().resource::<StatusMessage>().0, "Game loaded.");
    assert_eq!(voices(&mut app), 0);
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    assert_eq!(voices(&mut app), 0);
}

#[test]
fn presenting_each_strike_keeps_the_one_existing_committed_sound() {
    use crate::game::{Player, PlayerStats, TilePos, melee::Playback};
    let mut app = app();
    app.init_resource::<Playback>()
        .insert_resource(CurrentFloor(17));
    let hero = app
        .world_mut()
        .query_filtered::<Entity, With<Player>>()
        .single(app.world())
        .unwrap();
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(1, 3),
        PlayerStats {
            attack: 38,
            defense: 52,
            ..default()
        },
    ));
    app.update();
    assert_eq!(step(&mut app, Direction::Left), [TurnSound::Melee]);
    assert_eq!(voices(&mut app), 1);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)));
    for _ in 0..8 {
        app.update();
        assert!(
            app.world_mut()
                .resource_mut::<Messages<TurnSound>>()
                .drain()
                .next()
                .is_none()
        );
        assert_eq!(voices(&mut app), 0); // The original cue expired, not restarted.
    }
}
#[test]
fn no_device_or_unready_asset_never_grows_a_queue() {
    let mut app = app();
    let absent = app.world().resource::<Clips>().pickup.clone();
    let detached = app
        .world_mut()
        .resource_mut::<Assets<AudioSource>>()
        .remove(absent.id())
        .unwrap();
    app.world_mut().write_message(TurnSound::Pickup);
    app.update();
    assert_eq!(voices(&mut app), 0);
    app.world_mut()
        .resource_mut::<Assets<AudioSource>>()
        .insert(absent.id(), detached)
        .unwrap();
    app.update();
    assert_eq!(voices(&mut app), 0); // asset arrived late, don't play the old cue

    for _ in 0..MAX_VOICES * 3 {
        app.world_mut().write_message(TurnSound::Melee);
    }
    app.update();
    assert_eq!(voices(&mut app), MAX_VOICES);
    app.insert_resource(TimeUpdateStrategy::ManualDuration(VOICE_TTL));
    app.update();
    assert_eq!(voices(&mut app), 0);
    app.update();
    assert_eq!(voices(&mut app), 0); // overflow wasn't held for later
}
