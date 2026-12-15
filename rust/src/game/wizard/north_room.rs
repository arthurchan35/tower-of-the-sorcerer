//! F46's restored northwest room has one entrance from the Golden Jar hallway.
//! Its High has two physical positions; the floor, not a second actor, owns it.
use super::{Direction, Floor, Location, PlayerStats, Shield, Tile, TilePos, Tower};
use crate::game::{ActionResult, DoorColor, TurnRules, jar};
use anyhow::{Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{cmp::Reverse, collections::BinaryHeap};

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
const DIRS: [Direction; 4] = [
    Direction::Left,
    Direction::Right,
    Direction::Up,
    Direction::Down,
];

pub(in crate::game) fn inside(s: Location) -> bool {
    s == GATE || (s.floor == GATE.floor && matches!((s.at.col, s.at.row), (0..=1, 7..=10)))
}

pub(in crate::game) fn rooted(t: &Tower) -> bool {
    t.floor(GATE.floor).get(jar::GOLDEN_GATE.at).is_none()
        && t.ordinary_berths(GATE).any(|p| p == BERTH)
}

/// Nothing is serialized for the original, still-anchored caster.
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(in crate::game) enum High {
    Pinned,
    Defeated,
}

pub(in crate::game) fn capture(f: &Floor) -> Result<Option<High>> {
    match (f.get(ANCHOR.at), f.get(PIN.at)) {
        (Some(Tile::Enemy(e)), None) if e.id == super::high::ID => Ok(None),
        (None, Some(Tile::Enemy(e))) if e.id == super::high::ID => Ok(Some(High::Pinned)),
        (None, None) => Ok(Some(High::Defeated)),
        _ => bail!("invalid F46 northwest High position"),
    }
}

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    ensure!(
        capture(floor)?.is_none(),
        "invalid pristine F46 northwest High"
    );
    ensure!(
        floor.get(jar::GOLDEN_GATE.at) == Some(&Tile::Door(DoorColor::Blue))
            && floor.get(GATE.at) == Some(&Tile::Door(DoorColor::Yellow))
            && matches!(floor.get(APPRENTICE.at), Some(Tile::Enemy(e)) if e.id == 26),
        "invalid F46 northwest Blue root, Yellow gate or Apprentice"
    );
    Ok(())
}

fn shifted(f: &Floor, to: Location) -> Option<Tile> {
    match f.get(ANCHOR.at) {
        Some(&body @ Tile::Enemy(e))
            if to == GATE && e.id == super::high::ID && f.get(PIN.at).is_none() =>
        {
            Some(body)
        }
        _ => None,
    }
}

/// Called only *after* an admitted, physical arrival actually lost HP.
pub(in crate::game) fn flee(t: &mut Tower, to: Location) -> Option<[Location; 2]> {
    if to != GATE {
        return None;
    }
    let body = shifted(t.floor(to.floor), to)?;
    t.clear(ANCHOR);
    t.set(PIN, body);
    Some([ANCHOR, PIN])
}

/// Shortest already-clear walk to BERTH, excluding the square we are on.
/// The overlay removes only what THIS action clears; a possible first retreat
/// relocates the real caster before pricing the return walk.
fn return_cost(
    f: &Floor,
    from: TilePos,
    removed: Option<TilePos>,
    moved: Option<Tile>,
    immune: bool,
) -> Option<i32> {
    let tile = |p| {
        if Some(p) == removed || moved.is_some() && p == ANCHOR.at {
            None
        } else if moved.is_some() && p == PIN.at {
            moved
        } else {
            f.get(p).copied()
        }
    };
    let ground = |p| (inside(Location { at: p, ..GATE }) || p == BERTH.at) && tile(p).is_none();
    if !ground(from) {
        return None;
    }
    let mut best = [[i32::MAX; 4]; 4]; // x=0..3, y=7..10
    let mut queue = BinaryHeap::from([Reverse((0, from))]);
    best[from.col as usize][(from.row - 7) as usize] = 0;
    while let Some(Reverse((cost, at))) = queue.pop() {
        if at == BERTH.at {
            return Some(cost);
        }
        if cost != best[at.col as usize][(at.row - 7) as usize] {
            continue;
        }
        for next in DIRS.map(|d| at.step(d)).into_iter().filter(|&p| ground(p)) {
            let price = cost
                + if immune {
                    0
                } else {
                    super::pulse_with(next, tile)
                };
            let saved = &mut best[next.col as usize][(next.row - 7) as usize];
            if price < *saved {
                *saved = price;
                queue.push(Reverse((price, next)));
            }
        }
    }
    None
}

pub(in crate::game) fn may_step(t: &Tower, from: Location, to: Location, rules: TurnRules) -> bool {
    if rules.no_clip || rules.invulnerable || !rooted(t) {
        return false;
    }
    let f = t.floor(GATE.floor);
    if from == BERTH {
        return to == GATE;
    }
    from.floor == GATE.floor
        && inside(from)
        && f.get(GATE.at).is_none()
        && return_cost(f, from.at, None, None, true).is_some()
}

pub(in crate::game) fn admit(
    t: &Tower,
    to: Location,
    stats: &PlayerStats,
    loss: i32,
    removed: Option<TilePos>,
) -> Result<i32, ActionResult> {
    let f = t.floor(GATE.floor);
    let immune = stats.shield == Some(Shield::SacredShield);
    let hit = if immune {
        0
    } else {
        super::pulse(f, to.at, removed)
    };
    let moved = if hit > 0 { shifted(f, to) } else { None };
    let cost = return_cost(f, to.at, removed, moved, immune).ok_or(ActionResult::Bumped)?;
    let hp_needed = 1 + hit + loss + cost - stats.health;
    if hp_needed > 0 {
        Err(ActionResult::WizardRefused { hp_needed })
    } else {
        Ok(hit)
    }
}

pub(in crate::game) fn can_retreat(t: &Tower, here: Location, stats: &PlayerStats) -> bool {
    let immune = stats.shield == Some(Shield::SacredShield);
    return_cost(t.floor(GATE.floor), here.at, None, None, immune).is_some_and(|n| stats.health > n)
}

pub(in crate::game) fn restore(
    t: &mut Tower,
    high: Option<High>,
    paid: bool,
    claims: [bool; 3],
    hero: Location,
    stats: &PlayerStats,
) -> Result<()> {
    ensure!(
        paid && rooted(t),
        "F46 northwest room without its rooted Blue and Yellow"
    );
    t.clear(GATE);
    let enemy = match t.floor(GATE.floor).get(ANCHOR.at) {
        Some(&Tile::Enemy(e)) if e.id == super::high::ID => e,
        _ => bail!("missing original F46 northwest High"),
    };
    match high {
        Some(High::Pinned) => {
            t.clear(ANCHOR);
            t.set(PIN, Tile::Enemy(enemy));
        }
        Some(High::Defeated) => {
            ensure!(
                stats.attack > enemy.stats.defense,
                "undamageable F46 northwest High"
            );
            t.clear(ANCHOR);
        }
        None => ensure!(
            hero != GATE || stats.shield == Some(Shield::SacredShield),
            "unshielded F46 entry cannot leave the High anchored"
        ),
    }
    // Replay actual adjacent contacts, never use a saved pose, unclaimed
    // pickup or later stair to prove its own action. The local frontier only grows.
    let mut pending = claims;
    let sites = [APPRENTICE, POTION, GEM];
    while pending.contains(&true) {
        let mut advanced = false;
        for (wanted, site) in pending.iter_mut().zip(sites) {
            if !*wanted {
                continue;
            }
            let f = t.floor(GATE.floor);
            if !DIRS
                .into_iter()
                .any(|d| return_cost(f, site.at.step(d), None, None, true).is_some())
            {
                continue;
            }
            if let Some(Tile::Enemy(e)) = f.get(site.at) {
                ensure!(
                    stats.attack > e.stats.defense,
                    "undamageable F46 northwest Apprentice"
                );
            }
            t.clear(site);
            *wanted = false;
            advanced = true;
        }
        ensure!(advanced, "F46 northwest claim behind an occupied approach");
    }
    ensure!(
        !inside(hero) || can_retreat(t, hero, stats),
        "unsafe or unreachable F46 northwest pose"
    );
    Ok(())
}
