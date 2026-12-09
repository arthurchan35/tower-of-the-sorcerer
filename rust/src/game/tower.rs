use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail, ensure};
use bevy::prelude::Resource;
use serde::{Deserialize, Serialize};

pub(super) mod checkpoint;

use super::captain::{CaptainBeat, CaptainChapter};
use super::guard_gate::GuardGates;
use super::story::{PrisonBreak, StoryBeat};
use super::{Blocker, DoorColor, EnemyTile, Floor, ItemKind, Stair, Tile, TilePos};
use crate::data::{
    self, EnemyStats, ResourceKind, map_info::MapResourceInfo, resource_info::PropertyTable,
};

#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Location {
    pub floor: i32,
    pub at: TilePos,
}

#[derive(Deserialize)]
struct FloorLinks {
    start_floor: i32,
    floors: Vec<i32>,
    stairs: Vec<Link>,
}

#[derive(Deserialize)]
struct Link {
    floor: i32,
    at: [i32; 2],
    to: i32,
    // Omitted: use the destination floor's player marker.
    landing: Option<[i32; 2]>,
}

/// One mutable tile map per enabled floor, and immutable, directed stair links.
/// Leaving a floor never reloads its map.
#[derive(Resource)]
pub struct Tower {
    pub start: Location,
    pub(super) prison: PrisonBreak,
    guard_gates: GuardGates,
    pub(super) captain: CaptainChapter,
    floors: HashMap<i32, Floor>,
    links: HashMap<Location, Location>,
}

impl Tower {
    pub fn bundled() -> Result<Self> {
        let placements = data::load_map(include_str!("../../assets/data/map.json"))?;
        let stats = data::load_enemy_stats(include_str!("../../assets/data/enemy_stats.json"))?;
        let links = serde_json::from_str(include_str!("../../assets/data/floor_links.json"))?;
        let properties = data::load_properties(include_str!("../../assets/data/properties.json"))?;
        Self::load(
            links,
            &placements,
            &stats,
            &properties,
            PrisonBreak::bundled()?,
            GuardGates::bundled()?,
        )
    }

    fn load(
        config: FloorLinks,
        placements: &[MapResourceInfo],
        stats: &HashMap<u32, EnemyStats>,
        properties: &PropertyTable,
        prison: PrisonBreak,
        guard_gates: GuardGates,
    ) -> Result<Self> {
        let captain = CaptainChapter::bundled()?;
        let mut starts = HashMap::new();
        let mut floors = HashMap::new();
        for id in config.floors {
            ensure!(!floors.contains_key(&id), "duplicate floor {id}");
            let (floor, start) = read_floor(
                id,
                placements,
                stats,
                properties,
                prison.ambush,
                captain.trap(),
            )
            .with_context(|| format!("reading floor {id}"))?;
            floors.insert(id, floor);
            starts.insert(id, start);
        }
        let start = Location {
            floor: config.start_floor,
            at: *starts
                .get(&config.start_floor)
                .context("unknown start floor")?,
        };
        let mut links = HashMap::new();
        for link in config.stairs {
            let from = Location {
                floor: link.floor,
                at: TilePos::new(link.at[0], link.at[1]),
            };
            ensure!(link.floor != link.to, "same-floor stair at {from:?}");
            let marker = starts
                .get(&link.to)
                .with_context(|| format!("unknown destination floor {}", link.to))?;
            let to = Location {
                floor: link.to,
                at: link.landing.map_or(*marker, |[x, y]| TilePos::new(x, y)),
            };
            ensure!(
                matches!(
                    floors.get(&from.floor).and_then(|f| f.get(from.at)),
                    Some(Tile::Stairs(_))
                ),
                "no stair at {from:?}"
            );
            ensure!(
                to.at.in_bounds() && floors[&to.floor].get(to.at).is_none(),
                "occupied or invalid landing {to:?}"
            );
            ensure!(
                links.insert(from, to).is_none(),
                "duplicate link at {from:?}"
            );
        }
        prison.validate(&floors)?;
        guard_gates.red_key.validate(&floors)?;
        guard_gates.silver_shield.validate(&floors)?;
        captain.validate(&floors)?;
        Ok(Self {
            start,
            prison,
            guard_gates,
            captain,
            floors,
            links,
        })
    }

    pub fn floor(&self, id: i32) -> &Floor {
        &self.floors[&id]
    }

    pub(super) fn set(&mut self, site: Location, tile: Tile) {
        self.floors
            .get_mut(&site.floor)
            .expect("loaded floor")
            .set(site.at, tile);
    }

    pub(super) fn clear(&mut self, site: Location) {
        self.floors
            .get_mut(&site.floor)
            .expect("loaded floor")
            .remove(site.at);
    }

    pub(super) fn defeat_enemy(
        &mut self,
        site: Location,
        enemy_id: u32,
    ) -> (Option<Location>, Option<StoryBeat>) {
        self.clear(site);
        let (captain_door, dialogue) = self.captain.record_victory(site, enemy_id);
        let door = [
            &mut self.guard_gates.red_key,
            &mut self.guard_gates.silver_shield,
        ]
        .into_iter()
        .find_map(|gate| gate.record_victory(site, enemy_id))
        .or(captain_door);
        if let Some(door) = door {
            self.clear(door);
        }
        (door, dialogue)
    }

    pub(super) fn confirm_captain(
        &mut self,
        hero: Location,
        beat: CaptainBeat,
    ) -> Option<Vec<Location>> {
        self.captain.confirm(&mut self.floors, hero, beat)
    }

    pub(super) fn landing(&self, stair: Location) -> Option<Location> {
        self.links
            .get(&stair)
            .copied()
            .or_else(|| self.captain.exit(stair))
    }
}

fn read_floor(
    id: i32,
    placements: &[MapResourceInfo],
    stats: &HashMap<u32, EnemyStats>,
    properties: &PropertyTable,
    ambush: Location,
    captain_trap: Location,
) -> Result<(Floor, TilePos)> {
    let mut floor = Floor::default();
    let mut start = None;
    let mut occupied = HashSet::new();
    // F12's northeast corner has two authored records, unlike ordinary secret
    // doors. Until its encounter is implemented it remains a single solid wall.
    let merchant_corner = TilePos::new(10, 10);
    let (mut wall_seen, mut merchant_seen) = (false, false);
    for m in placements.iter().filter(|m| m.level == id) {
        let at = TilePos::from_origin_centered(m.point.x, m.point.y);
        if id == 12 && at == merchant_corner {
            let seen = match (m.kind, m.id) {
                (ResourceKind::Environment, 12) => &mut wall_seen,
                (ResourceKind::Actor, 10) => &mut merchant_seen,
                _ => bail!("unexpected placement on concealed merchant at {at:?}"),
            };
            ensure!(
                !*seen && (m.point.x, m.point.y) == (5.0, 5.0),
                "invalid concealed merchant placement"
            );
            *seen = true;
            continue;
        }
        ensure!(
            at.in_bounds() && occupied.insert(at),
            "invalid or overlapping placement at {at:?}"
        );
        let tile = match (m.kind, m.id) {
            (ResourceKind::Actor, 1) => {
                ensure!(start.replace(at).is_none(), "duplicate player marker");
                continue;
            }
            (ResourceKind::Actor, 13) => Tile::Blocker(Blocker::Thief),
            (ResourceKind::Actor, 3..=5 | 32) => Tile::Blocker(Blocker::OldMan),
            (ResourceKind::Actor, 15 | 16) => Tile::Blocker(Blocker::Shop),
            (ResourceKind::Actor, 7..=9 | 33) => Tile::Blocker(Blocker::Merchant),
            (ResourceKind::Environment, 1) => Tile::Door(DoorColor::Yellow),
            (ResourceKind::Environment, 2) => Tile::Door(DoorColor::Blue),
            (ResourceKind::Environment, 3) => Tile::Door(DoorColor::Red),
            (ResourceKind::Environment, 4) => Tile::Blocker(Blocker::MagicDoor),
            (ResourceKind::Environment, 6) => Tile::Wall,
            (ResourceKind::Environment, 7) => Tile::Stairs(Stair::Up),
            (ResourceKind::Environment, 8) => Tile::Stairs(Stair::Down),
            (ResourceKind::Environment, 10) if ambush == (Location { floor: id, at }) => {
                Tile::Story(StoryBeat::Ambush)
            }
            (ResourceKind::Environment, 13) if captain_trap == (Location { floor: id, at }) => {
                Tile::Story(StoryBeat::Captain(CaptainBeat::Muster))
            }
            (ResourceKind::Environment, 11) => Tile::Blocker(Blocker::IronDoor),
            (ResourceKind::Environment, 12) => Tile::SecretDoor,
            (ResourceKind::Item, 1) => Tile::Item(ItemKind::YellowKey),
            (ResourceKind::Item, 2) => Tile::Item(ItemKind::BlueKey),
            (ResourceKind::Item, 3) => Tile::Item(ItemKind::RedKey),
            (ResourceKind::Item, 5) => Tile::Item(ItemKind::Potion(200)),
            (ResourceKind::Item, 6) => Tile::Item(ItemKind::LARGE_POTION),
            (ResourceKind::Item, 7) => Tile::Item(ItemKind::RED_GEM),
            (ResourceKind::Item, 8) => Tile::Item(ItemKind::BLUE_GEM),
            (ResourceKind::Item, 9) => Tile::Item(ItemKind::Unimplemented),
            (ResourceKind::Item, 11) => Tile::Blocker(Blocker::Notepad),
            (ResourceKind::Item, 24) => Tile::Item(ItemKind::Weapon {
                kind: super::Weapon::IronSword,
                attack_bonus: properties
                    .get(&(m.kind, m.id))
                    .and_then(|p| p.attack_bonus)
                    .filter(|&bonus| bonus > 0)
                    .context("missing or invalid iron sword AttackBonus")?,
            }),
            (ResourceKind::Item, id @ (25 | 27)) => Tile::Item(ItemKind::Shield {
                kind: if id == 25 {
                    super::Shield::IronShield
                } else {
                    super::Shield::SilverShield
                },
                defense_bonus: properties
                    .get(&(m.kind, m.id))
                    .and_then(|p| p.defense_bonus)
                    .filter(|&bonus| bonus > 0)
                    .with_context(|| format!("missing or invalid DefenseBonus for shield {id}"))?,
            }),
            (ResourceKind::Enemy, id) => Tile::Enemy(EnemyTile {
                id,
                stats: *stats
                    .get(&id)
                    .with_context(|| format!("missing stats for enemy {id}"))?,
            }),
            (kind, id) => bail!("unhandled {kind:?} {id} at {at:?}"),
        };
        floor.set(at, tile);
    }
    if id == 12 {
        ensure!(
            wall_seen && merchant_seen,
            "incomplete concealed merchant placement"
        );
        floor.set(merchant_corner, Tile::Blocker(Blocker::ConcealedMerchant));
    }
    Ok((floor, start.context("missing player marker")?))
}

#[cfg(test)]
mod tests;
