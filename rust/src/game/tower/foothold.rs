//! The F19 outer corridors and F20 wings are playable before their center
//! encounters. Preserve the authored encounter tiles instead of consuming a
//! rare key, awarding a relic, or letting the dormant bat formation pay gold.
use super::*;
use crate::game::Direction::{Down, Left, Right, Up};
use crate::game::GRID_SIZE;

/// At these exact positions the generic tile would have the wrong behavior.
/// Keep the lookup in one place so incomplete or displaced source rows fail.
pub(super) fn reserved(floor: i32, at: TilePos) -> Option<(ResourceKind, u32, Blocker)> {
    use ResourceKind::{Enemy, Environment};
    Some(match (floor, at.col, at.row) {
        (19, 5, 4) => (Environment, 2, Blocker::CrossSeal),
        (20, 5, 2) => (Environment, 3, Blocker::VampireSeal),
        (20, 5, 3) => (Environment, 17, Blocker::VampireTrigger),
        (20, 5, 8) => (Environment, 18, Blocker::MagicDoor),
        (20, 4..=6, 4..=6) if at != [5, 5].into() => (Enemy, 10, Blocker::DormantBat),
        _ => return None,
    })
}

pub(super) fn validate_layout(id: i32, floor: &Floor) -> Result<()> {
    if matches!(id, 19 | 20) {
        for x in 0..GRID_SIZE {
            for y in 0..GRID_SIZE {
                let at = TilePos::new(x, y);
                if let Some((_, _, blocker)) = reserved(id, at) {
                    ensure!(
                        floor.get(at) == Some(&Tile::Blocker(blocker)),
                        "missing {blocker:?} at {at:?}"
                    );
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
