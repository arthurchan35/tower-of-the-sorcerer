//! A guard is identified by its authored enemy ID and location, not by the
//! total number of enemies killed. Only combat victories consume guards.
use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::{Blocker, Floor, ItemKind, Location, Tile, TilePos};

pub(super) const SLIME_SEAL: Location = Location {
    floor: 30,
    at: TilePos { col: 5, row: 7 },
};

pub(super) const VETERAN_SEAL: Location = Location {
    floor: 32,
    at: TilePos { col: 1, row: 2 },
};

pub(super) const F49_LOWER: Location = Location {
    floor: super::wizard::RED_ENTRY,
    at: TilePos { col: 5, row: 2 },
};

pub(super) const F49_UPPER: Location = Location {
    floor: super::wizard::RED_ENTRY,
    at: TilePos { col: 5, row: 4 },
};

#[derive(Deserialize)]
pub(super) struct GuardGates {
    red_key: GuardGate,
    pub(super) red_cache: GuardGate,
    pub(super) silver_shield: GuardGate,
    // Each wing lists its entrance gate first, then the treasury gate.
    pub(super) silver_sword: [GuardGate; 2],
    east_vault: [GuardGate; 2],
    pub(super) slime_gate: GuardGate,
    veteran_gate: GuardGate,
    knight_shield: GuardGate,
    sacred_shield: GuardGate,
    f45_east: GuardGate,
    pub(super) f45_west: GuardGate,
    pub(super) f49_lower: GuardGate,
    pub(super) f49_upper: GuardGate,
}

impl GuardGates {
    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut GuardGate> {
        [
            &mut self.red_key,
            &mut self.silver_shield,
            &mut self.red_cache,
            &mut self.slime_gate,
            &mut self.veteran_gate,
            &mut self.knight_shield,
            &mut self.sacred_shield,
            &mut self.f45_east,
            &mut self.f45_west,
            &mut self.f49_lower,
            &mut self.f49_upper,
        ]
        .into_iter()
        .chain(&mut self.silver_sword)
        .chain(&mut self.east_vault)
    }

    pub(super) fn validate(&self, floors: &HashMap<i32, Floor>) -> Result<()> {
        let mut doors = HashSet::new();
        let mut guards = HashSet::new();
        for gate in [
            &self.red_key,
            &self.silver_shield,
            &self.red_cache,
            &self.slime_gate,
            &self.veteran_gate,
            &self.knight_shield,
            &self.sacred_shield,
            &self.f45_east,
            &self.f45_west,
            &self.f49_lower,
            &self.f49_upper,
        ]
        .into_iter()
        .chain(&self.silver_sword)
        .chain(&self.east_vault)
        {
            gate.validate(floors)?;
            ensure!(
                doors.insert(gate.door),
                "two guard gates credited to {:?}",
                gate.door
            );
            for guard in &gate.guards {
                let site = Location {
                    floor: gate.door.floor,
                    at: guard.at,
                };
                ensure!(guards.insert(site), "guard is credited twice at {site:?}");
            }
        }
        // The ordinary two-guard seals watch the two lower diagonals.
        // A descriptor that happens to name another valid enemy is still wrong.
        for (gate, seal, enemy_id) in [
            (&self.veteran_gate, VETERAN_SEAL, 21),
            (&self.knight_shield, super::shield_trap::SOUTH, 21),
            (&self.sacred_shield, super::flyer::SEAL, super::flyer::ELITE),
            (&self.f49_lower, F49_LOWER, 27),
            (&self.f49_upper, F49_UPPER, 30),
        ] {
            ensure!(
                gate.door == seal
                    && gate.guards.len() == 2
                    && gate.guards.iter().all(|g| {
                        g.enemy_id == enemy_id
                            && g.at.row == seal.at.row - 1
                            && g.at.col.abs_diff(seal.at.col) == 1
                    }),
                "wrong gate or diagonal guards at {seal:?}"
            );
        }
        // Each F45 seal watches only its own two original right diagonals.
        use super::wizard::{east_seal as east, west_seal as west};
        for (gate, door, roster, id) in [
            (&self.f45_east, east::SEAL, east::GUARDS, east::ID),
            (&self.f45_west, west::SEAL, west::GUARDS, west::ID),
        ] {
            ensure!(
                gate.door == door
                    && gate.guards.len() == roster.len()
                    && roster
                        .iter()
                        .all(|s| gate.guards.iter().any(|g| g.at == s.at && g.enemy_id == id)),
                "wrong F45 seal or guards at {door:?}"
            );
        }
        // The slime formation occupies this entire row's six enemy cells. Unlike the
        // two-guard rooms, a missing member must not silently make the seal cheaper.
        let door = self.slime_gate.door;
        ensure!(
            door == SLIME_SEAL
                && self.slime_gate.guards.len() == 6
                && floors[&door.floor]
                    .iter()
                    .filter(|(_, t)| matches!(t, Tile::Enemy(_)))
                    .count()
                    == 6,
            "wrong slime formation"
        );
        Ok(())
    }

    /// Each upper roster is behind its own entrance gate. Read its original
    /// positions before pruning defeated guards during checkpoint restoration.
    pub(super) fn validate_wings(&self, empty: &impl Fn(Location) -> bool) -> Result<()> {
        for [entrance, upper] in [&self.silver_sword, &self.east_vault] {
            ensure!(
                empty(entrance.door)
                    || !upper.guards.iter().any(|guard| empty(Location {
                        floor: upper.door.floor,
                        at: guard.at
                    })),
                "defeated guard behind sealed entrance at {:?}",
                entrance.door
            );
        }
        Ok(())
    }

    pub(super) fn bundled() -> Result<Self> {
        Ok(serde_json::from_str(include_str!(
            "../../assets/data/guard_gates.json"
        ))?)
    }
}

/// Most seals disappear; the F14 wall instead exposes its underlying, uncollected key.
#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum GateEffect {
    #[default]
    Open,
    RevealRedKey,
}

#[derive(Deserialize)]
struct Guard {
    at: TilePos,
    enemy_id: u32,
}

#[derive(Deserialize)]
pub(super) struct GuardGate {
    #[serde(default)]
    effect: GateEffect,
    door: Location,
    // Starts with the authored roster; the live list contains uncredited guards.
    guards: Vec<Guard>,
}

impl GuardGate {
    pub(super) fn door(&self) -> Location {
        self.door
    }

    pub(super) fn any_defeated(&self, empty: &impl Fn(Location) -> bool) -> bool {
        self.guards.iter().any(|guard| {
            empty(Location {
                at: guard.at,
                ..self.door
            })
        })
    }

    pub(super) fn validate(&self, floors: &HashMap<i32, Floor>) -> Result<()> {
        let floor = floors
            .get(&self.door.floor)
            .context("missing guard-gate floor")?;
        ensure!(
            floor.get(self.door.at)
                == Some(&Tile::Blocker(match self.effect {
                    GateEffect::Open => Blocker::MagicDoor,
                    GateEffect::RevealRedKey => Blocker::ConcealedRedKey,
                })),
            "wrong seal at {:?}",
            self.door
        );
        let mut unique = HashSet::new();
        ensure!(!self.guards.is_empty(), "guard gate has no guards");
        for &Guard { at, enemy_id } in &self.guards {
            ensure!(unique.insert(at), "duplicate guard at {at:?}");
            ensure!(
                matches!(floor.get(at), Some(Tile::Enemy(enemy)) if enemy.id == enemy_id),
                "expected guard {} at {at:?} on floor {}",
                enemy_id,
                self.door.floor
            );
        }
        Ok(())
    }

    /// Rebuild the remaining roster from saved cells, never from a saved kill count.
    pub(super) fn restore(
        &mut self,
        floors: &mut HashMap<i32, Floor>,
        empty: &impl Fn(Location) -> bool,
    ) {
        self.guards.retain(|guard| {
            !empty(Location {
                floor: self.door.floor,
                at: guard.at,
            })
        });
        if self.guards.is_empty() {
            self.open(floors);
        }
    }

    fn open(&self, floors: &mut HashMap<i32, Floor>) {
        let floor = floors
            .get_mut(&self.door.floor)
            .expect("validated seal floor");
        match self.effect {
            GateEffect::Open => {
                floor.remove(self.door.at);
            }
            GateEffect::RevealRedKey => floor.set(self.door.at, Tile::Item(ItemKind::RedKey)),
        }
    }

    pub(super) fn record_victory(
        &mut self,
        floors: &mut HashMap<i32, Floor>,
        site: Location,
        enemy_id: u32,
    ) -> Option<Location> {
        if site.floor != self.door.floor {
            return None;
        }
        let i = self
            .guards
            .iter()
            .position(|g| g.at == site.at && g.enemy_id == enemy_id)?;
        self.guards.swap_remove(i);
        if self.guards.is_empty() {
            self.open(floors);
            Some(self.door)
        } else {
            None
        }
    }
}
