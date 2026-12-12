//! Project the cutscene onto the *existing* two map sprites. Their TilePos
//! remains canonical; normal tile reconciliation owns both ends of the handoff.
use super::{
    sprite_catalog::SpriteCatalog,
    tiles::{TileSprite, tile_to_world},
};
use crate::game::{CurrentFloor, TilePos, Tower, tunnel};
use bevy::prelude::*;

pub(super) fn present(
    tower: Res<Tower>,
    floor: Res<CurrentFloor>,
    catalog: Res<SpriteCatalog>,
    mut tiles: Query<(&TilePos, &mut Sprite, &mut Transform, &mut Visibility), With<TileSprite>>,
) {
    let Some(pose) = tunnel::pose(&tower, floor.0) else {
        return;
    };
    for (&at, mut sprite, mut transform, mut visibility) in &mut tiles {
        if Some(at) == pose.wall {
            if let Some(index) = pose.frame {
                let (frames, _) = catalog
                    .frames("prison_wall_open")
                    .expect("bundled prison wall clip");
                if let Some(atlas) = sprite.texture_atlas.as_mut() {
                    atlas.index = frames[index];
                }
            } else {
                visibility.set_if_neq(Visibility::Hidden);
            }
        } else if at == pose.actor {
            transform.translation =
                tile_to_world(pose.from).lerp(tile_to_world(pose.to), pose.progress);
            if pose.wall.is_none() {
                transform.translation.z = 0.5; // Draw over, not instead of, the real stair.
                sprite.color.set_alpha(pose.alpha);
            }
        }
    }
}
