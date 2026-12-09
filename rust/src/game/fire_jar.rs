//! The F12 jar is a solid, repeatable offer. Only a confirmed payment rolls a gift;
//! the ordinary player stats are the entire persistent result.
use std::ops::Range;

use super::{Location, PlayerStats, TilePos, stats::MAX_SAVED_STAT};

pub(super) const SITE: Location = Location {
    floor: 12,
    at: TilePos { col: 5, row: 2 },
};
const PRICE: i32 = 50;

#[derive(Debug, Eq, PartialEq)]
enum Gift {
    Health(i32),
    Attack(i32),
    Defense(i32),
    Gold(i32),
}

impl Gift {
    // Unity's integer Random.Range excludes the upper bound. Keep both draws
    // separate: the inclusive category thresholds are 30, 60, and 90.
    fn draw(mut sample: impl FnMut(Range<i32>) -> i32) -> Self {
        match sample(0..100) {
            0..=30 => Self::Health(sample(100..400)),
            31..=60 => Self::Attack(sample(4..20)),
            61..=90 => Self::Defense(sample(4..20)),
            91..=99 => Self::Gold(sample(40..200)),
            _ => unreachable!("sample is outside its range"),
        }
    }
}

pub(super) fn purchase(stats: &mut PlayerStats) -> String {
    purchase_with(stats, || {
        let mut rng = fastrand::Rng::with_seed(getrandom::u64().ok()?);
        Some(Gift::draw(|range| rng.i32(range)))
    })
}

fn purchase_with(stats: &mut PlayerStats, roll: impl FnOnce() -> Option<Gift>) -> String {
    if stats.gold < PRICE {
        return "You need 50 gold for the Fire Jar.".into();
    }
    let Some(gift) = roll() else {
        return "The Fire Jar is quiet. No gold spent.".into();
    };

    // Charge before adding a gold reward, but publish neither change until both
    // fit the same limits enforced by F5/F9. Never truncate or reroll a gift.
    let mut next = *stats;
    next.gold -= PRICE;
    let (target, amount, name) = match gift {
        Gift::Health(n) => (&mut next.health, n, "HP"),
        Gift::Attack(n) => (&mut next.attack, n, "ATK"),
        Gift::Defense(n) => (&mut next.defense, n, "DEF"),
        Gift::Gold(n) => (&mut next.gold, n, "gold"),
    };
    let Some(value) = target.checked_add(amount).filter(|v| *v <= MAX_SAVED_STAT) else {
        return "Gift exceeds the stat limit. No gold spent.".into();
    };
    *target = value;
    *stats = next;
    if matches!(gift, Gift::Gold(_)) {
        format!("Won {amount} gold ({:+} after fee).", amount - PRICE)
    } else {
        format!("Spent {PRICE} gold: +{amount} {name}.")
    }
}

/// Test-only replay of an observed pair of random samples through the real transaction.
#[cfg(test)]
pub(super) fn replay(stats: &mut PlayerStats, category: i32, amount: i32) {
    let mut draws = [category, amount].into_iter();
    let result = purchase_with(stats, || {
        Some(Gift::draw(|range| {
            let value = draws.next().unwrap();
            assert!(range.contains(&value));
            value
        }))
    });
    assert!(
        result.starts_with("Spent") || result.starts_with("Won"),
        "{result}"
    );
    assert!(draws.next().is_none());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn funded(gold: i32) -> PlayerStats {
        PlayerStats {
            gold,
            ..Default::default()
        }
    }

    #[test]
    fn all_hundred_categories_and_both_ends_of_each_reward_match_the_source() {
        type GiftMaker = fn(i32) -> Gift;
        let table: [(Range<i32>, Range<i32>, GiftMaker); 4] = [
            (0..31, 100..400, Gift::Health),
            (31..61, 4..20, Gift::Attack),
            (61..91, 4..20, Gift::Defense),
            (91..100, 40..200, Gift::Gold),
        ];
        for (categories, amounts, gift) in table {
            for category in categories {
                for amount in [amounts.start, amounts.end - 1] {
                    let mut draws = [(0..100, category), (amounts.clone(), amount)].into_iter();
                    let actual = Gift::draw(|range| {
                        let (expected, value) = draws.next().expect("unexpected extra draw");
                        assert_eq!(range, expected);
                        value
                    });
                    assert_eq!(actual, gift(amount));
                    assert!(draws.next().is_none());
                }
            }
        }
    }

    #[test]
    fn only_an_affordable_live_purchase_rolls_and_an_entropy_failure_does_not_charge() {
        let mut stats = funded(49);
        assert!(purchase_with(&mut stats, || panic!("unfunded roll")).contains("need 50"));
        assert_eq!(stats, funded(49));
        stats.gold = 50;
        assert!(purchase_with(&mut stats, || None).contains("No gold spent"));
        assert_eq!(stats, funded(50));
    }

    #[test]
    fn each_gift_charges_fifty_then_adds_exactly_its_one_reward() {
        for (gift, expected, status) in [
            (
                Gift::Health(399),
                PlayerStats {
                    health: 1399,
                    ..funded(0)
                },
                "+399 HP",
            ),
            (
                Gift::Attack(19),
                PlayerStats {
                    attack: 119,
                    ..funded(0)
                },
                "+19 ATK",
            ),
            (
                Gift::Defense(4),
                PlayerStats {
                    defense: 104,
                    ..funded(0)
                },
                "+4 DEF",
            ),
            (Gift::Gold(40), funded(40), "40 gold (-10 after fee)"),
            (Gift::Gold(50), funded(50), "50 gold (+0 after fee)"),
            (Gift::Gold(199), funded(199), "199 gold (+149 after fee)"),
        ] {
            let mut actual = funded(50);
            assert!(purchase_with(&mut actual, || Some(gift)).contains(status));
            assert_eq!(actual, expected);
        }
        let mut again = funded(100);
        for _ in 0..2 {
            purchase_with(&mut again, || Some(Gift::Attack(4)));
        }
        assert_eq!(
            again,
            PlayerStats {
                attack: 108,
                ..funded(0)
            }
        );
    }

    #[test]
    fn unrepresentable_rewards_never_charge_or_reroll_and_the_limit_is_inclusive() {
        let at_limit = PlayerStats {
            health: MAX_SAVED_STAT,
            defense: MAX_SAVED_STAT,
            attack: i32::MAX,
            ..funded(MAX_SAVED_STAT)
        };
        for gift in [
            Gift::Health(100),
            Gift::Attack(4),
            Gift::Defense(19),
            Gift::Gold(199),
        ] {
            let mut stats = at_limit;
            assert!(purchase_with(&mut stats, || Some(gift)).contains("No gold spent"));
            assert_eq!(stats, at_limit);
        }
        let mut stats = funded(MAX_SAVED_STAT - 149);
        purchase_with(&mut stats, || Some(Gift::Gold(199)));
        assert_eq!(stats.gold, MAX_SAVED_STAT);
        purchase_with(&mut stats, || Some(Gift::Gold(40)));
        assert_eq!(stats.gold, MAX_SAVED_STAT - 10);
    }
}
