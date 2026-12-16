//! Joint F43 cash path only when the old loose east-rim returns are needed.
//! One mask is a small temporary projection of this floor's already-cleared
//! Yellow doors and the west Blue, not a saved timeline or a second campaign.
use super::*;
use crate::game::Floor;
use std::collections::VecDeque;
pub(super) const Y: Location = site(43, 9, 3);
pub(super) const B: Location = site(43, 10, 0);
const WEST_BLUE: Location = site(43, 0, 7);
const SOUTH_BLUE: Location = site(43, 5, 0);
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub(super) struct Path {
    pub(super) prior: Visit,
    pub(super) after: Visit,
}
impl From<Wallet> for Path {
    fn from(w: Wallet) -> Self {
        Self {
            prior: Visit::toll(w),
            after: Visit::default(),
        }
    }
}
#[derive(Clone, Copy, Default)]
struct Region {
    exits: bool,
    returns: Wallet,
    front: u16,
}
struct Layout<'a> {
    record: Floor,
    base: &'a Tower,
    gates: Vec<Location>,
    free: u16,
    power: i32,
    cache: HashMap<u16, Region>,
}
impl<'a> Layout<'a> {
    fn new(t: &Tower, base: &'a Tower, power: i32) -> Option<Self> {
        let record = t.floor(43).clone();
        let mut gates: Vec<_> = base
            .floor(43)
            .iter()
            .filter_map(|(at, tile)| {
                let p = Location { floor: 43, at };
                (p == WEST_BLUE || *tile == Tile::Door(DoorColor::Yellow)).then_some(p)
            })
            .collect();
        gates.sort_unstable();
        if gates.len() > u16::BITS as usize {
            return None;
        }
        let free = gates
            .iter()
            .enumerate()
            .filter(|(_, s)| t.master_key.as_ref().is_some_and(|u| u.opened(**s)))
            .fold(0, |m, (i, _)| m | 1 << i);
        Some(Self {
            record,
            base,
            gates,
            free,
            power,
            cache: HashMap::new(),
        })
    }
    fn cost(&self, i: usize) -> Wallet {
        if self.gates[i] == WEST_BLUE {
            (0, 1)
        } else {
            (1, 0)
        }
    }
    fn region(&mut self, t: &mut Tower, mask: u16) -> Region {
        if let Some(v) = self.cache.get(&mask) {
            return *v;
        }
        // Only a transient copy of F43 is changed; restore its actual floor
        // immediately. All named frontier actors retain their original owner.
        let actual = t.floors.insert(43, self.record.clone()).unwrap();
        let before = self.base.floor(43);
        let cleared = |p: Location| self.record.get(p.at).is_none();
        let selected = |p: Location| {
            self.gates
                .iter()
                .position(|q| *q == p)
                .is_some_and(|i| (mask | self.free) & (1 << i) != 0)
        };
        for &s in &self.gates {
            if !selected(s) || [f43_link::LINK, f43_high::GATE].contains(&s) {
                t.set(s, *before.get(s.at).unwrap());
            }
        }
        t.set(SOUTH_BLUE, *before.get(SOUTH_BLUE.at).unwrap());
        for (at, tile) in before.iter() {
            let p = Location { floor: 43, at };
            if matches!(tile,Tile::Enemy(e) if e.stats.defense>=self.power)
                || f43_knights::KNIGHTS.contains(&p)
                || p == foothold::JADE_SHIELD
                || p == f43_high::ANCHOR
            {
                t.set(p, *tile);
            }
        }
        let shifted = [f43_high::NORTH, f43_high::SOUTH]
            .into_iter()
            .any(|s| matches!(self.record.get(s.at),Some(Tile::Enemy(e)) if e.id==27));
        let dead = cleared(f43_high::ANCHOR) && !shifted;
        let take = |p: Location| {
            if p == f43_link::LINK {
                selected(p)
            } else {
                cleared(p)
                    && !matches!(before.get(p.at),Some(Tile::Enemy(e)) if e.stats.defense>=self.power)
            }
        };
        let paid = selected(f43_high::GATE);
        for _ in 0..2 {
            // Existing local certificates resolve the LINK's real paying side,
            // the Knight pair's fighting berths and the actual Jade barrier.
            let _ = f43_link::advance(t, take, self.power);
            if matches!(t.floor(43).get(f43_high::ANCHOR.at),Some(Tile::Enemy(e)) if e.id==27)
                && (!dead
                    || f43_high::Phase::Defeated
                        .restore(t, paid, self.power)
                        .is_err())
            {
                let _ = f43_high::Phase::Anchor.restore(t, paid, self.power);
            }
        }
        let mut result = Region::default();
        if let Some(root) = t.early_landing(42, 43) {
            let open = foothold::walkable(t, root, 43..=43, false, None);
            result.exits = open.contains(&site(43, 0, 1));
            result.returns = (
                i64::from(cleared(Y) && open.contains(&Y)),
                i64::from(cleared(B) && open.contains(&B)),
            );
            for (i, &s) in self.gates.iter().enumerate() {
                if (mask | self.free) & (1 << i) != 0 || !cleared(s) {
                    continue;
                }
                let payer = if s == f43_link::LINK {
                    let can = f43_link::approaches(t);
                    can.west || can.east
                } else if s == f43_high::GATE {
                    open.contains(&f43_high::WEST)
                } else {
                    adjacent(s).any(|p| open.contains(&p))
                };
                if payer {
                    result.front |= 1 << i;
                }
            }
        }
        t.floors.insert(43, actual);
        self.cache.insert(mask, result);
        result
    }
    /// For each paid subset its net gain is fixed; retain only Pareto-minimal
    /// independent starting wallets. Return a key only after its genuine
    /// adjacent approach exists. A subsequent door may spend that return.
    fn find(&mut self, t: &mut Tower, initial: u16, previous: Wallet) -> Vec<(u16, Visit)> {
        let r = self.region(t, initial);
        let v = Visit::gain((r.returns.0 - previous.0, r.returns.1 - previous.1));
        let mut seen = HashMap::from([(initial, vec![v])]);
        let mut todo = VecDeque::from([(initial, v)]);
        while let Some((m, v)) = todo.pop_front() {
            let region = self.region(t, m);
            let mut front = region.front;
            while front != 0 {
                let i = front.trailing_zeros() as usize;
                let bit = 1 << i;
                front &= !bit;
                let n = m | bit;
                let dest = self.region(t, n);
                let gain = (
                    dest.returns.0 - region.returns.0,
                    dest.returns.1 - region.returns.1,
                );
                let will = v.then(Visit::toll(self.cost(i))).then(Visit::gain(gain));
                let opts = seen.entry(n).or_default();
                if opts.iter().any(|&a| a.dominates(will)) {
                    continue;
                }
                opts.retain(|&a| !will.dominates(a));
                opts.push(will);
                todo.push_back((n, will));
            }
        }
        seen.into_iter()
            .filter(|&(m, _)| self.region(t, m).exits)
            .flat_map(|(m, v)| v.into_iter().map(move |a| (m, a)))
            .collect()
    }
}
pub(super) fn alternatives(
    t: &mut Tower,
    base: &Tower,
    pre_power: i32,
    spent: Option<&Use>,
) -> Vec<Path> {
    let mut post = Layout::new(t, base, pre_power);
    let Some(mut pre) = Layout::new(t, base, pre_power) else {
        return vec![];
    };
    if ![Y, B].into_iter().any(|k| pre.record.get(k.at).is_none()) {
        return vec![];
    }
    if let Some(u) = spent.filter(|u| u.origin.floor == 43) {
        // The staged counterfactual has already reclosed the full batch.
        let after = post.as_mut().unwrap();
        for &q in &u.doors {
            after.record.remove(q);
            if let Some(i) = after.gates.iter().position(|s| s.at == q) {
                after.free |= 1 << i;
            }
        }
    }
    let mut post = post.unwrap();
    let mut plans = vec![];
    // F41/F42 first paid five, the F43 search prices its own (0,3), then
    // the one common F46 middle payment. The joint itinerary charges the
    // actual upper aisle and transfer/treasury-specific arches before their own credits.
    let fixed_before = f47_treasury::PRIOR_YELLOWS
        .iter()
        .filter(|s| s.floor < 43)
        .count() as i64;
    let fixed_after = f47_treasury::PRIOR_YELLOWS
        .iter()
        .filter(|s| s.floor == 46)
        .count() as i64;
    for (mask, v) in pre.find(t, 0, (0, 0)) {
        let a = Visit::toll((fixed_before, 0))
            .then(v)
            .then(Visit::toll((fixed_after, 0)));
        let returns = pre.region(t, mask).returns;
        let all = (
            i64::from(post.record.get(Y.at).is_none()),
            i64::from(post.record.get(B.at).is_none()),
        );
        let futures = if returns == all {
            vec![(mask, Visit::default())]
        } else {
            post.find(t, mask, returns)
        };
        for (_, b) in futures {
            let p = Path { prior: a, after: b };
            if plans
                .iter()
                .any(|q: &Path| q.prior.dominates(p.prior) && q.after.dominates(p.after))
            {
                continue;
            }
            plans.retain(|q| !p.prior.dominates(q.prior) || !p.after.dominates(q.after));
            plans.push(p);
        }
    }
    plans
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_southeast_blue_needs_a_real_first_west_payer_unless_a_true_north_route_exists() {
        let base = Tower::bundled().unwrap();
        let mut t = Tower::bundled().unwrap();
        // This isolated F43 price model must use an actually enabled F42 stair.
        t.vampire = vampire::Phase::Complete;
        assert_eq!(t.early_landing(42, 43), Some(site(43, 0, 9)));
        let north = f43_knights::NORTH_GATE;
        for (at, old) in base.floor(43).iter() {
            let s = Location { floor: 43, at };
            if ![north, f43_high::GATE, f43_high::ANCHOR].contains(&s)
                && matches!(
                    old,
                    Tile::Door(DoorColor::Yellow | DoorColor::Blue)
                        | Tile::Enemy(_)
                        | Tile::Item(_)
                )
            {
                t.clear(s);
            }
        }
        let trace = alternatives(&mut t, &base, 242, None);
        assert!(trace.iter().all(|p| p.prior.need.1 >= 1));
        assert!(
            trace
                .iter()
                .any(|p| p.prior.need.1 == 1 && p.prior.delta.1 == 0)
        ); // one paid West + one actual pickup
        t.clear(north);
        t.set(WEST_BLUE, Tile::Door(DoorColor::Blue));
        let trace = alternatives(&mut t, &base, 242, None);
        assert!(
            trace
                .iter()
                .any(|p| p.prior.need.1 == 0 && p.prior.delta.1 == 1)
        );
        t.set(foothold::F43_LOWER_GATE, Tile::Door(DoorColor::Yellow));
        assert!(
            alternatives(&mut t, &base, 242, None)
                .iter()
                .all(|p| p.prior.delta.1 <= 0 && p.after.delta.1 <= 0)
        );
    }
}
