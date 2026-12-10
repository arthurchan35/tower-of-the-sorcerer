//! F45's middle antechamber. Only four casters are live; the rest of the
//! original board remains visible behind its real doors and masonry.
use super::{
    Blocker, Direction, DoorColor, Floor, GRID_SIZE, Location, PlayerStats, Shield, Tile, TilePos,
    Tower,
};
use crate::data::ResourceKind;
use anyhow::{Result, ensure};

pub(super) const FLOOR: i32 = 45;

// Original map rows, north first. Every placement, including the unimplemented
// event doors and the actor marker, must survive loading with its source ID.
const BOARD: [&[u8; 11]; 11] = [
    b"v@........^",
    b"#####y#####",
    b"aa.#w.W#B..",
    b"b#K#...#..s",
    b"dd.#W.w###y",
    b"b#K##y##A#.",
    b"...y..t...k",
    b"#r#######W.",
    b"...#K.#G##y",
    b".f.|..|.y..",
    b"...#K.#G#.p",
];

pub(super) fn placement(at: TilePos) -> Option<(ResourceKind, u32)> {
    use ResourceKind::{Actor, Enemy, Environment as Env, Item};
    Some(
        match BOARD[(GRID_SIZE - 1 - at.row) as usize][at.col as usize] {
            b'.' => return None,
            b'#' => (Env, 6),
            b'v' => (Env, 8),
            b'^' => (Env, 7),
            b'y' => (Env, 1),
            b'b' => (Env, 2),
            b'r' => (Env, 3),
            b'|' => (Env, 34),
            b'@' => (Actor, 1),
            b'A' => (Actor, 40),
            b'B' => (Actor, 41),
            b'w' => (Enemy, 26),
            b'W' => (Enemy, 27),
            b's' => (Enemy, 28),
            b't' => (Enemy, 29),
            b'K' => (Enemy, 30),
            b'G' => (Enemy, 31),
            b'k' => (Item, 1),
            b'p' => (Item, 6),
            b'a' => (Item, 7),
            b'd' => (Item, 8),
            b'f' => (Item, 21),
            _ => unreachable!("unknown F45 legend"),
        },
    )
}

pub(super) fn deferred(at: TilePos, kind: ResourceKind, id: u32) -> Option<Blocker> {
    use ResourceKind::{Actor, Enemy, Environment, Item};
    Some(match (kind, id) {
        (Environment, 1) if at != [5, 9].into() => Blocker::SealedGate(DoorColor::Yellow),
        (Environment, 2) => Blocker::SealedGate(DoorColor::Blue),
        (Environment, 3) => Blocker::SealedGate(DoorColor::Red),
        (Environment, 34) => Blocker::MagicDoor,
        (Enemy, 26 | 27) if matches!((at.col, at.row), (4 | 6, 6 | 8)) => return None,
        (Enemy, _) => Blocker::DormantEnemy(id),
        (Actor, 40) => Blocker::OldMan,
        (Actor, 41) => Blocker::Merchant,
        (Item, 21) => Blocker::UpFlyer,
        _ => return None,
    })
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    for row in 0..GRID_SIZE {
        for col in 0..GRID_SIZE {
            let at = TilePos::new(col, row);
            let occupied = !matches!(placement(at), None | Some((ResourceKind::Actor, 1)));
            ensure!(
                floor.get(at).is_some() == occupied,
                "incomplete F45 map at {at:?}"
            );
        }
    }
    Ok(())
}

/// Master3/4 react to cardinal, successful player arrivals. Master4 tries to
/// move *itself* away; its far square is masonry for every released approach,
/// so neither a hero displacement nor a second saved wizard position exists.
fn pulse(floor: &Floor, at: TilePos, defeated: Option<TilePos>) -> i32 {
    use Direction::{Down, Left, Right, Up};
    [Left, Right, Up, Down]
        .into_iter()
        .map(|dir| {
            let next = at.step(dir);
            if Some(next) == defeated {
                return 0;
            }
            match floor.get(next) {
                Some(Tile::Enemy(e)) if e.id == 26 => 100,
                Some(Tile::Enemy(e)) if e.id == 27 => 200,
                _ => 0,
            }
        })
        .sum()
}

/// HP cost from here back to the entrance, WITHOUT fighting another enemy.
/// Every released way out of the lower pocket crosses (5,8). From a cleared
/// lower caster's cell there are two ways to reach the safe center (5,7).
fn retreat_cost(floor: &Floor, at: TilePos, defeated: Option<TilePos>) -> i32 {
    let cost = |x, y| pulse(floor, TilePos::new(x, y), defeated);
    match (at.col, at.row) {
        (4 | 6, 6) => cost(5, 8) + cost(5, 6).min(cost(at.col, 7)),
        (4..=6, 7) | (5, 6) | (4 | 6, 8) => cost(5, 8),
        _ => 0,
    }
}

/// The ordinary turn must leave the hero alive with a walkable retreat.
/// The only other enterable tiles on this floor are its safe stairs and door.
pub(super) fn arrival(
    tower: &Tower,
    to: Location,
    stats: &PlayerStats,
    combat_loss: i32,
    defeated: Option<TilePos>,
) -> Result<i32, i32> {
    if to.floor != FLOOR || stats.shield == Some(Shield::SacredShield) {
        return Ok(0);
    }
    let floor = tower.floor(FLOOR);
    let incoming = pulse(floor, to.at, defeated);
    let hp_needed =
        incoming + retreat_cost(floor, to.at, defeated) + 1 - (stats.health - combat_loss);
    if hp_needed > 0 {
        Err(hp_needed)
    } else {
        Ok(incoming)
    }
}

pub(super) fn can_retreat(tower: &Tower, hero: Location, stats: &PlayerStats) -> bool {
    hero.floor != FLOOR
        || stats.shield == Some(Shield::SacredShield)
        || stats.health > retreat_cost(tower.floor(FLOOR), hero.at, None)
}
