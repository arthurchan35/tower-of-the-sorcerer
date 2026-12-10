//! The charm removes whole cardinal batches of lava without moving or spending
//! the item. Only F13 admits this action; the F26 moat belongs to another event.
use std::collections::HashSet;

use anyhow::{Result, ensure};

use super::{
    Direction, Floor, ItemKind, Location, PlayerStats, Tile, TilePos, Tower, Weapon, dragon,
};

pub(super) const FLOOR: i32 = 13;
pub(super) const SWORD: Location = Location {
    floor: FLOOR,
    at: TilePos { col: 5, row: 6 },
};
pub(super) const BONUS: i32 = 100;
pub(super) const ITEM: ItemKind = ItemKind::Weapon {
    kind: Weapon::SacredSword,
    attack_bonus: BONUS,
};

fn neighbors(pos: TilePos) -> impl Iterator<Item = TilePos> + Clone {
    [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ]
    .into_iter()
    .map(move |d| pos.step(d))
    .filter(|p| p.in_bounds())
}

/// Replay from the ordinary lower hall. An original lava tile may be entered
/// only after witnessing a reachable use whose *entire* adjacent batch is gone.
/// Removing more lava never disables an earlier use, so this flood needs no
/// saved action log or order. A surviving sword, wall or unpaid door stays solid.
fn reachable(original: &Floor, board: &Floor) -> HashSet<TilePos> {
    let mut seen = HashSet::new();
    let mut todo = vec![TilePos::new(1, 0)];
    while let Some(from) = todo.pop() {
        if board.get(from).is_some() || !seen.insert(from) {
            continue;
        }
        let adjacent = neighbors(from);
        let complete_batch = adjacent
            .clone()
            .all(|p| original.get(p) != Some(&Tile::Lava) || board.get(p).is_none());
        todo.extend(adjacent.filter(|&p| {
            board.get(p).is_none() && (complete_batch || original.get(p) != Some(&Tile::Lava))
        }));
    }
    seen
}

pub(super) fn can_use(tower: &Tower, stats: &PlayerStats, hero: Location) -> bool {
    if hero.floor != FLOOR || !hero.at.in_bounds() || !stats.has_freeze_charm {
        return false;
    }
    // Having won the Dragon fight does not collect its separate center item.
    let dragon_board = tower.floor(dragon::CENTER.floor);
    let floor = tower.floor(FLOOR);
    dragon_board.get(dragon::SEAL.at).is_none()
        && dragon_board.get(dragon::CENTER.at).is_none()
        && floor.get(hero.at).is_none()
        && reachable(floor, floor).contains(&hero.at)
}

pub(super) fn use_charm(tower: &mut Tower, stats: &PlayerStats, hero: Location) -> Vec<Location> {
    if !can_use(tower, stats, hero) {
        return vec![];
    }
    let targets: Vec<_> = neighbors(hero.at)
        .filter(|&p| tower.floor(FLOOR).get(p) == Some(&Tile::Lava))
        .map(|at| Location { floor: FLOOR, at })
        .collect();
    for &s in &targets {
        tower.clear(s);
    }
    targets
}

pub(super) fn validate(
    original: &Floor,
    board: &Floor,
    hero: Location,
    admitted: bool,
) -> Result<()> {
    let removed: Vec<_> = original
        .iter()
        .filter_map(|(p, t)| (t == &Tile::Lava && board.get(p).is_none()).then_some(p))
        .collect();
    let taken = board.get(SWORD.at).is_none();
    ensure!(
        admitted || (removed.is_empty() && !taken),
        "F13 lava or sword before the Freeze Charm"
    );
    if !removed.is_empty() || taken || hero.floor == FLOOR {
        let seen = reachable(original, board);
        ensure!(
            removed.iter().all(|p| seen.contains(p))
                && (!taken || seen.contains(&SWORD.at))
                && (hero.floor != FLOOR || seen.contains(&hero.at)),
            "unreachable F13 thaw, sword or hero"
        );
    }
    Ok(())
}
