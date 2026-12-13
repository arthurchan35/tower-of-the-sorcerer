//! F29's thief waits for all 43 wall strokes. Only the paired actor/wall
//! removal is durable; dialogue and the walk through the passage are not.
use super::{
    ActionResult, Direction, Location, TilePos, Tower,
    story::{Confirmation, LETTER_EXIT, LETTER_PASSAGE, StoryBeat},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Finished,
    FreePassage,
    Farewell,
}

impl Cue {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 3] = [Self::Finished, Self::FreePassage, Self::Farewell];
    pub(crate) const fn beat(self) -> StoryBeat {
        StoryBeat::LetterPassage(self)
    }
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Finished => "THIEF\nI just finished the passage. You're always right on time.",
            Self::FreePassage => "THIEF\nYou're a friend. You can use it for free.",
            Self::Farewell => "THIEF\nI'm off. See you next time.",
        }
    }
}

pub(crate) const GREETING: StoryBeat = Cue::Finished.beat();
const WALK: f32 = 1.80; // nine tiles due south
const FADE: f32 = 0.20;

#[derive(Clone, Copy)]
pub(super) enum Scene {
    Waiting,
    Speaking(Cue),
    Leaving(f32),
}

impl Scene {
    pub(super) fn beat(self) -> Option<StoryBeat> {
        match self {
            Self::Waiting => Some(StoryBeat::FindLetters),
            Self::Speaking(cue) => Some(cue.beat()),
            Self::Leaving(_) => None,
        }
    }
}

fn at_mouth(tower: &Tower, hero: Location) -> bool {
    let actor = LETTER_PASSAGE.thief;
    hero.floor == actor.floor
        && hero.at == actor.at.step(Direction::Up)
        && tower.floor(actor.floor).get(hero.at).is_none()
        && LETTER_PASSAGE.closed(tower.floor(actor.floor), GREETING)
}

pub(super) fn start(tower: &mut Tower, hero: Location, target: Location) -> ActionResult {
    if target != LETTER_PASSAGE.thief || !at_mouth(tower, hero) {
        return ActionResult::Bumped;
    }
    if !tower.all_letters_revealed() {
        tower.letter_thief = Some(Scene::Waiting);
        return ActionResult::Dialogue(StoryBeat::FindLetters);
    }
    tower.letter_thief = Some(Scene::Speaking(Cue::Finished));
    ActionResult::Dialogue(GREETING)
}

pub(super) fn dismiss_hint(tower: &mut Tower, hero: Location) -> Option<Confirmation> {
    if !matches!(tower.letter_thief, Some(Scene::Waiting))
        || !at_mouth(tower, hero)
        || tower.all_letters_revealed()
    {
        return None;
    }
    tower.letter_thief = None;
    Some(Confirmation {
        changes: vec![],
        status: StoryBeat::FindLetters.aftermath().into(),
        next: None,
    })
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if tower.letter_thief?.beat() != Some(cue.beat())
        || !at_mouth(tower, hero)
        || !tower.all_letters_revealed()
    {
        return None;
    }
    let next = match cue {
        Cue::Finished => Some(Cue::FreePassage),
        Cue::FreePassage => Some(Cue::Farewell),
        Cue::Farewell => None,
    };
    let (changes, status) = if let Some(cue) = next {
        tower.letter_thief = Some(Scene::Speaking(cue));
        (vec![], "Press Enter to continue.")
    } else {
        tower.clear(LETTER_PASSAGE.wall());
        tower.letter_thief = Some(Scene::Leaving(0.));
        // Refresh both visuals; the logical origin continues to guard the stair.
        (
            vec![LETTER_PASSAGE.wall(), LETTER_PASSAGE.thief],
            "The thief heads down the passage.",
        )
    };
    Some(Confirmation {
        changes,
        status: status.into(),
        next: next.map(Cue::beat),
    })
}

pub(crate) fn pose(tower: &Tower, floor: i32) -> Option<(TilePos, TilePos, f32, f32)> {
    let Scene::Leaving(elapsed) = tower.letter_thief? else {
        return None;
    };
    LETTER_PASSAGE.walk_pose(floor, LETTER_EXIT.at, elapsed, WALK, FADE)
}

pub(super) fn tick(tower: &mut Tower, dt: f32) -> Option<Location> {
    let Scene::Leaving(elapsed) = tower.letter_thief.as_mut()? else {
        return None;
    };
    *elapsed += dt;
    if *elapsed < WALK + FADE {
        return None;
    }
    tower.clear(LETTER_PASSAGE.thief);
    tower.letter_thief = None;
    Some(LETTER_PASSAGE.thief)
}
