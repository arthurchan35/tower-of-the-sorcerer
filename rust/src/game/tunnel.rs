//! F2: three lines, one opening wall, then a two-leg walk. The board still
//! describes the closed cell until the thief reaches the other end.
use std::time::Duration;

use super::{
    ActionResult, Location, Tile, TilePos, Tower,
    story::{Confirmation, StoryBeat},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Awake,
    Captured,
    Passage,
}

impl Cue {
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Awake => "THIEF\nYou're awake?",
            Self::Captured => "THIEF\nYou were still out when the magic guards locked you up.",
            Self::Passage => "THIEF\nI dug a secret passage. Let's get out together.",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Scene {
    Speaking(Cue),
    Opening(Duration),
    // Keep file/input controls locked through the first frame of normal play.
    Arrived,
}

impl Scene {
    pub(super) fn modal(self) -> Option<StoryBeat> {
        match self {
            Self::Speaking(cue) => Some(StoryBeat::TunnelLine(cue)),
            _ => None,
        }
    }
}

const WALL: Duration = Duration::from_nanos(333_333_333); // RecycleSelf at frame 4/12
const LEG: Duration = Duration::from_millis(400);

fn contact(tower: &Tower, hero: Location) -> bool {
    let [actor, wall, exit] = tower.prison.tunnel_sites();
    let floor = tower.floor(actor.floor);
    hero.floor == actor.floor
        && hero.at.col.abs_diff(actor.at.col) + hero.at.row.abs_diff(actor.at.row) == 1
        && floor.get(actor.at) == Some(&Tile::Story(StoryBeat::Tunnel))
        && floor.get(wall.at) == Some(&Tile::Wall)
        && floor.get(exit.at).is_none()
}

pub(super) fn start(tower: &mut Tower, hero: Location, target: Location) -> ActionResult {
    if target != tower.prison.tunnel_sites()[0] || !contact(tower, hero) {
        return ActionResult::Bumped;
    }
    tower.tunnel = Some(Scene::Speaking(Cue::Awake));
    ActionResult::Dialogue(StoryBeat::TunnelLine(Cue::Awake))
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if tower.tunnel?.modal() != Some(StoryBeat::TunnelLine(cue)) || !contact(tower, hero) {
        return None;
    }
    let scene = match cue {
        Cue::Awake => Scene::Speaking(Cue::Captured),
        Cue::Captured => Scene::Speaking(Cue::Passage),
        Cue::Passage => Scene::Opening(Duration::ZERO),
    };
    tower.tunnel = Some(scene);
    let next = scene.modal();
    Some(Confirmation {
        changes: vec![],
        status: if next.is_some() {
            "Press Enter to continue."
        } else {
            "The wall opens."
        }
        .into(),
        next,
    })
}

pub(super) fn tick(tower: &mut Tower, delta: Duration) -> Option<Vec<Location>> {
    let Scene::Opening(t) = tower.tunnel.as_mut()? else {
        return None;
    };
    // A stalled render must not skip the four source sprites; at normal refresh the
    // clock follows real time, independently of turn speed or hero interpolation.
    *t += delta.min(Duration::from_nanos(83_333_333));
    if *t < WALL + LEG + LEG {
        return None;
    }
    tower.tunnel = Some(Scene::Arrived);
    Some(tower.prison.change_board(tower, StoryBeat::Tunnel))
}

pub(crate) struct Pose {
    pub wall: TilePos,
    pub frame: Option<usize>,
    pub actor: TilePos,
    pub from: TilePos,
    pub to: TilePos,
    pub progress: f32,
}

pub(crate) fn pose(tower: &Tower, floor: i32) -> Option<Pose> {
    let Scene::Opening(t) = tower.tunnel? else {
        return None;
    };
    let [actor, wall, exit] = tower.prison.tunnel_sites();
    if floor != actor.floor {
        return None;
    }
    let corner = TilePos::new(exit.at.col, actor.at.row);
    let (frame, from, to, progress) = if t < WALL {
        (
            Some((t.as_nanos() * 12 / 1_000_000_000) as usize),
            actor.at,
            actor.at,
            0.,
        )
    } else if t < WALL + LEG {
        (
            None,
            actor.at,
            corner,
            (t - WALL).as_secs_f32() / LEG.as_secs_f32(),
        )
    } else {
        (
            None,
            corner,
            exit.at,
            (t - WALL - LEG).as_secs_f32() / LEG.as_secs_f32(),
        )
    };
    Some(Pose {
        wall: wall.at,
        frame,
        actor: actor.at,
        from,
        to,
        progress,
    })
}
