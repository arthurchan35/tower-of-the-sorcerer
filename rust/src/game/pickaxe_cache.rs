//! One Pickaxe, three supported approaches. Breaking masonry and taking
//! what lies behind it are independent actions on ordinary board cells.
use super::{
    Blocker, Direction, Floor, ItemKind, Location, PlayerStats, Tile, TilePos, Tower, Weapon,
    octopus, wizard,
};
use anyhow::{Result, ensure};

const fn site(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct Breach {
    pub approach: Location,
    pub wall: Location,
}

pub(super) const NORTHWEST: Breach = Breach {
    approach: site(37, 0, 6),
    wall: site(37, 1, 6),
};
pub(super) const NORTHEAST: Breach = Breach {
    approach: site(37, 6, 10),
    wall: site(37, 6, 9),
};
pub(super) const JADE: Breach = Breach {
    approach: site(wizard::EAST_ENTRY, 10, 1),
    wall: site(wizard::EAST_ENTRY, 9, 1),
};
pub(super) const BREACHES: [Breach; 3] = [NORTHWEST, NORTHEAST, JADE];
pub(super) const BOMB: Location = site(37, 4, 6);
pub(super) const SWORD: Location = site(wizard::EAST_ENTRY, 7, 1);
pub(super) const JADE_BONUS: i32 = 50;
pub(super) const JADE_ITEM: ItemKind = ItemKind::Weapon {
    kind: Weapon::JadeSword,
    attack_bonus: JADE_BONUS,
};

struct Cache {
    breach: Breach,
    prize: fn(TilePos) -> Option<(u32, ItemKind)>,
}

const F37_CACHES: [Cache; 2] = [
    Cache {
        breach: NORTHWEST,
        prize: |at| {
            Some(match (at.col, at.row) {
                (2 | 3, 6) | (4, 7) => (1, ItemKind::YellowKey),
                (2 | 3, 7) | (3 | 4, 8) => (5, ItemKind::Potion(200)),
                _ if at == BOMB.at => (16, ItemKind::Bomb),
                _ => return None,
            })
        },
    },
    Cache {
        breach: NORTHEAST,
        prize: |at| {
            Some(match (at.col, at.row) {
                (6, 6) => (3, ItemKind::RedKey),
                (7 | 8, 6) => (1, ItemKind::YellowKey),
                (6..=8, 7) | (6 | 7, 8) => (5, ItemKind::Potion(200)),
                _ => return None,
            })
        },
    },
];

impl Cache {
    fn contains(&self, site: Location) -> bool {
        site.floor == self.breach.wall.floor
            && (site == self.breach.wall || (self.prize)(site.at).is_some())
    }
}

pub(super) fn northeast_contains(site: Location) -> bool {
    F37_CACHES
        .iter()
        .any(|c| c.breach == NORTHEAST && c.contains(site))
}

pub(super) fn jade_contains(site: Location) -> bool {
    site == JADE.wall
        || site.floor == SWORD.floor && matches!((site.at.col, site.at.row), (6..=8, 0..=2))
}

pub(super) fn f37_prize(at: TilePos) -> Option<(u32, ItemKind)> {
    F37_CACHES.iter().find_map(|cache| (cache.prize)(at))
}

fn neighbors(at: TilePos) -> impl Iterator<Item = TilePos> {
    [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ]
    .into_iter()
    .map(move |dir| at.step(dir))
}

fn validate_approach(floor: &Floor, breach: Breach) -> Result<()> {
    let mut walls = neighbors(breach.approach.at).filter(|&at| floor.get(at) == Some(&Tile::Wall));
    ensure!(
        floor.get(breach.approach.at).is_none()
            && walls.next() == Some(breach.wall.at)
            && walls.next().is_none(),
        "expected one ordinary wall at the Pickaxe approach {:?}",
        breach.approach
    );
    Ok(())
}

pub(super) fn validate_f37(floor: &Floor) -> Result<()> {
    for cache in F37_CACHES {
        validate_approach(floor, cache.breach)?;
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

/// The 3×3 southern chamber contains eight ordinary empty cells, not
/// eight unclaimed prizes. Its north magic door is never a Pickaxe wall.
pub(super) fn validate_jade(floor: &Floor) -> Result<()> {
    validate_approach(floor, JADE)?;
    for col in 5..=9 {
        for row in 0..=3 {
            let at = TilePos::new(col, row);
            let expected = match (col, row) {
                (7, 3) => Some(Tile::Blocker(Blocker::MagicDoor)),
                (5 | 9, _) | (_, 3) => Some(Tile::Wall),
                _ if at == SWORD.at => Some(Tile::Item(JADE_ITEM)),
                _ => None,
            };
            ensure!(
                floor.get(at) == expected.as_ref(),
                "wrong Jade chamber cell at {at:?}"
            );
        }
    }
    Ok(())
}

pub(super) fn use_pickaxe(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    hero: Location,
) -> Option<Location> {
    let breach = BREACHES.iter().find(|b| b.approach == hero)?;
    if !stats.has_pickaxe
        || tower.pickaxe_breach.is_some()
        || tower.floor(breach.wall.floor).get(breach.wall.at) != Some(&Tile::Wall)
        || [octopus::CENTER, octopus::SEAL]
            .iter()
            .any(|s| tower.floor(s.floor).get(s.at).is_some())
    {
        return None;
    }
    tower.clear(breach.wall);
    tower.pickaxe_breach = Some(*breach);
    stats.has_pickaxe = false;
    Some(breach.wall)
}

/// F37 prizes fill their enclosed rooms; F48 already makes all masonry
/// unphaseable, and ordinary collision alone protects its empty floor.
pub(super) fn sealed_prize(tower: &Tower, target: Location) -> bool {
    F37_CACHES.iter().any(|c| {
        c.contains(target)
            && tower
                .floor(c.breach.wall.floor)
                .get(c.breach.wall.at)
                .is_some()
    })
}
