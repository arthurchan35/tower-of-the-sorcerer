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
        stairs: clip(),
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

fn position(app: &mut App, floor: i32, col: i32, row: i32) -> Entity {
    use crate::game::{Player, TilePos};
    let w = app.world_mut();
    let hero = w
        .query_filtered::<Entity, With<Player>>()
        .single(w)
        .unwrap();
    w.entity_mut(hero).insert(TilePos::new(col, row));
    app.insert_resource(CurrentFloor(floor));
    app.update();
    hero
}

fn playing(app: &mut App) -> Vec<Handle<AudioSource>> {
    let w = app.world_mut();
    w.query_filtered::<&AudioPlayer, With<Voice>>()
        .iter(w)
        .map(|p| p.0.clone())
        .collect()
}

#[test]
fn only_the_new_physical_stair_survives_the_scene_cut() {
    use Direction::{Left, Up};
    let mut app = app();
    position(&mut app, 1, 1, 10);
    let stair = app.world().resource::<Clips>().stairs.clone();
    app.world_mut().write_message(TurnSound::Pickup);
    app.update();
    assert_eq!(voices(&mut app), 1);
    app.world_mut().write_message(TurnSound::Melee); // stale queued sound
    for dir in [Left, Up] {
        app.world_mut().write_message(TurnIntent::Move(dir));
    }
    app.update(); // second arrow belonged to the discarded scene
    assert_eq!(app.world().resource::<CurrentFloor>().0, 2);
    assert_eq!(playing(&mut app).as_slice(), std::slice::from_ref(&stair));
    let first = app
        .world_mut()
        .query_filtered::<Entity, With<Voice>>()
        .single(app.world())
        .unwrap();
    step(&mut app, Up); // rapid, legitimate return replaces the previous voice
    assert_eq!(app.world().resource::<CurrentFloor>().0, 1);
    assert_eq!(playing(&mut app), [stair]);
    assert!(app.world().get_entity(first).is_err());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(VOICE_TTL));
    app.update();
    assert_eq!(voices(&mut app), 0);
    app.update();
    assert_eq!(voices(&mut app), 0);
}

#[test]
fn unloaded_stairs_and_checkpoint_input_are_never_replayed() {
    use Direction::{Left, Up};
    let mut app = app();
    position(&mut app, 1, 1, 10);
    let stair = app.world().resource::<Clips>().stairs.clone();
    let absent = app
        .world_mut()
        .resource_mut::<Assets<AudioSource>>()
        .remove(stair.id())
        .unwrap();
    step(&mut app, Left);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 2);
    assert_eq!(voices(&mut app), 0);
    app.world_mut()
        .resource_mut::<Assets<AudioSource>>()
        .insert(stair.id(), absent)
        .unwrap();
    app.update();
    assert_eq!(voices(&mut app), 0);

    let slot = manual::Slot::new("stairs-restore");
    std::fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F9);
    step(&mut app, Up); // would have been a real stair on the discarded F2
    assert_eq!(app.world().resource::<CurrentFloor>().0, 1);
    assert_eq!(app.world().resource::<StatusMessage>().0, "Game loaded.");
    assert_eq!(voices(&mut app), 0);
}

#[test]
fn standing_beside_a_stair_does_not_predict_a_successful_arrival() {
    let mut app = app();
    position(&mut app, 20, 5, 9);
    step(&mut app, Direction::Up); // unlinked F20 exit
    assert_eq!(app.world().resource::<CurrentFloor>().0, 20);
    assert_eq!(voices(&mut app), 0);
}

#[cfg(feature = "dev-tools")]
#[test]
fn neither_active_practice_power_plays_a_real_stair() {
    use crate::{dev_tools::DevTools, game::TurnRules};
    for (invulnerable, no_clip) in [(true, false), (false, true)] {
        let mut app = app();
        position(&mut app, 1, 1, 10);
        app.insert_resource(DevTools(TurnRules {
            invulnerable,
            no_clip,
        }));
        step(&mut app, Direction::Left);
        assert_eq!(app.world().resource::<CurrentFloor>().0, 2);
        assert_eq!(voices(&mut app), 0);
    }
}
