//! The original west High backs one tile directly away from a cardinal arrival.
//! Its two berths are real floor; the surrounding masonry, not a pinned flag,
//! stops all further retreats. Only its sparse board displacement is persisted.
use super::{Location, Tower, foothold};
use crate::game::{Direction, Floor, Tile, TilePos, TurnRules, wizard::high::ID};
use anyhow::{Context, Result, ensure};

const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: 43,
        at: TilePos { col: x, row: y },
    }
}
pub(in crate::game) const GATE: Location = site(2, 8);
pub(super) const NORTH: Location = site(3, 8);
pub(super) const ANCHOR: Location = site(3, 7);
pub(super) const SOUTH: Location = site(3, 6);
pub(super) const WEST: Location = site(1, 8);
const LOWER: Location = site(2, 6);
const RAIL: [Location; 3] = [NORTH, ANCHOR, SOUTH];

pub(super) fn new_ground(s: Location) -> bool {
    [GATE, ANCHOR, NORTH].contains(&s)
}

pub(in crate::game) fn rail(s: Location) -> bool {
    RAIL.contains(&s)
}

pub(in crate::game) fn guarded(t: &Tower, s: Location) -> bool {
    s.floor == 43
        && (s == GATE
            || rail(s)
            || (s == LOWER || foothold::f43_center_cache(s))
                && matches!(t.floor(43).get(SOUTH.at), Some(Tile::Enemy(e)) if e.id == ID))
}

#[derive(Clone, Copy)]
pub(in crate::game) struct Shift {
    pub from: Location,
    pub to: Location,
    pub body: Tile,
}
/// Use actual occupied cells and the same turn projection for pricing and play.
pub(in crate::game) fn shift(t: &Tower, arrival: Location) -> Option<Shift> {
    if arrival.floor != 43 {
        return None;
    }
    let f = t.floor(43);
    for d in [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ] {
        let from = Location {
            at: arrival.at.step(d),
            ..arrival
        };
        if !rail(from) {
            continue;
        }
        if let Some(&body @ Tile::Enemy(e)) = f.get(from.at) {
            let to = Location {
                at: from.at.step(d),
                ..from
            };
            if e.id == ID && to.at.in_bounds() && f.get(to.at).is_none() {
                return Some(Shift { from, to, body });
            }
        }
    }
    None
}

pub(in crate::game) fn flee(t: &mut Tower, arrival: Location) -> Option<[Location; 2]> {
    let movement = shift(t, arrival)?;
    t.clear(movement.from);
    t.set(movement.to, movement.body);
    Some([movement.from, movement.to])
}

pub(in crate::game) fn backed(
    t: &Tower,
    from: Location,
    target: Location,
    rules: TurnRules,
) -> bool {
    !rules.no_clip && !rules.invulnerable && t.ordinary_berths(target).any(|p| p == from)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Anchor,
    North,
    South,
    Defeated,
}

impl Phase {
    pub(super) fn decode(departed: bool, north: bool, south: bool) -> Result<Self> {
        Ok(match (departed, north, south) {
            (false, false, false) => Self::Anchor,
            (true, true, false) => Self::North,
            (true, false, true) => Self::South,
            (true, false, false) => Self::Defeated,
            _ => anyhow::bail!("duplicate or ungrounded F43 west High"),
        })
    }

    /// Both the original gate and anchor are still solid here. Any older
    /// center/rim connection in this board already had a payer without them.
    pub(super) fn restore(self, t: &mut Tower, paid: bool, attack: i32) -> Result<()> {
        if !paid && self == Self::Anchor {
            return Ok(());
        }
        let origin = t.early_landing(42, 43).context("missing F42 landing")?;
        let reached =
            foothold::walkable_avoiding(t, origin, 43..=43, false, |p| p == GATE || p == ANCHOR);
        let north = paid && reached.contains(&WEST);
        let south = reached.contains(&LOWER);
        ensure!(!paid || north, "unrooted F43 west Yellow");
        let enemy = match t.floor(43).get(ANCHOR.at) {
            Some(&Tile::Enemy(e)) if e.id == ID => e,
            _ => anyhow::bail!("missing original F43 west High"),
        };
        let valid = match self {
            Self::Anchor => true,
            Self::South => north,
            Self::North => south,
            Self::Defeated => (north || south) && attack > enemy.stats.defense,
        };
        ensure!(
            valid,
            "F43 west High without its pre-contact approach or damage"
        );
        if paid {
            t.clear(GATE);
        }
        if self != Self::Anchor {
            t.clear(ANCHOR);
        }
        if matches!(self, Self::North | Self::South) {
            t.set(
                if self == Self::North { NORTH } else { SOUTH },
                Tile::Enemy(enemy),
            );
        }
        Ok(())
    }
}

pub(super) fn validate(f: &Floor) -> Result<()> {
    ensure!(
        [NORTH, SOUTH, LOWER, WEST]
            .iter()
            .all(|s| f.get(s.at).is_none())
            && [[3, 5], [3, 9], [4, 6], [4, 7], [4, 8], [2, 7]]
                .into_iter()
                .all(|p| f.get(p.into()) == Some(&Tile::Wall)),
        "invalid F43 west High rail or masonry"
    );
    Ok(())
}
