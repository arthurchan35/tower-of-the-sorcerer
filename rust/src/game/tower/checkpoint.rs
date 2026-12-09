//! A checkpoint describes changes to the bundled game, not a second map format.
//! Static links, scenery, enemy stats, and chapter layout always come from the
//! matching content revision. Nothing touched by staging belongs to the live run.
use std::collections::BTreeMap;

#[cfg(any(test, not(feature = "dev-tools")))]
use anyhow::Context;
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};

use super::*;
use crate::game::{GRID_SIZE, PlayerStats, captain::StablePhase};

const SCHEMA: u32 = 1;
// Bump for incompatible authored data or encounter semantics, not for code-only fixes.
const CONTENT: &str = "tower-f01-f11-v1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Checkpoint {
    schema: u32,
    content: String,
    hero: Location,
    stats: PlayerStats,
    captain: StablePhase,
    cells: Vec<Delta>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Delta {
    site: Location,
    value: Cell,
}

/// Only tiles that gameplay can introduce need a wire representation.
/// An enemy carries an ID, never editable combat stats.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Cell {
    Empty,
    Enemy(u32),
    MagicDoor,
    UpStair,
    Tunnel,
    Farewell,
    CaptainOutro,
    LargePotion,
    RedGem,
    BlueGem,
    YellowKey,
}

impl Cell {
    fn from_tile(tile: Option<&Tile>) -> Option<Self> {
        Some(match tile {
            None => Self::Empty,
            Some(Tile::Enemy(e)) => Self::Enemy(e.id),
            Some(Tile::Blocker(Blocker::MagicDoor)) => Self::MagicDoor,
            Some(Tile::Stairs(Stair::Up)) => Self::UpStair,
            Some(Tile::Story(StoryBeat::Tunnel)) => Self::Tunnel,
            Some(Tile::Story(StoryBeat::Farewell)) => Self::Farewell,
            Some(Tile::Story(StoryBeat::Captain(CaptainBeat::Outro))) => Self::CaptainOutro,
            Some(Tile::Item(ItemKind::LARGE_POTION)) => Self::LargePotion,
            Some(Tile::Item(ItemKind::RED_GEM)) => Self::RedGem,
            Some(Tile::Item(ItemKind::BLUE_GEM)) => Self::BlueGem,
            Some(Tile::Item(ItemKind::YellowKey)) => Self::YellowKey,
            _ => return None,
        })
    }
}

fn board_cells(tower: &Tower) -> impl Iterator<Item = Location> {
    let mut ids: Vec<_> = tower.floors.keys().copied().collect();
    ids.sort_unstable();
    ids.into_iter().flat_map(|floor| {
        (0..GRID_SIZE).flat_map(move |x| {
            (0..GRID_SIZE).map(move |y| Location {
                floor,
                at: TilePos::new(x, y),
            })
        })
    })
}

#[cfg(any(test, not(feature = "dev-tools")))]
impl Checkpoint {
    pub(crate) fn capture(tower: &Tower, hero: Location, stats: PlayerStats) -> Result<Self> {
        let baseline = Tower::bundled()?;
        let mut cells = Vec::new();
        for site in board_cells(&baseline) {
            let actual = tower.floor(site.floor).get(site.at);
            if actual != baseline.floor(site.floor).get(site.at) {
                cells.push(Delta {
                    site,
                    value: Cell::from_tile(actual).context("unsupported tile change")?,
                });
            }
        }
        let checkpoint = Self {
            schema: SCHEMA,
            content: CONTENT.into(),
            hero,
            stats,
            captain: tower
                .captain
                .stable_phase()
                .context("finish the captain dialogue first")?,
            cells,
        };
        checkpoint.validate_hero(tower)?;
        Ok(checkpoint)
    }
}

impl Checkpoint {
    fn validate_hero(&self, tower: &Tower) -> Result<()> {
        ensure!(
            self.hero.at.in_bounds()
                && tower
                    .floors
                    .get(&self.hero.floor)
                    .is_some_and(|f| f.get(self.hero.at).is_none()),
            "hero is not on open ground"
        );
        // Far above the total available in this content revision and far below
        // overflow when the combat / pickup arithmetic adds its next modifier.
        const LIMIT: i32 = 1_000_000;
        let s = self.stats;
        ensure!(
            (1..=LIMIT).contains(&s.health)
                && (1..=LIMIT).contains(&s.attack)
                && (0..=LIMIT).contains(&s.defense)
                && (0..=LIMIT).contains(&s.gold)
                && [s.yellow_keys, s.blue_keys, s.red_keys]
                    .into_iter()
                    .all(|k| k <= LIMIT as u32),
            "invalid hero stats"
        );
        Ok(())
    }

    pub(crate) fn stage(self) -> Result<(Tower, Location, PlayerStats)> {
        ensure!(self.schema == SCHEMA, "incompatible save format");
        ensure!(self.content == CONTENT, "incompatible tower content");
        let baseline = Tower::bundled()?;
        ensure!(
            self.cells.len() <= baseline.floors.len() * (GRID_SIZE * GRID_SIZE) as usize,
            "too many cell changes"
        );
        let mut changes = BTreeMap::new();
        for d in &self.cells {
            ensure!(
                baseline.floors.contains_key(&d.site.floor) && d.site.at.in_bounds(),
                "invalid cell coordinate"
            );
            ensure!(
                changes
                    .last_key_value()
                    .is_none_or(|(&last, _)| last < d.site),
                "duplicate or unsorted cell"
            );
            ensure!(
                Cell::from_tile(baseline.floor(d.site.floor).get(d.site.at)) != Some(d.value),
                "redundant cell change"
            );
            changes.insert(d.site, d.value);
        }
        let empty = |site: Location| {
            changes.get(&site).map_or_else(
                || baseline.floor(site.floor).get(site.at).is_none(),
                |v| *v == Cell::Empty,
            )
        };

        let mut staged = Tower::bundled()?;
        staged.prison.restore(&mut staged, &empty);
        staged.red_key_gate.restore(&mut staged.floors, &empty);
        staged
            .captain
            .restore(&mut staged.floors, self.captain, &empty, self.hero)?;

        // Projection produces the maximal board for the requested story phase.
        // A cell must match exactly, or be an ordinary consumed pickup, door or
        // defeated enemy. Even a valid enemy ID cannot be moved to another cell.
        for site in board_cells(&baseline) {
            let expected = staged.floor(site.floor).get(site.at);
            let matches = match changes.get(&site) {
                Some(&value) => Cell::from_tile(expected) == Some(value),
                None => expected == baseline.floor(site.floor).get(site.at),
            };
            if matches {
                continue;
            }
            let removable = match expected {
                Some(Tile::Enemy(e)) => staged.captain.contact(site, e.id).is_none(),
                Some(Tile::Item(_) | Tile::Door(_) | Tile::SecretDoor) => true,
                _ => false,
            };
            if !removable || !empty(site) {
                bail!("cell does not match the chapter at {site:?}");
            }
            staged.clear(site);
        }
        self.validate_hero(&staged)?;
        Ok((staged, self.hero, self.stats))
    }
}
