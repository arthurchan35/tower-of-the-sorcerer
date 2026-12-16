//! Structural proof of a room snapshot, not a second source of live state.
//! Replay only the five reported room contacts, its actual Blue access, and the one original High.
use super::*;
use std::collections::{HashSet, VecDeque};

const BLUE_BIT: u8 = 1 << ROLES.len();

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Visit {
    hero: TilePos,
    high: Option<TilePos>,
    cleared: u8,
    immune: bool,
}
struct History<'a> {
    floor: &'a Floor,
    body: Tile,
    allowed: u8,
    desired: Option<TilePos>,
    player: Option<TilePos>,
    stats: &'a PlayerStats,
}
impl History<'_> {
    fn tile(&self, v: Visit, p: TilePos) -> Option<Tile> {
        if v.high == Some(p) {
            return Some(self.body);
        }
        if p == jar::GOLDEN_GATE.at {
            return (v.cleared & BLUE_BIT == 0).then_some(Tile::Door(DoorColor::Blue));
        }
        if p == ANCHOR.at
            || ROLES
                .iter()
                .enumerate()
                .any(|(i, s)| s.at == p && v.cleared & (1 << i) != 0)
        {
            return None;
        }
        self.floor.get(p).copied()
    }
    fn step(&self, mut v: Visit, to: TilePos) -> Option<Visit> {
        if !domain(to) {
            return None;
        }
        let role = ROLES.iter().position(|p| p.at == to);
        match self.tile(v, to) {
            None => {}
            Some(Tile::Enemy(e)) if v.high == Some(to) => {
                if self.desired.is_some() || self.stats.attack <= e.stats.defense {
                    return None;
                }
                v.high = None;
            }
            Some(Tile::Door(DoorColor::Blue))
                if to == jar::GOLDEN_GATE.at && self.allowed & BLUE_BIT != 0 =>
            {
                v.cleared |= BLUE_BIT;
            }
            Some(tile) => {
                let i = role?;
                if self.allowed & (1 << i) == 0 {
                    return None;
                }
                match tile {
                    Tile::Door(DoorColor::Yellow) => {
                        v.cleared |= 1 << i;
                        return Some(v);
                    } // pay and stay
                    Tile::Enemy(e) if self.stats.attack > e.stats.defense => {}
                    Tile::Item(_) => {}
                    _ => return None,
                }
                v.cleared |= 1 << i;
            }
        }
        v.hero = to;
        v.high = following(v.high, to, v.immune, |p| self.tile(v, p).is_none());
        Some(v)
    }
    fn possible(&self, exit: TilePos, remote_south: bool) -> bool {
        let start = Visit {
            hero: exit,
            high: Some(ANCHOR.at),
            cleared: if remote_south { 2 } else { 0 },
            immune: false,
        };
        let mut seen = HashSet::from([start]);
        let mut q = VecDeque::from([start]);
        while let Some(v) = q.pop_front() {
            if v.cleared == self.allowed
                && v.high == self.desired
                && self.player.is_none_or(|p| p == v.hero)
            {
                return true;
            }
            let mut push = |next| {
                if seen.insert(next) {
                    q.push_back(next)
                }
            };
            if !v.immune && self.stats.shield == Some(Shield::SacredShield) && v.hero == exit {
                push(Visit { immune: true, ..v });
            }
            for to in DIRS.map(|d| v.hero.step(d)) {
                if let Some(next) = self.step(v, to) {
                    push(next);
                }
            }
        }
        false
    }
}

pub(in crate::game) fn restore(
    t: &mut Tower,
    high: Option<High>,
    claimed: [bool; 5],
    remote_south: bool,
    hero: Location,
    stats: &PlayerStats,
) -> Result<()> {
    let f = t.floor(46);
    let Some(&tile @ Tile::Enemy(_)) = f.get(ANCHOR.at) else {
        bail!("missing original F46 northwest High")
    };
    let dest = high.map_or(Some(ANCHOR.at), High::at);
    let actual_hero = (inside(hero) || jar::golden_pocket(hero)).then_some(hero.at);
    let allowed = claimed
        .iter()
        .enumerate()
        .fold(0, |m, (i, c)| m | (u8::from(*c) << i));
    let witness = History {
        floor: f,
        body: tile,
        allowed: allowed
            | if f.get(jar::GOLDEN_GATE.at).is_none() {
                BLUE_BIT
            } else {
                0
            },
        desired: dest,
        player: actual_hero,
        stats,
    };
    let exit = t
        .early_landing(45, 46)
        .ok_or_else(|| anyhow::anyhow!("missing original F46 entrance"))?;
    ensure!(!remote_south || claimed[1], "missing remote south opening");
    ensure!(
        witness.possible(exit.at, remote_south),
        "F46 northwest contacts or High are not reachable from their original entrances"
    );
    for (p, taken) in ROLES.into_iter().zip(claimed) {
        if taken {
            t.clear(p)
        }
    }
    t.clear(ANCHOR);
    if let Some(at) = dest {
        t.set(Location { at, ..ANCHOR }, tile)
    }
    ensure!(
        actual_hero.is_none() || can_retreat(t, hero, stats),
        "unsafe F46 northwest return"
    );
    Ok(())
}
