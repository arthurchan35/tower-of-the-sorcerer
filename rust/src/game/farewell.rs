//! F42's Captain is a witness to a scripted scene, not another combatant.
//! Only the two cleared source cells persist; actors shown during dialogue
//! are a view of the current cue, never new enemies or collision tiles.
use super::{
    ActionResult, Blocker, Floor, Location, Tile, TilePos, Tower,
    story::{Confirmation, StoryBeat},
};
use anyhow::{Result, ensure};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: 42,
        at: TilePos { col: x, row: y },
    }
}
pub(super) const ENTRY: Location = site(4, 0);
pub(super) const PLATE: Location = site(4, 1);
pub(super) const CAPTAIN: Location = site(5, 1);
pub(super) const GUIDE: Location = site(0, 7);
const FLED: Location = site(5, 3);
const KING: Location = site(5, 5);
const GUARDS: [Location; 4] = [site(5, 4), site(5, 2), site(4, 3), site(6, 3)];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Flight,
    Question,
    Mercy,
    Sentence,
    LastPlea,
    Goodbye,
}
impl Cue {
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Flight => "KNIGHT CAPTAIN\nYou again! I have to get out of here!",
            Self::Question => "DEMON KING\nCaptain, why are you running from your post?",
            Self::Mercy => {
                "KNIGHT CAPTAIN\nYour Majesty, have mercy! That hero is too strong for me!"
            }
            Self::Sentence => {
                "DEMON KING\nYou abandoned your post. Guards, carry out the sentence."
            }
            Self::LastPlea => "KNIGHT CAPTAIN\nNo! Please, Your Majesty, spare me!",
            Self::Goodbye => {
                "DEMON KING\nI came to discipline one of my own, not to gang up on you. Until we meet again."
            }
        }
    }
    fn next(self) -> Option<Self> {
        Some(match self {
            Self::Flight => Self::Question,
            Self::Question => Self::Mercy,
            Self::Mercy => Self::Sentence,
            Self::Sentence => Self::LastPlea,
            Self::LastPlea => Self::Goodbye,
            Self::Goodbye => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Figure {
    Captain,
    King,
    Guard,
    BlackKnight,
}
const fn figure(v: Figure) -> Tile {
    Tile::Blocker(Blocker::Figure(v))
}

pub(super) fn enter(tower: &mut Tower, hero: &mut Location) -> ActionResult {
    if *hero != ENTRY || tower.floor(42).get(CAPTAIN.at) != Some(&figure(Figure::Captain)) {
        return ActionResult::Bumped;
    }
    *hero = PLATE;
    tower.farewell = Some(Cue::Flight);
    ActionResult::Scene {
        beat: StoryBeat::Execution(Cue::Flight),
        changes: vec![],
    }
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if tower.farewell != Some(cue) || hero != PLATE {
        return None;
    }
    let stage = [
        PLATE, CAPTAIN, FLED, KING, GUARDS[0], GUARDS[1], GUARDS[2], GUARDS[3],
    ];
    let before = stage.map(|site| tower.displayed_tile(site));
    tower.farewell = cue.next();
    if tower.farewell.is_none() {
        complete(tower);
    }
    Some(Confirmation {
        // Preserve an actor's sprite and animation when only its line changes.
        changes: stage
            .into_iter()
            .zip(before)
            .filter_map(|(site, old)| (old != tower.displayed_tile(site)).then_some(site))
            .collect(),
        status: if tower.farewell.is_some() {
            "Press Enter to continue."
        } else {
            "The Demon King leaves. The passage is clear."
        }
        .into(),
        next: tower.farewell.map(StoryBeat::Execution),
    })
}
pub(super) fn complete(tower: &mut Tower) {
    tower.clear(PLATE);
    tower.clear(CAPTAIN);
}
/// Project scene figures over intact source ground. A full redraw or a
/// single-cell redraw sees exactly the same tableau, including empty cells.
pub(super) fn project(cue: Cue, site: Location, base: Option<Tile>) -> Option<Tile> {
    if site == CAPTAIN && cue != Cue::Flight {
        return None;
    }
    if site == FLED && !matches!(cue, Cue::Flight | Cue::Goodbye) {
        return Some(figure(Figure::Captain));
    }
    if site == KING && cue != Cue::Flight {
        return Some(figure(Figure::King));
    }
    if GUARDS.contains(&site) && matches!(cue, Cue::LastPlea | Cue::Goodbye) {
        return Some(figure(Figure::Guard));
    }
    base
}

pub(super) fn validate(floor: &Floor) -> Result<()> {
    for site in [FLED, KING].into_iter().chain(GUARDS) {
        ensure!(
            floor.get(site.at).is_none(),
            "occupied F42 scene position {site:?}"
        );
    }
    for at in [[2, 6], [2, 9]] {
        ensure!(
            matches!(floor.get(at.into()),Some(Tile::Enemy(e)) if e.id==28),
            "missing F42 Slime King"
        );
    }
    // The entry and corridor cannot slip around the scene or either yellow
    // gate. Keep the unimplemented wings behind their real masonry/doors.
    for (row, xs) in [
        (0, &[3, 7][..]),
        (1, &[3, 7]),
        (2, &[3, 4, 6, 7]),
        (3, &[3, 7]),
        (4, &[3, 7]),
        (5, &[1, 2, 3, 4, 6, 7]),
        (7, &[3, 4, 6, 7]),
        (8, &[0, 1, 3]),
        (9, &[3]),
        (10, &[3]),
    ] {
        for &x in xs {
            ensure!(
                floor.get([x, row].into()) == Some(&Tile::Wall),
                "open F42 wall at ({x},{row})"
            );
        }
    }
    Ok(())
}
