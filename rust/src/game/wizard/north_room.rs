//! F46's two ordinary Yellow thresholds share a bounded northwest play area.
//! A fresh arrival may move the High. Its floor cell is the sole live body.
mod history;
use super::{Direction, Floor, Location, PlayerStats, Shield, Tile, TilePos, Tower};
use crate::game::{ActionResult, DoorColor, TurnRules, jar};
use anyhow::{Result, bail, ensure};
pub(in crate::game) use history::restore;
use serde::{Deserialize, Serialize};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: super::EAST_AISLE,
        at: TilePos { col: x, row: y },
    }
}
pub(in crate::game) const BERTH: Location = site(3, 10);
pub(in crate::game) const GATE: Location = site(2, 10);
pub(in crate::game) const ANCHOR: Location = site(1, 10);
pub(in crate::game) const PIN: Location = site(0, 10);
pub(in crate::game) const POTION: Location = site(0, 9);
pub(in crate::game) const GEM: Location = site(0, 8);
pub(in crate::game) const APPRENTICE: Location = site(1, 7);
pub(in crate::game) const SOUTH: Location = site(2, 7);
pub(in crate::game) const SOUTH_BERTH: Location = site(3, 7);
pub(in crate::game) const ROLES: [Location; 5] = [GATE, SOUTH, APPRENTICE, POTION, GEM];
const RAIL: [Location; 5] = [PIN, ANCHOR, GATE, BERTH, site(4, 10)];
const DIRS: [Direction; 4] = [
    Direction::Left,
    Direction::Right,
    Direction::Up,
    Direction::Down,
];

pub(in crate::game) fn mouth(s: Location) -> bool {
    s == GATE || s == SOUTH
}
pub(in crate::game) fn inside(s: Location) -> bool {
    mouth(s) || (s.floor == GATE.floor && matches!((s.at.col, s.at.row), (0..=1, 7..=10)))
}
pub(in crate::game) fn rail(s: Location) -> bool {
    RAIL.contains(&s)
}
/// A settled north crossing requires its independently open Blue and Upper
/// Yellow. The west pin cannot move again; a defeated High cannot return.
pub(in crate::game) fn settled_north(f: &Floor) -> bool {
    f.get(jar::GOLDEN_GATE.at).is_none()
        && f.get(GATE.at).is_none()
        && matches!(capture(f), Ok(Some(High::Pinned | High::Defeated)))
}
pub(in crate::game) fn east_body(t: &Tower, s: Location) -> bool {
    RAIL[2..].contains(&s) && is_high(t.floor(s.floor).get(s.at).copied())
}
/// Pre-South historical overlay only. A west-pinned High cannot move east.
pub(in crate::game) fn return_east_to_anchor(t: &mut Tower) -> Option<(Location, Tile)> {
    let (at, body) = body(t.floor(46))?;
    let p = Location { at, ..ANCHOR };
    if !RAIL[2..].contains(&p) {
        return None;
    }
    t.clear(p);
    t.set(ANCHOR, body);
    Some((p, body))
}
pub(in crate::game) fn protects(t: &Tower, s: Location) -> bool {
    inside(s) || (rail(s) && t.floor(46).get(SOUTH.at).is_none())
}
pub(in crate::game) fn affected(t: &Tower, s: Location) -> bool {
    inside(s) || (jar::golden_pocket(s) && t.floor(46).get(SOUTH.at).is_none())
}
fn is_high(tile: Option<Tile>) -> bool {
    matches!(tile, Some(Tile::Enemy(e)) if e.id==super::high::ID)
}
fn body(f: &Floor) -> Option<(TilePos, Tile)> {
    RAIL.into_iter().find_map(|p| {
        f.get(p.at)
            .copied()
            .filter(|t| is_high(Some(*t)))
            .map(|tile| (p.at, tile))
    })
}

/// The two old receipts have unchanged wire representations. No body receipt
/// means the original anchor; an east pose can only lie on the three real berths.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum High {
    Pinned,
    OnGate,
    EastBerth,
    AtJar,
    Defeated,
}
impl High {
    pub(in crate::game) fn east(self) -> bool {
        matches!(self, Self::OnGate | Self::EastBerth | Self::AtJar)
    }
    fn at(self) -> Option<TilePos> {
        match self {
            Self::Pinned => Some(PIN.at),
            Self::OnGate => Some(GATE.at),
            Self::EastBerth => Some(BERTH.at),
            Self::AtJar => Some(RAIL[4].at),
            Self::Defeated => None,
        }
    }
}
pub(in crate::game) fn capture(f: &Floor) -> Result<Option<High>> {
    ensure!(
        RAIL.iter().all(|p| f.get(p.at).is_none()
            || is_high(f.get(p.at).copied())
            || *p == GATE && f.get(p.at) == Some(&Tile::Door(DoorColor::Yellow))),
        "invalid F46 northwest High rail occupant"
    );
    let mut occupants = RAIL.iter().filter(|p| is_high(f.get(p.at).copied()));
    let v = match occupants.next().map(|p| p.at.col) {
        Some(0) => Some(High::Pinned),
        Some(1) => None,
        Some(2) => Some(High::OnGate),
        Some(3) => Some(High::EastBerth),
        Some(4) => Some(High::AtJar),
        None => Some(High::Defeated),
        _ => unreachable!(),
    };
    ensure!(occupants.next().is_none(), "duplicate F46 northwest High");
    Ok(v)
}
pub(super) fn validate_layout(f: &Floor) -> Result<()> {
    ensure!(
        f.get(jar::GOLDEN_GATE.at) == Some(&Tile::Door(DoorColor::Blue))
            && [GATE, SOUTH]
                .into_iter()
                .all(|s| f.get(s.at) == Some(&Tile::Door(DoorColor::Yellow)))
            && matches!(f.get(APPRENTICE.at),Some(Tile::Enemy(e)) if e.id==26)
            && matches!(
                f.get(site(5, 10).at),
                Some(Tile::Story(crate::game::story::StoryBeat::GoldenJarOffer))
            ),
        "invalid F46 northwest Blue root, Yellow gate or Apprentice"
    );
    ensure!(
        capture(f)?.is_none()
            && f.get(PIN.at).is_none()
            && f.get(BERTH.at).is_none()
            && f.get(RAIL[4].at).is_none(),
        "invalid pristine F46 northwest High"
    );
    Ok(())
}

fn following(
    pos: Option<TilePos>,
    hero: TilePos,
    immune: bool,
    ground: impl Fn(TilePos) -> bool,
) -> Option<TilePos> {
    super::after_high_arrival(pos, hero, immune, |p| {
        RAIL.iter().any(|s| s.at == p) && ground(p)
    })
}
pub(in crate::game) fn flee(t: &mut Tower, to: Location) -> Option<[Location; 2]> {
    if to.floor != 46 || to.at.row < 9 {
        return None;
    }
    let f = t.floor(46);
    let (old, tile) = body(f)?;
    let dest = following(Some(old), to.at, false, |p| f.get(p).is_none())?;
    if dest == old {
        return None;
    }
    let moves = [Location { at: old, ..to }, Location { at: dest, ..to }];
    t.clear(moves[0]);
    t.set(moves[1], tile);
    Some(moves)
}

/// Restrict the search to the upper aisle: every physical way out of the
/// northwest room reaches the real lower-floor landing before leaving it.
fn domain(p: TilePos) -> bool {
    p.in_bounds() && p.row >= 7
}

/// Read ordinary floor data under the *one* projected wizard and this turn's
/// consumed target. In particular, underneath a moved High at x2 is paid ground.
struct Walk<'a> {
    floor: &'a Floor,
    original: Option<(TilePos, Tile)>,
    removed: Option<TilePos>,
    immune: bool,
}
impl<'a> Walk<'a> {
    fn new(f: &'a Floor, removed: Option<TilePos>, immune: bool) -> Self {
        Self {
            floor: f,
            original: body(f),
            removed,
            immune,
        }
    }
    fn initial(&self) -> Option<TilePos> {
        self.original
            .map(|p| p.0)
            .filter(|p| Some(*p) != self.removed)
    }
    fn tile(&self, p: TilePos, body: Option<TilePos>) -> Option<Tile> {
        if Some(p) == body {
            self.original.map(|p| p.1)
        } else if self.removed == Some(p) || self.original.is_some_and(|(s, _)| s == p) {
            None
        } else {
            self.floor.get(p).copied()
        }
    }
    fn arrive(&self, hero: TilePos, body: Option<TilePos>) -> (i32, Option<TilePos>) {
        let tile = |p| self.tile(p, body);
        let dmg = if self.immune {
            0
        } else {
            super::pulse_with(hero, tile)
        };
        (
            dmg,
            following(body, hero, self.immune, |p| tile(p).is_none()),
        )
    }
    fn retreat(&self, from: TilePos, body: Option<TilePos>, exit: TilePos) -> Option<i32> {
        if !domain(from) || self.tile(from, body).is_some() {
            return None;
        }
        let mut q = BinaryHeap::from([Reverse((0, from, body))]);
        let mut best = HashMap::from([((from, body), 0)]);
        while let Some(Reverse((cost, at, b))) = q.pop() {
            if at == exit {
                return Some(cost);
            }
            if best[&(at, b)] != cost {
                continue;
            }
            for to in DIRS.map(|d| at.step(d)) {
                if !domain(to) || self.tile(to, b).is_some() {
                    continue;
                }
                let (hit, next) = self.arrive(to, b);
                let n = cost + hit;
                let prev = best.entry((to, next)).or_insert(i32::MAX);
                if n < *prev {
                    *prev = n;
                    q.push(Reverse((n, to, next)))
                }
            }
        }
        None
    }
}
pub(in crate::game) fn may_step(
    t: &Tower,
    from: Location,
    stats: &PlayerStats,
    r: TurnRules,
) -> bool {
    if r.invulnerable || r.no_clip || from.floor != 46 {
        return false;
    }
    let Some(exit) = t.early_landing(45, 46) else {
        return false;
    };
    let walk = Walk::new(
        t.floor(46),
        None,
        stats.shield == Some(Shield::SacredShield),
    );
    walk.retreat(from.at, walk.initial(), exit.at).is_some()
}

pub(in crate::game) fn admit(
    t: &Tower,
    to: Location,
    stats: &PlayerStats,
    loss: i32,
    removed: Option<TilePos>,
) -> Result<i32, ActionResult> {
    let Some(exit) = t.early_landing(45, 46) else {
        return Err(ActionResult::Bumped);
    };
    let walk = Walk::new(
        t.floor(46),
        removed,
        stats.shield == Some(Shield::SacredShield),
    );
    let (hit, b) = walk.arrive(to.at, walk.initial());
    let cost = walk
        .retreat(to.at, b, exit.at)
        .ok_or(ActionResult::Bumped)?;
    let hp_needed = 1 + hit + loss + cost - stats.health;
    if hp_needed > 0 {
        Err(ActionResult::WizardRefused { hp_needed })
    } else {
        Ok(hit)
    }
}
pub(in crate::game) fn can_retreat(t: &Tower, here: Location, stats: &PlayerStats) -> bool {
    let Some(exit) = t.early_landing(45, 46) else {
        return false;
    };
    let walk = Walk::new(
        t.floor(46),
        None,
        stats.shield == Some(Shield::SacredShield),
    );
    walk.retreat(here.at, walk.initial(), exit.at)
        .is_some_and(|cost| stats.health > cost)
}
