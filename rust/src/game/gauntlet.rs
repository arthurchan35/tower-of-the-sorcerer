//! Actors leave their formation one at a time to meet the stationary hero.
//! The cues, charges and retreat are transient; stable progress lives on the board.
use super::{
    ActionResult, CombatOutcome, DoorColor, EnemyTile, Floor, ItemKind, Location, PlayerStats,
    Stair, Tile, TilePos, Tower, TurnRules,
    combat::{StrikePlan, resolve_with_strikes},
    story::{Confirmation, StoryBeat},
};
use crate::data::ResourceKind;
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 40,
        at: TilePos { col, row },
    }
}
pub(super) const DOOR: Location = site(5, 3);
pub(super) const PLATE: Location = site(5, 4);
pub(super) const CAPTAIN: Location = site(5, 10);
pub(super) const ROSTER: [(Location, u32); 13] = [
    (site(4, 7), 18),
    (site(3, 7), 18),
    (site(2, 7), 18),
    (site(6, 7), 19),
    (site(7, 7), 19),
    (site(8, 7), 19),
    (site(3, 9), 22),
    (site(2, 9), 22),
    (site(1, 9), 22),
    (site(7, 9), 24),
    (site(8, 9), 24),
    (site(9, 9), 24),
    (CAPTAIN, 25),
];
pub(super) fn prize(s: Location) -> Option<ItemKind> {
    Some(match (s.floor, s.at.col, s.at.row) {
        (40, 1..=3, 9) => ItemKind::YellowKey,
        (40, 7..=9, 9) => ItemKind::RED_GEM,
        (40, 2..=4, 7) => ItemKind::LARGE_POTION,
        (40, 6..=8, 7) => ItemKind::BLUE_GEM,
        _ => return None,
    })
}
pub(super) fn placement(at: TilePos) -> Option<(ResourceKind, u32)> {
    use ResourceKind::{Actor, Enemy, Environment as Env, Item};
    if let Some((_, id)) = ROSTER.iter().find(|(s, _)| s.at == at) {
        return Some((Enemy, *id));
    }
    Some(match (at.col, at.row) {
        (10, 0) => (Env, 8),
        (9, 0) => (Actor, 1),
        (7, 0) => (Env, 1),
        (3, 0) => (Env, 2),
        (5, 3) => (Env, 3),
        (5, 4) => (Env, 30),
        (0..=2 | 8..=10, 4 | 5) | (0..=4 | 6..=10, 3) | (3 | 7, 1 | 2) => (Env, 6),
        (0, 2) => (Item, 8),
        (1, 2) => (Item, 1),
        (0, 1) => (Item, 6),
        (0, 0) => (Item, 7),
        (8, 2) => (Item, 5),
        (8, 1) => (Enemy, 19),
        (9, 2) => (Enemy, 22),
        (4 | 6, 2) => (Enemy, 20),
        (2, 0) => (Enemy, 24),
        _ => return None,
    })
}
pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    // Each present source row has already matched its exact kind and ID.
    for x in 0..super::GRID_SIZE {
        for y in 0..super::GRID_SIZE {
            let at = TilePos::new(x, y);
            let occupied = placement(at).is_some_and(|(kind, _)| kind != ResourceKind::Actor);
            ensure!(
                floor.get(at).is_some() == occupied,
                "incomplete F40 layout at {at:?}"
            );
        }
    }
    Ok(())
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    Ghosts,
    Warriors,
    Swordsmen,
    Knights,
    Captain,
    Victory,
}
impl Cue {
    pub(super) fn line(self) -> &'static str {
        match self {
            Self::Ghosts => {
                "KNIGHT CAPTAIN\nI underestimated you. You won't win this time. Ghost Warriors, attack!"
            }
            Self::Warriors => "KNIGHT CAPTAIN\nA mere setback. Warriors, attack!",
            Self::Swordsmen => {
                "KNIGHT CAPTAIN\nNow the real fight begins. Two-Handed Swordsmen, attack!"
            }
            Self::Knights => "KNIGHT CAPTAIN\nHow did you beat them? Knights, charge!",
            Self::Captain => "KNIGHT CAPTAIN\nYou beat all my men? You'll answer to me!",
            Self::Victory => {
                "KNIGHT CAPTAIN\nI'll spare you this time. Next time we fight for real. Surrender while you can!"
            }
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Active {
    Cue(Cue),
    Charging(usize),
    Retreating,
}
impl Active {
    pub(super) fn modal(self) -> Option<StoryBeat> {
        match self {
            Self::Cue(c) => Some(StoryBeat::Gauntlet(c)),
            Self::Charging(_) | Self::Retreating => None,
        }
    }
}
pub(super) fn complete(tower: &Tower) -> bool {
    tower.floor(40).get(CAPTAIN.at) == Some(&Tile::Stairs(Stair::Up))
}
pub(super) fn blocks_phasing(tower: &Tower, to: Location) -> bool {
    // Preserve actual masonry and paid entrance, without inventing a second gate.
    to.floor == 40 && to.at.row >= DOOR.at.row && !complete(tower)
}
fn enemy(tower: &Tower, i: usize) -> Option<&EnemyTile> {
    let (s, id) = ROSTER[i];
    match tower.floor(40).get(s.at) {
        Some(Tile::Enemy(e)) if e.id == id => Some(e),
        _ => None,
    }
}
pub(super) fn refusal(tower: &Tower, stats: &PlayerStats) -> Option<ActionResult> {
    let formation: Option<Vec<_>> = (0..ROSTER.len()).map(|i| enemy(tower, i)).collect();
    let Some(enemies) = formation else {
        return Some(ActionResult::GauntletRefused { hp_needed: None });
    };
    if let Err(hp_needed) = super::combat::survive_formation(stats, enemies.iter().copied()) {
        return Some(ActionResult::GauntletRefused { hp_needed });
    }
    (!super::combat::coin_rewards_fit(stats, enemies)).then_some(ActionResult::CombatRewardLimit)
}
pub(super) fn enter(tower: &mut Tower, stats: &PlayerStats, hero: &mut Location) -> ActionResult {
    if *hero != DOOR || tower.floor(40).get(DOOR.at).is_some() {
        return ActionResult::LockedDoor {
            color: DoorColor::Red,
        };
    }
    if let Some(r) = refusal(tower, stats) {
        return r;
    }
    *hero = PLATE;
    tower.clear(PLATE);
    tower.gauntlet = Some(Active::Cue(Cue::Ghosts));
    ActionResult::Scene {
        beat: StoryBeat::Gauntlet(Cue::Ghosts),
        changes: vec![PLATE],
    }
}
pub(super) fn confirm(tower: &mut Tower, hero: Location, cue: Cue) -> Option<Confirmation> {
    if hero != PLATE || tower.gauntlet != Some(Active::Cue(cue)) {
        return None;
    }
    use Active::{Charging, Retreating};
    let (phase, status) = match cue {
        Cue::Ghosts => (Charging(0), "Ghost Warriors are charging!"),
        Cue::Warriors => (Charging(3), "Warriors are charging!"),
        Cue::Swordsmen => (Charging(6), "Two-Handed Swordsmen are charging!"),
        Cue::Knights => (Charging(9), "Knights are charging!"),
        Cue::Captain => (Charging(12), "The Knight Captain is charging!"),
        Cue::Victory => (Retreating, "The Knight Captain retreats."),
    };
    tower.gauntlet = Some(phase);
    Some(Confirmation {
        changes: vec![],
        status: status.into(),
        next: None,
    })
}
// EventLevel40Floor1.GoOut: the Captain covers five tiles in 25/40 seconds.
const RETREAT_SECONDS: f32 = 0.625;

pub(crate) fn retreat_pose(
    tower: &Tower,
    floor: i32,
    elapsed: f32,
) -> Option<(TilePos, TilePos, f32)> {
    (floor == PLATE.floor && tower.gauntlet == Some(Active::Retreating)).then(|| {
        (
            PLATE.at.step(super::Direction::Up),
            CAPTAIN.at,
            (elapsed / RETREAT_SECONDS).clamp(0., 1.),
        )
    })
}

/// A committed win, before its sprite is removed and its next cue becomes visible.
pub(super) struct Contact {
    pub actor: Location,
    pub plan: StrikePlan,
    pub next_cue: Option<Cue>,
    pub summary: String,
}

pub(super) enum Event {
    Contact(Contact),
    Released(Vec<Location>),
}

/// A charge resolves one contact. The retreat holds its endpoint for one update,
/// then projects the same stable board as a restored victory, even without a renderer.
pub(super) fn tick(
    tower: &mut Tower,
    hero: Location,
    stats: &mut PlayerStats,
    elapsed: &mut f32,
    dt: f32,
) -> Option<Event> {
    if hero != PLATE {
        return None;
    }
    let event = match tower.gauntlet? {
        Active::Cue(_) => return None,
        Active::Charging(_) => {
            *elapsed += dt;
            if *elapsed < ChargePath::current(tower)?.duration() {
                return None;
            }
            Event::Contact(arrive(tower, hero, stats)?)
        }
        Active::Retreating => {
            if *elapsed < RETREAT_SECONDS {
                *elapsed = (*elapsed + dt).min(RETREAT_SECONDS);
                return None;
            }
            tower.gauntlet = None;
            Event::Released(project_victory(tower))
        }
    };
    *elapsed = 0.;
    Some(event)
}

pub(super) fn project_victory(tower: &mut Tower) -> Vec<Location> {
    tower.clear(PLATE);
    for (s, _) in ROSTER {
        tower.set(s, prize(s).map_or(Tile::Stairs(Stair::Up), Tile::Item))
    }
    ROSTER.iter().map(|(s, _)| *s).chain([PLATE]).collect()
}
/// Exactly one contact, without moving the hero or invoking free-move combat.
pub(super) fn arrive(
    tower: &mut Tower,
    hero: Location,
    stats: &mut PlayerStats,
) -> Option<Contact> {
    let Active::Charging(i) = tower.gauntlet? else {
        return None;
    };
    if hero != PLATE {
        return None;
    }
    let (s, _) = ROSTER[i];
    let (
        CombatOutcome::PlayerWins {
            hp_lost,
            gold_gained,
        },
        Some(plan),
    ) = resolve_with_strikes(stats, enemy(tower, i)?, TurnRules::STANDARD)
    else {
        return None;
    };
    stats.health -= hp_lost;
    stats.gold += gold_gained;
    tower.clear(s);
    let next_cue = match i + 1 {
        3 => Some(Cue::Warriors),
        6 => Some(Cue::Swordsmen),
        9 => Some(Cue::Knights),
        12 => Some(Cue::Captain),
        13 => Some(Cue::Victory),
        _ => None,
    };
    tower.gauntlet = Some(next_cue.map_or(Active::Charging(i + 1), Active::Cue));
    Some(Contact {
        actor: s,
        plan,
        next_cue,
        summary: format!("Charge {}/13: -{hp_lost} HP, +{gold_gained} gold.", i + 1),
    })
}
/// Distance along the two authored legs. The simulation clock, never a sprite,
/// delivers the contact; rendering samples the same path without changing it.
pub(crate) struct ChargePath {
    pub(crate) from: TilePos,
    pub(crate) via: TilePos,
    pub(crate) to: TilePos,
}
impl ChargePath {
    pub(crate) fn current(tower: &Tower) -> Option<Self> {
        let Active::Charging(i) = tower.gauntlet? else {
            return None;
        };
        let from = ROSTER[i].0.at;
        Some(Self {
            from,
            via: TilePos::new(5, if i == 12 { 7 } else { from.row }),
            to: PLATE.at,
        })
    }
    pub(crate) fn leg(a: TilePos, b: TilePos) -> f32 {
        ((a.col - b.col).abs() + (a.row - b.row).abs()) as f32
    }
    pub(crate) const SPEED: f32 = 15.0;
    pub(super) fn duration(&self) -> f32 {
        (Self::leg(self.from, self.via) + Self::leg(self.via, self.to)) / Self::SPEED + 0.10
    }
}

#[cfg(test)]
mod tests;
