//! The F35 Dragon uses the same four-frame source door clip as the F20 gates.
//! Its logical gate is already gone on victory: this sprite never owns a tile.
use bevy::prelude::*;
use std::time::Duration;

use super::{TILE_PX, sprite_catalog::SpriteCatalog, tiles::tile_to_world};
use crate::game::{CurrentFloor, DragonGateOpened, Location, Player, TilePos};

const CLIP: &str = "vampire_gate_open";

#[derive(Component)]
pub(super) struct Opening {
    site: Location,
    started: Duration,
}

pub(super) fn present(
    mut commands: Commands,
    mut events: MessageReader<DragonGateOpened>,
    floor: Res<CurrentFloor>,
    time: Res<Time<Real>>, // A slow frame must not stretch a cosmetic clip.
    catalog: Res<SpriteCatalog>,
    player: Query<&TilePos, With<Player>>,
    mut openings: Query<(Entity, &Opening, &mut Sprite)>,
) {
    let new_gate = events.read().last().map(|cue| cue.0);
    if new_gate.is_none() && openings.is_empty() {
        return;
    }
    // Successful same-floor F9 is also a full cut. Drop both an in-flight
    // visual and any old cue in this frame; never replay on load or re-entry.
    let visible = |site: Location| {
        !floor.is_changed()
            && floor.0 == site.floor
            && player.single().is_ok_and(|at| *at != site.at)
    };
    if let Ok((entity, opening, mut sprite)) = openings.single_mut() {
        let frame = catalog.frames(CLIP).and_then(|(frames, fps)| {
            let elapsed = (time.elapsed() - opening.started).as_secs_f64();
            frames.get((elapsed * f64::from(fps)) as usize)
        });
        if visible(opening.site)
            && let (Some(atlas), Some(&frame)) = (&mut sprite.texture_atlas, frame)
        {
            atlas.index = frame;
        } else {
            commands.entity(entity).despawn();
        }
    } else if let Some(site) = new_gate.filter(|site| visible(*site))
        && let Some(sprite) = catalog.make_sprite(CLIP, TILE_PX)
    {
        commands.spawn((
            Opening {
                site,
                started: time.elapsed(),
            },
            sprite,
            Transform::from_translation(tile_to_world(site.at)),
        ));
    }
}
