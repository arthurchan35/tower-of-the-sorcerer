//! Validate the floor-19 relic chamber and validate the Vampire chapter’s authored markers.
use super::*;
use crate::game::Direction::{Down, Left, Right, Up};
use crate::game::{CombatOutcome, GRID_SIZE, PlayerStats, TurnRules};

/// The chamber entrance and encounter markers must match their exact source rows.
/// Keep the lookup in one place so incomplete or displaced source rows fail.
pub(super) fn required(floor: i32, at: TilePos) -> Option<(ResourceKind, u32, Tile)> {
    use ResourceKind::{Actor, Enemy, Environment};
    Some(match (floor, at.col, at.row) {
        (19, 5, 4) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (19, 5, 7) => (Environment, 12, Tile::SecretDoor),
        (20, 5, 2) => (Environment, 3, Tile::Door(DoorColor::Red)),
        (20, 5, 3) => (Environment, 17, Tile::Story(StoryBeat::VampireIntro)),
        (20, 5, 8) => (Environment, 18, Tile::Blocker(Blocker::MagicDoor)),
        (20, _, _) if vampire::is_bat(at) => (Enemy, 10, Tile::Blocker(Blocker::DormantBat)),
        (20, 5, 10) | (21, 5, 0) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (21, 5, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (21, 5, 5) => (Actor, 20, Tile::Story(StoryBeat::ArchmageHint)),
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
    if matches!(id, 19..=21) {
        for x in 0..GRID_SIZE {
            for y in 0..GRID_SIZE {
                let at = TilePos::new(x, y);
                if id == 20
                    && at != vampire::TRIGGER.at
                    && (at == vampire::BOSS.at || vampire::reward(at).is_some())
                {
                    ensure!(
                        floor.get(at).is_none(),
                        "occupied Vampire spawn or reward at {at:?}"
                    );
                }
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
pub(super) fn reachable(
    tower: &Tower,
    hero: Location,
    stats: &PlayerStats,
) -> Result<HashSet<Location>> {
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
    let mut reachable = reachable_from(tower, enter);
    if !tower.vampire.dormant() {
        ensure!(
            reachable.contains(&vampire::MOUTH) && stats.attack > tower.vampire_enemy.stats.defense,
            "Vampire chamber was unreachable or its boss undamageable"
        );
    }
    match tower.vampire {
        vampire::Phase::Active => {
            ensure!(
                vampire::inside(hero)
                    && matches!(
                        vampire::preview(tower, stats, TurnRules::STANDARD),
                        CombatOutcome::PlayerWins { .. }
                    ),
                "invalid hero trapped with Vampire"
            );
            // The south door closed behind the hero, cutting off the outer region.
            reachable.extend(reachable_from(tower, vampire::TRIGGER));
        }
        vampire::Phase::Complete => {
            // A newly spawned potion may block the southern entrance. Only the
            // defeated boss's cell is a guaranteed origin inside the new board.
            reachable.extend(reachable_from(tower, vampire::BOSS));
        }
        _ => {}
    }
    Ok(reachable)
}

fn reachable_from(tower: &Tower, enter: Location) -> HashSet<Location> {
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
                    Some(to) if matches!(to.floor, 19..=21) => to,
                    _ => continue,
                },
                _ => continue,
            };
            if visited.insert(to) {
                pending.push(to);
            }
        }
    }
    visited
}
