//! F28's merchant has no price, stock or receipts to save. Only an accepted
//! trade changes the player's ordinary stats; the merchant stays on the board.
use super::{
    Location, PlayerStats, Tile, TilePos, Tower, TurnRules,
    stats::MAX_SAVED_STAT,
    story::{Confirmation, StoryBeat::MysteriousTrade},
    tower::checkpoint::Checkpoint,
};

pub(super) const SITE: Location = Location {
    floor: 28,
    at: TilePos { col: 7, row: 7 },
};

pub(super) fn can_touch(tower: &Tower, hero: Location, site: Location, rules: TurnRules) -> bool {
    site == SITE
        && hero.floor == site.floor
        && !rules.invulnerable
        && !rules.no_clip
        && tower.floor(site.floor).get(site.at) == Some(&Tile::Story(MysteriousTrade))
        && tower.prison.escaped(tower)
        && tower.ordinary_berths(site).any(|berth| berth == hero)
}

#[derive(Debug, Eq, PartialEq, Clone, Copy)]
enum Stat {
    Hp,
    Atk,
    Def,
}
impl Stat {
    fn from_selector(bucket: u8) -> Self {
        match bucket {
            0..=33 => Self::Hp,
            34..=66 => Self::Atk,
            67..=99 => Self::Def,
            _ => unreachable!("Unity integer Random.Range excludes 100"),
        }
    }

    fn field(self, stats: &mut PlayerStats) -> &mut i32 {
        match self {
            Self::Hp => &mut stats.health,
            Self::Atk => &mut stats.attack,
            Self::Def => &mut stats.defense,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Hp => "HP",
            Self::Atk => "ATK",
            Self::Def => "DEF",
        }
    }

    fn magnitude(self, n: u8) -> i32 {
        i32::from(n) * if self == Self::Hp { 10 } else { 1 }
    }
}

#[derive(Debug, Eq, PartialEq)]
struct Trade {
    loss: (Stat, i32),
    gain: (Stat, i32),
}

impl Trade {
    fn draw(mut bucket: impl FnMut() -> u8) -> Self {
        // EventLevel28Actor1: two amounts first, then two independent selectors.
        let loss = bucket();
        let gain = bucket();
        let from = Stat::from_selector(bucket());
        let to = Stat::from_selector(bucket());
        Self {
            loss: (from, from.magnitude(loss)),
            gain: (to, to.magnitude(gain)),
        }
    }

    fn propose(&self, mut next: PlayerStats) -> Option<(PlayerStats, i32)> {
        // The donor clamps each write to zero, including the first of two writes
        // to the same stat. Compute the actual loss before applying the gain.
        let from = self.loss.0.field(&mut next);
        let lost = (*from).min(self.loss.1);
        *from -= lost;
        if next.health <= 0 {
            return None; // A later heal cannot undo a lethal intermediate write.
        }
        let to = self.gain.0.field(&mut next);
        *to = to.checked_add(self.gain.1)?;
        ((1..=MAX_SAVED_STAT).contains(&next.health)
            && (1..=MAX_SAVED_STAT).contains(&next.attack)
            && (0..=MAX_SAVED_STAT).contains(&next.defense))
        .then_some((next, lost))
    }
}

pub(super) fn confirm(
    tower: &Tower,
    hero: Location,
    stats: &mut PlayerStats,
    rules: TurnRules,
) -> Option<Confirmation> {
    confirm_with(tower, hero, stats, rules, || {
        let mut rng = fastrand::Rng::with_seed(getrandom::u64().ok()?);
        Some(Trade::draw(|| rng.u8(0..100)))
    })
}

fn confirm_with(
    tower: &Tower,
    hero: Location,
    stats: &mut PlayerStats,
    rules: TurnRules,
    roll: impl FnOnce() -> Option<Trade>,
) -> Option<Confirmation> {
    if !can_touch(tower, hero, SITE, rules) {
        return None;
    }
    let status = match roll() {
        None => "No roll available. Stats unchanged.".into(),
        Some(trade) => match trade.propose(*stats) {
            // A positive ATK/DEF can still invalidate an earned guard or shield.
            // Stage only the exact proposal, in memory. Never load it into play.
            Some((next, lost))
                if next == *stats
                    || Checkpoint::capture(tower, hero, next)
                        .and_then(Checkpoint::stage)
                        .is_ok() =>
            {
                *stats = next;
                format!(
                    "Trade: -{lost} {}, +{} {}.",
                    trade.loss.0.name(),
                    trade.gain.1,
                    trade.gain.0.name()
                )
            }
            _ => "Unsafe trade refused. Stats unchanged.".into(),
        },
    };
    Some(Confirmation {
        changes: vec![],
        next: None,
        status,
    })
}

#[cfg(test)]
fn scripted(buckets: [u8; 4]) -> Trade {
    let mut samples = buckets.into_iter();
    let result = Trade::draw(|| samples.next().expect("unexpected additional merchant draw"));
    assert!(samples.next().is_none());
    result
}

#[cfg(test)]
pub(super) fn replay(
    tower: &Tower,
    hero: Location,
    stats: &mut PlayerStats,
    rules: TurnRules,
    roll: impl FnOnce() -> Option<[u8; 4]>,
) -> Option<Confirmation> {
    confirm_with(tower, hero, stats, rules, || roll().map(scripted))
}

#[cfg(test)]
mod tests {
    use super::*;
    use Stat::*;

    #[test]
    fn two_magnitudes_then_two_independent_selectors_cover_all_hundred_buckets() {
        let parts = [(0..=33, Hp, 10), (34..=66, Atk, 1), (67..=99, Def, 1)];
        for (rr, from, scale) in &parts {
            for (ss, to, other) in &parts {
                for r in rr.clone() {
                    for s in ss.clone() {
                        for (loss, gain) in [(0, 99), (99, 0), (17, 82)] {
                            assert_eq!(
                                scripted([loss, gain, r, s]),
                                Trade {
                                    loss: (*from, i32::from(loss) * scale),
                                    gain: (*to, i32::from(gain) * other),
                                }
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn per_write_clamp_reports_the_actual_loss_without_netting_or_clipping_a_gain() {
        let initial = PlayerStats {
            health: 91,
            attack: 50,
            defense: 15,
            ..Default::default()
        };
        for (draw, h, a, d, loss) in [
            ([99, 70, 34, 66], 91, 70, 15, 50), // -50 then +70, not -99 then +70
            ([99, 50, 34, 66], 91, 50, 15, 50), // equal final value, two real writes
            ([99, 0, 67, 67], 91, 50, 0, 15),
            ([99, 5, 67, 34], 91, 55, 0, 15),
            ([9, 2, 0, 33], 21, 50, 15, 90),
            ([9, 2, 0, 99], 1, 50, 17, 90),
            ([0, 0, 0, 67], 91, 50, 15, 0),
            ([1, 99, 66, 0], 1081, 49, 15, 1),
        ] {
            assert_eq!(
                scripted(draw).propose(initial),
                Some((
                    PlayerStats {
                        health: h,
                        attack: a,
                        defense: d,
                        ..initial
                    },
                    loss
                ))
            );
        }
        for draw in [
            [10, 99, 0, 33],
            [10, 99, 0, 67],
            [99, 0, 34, 34],
            [99, 99, 34, 67],
        ] {
            assert_eq!(scripted(draw).propose(initial), None);
        }
        for (target, stat) in [(0, Hp), (34, Atk), (67, Def)] {
            let mut at_cap = initial;
            *stat.field(&mut at_cap) = MAX_SAVED_STAT;
            assert!(scripted([0, 1, 0, target]).propose(at_cap).is_none());
            assert_eq!(
                scripted([1, 1, target, target]).propose(at_cap),
                Some((at_cap, stat.magnitude(1)))
            );
        }
    }
}
