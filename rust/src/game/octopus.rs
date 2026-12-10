//! The F15 center has one enemy above one item. Only the live enemy has a 3×3
//! contact area; the eight surrounding squares never become extra save cells.
use anyhow::{Result, ensure};

use super::{Blocker, EnemyTile, Floor, ItemKind, Location, Tile, TilePos, Tower};

pub(super) const ID: u32 = 15;
pub(super) const CENTER: Location = Location {
    floor: 15,
    at: TilePos { col: 5, row: 6 },
};
pub(super) const SEAL: Location = Location {
    floor: 15,
    at: TilePos { col: 5, row: 8 },
};

pub(super) fn covers(site: Location) -> bool {
    site.floor == CENTER.floor && (4..=6).contains(&site.at.col) && (5..=7).contains(&site.at.row)
}

pub(super) fn contact(tower: &Tower, site: Location) -> Option<EnemyTile> {
    if covers(site)
        && let Some(Tile::Enemy(enemy)) = tower.floor(CENTER.floor).get(CENTER.at)
        && enemy.id == ID
    {
        return Some(*enemy);
    }
    None
}

pub(super) fn validate(floor: &Floor) -> Result<()> {
    ensure!(
        floor.get(SEAL.at) == Some(&Tile::Blocker(Blocker::MagicDoor)),
        "missing Octopus seal"
    );
    // These include the old legal retreat squares at row 4.
    for col in 4..=6 {
        for row in 4..=7 {
            let at = TilePos::new(col, row);
            ensure!(
                at == CENTER.at || floor.get(at).is_none(),
                "occupied Octopus footprint/approach at {at:?}"
            );
        }
    }
    Ok(())
}

/// Applied to the live board on victory and to a fresh board on load. The
/// player must still step onto the center to carry the exposed tool.
pub(super) fn release(tower: &mut Tower) {
    tower.set(CENTER, Tile::Item(ItemKind::Pickaxe));
    tower.clear(SEAL);
}

/// The northern chamber has a separate legitimate thief/side route. F7 must
/// not replace either authored opening by phasing the seal or its perimeter.
pub(super) fn blocks_phasing(tower: &Tower, site: Location) -> bool {
    site.floor == SEAL.floor
        && site.at.row >= SEAL.at.row
        && (3..=7).contains(&site.at.col)
        && tower.floor(SEAL.floor).get(SEAL.at).is_some()
}
