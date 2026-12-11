//! F15: the thief's tunnel avoids the optional Octopus. Only the actor/wall
//! pair is saved; the dialogue, westward walk and fade belong to the live game.
use super::{
    ActionResult, Location, TilePos, Tower,
    story::{Confirmation, StoryBeat},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Greeting,
    Warning,
    Farewell,
}

impl Cue {
    pub(crate) const ALL: [Self; 3] = [Self::Greeting, Self::Warning, Self::Farewell];
    pub(crate) const fn beat(self) -> StoryBeat {
        StoryBeat::UpperPassage(self)
    }
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Greeting => "THIEF\nOh, it's you again!",
            Self::Warning => {
                "THIEF\nThat giant octopus blocked my way, so I dug a hidden passage. You'd better steer clear of it, too."
            }
            Self::Farewell => "THIEF\nI'm off. See you!",
        }
    }
}

pub(crate) const GREETING: StoryBeat = Cue::Greeting.beat();
const STAIR: TilePos = TilePos { col: 5, row: 10 };
const WALK: f32 = 0.72; // three cells
const FADE: f32 = 0.20;

#[derive(Clone, Copy)]
pub(super) enum Scene {
    Speaking(Cue),
    Leaving(f32),
}

impl Scene {
    pub(super) fn beat(self) -> Option<StoryBeat> {
        match self {
            Self::Speaking(cue) => Some(cue.beat()),
            Self::Leaving(_) => None,
        }
    }
}

fn contact(tower: &Tower, hero: Location) -> bool {
    let passage = tower.passage;
    let actor = passage.thief;
    hero.floor == actor.floor
        && hero.at.in_bounds()
        && hero.at.col.abs_diff(actor.at.col) + hero.at.row.abs_diff(actor.at.row) == 1
        && tower.floor(hero.floor).get(hero.at).is_none()
        && passage.closed(tower.floor(actor.floor), GREETING)
}

pub(super) fn start(tower: &mut Tower, hero: Location, target: Location) -> ActionResult {
    if target != tower.passage.thief || !contact(tower, hero) {
        return ActionResult::Bumped;
    }
    tower.upper_thief = Some(Scene::Speaking(Cue::Greeting));
    ActionResult::Dialogue(GREETING)
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if tower.upper_thief?.beat() != Some(cue.beat()) || !contact(tower, hero) {
        return None;
    }
    let next = match cue {
        Cue::Greeting => Some(Cue::Warning),
        Cue::Warning => Some(Cue::Farewell),
        Cue::Farewell => None,
    };
    let (changes, status) = if let Some(next) = next {
        tower.upper_thief = Some(Scene::Speaking(next));
        (vec![], "Press Enter to continue.")
    } else {
        let passage = tower.passage;
        tower.clear(passage.wall());
        tower.upper_thief = Some(Scene::Leaving(0.0));
        // The actor still owns its cell, but only its moving sprite is drawn.
        (
            vec![passage.wall(), passage.thief],
            "The thief heads for the stair.",
        )
    };
    Some(Confirmation {
        changes,
        status: status.into(),
        next: next.map(Cue::beat),
    })
}

pub(crate) fn pose(tower: &Tower, floor: i32) -> Option<(TilePos, TilePos, f32, f32)> {
    let Scene::Leaving(t) = tower.upper_thief? else {
        return None;
    };
    (floor == tower.passage.thief.floor).then(|| {
        (
            tower.passage.thief.at,
            STAIR,
            (t / WALK).min(1.),
            (1. - (t - WALK).max(0.) / FADE).max(0.),
        )
    })
}

pub(super) fn tick(tower: &mut Tower, dt: f32) -> Option<Location> {
    let Scene::Leaving(t) = tower.upper_thief.as_mut()? else {
        return None;
    };
    *t += dt;
    if *t < WALK + FADE {
        return None;
    }
    let actor = tower.passage.thief;
    tower.clear(actor);
    tower.upper_thief = None;
    Some(actor)
}
