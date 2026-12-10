//! The one-use F15 Pickaxe can open either northern F37 treasury. At each
//! supported approach exactly one adjacent tile is an ordinary wall.
use super::{Direction, Floor, ItemKind, Location, PlayerStats, Tile, TilePos, Tower, octopus};
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 37,
        at: TilePos { col, row },
    }
}

#[derive(Clone, Copy)]
pub(super) struct Cache {
    pub approach: Location,
    pub wall: Location,
    prize: fn(TilePos) -> Option<(u32, ItemKind)>,
}

pub(super) const BOMB: Location = site(4, 6);
pub(super) const NORTHWEST: Cache = Cache {
    approach: site(0, 6),
    wall: site(1, 6),
    prize: |at| {
        Some(match (at.col, at.row) {
            (2 | 3, 6) | (4, 7) => (1, ItemKind::YellowKey),
            (2 | 3, 7) | (3 | 4, 8) => (5, ItemKind::Potion(200)),
            _ if at == BOMB.at => (16, ItemKind::Bomb),
            _ => return None,
        })
    },
};
pub(super) const NORTHEAST: Cache = Cache {
    approach: site(6, 10),
    wall: site(6, 9),
    prize: |at| {
        Some(match (at.col, at.row) {
            (6, 6) => (3, ItemKind::RedKey),
            (7 | 8, 6) => (1, ItemKind::YellowKey),
            (6..=8, 7) | (6 | 7, 8) => (5, ItemKind::Potion(200)),
            _ => return None,
        })
    },
};
pub(super) const CACHES: [Cache; 2] = [NORTHWEST, NORTHEAST];

impl Cache {
    pub(super) fn contains(self, site: Location) -> bool {
        site.floor == self.wall.floor && (site == self.wall || (self.prize)(site.at).is_some())
    }
}

pub(super) fn prize(at: TilePos) -> Option<(u32, ItemKind)> {
    CACHES.iter().find_map(|cache| (cache.prize)(at))
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    let neighbors = |at: TilePos| {
        [
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ]
        .into_iter()
        .map(move |dir| at.step(dir))
    };
    for cache in CACHES {
        let mut walls =
            neighbors(cache.approach.at).filter(|&at| floor.get(at) == Some(&Tile::Wall));
        ensure!(
            floor.get(cache.approach.at).is_none()
                && walls.next() == Some(cache.wall.at)
                && walls.next().is_none(),
            "expected one ordinary wall at the Pickaxe approach {:?}",
            cache.approach
        );
        for (at, tile) in floor.iter() {
            if let Some((_, item)) = (cache.prize)(at) {
                ensure!(
                    *tile == Tile::Item(item)
                        && neighbors(at).all(|next| (cache.prize)(next).is_some()
                            || floor.get(next) == Some(&Tile::Wall)),
                    "wrong Pickaxe cache item or boundary at {at:?}"
                );
            }
        }
    }
    Ok(())
}

pub(super) fn use_pickaxe(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    hero: Location,
) -> Option<Location> {
    let cache = CACHES.iter().find(|cache| cache.approach == hero)?;
    if !stats.has_pickaxe
        || tower
            .floor(octopus::CENTER.floor)
            .get(octopus::CENTER.at)
            .is_some()
        || !CACHES
            .iter()
            .all(|c| tower.floor(c.wall.floor).get(c.wall.at) == Some(&Tile::Wall))
    {
        return None;
    }
    tower.clear(cache.wall);
    stats.has_pickaxe = false;
    Some(cache.wall)
}

/// Even developer phasing cannot enter the unopened cache or take its prizes.
pub(super) fn sealed_prize(tower: &Tower, target: Location) -> bool {
    CACHES
        .iter()
        .any(|c| c.contains(target) && tower.floor(c.wall.floor).get(c.wall.at).is_some())
}
