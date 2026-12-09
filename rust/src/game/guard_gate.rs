//! A guard is identified by its authored enemy ID and location, not by the
//! total number of enemies killed. Only combat victories consume guards.
use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::{Blocker, Floor, Location, Tile, TilePos};

#[derive(Deserialize)]
pub(super) struct GuardGates {
    red_key: GuardGate,
    pub(super) silver_shield: GuardGate,
    // Each wing lists its entrance gate first, then the treasury gate.
    pub(super) silver_sword: [GuardGate; 2],
    east_vault: [GuardGate; 2],
}

impl GuardGates {
    pub(super) fn iter_mut(&mut self) -> impl Iterator<Item = &mut GuardGate> {
        [&mut self.red_key, &mut self.silver_shield]
            .into_iter()
            .chain(&mut self.silver_sword)
            .chain(&mut self.east_vault)
    }

    pub(super) fn validate(&self, floors: &HashMap<i32, Floor>) -> Result<()> {
        let mut doors = HashSet::new();
        let mut guards = HashSet::new();
        for gate in [&self.red_key, &self.silver_shield]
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
            for &at in &gate.guards {
                let site = Location {
                    floor: gate.door.floor,
                    at,
                };
                ensure!(guards.insert(site), "guard is credited twice at {site:?}");
            }
        }
        Ok(())
    }

    /// Each upper roster is behind its own entrance gate. Read its original
    /// positions before pruning defeated guards during checkpoint restoration.
    pub(super) fn validate_wings(&self, empty: &impl Fn(Location) -> bool) -> Result<()> {
        for [entrance, upper] in [&self.silver_sword, &self.east_vault] {
            ensure!(
                empty(entrance.door)
                    || !upper.guards.iter().any(|&at| empty(Location {
                        floor: upper.door.floor,
                        at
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

#[derive(Deserialize)]
pub(super) struct GuardGate {
    door: Location,
    enemy_id: u32,
    // Starts with the authored roster; the live list contains uncredited guards.
    guards: Vec<TilePos>,
}

impl GuardGate {
    pub(super) fn door(&self) -> Location {
        self.door
    }

    pub(super) fn validate(&self, floors: &HashMap<i32, Floor>) -> Result<()> {
        let floor = floors
            .get(&self.door.floor)
            .context("missing guard-gate floor")?;
        ensure!(
            matches!(
                floor.get(self.door.at),
                Some(Tile::Blocker(Blocker::MagicDoor))
            ),
            "no magic door at {:?}",
            self.door
        );
        let mut unique = HashSet::new();
        ensure!(!self.guards.is_empty(), "guard gate has no guards");
        for &at in &self.guards {
            ensure!(unique.insert(at), "duplicate guard at {at:?}");
            ensure!(
                matches!(floor.get(at), Some(Tile::Enemy(enemy)) if enemy.id == self.enemy_id),
                "expected guard {} at {at:?} on floor {}",
                self.enemy_id,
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
        self.guards.retain(|&at| {
            !empty(Location {
                floor: self.door.floor,
                at,
            })
        });
        if self.guards.is_empty() {
            floors
                .get_mut(&self.door.floor)
                .unwrap()
                .remove(self.door.at);
        }
    }

    pub(super) fn record_victory(&mut self, site: Location, enemy_id: u32) -> Option<Location> {
        if site.floor != self.door.floor || enemy_id != self.enemy_id {
            return None;
        }
        let i = self.guards.iter().position(|&at| at == site.at)?;
        self.guards.swap_remove(i);
        self.guards.is_empty().then_some(self.door)
    }
}
