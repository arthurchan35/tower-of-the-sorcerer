//! The tower’s jars are solid, repeatable counters. A purchase changes only
//! ordinary player stats; there is no pending roll or shop receipt to serialize.
pub(super) mod practice;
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
pub(super) const WATER: Jar = Jar {
    site: Location {
        floor: 32,
        at: TilePos { col: 9, row: 1 },
    },
    actor: 28,
    offer: StoryBeat::WaterJarOffer,
    name: "Water Jar",
    price: 100,
    hp: 200..800,
    stat: 8..40,
    gold: 80..400,
};
pub(super) const GOLDEN: Jar = Jar {
    site: Location {
        floor: 46,
        at: TilePos { col: 5, row: 10 },
    },
    actor: 43,
    offer: StoryBeat::GoldenJarOffer,
    name: "Golden Jar",
    price: 200,
    hp: 400..1600,
    stat: 16..80,
    gold: 160..800,
};
pub(super) const GOLDEN_GATE: Location = Location {
    floor: GOLDEN.site.floor,
    at: TilePos { col: 8, row: 10 },
};

/// This pocket and its paid threshold were unreachable on every pre-v18 board.
pub(super) fn golden_pocket(site: Location) -> bool {
    site.floor == GOLDEN.site.floor
        && matches!((site.at.col, site.at.row), (3..=7, 9) | (3..=8, 10))
}

pub(super) const CLAY_DOOR: TilePos = TilePos { col: 5, row: 7 };

pub(super) fn on_floor(floor: i32) -> Option<&'static Jar> {
    [&CLAY, &FIRE, &WATER, &GOLDEN]
        .into_iter()
        .find(|jar| jar.site.floor == floor)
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

    /// Bumping the counter or confirming an offer requires the same live berth.
    /// The Fire Jar retains its original adjacency rule; the other rooms are gated.
    pub(super) fn can_touch(
        &self,
        tower: &Tower,
        hero: Location,
        site: Location,
        rules: TurnRules,
    ) -> bool {
        if site != self.site
            || hero.floor != site.floor
            || !hero.at.in_bounds()
            || hero.at.col.abs_diff(site.at.col) + hero.at.row.abs_diff(site.at.row) != 1
            || tower.floor(site.floor).get(site.at) != Some(&Tile::Story(self.offer))
        {
            return false;
        }
        let open = match self.offer {
            StoryBeat::ClayJarOffer => {
                tower.prison.escaped(tower) && tower.floor(site.floor).get(CLAY_DOOR).is_none()
            }
            StoryBeat::WaterJarOffer => {
                !tower.knight_captain.active()
                    && tower
                        .floor(site.floor)
                        .get(super::knight_captain::TRIGGER.at)
                        .is_none()
            }
            // The counter itself has no payment event. Either genuine entrance
            // may now lead to the ordinary berth verified below.
            StoryBeat::GoldenJarOffer => true,
            StoryBeat::FireJarOffer => return true,
            _ => return false,
        };
        open && !rules.invulnerable
            && !rules.no_clip
            && tower.ordinary_berths(site).any(|at| at == hero)
    }

    pub(super) fn confirm(
        &self,
        tower: &Tower,
        hero: Location,
        stats: &mut PlayerStats,
        rules: TurnRules,
    ) -> Option<Confirmation> {
        if !self.can_touch(tower, hero, self.site, rules) {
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
    replay_draw(&FIRE, stats, category, amount);
}
/// Deterministic, in-range samples at a live counter use the real paid transaction.
#[cfg(test)]
pub(super) fn replay_draw(jar: &Jar, stats: &mut PlayerStats, category: i32, amount: i32) {
    let mut draws = [category, amount].into_iter();
    let result = jar.purchase_with(stats, || {
        Some(jar.draw(|range| {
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
            (&WATER, 200..800, 8..40, 80..400),
            (&GOLDEN, 400..1600, 16..80, 160..800),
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
        for jar in [&CLAY, &FIRE, &WATER, &GOLDEN] {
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
    #[test]
    fn golden_jar_charges_exactly_two_hundred_once_without_a_lucky_coin_multiplier() {
        let base = PlayerStats {
            has_lucky_coin: true,
            ..funded(200)
        };
        let paid = PlayerStats { gold: 0, ..base };
        for (gift, expect, message) in [
            (
                Gift::Health(1599),
                PlayerStats {
                    health: paid.health + 1599,
                    ..paid
                },
                "Spent 200 gold: +1599 HP.",
            ),
            (
                Gift::Attack(16),
                PlayerStats {
                    attack: paid.attack + 16,
                    ..paid
                },
                "Spent 200 gold: +16 ATK.",
            ),
            (
                Gift::Defense(79),
                PlayerStats {
                    defense: paid.defense + 79,
                    ..paid
                },
                "Spent 200 gold: +79 DEF.",
            ),
            (
                Gift::Gold(160),
                PlayerStats { gold: 160, ..paid },
                "Won 160 gold (-40 after fee).",
            ),
            (
                Gift::Gold(200),
                PlayerStats { gold: 200, ..paid },
                "Won 200 gold (+0 after fee).",
            ),
            (
                Gift::Gold(799),
                PlayerStats { gold: 799, ..paid },
                "Won 799 gold (+599 after fee).",
            ),
        ] {
            let mut s = base;
            assert_eq!(GOLDEN.purchase_with(&mut s, || Some(gift)), message);
            assert_eq!(s, expect);
        }
        for (start, success) in [(MAX_SAVED_STAT - 599, true), (MAX_SAVED_STAT - 598, false)] {
            let mut s = funded(start);
            let reply = GOLDEN.purchase_with(&mut s, || Some(Gift::Gold(799)));
            assert_eq!(reply.contains("No gold spent"), !success);
            assert_eq!(s.gold, if success { MAX_SAVED_STAT } else { start });
        }
        let full = PlayerStats {
            health: MAX_SAVED_STAT,
            attack: MAX_SAVED_STAT,
            defense: MAX_SAVED_STAT,
            ..base
        };
        for gift in [Gift::Health(400), Gift::Attack(16), Gift::Defense(79)] {
            let mut s = full;
            assert!(
                GOLDEN
                    .purchase_with(&mut s, || Some(gift))
                    .contains("No gold spent")
            );
            assert_eq!(s, full);
        }
    }

    #[test]
    fn water_gifts_charge_one_hundred_once_and_do_not_apply_the_lucky_coin() {
        let base = PlayerStats {
            has_lucky_coin: true,
            ..funded(100)
        };
        let paid = PlayerStats { gold: 0, ..base };
        for (gift, expected, status) in [
            (
                Gift::Health(799),
                PlayerStats {
                    health: base.health + 799,
                    ..paid
                },
                "Spent 100 gold: +799 HP.",
            ),
            (
                Gift::Attack(8),
                PlayerStats {
                    attack: base.attack + 8,
                    ..paid
                },
                "Spent 100 gold: +8 ATK.",
            ),
            (
                Gift::Defense(39),
                PlayerStats {
                    defense: base.defense + 39,
                    ..paid
                },
                "Spent 100 gold: +39 DEF.",
            ),
            (
                Gift::Gold(80),
                PlayerStats { gold: 80, ..paid },
                "Won 80 gold (-20 after fee).",
            ),
            (
                Gift::Gold(100),
                PlayerStats { gold: 100, ..paid },
                "Won 100 gold (+0 after fee).",
            ),
            (
                Gift::Gold(399),
                PlayerStats { gold: 399, ..paid },
                "Won 399 gold (+299 after fee).",
            ),
        ] {
            let mut actual = base;
            assert_eq!(WATER.purchase_with(&mut actual, || Some(gift)), status);
            assert_eq!(actual, expected);
        }
        for (starting, success) in [(MAX_SAVED_STAT - 299, true), (MAX_SAVED_STAT - 298, false)] {
            let mut stats = funded(starting);
            let result = WATER.purchase_with(&mut stats, || Some(Gift::Gold(399)));
            assert_eq!(result.contains("No gold spent"), !success);
            assert_eq!(stats.gold, if success { MAX_SAVED_STAT } else { starting });
        }
        let full = PlayerStats {
            health: MAX_SAVED_STAT,
            attack: MAX_SAVED_STAT,
            defense: MAX_SAVED_STAT,
            ..base
        };
        for gift in [Gift::Health(200), Gift::Attack(8), Gift::Defense(39)] {
            let mut stats = full;
            assert!(
                WATER
                    .purchase_with(&mut stats, || Some(gift))
                    .contains("No gold spent")
            );
            assert_eq!(stats, full);
        }
    }
}
