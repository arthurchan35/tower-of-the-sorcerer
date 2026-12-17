//! Transient presentation of an already committed win. This is not
//! a second turn, a timed combat simulation, or part of a saved Tower.
use std::time::Duration;

use crate::app_state::AppState;
use bevy::prelude::*;

use super::{
    DemonCue, DragonGateOpened, GateOpening, Location, StatusMessage, TileChanged, TilePos, Tower,
    combat::{Strike, StrikePlan},
    finale,
    story::StoryBeat,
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

/// Resume only the specific aftermath earned by the committed fight.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Ending {
    Field,
    FinalCredits,
    CaptainVictory,
    DemonWeakness,
    DemonLaugh,
    VampireDisbelief,
    KnightRetreat,
    Gauntlet(Option<super::GauntletCue>),
}

pub(crate) struct Battle {
    ending: Ending,
    /// The foe's presentation anchor. The passing Captain is scenery rather than a tile.
    pub enemy: Location,
    pub landing: TilePos,
    plan: StrikePlan,
    beat: Beat,
    deadline: Duration,
    gate: Option<GateOpening>,
    summary: String,
    pub slot_error: bool,
}

impl Battle {
    pub(super) fn new(
        enemy: Location,
        landing: TilePos,
        plan: StrikePlan,
        ending: Ending,
        gate: Option<GateOpening>,
        summary: String,
        now: Duration,
    ) -> Self {
        Self {
            ending,
            enemy,
            landing,
            plan,
            beat: Beat::Ready,
            deadline: now.saturating_add(READY),
            gate,
            summary,
            slot_error: false,
        }
    }

    pub(crate) fn passing_knight(&self) -> bool {
        self.ending == Ending::KnightRetreat
    }

    pub(crate) fn gauntlet_contact(&self) -> bool {
        matches!(self.ending, Ending::Gauntlet(_))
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

    pub(super) fn holds_final_credits(&self, tower: &Tower, hero: Location) -> bool {
        self.ending == Ending::FinalCredits
            && self.enemy == finale::ACTOR
            && hero == self.enemy
            && tower.finale.complete()
            && tower.finale.modal() == Some(finale::CREDITS)
    }

    pub(super) fn finish(
        self,
        tiles: &mut Messages<TileChanged>,
        dragon_gate: &mut MessageWriter<DragonGateOpened>,
        status: &mut StatusMessage,
        next: &mut NextState<AppState>,
    ) {
        // The passing Captain survives and retreats. There is no defeated map tile.
        if !self.passing_knight() {
            super::reveal_defeat(self.enemy, self.gate, tiles, dragon_gate);
        }
        status.0 = self.summary;
        let beat = match self.ending {
            Ending::Field | Ending::Gauntlet(None) => return,
            Ending::Gauntlet(Some(cue)) => StoryBeat::Gauntlet(cue),
            Ending::KnightRetreat => StoryBeat::KnightRetreat,
            Ending::FinalCredits => StoryBeat::Finale(finale::CREDITS),
            Ending::CaptainVictory => StoryBeat::Captain(super::captain::CaptainBeat::Victory),
            Ending::DemonWeakness => StoryBeat::Demon(DemonCue::Weakness),
            Ending::DemonLaugh => StoryBeat::Demon(DemonCue::Laugh),
            Ending::VampireDisbelief => {
                StoryBeat::VampireVictory(super::VampireVictoryCue::Disbelief)
            }
        };
        next.set(AppState::Dialogue(beat));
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
