//! The F3 actors belong to the trap, not the board. Only the cut to the
//! prison changes the run; all seven phases disappear on a cold start.
use std::time::Duration;

use super::{
    Location, PlayerStats, Tower,
    story::{Confirmation, StoryBeat},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Welcome,
    Challenge,
    Reply,
    Hey,
    Wake,
}

impl Cue {
    pub(crate) fn line(self) -> &'static str {
        match self {
            Self::Welcome => "DEMON KING\nWelcome to the tower. You're the 114,514th challenger.",
            Self::Challenge => "DEMON KING\nDefeat my guards, and I'll face you one-on-one.",
            Self::Reply => "HERO\nWhat?",
            Self::Hey => "THIEF\nHey!",
            Self::Wake => "THIEF\nWake up!",
        }
    }
    fn beat(self) -> StoryBeat {
        StoryBeat::AmbushLine(self)
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) enum Phase {
    Devil(Duration),
    Line(Cue),
    Guards(Duration),
}

impl Phase {
    pub(super) fn modal(self) -> Option<StoryBeat> {
        match self {
            Self::Line(cue) => Some(cue.beat()),
            _ => None,
        }
    }
}

const REVEAL: Duration = Duration::from_secs(1);
// The donor clip calls MagicAttack on frames 12 and 16, PlayerFail on frame 20 (12 fps).
const SECOND_PULSE: Duration = Duration::from_nanos(1_333_333_333);
const CUT: Duration = Duration::from_nanos(1_666_666_667);
const PULSE: Duration = Duration::from_nanos(166_666_667);

pub(super) fn confirm(tower: &mut Tower, cue: Cue) -> Option<Confirmation> {
    if tower.ambush?.modal() != Some(cue.beat()) {
        return None;
    }
    tower.ambush = match cue {
        Cue::Welcome => Some(Phase::Line(Cue::Challenge)),
        Cue::Challenge => Some(Phase::Line(Cue::Reply)),
        Cue::Reply => Some(Phase::Guards(Duration::ZERO)),
        Cue::Hey => Some(Phase::Line(Cue::Wake)),
        Cue::Wake => None,
    };
    let next = tower.ambush.and_then(Phase::modal);
    Some(Confirmation {
        changes: vec![],
        next,
        status: match tower.ambush {
            None => StoryBeat::Ambush.aftermath(),
            Some(Phase::Guards(_)) => "The guards appear.",
            _ => "Press Enter to continue.",
        }
        .into(),
    })
}

pub(super) fn tick(
    tower: &mut Tower,
    hero: &mut Location,
    stats: &mut PlayerStats,
    delta: Duration,
) -> Option<Confirmation> {
    // Don't skip either local spell burst after a stall. At normal frame rates
    // the elapsed clock is real time, not turn speed or player interpolation.
    let delta = delta.min(Duration::from_millis(83));
    let (cue, changes) = match tower.ambush.as_mut()? {
        Phase::Devil(t) => {
            *t += delta;
            if *t < REVEAL {
                return None;
            }
            (Cue::Welcome, vec![])
        }
        Phase::Guards(t) => {
            *t += delta;
            if *t < CUT {
                return None;
            }
            (Cue::Hey, tower.prison.capture(tower, hero, stats)?)
        }
        Phase::Line(_) => return None,
    };
    tower.ambush = Some(Phase::Line(cue));
    Some(Confirmation {
        changes,
        next: Some(cue.beat()),
        status: "Press Enter to continue.".into(),
    })
}

/// Read-only, floor-scoped presentation. No actor, timer or spell is a tile.
pub(crate) struct Pose {
    pub origin: super::TilePos,
    pub devil: f32,
    pub guards: Option<f32>,
    pub spell: Option<f32>,
}

pub(crate) fn pose(tower: &Tower, floor: i32) -> Option<Pose> {
    let marker = tower.prison.ambush;
    if floor != marker.floor {
        return None;
    }
    let (devil, guards, spell) = match tower.ambush? {
        Phase::Devil(t) => (t.as_secs_f32(), None, None),
        Phase::Line(Cue::Welcome | Cue::Challenge | Cue::Reply) => (1., None, None),
        Phase::Guards(t) => {
            let onset = if t >= SECOND_PULSE {
                SECOND_PULSE
            } else {
                REVEAL
            };
            let spell = t
                .checked_sub(onset)
                .filter(|age| *age < PULSE)
                .map(|age| age.as_secs_f32() / PULSE.as_secs_f32());
            (1., Some(t.as_secs_f32().min(1.)), spell)
        }
        Phase::Line(Cue::Hey | Cue::Wake) => return None,
    };
    Some(Pose {
        origin: marker.at,
        devil,
        guards,
        spell,
    })
}
