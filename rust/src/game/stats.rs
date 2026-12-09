use bevy::prelude::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Weapon {
    IronSword,
}

impl Weapon {
    pub fn name(self) -> &'static str {
        match self {
            Self::IronSword => "Iron Sword",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Shield {
    IronShield,
}

impl Shield {
    pub fn name(self) -> &'static str {
        match self {
            Self::IronShield => "Iron Shield",
        }
    }
}

#[derive(Clone, Copy, Component, Debug, Eq, PartialEq)]
pub struct PlayerStats {
    pub health: i32,
    pub attack: i32,
    pub weapon: Option<Weapon>,
    pub defense: i32,
    pub shield: Option<Shield>,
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
            gold: 0,
            yellow_keys: 0,
            blue_keys: 0,
            red_keys: 0,
        }
    }
}
