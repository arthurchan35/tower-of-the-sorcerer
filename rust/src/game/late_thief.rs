//! The F2 guard lock is independent of the thief's second imprisonment.
//! His three landmarks distinguish every stable stage, without a second plot
//! flag: jail actor, returned actor, and the wall he digs before his farewell.
use std::collections::HashSet;

use super::{
    Blocker, Direction, DoorColor, Floor, ItemKind, Location, Tile, TilePos, Tower,
    story::StoryBeat,
};
use anyhow::{Result, ensure};

const fn site(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}
pub(super) const JAIL: Location = site(2, 9, 0);
pub(super) const FRIEND: Location = site(35, 4, 1);
pub(super) const WALL: Location = site(35, 3, 2);
pub(super) const ENTRY: Location = site(35, 5, 1);
pub(super) const BLUE: Location = site(2, 2, 10);
pub(super) const GUARDS: [Location; 2] = [site(2, 5, 9), site(2, 7, 9)];
pub(super) const DOORS: [Location; 6] = [
    site(2, 4, 0),
    site(2, 4, 3),
    site(2, 4, 6),
    site(2, 8, 0),
    site(2, 8, 3),
    site(2, 8, 6),
];
pub(super) const DRAGON: Location = site(35, 5, 5);

pub(super) fn is_secret(at: TilePos) -> bool {
    matches!(
        (at.col, at.row),
        (0, 0..=9) | (1..=2, 0) | (2, 1..=2) | (1..=3, 9)
    )
}

// Besides the secret stones and two event gates, the room is surrounded
// by solid masonry. Missing a single link could bypass the rescue or Dragon.
pub(super) fn masonry(at: TilePos) -> bool {
    match at.row {
        10 => at.col < 4,
        9 => at.col >= 7,
        8 => at.col != 0 && at.col != 5,
        _ => (1..=3).contains(&at.col) && !is_secret(at) && at != WALL.at || at.col >= 7,
    }
}

pub(super) fn validate_prison(floor: &Floor) -> Result<()> {
    ensure!(
        GUARDS
            .iter()
            .all(|g| matches!(floor.get(g.at),Some(Tile::Enemy(e)) if e.id==21))
            && DOORS
                .iter()
                .all(|s| floor.get(s.at) == Some(&Tile::Blocker(Blocker::IronDoor)))
            && floor.get(BLUE.at) == Some(&Tile::Door(DoorColor::Blue))
            && floor.get(JAIL.at).is_none()
            && floor.get(super::captives::GOLD.at) == Some(&Tile::Story(StoryBeat::CaptiveGold))
            && floor.get(super::captives::BOON.at) == Some(&Tile::Story(StoryBeat::CaptiveBoon)),
        "invalid F2 guard formation, blue entrance, thief cell or captives"
    );
    Ok(())
}

/// A centered 3x3 collider covers more than the Dragon/Freeze overlap in the
/// sparse placement export. Validate the three real potions before masking
/// them. Neither the Freeze nor these rewards is a collectible in this slice.
pub(super) fn cover_dragon(floor: &mut Floor) -> Result<()> {
    ensure!(
        floor.get(FRIEND.at).is_none(),
        "occupied returning thief spawn"
    );
    for col in 4..=6 {
        for row in 4..=6 {
            let at = TilePos::new(col, row);
            let expected = if at == DRAGON.at {
                Some(Tile::Blocker(Blocker::Dragon))
            } else if row == 6 {
                Some(Tile::Item(ItemKind::LARGE_POTION))
            } else {
                None
            };
            ensure!(
                floor.get(at) == expected.as_ref(),
                "invalid Dragon footprint at {at:?}"
            );
            if at != DRAGON.at {
                floor.set(at, Tile::Blocker(Blocker::DragonBody));
            }
        }
    }
    Ok(())
}

pub(super) fn open_doors(tower: &mut Tower) {
    for s in DOORS {
        tower.clear(s);
    }
}

pub(super) fn victory(tower: &mut Tower, site: Location, id: u32) -> Option<[Location; 6]> {
    if id == 21
        && GUARDS.contains(&site)
        && GUARDS.iter().all(|g| tower.floor(2).get(g.at).is_none())
    {
        open_doors(tower);
        Some(DOORS)
    } else {
        None
    }
}

pub(super) fn arrive(tower: &mut Tower, at: Location) {
    if at.floor != 35 || tower.floor(35).get(WALL.at).is_none() {
        return;
    }
    if tower.floor(35).get(FRIEND.at) == Some(&Tile::Story(StoryBeat::DragonFarewell)) {
        tower.clear(WALL);
    } else if tower.floor(2).get(JAIL.at).is_none() {
        tower.set(JAIL, Tile::Story(StoryBeat::JailedAgain));
    }
}

// story::confirm has already checked the actor, exact floor and adjacency.
pub(super) fn confirm(tower: &mut Tower, hero: Location, beat: StoryBeat) -> Option<Vec<Location>> {
    if tower.floor(hero.floor).get(hero.at).is_some() {
        return None;
    }
    match beat {
        StoryBeat::JailedAgain if DOORS.iter().all(|s| tower.floor(2).get(s.at).is_none()) => {
            tower.clear(JAIL);
            tower.set(FRIEND, Tile::Story(StoryBeat::DragonFarewell));
            Some(vec![JAIL, FRIEND])
        }
        StoryBeat::DragonFarewell if tower.floor(35).get(WALL.at).is_none() => {
            tower.clear(FRIEND);
            Some(vec![FRIEND])
        }
        _ => None,
    }
}

/// The masonry bounds these scripted chambers: F7 cannot enter them from the
/// side, phase the paid prison entrance, or use the covered rewards.
pub(super) fn blocks_phasing(tower: &Tower, site: Location) -> bool {
    // After release the ordinary perimeter may again be phased; the Dragon
    // body and its own seal are never phaseable.
    (site.floor == 35 && tower.floor(35).get(WALL.at).is_some())
        || (site.floor == 2 && site.at.col >= 1 && tower.floor(2).get(DOORS[0].at).is_some())
}

/// Both stairs land on the western corridor. The original ambush temporarily
/// places the hero inside the isolated middle cell; it is not a seed for
/// either loot cell or the late thief on the other side of the jail.
pub(super) fn prison_reachable(tower: &Tower, imprisoned_once: bool) -> HashSet<TilePos> {
    let floor = tower.floor(2);
    let mut open = HashSet::from([TilePos::new(0, 1), TilePos::new(0, 9)]);
    if imprisoned_once {
        open.insert(TilePos::new(2, 3));
    }
    let mut pending: Vec<_> = open.iter().copied().collect();
    while let Some(pos) = pending.pop() {
        for d in [
            Direction::Up,
            Direction::Down,
            Direction::Left,
            Direction::Right,
        ] {
            let to = pos.step(d);
            if to.in_bounds() && floor.get(to).is_none() && open.insert(to) {
                pending.push(to);
            }
        }
    }
    open
}
