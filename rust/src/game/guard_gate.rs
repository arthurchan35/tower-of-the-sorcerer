//! A guard is identified by its authored enemy ID and location, not by the
//! total number of enemies killed. Only combat victories consume guards.
use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::{Blocker, Floor, Location, Tile, TilePos};

#[derive(Deserialize)]
pub(super) struct GuardGates {
    pub(super) red_key: GuardGate,
    pub(super) silver_shield: GuardGate,
}

impl GuardGates {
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
