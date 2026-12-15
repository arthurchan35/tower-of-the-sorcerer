use std::collections::HashSet;

use bevy::prelude::*;

use crate::game::story::StoryBeat;

use crate::game::{
    Blocker, CurrentFloor, DoorColor, EnemyTile, Figure, GRID_SIZE, ItemKind, LetterWall, Location,
    Player, Shield, Stair, Tile, TileChanged, TilePos, Tower, Weapon,
};

use super::{TILE_PX, animation::SpriteAnimation, sprite_catalog::SpriteCatalog};

/// Only the active floor's interactive/map tiles carry this marker.
#[derive(Component)]
pub struct TileSprite;

pub(super) const KNIGHT_CAPTAIN_TINT: Color = Color::srgb(1.0, 0.78, 0.27);
const BLACK_KNIGHT_TINT: Color = Color::srgb(0.48, 0.44, 0.56);

/// Keep the authored tile coordinates and the original 800×800 composition.
pub(super) const MAP_Y_OFFSET: f32 = -16.0;

/// Tile coord → world translation.
pub fn tile_to_world(pos: TilePos) -> Vec3 {
    let half = (GRID_SIZE as f32 - 1.0) * 0.5;
    let x = (pos.col as f32 - half) * TILE_PX;
    let y = (pos.row as f32 - half) * TILE_PX + MAP_Y_OFFSET;
    Vec3::new(x, y, 0.0)
}

pub fn spawn_board(mut commands: Commands) {
    commands.spawn(Camera2d);

    let span = GRID_SIZE as f32 * TILE_PX;
    commands.spawn((
        Sprite {
            color: Color::srgb(0.16, 0.13, 0.10),
            custom_size: Some(Vec2::splat(span)),
            ..default()
        },
        Transform::from_xyz(0.0, MAP_Y_OFFSET, -1.0),
    ));
}

/// A floor change replaces the entire tile layer, including different tiles at
/// identical coordinates. Same-floor turns reconcile only changed cells.
pub fn sync_floor_tiles(
    mut commands: Commands,
    tower: Res<Tower>,
    current: Res<CurrentFloor>,
    catalog: Res<SpriteCatalog>,
    tiles: Query<(Entity, &TilePos), With<TileSprite>>,
    mut changed: MessageReader<TileChanged>,
) {
    let spawn_visible = |commands: &mut Commands, at| {
        let site = Location {
            floor: current.0,
            at,
        };
        if let Some(tile) = tower.displayed_tile(site) {
            spawn_tile(commands, &catalog, site, &tile);
        }
    };
    if current.is_changed() {
        changed.clear();
        for (entity, _) in &tiles {
            commands.entity(entity).despawn();
        }
        for col in 0..GRID_SIZE {
            for row in 0..GRID_SIZE {
                spawn_visible(&mut commands, TilePos::new(col, row));
            }
        }
    } else {
        // Reconcile the final board once per changed cell even after a batched turn.
        let cells: HashSet<_> = changed
            .read()
            .filter(|m| m.0.floor == current.0)
            .map(|m| m.0.at)
            .collect();
        if cells.is_empty() {
            return;
        }
        for (entity, pos) in &tiles {
            if cells.contains(pos) {
                commands.entity(entity).despawn();
            }
        }
        for at in cells {
            spawn_visible(&mut commands, at);
        }
    }
}

fn spawn_tile(commands: &mut Commands, catalog: &SpriteCatalog, site: Location, tile: &Tile) {
    let pos = site.at;
    // Concealed letters and the dormant floor event have no scenery in this slice.
    // In particular an unrevealed letter looks exactly like empty ground.
    if matches!(
        tile,
        &crate::game::captain::thief::MARKER
            | Tile::Story(StoryBeat::ArchmageWarning)
            | Tile::KnightVaultTrigger
            | Tile::ShieldPlate
            | Tile::LetterWall(LetterWall::Hidden)
            | Tile::Blocker(
                Blocker::DormantPortal | Blocker::SorcererTrigger | Blocker::DragonBody
            )
    ) {
        return;
    }
    let key = tile_atlas_key_at(site, tile);
    let mut sprite = key
        .and_then(|k| catalog.make_sprite(k, TILE_PX))
        .unwrap_or_else(|| fallback_color_sprite(tile));
    if matches!(tile, Tile::Blocker(Blocker::Starscape)) {
        sprite.custom_size = Some(Vec2::splat(TILE_PX));
    }
    if matches!(tile, Tile::Enemy(EnemyTile { id: 15 | 23, .. })) {
        sprite.custom_size = Some(Vec2::splat(3.0 * TILE_PX));
    }
    if matches!(tile, Tile::Item(ItemKind::DownFlyer)) {
        // Invert the port's original winged-device art for the matching descent.
        sprite.flip_y = true;
        sprite.color = Color::srgb(0.89, 0.75, 1.0);
    }
    if matches!(tile, Tile::Stairs(Stair::Down)) {
        // Reuse the bundled stair silhouette; descending steps run into shadow.
        sprite.flip_y = true;
        sprite.color = Color::srgb(0.62, 0.78, 1.0);
    }
    if matches!(
        tile,
        Tile::Item(
            ItemKind::Shield {
                kind: Shield::SilverShield,
                ..
            } | ItemKind::Weapon {
                kind: Weapon::SilverSword,
                ..
            }
        )
    ) {
        // Reuse bundled equipment silhouettes; a cooler tint marks the silver tier.
        sprite.color = Color::srgb(0.70, 0.87, 1.0);
    }
    if matches!(
        tile,
        Tile::Item(
            ItemKind::Weapon {
                kind: Weapon::KnightSword,
                ..
            } | ItemKind::Shield {
                kind: Shield::KnightShield,
                ..
            }
        )
    ) {
        // A gold tint distinguishes the knight tier on the bundled silhouettes.
        sprite.color = Color::srgb(1.0, 0.77, 0.34);
    }
    // Use distinct, animated silhouettes from the bundled sheets while the
    // upper-floor-specific artwork is unavailable.
    if matches!(
        tile,
        Tile::Item(ItemKind::Shield {
            kind: Shield::JadeShield,
            ..
        }) | Tile::Item(ItemKind::Weapon {
            kind: Weapon::JadeSword,
            ..
        })
    ) {
        sprite.color = Color::srgb(0.40, 0.88, 0.62);
    }
    if let Tile::Enemy(EnemyTile { id: 33, stats }) = tile {
        // One animated silhouette, visibly drained after the cardinal seal.
        sprite.color = if stats.defense == 100 {
            Color::srgb(0.54, 0.79, 1.0)
        } else {
            Color::srgb(1.0, 0.43, 0.68)
        };
    }
    if matches!(
        tile,
        Tile::Item(
            ItemKind::Weapon {
                kind: Weapon::SacredSword,
                ..
            } | ItemKind::Shield {
                kind: Shield::SacredShield,
                ..
            }
        )
    ) {
        sprite.color = Color::srgb(1.0, 0.94, 0.62);
    }
    if matches!(tile, Tile::Item(ItemKind::FreezeCharm)) {
        sprite.color = Color::srgb(0.63, 0.97, 1.0);
        sprite.custom_size = Some(Vec2::splat(TILE_PX * 0.78));
    }
    if matches!(tile, Tile::Item(ItemKind::DragonDagger)) {
        sprite.color = Color::srgb(1.0, 0.70, 0.29);
        sprite.custom_size = Some(Vec2::splat(TILE_PX * 0.73));
    }
    if let Tile::Enemy(EnemyTile { id, .. }) | Tile::Blocker(Blocker::DormantEnemy(id)) = tile {
        match id {
            12 => sprite.color = Color::srgb(0.70, 0.85, 0.59),
            17 => sprite.color = Color::srgb(0.97, 0.47, 0.86),
            18 => sprite.color = Color::srgb(0.65, 0.89, 1.0),
            19 => sprite.color = Color::srgb(1.0, 0.78, 0.59),
            21 => sprite.color = Color::srgb(0.70, 0.78, 0.95),
            20 => sprite.color = Color::srgb(0.66, 0.88, 0.79),
            22 => sprite.color = Color::srgb(0.98, 0.52, 0.38),
            30 if matches!(tile, Tile::Enemy(_)) || visible_dormant_black_knight(site, tile) => {
                sprite.color = BLACK_KNIGHT_TINT;
            }
            32 => sprite.color = Color::srgb(1.0, 0.82, 0.43),
            31 => sprite.color = Color::srgb(0.75, 0.56, 1.0),
            25 => sprite.color = KNIGHT_CAPTAIN_TINT,
            24 => sprite.color = Color::srgb(0.73, 0.78, 1.0),
            _ => {}
        }
    }
    if let Tile::Blocker(Blocker::Figure(figure)) = tile {
        sprite.color = match figure {
            Figure::Captain => Color::srgb(0.92, 0.69, 0.28),
            Figure::King => Color::srgb(0.91, 0.40, 0.70),
            Figure::Guard => Color::srgb(0.63, 0.37, 0.91),
            Figure::BlackKnight => BLACK_KNIGHT_TINT,
        };
    }
    let mut entity = commands.spawn((
        sprite,
        Transform::from_translation(tile_to_world(pos)),
        pos,
        TileSprite,
    ));
    if matches!(tile, Tile::Blocker(Blocker::Starscape)) {
        // Original procedural points of light for the source's solid starscape.
        let h = (pos.col * 31 + pos.row * 17 + pos.col * pos.row * 19) as u32;
        entity.with_children(|p| {
            for (i, color) in [
                (0, Color::srgb(0.54, 0.58, 0.85)),
                (1, Color::srgb(0.30, 0.35, 0.59)),
            ] {
                let dx = ((h * (17 + i * 2) + 11 * i) % 28) as f32 * 2. - 28.;
                let dy = ((h * (7 + i * 10) + 7 * i) % 28) as f32 * 2. - 28.;
                p.spawn((
                    Sprite::from_color(color, Vec2::splat(2.)),
                    Transform::from_xyz(dx, dy, 0.1),
                ));
            }
        });
    }
    if matches!(tile, Tile::Story(beat) if beat.enters_tile()) {
        entity.insert(Visibility::Hidden);
    }
    if let Some((frames, fps)) = key.and_then(|k| catalog.animation(k))
        && frames.len() > 1
        && fps > 0.0
    {
        entity.insert(SpriteAnimation::new(frames, fps));
    }
}

/// Add the visual components to the already-spawned Player entity.
pub fn outfit_player(
    mut commands: Commands,
    player: Query<(Entity, &TilePos), With<Player>>,
    catalog: Res<SpriteCatalog>,
) {
    let Ok((entity, &pos)) = player.single() else {
        return;
    };
    let sprite = catalog
        .make_sprite("player", TILE_PX)
        .unwrap_or_else(|| Sprite {
            color: Color::srgb(0.95, 0.85, 0.30),
            custom_size: Some(Vec2::splat(TILE_PX * 0.78)),
            ..default()
        });
    commands.entity(entity).insert((
        sprite,
        Transform::from_translation(tile_to_world(pos).with_z(1.0)),
    ));
}

// Only the three still-dormant F45 figures need the fallback. Live Knights use their own tile.
fn visible_dormant_black_knight(site: Location, tile: &Tile) -> bool {
    matches!(tile, Tile::Blocker(Blocker::DormantEnemy(30)))
        && matches!(
            (site.floor, site.at.col, site.at.row),
            (45, 2, 5) | (45, 4, 0 | 2)
        )
}

fn tile_atlas_key_at(site: Location, tile: &Tile) -> Option<&'static str> {
    if visible_dormant_black_knight(site, tile) {
        return Some("skeleton_captain");
    }
    // The elder behind F48's sealed gate is visible, but is not a live hint giver.
    match (site.floor, site.at.col, site.at.row, tile) {
        (48, 2, 9, Tile::Blocker(Blocker::OldMan)) => Some("movement_guide"),
        _ => tile_atlas_key(tile),
    }
}

/// Map a `Tile` to the catalog key used to look up its sprite. Returns `None`
/// for tiles we haven't yet got artwork for, so the caller can fall back to a
/// plain colored sprite without panicking.
fn tile_atlas_key(tile: &Tile) -> Option<&'static str> {
    Some(match tile {
        Tile::Wall
        | Tile::LetterWall(LetterWall::Revealed)
        | Tile::SecretDoor
        | Tile::ConcealedItem(_)
        | Tile::ConcealedEnemy(_)
        | Tile::Blocker(
            Blocker::ThiefWall
            | Blocker::ConcealedMerchant
            | Blocker::ConcealedRedKey
            | Blocker::ConcealedHolyWater,
        ) => "wall",
        Tile::Door(DoorColor::Yellow) | Tile::Blocker(Blocker::SealedGate(DoorColor::Yellow)) => {
            "door_yellow"
        }
        Tile::Door(DoorColor::Blue) | Tile::Blocker(Blocker::SealedGate(DoorColor::Blue)) => {
            "door_blue"
        }
        Tile::Door(DoorColor::Red) | Tile::Blocker(Blocker::SealedGate(DoorColor::Red)) => {
            "door_red"
        }
        Tile::Stairs(_) => "stairs_up",
        Tile::Lava => "lava",
        Tile::KnightVaultTrigger | Tile::ShieldPlate | Tile::LetterWall(LetterWall::Hidden) => {
            return None;
        }
        Tile::Blocker(Blocker::Figure(Figure::Captain | Figure::BlackKnight)) => "skeleton_captain",
        Tile::Blocker(Blocker::Figure(Figure::King)) => "vampire",
        Tile::Blocker(Blocker::Figure(Figure::Guard)) => "high_mage",
        Tile::Blocker(Blocker::DormantItem(30)) => "iron_sword",
        Tile::Blocker(Blocker::DormantItem(1 | 4)) => "yellow_key",
        Tile::Blocker(Blocker::DormantItem(2)) => "blue_key",
        Tile::Blocker(Blocker::DormantItem(5)) => "small_potion",
        Tile::Blocker(Blocker::DormantItem(6)) => "large_potion",
        Tile::Blocker(Blocker::DormantItem(7)) => "red_gem",
        Tile::Blocker(Blocker::DormantItem(8)) => "blue_gem",
        Tile::Blocker(Blocker::IronDoor) => "door_iron",
        Tile::Blocker(Blocker::MagicDoor | Blocker::DragonSeal) => "door_magic",
        Tile::Story(StoryBeat::Finale(_)) => "late_thief",
        Tile::Story(StoryBeat::Puppet(_)) => "princess_doll",
        Tile::Blocker(Blocker::Thief)
        | Tile::Story(
            StoryBeat::Tunnel
            | StoryBeat::Farewell
            | StoryBeat::UpperPassage(_)
            | StoryBeat::LetterPassage(_)
            | StoryBeat::JailedAgain
            | StoryBeat::DragonFarewell,
        ) => "late_thief",
        Tile::Story(
            StoryBeat::CaptiveGold
            | StoryBeat::Handbook(_)
            | StoryBeat::NotepadClue(_)
            | StoryBeat::HolyWaterGift
            | StoryBeat::StoneManHint
            | StoryBeat::ArchmageHint
            | StoryBeat::LetterHint
            | StoryBeat::ReadinessHint
            | StoryBeat::SwordsmanHint
            | StoryBeat::MovementHint
            | StoryBeat::EarthquakeHint
            | StoryBeat::ClockHint
            | StoryBeat::WizardHint,
        ) => "movement_guide",
        Tile::Story(StoryBeat::ClayJarOffer) => "jar_clay",
        Tile::Story(StoryBeat::FireJarOffer) => "jar_fire",
        Tile::Story(StoryBeat::WaterJarOffer) => "jar_water",
        Tile::Story(StoryBeat::GoldenJarOffer) => "jar_golden",
        Tile::Story(
            StoryBeat::CaptiveBoon
            | StoryBeat::RedKeyOffer
            | StoryBeat::RedKeyTip
            | StoryBeat::BlueKeyOffer
            | StoryBeat::BlueKeyTip
            | StoryBeat::MysteriousTrade
            | StoryBeat::KeyBundleOffer
            | StoryBeat::KeyBundleTip
            | StoryBeat::EarlyBlueKeyOffer
            | StoryBeat::EarlyBlueKeyTip
            | StoryBeat::EarlyYellowKeyOffer
            | StoryBeat::EarlyYellowKeyTip
            | StoryBeat::YellowKeyOffer
            | StoryBeat::YellowKeyTip
            | StoryBeat::EarthquakeOffer
            | StoryBeat::EarthquakeTip
            | StoryBeat::HealingOffer
            | StoryBeat::HealingTip
            | StoryBeat::LateBlueKeyOffer
            | StoryBeat::LateBlueKeyTip,
        ) => "key_merchant",
        Tile::Blocker(Blocker::DormantBat) => "great_bat",
        Tile::Item(kind) => match kind {
            ItemKind::Notepad => "notepad",
            ItemKind::LuckyCoin => "lucky_coin",
            ItemKind::Mirror => "mirror",
            ItemKind::UpFlyer | ItemKind::DownFlyer => "up_flyer",
            ItemKind::DragonDagger => "iron_sword",
            ItemKind::FreezeCharm => "blue_gem",
            ItemKind::Cross => "cross",
            ItemKind::Pickaxe => "pickaxe",
            ItemKind::Bomb => "bomb",
            ItemKind::YellowKey => "yellow_key",
            ItemKind::BlueKey => "blue_key",
            ItemKind::RedKey => "red_key",
            ItemKind::Potion(amount) => {
                if *amount <= 200 {
                    "small_potion"
                } else {
                    "large_potion"
                }
            }
            ItemKind::AttackGem(_) => "red_gem",
            ItemKind::DefenseGem(_) => "blue_gem",
            ItemKind::Weapon { .. } => "iron_sword",
            ItemKind::Shield { .. } => "iron_shield",
            ItemKind::PharaohScepter => "pharaoh_scepter",
        },
        Tile::Enemy(EnemyTile { id: 7, .. }) => "apprentice_guard",
        Tile::Enemy(EnemyTile { id: 14, .. }) => "stone_man",
        Tile::Enemy(EnemyTile { id, .. }) | Tile::Blocker(Blocker::DormantEnemy(id)) => match id {
            1 => "green_slime",
            2 => "red_slime",
            3 => "small_bat",
            4 => "apprentice_mage",
            5 => "skeleton",
            6 => "skeleton_soldier",
            8 => "skeleton_captain",
            9 => "great_slime",
            10 => "great_bat",
            11 | 17 => "high_mage",
            12 | 13 => "orc_warrior",
            15 => "giant_octopus",
            23 => "magic_dragon",
            16 | 33 | 34 => "vampire",
            18 => "skeleton_soldier",
            19 => "skeleton_captain",
            20 => "high_mage",
            21 => "skeleton_soldier",
            22 => "skeleton",
            24 | 25 | 32 => "skeleton_captain",
            26 => "apprentice_mage",
            27 | 31 => "high_mage",
            28 => "great_slime",
            29 => "great_bat",
            30 if matches!(tile, Tile::Enemy(_)) => "skeleton_captain",
            _ => return None,
        },
        Tile::Blocker(_) | Tile::Story(_) => return None,
    })
}

fn fallback_color_sprite(tile: &Tile) -> Sprite {
    let color = match tile {
        Tile::Wall
        | Tile::LetterWall(LetterWall::Revealed)
        | Tile::SecretDoor
        | Tile::ConcealedItem(_)
        | Tile::ConcealedEnemy(_)
        | Tile::Blocker(
            Blocker::ThiefWall
            | Blocker::ConcealedMerchant
            | Blocker::ConcealedRedKey
            | Blocker::ConcealedHolyWater,
        ) => Color::srgb(0.45, 0.40, 0.42),
        Tile::Door(DoorColor::Yellow) | Tile::Blocker(Blocker::SealedGate(DoorColor::Yellow)) => {
            Color::srgb(0.95, 0.80, 0.20)
        }
        Tile::Door(DoorColor::Blue) | Tile::Blocker(Blocker::SealedGate(DoorColor::Blue)) => {
            Color::srgb(0.30, 0.45, 0.95)
        }
        Tile::Door(DoorColor::Red) | Tile::Blocker(Blocker::SealedGate(DoorColor::Red)) => {
            Color::srgb(0.85, 0.25, 0.25)
        }
        Tile::Stairs(_) => Color::srgb(0.85, 0.85, 0.88),
        Tile::Story(StoryBeat::ArchmageWarning)
        | Tile::KnightVaultTrigger
        | Tile::ShieldPlate
        | Tile::LetterWall(LetterWall::Hidden)
        | Tile::Blocker(Blocker::DormantPortal | Blocker::SorcererTrigger | Blocker::DragonBody) => {
            Color::NONE
        }
        Tile::Blocker(Blocker::Starscape) => Color::srgb(0.045, 0.047, 0.115),
        Tile::Blocker(Blocker::Figure(_)) => Color::srgb(0.75, 0.53, 0.77),
        Tile::Blocker(Blocker::Princess) | Tile::Story(StoryBeat::Puppet(_)) => {
            Color::srgb(0.90, 0.69, 0.75)
        }
        Tile::Lava => Color::srgb(0.92, 0.25, 0.06),
        Tile::Blocker(Blocker::MagicDoor | Blocker::DragonSeal) => Color::srgb(0.25, 0.68, 0.62),
        Tile::Blocker(Blocker::IronDoor) => Color::srgb(0.45, 0.52, 0.61),
        Tile::Story(
            StoryBeat::Ambush
            | StoryBeat::AmbushLine(_)
            | StoryBeat::TunnelLine(_)
            | StoryBeat::VampireIntro
            | StoryBeat::Demon(_)
            | StoryBeat::Execution(_)
            | StoryBeat::Gauntlet(_)
            | StoryBeat::KnightCharge
            | StoryBeat::KnightRetreat
            | StoryBeat::VampireVictory(_)
            | StoryBeat::Captain(_),
        ) => Color::NONE,
        Tile::Story(StoryBeat::Finale(_))
        | Tile::Blocker(Blocker::Thief)
        | Tile::Story(
            StoryBeat::Tunnel
            | StoryBeat::Farewell
            | StoryBeat::JailedAgain
            | StoryBeat::DragonFarewell
            | StoryBeat::UpperPassage(_)
            | StoryBeat::LetterPassage(_)
            | StoryBeat::FindLetters,
        ) => Color::srgb(0.46, 0.30, 0.53),
        Tile::Blocker(Blocker::OldMan)
        | Tile::Story(
            StoryBeat::CaptiveGold
            | StoryBeat::Handbook(_)
            | StoryBeat::NotepadClue(_)
            | StoryBeat::HolyWaterGift
            | StoryBeat::StoneManHint
            | StoryBeat::ArchmageHint
            | StoryBeat::LetterHint
            | StoryBeat::ReadinessHint
            | StoryBeat::SwordsmanHint
            | StoryBeat::MovementHint
            | StoryBeat::EarthquakeHint
            | StoryBeat::ClockHint
            | StoryBeat::WizardHint,
        ) => Color::srgb(0.73, 0.64, 0.46),
        Tile::Story(StoryBeat::ClayJarOffer) => Color::srgb(0.72, 0.45, 0.30),
        Tile::Story(StoryBeat::FireJarOffer) => Color::srgb(0.91, 0.49, 0.16),
        Tile::Story(StoryBeat::WaterJarOffer) => Color::srgb(0.27, 0.64, 0.87),
        Tile::Blocker(Blocker::DormantItem(_)) | Tile::Story(StoryBeat::GoldenJarOffer) => {
            Color::srgb(0.95, 0.72, 0.25)
        }
        Tile::Item(ItemKind::Mirror) => Color::srgb(0.55, 0.89, 0.96),
        Tile::Item(ItemKind::UpFlyer | ItemKind::DownFlyer) => Color::srgb(0.52, 0.79, 0.89),
        Tile::Item(ItemKind::Bomb) => Color::srgb(0.36, 0.47, 0.56),
        Tile::Item(ItemKind::Notepad) => Color::srgb(0.50, 0.64, 0.82),
        Tile::Story(
            StoryBeat::CaptiveBoon
            | StoryBeat::RedKeyOffer
            | StoryBeat::RedKeyTip
            | StoryBeat::BlueKeyOffer
            | StoryBeat::BlueKeyTip
            | StoryBeat::MysteriousTrade
            | StoryBeat::KeyBundleOffer
            | StoryBeat::KeyBundleTip
            | StoryBeat::EarlyBlueKeyOffer
            | StoryBeat::EarlyBlueKeyTip
            | StoryBeat::EarlyYellowKeyOffer
            | StoryBeat::EarlyYellowKeyTip
            | StoryBeat::YellowKeyOffer
            | StoryBeat::YellowKeyTip
            | StoryBeat::EarthquakeOffer
            | StoryBeat::EarthquakeTip
            | StoryBeat::HealingOffer
            | StoryBeat::HealingTip
            | StoryBeat::LateBlueKeyOffer
            | StoryBeat::LateBlueKeyTip,
        )
        | Tile::Blocker(Blocker::Merchant | Blocker::Shop) => Color::srgb(0.37, 0.65, 0.60),
        Tile::Item(_) => Color::srgb(0.80, 0.55, 0.20),

        Tile::Enemy(e) if e.id == 25 => Color::srgb(0.77, 0.63, 0.30),
        Tile::Enemy(_) | Tile::Blocker(Blocker::DormantEnemy(_) | Blocker::DormantBat) => {
            Color::srgb(0.50, 0.55, 0.45)
        }
    };
    Sprite {
        color,
        custom_size: Some(Vec2::splat(TILE_PX * 0.92)),
        ..default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::load_sprite_atlas;

    #[test]
    fn guard_art_does_not_reveal_concealed_or_dormant_enemies() {
        let tower = Tower::bundled().unwrap();
        let Some(Tile::Enemy(guard)) = tower.displayed_tile(Location {
            floor: 8,
            at: TilePos::new(8, 6),
        }) else {
            panic!("expected the western Apprentice Guard");
        };
        assert_eq!(guard.id, 7);
        assert_eq!(tile_atlas_key(&Tile::ConcealedEnemy(guard)), Some("wall"));
        assert_ne!(
            tile_atlas_key(&Tile::Blocker(Blocker::DormantEnemy(guard.id))),
            Some("apprentice_guard")
        );
    }

    #[test]
    fn only_the_nine_authored_live_stone_men_get_the_two_frame_sprite() {
        let tower = Tower::bundled().unwrap();
        let atlas = load_sprite_atlas(include_str!("../../assets/data/sprite_atlas.json")).unwrap();
        let sheet = &atlas.sheets["Stone-Man.png"];
        assert_eq!((atlas.tile_size, sheet.columns, sheet.rows), (32, 2, 1));
        let entry = &atlas.entries["stone_man"];
        assert_eq!(entry.sheet, "Stone-Man.png");
        assert_eq!(entry.frames, [[0, 0], [1, 0]]);
        assert_eq!(entry.fps, 2.0);

        let mut shown = Vec::new();
        for floor in 0..=50 {
            for col in 0..11 {
                for row in 0..11 {
                    let Some(tile) = tower.displayed_tile(Location {
                        floor,
                        at: TilePos::new(col, row),
                    }) else {
                        continue;
                    };
                    if tile_atlas_key(&tile) == Some("stone_man") {
                        let Tile::Enemy(enemy) = tile else {
                            panic!("only a live Stone Man may show its sprite");
                        };
                        assert_eq!(enemy.id, 14);
                        assert_eq!(tile_atlas_key(&Tile::ConcealedEnemy(enemy)), Some("wall"));
                        shown.push((floor, col, row));
                    }
                }
            }
        }
        assert_eq!(
            shown,
            [
                (14, 5, 6),
                (16, 2, 5),
                (18, 0, 6),
                (18, 2, 6),
                (18, 9, 4),
                (19, 4, 5),
                (19, 6, 5),
                (20, 1, 1),
                (20, 9, 1),
            ]
        );
        assert_eq!(
            tile_atlas_key(&Tile::Blocker(Blocker::DormantEnemy(14))),
            None
        );
    }

    #[test]
    fn handbook_giver_uses_the_guide_art_not_the_prison_thief() {
        use crate::game::HandbookCue::{Farewell, Gift, Instructions};

        let guide = Tile::Story(StoryBeat::MovementHint);
        let atlas = load_sprite_atlas(include_str!("../../assets/data/sprite_atlas.json")).unwrap();
        let entry = &atlas.entries[tile_atlas_key(&guide).unwrap()];
        assert_eq!(entry.sheet, "F36-Corridors.png");
        assert_eq!(entry.frames, [[0, 0], [1, 0]]);
        assert_eq!(entry.fps, 1.5);
        for cue in [Gift, Instructions, Farewell] {
            let giver = Tile::Story(StoryBeat::Handbook(cue));
            assert_eq!(tile_atlas_key(&giver), tile_atlas_key(&guide));
            assert_eq!(
                fallback_color_sprite(&giver).color,
                fallback_color_sprite(&guide).color
            );
        }
        for beat in [StoryBeat::Tunnel, StoryBeat::Farewell] {
            assert_eq!(tile_atlas_key(&Tile::Story(beat)), Some("late_thief"));
        }
    }

    #[test]
    fn live_hint_elders_share_the_guide_sprite_without_revealing_inactive_actors() {
        let tower = Tower::bundled().unwrap();
        for (floor, col, row, hint) in [
            (18, 2, 9, StoryBeat::StoneManHint),
            (21, 5, 5, StoryBeat::ArchmageHint),
            (23, 10, 0, StoryBeat::LetterHint),
            (27, 5, 10, StoryBeat::ReadinessHint),
            (31, 10, 10, StoryBeat::SwordsmanHint),
            (
                33,
                3,
                8,
                StoryBeat::NotepadClue(crate::game::NotepadElder::SlowDown),
            ),
            (36, 0, 10, StoryBeat::MovementHint),
            (37, 0, 0, StoryBeat::EarthquakeHint),
        ] {
            let tile = tower.displayed_tile(Location {
                floor,
                at: TilePos::new(col, row),
            });
            assert_eq!(tile, Some(Tile::Story(hint)));
            assert_eq!(
                tile.as_ref().and_then(tile_atlas_key),
                Some("movement_guide")
            );
        }
        assert_eq!(tile_atlas_key(&Tile::Blocker(Blocker::OldMan)), None);
    }

    #[test]
    fn dormant_black_knights_borrow_the_art_used_by_the_live_knights() {
        let site = |floor, col, row| Location {
            floor,
            at: TilePos::new(col, row),
        };
        let tower = Tower::bundled().unwrap();
        let live_site = site(49, 4, 3);
        let Some(live @ Tile::Enemy(EnemyTile { id: 30, .. })) = tower.displayed_tile(live_site)
        else {
            panic!("expected the live F49 Black Knight");
        };
        let blocker = Tile::Blocker(Blocker::DormantEnemy(30));
        let key = tile_atlas_key(&live);
        assert_eq!(key, Some("skeleton_captain"));
        let secret = site(41, 9, 9);
        let Some(Tile::Enemy(high @ EnemyTile { id: 27, .. })) =
            tower.displayed_tile(site(41, 1, 9))
        else {
            panic!("expected the western F41 High Wizard");
        };
        let concealed = Tile::ConcealedEnemy(high);
        assert_eq!(tile_atlas_key_at(secret, &concealed), Some("wall"));
        assert_eq!(
            tile_atlas_key_at(secret, &Tile::Enemy(high)),
            Some("high_mage")
        );
        let lower_cache = site(48, 3, 1);
        let upper_f45 = site(45, 2, 7);
        for at in [upper_f45, lower_cache] {
            let Some(actual @ Tile::Enemy(EnemyTile { id: 30, .. })) = tower.displayed_tile(at)
            else {
                panic!("expected a live Black Knight at {at:?}");
            };
            assert_eq!(tile_atlas_key_at(at, &actual), key);
        }
        for (floor, col, row) in [(45, 2, 5), (45, 4, 0), (45, 4, 2)] {
            let at = site(floor, col, row);
            assert_eq!(tower.displayed_tile(at), Some(blocker));
            assert!(visible_dormant_black_knight(at, &blocker));
            assert_eq!(tile_atlas_key_at(at, &blocker), key);
            for other in [
                None,
                Some(Tile::Wall),
                Some(Tile::Blocker(Blocker::DormantEnemy(27))),
                Some(concealed),
                Some(live),
            ] {
                assert_eq!(
                    other.as_ref().and_then(|tile| tile_atlas_key_at(at, tile)),
                    other.as_ref().and_then(tile_atlas_key),
                );
                assert!(other.is_none_or(|tile| !visible_dormant_black_knight(at, &tile)));
            }
        }
        for at in [
            site(45, 2, 6),
            upper_f45,
            site(45, 3, 1),
            site(48, 2, 5),
            lower_cache,
            live_site,
        ] {
            assert!(!visible_dormant_black_knight(at, &blocker));
            assert_eq!(tile_atlas_key_at(at, &blocker), None);
            assert_eq!(tile_atlas_key_at(at, &live), key);
        }
    }

    #[test]
    fn only_the_authored_f48_elder_blocker_borrows_the_guide_sprite() {
        let site = |floor, col, row| Location {
            floor,
            at: TilePos::new(col, row),
        };
        let elder = site(48, 2, 9);
        let blocker = Tile::Blocker(Blocker::OldMan);
        assert_eq!(
            Tower::bundled().unwrap().displayed_tile(elder),
            Some(blocker)
        );
        assert_eq!(tile_atlas_key_at(elder, &blocker), Some("movement_guide"));
        assert_eq!(tile_atlas_key_at(site(47, 2, 9), &blocker), None);
        assert_eq!(tile_atlas_key_at(site(48, 1, 9), &blocker), None);
        assert_eq!(tile_atlas_key_at(site(48, 2, 8), &blocker), None);
        // Empty ground has no tile. Neither it nor a replacement at the
        // elder's position should acquire artwork from the special case.
        for tile in [
            None,
            Some(Tile::Wall),
            Some(Tile::Story(StoryBeat::MovementHint)),
        ] {
            assert_eq!(
                tile.as_ref()
                    .and_then(|tile| tile_atlas_key_at(elder, tile)),
                tile.as_ref().and_then(tile_atlas_key),
            );
        }
    }

    #[test]
    fn blue_key_merchant_keeps_the_same_seller_sprite_for_the_cross_tip() {
        for beat in [
            StoryBeat::BlueKeyOffer,
            StoryBeat::BlueKeyTip,
            StoryBeat::MysteriousTrade,
            StoryBeat::KeyBundleOffer,
            StoryBeat::KeyBundleTip,
        ] {
            assert_eq!(tile_atlas_key(&Tile::Story(beat)), Some("key_merchant"));
        }
        assert_eq!(
            tile_atlas_key(&Tile::Blocker(Blocker::ConcealedMerchant)),
            Some("wall")
        );
    }

    #[test]
    fn jar_counters_use_four_distinct_stills_on_the_authored_board() {
        let tower = Tower::bundled().unwrap();
        let atlas = load_sprite_atlas(include_str!("../../assets/data/sprite_atlas.json")).unwrap();
        let key_at = |floor, col, row| {
            let tile = tower.displayed_tile(Location {
                floor,
                at: TilePos::new(col, row),
            })?;
            tile_atlas_key(&tile)
        };
        let sheet = &atlas.sheets["Jar-Shops.png"];
        assert_eq!((atlas.tile_size, sheet.columns, sheet.rows), (32, 4, 1));
        for (frame, (floor, col, row, key)) in [
            (4, 5, 10, "jar_clay"),
            (12, 5, 2, "jar_fire"),
            (32, 9, 1, "jar_water"),
            (46, 5, 10, "jar_golden"),
        ]
        .into_iter()
        .enumerate()
        {
            assert_eq!(key_at(floor, col, row), Some(key));
            let entry = &atlas.entries[key];
            assert_eq!(entry.sheet, "Jar-Shops.png");
            assert_eq!(entry.frames, [[frame as u32, 0]]);
            assert_eq!(entry.fps, 0.);
        }
        assert_eq!(key_at(4, 5, 7), Some("door_blue"));
        assert_eq!(key_at(46, 8, 10), Some("door_blue"));
        assert_eq!(key_at(12, 10, 10), Some("wall")); // Hidden seller stays hidden.
        assert_eq!(
            tile_atlas_key(&Tile::Story(StoryBeat::HealingOffer)),
            Some("key_merchant")
        );
    }
}
