use super::{EnemyTile, PlayerStats, TurnRules};

#[derive(Clone, Copy, Debug)]
pub enum CombatOutcome {
    /// Hero kills the enemy. State is mutated by the caller using these deltas.
    PlayerWins { gold_gained: i32, hp_lost: i32 },
    /// Hero's attack does not exceed enemy defense — fight cannot be won.
    /// The caller should refuse to enter the fight.
    Impossible,
    /// Hero would die before killing the enemy. State is not mutated.
    PlayerDies { hp_needed: i32 },
}

/// CombatManager.StopFight doubles the defeated enemy's gold, not the hero's
/// balance, gifts or shop proceeds. Preflight and payout must use the same rule.
pub(super) fn gold_reward(player: &PlayerStats, enemy: &EnemyTile) -> i32 {
    enemy
        .stats
        .gold
        .saturating_mul(if player.has_lucky_coin { 2 } else { 1 })
}

/// A forced encounter cannot pause between payouts to let the hero spend.
pub(super) fn rewards_fit<'a>(
    player: &PlayerStats,
    enemies: impl IntoIterator<Item = &'a EnemyTile>,
) -> bool {
    i64::from(player.gold)
        + enemies
            .into_iter()
            .map(|e| i64::from(gold_reward(player, e)))
            .sum::<i64>()
        <= i64::from(super::stats::MAX_SAVED_STAT)
}

/// Preserve pre-Coin behavior for ordinary fights; a Coin holder must have
/// room for the doubled gold before being committed to a sealed formation.
pub(super) fn coin_rewards_fit<'a>(
    player: &PlayerStats,
    enemies: impl IntoIterator<Item = &'a EnemyTile>,
) -> bool {
    !player.has_lucky_coin || rewards_fit(player, enemies)
}

/// Deterministic turn-based combat: hero strikes first, both sides apply
/// `max(0, atk - def)` per round until one HP reaches 0. The hero takes one
/// fewer counter-attack than the number of hits required to kill the enemy.
pub fn resolve_combat(player: &PlayerStats, target: &EnemyTile, rules: TurnRules) -> CombatOutcome {
    resolve_with_strikes(player, target, rules).0
}

/// Compact transcript of the physical blows for a winnable fight. The same
/// penetrations and hit count also decide the aggregate result for all callers.
#[derive(Clone, Copy, Debug)]
pub(crate) struct StrikePlan {
    hero_hp: i32,
    foe_hp: i32,
    hit: i32,
    counter: i32,
    hero_hits: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Strike {
    pub hero_attacks: bool,
    pub damage: i32,
    pub hero_hp: i32,
    pub foe_hp: i32,
}

impl StrikePlan {
    pub(crate) fn initial_hp(self) -> (i32, i32) {
        (self.hero_hp, self.foe_hp)
    }

    pub(crate) fn len(self) -> u32 {
        self.hero_hits * 2 - 1
    }

    /// Zero-based beat, after applying this one strike. Clamp the killing
    /// blow to remaining HP and never generate a counter to a dead target.
    pub(crate) fn strike(self, index: u32) -> Option<Strike> {
        if index >= self.len() {
            return None;
        }
        let hero_attacks = index.is_multiple_of(2);
        let round = i64::from(index / 2);
        let foe_before = i64::from(self.foe_hp) - round * i64::from(self.hit);
        Some(Strike {
            hero_attacks,
            damage: if hero_attacks {
                foe_before.min(i64::from(self.hit)) as i32
            } else {
                self.counter
            },
            hero_hp: (i64::from(self.hero_hp)
                - (round + i64::from(!hero_attacks)) * i64::from(self.counter))
                as i32,
            foe_hp: (foe_before - i64::from(self.hit)).max(0) as i32,
        })
    }
}

pub(super) fn resolve_with_strikes(
    player: &PlayerStats,
    target: &EnemyTile,
    rules: TurnRules,
) -> (CombatOutcome, Option<StrikePlan>) {
    let enemy = &target.stats;
    let mut player_dmg = player.attack.saturating_sub(enemy.defense).max(0);
    // Both artifacts multiply penetrating damage, not the equipped attack stat.
    if (player.has_cross && matches!(target.id, 12 | 13 | 16))
        || (player.has_dragon_dagger && target.id == 23)
    {
        player_dmg = player_dmg.saturating_mul(2);
    }
    if player_dmg == 0 {
        return (CombatOutcome::Impossible, None);
    }
    let enemy_dmg = if rules.invulnerable {
        0
    } else {
        (enemy.attack - player.defense).max(0)
    };
    let hits_to_kill = 1 + (enemy.health - 1) / player_dmg;
    let hp_lost = enemy_dmg.saturating_mul(hits_to_kill - 1);

    if player.health - hp_lost <= 0 {
        (
            CombatOutcome::PlayerDies {
                hp_needed: hp_lost - player.health + 1,
            },
            None,
        )
    } else {
        (
            CombatOutcome::PlayerWins {
                gold_gained: gold_reward(player, target),
                hp_lost,
            },
            Some(StrikePlan {
                hero_hp: player.health,
                foe_hp: enemy.health,
                hit: player_dmg,
                counter: enemy_dmg,
                hero_hits: hits_to_kill as u32,
            }),
        )
    }
}

/// Whole-encounter cost at today's equipment. Use ordinary hero-first combat
/// even when developer invulnerability is enabled. i64 keeps a formation's
/// total loss and feedback safe when an individual enemy would already kill.
pub(super) fn survive_formation<'a>(
    player: &PlayerStats,
    enemies: impl IntoIterator<Item = &'a EnemyTile>,
) -> Result<(), Option<i64>> {
    survive_with_reserve(player, enemies, 1)
}

pub(super) fn survive_with_reserve<'a>(
    player: &PlayerStats,
    enemies: impl IntoIterator<Item = &'a EnemyTile>,
    reserve: i32,
) -> Result<(), Option<i64>> {
    let mut loss = 0_i64;
    for enemy in enemies {
        loss += match resolve_combat(player, enemy, TurnRules::STANDARD) {
            CombatOutcome::PlayerWins { hp_lost, .. } => i64::from(hp_lost),
            CombatOutcome::PlayerDies { hp_needed } => {
                i64::from(player.health) + i64::from(hp_needed) - 1
            }
            CombatOutcome::Impossible => return Err(None),
        };
    }
    let needed = loss + i64::from(reserve) - i64::from(player.health);
    if needed > 0 {
        Err(Some(needed))
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::EnemyStats;

    #[test]
    fn green_slime_dies_in_one_hit_no_counter() {
        // Default hero (1000/100/100) vs green slime (35/18/1):
        //   player_dmg = 100 - 1 = 99
        //   hits_to_kill = ceil(35 / 99) = 1
        //   hp_lost = enemy_dmg * (hits_to_kill - 1) = 0
        let p = PlayerStats::default();
        let e = EnemyStats {
            health: 35,
            attack: 18,
            defense: 1,
            gold: 1,
        };
        match resolve_combat(&p, &EnemyTile { id: 1, stats: e }, TurnRules::STANDARD) {
            CombatOutcome::PlayerWins {
                gold_gained,
                hp_lost,
            } => {
                assert_eq!(gold_gained, 1);
                assert_eq!(hp_lost, 0);
            }
            other => panic!("expected PlayerWins, got {other:?}"),
        }
    }

    #[test]
    fn impossible_when_attack_below_defense() {
        let p = PlayerStats {
            attack: 10,
            defense: 100,
            ..PlayerStats::default()
        };
        let e = EnemyStats {
            health: 50,
            attack: 50,
            defense: 100,
            gold: 0,
        };
        assert!(matches!(
            resolve_combat(&p, &EnemyTile { id: 1, stats: e }, TurnRules::STANDARD),
            CombatOutcome::Impossible
        ));
    }

    #[test]
    fn lethal_fight_does_not_mutate() {
        // Glass-cannon hero against a strong enemy that requires multiple hits.
        let p = PlayerStats {
            health: 10,
            attack: 20,
            defense: 0,
            ..PlayerStats::default()
        };
        let e = EnemyStats {
            health: 100,
            attack: 50,
            defense: 5,
            gold: 999,
        };
        let CombatOutcome::PlayerDies { hp_needed } =
            resolve_combat(&p, &EnemyTile { id: 1, stats: e }, TurnRules::STANDARD)
        else {
            panic!("expected PlayerDies");
        };
        assert!(hp_needed > 0);
    }
}

#[cfg(test)]
mod artifact_tests {
    use super::*;
    use crate::data::EnemyStats;

    #[test]
    fn cross_and_dagger_double_only_their_specific_enemies_penetrating_damage() {
        let hero = PlayerStats {
            health: 200,
            attack: 30,
            defense: 0,
            has_cross: true,
            ..PlayerStats::default()
        };
        let enemy_stats = EnemyStats {
            health: 42,
            attack: 10,
            defense: 20,
            gold: 5,
        };
        for id in 1..=34 {
            let enemy = EnemyTile {
                id,
                stats: enemy_stats,
            };
            // 10 damage per hit gives 4 counters; 20 gives 2. Doubling attack
            // before defense would deal 40 per hit, producing just one counter.
            for (p, loss) in [
                (hero, if matches!(id, 12 | 13 | 16) { 20 } else { 40 }),
                (
                    PlayerStats {
                        has_cross: false,
                        has_dragon_dagger: true,
                        ..hero
                    },
                    if id == 23 { 20 } else { 40 },
                ),
                (
                    PlayerStats {
                        has_dragon_dagger: true,
                        ..hero
                    },
                    if matches!(id, 12 | 13 | 16 | 23) {
                        20
                    } else {
                        40
                    },
                ),
                (
                    PlayerStats {
                        has_cross: false,
                        ..hero
                    },
                    40,
                ),
            ] {
                assert!(
                    matches!(resolve_combat(&p,&enemy,TurnRules::STANDARD),CombatOutcome::PlayerWins{gold_gained:5,hp_lost} if hp_lost == loss),
                    "enemy {id}"
                );
            }
            assert!(matches!(
                resolve_combat(
                    &hero,
                    &enemy,
                    TurnRules {
                        invulnerable: true,
                        ..TurnRules::STANDARD
                    }
                ),
                CombatOutcome::PlayerWins {
                    gold_gained: 5,
                    hp_lost: 0
                }
            ));
            for atk in [19, 20] {
                let blocked = PlayerStats {
                    attack: atk,
                    has_dragon_dagger: true,
                    ..hero
                };
                assert!(matches!(
                    resolve_combat(
                        &blocked,
                        &enemy,
                        TurnRules {
                            invulnerable: true,
                            ..TurnRules::STANDARD
                        }
                    ),
                    CombatOutcome::Impossible
                ));
            }
        }
    }
}

#[cfg(test)]
mod strike_tests {
    use super::*;
    use crate::data::EnemyStats;

    fn foe(id: u32, health: i32, attack: i32, defense: i32) -> EnemyTile {
        EnemyTile {
            id,
            stats: EnemyStats {
                health,
                attack,
                defense,
                gold: 5,
            },
        }
    }

    #[test]
    fn hit_order_hp_and_last_hit_come_from_the_winning_solution() {
        let p = PlayerStats {
            health: 1172,
            attack: 26,
            defense: 20,
            has_lucky_coin: true,
            ..PlayerStats::default()
        };
        let guard = foe(7, 50, 48, 22);
        let (outcome, plan) = resolve_with_strikes(&p, &guard, TurnRules::STANDARD);
        assert!(matches!(
            outcome,
            CombatOutcome::PlayerWins {
                gold_gained: 10,
                hp_lost: 336
            }
        ));
        let plan = plan.unwrap();
        let (mut h, mut e) = (1172i32, 50i32);
        for i in 0..25 {
            let (hero_attacks, damage) = if i % 2 == 0 {
                let n = e.min(4);
                e -= n;
                (true, n)
            } else {
                h -= 28;
                (false, 28)
            };
            assert_eq!(
                plan.strike(i),
                Some(Strike {
                    hero_attacks,
                    damage,
                    hero_hp: h,
                    foe_hp: e
                })
            );
        }
        assert_eq!((h, e, plan.strike(25)), (836, 0, None));
        let p = PlayerStats { defense: 48, ..p };
        let plan = resolve_with_strikes(&p, &guard, TurnRules::STANDARD)
            .1
            .unwrap();
        assert_eq!(
            plan.strike(1),
            Some(Strike {
                hero_attacks: false,
                damage: 0,
                hero_hp: 1172,
                foe_hp: 46
            })
        );
        let p = PlayerStats { attack: 100, ..p };
        let plan = resolve_with_strikes(&p, &guard, TurnRules::STANDARD)
            .1
            .unwrap();
        assert_eq!(
            (plan.len(), plan.strike(0).unwrap().damage, plan.strike(1)),
            (1, 50, None)
        );
    }

    #[test]
    fn transcript_uses_post_penetration_artifacts_and_is_bounded_without_allocation() {
        let p = PlayerStats {
            health: 977,
            attack: 70,
            defense: 61,
            has_cross: true,
            ..PlayerStats::default()
        };
        let cross = resolve_with_strikes(&p, &foe(12, 260, 85, 5), TurnRules::STANDARD)
            .1
            .unwrap();
        assert_eq!(
            (0..cross.len())
                .map(|i| cross.strike(i).unwrap().damage)
                .collect::<Vec<_>>(),
            [130, 24, 130]
        );
        let p = PlayerStats {
            attack: 501,
            defense: 432,
            has_dragon_dagger: true,
            ..p
        };
        let dagger = resolve_with_strikes(&p, &foe(23, 1500, 600, 250), TurnRules::STANDARD)
            .1
            .unwrap();
        assert_eq!(
            (0..dagger.len())
                .map(|i| dagger.strike(i).unwrap().damage)
                .collect::<Vec<_>>(),
            [502, 168, 502, 168, 496]
        );
        let p = PlayerStats { attack: 1, ..p };
        let long = resolve_with_strikes(&p, &foe(1, i32::MAX, 0, 0), TurnRules::STANDARD)
            .1
            .unwrap();
        assert_eq!(long.len(), 4_294_967_293);
        assert_eq!(
            long.strike(long.len() - 1).unwrap(),
            Strike {
                hero_attacks: true,
                damage: 1,
                hero_hp: 977,
                foe_hp: 0
            }
        );
        assert!(
            resolve_with_strikes(&p, &foe(1, i32::MAX, 999, 0), TurnRules::STANDARD)
                .1
                .is_none()
        );
        assert!(
            resolve_with_strikes(&p, &foe(1, 1, 0, 1), TurnRules::STANDARD)
                .1
                .is_none()
        );
    }
}
