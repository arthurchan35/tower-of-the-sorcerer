//! The princess on F26 is a doll. Her two lines do not remove the actor,
//! move the hero, or award anything. Only the final acknowledgement is durable.
use std::collections::HashSet;

use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    ActionResult, Blocker, Direction, DoorColor, Floor, Location, PlayerStats, Stair, Tile,
    TilePos, Tower, freeze,
    story::{Confirmation, StoryBeat},
};

pub(super) const FLOOR: i32 = 26;
const fn center(row: i32) -> Location {
    Location {
        floor: FLOOR,
        at: TilePos { col: 5, row },
    }
}
pub(super) const DOORS: [Location; 3] = [center(1), center(2), center(3)];
pub(super) const ACTOR: Location = center(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Plot18 {
    PuppetRevealed,
    CorridorReady,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Challenge,
    Recognition,
}

pub(super) const ACTOR_TILE: Tile = Tile::Story(StoryBeat::Puppet(Cue::Challenge));

pub(super) fn validate_layout(board: &Floor) -> Result<()> {
    // North first: validate the enclosure as well as the three tolls. No
    // missing masonry can become a second way to the doll or its lava.
    let rows = [
        b"...........",
        b"...#####...",
        b"..#######..",
        b".###~~~###.",
        b".##~~~~~##.",
        b".##~~P~~##.",
        b".##~~~~~##.",
        b".###~R~###.",
        b"..###R###..",
        b".^.##R##...",
        b"v..........",
    ];
    for (row, cells) in rows.into_iter().rev().enumerate() {
        for (col, ch) in cells.iter().enumerate() {
            let at = TilePos::new(col as i32, row as i32);
            let expected = match ch {
                b'#' => Some(Tile::Wall),
                b'~' => Some(Tile::Lava),
                b'P' => Some(ACTOR_TILE),
                b'R' => Some(Tile::Door(DoorColor::Red)),
                b'^' => Some(Tile::Stairs(Stair::Up)),
                b'v' => Some(Tile::Stairs(Stair::Down)),
                _ => None,
            };
            ensure!(
                board.get(at) == expected.as_ref(),
                "invalid F26 chamber at {at:?}"
            );
        }
    }
    Ok(())
}

pub(super) fn may_pay(tower: &Tower, hero: Location, door: Location) -> bool {
    let Some(i) = DOORS.iter().position(|&s| s == door) else {
        return true;
    };
    hero.floor == FLOOR
        && hero.at == door.at.step(Direction::Down)
        && DOORS[..i]
            .iter()
            .all(|s| tower.floor(FLOOR).get(s.at).is_none())
}

fn at_berth(tower: &Tower, hero: Location, stats: &PlayerStats) -> bool {
    hero.floor == FLOOR
        && freeze::neighbors(ACTOR.at).any(|p| p == hero.at)
        && tower.floor(FLOOR).get(ACTOR.at) == Some(&ACTOR_TILE)
        && freeze::can_use(tower, stats, hero)
}

pub(super) fn enter(tower: &mut Tower, hero: Location, stats: &PlayerStats) -> ActionResult {
    if !at_berth(tower, hero, stats) {
        return ActionResult::BlockedBy {
            blocker: Blocker::Princess,
        };
    }
    tower.puppet_cue = Some(Cue::Challenge);
    ActionResult::Dialogue(StoryBeat::Puppet(Cue::Challenge))
}

pub(super) fn confirm(
    tower: &mut Tower,
    hero: Location,
    stats: &PlayerStats,
    cue: Cue,
) -> Option<Confirmation> {
    if tower.puppet_cue != Some(cue) || !at_berth(tower, hero, stats) {
        return None;
    }
    let next = match cue {
        Cue::Challenge => Some(Cue::Recognition),
        Cue::Recognition => {
            // Plot18 starts at 1. Never roll it back or repeat a world effect.
            tower.plot18.get_or_insert(Plot18::PuppetRevealed);
            None
        }
    };
    tower.puppet_cue = next;
    Some(Confirmation {
        changes: vec![],
        status: StoryBeat::Puppet(cue).aftermath().into(),
        next: next.map(StoryBeat::Puppet),
    })
}

pub(super) fn validate(
    board: &Floor,
    seen: &HashSet<TilePos>,
    era: bool,
    plot: Option<Plot18>,
) -> Result<()> {
    let open = DOORS.map(|s| board.get(s.at).is_none());
    // Every Red is a separate normal payment; only a contiguous prefix is possible.
    ensure!(
        open.windows(2).all(|d| d[0] || !d[1]) && (era || !open[0]),
        "invalid F26 Red door prefix or era"
    );
    ensure!(
        plot.is_none()
            || (era && open[2] && freeze::neighbors(ACTOR.at).any(|p| seen.contains(&p))),
        "unreachable F26 puppet reveal"
    );
    Ok(())
}
