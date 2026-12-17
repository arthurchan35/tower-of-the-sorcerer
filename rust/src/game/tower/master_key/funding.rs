//! A portable unlock is later than its own two treasury payments. Reclose
//! the entire batch; only independently reachable, *observed* sources count.
//! Keep the existing chapter, rooted-loose-key and final wallet contracts:
//! unlike the named F41/F43/F47 refunds and credited merchant approaches,
//! unrelated ordinary historical pickups (including F34/F42) are not a
//! transaction replay. A batch cannot enable its own source or earlier ascent.
mod crossing;
mod market;
use super::*;
use crate::game::{
    Direction, Stair, jar,
    story::{self, StoryBeat},
    vampire,
};
use market::{Collections, SELLERS, Visit, prices};
use std::collections::{BTreeSet, HashMap, HashSet};

type Wallet = (i64, i64);
const fn site(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos { col, row },
    }
}
fn adjacent(s: Location) -> impl Iterator<Item = Location> {
    [
        Direction::Up,
        Direction::Down,
        Direction::Left,
        Direction::Right,
    ]
    .map(|d| Location {
        at: s.at.step(d),
        ..s
    })
    .into_iter()
}
/// Capture the materialized reward board before cell deltas; F10/20/34/40
/// generated Yellows must be counted exactly like ordinary ground pickups.
pub(in crate::game::tower) struct Sources(Vec<(Location, Wallet, bool)>);
impl Sources {
    pub(in crate::game::tower) fn from_projection(t: &Tower) -> Self {
        let mut v = Vec::new();
        for (&floor, f) in &t.floors {
            for (at, tile) in f.iter() {
                let p = Location { floor, at };
                let (w, sale) = match tile {
                    Tile::Item(ItemKind::YellowKey) => ((1, 0), false),
                    Tile::Item(ItemKind::BlueKey) => ((0, 1), false),
                    Tile::Story(StoryBeat::EarlyBlueKeyOffer | StoryBeat::BlueKeyOffer) => {
                        ((0, 1), true)
                    }
                    Tile::Story(StoryBeat::LateBlueKeyOffer) => {
                        ((0, story::LATE_BLUE_KEYS.into()), true)
                    }
                    Tile::Story(StoryBeat::KeyBundleOffer) => {
                        ((story::BUNDLE_YELLOWS.into(), 1), true)
                    }
                    Tile::Story(StoryBeat::EarlyYellowKeyOffer) => {
                        ((story::EARLY_YELLOWS.into(), 0), true)
                    }
                    Tile::Story(StoryBeat::YellowKeyOffer) => {
                        ((story::YELLOW_KEYS.into(), 0), true)
                    }
                    _ => continue,
                };
                v.push((p, w, sale));
            }
        }
        Self(v)
    }
}
// Only the late F41 and F47 returns have a named predecessor contract. Never
// add their loose pickups to outside credit.
const WEST_KEYS: [Location; 3] = [site(41, 2, 0), site(41, 2, 1), site(41, 3, 1)];
fn local(p: Location) -> bool {
    [crossing::Y, crossing::B].contains(&p)
        || WEST_KEYS.contains(&p)
        || down_flyer::inner_east::KEYS.contains(&p)
        || down_flyer::KEYS.contains(&p)
        || [f47_treasury::BLUE_KEY, f47_treasury::YELLOW_KEY].contains(&p)
        || F47_EAST_KEYS.contains(&p)
}

/// Ground certified at the lower entrance, plus the already-won F20 arena
/// when its original mouth was reachable. These are historical roots: no
/// arbitrary saved hero, upper return or not-yet-earned Page landing.
fn region(t: &Tower, floor: i32, blocked: Option<Location>) -> HashSet<Location> {
    let Some(root) = lower_landing(t, floor) else {
        return HashSet::new();
    };
    let walk = |s| foothold::walkable(t, s, floor..=floor, true, blocked);
    let mut cells = walk(root);
    if floor == vampire::BOSS.floor
        && t.vampire == vampire::Phase::Complete
        && cells.contains(&vampire::MOUTH)
    {
        cells.extend(walk(vampire::BOSS));
    }
    if floor == 41
        && cells.contains(&down_flyer::NORTH)
        && down_flyer::page(t, down_flyer::NORTH, Stair::Up) == Some(down_flyer::F42)
    {
        cells.extend(walk(down_flyer::SOUTH));
    }
    cells
}
fn exits_to(t: &Tower, floor: i32, next: i32, open: &HashSet<Location>) -> bool {
    t.floor(floor).iter().any(|(at, tile)| {
        let p = Location { floor, at };
        matches!(tile, Tile::Stairs(_))
            && t.landing(p).is_some_and(|q| q.floor == next)
            && adjacent(p).any(|b| open.contains(&b))
    })
}
fn liquid(t: &Tower) -> bool {
    // The compulsory F10 roster yielded 82G; two compulsory small Bats
    // on the original toll-free F11/12 corridors are not needed as income.
    lower_landing(t, 11).is_some()
        && exits_to(t, 11, 12, &region(t, 11, None))
        && region(t, 12, Some(jar::FIRE.site)).contains(&site(12, 5, 1))
}
const F47_EAST_KEYS: [Location; 3] = [site(47, 7, 5), site(47, 10, 10), site(47, 10, 8)];
const EAST_PREFIX: u32 = (1 << 12) | (1 << 13);
/// These three original loose Ys can be reached *before* the Key, but never
/// before their own eastern payments/guard. The western treasury already
/// charges these same two Ys; identify them once, not again on each visit.
fn east_rebates(t: &Tower, base: &Tower, power: i32) -> [Option<i64>; 2] {
    let Some(root) = lower_landing(t, 47) else {
        return [None, None];
    };
    let strong = |s: Location| matches!(base.floor(47).get(s.at),Some(Tile::Enemy(e)) if power>e.stats.defense);
    let slug = site(47, 7, 2);
    let outer = f47_treasury::EAST_OUTER;
    let high = wizard::high::GATE;
    let nav = |block| {
        foothold::walkable_avoiding(t, root, 47..=47, false, |p| {
            p == block || f47_treasury::inside(p)
        })
    };
    if !vacant(t, outer)
        || !vacant(t, slug)
        || !strong(slug)
        || !nav(outer).contains(&site(47, 10, 3))
    {
        return [None, None];
    }
    let bat = site(47, 10, 5);
    if !vacant(t, bat) || !strong(bat) {
        return [Some(0), None];
    }
    let east = nav(high);
    let first = i64::from(vacant(t, F47_EAST_KEYS[0]) && east.contains(&F47_EAST_KEYS[0]));
    let defeated = vacant(t, wizard::high::ANCHOR)
        && vacant(t, wizard::high::PIN)
        && (strong(wizard::high::ANCHOR) || t.bomb_use == Some(wizard::high::BombUse::F47EastHigh));
    if first == 0 || !vacant(t, high) || !east.contains(&site(47, 7, 6)) || !defeated {
        return [Some(first), None];
    }
    let top = region(t, 47, None);
    let first_top = vacant(t, F47_EAST_KEYS[1]) && top.contains(&F47_EAST_KEYS[1]);
    let second_top = first_top
        && vacant(t, site(47, 10, 9))
        && vacant(t, F47_EAST_KEYS[2])
        && top.contains(&F47_EAST_KEYS[2]);
    let claimed = i64::from(first_top) + i64::from(second_top);
    [Some(first), Some(claimed)]
}
struct SourcesAt {
    loose: Wallet,
    trades: Collections,
    east: [Option<i64>; 2],
}
impl SourcesAt {
    fn after_crossing(&self) -> Collections {
        let mut bank = self.trades.clone();
        for (i, rebate) in self.east.into_iter().enumerate() {
            if let Some(y) = rebate {
                bank.receipt(12 + i, if i == 0 { 0 } else { 1 << 12 }, (1, 0), (y, 0));
            }
        }
        bank
    }
}
fn sources_at(
    t: &Tower,
    base: &Tower,
    src: &Sources,
    power: i32,
    pre43: i32,
    modern: bool,
) -> SourcesAt {
    let mut areas = HashMap::new();
    let mut trades = Collections::default();
    let cash = liquid(t);
    let (mut y, mut b) = (0, 0);
    for &(s, (dy, db), sale) in &src.0 {
        if local(s) {
            continue;
        }
        let actual = t.floor(s.floor).get(s.at);
        if sale {
            if cash && actual != base.floor(s.floor).get(s.at) {
                let id = SELLERS
                    .iter()
                    .position(|p| *p == s)
                    .expect("one of the original key sellers");
                for toll in prices(t, base, s) {
                    trades.receipt(id, 0, toll, (dy, db));
                }
            }
        } else if actual.is_none()
            && areas
                .entry(s.floor)
                .or_insert_with(|| region(t, s.floor, None))
                .contains(&s)
        {
            y += dy;
            b += db;
        }
    }
    // F41's genuine ordinary Blue payments and their own optional refunds.
    let claim = |s| vacant(t, s);
    let n = |ss: &[Location]| ss.iter().filter(|&&s| claim(s)).count() as i64;
    let strong = |s: Location| matches!(base.floor(41).get(s.at),Some(Tile::Enemy(e)) if power>e.stats.defense);
    if claim(site(41, 4, 5)) {
        trades.receipt(6, 0, (0, 1), (0, 0));
    }
    if claim(site(41, 6, 5)) {
        trades.receipt(7, 0, (0, 1), (0, 0));
    }
    if claim(magic_guard::WEST_SUPPLY_GATE) && n(&WEST_KEYS) > 0 {
        trades.receipt(8, 1 << 6, (1, 0), (n(&WEST_KEYS), 0));
    }
    if claim(down_flyer::inner_east::GATE)
        && strong(down_flyer::inner_east::SLIME)
        && n(&down_flyer::inner_east::KEYS) > 0
    {
        trades.receipt(9, 1 << 7, (1, 0), (n(&down_flyer::inner_east::KEYS), 0));
    }
    if modern {
        wing_refunds(&mut trades, t, base, power);
    } else {
        if (claim(down_flyer::WEST_KEY) || claim(down_flyer::EAST_KEY)) && strong(site(41, 2, 6)) {
            trades.receipt(
                10,
                1 << 6,
                (1, 0),
                (0, i64::from(claim(down_flyer::WEST_KEY))),
            );
        }
        if claim(down_flyer::EAST_KEY) {
            trades.receipt(11, (1 << 7) | (1 << 10), (3, 0), (0, 1));
        }
    }
    SourcesAt {
        loose: (y, b),
        trades,
        east: east_rebates(t, base, pre43),
    }
}
fn wing_refunds(trades: &mut Collections, t: &Tower, base: &Tower, power: i32) {
    let seen = down_flyer::history::evidence(t, base, power, vacant(t, flyer::SHIELD));
    for mask in seen.west_key {
        trades.wing(10, 1 << 6, mask, 1);
    }
    for mask in seen.west_fight {
        trades.wing(15, 1 << 6, mask, 0);
    }
    for mask in seen.east_alone {
        trades.wing(11, 1 << 7, mask << 4, 1);
    }
    for mask in seen.east_after_west {
        trades.wing(11, (1 << 7) | (1 << 15), mask << 4, 1);
    }
}
/// Spare funds after optional F41 credits, before a later F47 transfer.
/// The two Blues are paid once; the eastern refund can now come first.
pub(in crate::game::tower) fn wing_budgets(
    t: &Tower,
    base: &Tower,
    power: i32,
    inner: i64,
    bank: (i64, i64),
) -> Vec<(i64, i64)> {
    let mut trades = Collections::default();
    for (bit, x) in [(6, 4), (7, 6)] {
        if vacant(t, site(41, x, 5)) {
            trades.receipt(bit, 0, (0, 1), (0, 0));
        }
    }
    if inner > 0 {
        trades.receipt(9, 1 << 7, (1, 0), (inner, 0));
    }
    wing_refunds(&mut trades, t, base, power);
    let mut out = trades
        .visits(0)
        .into_iter()
        .filter_map(|v| v.apply(bank))
        .collect::<Vec<_>>();
    out.sort_unstable();
    out.dedup();
    out
}
fn crossing(t: &Tower, base: &Tower, power: i32) -> Vec<Wallet> {
    let fixed = f47_treasury::PRIOR_YELLOWS
        .iter()
        .filter(|p| p.floor <= BLUE.floor);
    if !fixed.clone().all(|&p| vacant(t, p)) {
        return vec![];
    }
    let y = fixed.count() as i64;
    let mut v = vec![];
    if vacant(t, site(43, 0, 7)) {
        v.push((y, 1));
    }
    if let Some(extra) = f47_treasury::no_blue_crossing(t, base, power) {
        v.push((y + extra, 0));
    }
    v
}
/// Price both F46 journeys in one possible order. The pre-Key board has
/// the entire spend reclosed (and any not-yet-introduced door unavailable).
/// A transfer to F47 precedes *all* of its refunds, east as well as west.
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
struct Itinerary {
    transfer_before: Option<Wallet>,
    pocket: Wallet,
    transfer_after: Wallet,
}
impl Itinerary {
    fn choices(
        t: &Tower,
        post: &[(f46_passage::Mask, f46_passage::Mask)],
        needs_f47: bool,
        use_above: bool,
    ) -> Vec<Self> {
        let exits = Berth::Upstairs.routes(t).collect::<Vec<_>>();
        let mut plans = Vec::new();
        for key in Berth::Treasury.routes(t) {
            let cost = key.additional(Default::default());
            if !needs_f47 && !use_above {
                plans.push(Self {
                    transfer_before: None,
                    pocket: cost,
                    transfer_after: (0, 0),
                });
            }
            for &(exit, paid) in post {
                if needs_f47 && !use_above {
                    plans.push(Self {
                        transfer_before: None,
                        pocket: cost,
                        transfer_after: paid.additional(key),
                    });
                }
                if exits.contains(&exit) {
                    if use_above {
                        // The Key was spent on F47+; we must already have
                        // paid both physical journeys before any bulk change
                        // or later reward, in either actual pre-use order.
                        plans.push(Self {
                            transfer_before: None,
                            pocket: key.union(exit).additional(Default::default()),
                            transfer_after: (0, 0),
                        });
                    }
                    plans.push(Self {
                        transfer_before: Some(exit.additional(Default::default())),
                        pocket: key.additional(exit),
                        transfer_after: (0, 0),
                    });
                }
            }
        }
        let mut seen = HashSet::new();
        plans.retain(|p| seen.insert(*p));
        plans
    }
}
fn feasible(
    pre: &SourcesAt,
    post: &SourcesAt,
    cross: Vec<crossing::Path>,
    prison: bool,
    can_visit: bool,
    goal: Option<&f47_treasury::Goal>,
    plans: &[Itinerary],
) -> bool {
    cross.into_iter().any(|p| {
        plans
            .iter()
            .any(|&journey| feasible_on(pre, post, p, prison, can_visit, goal, journey))
    })
}
fn feasible_on(
    pre: &SourcesAt,
    post: &SourcesAt,
    path: crossing::Path,
    prison: bool,
    can_visit: bool,
    goal: Option<&f47_treasury::Goal>,
    journey: Itinerary,
) -> bool {
    let later_loose = Visit::gain((post.loose.0 - pre.loose.0, post.loose.1 - pre.loose.1));
    let pocket = Visit::toll((journey.pocket.0, journey.pocket.1 + 1));
    let west = Visit::toll((1, 1)); // NW_YELLOW and NW_BLUE; east payments carry their identity.
    let loose = (pre.loose.0, pre.loose.1 - i64::from(prison));
    let pre_bank = if journey.transfer_before.is_some() {
        pre.after_crossing()
    } else {
        pre.trades.clone()
    };
    let mut post_mainland = post.trades.clone();
    let mut post_bank = post.after_crossing();
    if path.after.delta != (0, 0) {
        post_bank.option(14, path.after);
        post_mainland.option(14, path.after);
    }
    let mut after = HashMap::new();
    let mut at_mouth = HashMap::new();
    let mut mainland = HashMap::new();
    let mut solved = HashSet::new();
    let mut attempted = HashSet::new();
    let mut phase_two = HashSet::new();
    let prefixes = pre.trades.visits(0);
    for first in prefixes {
        let Some(gross) = first.apply(loose) else {
            continue;
        };
        let Some(f46) = path
            .prior
            .then(Visit::toll(journey.transfer_before.unwrap_or_default()))
            .apply(gross)
        else {
            continue;
        };
        for &east in at_mouth
            .entry(first.mask)
            .or_insert_with(|| pre_bank.visits(first.mask))
            .iter()
        {
            let Some(before_key) = east.apply(f46) else {
                continue;
            };
            if !phase_two.insert((east.mask, before_key)) {
                continue;
            }
            if let Some(paid) = pocket.then(later_loose).apply(before_key) {
                let Some(g) = goal else { return true };
                // A first post-Key transfer might require an earlier
                // mainland seller, never a rebate waiting on F47.
                let directly = [Visit {
                    mask: east.mask,
                    ..Visit::default()
                }];
                let supplies = if journey.transfer_after == (0, 0) {
                    directly.as_slice()
                } else {
                    mainland
                        .entry(east.mask)
                        .or_insert_with(|| post_mainland.visits(east.mask))
                        .as_slice()
                };
                for &supply in supplies {
                    let Some(arrived) =
                        supply.then(Visit::toll(journey.transfer_after)).apply(paid)
                    else {
                        continue;
                    };
                    for v in after
                        .entry(supply.mask)
                        .or_insert_with(|| post_bank.visits(supply.mask))
                        .iter()
                    {
                        if v.mask & EAST_PREFIX == EAST_PREFIX
                            && let Some((y, b)) = v.then(west).apply(arrived)
                            && solved.insert((y, b))
                            && g.funded_from(y, b)
                        {
                            return true;
                        }
                    }
                }
            }
            let Some(g) = goal.filter(|_| can_visit && east.mask & EAST_PREFIX == EAST_PREFIX)
            else {
                continue;
            };
            let Some((y, b)) = west.apply(before_key) else {
                continue;
            };
            // If a F47 refund is indispensable, first physically leave its
            // room. That old credit may pay a seller or F46, never itself.
            for old in pre_bank.visits(east.mask) {
                for &new in after
                    .entry(old.mask)
                    .or_insert_with(|| post_bank.visits(old.mask))
                    .iter()
                {
                    let bridge = old.then(pocket).then(later_loose).then(new);
                    if attempted.insert((y, b, bridge.need, bridge.delta))
                        && g.via_master_key(y, b, bridge.need, bridge.delta)
                    {
                        return true;
                    }
                }
            }
        }
    }
    false
}
/// A single funding owner for the earlier physical F46 transfer and any
/// genuinely returned F47 refunds. The local search spends named gates once.
fn passage_funded(
    pre: &SourcesAt,
    post: &SourcesAt,
    cross: Vec<crossing::Path>,
    prison: bool,
    goal: &super::super::f47_passage::Goal,
    plans: &[Itinerary],
) -> bool {
    let loose = (pre.loose.0, pre.loose.1 - i64::from(prison));
    let later = Visit::gain((post.loose.0 - pre.loose.0, post.loose.1 - pre.loose.1));
    let mut direct = BTreeSet::new();
    let mut excursions = BTreeSet::new();
    for path in cross {
        let mut after = post.trades.clone();
        if path.after.delta != (0, 0) {
            after.option(14, path.after)
        }
        let mut options = HashMap::new();
        for first in pre.trades.visits(0) {
            let Some(gross) = first.apply(loose) else {
                continue;
            };
            let Some(before) = path.prior.apply(gross) else {
                continue;
            };
            for plan in plans {
                let buy = Visit::toll((plan.pocket.0, plan.pocket.1 + 1)).then(later);
                if let Some(exit) = plan.transfer_before {
                    let Some(start) = Visit::toll(exit).apply(before) else {
                        continue;
                    };
                    for old in pre.trades.visits(first.mask) {
                        for &new in options
                            .entry(old.mask)
                            .or_insert_with(|| after.visits(old.mask))
                            .iter()
                        {
                            let bridge = old
                                .then(buy)
                                .then(new)
                                .then(Visit::toll(plan.transfer_after));
                            excursions.insert((start, bridge.need, bridge.delta));
                        }
                    }
                } else {
                    for &v in options
                        .entry(first.mask)
                        .or_insert_with(|| after.visits(first.mask))
                        .iter()
                    {
                        if let Some(w) = buy
                            .then(v)
                            .then(Visit::toll(plan.transfer_after))
                            .apply(before)
                        {
                            direct.insert(w);
                        }
                    }
                }
            }
        }
    }
    // More loose keys never forbid a path. Discard strictly dominated real
    // direct wallets, not the costs of different, unearned excursions.
    let mut max_b = -1;
    for &w in direct.iter().rev() {
        if w.1 > max_b {
            max_b = w.1;
            if goal.possible(w, None) {
                return true;
            }
        }
    }
    excursions
        .into_iter()
        .rev()
        .any(|(w, n, d)| goal.possible(w, Some((n, d))))
}
pub(in crate::game::tower) fn witness(
    t: &mut Tower,
    base: &Tower,
    src: Sources,
    prison: bool,
    power: i32,
    pre43: i32,
    goals: (
        Option<&f47_treasury::Goal>,
        Option<&super::super::f47_passage::Goal>,
    ),
) -> bool {
    let (goal, passage) = goals;
    let modern = down_flyer::wing::active(t);
    let post = sources_at(t, base, &src, power, pre43, modern);
    let post_exits = Berth::Upstairs
        .routes(t)
        .map(|m| (m, m.paid(t)))
        .collect::<Vec<_>>();
    let receipt = t.master_key.take();
    let earlier = |t: &mut Tower| {
        let pre = sources_at(t, base, &src, power, pre43, modern);
        let ascent = receipt.as_ref().is_none_or(|u| {
            let f = u.origin.floor;
            f >= 46
                || f == 44
                || exits_to(t, f, if f == 43 { 45 } else { f + 1 }, &region(t, f, None))
        });
        let fixed = f47_treasury::PRIOR_YELLOWS
            .iter()
            .filter(|p| p.floor <= BLUE.floor)
            .all(|&p| vacant(t, p));
        if !ascent || !fixed {
            return false;
        }
        let plans = Itinerary::choices(
            t,
            &post_exits,
            goal.is_some() || passage.is_some(),
            receipt
                .as_ref()
                .is_some_and(|u| u.origin.floor > BLUE.floor),
        );
        if plans.is_empty() {
            return false;
        }
        let can_visit = f47_treasury::rooted(t);
        let basic = crossing(t, base, pre43)
            .into_iter()
            .map(crossing::Path::from)
            .collect();
        if let Some(g) = passage {
            return passage_funded(&pre, &post, basic, prison, g, &plans)
                || passage_funded(
                    &pre,
                    &post,
                    crossing::alternatives(t, base, pre43, receipt.as_ref()),
                    prison,
                    g,
                    &plans,
                );
        }
        feasible(&pre, &post, basic, prison, can_visit, goal, &plans)
            || feasible(
                &pre,
                &post,
                crossing::alternatives(t, base, pre43, receipt.as_ref()),
                prison,
                can_visit,
                goal,
                &plans,
            )
    };
    let fits = match &receipt {
        Some(u) => u.before(t, earlier),
        None => earlier(t),
    };
    t.master_key = receipt;
    fits
}

#[cfg(test)]
pub(in crate::game::tower) fn verify_cash_and_named_order(
    t: &Tower,
    base: &Tower,
    goal: &f47_treasury::Goal,
) {
    use crate::game::{PlayerStats, jar};
    assert!(liquid(t) && !liquid(base));
    assert_eq!(east_rebates(t, base, 242), [Some(1), Some(2)]);
    assert_eq!(east_rebates(t, base, 130), [Some(1), None]); // no post-Jade High kill loan
    assert_eq!(east_rebates(t, base, 90), [Some(0), None]); // first Bat guards the middle key

    let chapter: serde_json::Value =
        serde_json::from_str(include_str!("../../../../assets/data/captain_chapter.json")).unwrap();
    let earned = chapter["guards"]
        .as_array()
        .unwrap()
        .iter()
        .chain([&chapter["captain"]])
        .map(|v| {
            let at: TilePos = serde_json::from_value(v["from"].clone()).unwrap();
            match base.floor(10).get(at) {
                Some(Tile::Enemy(e)) => {
                    assert_eq!(v["id"].as_u64(), Some(e.id.into()));
                    e.stats.gold
                }
                _ => panic!("missing mandatory F10 roster member"),
            }
        })
        .sum::<i32>();
    assert_eq!(earned, 82);
    let initial = PlayerStats {
        gold: earned,
        ..Default::default()
    };
    let mut modeled = initial;
    jar::replay_fire(&mut modeled, 91, 51);
    assert_eq!(
        modeled,
        PlayerStats {
            gold: 83,
            ..initial
        }
    );
    let pool = |loose| SourcesAt {
        loose,
        trades: Collections::default(),
        east: [Some(0), Some(0)],
    };
    let direct = [
        Itinerary {
            transfer_before: None,
            pocket: (2, 0),
            transfer_after: (0, 0),
        },
        Itinerary {
            transfer_before: Some((1, 0)),
            pocket: (1, 0),
            transfer_after: (0, 0),
        },
    ];
    // Earning a real F47 upper-route refund before F46 costs its northwest
    // Blue first. A subsequently available extra Blue/shortcut is not a loan.
    assert!(!feasible(
        &pool((16, 1)),
        &pool((16, 2)),
        vec![(8, 1).into()],
        false,
        true,
        Some(goal),
        &direct
    ));
    assert!(feasible(
        &pool((16, 2)),
        &pool((16, 2)),
        vec![(8, 1).into()],
        false,
        true,
        Some(goal),
        &direct
    ));
    assert!(!feasible(
        &pool((16, 2)),
        &pool((16, 2)),
        vec![(8, 1).into()],
        false,
        false,
        Some(goal),
        &direct
    ));
    assert!(feasible(
        &pool((16, 2)),
        &pool((16, 3)),
        vec![(8, 1).into()],
        false,
        false,
        Some(goal),
        &direct
    ));
}

#[cfg(test)]
pub(in crate::game::tower) fn old_ground_credits(
    t: &Tower,
    base: &Tower,
    sites: &[Location],
) -> i64 {
    let src = Sources(sites.iter().map(|&s| (s, (1, 0), false)).collect());
    sources_at(t, base, &src, 242, 242, down_flyer::wing::active(t))
        .loose
        .0
}

#[cfg(test)]
mod passages {
    use super::*;

    #[test]
    fn treasury_is_not_yet_a_transfer_and_overlapping_yellows_are_paid_once() {
        let mut t = Tower::bundled().unwrap();
        t.vampire = vampire::Phase::Complete; // materialize the real linked F45 stair
        let w = wizard::WARD_GATE;
        let c = f46_passage::CONNECTOR;
        let s = wizard::SYMMETRY_GATE;
        let e = f46_passage::EAST;
        for p in [site(46, 10, 8), site(46, 10, 6), w, wizard::WARD_POTION, c] {
            t.clear(p);
        }
        let exits = |t: &Tower| {
            Berth::Upstairs
                .routes(t)
                .map(|m| (m, m.paid(t)))
                .collect::<Vec<_>>()
        };
        let fits = |t: &Tower, y, use_above| {
            let bank = SourcesAt {
                loose: (y, 1),
                trades: Default::default(),
                east: [Some(1), Some(2)],
            };
            let plans = Itinerary::choices(t, &exits(t), false, use_above);
            feasible(
                &bank,
                &bank,
                vec![(0, 0).into()],
                false,
                false,
                None,
                &plans,
            )
        };
        assert!(fits(&t, 3, false));
        // Even a settled spend on another floor must use its original F46
        // route era. A later hand-opened C was not an old acquisition path.
        let floor39 = site(39, 3, 1);
        t.clear(floor39);
        let mut receipt = Use {
            origin: site(39, 9, 0),
            catalogue: Catalogue::Original,
            doors: vec![floor39.at],
        };
        let treasury = |t: &mut Tower| Berth::Treasury.routes(t).next().is_some();
        assert!(!receipt.before(&mut t, treasury));
        receipt.catalogue = Catalogue::WithConnector;
        assert!(receipt.before(&mut t, treasury));
        assert!(!fits(&t, 100, true)); // treasure and future upper landings aren't an F46 route.
        t.clear(s);
        assert!(!fits(&t, 3, true)); // no later F47 refund can pay the original transfer.
        assert!(fits(&t, 4, true)); // W and C paid once across both routes, not twice.
        let actual = Itinerary::choices(&t, &exits(&t), true, false);
        assert!(actual.contains(&Itinerary {
            transfer_before: None,
            pocket: (3, 0),
            transfer_after: (1, 0)
        }));
        assert!(actual.contains(&Itinerary {
            transfer_before: Some((4, 0)),
            pocket: (0, 0),
            transfer_after: (0, 0)
        }));
        t.clear(e);
        assert!(!fits(&t, 2, true));
        assert!(fits(&t, 3, true)); // direct E already paid only once for E+S treasury and E transfer.
    }
    #[test]
    fn northern_ingress_prices_each_color_once_and_a_later_blue_is_not_an_earlier_one() {
        let mut t = Tower::bundled().unwrap();
        t.vampire = vampire::Phase::Complete;
        let nw = wizard::north_room::SOUTH;
        for p in [
            site(46, 10, 6),
            wizard::WARD_GATE,
            wizard::WARD_POTION,
            f46_passage::CONNECTOR,
            wizard::SYMMETRY_GATE,
            crate::game::jar::GOLDEN_GATE,
            wizard::north_room::GATE,
            nw,
            wizard::north_room::APPRENTICE,
            site(46, 8, 7),
        ] {
            t.clear(p)
        }
        // A still-anchored High cannot be the sole first north crossing.
        assert!(Berth::Upstairs.routes(&t).next().is_none());
        let body = *t.floor(46).get(wizard::north_room::ANCHOR.at).unwrap();
        t.clear(wizard::north_room::ANCHOR);
        t.set(wizard::north_room::PIN, body);
        let exits = |t: &Tower| {
            Berth::Upstairs
                .routes(t)
                .map(|m| (m, m.paid(t)))
                .collect::<Vec<_>>()
        };
        let plans = Itinerary::choices(&t, &exits(&t), true, false);
        // Pocket via W+C: two local Ys + two northern Ys and Golden B.
        // The same route's later transfer needs only the remaining symmetry Y.
        assert!(plans.contains(&Itinerary {
            transfer_before: None,
            pocket: (4, 1),
            transfer_after: (1, 0)
        }));
        assert!(plans.contains(&Itinerary {
            transfer_before: Some((5, 1)),
            pocket: (0, 0),
            transfer_after: (0, 0)
        }));
        let bank = |blue| SourcesAt {
            loose: (20, blue),
            trades: Default::default(),
            east: [Some(1), Some(2)],
        };
        let p = Itinerary::choices(&t, &exits(&t), false, false);
        assert!(!feasible(
            &bank(1),
            &bank(2),
            vec![(0, 0).into()],
            false,
            false,
            None,
            &p
        ));
        assert!(feasible(
            &bank(2),
            &bank(2),
            vec![(0, 0).into()],
            false,
            false,
            None,
            &p
        ));
        let old = Use {
            origin: site(39, 9, 0),
            catalogue: Catalogue::WithConnector,
            doors: vec![site(39, 3, 1).at],
        };
        assert!(!old.before(&mut t, |t| Berth::Upstairs.routes(t).next().is_some()));
        let use_s = Use {
            origin: site(46, 10, 9),
            catalogue: Catalogue::WithNorthwest,
            doors: vec![nw.at],
        };
        assert!(!use_s.before(&mut t, |t| Berth::Treasury.routes(t).next().is_some()));
        t.master_key = Some(use_s);
        assert!(
            exits(&t)
                .iter()
                .any(|(raw, paid)| raw.additional(Default::default()) == (5, 1)
                    && paid.additional(Default::default()) == (4, 1))
        );
    }
}
