//! F47's three Master4 actors share one physical transition. Their identities
//! are disjoint in the authored masonry; the board, never a sprite, owns them.
mod history;
use super::{Location, Tower, f46_passage, f47_treasury};
use crate::game::{
    ActionResult, Direction, DoorColor, Floor, PlayerStats, Shield, Tile, TilePos, TurnRules,
    wizard::{self, high},
};
use anyhow::{Result, ensure};
pub(super) use history::Goal;
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};
pub(in crate::game) const fn site(x: i32, y: i32) -> Location {
    Location {
        floor: 47,
        at: TilePos { col: x, row: y },
    }
}
pub(in crate::game) const WEST_Y: Location = site(2, 0);
pub(in crate::game) const WEST: Location = site(0, 2);
pub(in crate::game) const SLIME: Location = site(8, 8);
pub(in crate::game) const ENTRY: Location = site(9, 0);
pub(in crate::game) const PRIMARY: Location = site(0, 9);
pub(in crate::game) const ALT: Location = site(1, 10);
pub(in crate::game) const FOOT: Location = site(0, 10);
/// Only displaced outer bodies require additional coordinates. The original
/// east pin keeps its old two-cell representation for previous save eras.
#[derive(Debug, Default, Copy, Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Poses {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub west: Option<TilePos>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub east: Option<TilePos>,
}
impl Poses {
    pub(super) fn read(t: &Tower) -> Self {
        let b = Bodies::read(t.floor(47)).0;
        Self {
            west: b[0].filter(|&p| p != WEST.at),
            east: b[2].filter(|&p| p != high::ANCHOR.at && p != high::PIN.at),
        }
    }
    pub(super) fn empty(&self) -> bool {
        self.west.is_none() && self.east.is_none()
    }
    pub(super) fn overlays(&self, s: Location) -> bool {
        s.floor == 47 && [self.east, self.west].contains(&Some(s.at))
    }
    pub(super) fn validate(&self) -> bool {
        self.west
            .is_none_or(|p| p.col == 0 && (0..10).contains(&p.row) && p != WEST.at)
            && self.east.is_none_or(|p| {
                p != high::ANCHOR.at
                    && p != high::PIN.at
                    && (p.col == 7 && (5..10).contains(&p.row)
                        || p.row == 10 && (1..=10).contains(&p.col))
            })
    }
    pub(super) fn place(&self, t: &mut Tower, base: &Tower) -> Result<()> {
        for (p, orig) in [(self.west, WEST), (self.east, high::ANCHOR)] {
            if let Some(at) = p {
                ensure!(
                    t.floor(47).get(orig.at).is_none() && t.floor(47).get(at).is_none(),
                    "F47 body overlaps occupied ground or its original identity"
                );
                t.set(
                    Location { at, ..orig },
                    *base.floor(47).get(orig.at).expect("validated High"),
                );
            }
        }
        Ok(())
    }
}
pub(in crate::game) fn underlay_empty(t: &Tower, s: Location) -> bool {
    t.floor(s.floor).get(s.at).is_none()
        || (s.floor == 47 && Bodies::read(t.floor(47)).has(s.at) && !Bodies::ANCHORS.contains(&s))
}
pub(in crate::game) const SOUTH_Y: Location = site(6, 0);
pub(in crate::game) fn validate(f: &Floor) -> Result<()> {
    ensure!(
        f.get(WEST_Y.at) == Some(&Tile::Door(DoorColor::Yellow))
            && matches!(f.get(WEST.at),Some(Tile::Enemy(e)) if e.id==high::ID)
            && matches!(f.get(SLIME.at),Some(Tile::Enemy(e)) if e.id==28)
            && f.get(PRIMARY.at).is_none()
            && f.get(ALT.at).is_none()
            && f.get(FOOT.at) == Some(&Tile::Stairs(crate::game::Stair::Up)),
        "invalid F47 bidirectional passage"
    );
    Ok(())
}
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub(in crate::game) struct Bodies(pub [Option<TilePos>; 3]);
impl Bodies {
    pub const ANCHORS: [Location; 3] = [WEST, f47_treasury::HIGH, high::ANCHOR];
    pub fn read(f: &Floor) -> Self {
        let mut bodies = [None; 3];
        for (p, t) in f.iter() {
            if matches!(t,Tile::Enemy(e) if e.id==high::ID) {
                let i = if p.col == 0 {
                    0
                } else if f47_treasury::rail(Location { at: p, ..ENTRY }) {
                    1
                } else {
                    2
                };
                bodies[i] = Some(p);
            }
        }
        Self(bodies)
    }
    pub fn has(self, p: TilePos) -> bool {
        self.0.contains(&Some(p))
    }
    fn remove(&mut self, p: Option<TilePos>) {
        for q in &mut self.0 {
            if *q == p {
                *q = None
            }
        }
    }
    pub fn advance(self, hero: TilePos, immune: bool, ground: impl Fn(TilePos) -> bool) -> Self {
        Self(
            self.0.map(|b| {
                wizard::after_high_arrival(b, hero, immune, |q| !self.has(q) && ground(q))
            }),
        )
    }
}
// A board view separates actors from the ordinary square beneath them. When a
// displaced body stands on a former gate/item, contact already cleared it.
struct Board<'a> {
    f: &'a Floor,
    initial: Bodies,
    removed: Option<TilePos>,
}
impl<'a> Board<'a> {
    fn new(f: &'a Floor, removed: Option<TilePos>) -> Self {
        Self {
            f,
            initial: Bodies::read(f),
            removed,
        }
    }
    fn ground_tile(&self, p: TilePos) -> Option<&Tile> {
        if !p.in_bounds() {
            return Some(&Tile::Wall);
        }
        if self.initial.has(p) || self.removed == Some(p) {
            None
        } else {
            self.f.get(p)
        }
    }
    fn open(&self, b: Bodies, p: TilePos) -> bool {
        !b.has(p) && self.ground_tile(p).is_none()
    }
    fn tick(&self, b: Bodies, p: TilePos, immune: bool) -> (i32, Bodies) {
        if immune {
            return (0, b);
        }
        let hit = neighbors(p)
            .map(|q| {
                if b.has(q) {
                    200
                } else if matches!(self.ground_tile(q),Some(Tile::Enemy(e)) if e.id==26) {
                    100
                } else {
                    0
                }
            })
            .sum();
        (hit, b.advance(p, false, |q| self.ground_tile(q).is_none()))
    }
}
pub(in crate::game) fn neighbors(p: TilePos) -> impl Iterator<Item = TilePos> {
    [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ]
    .map(|d| p.step(d))
    .into_iter()
    .filter(|p| p.in_bounds())
}
/// Only a genuine ordinary arrival can relocate a body. Two adjacent Highs
/// cannot both move on this layout: their only shared top berths point out of
/// bounds or into masonry (covered by the independent relaxed enumeration).
pub(in crate::game) fn flee(t: &mut Tower, at: Location) -> Option<[Location; 2]> {
    if at.floor != 47 {
        return None;
    }
    let f = t.floor(47);
    let before = Bodies::read(f);
    let after = before.advance(at.at, false, |p| f.get(p).is_none());
    let mut motion = None;
    for (from, to) in before.0.into_iter().zip(after.0) {
        if from != to {
            let from = Location { at: from?, ..ENTRY };
            let to = Location { at: to?, ..ENTRY };
            let actor = *t.floor(47).get(from.at)?;
            t.clear(from);
            t.set(to, actor);
            debug_assert!(motion.is_none());
            motion = Some([from, to]);
        }
    }
    motion
}
pub(in crate::game) fn permitted(t: &Tower, from: Location, to: Location, r: TurnRules) -> bool {
    if to.floor != 47 {
        return true;
    }
    // Dev ground navigation remains available. It cannot earn new actors,
    // wards, passages or a return through the original upper staircase.
    let f = t.floor(47);
    let b = Bodies::read(f);
    let changed = b.advance(to.at, false, |p| f.get(p).is_none()) != b;
    let protected = [WEST_Y, SLIME, FOOT].contains(&to)
        || b.has(to.at)
        || changed
        || extended(t) && f.get(to.at).is_some();
    !protected
        || !(r.no_clip || r.invulnerable || f.get(from.at).is_some()) && historically_open(t, from)
}
pub(in crate::game) fn extended(t: &Tower) -> bool {
    let f = t.floor(47);
    f.get(WEST_Y.at).is_none()
        || f.get(SLIME.at).is_none()
        || !matches!(f.get(WEST.at),Some(Tile::Enemy(e)) if e.id==high::ID)
        || Bodies::read(f).0[2].is_some_and(|p| p != high::ANCHOR.at && p != high::PIN.at)
}
pub(in crate::game) fn landing_for(b: Bodies, blue_paid: bool) -> Option<Location> {
    if !b.has(PRIMARY.at) {
        Some(PRIMARY)
    } else if b.0[0] == Some(PRIMARY.at) && !b.has(ALT.at) && blue_paid {
        Some(ALT)
    } else {
        None
    }
}
pub(in crate::game) fn return_pad(t: &Tower) -> Option<Location> {
    let f = t.floor(47);
    let p = landing_for(Bodies::read(f), underlay_empty(t, wizard::NW_BLUE))?;
    f.get(p.at).is_none().then_some(p)
}
/// An exterior contact needs a genuine lower departure. This permissive past
/// board may forget a later body position, not earlier gates or solid prizes;
/// the exact local chronology is checked by the checkpoint witness.
pub(in crate::game) fn historically_open(t: &Tower, target: Location) -> bool {
    if !upstream(t) {
        return false;
    }
    let f = t.floor(47);
    let b = Bodies::read(f);
    let mut todo = vec![ENTRY.at];
    let mut reached = std::collections::HashSet::from([ENTRY.at]);
    while let Some(p) = todo.pop() {
        if p == target.at {
            return true;
        }
        for q in neighbors(p) {
            if (f.get(q).is_none() || b.has(q)) && reached.insert(q) {
                todo.push(q)
            }
        }
    }
    false
}
pub(in crate::game) fn upper_return(t: &Tower, stats: &PlayerStats) -> bool {
    return_pad(t)
        .is_some_and(|p| cost(t, p, None, stats.shield == Some(Shield::SacredShield)).is_some())
}
pub(in crate::game) fn upstream(t: &Tower) -> bool {
    f46_passage::Berth::Upstairs.routes(t).next().is_some()
}
// Actual F46 homeward cost is independent of the F47 path, so price it once.
fn suffix(t: &Tower, immune: bool) -> Option<i32> {
    let p = Location {
        floor: 46,
        at: [10, 1].into(),
    };
    let c = wizard::retreat_cost(t, p, None)?;
    Some(if immune { 0 } else { c })
}
fn route(
    t: &Tower,
    at: TilePos,
    removed: Option<TilePos>,
    arrival: bool,
    immune: bool,
) -> Option<(i32, i32)> {
    let board = Board::new(t.floor(47), removed);
    let mut bodies = board.initial;
    bodies.remove(removed);
    if !board.open(bodies, at) {
        return None;
    }
    let (hit, b) = if arrival {
        board.tick(bodies, at, immune)
    } else {
        (0, bodies)
    };
    let outside = suffix(t, immune)?;
    // This original F47 control already guaranteed precisely one unclaimed
    // 200-HP potion beside (4,1); no new path or receipt may borrow it.
    if at == TilePos::new(4, 1)
        && board.ground_tile([3, 1].into()) == Some(&Tile::Item(crate::game::ItemKind::Potion(200)))
    {
        return Some((hit, outside));
    }
    let mut known = HashMap::from([((at, b), 0)]);
    let mut todo = BinaryHeap::from([Reverse((0, at, b))]);
    while let Some(Reverse((cost, p, b))) = todo.pop() {
        if p == ENTRY.at {
            return Some((hit, cost + outside));
        }
        if known.get(&(p, b)) != Some(&cost) {
            continue;
        }
        for q in neighbors(p).filter(|&q| board.open(b, q)) {
            let (spell, next) = board.tick(b, q, immune);
            let n = cost + spell;
            if known.get(&(q, next)).is_none_or(|old| *old > n) {
                known.insert((q, next), n);
                todo.push(Reverse((n, q, next)));
            }
        }
    }
    None
}
pub(in crate::game) fn cost(
    t: &Tower,
    at: Location,
    removed: Option<TilePos>,
    immune: bool,
) -> Option<i32> {
    route(t, at.at, removed, false, immune).map(|(_, c)| c)
}
pub(in crate::game) fn admit(
    t: &Tower,
    at: Location,
    stats: &PlayerStats,
    loss: i32,
    removed: Option<TilePos>,
    arrival: bool,
) -> Result<i32, ActionResult> {
    let (hit, cost) = route(
        t,
        at.at,
        removed,
        arrival,
        stats.shield == Some(Shield::SacredShield),
    )
    .ok_or(ActionResult::Bumped)?;
    let need = 1 + hit + cost - (stats.health - loss);
    if need > 0 {
        Err(ActionResult::WizardRefused { hp_needed: need })
    } else {
        Ok(hit)
    }
}

/// The common old chapter prefix ends at the genuine lower landing. From
/// there the local ordered witness owns every F47 rebate and both gate colors.
pub(super) fn funded(
    goal: &Goal,
    t: &Tower,
    base: &Tower,
    credit: f47_treasury::Credit,
    pre_gem: i32,
    pre_jade: i32,
) -> bool {
    let fixed = f47_treasury::PRIOR_YELLOWS.iter().filter(|p| p.floor < 47);
    if !fixed.clone().all(|p| t.floor(p.floor).get(p.at).is_none()) {
        return false;
    }
    let y = credit.independent_y - goal.saved_y()
        + i64::from(underlay_empty(t, f47_treasury::YELLOW_KEY));
    let b = credit.independent_b - i64::from(credit.prison_blue);
    let inner = if matches!(base.floor(41).get(crate::game::down_flyer::inner_east::SLIME.at),Some(Tile::Enemy(e)) if pre_gem>e.stats.defense)
    {
        credit.inner_y
    } else {
        0
    };
    let mut wallets = vec![(y, b)];
    if crate::game::down_flyer::wing::active(t) {
        wallets = super::master_key::wing_budgets(t, base, pre_gem, inner, (y, b))
    } else if inner > 0 {
        wallets.push((y + inner - 1, b - 1))
    }
    let fixed = fixed.count() as i64;
    let mut crossing = Vec::new();
    if t.floor(43).get([0, 7].into()).is_none() {
        crossing.push((fixed, 1))
    }
    if let Some(n) = f47_treasury::no_blue_crossing(t, base, pre_jade) {
        crossing.push((fixed + n, 0))
    }
    let mut choices = std::collections::BTreeSet::new();
    for (y, b) in wallets {
        for &(cy, cb) in &crossing {
            for m in f46_passage::Berth::Upstairs.routes(t) {
                let (ty, tb) = m.paid(t).additional(Default::default());
                if y >= cy + ty && b >= cb + tb {
                    choices.insert((y - cy - ty, b - cb - tb));
                }
            }
        }
    }
    let mut best_b = -1;
    choices.iter().rev().any(|&w| {
        if w.1 > best_b {
            best_b = w.1;
            goal.possible(w, None)
        } else {
            false
        }
    })
}

/// Geometry for isolated HP/audio arithmetic: pay and clear the ordinary
/// original eastern transfer, preserving the Apprentice at (8,6).
#[cfg(test)]
pub(in crate::game) fn open_eastern_test_route(t: &mut Tower) {
    for p in [
        site(7, 2),
        site(10, 4),
        site(10, 5),
        site(7, 5),
        high::GATE,
        high::ANCHOR,
        wizard::NW_YELLOW,
        wizard::NW_BLUE,
    ] {
        t.clear(p);
    }
}
