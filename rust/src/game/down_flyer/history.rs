//! Each original wing has one paid Blue entrance. Replay its finite upper
//! chamber from the *outside*, never from a saved hero or the caster's
//! vacated tile. Paid cells remain occupied until their own actual contact;
//! a remote Key batch is the only exception and is independently reclosed.
use super::wing::{CONNECTORS, Caster, DIRS, Role};
use super::*;
use std::collections::{HashMap, HashSet, VecDeque};
const WEST_BLUE: Location = site(4, 5);
const ROOT: [Location; 2] = [site(3, 5), site(7, 5)];
// Gate bits precede the other contacts. The same indices identify distinct
// Yellow tolls when two optional refunds share part of the paid approach.
const CONTACTS: [[Location; 8]; 2] = [
    [
        site(2, 7),
        CONNECTORS[0],
        CONNECTORS[1],
        northwest::GATE,
        site(2, 6),
        site(0, 5),
        WEST_KEY,
        northwest::POTION,
    ],
    [
        CONNECTORS[2],
        site(10, 7),
        site(10, 8),
        OUTER,
        site(8, 6),
        site(10, 5),
        EAST_KEY,
        NORTHEAST_POTION,
    ],
];
pub(in crate::game) fn owns(s: Location) -> bool {
    CONTACTS.iter().any(|xs| xs.contains(&s))
}
pub(in crate::game) fn upper_pose(s: Location) -> bool {
    s.floor == 41 && s.at.row >= 5 && (s.at.col <= 3 || s.at.col >= 7)
}
const KEY: u8 = 1 << 6;
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct State {
    hero: TilePos,
    c: Caster,
    used: u8,
    armor: u8,
}
pub(in crate::game) struct Evidence {
    pub west_key: Vec<u8>,
    pub west_fight: Vec<u8>,
    pub east_alone: Vec<u8>,
    pub east_after_west: Vec<u8>,
}
#[derive(Default)]
struct Seen {
    matched: bool,
    key: Vec<u8>,
    event: Vec<u8>,
    independent: Vec<u8>,
}
fn remember(xs: &mut Vec<u8>, cost: u8) {
    if xs.iter().any(|q| *q & cost == *q) {
        return;
    }
    xs.retain(|q| *q & cost != cost);
    xs.push(cost)
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Goal {
    SavedBoard,
    RefundPrices,
}
struct Wing<'a> {
    t: &'a Tower,
    base: &'a Tower,
    index: usize,
    all: u8,
    free: u8,
    paid: bool,
    final_c: Caster,
    hero: Location,
    power: i32,
    sacred: bool,
    wearing: Option<bool>,
    west_won: bool,
}
impl Wing<'_> {
    fn accepts(&self, p: TilePos) -> bool {
        p.in_bounds()
            && if self.index == 0 {
                p.col <= 3
            } else {
                p.col >= 7
            }
    }
    fn run(self, goal: Goal) -> Seen {
        let mut result = Seen::default();
        let side = self.index;
        let west = side == 0;
        // Pricing has nothing to contribute on an unclaimed wing. Save
        // validation still independently proves the entire occupied board.
        if goal == Goal::RefundPrices && self.all & KEY == 0 && !(west && self.west_won) {
            return result;
        }
        let root = ROOT[side].at;
        let cells = CONTACTS[side];
        let own_hero = self.hero.floor == 41 && self.accepts(self.hero.at) && self.hero.at.row >= 5;
        let desired = if west {
            if self.west_won {
                Caster {
                    role: Role::Gone,
                    body: None,
                }
            } else {
                self.final_c
            }
        } else if self.final_c.role == Role::West {
            Caster {
                role: Role::West,
                body: None,
            }
        } else {
            self.final_c
        };
        let initial = Caster {
            role: Role::West,
            body: west.then_some(WEST.at),
        };
        if !self.paid {
            result.matched = self.all == self.free
                && !own_hero
                && (desired == initial
                    || !west
                        && desired
                            == Caster {
                                role: Role::Hidden,
                                body: Some(EAST.at),
                            }
                        && self.west_won);
            return result;
        }
        let floor = self.t.floor(41);
        let body = Caster::current(self.t).body;
        let body_power = self.power > self.t.down_high.stats.defense;
        let positions: HashMap<_, _> = cells.iter().enumerate().map(|(i, p)| (p.at, i)).collect();
        // Boards are never seeded from the historical hero, even when that
        // hero currently stands *on* a paid gate or at a previously moving body.
        let origin = State {
            hero: root,
            c: initial,
            used: self.free,
            armor: 0,
        };
        let mut queue = VecDeque::from([origin]);
        let mut visited = HashSet::from([origin]);
        let mut add = |n: State, q: &mut VecDeque<State>| {
            if visited.insert(n) {
                q.push_back(n)
            }
        };
        let mut cut_exits = HashMap::new();
        while let Some(s) = queue.pop_front() {
            let cost = (s.used & !self.free) & 15;
            if s.hero == root {
                if west && s.c.role == Role::Gone {
                    remember(&mut result.event, cost)
                }
                if s.used & KEY != 0 {
                    if !west && s.c.role == Role::West {
                        remember(&mut result.independent, cost)
                    } else {
                        remember(&mut result.key, cost)
                    }
                }
                if !west && self.west_won && s.c.role == Role::West {
                    add(
                        State {
                            c: Caster {
                                role: Role::Hidden,
                                body: Some(EAST.at),
                            },
                            ..s
                        },
                        &mut queue,
                    )
                }
                if self.sacred && s.armor == 0 {
                    add(State { armor: 1, ..s }, &mut queue)
                }
                if s.armor == 1 && self.wearing != Some(true) {
                    add(State { armor: 2, ..s }, &mut queue)
                }
            }
            if goal == Goal::SavedBoard
                && s.used == self.all
                && s.c == desired
                && self
                    .wearing
                    .is_none_or(|a| !own_hero || a == (s.armor == 1))
                && (!own_hero && s.hero == root || own_hero && s.hero == self.hero.at)
            {
                result.matched = true;
                return result;
            }
            let tile = |at, used: u8| -> Option<Tile> {
                if let Some(&i) = positions.get(&at) {
                    return (used & (1 << i) == 0)
                        .then(|| self.base.floor(41).get(at).copied())
                        .flatten();
                }
                if at == EAST.at {
                    return matches!(s.c.role, Role::West | Role::Hidden).then_some(Tile::Wall);
                }
                if at == WEST.at || body == Some(at) {
                    return None;
                }
                floor.get(at).copied()
            };
            for d in DIRS {
                let p = s.hero.step(d);
                if !self.accepts(p) {
                    continue;
                }
                if !west && p == EAST.at && s.c.role == Role::Hidden {
                    add(
                        State {
                            c: Caster {
                                role: Role::East,
                                ..s.c
                            },
                            ..s
                        },
                        &mut queue,
                    );
                    continue;
                }
                if s.c.body == Some(p) {
                    if (west && self.west_won || !west && desired.role == Role::Gone)
                        && body_power
                        && matches!(s.c.role, Role::West | Role::East)
                        && (west
                            || *cut_exits.entry((p, s.used)).or_insert_with(|| {
                                // The second death erects the cut now. The paid east Blue
                                // leads to the south spine; no future fight/loot/payment can
                                // be part of reaching that actual exit from the dead body.
                                let mut seen = HashSet::from([p]);
                                let mut route = vec![p];
                                while let Some(h) = route.pop() {
                                    if h == root {
                                        return true;
                                    }
                                    for d in DIRS {
                                        let q = h.step(d);
                                        if self.accepts(q)
                                            && tile(q, s.used).is_none()
                                            && seen.insert(q)
                                        {
                                            route.push(q)
                                        }
                                    }
                                }
                                false
                            }))
                    {
                        add(
                            State {
                                hero: p,
                                c: Caster {
                                    role: Role::Gone,
                                    body: None,
                                },
                                ..s
                            },
                            &mut queue,
                        );
                    }
                    continue;
                }
                let mut used = s.used;
                if let Some(obstacle) = tile(p, used) {
                    let Some(&i) = positions.get(&p) else {
                        continue;
                    };
                    if self.all & (1 << i) == 0 {
                        continue;
                    }
                    // Other faces of the original NW/NE potions are fixed masonry.
                    if matches!(obstacle,Tile::Enemy(e) if self.power<=e.stats.defense) {
                        continue;
                    }
                    if !matches!(obstacle, Tile::Enemy(_) | Tile::Door(_) | Tile::Item(_)) {
                        continue;
                    }
                    used |= 1 << i;
                }
                let c = s.c.shifted(p, s.armor == 1, |at| {
                    self.accepts(at) && tile(at, used).is_none()
                });
                add(
                    State {
                        hero: p,
                        c,
                        used,
                        ..s
                    },
                    &mut queue,
                )
            }
        }
        result
    }
}
fn mask(side: usize, claim: impl Fn(Location) -> bool) -> u8 {
    CONTACTS[side]
        .into_iter()
        .enumerate()
        .fold(0, |m, (i, s)| m | (u8::from(claim(s)) << i))
}
fn underlying_empty(t: &Tower, s: Location) -> bool {
    clear(t, s) || t.wing_body == Some(s.at)
}
/// Price only physically observed routes. The same replay runs on the actual
/// post-use and the all-targets-reclosed pre-use board for earlier credits.
pub(in crate::game) fn evidence(t: &Tower, base: &Tower, power: i32, sacred: bool) -> Evidence {
    let c = Caster::current(t);
    let run = |side| {
        Wing {
            t,
            base,
            index: side,
            all: mask(side, |s| underlying_empty(t, s)),
            free: mask(side, |s| {
                t.master_key.as_ref().is_some_and(|u| u.opened(s)) && underlying_empty(t, s)
            }),
            paid: clear(t, [WEST_BLUE, EAST_BLUE][side]),
            final_c: c,
            hero: NORTH,
            power,
            sacred,
            wearing: None,
            west_won: t.down_flyer.is_some(),
        }
        .run(Goal::RefundPrices)
    };
    let w = run(0);
    let e = run(1);
    Evidence {
        west_key: w.key,
        west_fight: w.event,
        east_alone: e.independent,
        east_after_west: e.key,
    }
}
#[allow(clippy::too_many_arguments)]
pub(in crate::game) fn restore(
    t: &mut Tower,
    base: &Tower,
    phase: Option<Phase>,
    extra: Option<TilePos>,
    visit: bool,
    stats: &PlayerStats,
    hero: Location,
    empty: impl Fn(Location) -> bool,
    bulk: impl Fn(Location) -> bool,
) -> Result<()> {
    let c = Caster::saved(phase, extra);
    ensure!(
        c.canonical(phase, extra) && c.body.is_none_or(TilePos::in_bounds),
        "noncanonical F41 High identity or pose"
    );
    ensure!(
        gauntlet::complete(t) && grounded(t, NORTH, site(5, 5)),
        "unrooted F41 wing entrance"
    );
    if visit {
        ensure!(
            stairs(t) && grounded(t, NORTH, SOUTH),
            "unreachable ordinary F42 stair"
        )
    }
    t.visited_f42 = visit;
    // These deltas were retained in their original occupied form while other
    // independently validated rooms were staged. Reconstruct *both* actual
    // wings from the outside, before overlaying the saved caster or the cut.
    for side in 0..2 {
        let all = mask(side, &empty);
        let free = mask(side, |s| empty(s) && bulk(s));
        let e = Wing {
            t,
            base,
            index: side,
            all,
            free,
            paid: empty([WEST_BLUE, EAST_BLUE][side]),
            final_c: c,
            hero,
            power: stats.attack,
            sacred: clear(t, super::super::flyer::SHIELD),
            wearing: Some(stats.shield == Some(Shield::SacredShield)),
            west_won: phase.is_some(),
        }
        .run(Goal::SavedBoard);
        ensure!(
            e.matched,
            "F41 wing {} lacks a rooted sequence of contacts and High arrivals",
            if side == 0 { "west" } else { "east" }
        );
    }
    for s in CONTACTS
        .into_iter()
        .flatten()
        .filter(|&s| s != southeast::UPPER && empty(s))
    {
        t.clear(s)
    }
    t.clear(WEST);
    if let Some(at) = c.body {
        ensure!(
            (at == EAST.at || t.floor(41).get(at).is_none())
                && !(hero.floor == 41 && hero.at == at),
            "F41 body overlaps solid ground or hero"
        );
    }
    c.write(t);
    if phase.is_some_and(Phase::split) {
        ensure!(crossing(t), "F41 split without a two-way route");
        t.set(CUT, Tile::Wall);
        if phase == Some(Phase::Ground) {
            t.set(DROP, Tile::Item(ItemKind::DownFlyer))
        }
    }
    t.down_flyer = phase;
    Ok(())
}
