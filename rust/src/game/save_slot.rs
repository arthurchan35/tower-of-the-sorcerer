//! F5/F9 are scene-boundary operations, not turns. The file is parsed and
//! checked in a new world model before the live model or presentation changes.
mod file;

use anyhow::Result;
use bevy::{ecs::system::SystemParam, prelude::*};
use std::path::{Path, PathBuf};

#[cfg(not(feature = "dev-tools"))]
use super::tower::checkpoint::Checkpoint;
use super::{CurrentFloor, Player, PlayerStats, StatusMessage, TileChanged, TilePos, Tower};
use crate::{app_state::AppState, input::TurnIntent};

#[derive(Resource)]
pub struct SaveSlot(Option<PathBuf>);

impl Default for SaveSlot {
    fn default() -> Self {
        Self(file::path())
    }
}

impl SaveSlot {
    /// Isolated slot for embedding or headless integration tests.
    pub fn at(path: PathBuf) -> Self {
        Self(Some(path))
    }
    fn path(&self) -> Result<&Path> {
        self.0
            .as_deref()
            .ok_or_else(|| anyhow::anyhow!("save location unavailable"))
    }
}

#[derive(SystemSet, Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct CheckpointInput;

pub(super) fn requested(keys: Option<Res<ButtonInput<KeyCode>>>) -> bool {
    keys.is_some_and(|k| k.just_pressed(KeyCode::F5) || k.just_pressed(KeyCode::F9))
}

#[derive(SystemParam)]
pub(super) struct Controls<'w> {
    state: Res<'w, State<AppState>>,
    next: ResMut<'w, NextState<AppState>>,
    keys: Res<'w, ButtonInput<KeyCode>>,
    intents: ResMut<'w, Messages<TurnIntent>>,
    tiles: ResMut<'w, Messages<TileChanged>>,
    dragon_gate: MessageWriter<'w, super::DragonGateOpened>,
    status: ResMut<'w, StatusMessage>,
    melee: Option<ResMut<'w, super::melee::Playback>>,
    #[cfg(feature = "dev-tools")]
    tools: Option<ResMut<'w, crate::dev_tools::DevTools>>,
}

pub(super) fn checkpoint_input(
    mut control: Controls,
    slot: Res<SaveSlot>,
    mut tower: ResMut<Tower>,
    mut floor: ResMut<CurrentFloor>,
    mut player: Query<(&mut TilePos, &mut PlayerStats), With<Player>>,
) {
    // A simultaneous direction or confirm cannot leak across the boundary.
    control.intents.clear();
    if tower.ambush.is_some() || tower.tunnel.is_some() || tower.finale.revealing() {
        // Keep this silent one-second beat still. A wrapped refusal in the
        // top HUD would resize the compact board in the middle of the fade.
        return;
    }
    let Ok((mut at, mut stats)) = player.single_mut() else {
        return;
    };
    let hero = super::Location {
        floor: floor.0,
        at: *at,
    };
    // The fight has resolved, but its unread credits still belong to the
    // presentation. No other finale scene may be interrupted by slot input.
    let pending_credits = *control.state.get() == AppState::Playing
        && control
            .melee
            .as_ref()
            .and_then(|p| p.0.as_ref())
            .is_some_and(|battle| battle.holds_final_credits(&tower, hero));
    if tower.knight_captain.active()
        || tower.vampire.is_transient()
        || tower.upper_thief.is_some()
        || tower.letter_thief.is_some()
        || tower.captain.thief_scene().is_some()
        || tower.demon.modal().is_some()
        || tower.farewell.is_some()
        || tower.gauntlet.is_some()
        || (tower.finale.active() && !pending_credits)
        || !matches!(
            control.state.get(),
            AppState::Playing | AppState::CampaignComplete
        )
        || !matches!(*control.next, NextState::Unchanged)
    {
        control.status.0 = "Finish the current scene before saving or loading.".into();
        return;
    }
    if control.keys.just_pressed(KeyCode::F9) {
        let staged = slot
            .path()
            .and_then(file::read)
            .and_then(|game| game.stage());
        if staged.is_err()
            && let Some(playback) = control.melee.as_mut()
            && let Some(b) = playback.0.as_mut()
        {
            b.slot_error = true;
        }
        match staged {
            Ok((next_tower, hero, next_stats)) => {
                let next_state = if next_tower.finale.complete() {
                    AppState::CampaignComplete
                } else {
                    AppState::Playing
                };
                if *control.state.get() != next_state {
                    control.next.set(next_state);
                }
                // A staged load supersedes the entire transient projection,
                // including its withheld tile updates, even on the same floor.
                if let Some(playback) = control.melee.as_mut()
                    && playback.0.is_some()
                {
                    playback.0 = None;
                }
                *tower = next_tower;
                // Unconditionally mark the floor changed: a same-floor load is a
                // full scene cut too, including an in-flight player interpolation.
                *floor = CurrentFloor(hero.floor);
                *at = hero.at;
                *stats = next_stats;
                control.tiles.clear();
                #[cfg(feature = "dev-tools")]
                if let Some(ref mut tools) = control.tools {
                    tools.0 = super::TurnRules::STANDARD;
                }
                control.status.0 = "Game loaded.".into();
            }
            Err(e)
                if e.downcast_ref::<std::io::Error>()
                    .is_some_and(|e| e.kind() == std::io::ErrorKind::NotFound) =>
            {
                control.status.0 = "No saved game.".into()
            }
            Err(e) => control.status.0 = format!("Load failed: {e}."),
        }
    } else {
        // F5 finishes presentation synchronously; only the canonical committed
        // world can be written. No deferred key and no partial-hit save.
        if let Some(playback) = control.melee.as_mut()
            && let Some(done) = playback.0.take()
        {
            done.finish(
                &mut control.tiles,
                &mut control.dragon_gate,
                &mut control.status,
                &mut control.next,
            );
            // A field win is stable now. A queued victory scene (or credits)
            // is still unread; finishing playback must not save past it.
            if matches!(*control.next, NextState::Pending(AppState::Dialogue(_))) {
                return;
            }
        }
        #[cfg(not(feature = "dev-tools"))]
        {
            let result = slot
                .path()
                .and_then(|p| file::write(p, &Checkpoint::capture(&tower, hero, *stats)?));
            control.status.0 = match result {
                Ok(()) => "Game saved.".into(),
                Err(e) => format!("Save failed: {e}."),
            };
        }
        // Compile out all write paths, not just saving while cheats are active.
        #[cfg(feature = "dev-tools")]
        {
            control.status.0 = "Save disabled in dev-tools builds.".into();
        }
    }
}
