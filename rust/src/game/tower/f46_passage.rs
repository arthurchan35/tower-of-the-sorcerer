//! One two-way connector shares the F46 ward and symmetry approaches.
//! Door effects remain ordinary. History needs the *particular* paid arches
//! used to reach a berth, not merely a count of missing Yellow doors.
use super::{foothold, master_key};
use crate::game::{Direction, DoorColor, Floor, Location, Tile, TilePos, Tower, TurnRules, wizard};
use anyhow::{Result, ensure};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: wizard::EAST_AISLE,
        at: TilePos { col: x, row: y },
    }
}
pub(in crate::game) const CONNECTOR: Location = site(6, 3);
pub(super) const EAST: Location = site(10, 3);
pub(super) const UPPER_EAST: Location = site(10, 8);
pub(super) const BLUE_PAYER: Location = site(6, 0);
const UPPER_BERTH: Location = site(9, 0);
const RETURN: Location = site(10, 1);
// Four lower Yellows; the first aisle has a direct Yellow or the Blue and both
// northwest Yellows. These are identities of actual payments, not floor flags.
const ARCHES: [Location; 8] = [
    EAST,
    wizard::WARD_GATE,
    CONNECTOR,
    wizard::SYMMETRY_GATE,
    UPPER_EAST,
    wizard::north_room::GATE,
    wizard::north_room::SOUTH,
    crate::game::jar::GOLDEN_GATE,
];
const TOP: u8 = 1 << 4;
const GOLDEN: u8 = 1 << 7;
const NORTHWEST: u8 = (1 << 5) | (1 << 6) | GOLDEN;
const DIRS: [Direction; 4] = [
    Direction::Left,
    Direction::Right,
    Direction::Up,
    Direction::Down,
];
const E: u8 = 1;
const W: u8 = 2;
const C: u8 = 4;
const S: u8 = 8;

/// Transient identities of paid arches. A later visit pays only the difference.
#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq)]
pub(super) struct Mask(u8);
impl Mask {
    pub(super) fn additional(self, already: Self) -> (i64, i64) {
        let new = self.0 & !already.0;
        (
            (new & !GOLDEN).count_ones().into(),
            i64::from(new & GOLDEN != 0),
        )
    }
    pub(super) fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
    pub(super) fn paid(self, t: &Tower) -> Self {
        Self(ARCHES.into_iter().enumerate().fold(self.0, |m, (i, p)| {
            if t.master_key.as_ref().is_some_and(|u| u.opened(p)) {
                m & !(1 << i)
            } else {
                m
            }
        }))
    }
}
#[derive(Clone, Copy)]
pub(super) enum Berth {
    Treasury,
    Upstairs,
}
impl Berth {
    pub(super) fn routes(self, t: &Tower) -> impl Iterator<Item = Mask> + '_ {
        let (goal, paths) = match self {
            Self::Treasury => (BLUE_PAYER, [E | S, W | C]),
            Self::Upstairs => (UPPER_BERTH, [E, W | C | S]),
        };
        paths
            .into_iter()
            .flat_map(|lower| [TOP | lower, NORTHWEST | lower])
            .filter(move |&m| {
                let f = t.floor(CONNECTOR.floor);
                let north_proven = || {
                    [site(8, 7), wizard::north_room::APPRENTICE]
                        .into_iter()
                        .all(|p| f.get(p.at).is_none())
                        && wizard::north_room::settled_north(f)
                };
                (m & NORTHWEST == 0 || north_proven())
                    && ARCHES
                        .iter()
                        .enumerate()
                        .all(|(i, p)| m & (1 << i) == 0 || f.get(p.at).is_none())
                    && t.early_landing(45, 46).is_some_and(|root| {
                        foothold::walkable_avoiding(t, root, 46..=46, false, |p| {
                            p == master_key::BLUE
                                || ARCHES
                                    .iter()
                                    .enumerate()
                                    .any(|(i, &s)| p == s && m & (1 << i) == 0)
                        })
                        .contains(&goal)
                    })
            })
            .map(Mask)
    }
}
pub(super) fn validate_layout(f: &Floor) -> Result<()> {
    ensure!(
        ARCHES[..5]
            .iter()
            .all(|p| f.get(p.at) == Some(&Tile::Door(DoorColor::Yellow)))
            && matches!(f.get(wizard::WARD_HIGH.at),Some(Tile::Enemy(e)) if e.id==27)
            && [[8, 4], [7, 3]]
                .into_iter()
                .all(|p| f.get(p.into()) == Some(&Tile::Wall)),
        "invalid F46 passage mouths or stationary High"
    );
    Ok(())
}
/// Only the added hand-payment and reverse approaches change later play.
pub(in crate::game) fn permits_payment(
    t: &Tower,
    hero: Location,
    door: Location,
    r: TurnRules,
) -> bool {
    let added_approach = door == CONNECTOR || door == wizard::WARD_GATE && hero == site(7, 5);
    !added_approach || !r.no_clip && !r.invulnerable && t.ordinary_berths(door).any(|p| p == hero)
}
pub(in crate::game) fn affects(t: &Tower, s: Location, removed: Option<TilePos>) -> bool {
    if s.floor != 46 {
        return false;
    }
    let f = t.floor(46);
    // Without the top east Yellow the newly reachable corridor returns only via
    // the northwest room. Its pinned (therefore stationary) High can still cast.
    let southern_aisle = s.at.row < 7 || s.at.row == 7 && s.at.col >= 3;
    let northwest_return = southern_aisle
        && f.get(UPPER_EAST.at).is_some()
        && f.get(wizard::north_room::SOUTH.at).is_none();
    northwest_return
        || (s == CONNECTOR
            || wizard::ward_alcove(s)
            || wizard::symmetry_room(s)
            || master_key::inside(s)
            || matches!((s.at.col, s.at.row), (9..=10, 0..=5)))
            && (f.get(CONNECTOR.at).is_none() || removed == Some(CONNECTOR.at))
}
/// A re-entry into F46 or an onward move to F47–49 inherits the same
/// F46 return. A shield cancels damage, never a missing physical walk.
pub(in crate::game) fn affected_return(
    t: &Tower,
    to: Location,
    removed: Option<TilePos>,
) -> Option<(Location, Option<TilePos>)> {
    if affects(t, to, removed) {
        Some((to, removed))
    } else if (47..=49).contains(&to.floor) && affects(t, RETURN, None) {
        Some((RETURN, None))
    } else {
        None
    }
}
pub(in crate::game) fn cost(t: &Tower, here: Location, removed: Option<TilePos>) -> Option<i32> {
    let f = t.floor(46);
    let exit = t.early_landing(45, 46)?;
    wizard::ground_exit_cost(
        here.at,
        |p| (Some(p) != removed).then(|| f.get(p).copied()).flatten(),
        |p| p == exit.at,
        false,
    )
}

/// Reclose claimed contacts and admit each from a real, already reachable
/// berth. Neither an empty future door, claimed potion nor final hero seeds
/// the first payment. A remote opening is certified separately by restore_use.
pub(super) fn restore(
    t: &Tower,
    use_key: Option<&master_key::Use>,
    hero: Location,
    taken: impl Fn(Location) -> bool,
) -> Result<()> {
    let sites = [
        wizard::WARD_GATE,
        wizard::SYMMETRY_GATE,
        CONNECTOR,
        wizard::WARD_HIGH,
        wizard::WARD_POTION,
        crate::game::notepad::Elder::Symmetry.site(),
    ];
    let claimed = sites.map(taken);
    let local_hero = hero == CONNECTOR || wizard::ward_alcove(hero) || wizard::symmetry_room(hero);
    if !local_hero && !claimed.contains(&true) {
        return Ok(());
    }
    let root = t
        .early_landing(45, 46)
        .ok_or_else(|| anyhow::anyhow!("missing F45 entrance to F46"))?;
    let mut pending = claimed;
    if use_key.is_some_and(|u| u.opened(CONNECTOR)) {
        pending[2] = false;
    }
    loop {
        let cells = foothold::walkable_avoiding(t, root, 46..=46, false, |p| {
            sites
                .iter()
                .zip(pending)
                .any(|(&gate, hold)| hold && p == gate)
        });
        let mut advanced = false;
        for (p, hold) in sites.into_iter().zip(&mut pending) {
            if *hold
                && DIRS.into_iter().any(|d| {
                    cells.contains(&Location {
                        at: p.at.step(d),
                        ..p
                    })
                })
            {
                *hold = false;
                advanced = true;
            }
        }
        if !advanced {
            ensure!(
                !pending.contains(&true) && (!local_hero || cells.contains(&hero)),
                "F46 passage lacks a grounded earlier approach"
            );
            break;
        }
    }
    Ok(())
}
