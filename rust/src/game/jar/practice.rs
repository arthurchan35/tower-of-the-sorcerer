//! An optional fixed quote at the Water Jar. Only paid player stats survive it.
use super::{Location, MAX_SAVED_STAT, PlayerStats, Tower, TurnRules, WATER};
use crate::game::Direction;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct PracticeQuote(u8);

pub(crate) struct Total {
    pub count: u8,
    pub gold: i32,
    pub hp: i32,
    pub stat: i32,
}

impl PracticeQuote {
    pub(crate) const FIRST: Self = Self(1);
    pub(crate) const PRICE: i32 = 300;
    const MAX: u8 = 20;

    pub(crate) fn adjusted(self, dir: Direction) -> Self {
        let delta = match dir {
            Direction::Left => -1,
            Direction::Right => 1,
            Direction::Down => -5,
            Direction::Up => 5,
        };
        Self(self.0.saturating_add_signed(delta).clamp(1, Self::MAX))
    }

    pub(crate) fn total(self) -> Option<Total> {
        let n = i32::from(self.0);
        (1..=Self::MAX).contains(&self.0).then_some(Total {
            count: self.0,
            gold: n.checked_mul(Self::PRICE)?,
            hp: n.checked_mul(450)?,
            stat: n.checked_mul(20)?,
        })
    }

    pub(in crate::game) fn open(tower: &Tower, hero: Location, rules: TurnRules) -> Option<Self> {
        WATER
            .can_touch(tower, hero, WATER.site, rules)
            .then_some(Self::FIRST)
    }

    pub(in crate::game) fn pay(
        self,
        tower: &Tower,
        hero: Location,
        stats: &mut PlayerStats,
        rules: TurnRules,
    ) -> String {
        if Self::open(tower, hero, rules).is_none() {
            return UNAVAILABLE.into();
        }
        self.purchase(stats)
    }

    fn purchase(self, stats: &mut PlayerStats) -> String {
        let Some(t) = self.total() else {
            return "Invalid quantity. No payment.".into();
        };
        let Some(gold) = stats.gold.checked_sub(t.gold).filter(|&g| g >= 0) else {
            return format!(
                "Need {}G. No payment.",
                i64::from(t.gold) - i64::from(stats.gold)
            );
        };
        let add = |before: i32, n| before.checked_add(n).filter(|&s| s <= MAX_SAVED_STAT);
        let (Some(health), Some(attack), Some(defense)) = (
            add(stats.health, t.hp),
            add(stats.attack, t.stat),
            add(stats.defense, t.stat),
        ) else {
            return "Stat limit. No payment.".into();
        };
        *stats = PlayerStats {
            health,
            attack,
            defense,
            gold,
            ..*stats
        };
        format!("Practice x{}: paid {}G", t.count, t.gold)
    }
}

pub(in crate::game) const UNAVAILABLE: &str = "Counter unavailable. No payment.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_quantity_has_no_discount_and_every_purchase_is_three_legal_rolls_per_pack() {
        use Direction::*;
        assert_eq!(PracticeQuote::FIRST.adjusted(Left).adjusted(Down).0, 1);
        assert_eq!(PracticeQuote(18).adjusted(Up).adjusted(Right).0, 20);
        assert_eq!(PracticeQuote(14).adjusted(Left).adjusted(Down).0, 8);
        for n in [1, 2, 10, 14, 20] {
            let q = PracticeQuote(n);
            let amount = i32::from(n);
            let start = PlayerStats {
                gold: 300 * amount,
                has_lucky_coin: true,
                red_keys: 17,
                ..Default::default()
            };
            let mut fixed = start;
            assert_eq!(
                q.purchase(&mut fixed),
                format!("Practice x{n}: paid {}G", start.gold)
            );
            let mut old = start;
            for _ in 0..n {
                for (category, delta) in [(0, 450), (31, 20), (61, 20)] {
                    super::super::replay_draw(&WATER, &mut old, category, delta);
                }
            }
            assert_eq!(fixed, old);
            assert_eq!(
                fixed,
                PlayerStats {
                    gold: 0,
                    health: start.health + 450 * amount,
                    attack: start.attack + 20 * amount,
                    defense: start.defense + 20 * amount,
                    ..start
                }
            );
            let mut poor = PlayerStats {
                gold: start.gold - 1,
                ..start
            };
            let before = poor;
            assert_eq!(q.purchase(&mut poor), "Need 1G. No payment.");
            assert_eq!(poor, before);
        }
    }

    #[test]
    fn invalid_counts_caps_and_integer_overflow_refuse_the_entire_purchase() {
        let q = PracticeQuote(14);
        let edge = PlayerStats {
            gold: 4200,
            health: MAX_SAVED_STAT - 6300,
            attack: MAX_SAVED_STAT - 280,
            defense: MAX_SAVED_STAT - 280,
            ..Default::default()
        };
        for n in [0, 21, 255] {
            let mut stats = edge;
            assert!(PracticeQuote(n).total().is_none());
            assert_eq!(
                PracticeQuote(n).purchase(&mut stats),
                "Invalid quantity. No payment."
            );
            assert_eq!(stats, edge);
        }
        for initial in [
            PlayerStats {
                health: edge.health + 1,
                ..edge
            },
            PlayerStats {
                attack: edge.attack + 1,
                ..edge
            },
            PlayerStats {
                defense: edge.defense + 1,
                ..edge
            },
            PlayerStats {
                health: i32::MAX,
                ..edge
            },
        ] {
            let mut p = initial;
            assert_eq!(q.purchase(&mut p), "Stat limit. No payment.");
            assert_eq!(p, initial);
        }
        let mut p = edge;
        q.purchase(&mut p);
        assert_eq!(
            (p.gold, p.health, p.attack, p.defense),
            (0, MAX_SAVED_STAT, MAX_SAVED_STAT, MAX_SAVED_STAT)
        );
    }
}
