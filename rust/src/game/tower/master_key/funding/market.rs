//! Key-valued sales and the existing F41 exchanges are optional. Price only
//! offers used by a witness. This is not a log of every door in the campaign.
use super::*;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Visit {
    pub(super) mask: u32,
    pub(super) need: Wallet,
    pub(super) delta: Wallet,
}
impl Visit {
    pub(super) fn then(self, other: Self) -> Self {
        Self {
            mask: self.mask | other.mask,
            need: (
                self.need.0.max(other.need.0 - self.delta.0),
                self.need.1.max(other.need.1 - self.delta.1),
            ),
            delta: (self.delta.0 + other.delta.0, self.delta.1 + other.delta.1),
        }
    }
    pub(super) fn apply(self, (y, b): Wallet) -> Option<Wallet> {
        (y >= self.need.0 && b >= self.need.1).then_some((y + self.delta.0, b + self.delta.1))
    }
    pub(super) fn gain(delta: Wallet) -> Self {
        Self {
            delta,
            ..Self::default()
        }
    }
    pub(super) fn toll(need: Wallet) -> Self {
        Self {
            need,
            delta: (-need.0, -need.1),
            ..Self::default()
        }
    }
    pub(super) fn dominates(self, other: Self) -> bool {
        self.need.0 <= other.need.0
            && self.need.1 <= other.need.1
            && self.delta.0 >= other.delta.0
            && self.delta.1 >= other.delta.1
    }
}
#[derive(Default, Clone)]
pub(super) struct Collections(Vec<(u32, u32, Visit)>);
impl Collections {
    pub(super) fn option(&mut self, id: usize, v: Visit) {
        self.0.push((0, 0, Visit { mask: 1 << id, ..v }));
    }
    pub(super) fn receipt(&mut self, id: usize, requires: u32, toll: Wallet, issue: Wallet) {
        self.0.push((
            requires,
            0,
            Visit {
                mask: 1 << id,
                ..Visit::toll(toll).then(Visit::gain(issue))
            },
        ));
    }
    pub(super) fn wing(&mut self, id: usize, requires: u32, faces: u8, blue: i64) {
        self.0.push((
            requires,
            u32::from(faces) << 16,
            Visit {
                mask: 1 << id,
                ..Visit::gain((0, blue))
            },
        ));
    }
    /// Six original sellers, each on a different floor from the others and
    /// from the fixed F41+ spine. Six F41 subreceipts share the two entrance
    /// payments by bit identity. An earned toll can never be charged twice.
    pub(super) fn visits(&self, already: u32) -> Vec<Visit> {
        let first = Visit {
            mask: already,
            ..Visit::default()
        };
        let mut best = HashMap::from([(already, vec![first])]);
        let mut todo = VecDeque::from([first]);
        while let Some(v) = todo.pop_front() {
            for &(needs, faces, step) in &self.0 {
                if v.mask & step.mask != 0 || v.mask & needs != needs {
                    continue;
                }
                // A previously paid physical F41 Yellow remains paid in the
                // next named route; a portable opening never consumes a key.
                let fee = (faces & !v.mask).count_ones();
                let mut n = v.then(Visit::toll((i64::from(fee), 0))).then(step);
                n.mask |= faces;
                let frontier = best.entry(n.mask).or_default();
                if frontier.iter().any(|p| p.dominates(n)) {
                    continue;
                }
                frontier.retain(|p| !n.dominates(*p));
                frontier.push(n);
                todo.push_back(n);
            }
        }
        best.into_values().flatten().collect()
    }
}
pub(super) const SELLERS: [Location; 6] = [
    story::EARLY_BLUE_MERCHANT,
    story::EARLY_YELLOW_MERCHANT,
    story::BLUE_KEY_MERCHANT,
    story::BUNDLE_MERCHANT,
    story::YELLOW_KEY_MERCHANT,
    story::LATE_BLUE_MERCHANT,
];
/// Price an actual standable approach with the original seller held solid.
/// The grid frontier keeps both “one real Blue” and “one real Yellow”; the
/// shortest representative of each nonnegative pair never pays a door twice.
pub(super) fn prices(t: &Tower, base: &Tower, sale: Location) -> Vec<Wallet> {
    let Some(root) = lower_landing(t, sale.floor) else {
        return vec![];
    };
    if !vacant(t, root) {
        return vec![];
    }
    let mut at = HashMap::from([(root, vec![(0_i64, 0_i64)])]);
    let mut todo = VecDeque::from([(root, (0_i64, 0_i64))]);
    let le = |(a, b): Wallet, (c, d): Wallet| a <= c && b <= d;
    while let Some((p, cost)) = todo.pop_front() {
        for q in adjacent(p).filter(|q| q.at.in_bounds() && *q != sale && vacant(t, *q)) {
            let next = match base.floor(q.floor).get(q.at) {
                Some(Tile::Door(DoorColor::Yellow))
                    if !t.master_key.as_ref().is_some_and(|u| u.opened(q)) =>
                {
                    (cost.0 + 1, cost.1)
                }
                Some(Tile::Door(DoorColor::Blue)) => (cost.0, cost.1 + 1),
                _ => cost,
            };
            let a = at.entry(q).or_default();
            if a.iter().any(|&c| le(c, next)) {
                continue;
            }
            a.retain(|&c| !le(next, c));
            a.push(next);
            todo.push_back((q, next));
        }
    }
    let all: Vec<_> = adjacent(sale)
        .filter_map(|p| at.get(&p))
        .flatten()
        .copied()
        .collect();
    all.iter()
        .copied()
        .filter(|a| !all.iter().any(|&b| b != *a && le(b, *a)))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_sale_is_not_its_own_ticket_and_two_sellers_cannot_cross_fund_on_paper() {
        let mut m = Collections::default();
        m.receipt(0, 0, (1, 0), (0, 1));
        m.receipt(1, 0, (0, 1), (5, 0));
        let offers = m.visits(0);
        assert!(
            offers
                .iter()
                .filter(|a| a.mask == 3)
                .all(|v| v.apply((0, 0)).is_none())
        );
        assert!(
            offers
                .iter()
                .filter(|a| a.mask == 3)
                .any(|v| v.apply((1, 0)) == Some((5, 0)))
        );
        let mut f7 = Collections::default();
        f7.receipt(1, 0, (1, 0), (5, 0));
        assert!(
            f7.visits(0)
                .iter()
                .filter(|v| v.mask == 2)
                .all(|v| v.apply((0, 0)).is_none())
        );
    }
    #[test]
    fn current_seller_approaches_do_not_double_charge_another_seller_or_the_shared_spine() {
        let fs = SELLERS
            .map(|s| s.floor)
            .into_iter()
            .collect::<BTreeSet<_>>();
        assert_eq!(fs.len(), SELLERS.len());
        assert!(
            f47_treasury::PRIOR_YELLOWS
                .iter()
                .all(|p| !fs.contains(&p.floor))
        );
        assert!(!fs.contains(&41) && !fs.contains(&crate::game::late_thief::BLUE.floor));
    }
}
