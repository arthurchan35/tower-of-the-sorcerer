//! One occupied F41 board for both identities. A state has one hero and at
//! most one caster. A return is walking: it may not spend, fight, open the
//! shutter, claim a prize, or change stairs to make itself possible.
use super::super::{ActionResult, Direction, wizard};
use super::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};
pub(super) const DIRS: [Direction; 4] = [
    Direction::Up,
    Direction::Down,
    Direction::Left,
    Direction::Right,
];
pub(in crate::game) const CONNECTORS: [Location; 3] = [site(0, 7), site(0, 8), site(8, 7)];
pub(in crate::game) fn active(t: &Tower) -> bool {
    t.wing_body.is_some() || CONNECTORS.iter().any(|&s| clear(t, s))
}
pub(in crate::game) fn affected(t: &Tower, s: Location) -> bool {
    s.floor == 41 && (active(t) || CONNECTORS.contains(&s))
}
#[derive(Clone, Copy, Eq, PartialEq, Hash, Ord, PartialOrd, Debug)]
pub(super) enum Role {
    West,
    Hidden,
    East,
    Gone,
}
#[derive(Clone, Copy, Eq, PartialEq, Hash, Ord, PartialOrd, Debug)]
pub(super) struct Caster {
    pub role: Role,
    pub body: Option<TilePos>,
}
impl Caster {
    pub(super) fn saved(phase: Option<Phase>, extra: Option<TilePos>) -> Self {
        let role = match phase {
            None => Role::West,
            Some(p) if p.split() => Role::Gone,
            Some(p) if p.hidden() => Role::Hidden,
            Some(_) => Role::East,
        };
        let body = extra.or_else(|| match phase {
            None => Some(WEST.at),
            Some(p) => p.actor().map(|p| p.at),
        });
        Self { role, body }
    }
    pub(super) fn current(t: &Tower) -> Self {
        Self::saved(t.down_flyer, t.wing_body)
    }
    fn encode(self) -> (Option<Phase>, Option<TilePos>) {
        let p = match (self.role, self.body) {
            (Role::West, _) => None,
            (Role::Hidden, Some(p)) if p == SHIFT.at => Some(Phase::HiddenShifted),
            (Role::Hidden, _) => Some(Phase::Hidden),
            (Role::East, Some(p)) if p == SHIFT.at => Some(Phase::ExposedShifted),
            (Role::East, Some(p)) if p == PIN.at => Some(Phase::Pinned),
            (Role::East, _) => Some(Phase::Exposed),
            (Role::Gone, _) => Some(Phase::Ground),
        };
        (
            p,
            self.body.filter(|x| Some(*x) != Self::saved(p, None).body),
        )
    }
    pub(super) fn canonical(self, p: Option<Phase>, extra: Option<TilePos>) -> bool {
        if self.role == Role::Gone {
            return extra.is_none();
        }
        self.encode() == (p, extra)
    }
    pub(super) fn write(self, t: &mut Tower) {
        (t.down_flyer, t.wing_body) = self.encode();
        match self.role {
            Role::West => t.set(EAST, Tile::Wall),
            Role::Hidden => t.set(EAST, Tile::SecretDoor),
            Role::East | Role::Gone => t.clear(EAST),
        }
        if let Some(at) = self.body {
            t.set(
                Location { at, ..WEST },
                if at == EAST.at && self.role == Role::Hidden {
                    Tile::ConcealedEnemy(t.down_high)
                } else {
                    Tile::Enemy(t.down_high)
                },
            );
        }
    }
    pub(super) fn shifted(
        self,
        hero: TilePos,
        immune: bool,
        empty: impl Fn(TilePos) -> bool,
    ) -> Self {
        Self {
            body: wizard::after_high_arrival(self.body, hero, immune, empty),
            ..self
        }
    }
}
/// All static occupants remain solid; only the current actor and authored
/// shutter are projected by identity. An actor can only stand on already
/// earned empty ground, so removing its overlay does not grant an opening.
pub(super) fn underlying(t: &Tower) -> Floor {
    let mut f = t.floor(41).clone();
    if let Some(at) = Caster::current(t).body {
        f.remove(at);
    }
    f.remove(EAST.at);
    f
}
fn shutter(c: Caster, p: TilePos) -> bool {
    p == EAST.at && matches!(c.role, Role::West | Role::Hidden)
}
pub(super) fn open(f: &Floor, c: Caster, p: TilePos) -> bool {
    p.in_bounds() && c.body != Some(p) && !shutter(c, p) && f.get(p).is_none()
}
pub(super) fn shift(f: &Floor, c: Caster, h: TilePos, immune: bool) -> Caster {
    // A hidden caster may not retreat back into the solid concealed shutter.
    c.shifted(h, immune, |p| open(f, c, p))
}
pub(in crate::game) fn would_shift(t: &Tower, h: TilePos) -> bool {
    let c = Caster::current(t);
    c.shifted(h, false, |p| t.floor(41).get(p).is_none()) != c
}
fn pulse(f: &Floor, h: TilePos, c: Caster) -> i32 {
    wizard::pulse(f, h, None)
        + i32::from(
            c.body
                .is_some_and(|p| DIRS.into_iter().any(|d| h.step(d) == p)),
        ) * 200
}
pub(super) fn minimum(
    f: &Floor,
    start: (TilePos, Caster),
    immune: bool,
    exit: impl Fn(TilePos) -> bool,
) -> Option<i32> {
    type State = (TilePos, Caster);
    let mut prev: HashMap<State, Vec<(State, i32, bool)>> = HashMap::from([(start, vec![])]);
    let mut todo = vec![start];
    let mut best = HashMap::new();
    let mut queue = BinaryHeap::new();
    while let Some((p, c)) = todo.pop() {
        if exit(p) {
            best.insert((p, c), 1i32);
            queue.push(Reverse((1i32, (p, c))));
            continue;
        }
        for d in DIRS {
            let h = p.step(d);
            if !open(f, c, h) {
                continue;
            }
            let n = (h, shift(f, c, h, immune));
            let cost = if immune { 0 } else { pulse(f, h, c) };
            let half = !immune && h == magic_guard::MIDPOINT && magic_guard::f41_pair(f);
            if !prev.contains_key(&n) {
                todo.push(n)
            }
            prev.entry(n).or_default().push(((p, c), cost, half));
        }
    }
    while let Some(Reverse((need, q))) = queue.pop() {
        if q == start {
            return Some(need);
        }
        if best.get(&q) != Some(&need) {
            continue;
        }
        for &(p, cost, half) in &prev[&q] {
            let n = cost.saturating_add(need.saturating_mul(if half { 2 } else { 1 }));
            if n < *best.get(&p).unwrap_or(&i32::MAX) {
                best.insert(p, n);
                queue.push(Reverse((n, p)));
            }
        }
    }
    None
}
pub(super) fn earned_exit(t: &Tower, from: Location) -> bool {
    if !active(t) || !history::upper_pose(from) || !clear(t, from) {
        return false;
    }
    let f = underlying(t);
    minimum(&f, (from.at, Caster::current(t)), false, |p| {
        p == NORTH.at || (t.visited_f42 && p == SOUTH.at)
    })
    .is_some()
}
pub(in crate::game) fn admit(
    t: &Tower,
    s: Location,
    stats: &PlayerStats,
    loss: i32,
    removed: Option<TilePos>,
    arrival: bool,
) -> Result<i32, ActionResult> {
    let mut f = underlying(t);
    let mut c = Caster::current(t);
    let immune = stats.shield == Some(Shield::SacredShield);
    if let Some(at) = removed {
        f.remove(at);
    }
    let fall = removed.is_some() && removed == c.body;
    if fall {
        c.body = None
    }
    let hit = if !arrival || immune {
        0
    } else {
        pulse(&f, s.at, c)
    };
    let half = arrival && !immune && s.at == magic_guard::MIDPOINT && magic_guard::f41_pair(&f);
    if fall {
        c = match c.role {
            Role::West => Caster {
                role: Role::Hidden,
                body: Some(EAST.at),
            },
            Role::East => {
                f.set(CUT.at, Tile::Wall);
                f.set(DROP.at, Tile::Item(ItemKind::DownFlyer));
                Caster {
                    role: Role::Gone,
                    body: None,
                }
            }
            _ => return Err(ActionResult::Bumped),
        };
    } else if arrival {
        c = shift(&f, c, s.at, immune)
    }
    let splitting = fall && c.role == Role::Gone;
    let needed = minimum(&f, (s.at, c), immune, |p| {
        (p == NORTH.at && !splitting)
            || (p == SOUTH.at
                && (t.visited_f42 || (!t.down_flyer.is_some_and(Phase::split) && stairs(t))))
    })
    .ok_or(ActionResult::Bumped)?;
    let shortage = needed
        .saturating_mul(if half { 2 } else { 1 })
        .saturating_add(hit)
        .saturating_add(loss)
        .saturating_sub(stats.health);
    if shortage > 0 {
        Err(ActionResult::WizardRefused {
            hp_needed: shortage,
        })
    } else {
        Ok(hit)
    }
}

// Operator berths may not be any of the mutable ground of either encounter.
// This reservation applies only to the artifact's stable origin, not to fleeing.
pub(in crate::game) fn mobile_ground(s: Location) -> bool {
    s.floor == 41 && matches!((s.at.col,s.at.row),(0..=3|7..=10,9)|(0|2|8|10,10))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_prices_exact_spell_before_half_and_later_spell_without_a_potion() {
        let t = Tower::bundled().unwrap();
        let map = t.floor(41);
        let mut f = Floor::default();
        for y in 0..11 {
            for x in 0..11 {
                f.set(TilePos::new(x, y), Tile::Wall);
            }
        }
        for y in 5..=9 {
            f.remove(TilePos::new(5, y));
        }
        for x in [4, 6] {
            let at = TilePos::new(x, 7);
            f.set(at, *map.get(at).unwrap());
        }
        f.set([4, 6].into(), *map.get([8, 6].into()).unwrap());
        f.remove([6, 8].into());
        let begin = (
            [5, 5].into(),
            Caster {
                role: Role::East,
                body: Some([6, 8].into()),
            },
        );
        let home = |p| p == TilePos::new(5, 9);
        assert_eq!(minimum(&f, begin, false, home), Some(502)); // -100, floor(/2), -200
        assert_eq!(minimum(&f, begin, true, home), Some(1));
        f.set([5, 6].into(), Tile::Item(ItemKind::Potion(200)));
        assert_eq!(minimum(&f, begin, true, home), None); // cannot borrow the item or phase through it
    }
}
