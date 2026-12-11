//! F42's original connected key wing. Its one paid door is the only entrance.
use super::{
    DoorColor, Floor, ItemKind, Location, Tile, TilePos, Tower, TurnRules, farewell, gauntlet,
};
use anyhow::{Result, ensure};

pub(super) const FLOOR: i32 = 42;
pub(super) const GATE: Location = Location {
    floor: FLOOR,
    at: TilePos { col: 7, row: 6 },
};
pub(super) const MIDPOINT: TilePos = TilePos { col: 9, row: 3 };

// Original columns 7–10, north first. This also pins the High Mage against
// the actual north wall and the board edge; it cannot move away on a cast.
const EAST: [&[u8; 4]; 11] = [
    b"#yby", b"#yyy", b"##.#", b"#a.h", b"D...", b"#..a", b"##.#", b"#g.g", b"##.#", b"#yyy",
    b"#yby",
];

pub(super) fn inside(s: Location) -> bool {
    s.floor == FLOOR
        && (7..=10).contains(&s.at.col)
        && (0..=10).contains(&s.at.row)
        && EAST[(10 - s.at.row) as usize][(s.at.col - 7) as usize] != b'#'
}

pub(super) fn validate(floor: &Floor) -> Result<()> {
    for (y, row) in EAST.iter().rev().enumerate() {
        for (x, byte) in row.iter().enumerate() {
            let at = TilePos::new(7 + x as i32, y as i32);
            let tile = floor.get(at);
            let matches = match byte {
                b'.' => tile.is_none(),
                b'#' => tile == Some(&Tile::Wall),
                b'D' => tile == Some(&Tile::Door(DoorColor::Yellow)),
                b'y' => tile == Some(&Tile::Item(ItemKind::YellowKey)),
                b'b' => tile == Some(&Tile::Item(ItemKind::BlueKey)),
                b'a' => matches!(tile, Some(Tile::Enemy(e)) if e.id == 26),
                b'h' => matches!(tile, Some(Tile::Enemy(e)) if e.id == 27),
                b'g' => matches!(tile, Some(Tile::Enemy(e)) if e.id == 31),
                _ => unreachable!(),
            };
            ensure!(matches, "invalid F42 east wing at {at:?}");
        }
    }
    Ok(())
}

// No developer wall entry, assisted fight or key credit. A paid door or
// cleared cell is real only when approached from the ordinary southern landing.
pub(super) fn may_touch(t: &Tower, from: Location, to: Location, rules: TurnRules) -> bool {
    !rules.no_clip
        && !rules.invulnerable
        && gauntlet::complete(t)
        && [farewell::PLATE, farewell::CAPTAIN]
            .into_iter()
            .all(|s| t.floor(FLOOR).get(s.at).is_none())
        && (if to == GATE {
            from.at == [6, 6].into()
        } else {
            t.floor(FLOOR).get(GATE.at).is_none()
        })
        && t.rooted_ground(farewell::ENTRY, from)
}

pub(super) fn live_pair(floor: &Floor, removed: Option<TilePos>) -> bool {
    [8, 10]
        .into_iter()
        .map(|x| TilePos::new(x, 3))
        .all(|p| removed != Some(p) && matches!(floor.get(p), Some(Tile::Enemy(e)) if e.id == 31))
}

// HP needed *after* the destination's cast/half to walk back to the paid
// western lip, without another fight. Removed is this turn's prospective kill.
pub(super) fn minimum(floor: &Floor, at: TilePos, removed: Option<TilePos>) -> i32 {
    let cost = |x, y| super::wizard::pulse(floor, TilePos::new(x, y), removed);
    let a = cost(8, 6); // western Apprentice
    let b = cost(9, 5); // southern Apprentice
    let need = match (at.col, at.row) {
        (8..=10, 8..=10) => cost(9, 7) + a, // north returns past A+High, then A
        (10, 7) => a + a.min(b),            // defeated High: choose the cheaper exit
        (9, 7) | (9..=10, 6) | (8..=10, 5) => a,
        (9, 4) | (8..=10, 3) => a + b, // do not replay a half when already there
        (8..=10, 0..=2) => {
            let factor = if live_pair(floor, removed) { 2 } else { 1 };
            return (a + b + 1) * factor; // must step back onto the midpoint
        }
        _ => 0,
    };
    need + 1
}
