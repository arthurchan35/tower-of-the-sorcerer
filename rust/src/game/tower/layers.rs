//! Authored overlays that don't fit the sparse one-tile board. Resolve only
//! these exact pairs; never let JSON order award the hidden item.
use super::*;

pub(super) struct LayeredCell {
    at: TilePos,
    pair: [(ResourceKind, u32); 2],
    tile: Tile,
    seen: [bool; 2],
}

impl LayeredCell {
    pub(super) fn for_floor(floor: i32, stats: &HashMap<u32, EnemyStats>) -> Result<Vec<Self>> {
        use ResourceKind::{Actor, Enemy, Environment, Item};
        let single = match floor {
            12 => (
                [10, 10],
                [(Environment, 12), (Actor, 10)],
                Tile::Blocker(Blocker::ConcealedMerchant),
            ),
            14 => (
                [0, 8],
                [(Environment, 16), (Item, 3)],
                Tile::Blocker(Blocker::ConcealedRedKey),
            ),
            15 => (
                [5, 6],
                [(Enemy, 15), (Item, 13)],
                Tile::Enemy(EnemyTile {
                    id: octopus::ID,
                    stats: *stats.get(&octopus::ID).context("missing Octopus stats")?,
                }),
            ),
            16 => (
                [10, 0],
                [(Environment, 12), (Actor, 18)],
                Tile::Blocker(Blocker::ConcealedHolyWater),
            ),
            19 => (
                [5, 8],
                [(Environment, 12), (Item, 19)],
                Tile::ConcealedItem(ItemKind::Cross),
            ),
            // The authored F22 export contains two identical wall rows on this
            // one cell. Require exactly both; don't deduplicate arbitrary rows.
            22 => ([6, 2], [(Environment, 6); 2], Tile::Wall),
            35 => (
                [5, 5],
                [(Enemy, 23), (Item, 15)],
                Tile::Enemy(EnemyTile {
                    id: dragon::ID,
                    stats: *stats.get(&dragon::ID).context("missing Dragon stats")?,
                }),
            ),
            // As on F22, both copies must exist. Neither a third wall nor a
            // different placement on either cell is an authored overlap.
            37 => {
                return Ok([[5, 3], [9, 3]]
                    .map(|at| Self::new((at, [(Environment, 6); 2], Tile::Wall)))
                    .into());
            }
            _ => return Ok(Vec::new()),
        };
        Ok(vec![Self::new(single)])
    }

    fn new((at, pair, tile): ([i32; 2], [(ResourceKind, u32); 2], Tile)) -> Self {
        Self {
            at: at.into(),
            pair,
            tile,
            seen: [false; 2],
        }
    }

    pub(super) fn take(&mut self, at: TilePos, row: &MapResourceInfo) -> Result<bool> {
        if self.at != at {
            return Ok(false);
        }
        let i = self
            .pair
            .iter()
            .zip(self.seen)
            .position(|(member, seen)| !seen && *member == (row.kind, row.id))
            .with_context(|| {
                format!(
                    "unexpected {:?} {} on {:?} at {at:?}",
                    row.kind, row.id, self.tile
                )
            })?;
        ensure!(
            row.point.x.fract() == 0.0 && row.point.y.fract() == 0.0,
            "off-grid member of {:?} at {at:?}",
            self.tile
        );
        self.seen[i] = true;
        Ok(true)
    }

    pub(super) fn finish(self, floor: &mut Floor) -> Result<()> {
        ensure!(
            self.seen == [true, true],
            "incomplete {:?} at {:?}",
            self.tile,
            self.at
        );
        floor.set(self.at, self.tile);
        Ok(())
    }
}
