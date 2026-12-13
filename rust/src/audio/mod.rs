//! Optional presentation of manual turn results. No audio backend is needed for game rules.
use std::time::Duration;

use bevy::{audio::Volume, prelude::*};

use crate::game::{CurrentFloor, GameTurn, StairArrival, TurnSound};

pub struct TurnAudioPlugin;

impl Plugin for TurnAudioPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Startup, load_clips)
            .add_systems(Update, play_committed.after(GameTurn));
    }
}

#[derive(Resource)]
struct Clips {
    unlock: Handle<AudioSource>,
    pickup: Handle<AudioSource>,
    melee: Handle<AudioSource>,
    stairs: Handle<AudioSource>,
}

fn load_clips(mut commands: Commands, server: Res<AssetServer>) {
    commands.insert_resource(Clips {
        unlock: server.load("audio/unlock.wav"),
        pickup: server.load("audio/pickup.wav"),
        melee: server.load("audio/melee.wav"),
        stairs: server.load("audio/stairs.wav"),
    });
}

// Bevy's DESPAWN removes finished sinks; without an output device there is no sink.
#[derive(Component)]
struct Voice {
    expires: Duration,
}
const MAX_VOICES: usize = 4;
const VOICE_TTL: Duration = Duration::from_millis(500);

fn play_committed(
    mut commands: Commands,
    mut cues: MessageReader<TurnSound>,
    (floor, mut stair): (Res<CurrentFloor>, ResMut<StairArrival>),
    time: Res<Time<Real>>,
    (clips, assets): (Res<Clips>, Res<Assets<AudioSource>>),
    voices: Query<(Entity, &Voice)>,
    mut live: Local<Vec<(Duration, Entity)>>,
) {
    let now = time.elapsed();
    let cut = floor.is_changed();
    live.clear();
    for (entity, voice) in &voices {
        if cut || now >= voice.expires {
            commands.entity(entity).despawn();
        } else {
            live.push((voice.expires, entity));
        }
    }
    if cut {
        cues.clear();
    }
    let arrival = stair
        .take_for_cut(cut, floor.0)
        .then_some((&clips.stairs, false));
    let ordinary = cues.read().map(|cue| match cue {
        TurnSound::Unlock => (&clips.unlock, false),
        TurnSound::Pickup => (&clips.pickup, false),
        TurnSound::Melee => (&clips.melee, false),
        TurnSound::PresentedStrike => (&clips.melee, true),
    });
    for (clip, strike) in arrival.into_iter().chain(ordinary) {
        if !assets.contains(clip.id()) {
            continue; // Played now or not at all; never replay a missed beat.
        }
        if live.len() >= MAX_VOICES {
            if !strike {
                continue;
            }
            // Keep the attack in sync with the screen without growing the voice pool.
            let oldest = live.iter().enumerate().min_by_key(|(_, v)| **v).unwrap().0;
            commands.entity(live.swap_remove(oldest).1).despawn();
        }
        let expires = now + VOICE_TTL;
        let entity = commands
            .spawn((
                AudioPlayer::new(clip.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.48)),
                Voice { expires },
            ))
            .id();
        live.push((expires, entity));
    }
}

#[cfg(test)]
mod tests;
