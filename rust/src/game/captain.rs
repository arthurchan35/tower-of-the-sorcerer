//! The captain's floor: a one-time rearrangement of live enemies, then a
//! guarded duel. The roster travels with the floor, not the rendered scene.
pub(crate) mod thief;
pub use thief::Cue as ThiefCue;

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use super::story::StoryBeat;
use super::{
    ActionResult, Blocker, DoorColor, EnemyTile, Floor, ItemKind, Location, PlayerStats, Stair,
    Tile, TilePos, combat,
};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CaptainBeat {
    Muster,
    Challenge,
    Victory,
    Thief(ThiefCue),
}

impl CaptainBeat {
    pub(super) fn dialogue(self) -> &'static str {
        match self {
            Self::Muster => {
                "SKELETON CAPTAIN\nBones clatter across the stone. Two ranks of soldiers draw around you, and their captain steps back. Break their line to reach him."
            }
            Self::Challenge => {
                "SKELETON CAPTAIN\nThe last guard falls. The captain lowers his blade and steps forward to face you alone."
            }
            Self::Victory => {
                "VICTORY\nThe captain's blade hits the floor. The gates give way. Supplies lie among the empty guard posts, and a staircase rises in the south."
            }
            Self::Thief(cue) => cue.line(),
        }
    }

    pub(super) fn aftermath(self) -> &'static str {
        match self {
            Self::Muster => "The captain calls up his guard.",
            Self::Challenge => "The captain awaits your attack.",
            Self::Victory => "The lower gate opens. The spoils and new stair remain.",
            Self::Thief(_) => "The thief has more to say.",
        }
    }
}

#[derive(Clone, Copy, Deserialize)]
struct Relocation {
    id: u32,
    from: TilePos,
    to: TilePos,
}

type Roster = Vec<(Relocation, EnemyTile)>;

#[derive(Deserialize)]
struct Arena {
    floor: i32,
    trap: TilePos,
    captain: Relocation,
    guards: [Relocation; 8],
    side_doors: [TilePos; 2],
    side_walls: [TilePos; 2],
    upper_gate: TilePos,
    lower_gate: TilePos,
    potions: [TilePos; 3],
    attack_gems: [TilePos; 3],
    defense_gems: [TilePos; 3],
    yellow_keys: [TilePos; 3],
    outro: TilePos,
    exit: TilePos,
    landing: Location,
}

impl Arena {
    fn movements(&self) -> impl Iterator<Item = Relocation> + '_ {
        std::iter::once(self.captain).chain(self.guards)
    }

    fn loc(&self, at: TilePos) -> Location {
        Location {
            floor: self.floor,
            at,
        }
    }

    fn rewards(&self) -> impl Iterator<Item = (TilePos, Tile)> + '_ {
        [
            (&self.potions, ItemKind::LARGE_POTION),
            (&self.attack_gems, ItemKind::RED_GEM),
            (&self.defense_gems, ItemKind::BLUE_GEM),
            (&self.yellow_keys, ItemKind::YellowKey),
        ]
        .into_iter()
        .flat_map(|(cells, item)| cells.iter().map(move |&cell| (cell, Tile::Item(item))))
    }

    fn prepare_roster(&self, floor: &Floor) -> Option<Roster> {
        // Snapshot and validate before any edits: one soldier's destination
        // is the captain's original square. Already-cleared guards stay dead.
        let mut live = Vec::new();
        for m in self.movements() {
            match floor.get(m.from).copied() {
                Some(Tile::Enemy(e)) if e.id == m.id => live.push((m, e)),
                None if m.from != self.captain.from => {}
                _ => return None,
            }
        }
        if self
            .side_doors
            .iter()
            .any(|&p| !matches!(floor.get(p), Some(Tile::Blocker(Blocker::MagicDoor))))
            || self
                .side_walls
                .iter()
                .any(|&p| !matches!(floor.get(p), Some(Tile::Wall)))
            || [self.upper_gate, self.lower_gate]
                .into_iter()
                .any(|p| floor.get(p).is_some())
            || self.movements().any(|m| {
                floor.get(m.to).is_some()
                    && !self.side_walls.contains(&m.to)
                    && !self.movements().any(|x| x.from == m.to)
            })
        {
            return None;
        }
        Some(live)
    }

    /// The lower door opens only after victory. Count only the live authored
    /// roster and require an ordinary win, not developer invulnerability.
    fn admit(&self, floor: &Floor, stats: &PlayerStats) -> Result<Roster, ActionResult> {
        let roster = self.prepare_roster(floor).ok_or(ActionResult::Bumped)?;
        let enemies = roster.iter().map(|(_, enemy)| enemy);
        combat::survive_formation(stats, enemies.clone())
            .map_err(|hp_needed| ActionResult::CaptainRefused { hp_needed })?;
        if !combat::coin_rewards_fit(stats, enemies) {
            return Err(ActionResult::CombatRewardLimit);
        }
        Ok(roster)
    }

    fn muster(&self, floor: &mut Floor, changes: &mut Vec<Location>, live: Roster) -> Phase {
        for p in [self.trap]
            .into_iter()
            .chain(self.side_doors)
            .chain(self.side_walls)
            .chain(live.iter().map(|(m, _)| m.from))
        {
            floor.remove(p);
            changes.push(self.loc(p));
        }
        let mut remaining = Vec::new();
        for (m, e) in live {
            floor.set(m.to, Tile::Enemy(e));
            changes.push(self.loc(m.to));
            if m.from != self.captain.from {
                remaining.push((m.to, m.id));
            }
        }
        floor.set(self.lower_gate, Tile::Blocker(Blocker::MagicDoor));
        changes.push(self.loc(self.lower_gate));
        if remaining.is_empty() {
            Phase::Challenge
        } else {
            floor.set(self.upper_gate, Tile::Blocker(Blocker::MagicDoor));
            changes.push(self.loc(self.upper_gate));
            Phase::Guards(remaining)
        }
    }

    fn open_exit(&self, floor: &mut Floor, changes: &mut Vec<Location>) -> Option<()> {
        if !matches!(
            floor.get(self.lower_gate),
            Some(Tile::Blocker(Blocker::MagicDoor))
        ) || floor.get(self.exit).is_some()
            || !matches!(
                floor.get(self.outro),
                None | Some(Tile::Door(DoorColor::Red))
            )
            || self.rewards().any(|(p, _)| floor.get(p).is_some())
        {
            return None;
        }
        floor.remove(self.lower_gate);
        changes.push(self.loc(self.lower_gate));
        for (p, t) in self.rewards().chain([
            (self.exit, Tile::Stairs(Stair::Up)),
            (self.outro, thief::MARKER),
        ]) {
            floor.set(p, t);
            changes.push(self.loc(p));
        }
        Some(())
    }
}

/// Victory is modal: its board edits must finish before a checkpoint is valid.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum StablePhase {
    Dormant,
    Guards,
    Challenge,
    Duel,
    Outro,
    Complete,
}

#[derive(Default)]
enum Phase {
    #[default]
    Dormant,
    Guards(Vec<(TilePos, u32)>),
    Challenge,
    Duel,
    Victory,
    Outro,
    Thief(thief::Scene),
    Complete,
}

pub(super) struct CaptainChapter {
    arena: Arena,
    phase: Phase,
}

pub(super) enum CaptainContact {
    Protected,
    Challenge,
    Fight,
}

impl CaptainChapter {
    pub(super) fn bundled() -> Result<Self> {
        Ok(Self {
            arena: serde_json::from_str(include_str!("../../assets/data/captain_chapter.json"))?,
            phase: Phase::Dormant,
        })
    }

    pub(super) fn trap(&self) -> Location {
        self.arena.loc(self.arena.trap)
    }

    pub(super) fn enter_muster(
        &self,
        site: Location,
        floor: &Floor,
        stats: &PlayerStats,
        hero: &mut Location,
    ) -> ActionResult {
        if site != self.trap() || !matches!(self.phase, Phase::Dormant) {
            return ActionResult::Bumped;
        }
        if let Err(refusal) = self.arena.admit(floor, stats) {
            return refusal;
        }
        *hero = site;
        ActionResult::Dialogue(StoryBeat::Captain(CaptainBeat::Muster))
    }

    pub(super) fn validate(&self, floors: &HashMap<i32, Floor>) -> Result<()> {
        let a = &self.arena;
        let board = floors.get(&a.floor).context("missing captain floor")?;
        let landing = floors
            .get(&a.landing.floor)
            .context("missing captain stair destination")?;
        ensure!(
            a.floor != a.landing.floor
                && a.landing.at.in_bounds()
                && landing.get(a.landing.at).is_none(),
            "invalid captain stair landing"
        );
        let mut sources = HashSet::new();
        let mut destinations = HashSet::new();
        for m in a.movements() {
            ensure!(
                m.from.in_bounds()
                    && m.to.in_bounds()
                    && sources.insert(m.from)
                    && destinations.insert(m.to),
                "invalid captain relocation coordinates"
            );
            ensure!(
                matches!(board.get(m.from), Some(Tile::Enemy(e)) if e.id == m.id),
                "missing captain roster member at {:?}",
                m.from
            );
        }
        ensure!(
            matches!(
                board.get(a.trap),
                Some(Tile::Story(StoryBeat::Captain(CaptainBeat::Muster)))
            ),
            "missing captain trap"
        );
        ensure!(
            a.side_doors
                .iter()
                .all(|&p| matches!(board.get(p), Some(Tile::Blocker(Blocker::MagicDoor))))
                && a.side_walls
                    .iter()
                    .all(|&p| matches!(board.get(p), Some(Tile::Wall))),
            "invalid captain arena wings"
        );
        ensure!(
            matches!(board.get(a.outro), Some(Tile::Door(DoorColor::Red))),
            "expected red door at future thief encounter"
        );
        ensure!(
            [a.upper_gate, a.lower_gate, a.exit]
                .into_iter()
                .all(|p| p.in_bounds() && board.get(p).is_none()),
            "captain gate or stair occupied"
        );
        ensure!(
            destinations.iter().all(|&p| board.get(p).is_none()
                || sources.contains(&p)
                || a.side_walls.contains(&p)),
            "captain destination occupied"
        );
        let mut reserved = HashSet::new();
        for p in [a.trap, a.lower_gate, a.upper_gate, a.outro, a.exit]
            .into_iter()
            .chain(a.side_doors)
            .chain(a.side_walls)
        {
            ensure!(
                p.in_bounds() && reserved.insert(p) && !sources.contains(&p),
                "invalid or overlapping captain landmark {p:?}"
            );
            ensure!(
                a.side_walls.contains(&p) || !destinations.contains(&p),
                "captain formation overlaps a gate or event at {p:?}"
            );
        }
        for (at, _) in a.rewards() {
            ensure!(
                at.in_bounds()
                    && reserved.insert(at)
                    && !destinations.contains(&at)
                    && (board.get(at).is_none() || sources.contains(&at)),
                "invalid captain reward cell {at:?}"
            );
        }
        Ok(())
    }

    #[cfg(any(test, not(feature = "dev-tools")))]
    pub(super) fn stable_phase(&self) -> Option<StablePhase> {
        Some(match self.phase {
            Phase::Dormant => StablePhase::Dormant,
            Phase::Guards(_) => StablePhase::Guards,
            Phase::Challenge => StablePhase::Challenge,
            Phase::Duel => StablePhase::Duel,
            Phase::Victory | Phase::Thief(_) => return None,
            Phase::Outro => StablePhase::Outro,
            Phase::Complete => StablePhase::Complete,
        })
    }

    /// Project the requested phase on the fresh bundled arena. The checkpoint
    /// must match this layout; enemy stats and rewards only come from the bundle.
    pub(super) fn restore(
        &mut self,
        floors: &mut HashMap<i32, Floor>,
        tag: StablePhase,
        empty: &impl Fn(Location) -> bool,
        highest_saved_floor: i32,
    ) -> Result<()> {
        let a = &self.arena;
        ensure!(
            highest_saved_floor < a.landing.floor || tag == StablePhase::Complete,
            "captain exit is not open"
        );
        if tag == StablePhase::Dormant {
            return Ok(());
        }
        let floor = floors.get_mut(&a.floor).context("missing arena")?;
        for g in a.guards {
            if tag != StablePhase::Guards || empty(a.loc(g.to)) {
                floor.remove(g.from);
            }
        }
        let mut changed = Vec::new();
        // Already-sealed saves replay the board, not the new admission decision.
        let roster = a.prepare_roster(floor).context("invalid muster")?;
        self.phase = a.muster(floor, &mut changed, roster);
        if tag == StablePhase::Guards {
            ensure!(
                matches!(self.phase, Phase::Guards(_)),
                "guard phase without guards"
            );
        } else {
            self.phase = match tag {
                StablePhase::Challenge => Phase::Challenge,
                StablePhase::Duel => Phase::Duel,
                StablePhase::Outro | StablePhase::Complete => {
                    floor.remove(a.captain.to);
                    a.open_exit(floor, &mut changed)
                        .context("invalid captain rewards")?;
                    if tag == StablePhase::Complete {
                        floor.remove(a.outro);
                        Phase::Complete
                    } else {
                        Phase::Outro
                    }
                }
                _ => unreachable!(),
            };
        }
        Ok(())
    }

    pub(super) fn contact(&self, site: Location, id: u32) -> Option<CaptainContact> {
        let a = &self.arena;
        let at = if matches!(self.phase, Phase::Dormant) {
            a.captain.from
        } else {
            a.captain.to
        };
        if site != a.loc(at) || id != a.captain.id {
            return None;
        }
        Some(match self.phase {
            Phase::Challenge => CaptainContact::Challenge,
            Phase::Duel => CaptainContact::Fight,
            _ => CaptainContact::Protected,
        })
    }

    pub(super) fn scripted_fighter(&self, site: Location, id: u32) -> bool {
        self.contact(site, id).is_some()
            || (site.floor == self.arena.floor
                && matches!(&self.phase, Phase::Guards(remaining) if remaining.contains(&(site.at, id))))
    }

    pub(super) fn record_victory(
        &mut self,
        site: Location,
        id: u32,
    ) -> (Option<Location>, Option<StoryBeat>) {
        let a = &self.arena;
        if site.floor == a.floor {
            match &mut self.phase {
                Phase::Guards(remaining) => {
                    if let Some(i) = remaining.iter().position(|&member| member == (site.at, id)) {
                        remaining.swap_remove(i);
                        if remaining.is_empty() {
                            self.phase = Phase::Challenge;
                            return (Some(a.loc(a.upper_gate)), None);
                        }
                    }
                }
                Phase::Duel if site.at == a.captain.to && id == a.captain.id => {
                    self.phase = Phase::Victory;
                    return (None, Some(StoryBeat::Captain(CaptainBeat::Victory)));
                }
                _ => {}
            }
        }
        (None, None)
    }

    pub(super) fn exit(&self, site: Location) -> Option<Location> {
        (matches!(self.phase, Phase::Complete) && site == self.arena.loc(self.arena.exit))
            .then_some(self.arena.landing)
    }

    pub(super) fn awaiting_outro(&self, site: Location) -> bool {
        matches!(self.phase, Phase::Outro) && site == self.arena.loc(self.arena.exit)
    }

    pub(super) fn confirm(
        &mut self,
        floors: &mut HashMap<i32, Floor>,
        hero: Location,
        beat: CaptainBeat,
        stats: &PlayerStats,
    ) -> Option<Vec<Location>> {
        let a = &self.arena;
        if hero.floor != a.floor {
            return None;
        }
        let floor = floors.get_mut(&a.floor)?;
        let mut changes = Vec::new();
        match (&self.phase, beat) {
            (Phase::Dormant, CaptainBeat::Muster)
                if hero.at == a.trap
                    && matches!(
                        floor.get(a.trap),
                        Some(Tile::Story(StoryBeat::Captain(CaptainBeat::Muster)))
                    ) =>
            {
                let roster = a.admit(floor, stats).ok()?;
                self.phase = a.muster(floor, &mut changes, roster);
            }
            (Phase::Challenge, CaptainBeat::Challenge)
                if (hero.at.col - a.captain.to.col).abs()
                    + (hero.at.row - a.captain.to.row).abs()
                    == 1
                    && matches!(floor.get(a.captain.to), Some(Tile::Enemy(e)) if e.id == a.captain.id) =>
            {
                self.phase = Phase::Duel;
            }
            (Phase::Victory, CaptainBeat::Victory) if hero.at == a.captain.to => {
                a.open_exit(floor, &mut changes)?;
                self.phase = Phase::Outro;
            }
            _ => return None,
        }
        Some(changes)
    }
}
