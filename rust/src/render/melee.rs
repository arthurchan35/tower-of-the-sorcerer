//! Show the two existing sprites at their own anchors, never a second actor.
use bevy::prelude::*;

use super::{
    animation::PassingKnight,
    tiles::{TileSprite, sync_floor_tiles},
};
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

type ActorFilter = Or<(With<Player>, With<TileSprite>, With<PassingKnight>)>;

type ActorParts<'a> = (
    Option<&'a TilePos>,
    &'a mut Visibility,
    Has<Player>,
    Has<PassingKnight>,
);

fn actors(playback: Res<Playback>, mut actors: Query<ActorParts, ActorFilter>) {
    if !playback.is_changed() {
        return;
    }
    for (at, mut visible, hero, knight) in &mut actors {
        if let Some(b) = &playback.0
            && (if hero {
                at == Some(&b.landing)
            } else if b.passing_knight() {
                knight
            } else {
                at == Some(&b.enemy.at)
            })
        {
            visible.set_if_neq(if b.strike().is_some_and(|s| s.hero_attacks) == hero {
                Visibility::Inherited
            } else {
                Visibility::Hidden
            });
        } else if hero || knight {
            visible.set_if_neq(Visibility::Inherited);
        }
    }
}
