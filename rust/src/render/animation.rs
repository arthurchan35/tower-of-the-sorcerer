use bevy::prelude::*;

use crate::{
    app_state::AppState,
    game::{Player, TilePos, story::StoryBeat},
};

use super::{sprite_catalog::SpriteCatalog, tiles::tile_to_world};

/// Cycles an entity's `Sprite::texture_atlas.index` through a fixed list of
/// frames at a fixed rate. Removed by the caller when an animation should stop
/// (e.g. when the player finishes walking).
#[derive(Component)]
pub struct SpriteAnimation {
    pub frame_indices: Vec<usize>,
    pub seconds_per_frame: f32,
    elapsed: f32,
    current: usize,
}

impl SpriteAnimation {
    pub fn new(frame_indices: Vec<usize>, fps: f32) -> Self {
        let seconds_per_frame = if fps > 0.0 { 1.0 / fps } else { f32::INFINITY };
        Self {
            frame_indices,
            seconds_per_frame,
            elapsed: 0.0,
            current: 0,
        }
    }
}

/// Smoothly interpolates an entity's `Transform.translation` from `start` to
/// `target` over `duration` seconds. Used for the player's tile-to-tile slide.
#[derive(Component)]
pub struct TileTransition {
    pub start: Vec3,
    pub target: Vec3,
    pub elapsed: f32,
    pub duration: f32,
}

const PLAYER_WALK_DURATION: f32 = 0.18;

/// Tick `SpriteAnimation` timers and update each sprite's atlas index. Does
/// not touch `TextureAtlas::layout` — only the frame index changes.
pub fn animate_sprites(time: Res<Time>, mut q: Query<(&mut SpriteAnimation, &mut Sprite)>) {
    let dt = time.delta_secs();
    for (mut anim, mut sprite) in &mut q {
        if anim.frame_indices.len() <= 1 || !anim.seconds_per_frame.is_finite() {
            continue;
        }
        anim.elapsed += dt;
        while anim.elapsed >= anim.seconds_per_frame {
            anim.elapsed -= anim.seconds_per_frame;
            anim.current = (anim.current + 1) % anim.frame_indices.len();
        }
        if let Some(atlas) = sprite.texture_atlas.as_mut() {
            atlas.index = anim.frame_indices[anim.current];
        }
    }
}

/// A stair is a scene cut, even if a walk on the old floor was in flight.
pub fn snap_player(
    mut commands: Commands,
    catalog: Res<SpriteCatalog>,
    mut player: Query<(Entity, &TilePos, &mut Transform, &mut Sprite), With<Player>>,
) {
    let Ok((entity, &pos, mut tf, mut sprite)) = player.single_mut() else {
        return;
    };
    tf.translation = tile_to_world(pos).with_z(1.0);
    reset_player_pose(&mut commands, entity, &catalog, &mut sprite);
}

fn reset_player_pose(
    commands: &mut Commands,
    entity: Entity,
    catalog: &SpriteCatalog,
    sprite: &mut Sprite,
) {
    commands
        .entity(entity)
        .remove::<(TileTransition, SpriteAnimation)>();
    if let Some((frames, _)) = catalog.animation("player")
        && let (Some(&idle), Some(atlas)) = (frames.first(), sprite.texture_atlas.as_mut())
    {
        atlas.index = idle;
    }
}

/// On `Changed<TilePos>` for the Player, attach (or restart) a `TileTransition`
/// that slides the visual `Transform` from its current position to the new
/// tile's world position, and attach a walking `SpriteAnimation` so the legs
/// alternate during the slide.
pub fn start_player_walk(
    mut commands: Commands,
    catalog: Res<SpriteCatalog>,
    player: Query<
        (Entity, &TilePos, &Transform, Option<&TileTransition>),
        (With<Player>, Changed<TilePos>),
    >,
) {
    let Ok((entity, &pos, tf, existing)) = player.single() else {
        return;
    };
    let target = tile_to_world(pos).with_z(1.0);
    if (target - tf.translation).length_squared() < 0.01 {
        return; // first-frame add: visual is already at the right tile
    }
    commands.entity(entity).insert(TileTransition {
        start: tf.translation,
        target,
        elapsed: 0.0,
        duration: PLAYER_WALK_DURATION,
    });
    if existing.is_none() {
        if let Some((frames, fps)) = catalog.animation("player_walk") {
            commands
                .entity(entity)
                .insert(SpriteAnimation::new(frames, fps));
        }
    }
}

/// Advance the player's `TileTransition`. When the slide completes, remove
/// the transition + walk animation and reset the sprite to its idle frame.
pub fn tick_player_walk(
    time: Res<Time>,
    mut commands: Commands,
    catalog: Res<SpriteCatalog>,
    mut q: Query<(Entity, &mut Transform, &mut Sprite, &mut TileTransition), With<Player>>,
) {
    let Ok((entity, mut tf, mut sprite, mut t)) = q.single_mut() else {
        return;
    };
    t.elapsed += time.delta_secs();
    let progress = (t.elapsed / t.duration).clamp(0.0, 1.0);
    tf.translation = t.start.lerp(t.target, progress);
    if progress >= 1.0 {
        tf.translation = t.target;
        reset_player_pose(&mut commands, entity, &catalog, &mut sprite);
    }
}

/// Animate the existing actor, following the center aisle before approaching
/// the hero. The actor's board cell is removed only by the turn resolver.
pub(crate) fn present_charge(
    tower: Res<crate::game::Tower>,
    clock: Res<crate::game::ChargeClock>,
    playback: Option<Res<crate::game::melee::Playback>>,
    mut actors: Query<(&TilePos, &mut Transform), With<super::tiles::TileSprite>>,
) {
    use crate::game::gauntlet::ChargePath;
    // The next charge already exists in the model. Keep this real roster actor at
    // its endpoint until the committed contact's last frame, even after a long tick.
    if let Some(b) = playback
        .as_ref()
        .and_then(|p| p.0.as_ref())
        .filter(|b| b.gauntlet_contact())
    {
        if let Some((_, mut tf)) = actors.iter_mut().find(|(at, _)| **at == b.enemy.at) {
            tf.translation = tile_to_world(b.landing).with_z(2.);
        }
        return;
    }
    let Some(path) = ChargePath::current(&tower) else {
        return;
    };
    let first = ChargePath::leg(path.from, path.via);
    let distance = clock.0 * ChargePath::SPEED;
    let (a, b, t) = if distance < first {
        (path.from, path.via, distance / first)
    } else {
        (
            path.via,
            path.to,
            ((distance - first) / ChargePath::leg(path.via, path.to)).min(1.0),
        )
    };
    if let Some((_, mut tf)) = actors.iter_mut().find(|(at, _)| **at == path.from) {
        tf.translation = tile_to_world(a).lerp(tile_to_world(b), t).with_z(2.);
    }
}

/// Presentation only: neither entity is a board tile or exposes a stair landing.
#[derive(Component, PartialEq, Eq)]
pub enum RetreatVisual {
    Captain,
    Stair,
}

pub(crate) fn present_retreat(
    mut commands: Commands,
    tower: Res<crate::game::Tower>,
    floor: Res<crate::game::CurrentFloor>,
    clock: Res<crate::game::ChargeClock>,
    catalog: Res<SpriteCatalog>,
    mut visuals: Query<(Entity, &RetreatVisual, &mut Transform)>,
) {
    let Some((from, to, progress)) = crate::game::gauntlet::retreat_pose(&tower, floor.0, clock.0)
    else {
        for (entity, _, _) in &mut visuals {
            commands.entity(entity).despawn();
        }
        return;
    };
    let stair_pos = tile_to_world(to);
    let captain_pos = tile_to_world(from).lerp(stair_pos, progress).with_z(2.);
    if visuals.is_empty() {
        let (Some(mut captain), Some((frames, fps)), Some(stair)) = (
            catalog.make_sprite("skeleton_captain", super::TILE_PX),
            catalog.animation("skeleton_captain"),
            catalog.make_sprite("stairs_up", super::TILE_PX),
        ) else {
            return;
        };
        captain.color = super::tiles::KNIGHT_CAPTAIN_TINT;
        commands.spawn((
            RetreatVisual::Captain,
            captain,
            SpriteAnimation::new(frames, fps),
            Transform::from_translation(captain_pos),
        ));
        commands.spawn((
            RetreatVisual::Stair,
            stair,
            Transform::from_translation(stair_pos),
        ));
    } else {
        for (_, visual, mut transform) in &mut visuals {
            if *visual == RetreatVisual::Captain {
                transform.translation = captain_pos;
            }
        }
    }
}

/// One non-looping source clip on both existing F20 gate sprites. This local
/// presentation clock spans both cues and never authorizes a game action.
pub(super) fn present_vampire_gates(
    (state, next): (Res<State<AppState>>, Res<NextState<AppState>>),
    tower: Res<crate::game::Tower>,
    floor: Res<crate::game::CurrentFloor>,
    time: Res<Time>,
    catalog: Res<SpriteCatalog>,
    mut started: Local<Option<std::time::Duration>>,
    mut tiles: Query<(&TilePos, &mut Sprite, &mut Visibility), With<super::tiles::TileSprite>>,
) {
    // The canonical victory is already committed during playback. Start the
    // clip with the first visible line, not with the winning contact.
    let scene = super::hud::display_scene(*state.get(), &next);
    let Some(gates) = crate::game::vampire::opening_gates(&tower, floor.0)
        .filter(|_| matches!(scene, AppState::Dialogue(StoryBeat::VampireVictory(_))))
    else {
        *started = None; // Release removes the entities; a scene cut rebuilds them.
        return;
    };
    let elapsed = time.elapsed() - *started.get_or_insert(time.elapsed());
    let Some((frames, fps)) = catalog.frames("vampire_gate_open") else {
        return;
    };
    let frame = frames.get((elapsed.as_secs_f64() * f64::from(fps)) as usize);
    for (at, mut sprite, mut visibility) in &mut tiles {
        if gates.contains(at) {
            if let Some(&index) = frame {
                if let Some(atlas) = sprite.texture_atlas.as_mut() {
                    atlas.index = index;
                }
            } else {
                visibility.set_if_neq(Visibility::Hidden);
            }
        }
    }
}

/// The eight original atlas sprites fly from their immutable board cells.
pub(crate) fn present_bats(
    tower: Res<crate::game::Tower>,
    floor: Res<crate::game::CurrentFloor>,
    mut actors: Query<(&TilePos, &mut Transform), With<super::tiles::TileSprite>>,
) {
    for (&at, mut transform) in &mut actors {
        let site = crate::game::Location { floor: floor.0, at };
        if let Some((to, t)) = crate::game::vampire::bat_flight(&tower, site) {
            transform.translation = tile_to_world(at)
                .lerp(tile_to_world(to), t)
                .with_z(transform.translation.z);
        }
    }
}

/// One noninteractive thief overlay for the F10, F15 and F29 scenes.
/// Its transform is a view of elapsed game time, never a movement or collision.
#[derive(Component)]
pub struct OutroThief;

pub(crate) fn present_thief(
    mut commands: Commands,
    tower: Res<crate::game::Tower>,
    floor: Res<crate::game::CurrentFloor>,
    catalog: Res<SpriteCatalog>,
    mut actor: Query<(Entity, &mut Transform, &mut Sprite), With<OutroThief>>,
) {
    let pose = crate::game::captain::thief::pose(&tower, floor.0)
        .map(|(a, b, t)| (a, b, t, 1.0))
        .or_else(|| crate::game::upper_thief::pose(&tower, floor.0))
        .or_else(|| crate::game::letter_thief::pose(&tower, floor.0));
    let existing = actor.single_mut().ok();
    let Some((a, b, t, alpha)) = pose else {
        if let Some((entity, _, _)) = existing {
            commands.entity(entity).despawn();
        }
        return;
    };
    let position = tile_to_world(a).lerp(tile_to_world(b), t).with_z(2.0);
    if let Some((_, mut transform, mut sprite)) = existing {
        transform.translation = position;
        sprite.color.set_alpha(alpha);
    } else if let (Some(mut sprite), Some((frames, fps))) = (
        catalog.make_sprite("late_thief", super::TILE_PX),
        catalog.animation("late_thief"),
    ) {
        sprite.color.set_alpha(alpha);
        commands.spawn((
            OutroThief,
            sprite,
            SpriteAnimation::new(frames, fps),
            Transform::from_translation(position),
        ));
    }
}

/// One static four-direction spell; never a tile, collider, or attack.
#[derive(Component)]
pub struct FarewellSpell;

pub(crate) fn present_farewell(
    mut commands: Commands,
    state: Res<State<crate::app_state::AppState>>,
    tower: Res<crate::game::Tower>,
    floor: Res<crate::game::CurrentFloor>,
    mut actors: Query<(&TilePos, &mut Transform), With<super::tiles::TileSprite>>,
    marks: Query<Entity, With<FarewellSpell>>,
) {
    use crate::game::farewell::{Visual, visual};
    // NextState is deferred. Wait for the same applied state that hides the
    // dialogue panel; otherwise a new effect can render alongside the old line.
    let pose = if *state.get() == crate::app_state::AppState::FarewellMotion {
        visual(&tower, floor.0)
    } else {
        None
    };
    match pose {
        Some(Visual::Spell { at }) => {
            if marks.is_empty() {
                spawn_farewell_spell(&mut commands, at);
            }
        }
        pose => {
            for mark in &marks {
                commands.entity(mark).despawn();
            }
            if let Some(Visual::Flight { from, to, fraction }) = pose
                && let Some((_, mut tf)) = actors.iter_mut().find(|(at, _)| **at == from)
            {
                tf.translation = tile_to_world(from)
                    .lerp(tile_to_world(to), fraction)
                    .with_z(tf.translation.z);
            }
        }
    }
}

fn spawn_farewell_spell(commands: &mut Commands, at: TilePos) {
    // The original displays four fixed cardinal sprites together for one second.
    // Two short strokes per direction approximate that silhouette without flashing.
    let center = tile_to_world(at).truncate();
    for dir in [Vec2::Y, Vec2::X, Vec2::NEG_Y, Vec2::NEG_X] {
        let tip = center + dir * 24.0;
        for side in [-1.0, 1.0] {
            let stroke = dir * 10.0 + dir.perp() * (side * 8.0);
            commands.spawn((
                FarewellSpell,
                Sprite::from_color(
                    Color::srgb(0.83, 0.47, 1.0),
                    Vec2::new(stroke.length(), 5.5),
                ),
                Transform::from_translation((tip - stroke * 0.5).extend(2.0))
                    .with_rotation(Quat::from_rotation_z(stroke.to_angle())),
            ));
        }
    }
}

/// The F32 Captain is scenery, not a tile on the stair or a second combatant.
#[derive(Component)]
pub struct PassingKnight;
pub(super) fn present_knight(
    mut commands: Commands,
    state: Res<State<crate::app_state::AppState>>,
    tower: Res<crate::game::Tower>,
    floor: Res<crate::game::CurrentFloor>,
    catalog: Res<SpriteCatalog>,
    mut visual: Query<(Entity, &mut Transform), With<PassingKnight>>,
) {
    let dialogue = match *state.get() {
        crate::app_state::AppState::Dialogue(beat) => Some(beat),
        _ => None,
    };
    let current = visual.single_mut().ok();
    let Some((from, to, t)) = crate::game::knight_captain::pose(&tower, floor.0, dialogue) else {
        if let Some((id, _)) = current {
            commands.entity(id).despawn();
        }
        return;
    };
    let pos = tile_to_world(from).lerp(tile_to_world(to), t).with_z(2.);
    if let Some((_, mut transform)) = current {
        transform.translation = pos;
    } else if let (Some(mut sprite), Some((frames, fps))) = (
        catalog.make_sprite("skeleton_captain", super::TILE_PX),
        catalog.animation("skeleton_captain"),
    ) {
        sprite.color = super::tiles::KNIGHT_CAPTAIN_TINT;
        commands.spawn((
            PassingKnight,
            sprite,
            SpriteAnimation::new(frames, fps),
            Transform::from_translation(pos),
        ));
    }
}

/// The old disguise is scenery: ID34 is the only tile and the hero stays put.
#[derive(Component)]
pub(super) struct FadingDisguise;

pub(super) fn present_finale(
    mut commands: Commands,
    state: Res<State<crate::app_state::AppState>>,
    tower: Res<crate::game::Tower>,
    floor: Res<crate::game::CurrentFloor>,
    catalog: Res<SpriteCatalog>,
    mut disguise: Query<(Entity, &mut Sprite), With<FadingDisguise>>,
) {
    let pose = (*state.get() == crate::app_state::AppState::FinaleReveal)
        .then(|| crate::game::finale::thief_overlay(&tower, floor.0))
        .flatten();
    match (pose, disguise.single_mut().ok()) {
        (Some((_, alpha)), Some((_, mut sprite))) => sprite.color.set_alpha(alpha),
        (Some((at, alpha)), None) => {
            if let Some(mut sprite) = catalog.make_sprite("late_thief", super::TILE_PX) {
                sprite.color.set_alpha(alpha);
                commands.spawn((
                    FadingDisguise,
                    sprite,
                    Transform::from_translation(tile_to_world(at).with_z(0.5)),
                ));
            }
        }
        (None, Some((id, _))) => commands.entity(id).despawn(),
        (None, None) => {}
    }
}
