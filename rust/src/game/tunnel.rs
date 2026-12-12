//! F2 prison: opening the tunnel and the later farewell are separate encounters.
//! The board owns the actor until each encounter’s last animation callback.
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
    Escaped,
    StolenGear,
    Replacements,
    Goodbye,
}

impl Cue {
    pub(crate) fn is_farewell(self) -> bool {
        matches!(
            self,
            Self::Escaped | Self::StolenGear | Self::Replacements | Self::Goodbye
        )
    }

    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Awake => "THIEF\nYou're awake?",
            Self::Captured => "THIEF\nYou were still out when the magic guards locked you up.",
            Self::Passage => "THIEF\nI dug a secret passage. Let's get out together.",
            Self::Escaped => "THIEF\nWe finally got out!",
            Self::StolenGear => "THIEF\nThe guards took your gear. Find some replacements first.",
            Self::Replacements => {
                "THIEF\nThe Iron Sword is on floor 5. The Iron Shield is on floor 9."
            }
            Self::Goodbye => "THIEF\nI have somewhere to be. Good luck!",
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum Scene {
    Speaking(Cue),
    Opening(Duration),
    Leaving(Duration),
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

const FADE: Duration = Duration::from_millis(500);

fn contact(tower: &Tower, hero: Location, cue: Cue) -> Option<Location> {
    let [actor, wall, exit] = tower.prison.tunnel_sites();
    let floor = tower.floor(actor.floor);
    let site = if cue.is_farewell() {
        if floor.get(actor.at).is_some()
            || floor.get(wall.at).is_some()
            || floor.get(exit.at) != Some(&Tile::Story(StoryBeat::Farewell))
        {
            return None;
        }
        exit
    } else {
        if floor.get(actor.at) != Some(&Tile::Story(StoryBeat::Tunnel))
            || floor.get(wall.at) != Some(&Tile::Wall)
            || floor.get(exit.at).is_some()
        {
            return None;
        }
        actor
    };
    (hero.floor == site.floor
        && hero.at.col.abs_diff(site.at.col) + hero.at.row.abs_diff(site.at.row) == 1)
        .then_some(site)
}

pub(super) fn start(tower: &mut Tower, hero: Location, target: Location) -> ActionResult {
    let cue = if target == tower.prison.tunnel_sites()[2] {
        Cue::Escaped
    } else {
        Cue::Awake
    };
    if contact(tower, hero, cue) != Some(target) {
        return ActionResult::Bumped;
    }
    tower.tunnel = Some(Scene::Speaking(cue));
    ActionResult::Dialogue(StoryBeat::TunnelLine(cue))
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if tower.tunnel?.modal() != Some(StoryBeat::TunnelLine(cue))
        || contact(tower, hero, cue).is_none()
    {
        return None;
    }
    let scene = match cue {
        Cue::Awake => Scene::Speaking(Cue::Captured),
        Cue::Captured => Scene::Speaking(Cue::Passage),
        Cue::Passage => Scene::Opening(Duration::ZERO),
        Cue::Escaped => Scene::Speaking(Cue::StolenGear),
        Cue::StolenGear => Scene::Speaking(Cue::Replacements),
        Cue::Replacements => Scene::Speaking(Cue::Goodbye),
        Cue::Goodbye => Scene::Leaving(Duration::ZERO),
    };
    tower.tunnel = Some(scene);
    let next = scene.modal();
    Some(Confirmation {
        changes: vec![],
        status: match scene {
            Scene::Opening(_) => "The wall opens.",
            Scene::Leaving(_) => "The thief heads for the stairs.",
            _ => "Press Enter to continue.",
        }
        .into(),
        next,
    })
}

pub(super) fn tick(tower: &mut Tower, delta: Duration) -> Option<(StoryBeat, Vec<Location>)> {
    let (t, duration, landmark) = match tower.tunnel.as_mut()? {
        Scene::Opening(t) => (t, WALL + LEG + LEG, StoryBeat::Tunnel),
        Scene::Leaving(t) => (t, LEG + FADE, StoryBeat::Farewell),
        _ => return None,
    };
    // A stalled render must not skip the four source sprites; at normal refresh the
    // clock follows real time, independently of turn speed or hero interpolation.
    *t += delta.min(Duration::from_nanos(83_333_333));
    if *t < duration {
        return None;
    }
    tower.tunnel = Some(Scene::Arrived);
    Some((landmark, tower.prison.change_board(tower, landmark)))
}

pub(crate) struct Pose {
    pub wall: Option<TilePos>,
    pub frame: Option<usize>,
    pub actor: TilePos,
    pub from: TilePos,
    pub to: TilePos,
    pub progress: f32,
    pub alpha: f32,
}

pub(crate) fn pose(tower: &Tower, floor: i32) -> Option<Pose> {
    let scene = tower.tunnel?;
    let [actor, wall, exit] = tower.prison.tunnel_sites();
    if floor != actor.floor {
        return None;
    }
    if let Scene::Leaving(t) = scene {
        // The stair is scenery for the NPC, not a floor-changing action.
        let stair = TilePos::new(0, 0);
        let fade = t.saturating_sub(LEG).as_secs_f32() / FADE.as_secs_f32();
        return Some(Pose {
            wall: None,
            frame: None,
            actor: exit.at,
            from: exit.at,
            to: stair,
            progress: (t.as_secs_f32() / LEG.as_secs_f32()).min(1.),
            alpha: 1. - fade * fade * (3. - 2. * fade),
        });
    }
    let Scene::Opening(t) = scene else {
        return None;
    };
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
        wall: Some(wall.at),
        frame,
        actor: actor.at,
        from,
        to,
        progress,
        alpha: 1.,
    })
}
