//! F24's original on-load event consumes the F26 revelation, not the red key.
//! Geometry is a projection of Plot18; the ordinary door is paid separately.
use anyhow::{Result, ensure};

use super::{Blocker, DoorColor, Floor, Location, Stair, Tile, TilePos, Tower, puppet::Plot18};

pub(super) const FLOOR: i32 = 24;
const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: FLOOR,
        at: TilePos { col, row },
    }
}
pub(super) const ENTRY: Location = site(1, 0);
pub(super) const DOOR: Location = site(5, 3);
const PASSAGE: [Location; 3] = [site(5, 7), site(5, 8), site(5, 9)];
const SIDES: [Location; 2] = [site(4, 10), site(6, 10)];

pub(super) fn owns(s: Location) -> bool {
    PASSAGE.contains(&s) || SIDES.contains(&s)
}

// Keep the chamber's enclosing stone and paid mouth real even under F7.
// Ordinary masonry away from the gallery remains available for debugging.
pub(super) fn blocks_phasing(s: Location) -> bool {
    s.floor == FLOOR && (3..=7).contains(&s.at.col) && s.at.row >= 1
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    // North first; the outer rim and southwest stairs determine which old
    // poses can be migrated without moving the player across a locked door.
    for (y, row) in [
        b".....P.....",
        b"...#####...",
        b"..#######..",
        b".#########.",
        b".###...###.",
        b".###...###.",
        b".###...###.",
        b".####R####.",
        b"..###.###..",
        b".^.##.##...",
        b"v..........",
    ]
    .into_iter()
    .rev()
    .enumerate()
    {
        for (x, &ch) in row.iter().enumerate() {
            let expected = match ch {
                b'#' => Some(Tile::Wall),
                b'P' => Some(Tile::Blocker(Blocker::DormantPortal)),
                b'R' => Some(Tile::Door(DoorColor::Red)),
                b'^' => Some(Tile::Stairs(Stair::Up)),
                b'v' => Some(Tile::Stairs(Stair::Down)),
                _ => None,
            };
            let at = TilePos::new(x as i32, y as i32);
            ensure!(
                floor.get(at) == expected.as_ref(),
                "invalid F24 corridor at {at:?}"
            );
        }
    }
    Ok(())
}

pub(super) fn project(tower: &mut Tower) {
    for s in PASSAGE {
        tower.clear(s);
    }
    for s in SIDES {
        tower.set(s, Tile::Wall);
    }
}

pub(super) fn arrive(tower: &mut Tower, hero: &mut Location) {
    if hero.floor != FLOOR || tower.plot18 != Some(Plot18::PuppetRevealed) {
        return;
    }
    // A genuine v20 save may already be standing where new masonry goes.
    // Staging validates the old pose first. Move outward, not into the portal.
    if SIDES.contains(hero) {
        hero.at.col += (hero.at.col - 5).signum();
    }
    project(tower);
    tower.plot18 = Some(Plot18::CorridorReady);
}
