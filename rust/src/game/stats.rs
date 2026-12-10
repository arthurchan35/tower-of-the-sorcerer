use bevy::prelude::*;
use serde::{Deserialize, Serialize};

/// Largest stat or key count representable by the existing checkpoint format.
pub(super) const MAX_SAVED_STAT: i32 = 1_000_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Weapon {
    IronSword,
    SilverSword,
    KnightSword,
    JadeSword,
    SacredSword,
}

impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Self::IronSword => "Iron Sword",
            Self::SilverSword => "Silver Sword",
            Self::KnightSword => "Knight Sword",
            Self::JadeSword => "Jade Sword",
            Self::SacredSword => "Sacred Sword",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Shield {
    IronShield,
    SilverShield,
    KnightShield,
    JadeShield,
    SacredShield,
}

impl Shield {
    pub fn name(self) -> &'static str {
        match self {
            Self::IronShield => "Iron Shield",
            Self::SilverShield => "Silver Shield",
            Self::KnightShield => "Knight Shield",
            Self::JadeShield => "Jade Shield",
            Self::SacredShield => "Sacred Shield",
        }
    }
}

#[derive(Clone, Copy, Component, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct PlayerStats {
    pub health: i32,
    pub attack: i32,
    pub weapon: Option<Weapon>,
    pub defense: i32,
    pub shield: Option<Shield>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_cross: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_pickaxe: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_bomb: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_holy_water: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_dragon_dagger: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_freeze_charm: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub has_lucky_coin: bool,
    pub gold: i32,
    pub yellow_keys: u32,
    pub blue_keys: u32,
    pub red_keys: u32,
}

impl Default for PlayerStats {
    fn default() -> Self {
        Self {
            health: 1000,
            attack: 100,
            weapon: None,
            defense: 100,
            shield: None,
            has_cross: false,
            has_pickaxe: false,
            has_bomb: false,
            has_holy_water: false,
            has_dragon_dagger: false,
            has_freeze_charm: false,
            has_lucky_coin: false,
            gold: 0,
            yellow_keys: 0,
            blue_keys: 0,
            red_keys: 0,
        }
    }
}
