//! Validate the floor-19 relic chamber and reserve floor 20’s Vampire event tiles.
use super::*;
use crate::game::Direction::{Down, Left, Right, Up};
use crate::game::GRID_SIZE;

/// The chamber entrance and encounter markers must match their exact source rows.
/// Keep the lookup in one place so incomplete or displaced source rows fail.
pub(super) fn required(floor: i32, at: TilePos) -> Option<(ResourceKind, u32, Tile)> {
    use ResourceKind::{Enemy, Environment};
    Some(match (floor, at.col, at.row) {
        (19, 5, 4) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (19, 5, 7) => (Environment, 12, Tile::SecretDoor),
        (20, 5, 2) => (Environment, 3, Tile::Blocker(Blocker::VampireSeal)),
        (20, 5, 3) => (Environment, 17, Tile::Blocker(Blocker::VampireTrigger)),
        (20, 5, 8) => (Environment, 18, Tile::Blocker(Blocker::MagicDoor)),
        (20, 4..=6, 4..=6) if at != [5, 5].into() => {
            (Enemy, 10, Tile::Blocker(Blocker::DormantBat))
        }
        _ => return None,
    })
}

pub(super) fn validate_layout(id: i32, floor: &Floor) -> Result<()> {
    if id == 19 {
        for at in [[4, 5], [6, 5]] {
            ensure!(
                matches!(floor.get(at.into()), Some(Tile::Enemy(e)) if e.id == 14),
                "missing Cross chamber Stone Man at {at:?}"
            );
        }
    }
    if matches!(id, 19 | 20) {
        for x in 0..GRID_SIZE {
            for y in 0..GRID_SIZE {
                let at = TilePos::new(x, y);
                if let Some((_, _, tile)) = required(id, at) {
                    ensure!(floor.get(at) == Some(&tile), "missing {tile:?} at {at:?}");
                }
            }
        }
    }
    Ok(())
}

/// The new route is monotone: every door, monster, or pickup removed by an
/// ordinary turn remains open ground. Walk only the restored open cells and
/// real stair links. This validates both wings and sealed encounter rooms
/// without duplicating a list of which rewards lie behind each key.
pub(super) fn reachable(tower: &Tower) -> Result<HashSet<Location>> {
    let west_approaches = [[3, 10], [0, 8]];
    ensure!(
        west_approaches
            .iter()
            .any(|&at| tower.floor(18).get(at.into()).is_none()),
        "floor 18's west exit is sealed"
    );
    let enter = tower
        .landing(Location {
            floor: 18,
            at: [0, 10].into(),
        })
        .context("missing floor 19 entry")?;
    let mut visited = HashSet::from([enter]);
    let mut pending = vec![enter];
    while let Some(site) = pending.pop() {
        for dir in [Up, Down, Left, Right] {
            let at = site.at.step(dir);
            if !at.in_bounds() {
                continue;
            }
            let next = Location { at, ..site };
            let to = match tower.floor(site.floor).get(at) {
                None => next,
                Some(Tile::Stairs(_)) => match tower.landing(next) {
                    Some(to) if matches!(to.floor, 19 | 20) => to,
                    _ => continue,
                },
                _ => continue,
            };
            if visited.insert(to) {
                pending.push(to);
            }
        }
    }
    Ok(visited)
}
