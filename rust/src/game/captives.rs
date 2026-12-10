//! The original F2 cellmates pay only after the independent prison guard lock.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

use super::{
    Direction, Location, PlayerStats, TilePos, Tower, late_thief,
    stats::MAX_SAVED_STAT,
    story::{Confirmation, StoryBeat},
};

pub(super) const GOLD: Location = Location {
    floor: 2,
    at: TilePos { col: 10, row: 7 },
};
pub(super) const BOON: Location = Location {
    floor: 2,
    at: TilePos { col: 10, row: 4 },
};
pub(super) const SITES: [Location; 2] = [GOLD, BOON];

fn released(tower: &Tower) -> bool {
    let floor = tower.floor(2);
    std::iter::once(late_thief::BLUE)
        .chain(late_thief::GUARDS)
        .chain(late_thief::DOORS)
        .all(|s| floor.get(s.at).is_none())
}

/// The isolated ambush landing is not an approach to another captive, nor
/// is a development-only position inside masonry.
pub(super) fn can_speak(tower: &Tower, hero: Location, site: Location) -> bool {
    hero.floor == 2
        && SITES.contains(&site)
        && hero.at.col.abs_diff(site.at.col) + hero.at.row.abs_diff(site.at.row) == 1
        && released(tower)
        && late_thief::prison_reachable(tower, false).contains(&hero.at)
}

/// One receipt for a percentage of *then-current* stats. Later upgrades and
/// spending make the final HUD insufficient to infer this original amount.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Blessing {
    attack: i32,
    defense: i32,
}

impl Blessing {
    fn award(self) -> Option<(i32, i32)> {
        fn raised(n: i32) -> Option<i32> {
            if !(0..=MAX_SAVED_STAT).contains(&n) {
                return None;
            }
            let new = i32::try_from(i64::from(n) * 103 / 100).ok()?;
            (new <= MAX_SAVED_STAT).then_some(new)
        }
        Some((raised(self.attack)?, raised(self.defense)?))
    }
}

pub(super) fn confirm(
    tower: &mut Tower,
    stats: &mut PlayerStats,
    hero: Location,
    beat: StoryBeat,
) -> Option<Confirmation> {
    let site = match beat {
        StoryBeat::CaptiveGold => GOLD,
        StoryBeat::CaptiveBoon => BOON,
        _ => return None,
    };
    if !can_speak(tower, hero, site) {
        return None;
    }
    let limit = || {
        Some(Confirmation {
            changes: vec![],
            status: "The full gift exceeds your limit. Return later.".into(),
            next: None,
        })
    };
    if site == GOLD {
        let Some(gold) = stats
            .gold
            .checked_add(1000)
            .filter(|&g| g <= MAX_SAVED_STAT)
        else {
            return limit();
        };
        stats.gold = gold;
    } else {
        let before = Blessing {
            attack: stats.attack,
            defense: stats.defense,
        };
        let Some((attack, defense)) = before.award() else {
            return limit();
        };
        (stats.attack, stats.defense) = (attack, defense);
        tower.prison_blessing = Some(before);
    }
    tower.clear(site);
    Some(Confirmation {
        changes: vec![site],
        status: beat.aftermath().into(),
        next: None,
    })
}

/// Called after projecting ordinary deltas, while both actors still occupy
/// their original tiles. Their own departure cannot create a historical berth.
pub(super) fn restore(
    tower: &mut Tower,
    baseline: &Tower,
    claimed: [bool; 2],
    before: Option<Blessing>,
    stats: PlayerStats,
) -> Result<()> {
    ensure!(
        before.is_some() == claimed[1],
        "inconsistent captive blessing receipt"
    );
    if !claimed.contains(&true) {
        return Ok(());
    }
    ensure!(released(tower), "captive reward before prison release");
    let west = late_thief::prison_reachable(tower, false);
    for (site, taken) in SITES.into_iter().zip(claimed) {
        if taken {
            ensure!(
                [
                    Direction::Up,
                    Direction::Down,
                    Direction::Left,
                    Direction::Right
                ]
                .into_iter()
                .any(|d| west.contains(&site.at.step(d))),
                "unreachable captive reward"
            );
            tower.clear(site);
        }
    }
    if let Some(before) = before {
        // A later blessing must not retroactively penetrate either prison guard's armor.
        ensure!(
            late_thief::GUARDS
                .into_iter()
                .all(|s| matches!(baseline.floor(2).get(s.at),
            Some(super::Tile::Enemy(g)) if before.attack > g.stats.defense))
                && before
                    .award()
                    .is_some_and(|(a, d)| a <= stats.attack && d <= stats.defense),
            "impossible pre-reward captive blessing"
        );
    }
    tower.prison_blessing = before;
    Ok(())
}
