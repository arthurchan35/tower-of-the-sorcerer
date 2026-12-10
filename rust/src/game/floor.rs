use std::collections::HashMap;

use bevy::prelude::*;

use super::{
    stats::{Shield, Weapon},
    story::StoryBeat,
};
use crate::data::EnemyStats;
use serde::{Deserialize, Serialize};

pub const GRID_SIZE: i32 = 11;

/// Integer tile coordinate within a single floor. Origin is bottom-left,
/// columns and rows run `0..GRID_SIZE`.
#[derive(
    Clone, Copy, Component, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Deserialize, Serialize,
)]
#[serde(from = "[i32; 2]", into = "[i32; 2]")]
pub struct TilePos {
    pub col: i32,
    pub row: i32,
}

impl From<[i32; 2]> for TilePos {
    fn from([col, row]: [i32; 2]) -> Self {
        Self { col, row }
    }
}

impl From<TilePos> for [i32; 2] {
    fn from(pos: TilePos) -> Self {
        [pos.col, pos.row]
    }
}

impl TilePos {
    pub fn new(col: i32, row: i32) -> Self {
        Self { col, row }
    }

    /// Convert from origin-centered float coordinates (e.g. `(-5.0..=5.0)` on
    /// an 11×11 grid) to integer tile coordinates with origin at the bottom
    /// left.
    pub fn from_origin_centered(x: f32, y: f32) -> Self {
        let half = (GRID_SIZE as f32 - 1.0) * 0.5;
        Self::new((x + half).round() as i32, (y + half).round() as i32)
    }

    pub fn step(self, dir: Direction) -> Self {
        match dir {
            Direction::Up => Self::new(self.col, self.row + 1),
            Direction::Down => Self::new(self.col, self.row - 1),
            Direction::Left => Self::new(self.col - 1, self.row),
            Direction::Right => Self::new(self.col + 1, self.row),
        }
    }

    pub fn in_bounds(self) -> bool {
        (0..GRID_SIZE).contains(&self.col) && (0..GRID_SIZE).contains(&self.row)
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Direction {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DoorColor {
    Yellow,
    Blue,
    Red,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ItemKind {
    Cross,
    Pickaxe,
    Bomb,
    YellowKey,
    BlueKey,
    RedKey,
    Potion(i32),
    AttackGem(i32),
    DefenseGem(i32),
    Weapon {
        kind: Weapon,
        attack_bonus: i32,
    },
    Shield {
        kind: Shield,
        defense_bonus: i32,
    },
    /// Items whose effect we haven't implemented yet (e.g. teleporters).
    Unimplemented,
}

impl ItemKind {
    pub(super) const LARGE_POTION: Self = Self::Potion(500);
    pub(super) const RED_GEM: Self = Self::AttackGem(3);
    pub(super) const BLUE_GEM: Self = Self::DefenseGem(3);
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EnemyTile {
    pub id: u32,
    pub stats: EnemyStats,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stair {
    Up,
    Down,
}

/// Solid placeholders until the corresponding floor events are implemented.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Blocker {
    Figure(super::Figure),
    IronDoor,
    MagicDoor,
    Thief,
    OldMan,
    Merchant,
    Shop,
    Notepad,
    ConcealedMerchant,
    ConcealedHolyWater,
    ConcealedRedKey,
    SacredSword,
    JadeShield,
    DormantEnemy(u32),
    DormantItem(u32),
    SymmetryGuide,
    GoldenJarMerchant,
    ScrollMerchant,
    UpFlyer,
    Dragon,
    DragonBody,
    DragonSeal,
    ThiefWall,
    DormantBat,
    SealedGate(DoorColor),
    DormantPortal,
    ArchmageTrigger,
    SorcererTrigger,
    VaultSidePassage,
    Archmage,
    Princess,
}

/// An invisible wall is already solid. Revealing it draws masonry in the same
/// cell, unlike a secret door that disappears to open a passage.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum LetterWall {
    Hidden,
    Revealed,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tile {
    Wall,
    KnightVaultTrigger,
    ShieldPlate,
    LetterWall(LetterWall),
    Lava,
    SecretDoor,
    ConcealedItem(ItemKind),
    Door(DoorColor),
    Stairs(Stair),
    Blocker(Blocker),
    Story(StoryBeat),
    Item(ItemKind),
    Enemy(EnemyTile),
}

impl Tile {
    pub(crate) fn can_phase_through(&self) -> bool {
        match self {
            // Deferred items, monsters and story gates are not ordinary terrain.
            Self::Blocker(
                Blocker::Figure(_)
                | Blocker::DormantEnemy(_)
                | Blocker::ConcealedHolyWater
                | Blocker::DormantItem(_)
                | Blocker::SymmetryGuide
                | Blocker::GoldenJarMerchant
                | Blocker::ScrollMerchant
                | Blocker::JadeShield
                | Blocker::SacredSword
                | Blocker::UpFlyer
                | Blocker::Dragon
                | Blocker::DragonBody
                | Blocker::DragonSeal
                | Blocker::ThiefWall
                | Blocker::DormantBat
                | Blocker::SealedGate(_)
                | Blocker::DormantPortal
                | Blocker::VaultSidePassage
                | Blocker::ArchmageTrigger
                | Blocker::SorcererTrigger
                | Blocker::Archmage
                | Blocker::Princess,
            ) => false,
            Self::Wall
            | Self::LetterWall(_)
            | Self::SecretDoor
            | Self::ConcealedItem(_)
            | Self::Door(_)
            | Self::Blocker(_) => true,
            _ => false,
        }
    }
}

/// Sparse tile map for one floor — empty positions are walkable open ground.
#[derive(Default)]
pub struct Floor {
    tiles: HashMap<TilePos, Tile>,
}

impl Floor {
    pub fn set(&mut self, pos: TilePos, tile: Tile) {
        self.tiles.insert(pos, tile);
    }

    pub fn get(&self, pos: TilePos) -> Option<&Tile> {
        self.tiles.get(&pos)
    }

    pub fn remove(&mut self, pos: TilePos) -> Option<Tile> {
        self.tiles.remove(&pos)
    }

    pub fn iter(&self) -> impl Iterator<Item = (TilePos, &Tile)> + '_ {
        self.tiles.iter().map(|(&k, v)| (k, v))
    }
}
