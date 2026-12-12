//! Original local staging for the F3 cutscene. Figures are tracked atlas
//! silhouettes and the two spell bursts are procedural, not donor textures.
use bevy::prelude::*;

use super::{
    TILE_PX, animation::SpriteAnimation, sprite_catalog::SpriteCatalog, tiles::tile_to_world,
};
use crate::game::{
    CurrentFloor, TilePos, Tower,
    ambush::{self, Pose},
};

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(super) enum Part {
    Devil,
    Guard(i32, i32),
    Spark(i32, i32),
}

const PARTS: [Part; 9] = [
    Part::Devil,
    Part::Guard(0, 1),
    Part::Guard(-1, 0),
    Part::Guard(0, -1),
    Part::Guard(1, 0),
    Part::Spark(-1, 0),
    Part::Spark(1, 0),
    Part::Spark(0, 1),
    Part::Spark(0, -1),
];

impl Part {
    fn frame(self, scene: &Pose) -> Option<(Color, Transform)> {
        let at = |dx, dy| {
            tile_to_world(TilePos::new(scene.origin.col + dx, scene.origin.row + dy)).with_z(0.5)
        };
        Some(match self {
            Self::Devil => (
                Color::WHITE.with_alpha(scene.devil),
                Transform::from_translation(at(0, 2)),
            ),
            Self::Guard(dx, dy) => (
                Color::srgba(0.75, 0.56, 1., scene.guards?),
                Transform::from_translation(at(dx, dy)),
            ),
            Self::Spark(dx, dy) => {
                let age = scene.spell?;
                let axis = Vec2::new(dx as f32, dy as f32);
                // Four bright rays open out from the trapped hero, entirely inside his cell.
                let offset = axis * (0.07 + 0.30 * age) * TILE_PX;
                let mut transform =
                    Transform::from_translation((at(0, 0).truncate() + offset).extend(1.2));
                transform.scale = if dx != 0 {
                    Vec3::new(2.2, 1., 1.)
                } else {
                    Vec3::new(1., 2.2, 1.)
                };
                (Color::srgba(0.96, 0.78, 1., 1. - age * 0.8), transform)
            }
        })
    }
    fn key(self) -> Option<&'static str> {
        match self {
            Self::Devil => Some("vampire"),
            Self::Guard(..) => Some("high_mage"),
            Self::Spark(..) => None,
        }
    }
}

pub(super) fn present(
    mut commands: Commands,
    tower: Res<Tower>,
    floor: Res<CurrentFloor>,
    catalog: Res<SpriteCatalog>,
    mut live: Query<(Entity, &Part, &mut Sprite, &mut Transform)>,
) {
    let scene = ambush::pose(&tower, floor.0);
    let mut seen = [false; PARTS.len()];
    for (entity, &part, mut sprite, mut transform) in &mut live {
        let Some((color, pose)) = scene.as_ref().and_then(|s| part.frame(s)) else {
            commands.entity(entity).despawn();
            continue;
        };
        seen[PARTS
            .iter()
            .position(|p| *p == part)
            .expect("known ambush part")] = true;
        sprite.color = color;
        *transform = pose;
    }
    let Some(scene) = scene else {
        return;
    };
    for (i, part) in PARTS.into_iter().enumerate() {
        if seen[i] {
            continue;
        }
        let Some((color, pose)) = part.frame(&scene) else {
            continue;
        };
        let mut sprite = match part.key() {
            Some(key) => catalog
                .make_sprite(key, TILE_PX)
                .expect("bundled ambush silhouette"),
            None => Sprite::from_color(color, Vec2::splat(TILE_PX * 0.065)),
        };
        sprite.color = color;
        let mut entity = commands.spawn((part, sprite, pose));
        if let Some((frames, fps)) = part.key().and_then(|k| catalog.animation(k))
            && frames.len() > 1
            && fps > 0.
        {
            entity.insert(SpriteAnimation::new(frames, fps));
        }
    }
}
