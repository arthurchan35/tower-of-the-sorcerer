use super::*;
use crate::game::{
    Direction, GamePlugin, PlayerStats, StatusMessage, melee::Playback, save_slot::SaveSlot,
};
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
    sounds(app)
}

fn sounds(app: &mut App) -> Vec<TurnSound> {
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

// The F17 Apprentice Guard needs four hero attacks at 38 ATK. The three
// counterattacks deal zero at 52 DEF but still appear in the transcript.
fn guard(attack: i32, paced: bool) -> App {
    let mut app = app();
    if paced {
        app.init_resource::<Playback>();
    }
    let hero = position(&mut app, 17, 1, 3);
    app.world_mut().entity_mut(hero).insert(PlayerStats {
        attack,
        defense: 52,
        ..default()
    });
    app
}

fn advance(app: &mut App, millis: u64) -> Vec<TurnSound> {
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        millis,
    )));
    app.update();
    sounds(app)
}

fn press(app: &mut App, key: KeyCode) -> Vec<TurnSound> {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    sounds(app)
}

#[test]
fn each_displayed_attack_has_one_impact_even_after_stalls_and_on_zero_damage() {
    use TurnSound::PresentedStrike;
    let mut app = guard(38, true);
    assert!(step(&mut app, Direction::Left).is_empty());
    assert_eq!(voices(&mut app), 0);
    let ready = app.world().resource::<Playback>().0.as_ref().unwrap();
    assert!(ready.ready());
    assert_eq!(ready.displayed_hp(), (1000, 50));
    assert!(advance(&mut app, 239).is_empty());
    assert_eq!(advance(&mut app, 1), [PresentedStrike]);
    let clip = app.world().resource::<Clips>().melee.clone();
    assert_eq!(playing(&mut app).as_slice(), std::slice::from_ref(&clip));

    for i in 0..7 {
        let strike = app
            .world()
            .resource::<Playback>()
            .0
            .as_ref()
            .unwrap()
            .strike()
            .unwrap();
        assert_eq!(strike.hero_attacks, i % 2 == 0);
        assert_eq!(strike.damage, [16, 0, 16, 0, 16, 0, 2][i]);
        assert!(advance(&mut app, 80).is_empty()); // still holding this exact beat
        assert_eq!(
            app.world()
                .resource::<Playback>()
                .0
                .as_ref()
                .unwrap()
                .strike(),
            Some(strike)
        );
        let next = advance(&mut app, 1000); // must advance only one index, never burst
        if i < 6 {
            assert_eq!(next, [PresentedStrike]);
            assert_eq!(playing(&mut app).as_slice(), std::slice::from_ref(&clip));
        } else {
            assert!(next.is_empty()); // final hold finished, no phantom counter
            assert_eq!(voices(&mut app), 0);
        }
    }
    assert!(app.world().resource::<Playback>().0.is_none());
    assert!(advance(&mut app, 1000).is_empty());
}

fn f8_stance(app: &mut App) -> Entity {
    let hero = position(app, 8, 9, 6);
    app.world_mut().entity_mut(hero).insert(PlayerStats {
        health: 1172,
        attack: 26,
        defense: 20,
        gold: 106,
        ..default()
    });
    hero
}

#[test]
fn paced_game_emits_the_full_f8_sequence_without_an_audio_consumer() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, GamePlugin, InputPlugin))
        .init_resource::<Playback>()
        .init_resource::<ButtonInput<KeyCode>>();
    app.update();
    let hero = f8_stance(&mut app);
    assert!(step(&mut app, Direction::Left).is_empty());
    assert_eq!(advance(&mut app, 1000), [TurnSound::PresentedStrike]);
    for _ in 1..25 {
        assert_eq!(advance(&mut app, 200), [TurnSound::PresentedStrike]);
    }
    assert!(advance(&mut app, 300).is_empty());
    assert!(app.world().resource::<Playback>().0.is_none());
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((stats.health, stats.gold), (836, 118));
}

#[test]
fn one_hit_instant_and_refused_fights_are_distinct() {
    for (attack, paced, on_contact, after_ready) in [
        (100, true, None, Some(TurnSound::PresentedStrike)),
        (38, false, Some(TurnSound::Melee), None), // old instant consumer
        (22, true, None, None),                    // no penetration
    ] {
        let mut app = guard(attack, paced);
        assert_eq!(
            step(&mut app, Direction::Left),
            on_contact.into_iter().collect::<Vec<_>>()
        );
        assert_eq!(
            advance(&mut app, 240),
            after_ready.into_iter().collect::<Vec<_>>()
        );
        assert!(advance(&mut app, 1000).is_empty());
        assert!(
            app.world()
                .get_resource::<Playback>()
                .is_none_or(|p| p.0.is_none())
        );
    }
}

#[test]
fn failed_load_holds_without_an_impact_and_skip_discards_unseen_beats() {
    let mut app = guard(38, true);
    let slot = manual::Slot::new("strike-invalid");
    std::fs::write(&slot.0, b"invalid").unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    assert!(step(&mut app, Direction::Left).is_empty());
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)));
    assert!(press(&mut app, KeyCode::F9).is_empty());
    let battle = app.world().resource::<Playback>().0.as_ref().unwrap();
    assert!(battle.slot_error && battle.ready());
    assert_eq!(advance(&mut app, 1), [TurnSound::PresentedStrike]);
    assert!(
        app.world()
            .resource::<Playback>()
            .0
            .as_ref()
            .unwrap()
            .strike()
            .unwrap()
            .hero_attacks
    );
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1)));
    assert!(press(&mut app, KeyCode::Enter).is_empty());
    assert!(app.world().resource::<Playback>().0.is_none());
    assert!(advance(&mut app, 1000).is_empty());
}

#[cfg(not(feature = "dev-tools"))]
#[test]
fn same_floor_restore_stops_playback_and_f5_finishes_without_emitting_unseen_attacks() {
    let mut app = app();
    app.init_resource::<Playback>();
    f8_stance(&mut app); // A valid save before the early guard, no later story receipts required.
    let slot = manual::Slot::new("strike-boundary");
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    assert!(press(&mut app, KeyCode::F5).is_empty());
    let alive = std::fs::read(&slot.0).unwrap();
    assert!(step(&mut app, Direction::Left).is_empty());
    app.world_mut().write_message(TurnSound::PresentedStrike); // queued before same-frame F9
    press(&mut app, KeyCode::F9);
    assert_eq!(app.world().resource::<StatusMessage>().0, "Game loaded.");
    assert_eq!(app.world().resource::<CurrentFloor>().0, 8);
    assert_eq!(voices(&mut app), 0);
    assert!(app.world().resource::<Playback>().0.is_none());
    assert!(advance(&mut app, 1000).is_empty());
    assert!(step(&mut app, Direction::Left).is_empty());
    assert!(press(&mut app, KeyCode::F5).is_empty());
    assert!(app.world().resource::<Playback>().0.is_none());
    assert!(advance(&mut app, 1000).is_empty());
    assert_ne!(std::fs::read(&slot.0).unwrap(), alive);
}

#[test]
fn current_strike_replaces_oldest_only_if_ready_and_never_replays_when_asset_arrives() {
    let mut app = guard(38, true);
    let clip = app.world().resource::<Clips>().melee.clone();
    app.world_mut().write_message(TurnSound::Unlock);
    app.update();
    let first = app
        .world_mut()
        .query_filtered::<Entity, With<Voice>>()
        .single(app.world())
        .unwrap();
    for _ in 1..MAX_VOICES {
        app.world_mut().write_message(TurnSound::Pickup);
    }
    app.update();
    sounds(&mut app);
    let missing = app
        .world_mut()
        .resource_mut::<Assets<AudioSource>>()
        .remove(clip.id())
        .unwrap();
    assert!(step(&mut app, Direction::Left).is_empty());
    assert_eq!(advance(&mut app, 240), [TurnSound::PresentedStrike]);
    assert_eq!(voices(&mut app), MAX_VOICES);
    assert!(app.world().get_entity(first).is_ok()); // a missing clip cannot preempt a voice
    app.world_mut()
        .resource_mut::<Assets<AudioSource>>()
        .insert(clip.id(), missing)
        .unwrap();
    assert!(advance(&mut app, 10).is_empty());
    assert!(!playing(&mut app).contains(&clip)); // readiness didn't replay the missed attack
    assert_eq!(advance(&mut app, 160), [TurnSound::PresentedStrike]);
    assert!(app.world().get_entity(first).is_err());
    let active = playing(&mut app);
    assert_eq!(active.len(), MAX_VOICES);
    assert_eq!(active.iter().filter(|h| **h == clip).count(), 1);
}

#[test]
fn a_first_attack_can_preempt_same_frame_effects_but_a_non_strike_never_can() {
    let mut app = guard(38, true);
    assert!(step(&mut app, Direction::Left).is_empty());
    let pickup = app.world().resource::<Clips>().pickup.clone();
    let melee = app.world().resource::<Clips>().melee.clone();
    for _ in 0..MAX_VOICES {
        app.world_mut().write_message(TurnSound::Pickup);
    }
    let events = advance(&mut app, 240);
    assert_eq!(events.last(), Some(&TurnSound::PresentedStrike));
    let active = playing(&mut app);
    assert_eq!(active.len(), MAX_VOICES);
    assert_eq!(active.iter().filter(|s| **s == pickup).count(), 3);
    assert!(active.contains(&melee));
    app.world_mut().write_message(TurnSound::Unlock);
    advance(&mut app, 16);
    assert_eq!(playing(&mut app), active);
    let oldest = app
        .world_mut()
        .query_filtered::<Entity, With<Voice>>()
        .iter(app.world())
        .min()
        .unwrap();
    // These four voices started on the same update; break the tie consistently.
    assert_eq!(advance(&mut app, 160), [TurnSound::PresentedStrike]);
    assert!(app.world().get_entity(oldest).is_err());
    assert_eq!(voices(&mut app), MAX_VOICES);
}

#[cfg(feature = "dev-tools")]
#[test]
fn practice_contacts_never_emit_projected_or_aggregate_attacks() {
    use crate::{dev_tools::DevTools, game::TurnRules};
    for (invulnerable, no_clip) in [(true, false), (false, true)] {
        let mut app = guard(38, true);
        app.insert_resource(DevTools(TurnRules {
            invulnerable,
            no_clip,
        }));
        assert!(step(&mut app, Direction::Left).is_empty());
        assert!(advance(&mut app, 1000).is_empty());
        assert_eq!(voices(&mut app), 0);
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
