//! The F10 thief walks over the map, not through its turn resolver. His path
//! crosses real closed doors; only the trigger is cleared when he leaves.
//! Route and dialogue order follow EventLevel10Floor2.ShowNPC / HideNPC.
use super::{CaptainBeat, CaptainChapter, Phase};
use crate::game::{
    Location, Tile, TilePos, Tower,
    story::{Confirmation, StoryBeat},
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Reunion,
    Congratulations,
    Passage,
    Equipment,
}

impl Cue {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 4] = [
        Self::Reunion,
        Self::Congratulations,
        Self::Passage,
        Self::Equipment,
    ];
    pub(crate) const fn beat(self) -> StoryBeat {
        StoryBeat::Captain(CaptainBeat::Thief(self))
    }
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Reunion => "THIEF\nThere you are! We meet again.",
            Self::Congratulations => "THIEF\nYou beat the Skeleton Captain. Nicely done!",
            Self::Passage => "THIEF\nI was stuck down here. Now we can go upstairs!",
            Self::Equipment => {
                "THIEF\nWord is, the Silver Shield is on F11 and the Silver Sword on F17. Good luck!"
            }
        }
    }
    fn next(self) -> Option<Self> {
        Some(match self {
            Self::Reunion => Self::Congratulations,
            Self::Congratulations => Self::Passage,
            Self::Passage => Self::Equipment,
            Self::Equipment => return None,
        })
    }
}

pub(crate) const MARKER: Tile = Tile::Story(Cue::Reunion.beat());
const ARRIVAL: [[i32; 2]; 7] = [[0, 0], [0, 3], [2, 3], [2, 0], [4, 0], [4, 1], [5, 1]];
const EXIT: [[i32; 2]; 2] = [[5, 1], [5, 0]];

#[derive(Clone, Copy)]
pub(in crate::game) enum Scene {
    Entering(f32),
    Speaking(Cue),
    Leaving(f32),
}

impl Scene {
    pub(in crate::game) fn cue(self) -> Option<Cue> {
        if let Self::Speaking(cue) = self {
            Some(cue)
        } else {
            None
        }
    }

    /// Report the current segment and fraction. None means the endpoint was
    /// reached; the *game* advances the phase even when there is no renderer.
    fn segment(self) -> Option<(TilePos, TilePos, f32)> {
        let (points, mut distance): (&[[i32; 2]], f32) = match self {
            Self::Entering(t) => (&ARRIVAL, t / 0.14),
            Self::Speaking(_) => return Some((EXIT[0].into(), EXIT[0].into(), 0.0)),
            // Give the player time to see him step onto the stair and disappear.
            Self::Leaving(t) => (&EXIT, t / 0.30),
        };
        for pair in points.windows(2) {
            let [a, b] = [pair[0], pair[1]];
            let length = ((b[0] - a[0]).abs() + (b[1] - a[1]).abs()) as f32;
            if distance < length {
                return Some((a.into(), b.into(), distance / length));
            }
            distance -= length;
        }
        None
    }
}

pub(crate) fn pose(tower: &Tower, floor: i32) -> Option<(TilePos, TilePos, f32)> {
    (floor == tower.captain.arena.floor).then_some(())?;
    tower.captain.thief_scene()?.segment()
}

impl CaptainChapter {
    pub(in crate::game) fn thief_scene(&self) -> Option<Scene> {
        match self.phase {
            Phase::Thief(scene) => Some(scene),
            _ => None,
        }
    }

    pub(in crate::game) fn start_thief(&mut self, site: Location) -> bool {
        if !matches!(self.phase, Phase::Outro) || site != self.arena.loc(self.arena.outro) {
            return false;
        }
        self.phase = Phase::Thief(Scene::Entering(0.0));
        true
    }

    pub(in crate::game) fn confirm_thief(
        &mut self,
        hero: Location,
        cue: Cue,
    ) -> Option<Confirmation> {
        if hero != self.arena.loc(self.arena.outro) || self.thief_scene()?.cue() != Some(cue) {
            return None;
        }
        let next = cue.next();
        self.phase = Phase::Thief(next.map_or(Scene::Leaving(0.0), Scene::Speaking));
        Some(Confirmation {
            changes: Vec::new(),
            status: if next.is_some() {
                "Press Enter to continue."
            } else {
                "The thief heads for the stair."
            }
            .into(),
            next: next.map(Cue::beat),
        })
    }
}

pub(in crate::game) enum Milestone {
    Greet,
    Departed(Location),
}

pub(in crate::game) fn tick(tower: &mut Tower, hero: Location, dt: f32) -> Option<Milestone> {
    if hero != tower.captain.arena.loc(tower.captain.arena.outro) {
        return None;
    }
    let Phase::Thief(ref mut scene) = tower.captain.phase else {
        return None;
    };
    match scene {
        Scene::Entering(t) | Scene::Leaving(t) => *t += dt,
        Scene::Speaking(_) => return None,
    }
    if scene.segment().is_some() {
        return None;
    }
    if matches!(scene, Scene::Entering(_)) {
        *scene = Scene::Speaking(Cue::Reunion);
        Some(Milestone::Greet)
    } else {
        tower.clear(hero);
        tower.captain.phase = Phase::Complete;
        Some(Milestone::Departed(hero))
    }
}
