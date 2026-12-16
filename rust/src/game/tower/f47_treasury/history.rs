//! A receipt is not a route. Witness one possible ordering of ONLY this
//! room's claimed original contacts from its earned mouth and one earlier
//! key budget. No replay of the campaign, speculative loot, HP or gold.
use super::*;
use crate::game::{DoorColor, Floor};
use std::collections::VecDeque;

/// Three monotone equipment epochs. The stage validator separately proves
/// both the F44 collection and the equipment actually worn at this save.
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
enum Kit {
    Before,
    Wearing,
    Replaced,
}
impl Kit {
    fn saved(collected: bool, worn: bool) -> Self {
        if worn {
            Self::Wearing
        } else if collected {
            Self::Replaced
        } else {
            Self::Before
        }
    }
    fn next(self, goal: Self) -> Option<Self> {
        match (self, goal) {
            (Self::Before, Self::Wearing | Self::Replaced) => Some(Self::Wearing),
            (Self::Wearing, Self::Replaced) => Some(Self::Replaced),
            _ => None,
        }
    }
}
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
struct State {
    hero: TilePos,
    high: Option<TilePos>,
    cleared: u16,
    kit: Kit,
    acquired: bool,
}

fn bit(s: Location) -> u16 {
    ROLES.iter().position(|r| *r == s).map_or(0, |i| 1 << i)
}
fn held(mask: u16, s: Location) -> bool {
    mask & bit(s) != 0
}

pub(in crate::game::tower) struct Goal<'a> {
    base: &'a Floor,
    cleared: u16,
    high: Option<TilePos>,
    hero: TilePos,
    kit: Kit,
    power: i32,
}

impl<'a> Goal<'a> {
    pub(in crate::game::tower) fn new(
        base: &'a Tower,
        actual: &Tower,
        hero: Location,
        collected: bool,
        wearing: bool,
        power: i32,
    ) -> Self {
        let f = actual.floor(47);
        let mut cleared = 0;
        for s in ROLES {
            // The High can enter the upper door cell only after real payment.
            if f.get(s.at).is_none() || (s == UPPER && matches!(f.get(s.at), Some(Tile::Enemy(_))))
            {
                cleared |= bit(s);
            }
        }
        Self {
            base: base.floor(47),
            cleared,
            high: rail::body(f).map(|(p, _)| p),
            hero: if inside(hero) { hero.at } else { MOUTH.at },
            kit: Kit::saved(collected, wearing),
            power,
        }
    }
    fn under(&self, p: TilePos, mask: u16) -> Option<&Tile> {
        let s = Location { at: p, ..MOUTH };
        self.base.get(p).filter(|_| s != HIGH && !held(mask, s))
    }
    pub(in crate::game::tower) fn funded_from(&self, y: i64, b: i64) -> bool {
        self.search(y, b, None)
    }
    /// A real eligible F47 prefix may precede the F46 pocket. Leave and
    /// re-enter only at the outer mouth. The missing F46 Blue and Yellow have
    /// to exist *before* applying any post-artifact source.
    pub(in crate::game::tower) fn via_master_key(
        &self,
        y: i64,
        b: i64,
        need: (i64, i64),
        delta: (i64, i64),
    ) -> bool {
        self.search(y, b, Some((need, delta)))
    }
    fn search(&self, y: i64, b: i64, excursion: Option<((i64, i64), (i64, i64))>) -> bool {
        if y < 1 || b < 0 {
            return false;
        }
        let initial = State {
            hero: MOUTH.at,
            high: Some(HIGH.at),
            cleared: 0,
            kit: Kit::Before,
            acquired: false,
        };
        let mut todo = VecDeque::from([initial]);
        let mut seen = HashSet::from([initial]);
        let mut push = |s, out: &mut VecDeque<_>| {
            if seen.insert(s) {
                out.push_back(s);
            }
        };
        while let Some(s) = todo.pop_front() {
            if (excursion.is_none() || s.acquired)
                && s.cleared == self.cleared
                && s.high == self.high
                && s.hero == self.hero
                && s.kit == self.kit
            {
                return true;
            }
            // A later visit with the real earned shield is possible; changing
            // equipment while standing beside the caster is not.
            if s.hero == MOUTH.at
                && let Some(kit) = s.kit.next(self.kit)
            {
                push(State { kit, ..s }, &mut todo);
            }
            let (dy, db) = excursion
                .filter(|_| s.acquired)
                .map_or((0, 0), |(_, gain)| gain);
            let yellow = y + dy + i64::from(held(s.cleared, YELLOW_KEY))
                - i64::from(held(s.cleared, YELLOW))
                - i64::from(held(s.cleared, UPPER));
            let blue =
                b + db + i64::from(held(s.cleared, BLUE_KEY)) - i64::from(held(s.cleared, BLUE));
            if !s.acquired
                && s.hero == MOUTH.at
                && excursion.is_some_and(|((yy, bb), _)| yellow >= yy && blue >= bb)
            {
                push(
                    State {
                        acquired: true,
                        ..s
                    },
                    &mut todo,
                );
            }
            let attack = self.power + 3 * i32::from(held(s.cleared, ATTACK));
            for q in neighbors(s.hero).filter(|&p| domain(p)) {
                let loc = Location { at: q, ..MOUTH };
                let mut next = State { hero: q, ..s };
                if s.high == Some(q) {
                    if self.high.is_some()
                        || !matches!(self.base.get(HIGH.at),Some(Tile::Enemy(e)) if attack>e.stats.defense)
                    {
                        continue;
                    }
                    next.high = None;
                } else if let Some(tile) = self.under(q, s.cleared) {
                    if !held(self.cleared, loc) {
                        continue;
                    }
                    match tile {
                        Tile::Door(c) => {
                            if !payer(loc, s.hero)
                                || match c {
                                    DoorColor::Yellow => yellow < 1,
                                    DoorColor::Blue => blue < 1,
                                    _ => true,
                                }
                            {
                                continue;
                            }
                            if loc == UPPER {
                                next.hero = s.hero;
                            }
                        }
                        Tile::Enemy(e) if attack > e.stats.defense => {}
                        Tile::Item(_) => {}
                        _ => continue,
                    }
                    next.cleared |= bit(loc);
                }
                if next.hero != s.hero {
                    next.high =
                        rail::after_arrival(next.high, next.hero, next.kit == Kit::Wearing, |p| {
                            self.under(p, next.cleared).is_none()
                        });
                }
                push(next, &mut todo);
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_real_collected_shield_can_suppress_the_adjacent_wards() {
        let t = Tower::bundled().unwrap();
        let mk = |kit| Goal {
            base: t.floor(47),
            cleared: bit(YELLOW) | bit(BAT) | bit(UPPER),
            high: Some(HIGH.at),
            hero: UPPER.at,
            kit,
            power: 242,
        };
        assert!(mk(Kit::Wearing).funded_from(2, 0));
        assert!(!mk(Kit::Before).funded_from(2, 0));
        // Can replace a once-collected shield only outside. You cannot walk
        // onto the door ward protected and then remove it on that tile.
        assert!(!mk(Kit::Replaced).funded_from(2, 0));
        assert!(
            Goal {
                hero: MOUTH.at,
                ..mk(Kit::Replaced)
            }
            .funded_from(2, 0)
        );
    }
    #[test]
    fn both_local_refunds_have_a_real_earlier_payer_and_conversion_order() {
        let t = Tower::bundled().unwrap();
        let mask = |roles: &[Location]| roles.iter().fold(0, |m, &s| m | bit(s));
        let goal = |roles: &[Location], high, power| Goal {
            base: t.floor(47),
            cleared: mask(roles),
            high,
            hero: MOUTH.at,
            kit: Kit::Before,
            power,
        };
        let north = [YELLOW, UPPER, BAT, BLUE_KEY, YELLOW_KEY, ATTACK];
        let north_goal = goal(&north, Some(site(5, 7).at), 242);
        assert!(north_goal.funded_from(2, 0));
        assert!(!north_goal.funded_from(1, 0));
        let mut later = north.to_vec();
        later.push(BLUE);
        assert!(goal(&later, Some(site(5, 7).at), 242).funded_from(2, 0)); // Blue funded only AFTER its pickup.
        assert!(!goal(&later, Some(site(5, 7).at), 242).funded_from(1, 0));
        let rooted_blue = [YELLOW, BLUE, ATTACK, BLUE_KEY, YELLOW_KEY];
        assert!(goal(&rooted_blue, Some(HIGH.at), 242).funded_from(1, 1));
        assert!(!goal(&rooted_blue, Some(HIGH.at), 242).funded_from(2, 0));
        let mut via_blue = rooted_blue.to_vec();
        via_blue.push(UPPER);
        // With Bat live and no entrance on the west, collecting the Yellow is
        // not by itself an interior berth: the live anchor sits at (4,7).
        assert!(!goal(&via_blue, Some(HIGH.at), 242).funded_from(1, 1));
        assert!(goal(&via_blue, None, 242).funded_from(1, 1));
        assert!(!goal(&via_blue, None, 242).funded_from(1, 0));
    }
    #[test]
    fn a_gem_only_helps_monsters_that_can_follow_it_in_this_same_history() {
        let t = Tower::bundled().unwrap();
        let check = |roles: &[Location], high, power, y, b| {
            Goal {
                base: t.floor(47),
                cleared: roles.iter().fold(0, |m, &s| m | bit(s)),
                high,
                hero: MOUTH.at,
                kit: Kit::Before,
                power,
            }
            .funded_from(y, b)
        };
        // The real loose Blue at (4,4) blocks the route from above to the
        // attack gem. Its receipt cannot be guessed from the ATK total.
        assert!(!check(
            &[YELLOW, BAT, UPPER, ATTACK],
            Some(site(5, 7).at),
            242,
            2,
            0
        ));
        let north = [YELLOW, BAT, UPPER, BLUE_KEY, ATTACK];
        assert!(!check(&north, Some(site(5, 7).at), 90, 2, 0));
        assert!(check(&north, Some(site(5, 7).at), 91, 2, 0));
        assert!(check(&[YELLOW, BLUE, ATTACK, BAT], Some(HIGH.at), 90, 1, 1));
        // North can bypass the live Apprentice and High to collect attack first.
        assert!(check(
            &[YELLOW, BAT, UPPER, BLUE_KEY, ATTACK, APPRENTICE],
            Some(site(5, 7).at),
            110,
            2,
            0
        ));
        assert!(!check(
            &[YELLOW, BAT, UPPER, APPRENTICE],
            Some(site(5, 7).at),
            110,
            2,
            0
        ));
        assert!(check(&north, None, 130, 2, 0));
        assert!(!check(&[YELLOW, UPPER, BAT], None, 130, 2, 0));
    }
}
