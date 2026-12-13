//! Transient presentation of an already committed ordinary win. This is not
//! a second turn, a timed combat simulation, or part of a saved Tower.
use std::time::Duration;

use bevy::prelude::*;

use super::{
    GateOpening, Location, TileChanged,
    combat::{Strike, StrikePlan},
};

const BEAT: Duration = Duration::from_millis(160);
const FINAL_HOLD: Duration = Duration::from_millis(300);

/// The renderer opts in. Without a presentation consumer, core/headless turns
/// continue to resolve instantly and do not require a clock or acknowledgement.
#[derive(Default, Resource)]
pub(crate) struct Playback(pub Option<Battle>);

pub(crate) struct Battle {
    pub site: Location,
    plan: StrikePlan,
    index: u32,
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
        let mut b = Self {
            site,
            plan,
            index: 0,
            deadline: now,
            gate,
            summary,
            slot_error: false,
        };
        b.hold(now);
        b
    }

    pub(crate) fn strike(&self) -> Strike {
        self.plan.strike(self.index).expect("active strike")
    }

    pub(crate) fn first(&self) -> bool {
        self.index == 0
    }
    fn last(&self) -> bool {
        self.index + 1 == self.plan.len()
    }
    fn hold(&mut self, now: Duration) {
        self.deadline = now.saturating_add(if self.last() { FINAL_HOLD } else { BEAT });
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
        if skip || b.last() {
            return Tick::Finished(playback.0.take().unwrap());
        }
        let b = playback.0.as_mut().unwrap();
        b.index += 1;
        b.hold(now);
        Tick::Strike
    }
}

pub(crate) fn active(playback: Option<Res<Playback>>) -> bool {
    playback.is_some_and(|p| p.0.is_some())
}
