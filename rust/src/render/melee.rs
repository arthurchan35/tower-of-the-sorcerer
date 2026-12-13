//! Show the two existing sprites at their own anchors, never a second actor.
use bevy::prelude::*;

use super::tiles::{TileSprite, sync_floor_tiles};
use crate::game::{GameTurn, Player, TilePos, melee::Playback};

/// Opt into paced physical fights when there is an actual presentation
/// consumer. Pure rules and a headless GamePlugin remain synchronous.
pub struct MeleePresentationPlugin;

impl Plugin for MeleePresentationPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Playback>()
            .add_systems(Update, actors.after(sync_floor_tiles).after(GameTurn));
    }
}

pub(super) fn opening(playback: Option<Res<Playback>>) -> bool {
    playback.is_some_and(|p| p.is_changed() && p.0.as_ref().is_some_and(|b| b.ready()))
}

type ActorFilter = Or<(With<Player>, With<TileSprite>)>;

fn actors(
    playback: Res<Playback>,
    mut actors: Query<(&TilePos, &mut Visibility, Has<Player>), ActorFilter>,
) {
    if !playback.is_changed() {
        return;
    }
    for (&at, mut visible, hero) in &mut actors {
        if let Some(b) = &playback.0
            && at == if hero { b.landing } else { b.enemy.at }
        {
            visible.set_if_neq(if b.strike().is_some_and(|s| s.hero_attacks) == hero {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        } else if hero {
            visible.set_if_neq(Visibility::Inherited);
        }
    }
}
