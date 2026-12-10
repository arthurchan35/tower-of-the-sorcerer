//! A single F35 enemy covers the hidden charm, three potions and five otherwise
//! empty squares. The board is the live state; the checkpoint stores only the
//! win and which of its four separate ground items have since been collected.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{Blocker, EnemyTile, Floor, ItemKind, Location, Tile, TilePos, Tower};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: 35,
        at: TilePos { col: x, row: y },
    }
}
pub(super) const ID: u32 = 23;
pub(super) const CENTER: Location = site(5, 5);
pub(super) const SEAL: Location = site(5, 8);
pub(super) const MOUTH: Location = site(5, 3);
pub(super) const PRIZES: [(Location, ItemKind); 4] = [
    (CENTER, ItemKind::FreezeCharm),
    (site(4, 6), ItemKind::LARGE_POTION),
    (site(5, 6), ItemKind::LARGE_POTION),
    (site(6, 6), ItemKind::LARGE_POTION),
];
// CENTER is already reconciled by the normal Fought event.
pub(super) const CHANGES: [Location; 9] = [
    site(4, 4),
    site(5, 4),
    site(6, 4),
    site(4, 5),
    site(6, 5),
    site(4, 6),
    site(5, 6),
    site(6, 6),
    SEAL,
];

#[derive(Serialize, Deserialize, Copy, Clone, Debug)]
#[serde(deny_unknown_fields)]
pub(crate) struct Victory {
    claimed: u8,
}
impl Victory {
    pub(super) fn valid(self) -> bool {
        self.claimed < 16
    }
    pub(super) fn has(self, index: usize) -> bool {
        self.claimed & (1 << index) != 0
    }
}

pub(super) fn owns(s: Location) -> bool {
    s == CENTER || CHANGES.contains(&s)
}

pub(super) fn live(tower: &Tower) -> Option<EnemyTile> {
    match tower.floor(35).get(CENTER.at) {
        Some(Tile::Enemy(e)) if e.id == ID => Some(*e),
        _ => None,
    }
}

/// Never let developer movement inside side masonry contact the Dragon or
/// skip the independently sealed north. Only the southern row has an open
/// neighboring stance on the original board.
pub(super) fn south_contact(from: Location, to: Location) -> bool {
    from.floor == 35
        && to.floor == 35
        && from.at.row == 3
        && to.at.row == 4
        && from.at.col == to.at.col
        && (4..=6).contains(&to.at.col)
}

pub(super) fn cover(floor: &mut Floor) -> Result<()> {
    ensure!(
        floor.get(SEAL.at) == Some(&Tile::Blocker(Blocker::DragonSeal)),
        "missing Dragon seal"
    );
    ensure!(
        matches!(floor.get(CENTER.at), Some(Tile::Enemy(e)) if e.id == ID),
        "missing Dragon"
    );
    for &s in &CHANGES[..8] {
        let expected = (s.at.row == 6).then_some(Tile::Item(ItemKind::LARGE_POTION));
        ensure!(
            floor.get(s.at) == expected.as_ref(),
            "invalid Dragon footprint at {:?}",
            s.at
        );
        floor.set(s.at, Tile::Blocker(Blocker::DragonBody));
    }
    Ok(())
}

pub(super) fn release(tower: &mut Tower, won: Victory) {
    for s in CHANGES {
        tower.clear(s);
    }
    for (i, (s, item)) in PRIZES.into_iter().enumerate() {
        if won.has(i) {
            tower.clear(s);
        } else {
            tower.set(s, Tile::Item(item));
        }
    }
}

pub(super) fn defeat(tower: &mut Tower) {
    release(tower, Victory { claimed: 0 });
}

#[cfg(any(test, not(feature = "dev-tools")))]
pub(super) fn capture(tower: &Tower) -> Option<Victory> {
    if live(tower).is_some() {
        return None;
    }
    let mut claimed = 0;
    for (i, (s, _)) in PRIZES.iter().enumerate() {
        if tower.floor(35).get(s.at).is_none() {
            claimed |= 1 << i;
        }
    }
    Some(Victory { claimed })
}
