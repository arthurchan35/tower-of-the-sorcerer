//! The Clay and Fire Jars are solid, repeatable counters. A purchase changes only
//! ordinary player stats; there is no pending roll or shop receipt to serialize.
use std::ops::Range;

use super::{
    Location, PlayerStats, Tile, TilePos, Tower, TurnRules,
    stats::MAX_SAVED_STAT,
    story::{Confirmation, StoryBeat},
};

pub(super) struct Jar {
    pub site: Location,
    pub actor: u32,
    pub offer: StoryBeat,
    name: &'static str,
    price: i32,
    hp: Range<i32>,
    stat: Range<i32>,
    gold: Range<i32>,
}

pub(super) const CLAY: Jar = Jar {
    site: Location {
        floor: 4,
        at: TilePos { col: 5, row: 10 },
    },
    actor: 15,
    offer: StoryBeat::ClayJarOffer,
    name: "Clay Jar",
    price: 25,
    hp: 50..200,
    stat: 2..10,
    gold: 20..100,
};
pub(super) const FIRE: Jar = Jar {
    site: Location {
        floor: 12,
        at: TilePos { col: 5, row: 2 },
    },
    actor: 16,
    offer: StoryBeat::FireJarOffer,
    name: "Fire Jar",
    price: 50,
    hp: 100..400,
    stat: 4..20,
    gold: 40..200,
};
pub(super) const CLAY_DOOR: TilePos = TilePos { col: 5, row: 7 };

pub(super) fn on_floor(floor: i32) -> Option<&'static Jar> {
    [&CLAY, &FIRE]
        .into_iter()
        .find(|jar| jar.site.floor == floor)
}

/// Only ordinary ground reached through the paid blue door can buy the Clay Jar.
/// The original Fire Jar keeps its existing contact rules.
pub(super) fn clay_contact(tower: &Tower, hero: Location, rules: TurnRules) -> bool {
    !rules.invulnerable
        && !rules.no_clip
        && hero.floor == CLAY.site.floor
        && hero.at.in_bounds()
        && tower.prison.escaped(tower)
        && tower.floor(CLAY.site.floor).get(CLAY_DOOR).is_none()
        && tower.ordinary_berths(CLAY.site).any(|at| at == hero)
}

#[derive(Debug, Eq, PartialEq)]
enum Gift {
    Health(i32),
    Attack(i32),
    Defense(i32),
    Gold(i32),
}

impl Jar {
    // Unity integer Random.Range excludes the upper bound. A category and its
    // amount are separate draws: 31/30/30/9 of the 100 buckets.
    fn draw(&self, mut sample: impl FnMut(Range<i32>) -> i32) -> Gift {
        match sample(0..100) {
            0..=30 => Gift::Health(sample(self.hp.clone())),
            31..=60 => Gift::Attack(sample(self.stat.clone())),
            61..=90 => Gift::Defense(sample(self.stat.clone())),
            91..=99 => Gift::Gold(sample(self.gold.clone())),
            _ => unreachable!("sample is outside its range"),
        }
    }

    pub(super) fn confirm(
        &self,
        tower: &Tower,
        hero: Location,
        stats: &mut PlayerStats,
        rules: TurnRules,
    ) -> Option<Confirmation> {
        if hero.floor != self.site.floor
            || !hero.at.in_bounds()
            || hero.at.col.abs_diff(self.site.at.col) + hero.at.row.abs_diff(self.site.at.row) != 1
            || tower.floor(self.site.floor).get(self.site.at) != Some(&Tile::Story(self.offer))
            || (self.offer == StoryBeat::ClayJarOffer && !clay_contact(tower, hero, rules))
        {
            return None;
        }
        let status = self.purchase_with(stats, || {
            let mut rng = fastrand::Rng::with_seed(getrandom::u64().ok()?);
            Some(self.draw(|range| rng.i32(range)))
        });
        Some(Confirmation {
            changes: vec![],
            status,
            next: None,
        })
    }

    fn purchase_with(
        &self,
        stats: &mut PlayerStats,
        roll: impl FnOnce() -> Option<Gift>,
    ) -> String {
        let price = self.price;
        if stats.gold < price {
            return format!("You need {price} gold for the {}.", self.name);
        }
        let Some(gift) = roll() else {
            return format!("The {} is quiet. No gold spent.", self.name);
        };
        // Charge before adding a gold reward, but publish neither change until both
        // fit the same limits enforced by F5/F9. Never truncate or reroll a gift.
        let mut next = *stats;
        next.gold -= price;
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
            format!("Won {amount} gold ({:+} after fee).", amount - price)
        } else {
            format!("Spent {price} gold: +{amount} {name}.")
        }
    }
}

/// Test-only replay of an observed pair of random samples through the real transaction.
#[cfg(test)]
pub(super) fn replay_fire(stats: &mut PlayerStats, category: i32, amount: i32) {
    let mut draws = [category, amount].into_iter();
    let result = FIRE.purchase_with(stats, || {
        Some(FIRE.draw(|range| {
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
        // Independent expected Unity ranges; check every bucket with both amount ends.
        for (jar, hp, stat, gold) in [
            (&CLAY, 50..200, 2..10, 20..100),
            (&FIRE, 100..400, 4..20, 40..200),
        ] {
            let table: [(Range<i32>, Range<i32>, GiftMaker); 4] = [
                (0..31, hp, Gift::Health),
                (31..61, stat.clone(), Gift::Attack),
                (61..91, stat, Gift::Defense),
                (91..100, gold, Gift::Gold),
            ];
            for (categories, amounts, gift) in table {
                for category in categories {
                    for amount in [amounts.start, amounts.end - 1] {
                        let mut draws = [(0..100, category), (amounts.clone(), amount)].into_iter();
                        let actual = jar.draw(|range| {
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
    }

    #[test]
    fn only_an_affordable_live_purchase_rolls_and_an_entropy_failure_does_not_charge() {
        for jar in [&CLAY, &FIRE] {
            let mut stats = funded(jar.price - 1);
            assert_eq!(
                jar.purchase_with(&mut stats, || panic!("unfunded roll")),
                format!("You need {} gold for the {}.", jar.price, jar.name)
            );
            assert_eq!(stats, funded(jar.price - 1));
            stats.gold = jar.price;
            assert_eq!(
                jar.purchase_with(&mut stats, || None),
                format!("The {} is quiet. No gold spent.", jar.name)
            );
            assert_eq!(stats, funded(jar.price));
        }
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
            assert!(
                FIRE.purchase_with(&mut actual, || Some(gift))
                    .contains(status)
            );
            assert_eq!(actual, expected);
        }
        let mut again = funded(100);
        for _ in 0..2 {
            FIRE.purchase_with(&mut again, || Some(Gift::Attack(4)));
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
            assert!(
                FIRE.purchase_with(&mut stats, || Some(gift))
                    .contains("No gold spent")
            );
            assert_eq!(stats, at_limit);
        }
        let mut stats = funded(MAX_SAVED_STAT - 149);
        FIRE.purchase_with(&mut stats, || Some(Gift::Gold(199)));
        assert_eq!(stats.gold, MAX_SAVED_STAT);
        FIRE.purchase_with(&mut stats, || Some(Gift::Gold(40)));
        assert_eq!(stats.gold, MAX_SAVED_STAT - 10);
    }

    #[test]
    fn a_clay_jar_charges_exactly_twenty_five_and_commits_only_one_reward() {
        for (gift, expected) in [
            (
                Gift::Health(199),
                PlayerStats {
                    health: 1199,
                    ..funded(0)
                },
            ),
            (
                Gift::Attack(2),
                PlayerStats {
                    attack: 102,
                    ..funded(0)
                },
            ),
            (
                Gift::Defense(9),
                PlayerStats {
                    defense: 109,
                    ..funded(0)
                },
            ),
            (Gift::Gold(20), funded(20)),
            (Gift::Gold(25), funded(25)),
            (Gift::Gold(99), funded(99)),
        ] {
            let mut stats = funded(25);
            CLAY.purchase_with(&mut stats, || Some(gift));
            assert_eq!(stats, expected);
        }
        let max = PlayerStats {
            health: MAX_SAVED_STAT,
            attack: MAX_SAVED_STAT,
            defense: MAX_SAVED_STAT,
            ..funded(MAX_SAVED_STAT)
        };
        for gift in [
            Gift::Health(50),
            Gift::Attack(2),
            Gift::Defense(9),
            Gift::Gold(99),
        ] {
            let mut stats = max;
            assert!(
                CLAY.purchase_with(&mut stats, || Some(gift))
                    .contains("No gold spent")
            );
            assert_eq!(stats, max);
        }
        let mut exact = funded(MAX_SAVED_STAT - 74);
        assert_eq!(
            CLAY.purchase_with(&mut exact, || Some(Gift::Gold(99))),
            "Won 99 gold (+74 after fee)."
        );
        assert_eq!(exact.gold, MAX_SAVED_STAT);
        assert_eq!(
            CLAY.purchase_with(&mut exact, || Some(Gift::Gold(20))),
            "Won 20 gold (-5 after fee)."
        );
        assert_eq!(exact.gold, MAX_SAVED_STAT - 5);
    }
}
