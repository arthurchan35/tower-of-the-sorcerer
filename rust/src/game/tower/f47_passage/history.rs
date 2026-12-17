//! Replay this floor's monotone contacts, not the campaign. The physical state
//! and payer are kept together: two independent cheapest paths cannot finance
//! each other. Only contacts in the actual sparse save can be taken.
use super::*;
use crate::game::{ItemKind, earthquake, pickaxe_cache, tower::master_key};
use std::collections::HashSet;
type Wallet = (i64, i64);
#[derive(Clone, Copy, Default, Eq, PartialEq, Ord, PartialOrd, Hash)]
struct State {
    p: u8,
    bodies: [u8; 3],
    mask: u32,
    kit: u8,
    upper: bool,
    jade: bool,
    shop_trip: bool,
    acquired: bool,
    used: bool,
    current: bool,
}
const NO: u8 = 121;
fn enc(p: TilePos) -> u8 {
    (p.col * 11 + p.row) as u8
}
fn pos(n: u8) -> TilePos {
    TilePos::new(i32::from(n / 11), i32::from(n % 11))
}
fn decode(a: [u8; 3]) -> Bodies {
    Bodies(a.map(|x| (x != NO).then(|| pos(x))))
}
fn encode(b: Bodies) -> [u8; 3] {
    b.0.map(|p| p.map_or(NO, enc))
}
pub(in crate::game::tower) struct Goal {
    floor: Floor,
    bits: [u32; 121],
    mask: u32,
    body: [u8; 3],
    hero: Location,
    upper: bool,
    power: i32,
    goal_kit: u8,
    shield: Option<ShieldSource>,
    jade: bool,
    shop_bomb: bool,
    bomb: bool,
    merchant_stays: bool,
    use_key: Option<master_key::Use>,
    yellow_doors: u32,
    blue_doors: u32,
    ys: u32,
    bs: u32,
    attack: u32,
}
/// Earliest available Flyer payment for a real excursion from the lower
/// root. A later earthquake Red, F49 prize, or F25 award dated after it
/// cannot buy the armor for the contact that first unlocks that source.
struct ShieldSource {
    roster: bool,
    /// [ordinary / visited upper][before / after returning from the shop].
    red: [[bool; 2]; 2],
    elite_def: i32,
    upper_attack: i32,
}
impl ShieldSource {
    fn read(t: &Tower, base: &Tower, stats: &PlayerStats) -> Self {
        use crate::game::{archmage::Epoch::*, demon, flyer};
        let open = |s: Location| t.floor(s.floor).get(s.at).is_none();
        let gate = open(wizard::RED_GATE);
        let prize = demon::red_claimed(t);
        let quake = t.earthquake.and_then(earthquake::Scroll::red);
        let f25 = t.archmage;
        // validate_red_balance already verified this complete purse. Reverse
        // only optional terminal tolls and the three explicitly dated grants.
        let mainland = i64::from(stats.red_keys)
            + crate::game::tower::checkpoint::optional_red_tolls(t)
            + i64::from(gate)
            - i64::from(prize)
            - i64::from(quake.is_some())
            - f25.map_or(0, |r| r.net_until(AfterF49Prize));
        let pre_gate = mainland
            + f25.map_or(0, |r| r.net_until(BeforeF49))
            + i64::from(quake.is_some_and(|c| c.epoch <= BeforeF49));
        let mut red = [[false; 2]; 2];
        for (upper, options) in red.iter_mut().enumerate() {
            for (shop, allowed) in options.iter_mut().enumerate() {
                let mut cash = mainland;
                for date in [BeforeF49, AfterF49Gate, AfterF49Prize] {
                    if date == AfterF49Gate {
                        if upper == 0 || !gate || cash < 1 {
                            break;
                        }
                        cash -= 1;
                    } else if date == AfterF49Prize {
                        if !prize {
                            break;
                        }
                        cash += 1;
                    }
                    let late = quake.filter(|c| c.epoch == date && shop != 0);
                    cash += i64::from(late.is_some_and(|c| !c.after_f25));
                    if let Some(r) = f25 {
                        if date == BeforeF49 && r.paid < date {
                            cash += r.net_until(date);
                        } else {
                            if r.paid == date {
                                if cash < 1 {
                                    break;
                                }
                                cash -= 1;
                            }
                            cash += r
                                .claims()
                                .into_iter()
                                .flatten()
                                .filter(|d| *d == date)
                                .count() as i64;
                        }
                    }
                    cash += i64::from(late.is_some_and(|c| c.after_f25));
                    // If the F49 prize is the second Red, paying the Flyer
                    // with the first would leave that prize behind its own toll.
                    *allowed |= open(flyer::RED)
                        && cash > 0
                        && (date != BeforeF49 || !gate || pre_gate >= 2);
                }
            }
        }
        let guard = flyer::GUARDS[0];
        let Some(Tile::Enemy(elite)) = base.floor(guard.floor).get(guard.at) else {
            unreachable!("validated F44 guard")
        };
        let elite_def = elite.stats.defense;
        let upper_attack = [48, 49]
            .into_iter()
            .map(|floor| {
                base.floor(floor)
                    .iter()
                    .filter_map(|(p, tile)| match tile {
                        Tile::Item(ItemKind::AttackGem(n)) if t.floor(floor).get(p).is_none() => {
                            Some(*n)
                        }
                        _ => None,
                    })
                    .sum::<i32>()
            })
            .sum::<i32>()
            + demon::capture(t)
                .ok()
                .flatten()
                .map_or(0, |d| d.attack_gain());
        Self {
            roster: wizard::west_seal::cleared_seals(t),
            red,
            elite_def,
            upper_attack,
        }
    }
    fn available(&self, s: State, power: i32) -> bool {
        power - i32::from(!s.upper) * self.upper_attack > self.elite_def
            && (self.roster || self.red[usize::from(s.upper)][usize::from(s.shop_trip)])
    }
}
impl Goal {
    pub(in crate::game::tower) fn read(
        t: &Tower,
        base: &Tower,
        hero: Location,
        stats: &PlayerStats,
        upper: bool,
        sacred: bool,
    ) -> Self {
        let floor = base.floor(47).clone();
        let mut positions: Vec<_> = floor
            .iter()
            .filter(|(p, v)| {
                !Bodies::ANCHORS.iter().any(|s| s.at == *p)
                    && matches!(
                        v,
                        Tile::Enemy(_) | Tile::Door(_) | Tile::Item(_) | Tile::Story(_)
                    )
            })
            .collect();
        positions.sort_unstable_by_key(|(p, _)| *p);
        let final_floor = t.floor(47);
        let b = Bodies::read(final_floor);
        let mut mask = 0;
        let mut bits = [0u32; 121];
        let (mut yellow_doors, mut blue_doors, mut ys, mut bs, mut attack) = (0, 0, 0, 0, 0);
        assert!(
            positions.len() < 32,
            "F47 receipt exceeds its compact role mask"
        );
        for (i, (p, &tile)) in positions.into_iter().enumerate() {
            let bit = 1 << i;
            bits[enc(p) as usize] = bit;
            if b.has(p) || final_floor.get(p) != Some(&tile) {
                mask |= bit
            }
            match tile {
                Tile::Door(DoorColor::Yellow) => yellow_doors |= bit,
                Tile::Door(DoorColor::Blue) => blue_doors |= bit,
                Tile::Item(ItemKind::YellowKey) => ys |= bit,
                Tile::Item(ItemKind::BlueKey) => bs |= bit,
                Tile::Item(ItemKind::AttackGem(_)) => attack |= bit,
                _ => {}
            }
        }
        let jade = t.floor(48).get(pickaxe_cache::SWORD.at).is_none();
        let power = stats.attack
            - 3 * (mask & attack).count_ones() as i32
            - i32::from(jade) * pickaxe_cache::JADE_BONUS;
        Self {
            floor,
            bits,
            mask,
            body: encode(b),
            hero,
            upper,
            power,
            shield: sacred.then(|| ShieldSource::read(t, base, stats)),
            goal_kit: if stats.shield == Some(Shield::SacredShield) {
                1
            } else if sacred {
                2
            } else {
                0
            },
            jade,
            shop_bomb: t.bomb_use.is_some() && t.pickaxe_breach != Some(pickaxe_cache::NORTHWEST),
            bomb: t.bomb_use.is_some(),
            merchant_stays: final_floor.get(earthquake::COUNTER.at).is_some(),
            use_key: t.master_key.clone(),
            yellow_doors,
            blue_doors,
            ys,
            bs,
            attack,
        }
    }
    fn bit(&self, p: TilePos) -> u32 {
        self.bits[enc(p) as usize]
    }
    pub(super) fn saved_y(&self) -> i64 {
        (self.ys & self.mask).count_ones().into()
    }
    fn underlying(&self, p: TilePos, mask: u32) -> Option<Tile> {
        if Bodies::ANCHORS.iter().any(|s| s.at == p) {
            return None;
        }
        if mask & self.bit(p) != 0 && !(p == earthquake::COUNTER.at && self.merchant_stays) {
            None
        } else {
            self.floor.get(p).copied()
        }
    }
    fn bulk_mask(&self) -> u32 {
        self.use_key
            .as_ref()
            .filter(|u| u.origin.floor == 47)
            .map_or(0, |u| u.doors.iter().fold(0, |m, &p| m | self.bit(p)))
    }
    fn initial() -> State {
        State {
            p: enc(ENTRY.at),
            bodies: Bodies::ANCHORS.map(|a| enc(a.at)),
            ..Default::default()
        }
    }
    fn expanded(&self, s: State) -> bool {
        let east = s.bodies[2];
        s.mask & (self.bit(WEST_Y.at) | self.bit(SLIME.at)) != 0
            || s.bodies[0] != enc(WEST.at)
            || east != NO && east != enc(high::ANCHOR.at) && east != enc(high::PIN.at)
    }
    // Old uses were authorized from the lower root without crossing any
    // mutable berth, even if an original caster had already been defeated.
    // Recheck that policy on the *earlier*, not the final, actor board.
    fn legacy_key_ground(&self, s: State, u: &master_key::Use) -> bool {
        let b = decode(s.bodies);
        let mut q = vec![ENTRY.at];
        let mut seen = [false; 121];
        seen[enc(ENTRY.at) as usize] = true;
        while let Some(p) = q.pop() {
            if p == u.origin.at {
                return true;
            }
            for n in neighbors(p) {
                let i = enc(n) as usize;
                if !seen[i]
                    && !u.mutable_ground(Location { at: n, ..ENTRY })
                    && !b.has(n)
                    && self.underlying(n, s.mask).is_none()
                {
                    seen[i] = true;
                    q.push(n)
                }
            }
        }
        false
    }
    fn landing(&self, s: State) -> Option<TilePos> {
        landing_for(decode(s.bodies), s.mask & self.bit(wizard::NW_BLUE.at) != 0).map(|p| p.at)
    }
    fn success(&self, s: State) -> bool {
        let end = if self.hero.floor == 47 {
            enc(self.hero.at)
        } else if matches!(self.hero.floor, 48 | 49) {
            let Some(p) = self.landing(s) else {
                return false;
            };
            enc(p)
        } else {
            enc(ENTRY.at)
        };
        s.current
            && s.p == end
            && s.mask == self.mask
            && s.bodies == self.body
            && s.kit == self.goal_kit
            && (!self.upper || s.upper)
            && (!self.jade || s.jade)
            && s.acquired
            && (self.use_key.is_none() || s.used)
    }
    /// `trip`: optional genuine later F46 excursion, exercisable only from the
    /// original lower landing. Its pre-deposit and net change include the
    /// *same* witnesses for the outer transfers and funded mainland supplies.
    pub(in crate::game::tower) fn possible(
        &self,
        bank: Wallet,
        trip: Option<(Wallet, Wallet)>,
    ) -> bool {
        let net = trip.map_or((0, 0), |(_, d)| d);
        let hand = self.mask & !self.bulk_mask();
        if bank.0 < 0
            || bank.1 < 0
            || bank.0 + net.0 + self.saved_y() < i64::from((hand & self.yellow_doors).count_ones())
            || bank.1 + net.1 + i64::from((self.mask & self.bs).count_ones())
                < i64::from((hand & self.blue_doors).count_ones())
            || matches!(self.hero.floor, 48 | 49)
                && landing_for(
                    decode(self.body),
                    self.mask & self.bit(wizard::NW_BLUE.at) != 0,
                )
                .is_none()
        {
            return false;
        }
        let mut initial = Self::initial();
        initial.acquired = trip.is_none();
        let bulk = self.bulk_mask();
        let mut seen = HashSet::new();
        let mut queue = BinaryHeap::new();
        let push = |s: State, queue: &mut BinaryHeap<_>, seen: &mut HashSet<_>| {
            if seen.insert(s) {
                // Prefer satisfying a real pending contact. This is only search
                // order; a less profitable independent route is never discarded.
                let goals = (self.mask & !s.mask).count_ones()
                    + (0..3).filter(|&i| s.bodies[i] != self.body[i]).count() as u32
                    + u32::from(self.upper && !s.upper)
                    + u32::from(!s.acquired)
                    + u32::from(self.use_key.is_some() && !s.used)
                    + u32::from(self.jade && !s.jade)
                    + u32::from(s.kit != self.goal_kit);
                queue.push((Reverse(goals), s));
            }
        };
        push(initial, &mut queue, &mut seen);
        while let Some((_, s)) = queue.pop() {
            if self.success(s) {
                return true;
            }
            let p = pos(s.p);
            let b = decode(s.bodies);
            let old = !s.current;
            // A legacy save can upgrade at its then-current, ordinary square.
            // This is one-way; no newly available contact can fund an old use.
            if old && (s.used || self.use_key.as_ref().is_none_or(|u| u.includes_passage())) {
                push(State { current: true, ..s }, &mut queue, &mut seen);
            }
            let muted = |p| old && [WEST.at, SLIME.at, WEST_Y.at].contains(&p);
            let spending = s.mask & !(if s.used { bulk } else { 0 });
            let adjust = trip.filter(|_| s.acquired).map_or((0, 0), |(_, d)| d);
            let cash = (
                bank.0 + adjust.0 + i64::from((self.ys & s.mask).count_ones())
                    - i64::from((spending & self.yellow_doors).count_ones()),
                bank.1 + adjust.1 + i64::from((self.bs & s.mask).count_ones())
                    - i64::from((spending & self.blue_doors).count_ones()),
            );
            let power = self.power
                + 3 * (s.mask & self.attack).count_ones() as i32
                + i32::from(s.jade) * pickaxe_cache::JADE_BONUS;
            let free =
                |q: TilePos, state: State| !muted(q) && self.underlying(q, state.mask).is_none();
            if p == ENTRY.at {
                if s.kit < self.goal_kit
                    && (s.kit > 0 || self.shield.as_ref().is_some_and(|k| k.available(s, power)))
                {
                    push(
                        State {
                            kit: s.kit + 1,
                            ..s
                        },
                        &mut queue,
                        &mut seen,
                    )
                }
                if !s.acquired && trip.is_some_and(|(need, _)| cash.0 >= need.0 && cash.1 >= need.1)
                {
                    push(
                        State {
                            acquired: true,
                            ..s
                        },
                        &mut queue,
                        &mut seen,
                    )
                }
                if (self.shop_bomb || self.shield.is_some())
                    && !s.shop_trip
                    && s.mask & self.bit(earthquake::COUNTER.at) != 0
                {
                    push(
                        State {
                            shop_trip: true,
                            ..s
                        },
                        &mut queue,
                        &mut seen,
                    )
                }
            }
            if s.acquired
                && !s.used
                && let Some(u) = &self.use_key
                && (s.current || !u.includes_passage())
            {
                let reachable = match u.origin.floor {
                    47 => {
                        p == u.origin.at
                            && !u.mutable_ground(u.origin)
                            && (u.includes_passage() && self.expanded(s)
                                || self.legacy_key_ground(s, u))
                    }
                    48 | 49 => s.upper && self.landing(s) == Some(p),
                    _ => p == ENTRY.at,
                };
                if reachable {
                    let plain = self.bit(SOUTH_Y.at)
                        | if u.includes_passage() {
                            self.bit(WEST_Y.at)
                        } else {
                            0
                        };
                    if u.origin.floor != 47 || (plain & !s.mask) == bulk {
                        push(
                            State {
                                used: true,
                                mask: s.mask | bulk,
                                ..s
                            },
                            &mut queue,
                            &mut seen,
                        )
                    }
                }
            }
            for q in neighbors(p) {
                if q == FOOT.at {
                    if old && !(s.bodies[2] == NO && s.mask & self.bit(wizard::NW_BLUE.at) != 0) {
                        continue;
                    }
                    let dest = self.landing(s).filter(|&d| d == PRIMARY.at || p == d);
                    if let Some(dest) = dest {
                        push(
                            State {
                                p: enc(dest),
                                upper: true,
                                ..s
                            },
                            &mut queue,
                            &mut seen,
                        );
                        if self.jade {
                            push(
                                State {
                                    p: enc(dest),
                                    upper: true,
                                    jade: true,
                                    ..s
                                },
                                &mut queue,
                                &mut seen,
                            )
                        }
                    }
                    continue;
                }
                if muted(q) {
                    continue;
                }
                let mut n = State { p: enc(q), ..s };
                if let Some(i) = b.0.iter().position(|z| *z == Some(q)) {
                    if self.body[i] != NO {
                        continue;
                    }
                    if i == 2 && self.bomb {
                        let changed = self.expanded(s);
                        if (!self.shop_bomb || s.shop_trip)
                            && high::cardinal_bomb(p, q, !old && changed)
                        {
                            n.p = s.p;
                            n.bodies[2] = NO;
                            push(n, &mut queue, &mut seen)
                        }
                        continue;
                    }
                    let Some(Tile::Enemy(e)) = self.floor.get(Bodies::ANCHORS[i].at) else {
                        continue;
                    };
                    if power <= e.stats.defense {
                        continue;
                    }
                    n.bodies[i] = NO;
                } else if let Some(tile) = self.underlying(q, s.mask) {
                    let bit = self.bit(q);
                    if bit == 0 || self.mask & bit == 0 || s.mask & bit != 0 {
                        continue;
                    }
                    let loc = Location { at: q, ..ENTRY };
                    match tile {
                        Tile::Door(c) => {
                            if bulk & bit != 0
                                || match c {
                                    DoorColor::Yellow => cash.0 < 1,
                                    DoorColor::Blue => cash.1 < 1,
                                    DoorColor::Red => true,
                                }
                            {
                                continue;
                            }
                            if [
                                f47_treasury::YELLOW,
                                f47_treasury::BLUE,
                                f47_treasury::UPPER,
                            ]
                            .contains(&loc)
                                && !f47_treasury::payer(loc, p)
                            {
                                continue;
                            }
                            if loc == f47_treasury::UPPER {
                                n.p = s.p
                            }
                            if old
                                && ((loc == wizard::NW_YELLOW && s.bodies[2] != NO)
                                    || (loc == wizard::NW_BLUE
                                        && s.mask & self.bit(wizard::NW_YELLOW.at) == 0))
                            {
                                continue;
                            }
                        }
                        Tile::Enemy(e) if power > e.stats.defense => {}
                        Tile::Item(_) => {}
                        Tile::Story(_) if loc == earthquake::COUNTER => {
                            if old
                                && (s.bodies[2] != NO
                                    || s.mask & self.bit(wizard::NW_YELLOW.at) == 0)
                            {
                                continue;
                            }
                            n.p = s.p;
                        }
                        _ => continue,
                    }
                    n.mask |= bit;
                }
                if n.p != s.p {
                    let b = decode(n.bodies);
                    let mut next = b.advance(q, s.kit == 1, |dest| free(dest, n));
                    if old {
                        next.0[0] = b.0[0]; // genuinely dormant in older catalogues
                        if !(b.0[2] == Some(high::ANCHOR.at) && q == high::APPROACH.at) {
                            next.0[2] = b.0[2]
                        }
                    }
                    n.bodies = encode(next);
                }
                push(n, &mut queue, &mut seen);
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{archmage::Epoch::BeforeF49, flyer};
    #[test]
    fn an_eventual_armor_claim_cannot_borrow_the_earthquake_red_before_its_actual_shop_trip() {
        // Exact single-Red boundary: the stated purse of zero balances the
        // removed Flyer Red, but the only credit is the explicitly late F37 key.
        let base = Tower::bundled().unwrap();
        let mut t = Tower::bundled().unwrap();
        t.clear(flyer::RED);
        t.earthquake = Some(earthquake::Scroll::SpentF37 {
            red: Some(earthquake::RedClaim {
                epoch: BeforeF49,
                after_f25: false,
            }),
        });
        let mut stats = PlayerStats {
            red_keys: 0,
            ..Default::default()
        };
        let kit = ShieldSource::read(&t, &base, &stats);
        let lower = State::default();
        let upper = State {
            upper: true,
            ..lower
        };
        for state in [lower, upper] {
            assert!(!kit.available(state, 500));
            assert!(kit.available(
                State {
                    shop_trip: true,
                    ..state
                },
                500
            ));
            assert!(!kit.available(
                State {
                    shop_trip: true,
                    ..state
                },
                kit.elite_def
            ));
        }
        stats.red_keys = 1;
        assert!(ShieldSource::read(&t, &base, &stats).available(lower, 500));
    }
}
