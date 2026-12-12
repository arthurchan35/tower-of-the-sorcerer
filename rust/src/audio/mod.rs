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
    clips: Res<Clips>,
    assets: Res<Assets<AudioSource>>,
    voices: Query<(Entity, &Voice)>,
) {
    let now = time.elapsed();
    let cut = floor.is_changed();
    let mut live = 0;
    for (entity, voice) in &voices {
        if cut || now >= voice.expires {
            commands.entity(entity).despawn();
        } else {
            live += 1;
        }
    }
    if cut {
        cues.clear();
    }
    let arrival = stair.take_for_cut(cut, floor.0).then_some(&clips.stairs);
    let ordinary = cues.read().map(|cue| match cue {
        TurnSound::Unlock => &clips.unlock,
        TurnSound::Pickup => &clips.pickup,
        TurnSound::Melee => &clips.melee,
    });
    for clip in arrival.into_iter().chain(ordinary) {
        if live < MAX_VOICES && assets.contains(clip.id()) {
            commands.spawn((
                AudioPlayer::new(clip.clone()),
                PlaybackSettings::DESPAWN.with_volume(Volume::Linear(0.48)),
                Voice {
                    expires: now + VOICE_TTL,
                },
            ));
            live += 1;
        }
    }
}

#[cfg(test)]
mod tests;
