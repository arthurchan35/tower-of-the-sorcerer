//! Transient presentation of an already committed ordinary win. This is not
//! a second turn, a timed combat simulation, or part of a saved Tower.
use std::time::Duration;

use bevy::prelude::*;

use super::{
    GateOpening, Location, TileChanged,
    combat::{Strike, StrikePlan},
};

const READY: Duration = Duration::from_millis(240);
const BEAT: Duration = Duration::from_millis(160);
const FINAL_HOLD: Duration = Duration::from_millis(300);

/// The renderer opts in. Without a presentation consumer, core/headless turns
/// continue to resolve instantly and do not require a clock or acknowledgement.
#[derive(Default, Resource)]
pub(crate) struct Playback(pub Option<Battle>);

#[derive(Clone, Copy)]
enum Beat {
    Ready,
    Strike(u32),
}

pub(crate) struct Battle {
    pub site: Location,
    plan: StrikePlan,
    beat: Beat,
    deadline: Duration,
    gate: Option<GateOpening>,
    pub summary: String,
    pub slot_error: bool,
}

impl Battle {
    pub(super) fn new(
        site: Location,
        plan: StrikePlan,
        gate: Option<GateOpening>,
        summary: String,
        now: Duration,
    ) -> Self {
        Self {
            site,
            plan,
            beat: Beat::Ready,
            deadline: now.saturating_add(READY),
            gate,
            summary,
            slot_error: false,
        }
    }

    pub(crate) fn ready(&self) -> bool {
        matches!(self.beat, Beat::Ready)
    }

    pub(crate) fn strike(&self) -> Option<Strike> {
        match self.beat {
            Beat::Ready => None,
            Beat::Strike(index) => self.plan.strike(index),
        }
    }

    pub(crate) fn displayed_hp(&self) -> (i32, i32) {
        self.strike()
            .map_or_else(|| self.plan.initial_hp(), |hit| (hit.hero_hp, hit.foe_hp))
    }

    fn next_index(&self) -> u32 {
        match self.beat {
            Beat::Ready => 0,
            Beat::Strike(index) => index + 1,
        }
    }

    pub(super) fn changes(&self) -> impl Iterator<Item = TileChanged> + '_ {
        std::iter::once(self.site)
            .chain(self.gate.iter().flat_map(|g| g.cells().iter().copied()))
            .map(TileChanged)
    }
}

pub(super) enum Tick {
    Held,
    Strike,
    Finished(Battle),
}

impl Playback {
    /// Advance at most one actual beat per presented update, even on a slow
    /// machine. Never jump over a counterattack to catch up with wall time.
    pub(super) fn tick(mut playback: Mut<Self>, now: Duration, skip: bool) -> Tick {
        let Some(b) = playback.0.as_ref() else {
            return Tick::Held;
        };
        if !skip && now < b.deadline {
            return Tick::Held;
        }
        let next = b.next_index();
        if skip || next == b.plan.len() {
            return Tick::Finished(playback.0.take().unwrap());
        }
        let b = playback.0.as_mut().unwrap();
        b.beat = Beat::Strike(next);
        let hold = if next + 1 == b.plan.len() {
            FINAL_HOLD
        } else {
            BEAT
        };
        b.deadline = now.saturating_add(hold);
        Tick::Strike
    }
}

pub(crate) fn active(playback: Option<Res<Playback>>) -> bool {
    playback.is_some_and(|p| p.0.is_some())
}
