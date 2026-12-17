//! F49's summoned court. Static gate history and this temporary seal share
//! a coordinate, not an identity. Named phases govern input; the board owns
//! each defeated guard and each independently collected ground reward.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::guard_gate::{F49_LOWER, F49_UPPER};
use super::story::{Confirmation, StoryBeat};
use super::{
    ActionResult, Blocker, EnemyTile, ItemKind, Location, PlayerStats, Tile, TilePos, Tower,
};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 49,
        at: TilePos { col, row },
    }
}
pub(super) const MOUTH: Location = site(5, 3);
pub(super) const TRIGGER: Location = site(5, 5);
pub(super) const BOSS: Location = site(5, 8);
pub(super) const GUARD: u32 = 31;
pub(super) const KING: u32 = 33;
// Stable wire order, matching EventLevel49Floor1's original roster.
const RING: [Location; 8] = [
    site(4, 9),
    site(5, 9),
    site(6, 9),
    site(4, 8),
    site(6, 8),
    site(4, 7),
    site(5, 7),
    site(6, 7),
];
const CARDINAL: u8 = 0b0101_1010;
const PRIZES: [(Location, ItemKind); 11] = [
    (site(1, 7), ItemKind::RED_GEM),
    (site(2, 7), ItemKind::RED_GEM),
    (site(3, 7), ItemKind::RED_GEM),
    (site(4, 6), ItemKind::LARGE_POTION),
    (site(5, 6), ItemKind::LARGE_POTION),
    (site(6, 6), ItemKind::LARGE_POTION),
    (site(7, 7), ItemKind::BLUE_GEM),
    (site(8, 7), ItemKind::BLUE_GEM),
    (site(9, 7), ItemKind::BLUE_GEM),
    (site(4, 9), ItemKind::RedKey),
    (site(6, 9), ItemKind::DragonDagger),
];

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Cue {
    Arrival,
    Waiting,
    Challenge,
    Weakness,
    Laugh,
    Farewell,
}
impl Cue {
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Arrival => "DEMON KING\nAt last, you're here!",
            Self::Waiting => "DEMON KING\nI've waited long enough.",
            Self::Challenge => {
                "DEMON KING\nMy guards want their turn first. Defeat them if you can!"
            }
            Self::Weakness => "DEMON KING\nWhat? My power has been sealed!",
            Self::Laugh => "DEMON KING\nHa ha ha!",
            Self::Farewell => "DEMON KING\nWell fought. You have proven yourself a warrior.",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) enum Phase {
    #[default]
    Dormant,
    Modal(Cue),
    Active,
    Complete,
}

/// No transient cue, mutable enemy stats or arbitrary item spawn is save data.
#[derive(Clone, Copy, Debug, Deserialize, Serialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Stable {
    Active { fallen: u8 },
    Complete { claimed: u16 },
}

impl Stable {
    pub(super) fn is_active(self) -> bool {
        matches!(self, Self::Active { .. })
    }
    fn claimed(self, item: ItemKind) -> i32 {
        let Self::Complete { claimed } = self else {
            return 0;
        };
        PRIZES
            .iter()
            .enumerate()
            .filter(|(i, (_, p))| *p == item && claimed & (1 << i) != 0)
            .count() as i32
    }
    pub(super) fn red(self) -> i32 {
        self.claimed(ItemKind::RedKey)
    }
    pub(super) fn dagger(self) -> bool {
        self.claimed(ItemKind::DragonDagger) != 0
    }
    pub(super) fn attack_gain(self) -> i32 {
        3 * self.claimed(ItemKind::RED_GEM)
    }
    pub(super) fn defense_gain(self) -> i32 {
        3 * self.claimed(ItemKind::BLUE_GEM)
    }
    pub(super) fn valid(self) -> bool {
        match self {
            Self::Active { fallen } => fallen & !CARDINAL == 0 || fallen & CARDINAL == CARDINAL,
            Self::Complete { claimed } => claimed < 1 << PRIZES.len(),
        }
    }
    pub(super) fn claimed_sites(self) -> impl Iterator<Item = Location> {
        let claimed = match self {
            Self::Complete { claimed } => claimed,
            _ => 0,
        };
        PRIZES
            .iter()
            .enumerate()
            .filter_map(move |(i, (s, _))| (claimed & (1 << i) != 0).then_some(*s))
    }
}

#[derive(Clone, Copy)]
pub(super) struct Court {
    pub(super) phase: Phase,
    guard: EnemyTile,
    king: EnemyTile,
}
impl Court {
    pub(super) fn new(guard: crate::data::EnemyStats, king: crate::data::EnemyStats) -> Self {
        Self {
            phase: Phase::Dormant,
            guard: EnemyTile {
                id: GUARD,
                stats: guard,
            },
            king: EnemyTile {
                id: KING,
                stats: king,
            },
        }
    }
    fn weak(self) -> EnemyTile {
        let mut e = self.king;
        e.stats.health /= 10;
        e.stats.attack /= 10;
        e.stats.defense /= 10;
        e
    }
    pub(super) fn modal(self) -> Option<StoryBeat> {
        match self.phase {
            Phase::Modal(c) => Some(StoryBeat::Demon(c)),
            _ => None,
        }
    }
}

pub(super) fn red_claimed(tower: &Tower) -> bool {
    tower.demon.phase == Phase::Complete
        && PRIZES
            .iter()
            .any(|(s, item)| *item == ItemKind::RedKey && tower.floor(49).get(s.at).is_none())
}

pub(super) fn owns(s: Location) -> bool {
    s == TRIGGER || s == BOSS || RING.contains(&s) || PRIZES.iter().any(|(p, _)| *p == s)
}

/// A combat role, narrower than the cells owned for checkpoint reconstruction.
pub(super) fn is_ring_guard(tower: &Tower, site: Location, id: u32) -> bool {
    id == GUARD && tower.demon.phase == Phase::Active && bit(site) != 0
}

fn bit(site: Location) -> u8 {
    RING.iter().position(|&s| s == site).map_or(0, |i| 1 << i)
}
fn fallen(tower: &Tower) -> u8 {
    RING.iter().enumerate().fold(0, |mask, (i, s)| {
        mask | ((tower.floor(49).get(s.at).is_none() as u8) << i)
    })
}
fn prerequisites(tower: &Tower) -> bool {
    [super::wizard::RED_GATE, F49_LOWER, F49_UPPER]
        .iter()
        .all(|s| tower.floor(49).get(s.at).is_none())
}

/// Optional corner combat may not spend the HP needed for the weak boss and
/// the *actual* F48/F47/F46 walk out. Neither admission nor restoration credits
/// an unclaimed reward, a developer toggle, or a future roll.
pub(super) fn budget(
    tower: &Tower,
    stats: &PlayerStats,
    down: u8,
    extra_corner: bool,
) -> Result<(), ActionResult> {
    let left = (CARDINAL & !down).count_ones() as usize + usize::from(extra_corner);
    let weak = tower.demon.weak();
    let fights = std::iter::repeat_n(&tower.demon.guard, left).chain([&weak]);
    super::combat::survive_with_reserve(
        stats,
        fights.clone(),
        super::wizard::minimum_after(tower, F49_UPPER, None),
    )
    .map_err(|hp_needed| ActionResult::DemonRefused { hp_needed })?;
    if !super::combat::coin_rewards_fit(stats, fights) {
        return Err(ActionResult::CombatRewardLimit);
    }
    Ok(())
}

pub(super) fn enter(tower: &mut Tower, stats: &PlayerStats, hero: &mut Location) -> ActionResult {
    if *hero != F49_UPPER || tower.demon.phase != Phase::Dormant || !prerequisites(tower) {
        return ActionResult::Bumped;
    }
    if let Err(refusal) = budget(tower, stats, 0, false) {
        return refusal;
    }
    *hero = TRIGGER;
    let changes = project(tower, Stable::Active { fallen: 0 });
    tower.demon.phase = Phase::Modal(Cue::Arrival);
    ActionResult::Scene {
        beat: StoryBeat::Demon(Cue::Arrival),
        changes,
    }
}

pub(super) fn refusal(
    tower: &Tower,
    stats: &PlayerStats,
    target: Location,
) -> Option<ActionResult> {
    if tower.demon.phase != Phase::Active || target.floor != 49 {
        return None;
    }
    let corner = bit(target) & !CARDINAL != 0;
    if target != BOSS && !corner {
        return None;
    }
    let down = fallen(tower);
    if down & CARDINAL != CARDINAL {
        return Some(ActionResult::DemonFormation);
    }
    budget(tower, stats, down, corner).err()
}

pub(super) fn victory(tower: &mut Tower, site: Location, id: u32) -> Option<StoryBeat> {
    if tower.demon.phase != Phase::Active {
        return None;
    }
    let cue = if site == BOSS && id == KING {
        Cue::Laugh
    } else if id == GUARD && bit(site) & CARDINAL != 0 && fallen(tower) == CARDINAL {
        Cue::Weakness
    } else {
        return None;
    };
    tower.demon.phase = Phase::Modal(cue);
    Some(StoryBeat::Demon(cue))
}

pub(super) fn confirm(tower: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if tower.demon.phase != Phase::Modal(cue) {
        return None;
    }
    let mut changes = vec![];
    let next = match (cue, hero) {
        (Cue::Arrival, TRIGGER) => Some(Cue::Waiting),
        (Cue::Waiting, TRIGGER) => Some(Cue::Challenge),
        (Cue::Challenge, TRIGGER) => {
            tower.demon.phase = Phase::Active;
            None
        }
        (Cue::Weakness, s) if bit(s) & CARDINAL != 0 => {
            tower.set(BOSS, Tile::Enemy(tower.demon.weak()));
            tower.demon.phase = Phase::Active;
            changes.push(BOSS);
            None
        }
        (Cue::Laugh, BOSS) => Some(Cue::Farewell),
        (Cue::Farewell, BOSS) => {
            changes = project(tower, Stable::Complete { claimed: 0 });
            None
        }
        _ => return None,
    };
    if let Some(c) = next {
        tower.demon.phase = Phase::Modal(c);
    }
    Some(Confirmation {
        changes,
        next: next.map(StoryBeat::Demon),
        status: match cue {
            Cue::Weakness => "The Demon King's power is reduced to a tenth.",
            Cue::Farewell => "The seal opens. The Demon King's treasures are yours to collect.",
            _ => "Defeat the four middle guards; leave the corners standing.",
        }
        .into(),
    })
}

pub(super) fn capture(tower: &Tower) -> Result<Option<Stable>> {
    Ok(match tower.demon.phase {
        Phase::Dormant => None,
        Phase::Modal(_) => anyhow::bail!("finish the Demon King dialogue first"),
        Phase::Active => Some(Stable::Active {
            fallen: fallen(tower),
        }),
        Phase::Complete => {
            let mut claimed = 0;
            for (i, (s, item)) in PRIZES.iter().enumerate() {
                match tower.floor(49).get(s.at) {
                    None => claimed |= 1 << i,
                    Some(Tile::Item(actual)) if actual == item => {}
                    _ => anyhow::bail!("invalid Demon King prize"),
                }
            }
            Some(Stable::Complete { claimed })
        }
    })
}

/// Both live transitions and cold restore build the same board; no guard
/// pairing or spell-arrival event is fired when placing scripted actors.
pub(super) fn project(tower: &mut Tower, state: Stable) -> Vec<Location> {
    tower.clear(TRIGGER);
    let mut changes = vec![TRIGGER, F49_UPPER, BOSS];
    match state {
        Stable::Active { fallen } => {
            tower.demon.phase = Phase::Active;
            tower.set(F49_UPPER, Tile::Blocker(Blocker::MagicDoor));
            tower.set(
                BOSS,
                Tile::Enemy(if fallen & CARDINAL == CARDINAL {
                    tower.demon.weak()
                } else {
                    tower.demon.king
                }),
            );
            for (i, s) in RING.into_iter().enumerate() {
                if fallen & (1 << i) == 0 {
                    tower.set(s, Tile::Enemy(tower.demon.guard));
                } else {
                    tower.clear(s);
                }
                changes.push(s);
            }
        }
        Stable::Complete { claimed } => {
            tower.demon.phase = Phase::Complete;
            tower.clear(F49_UPPER);
            tower.clear(BOSS);
            for s in RING {
                tower.clear(s);
                changes.push(s);
            }
            for (i, (s, item)) in PRIZES.into_iter().enumerate() {
                if claimed & (1 << i) == 0 {
                    tower.set(s, Tile::Item(item));
                } else {
                    tower.clear(s);
                }
                changes.push(s);
            }
        }
    }
    changes
}

pub(super) fn restore(tower: &mut Tower, state: Stable, stats: &PlayerStats) -> Result<()> {
    ensure!(prerequisites(tower), "unearned Demon King entrance");
    project(tower, state);
    if let Stable::Active { fallen } = state {
        ensure!(
            budget(tower, stats, fallen, false).is_ok(),
            "unwinnable Demon King chamber"
        );
    }
    Ok(())
}
