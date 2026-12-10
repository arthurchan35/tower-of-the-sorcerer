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
    let enemy = &target.stats;
    let mut player_dmg = player.attack.saturating_sub(enemy.defense).max(0);
    // Both artifacts multiply penetrating damage, not the equipped attack stat.
    if (player.has_cross && matches!(target.id, 12 | 13 | 16))
        || (player.has_dragon_dagger && target.id == 23)
    {
        player_dmg = player_dmg.saturating_mul(2);
    }
    if player_dmg == 0 {
        return CombatOutcome::Impossible;
    }
    let enemy_dmg = if rules.invulnerable {
        0
    } else {
        (enemy.attack - player.defense).max(0)
    };
    let hits_to_kill = 1 + (enemy.health - 1) / player_dmg;
    let hp_lost = enemy_dmg.saturating_mul(hits_to_kill - 1);

    if player.health - hp_lost <= 0 {
        CombatOutcome::PlayerDies {
            hp_needed: hp_lost - player.health + 1,
        }
    } else {
        CombatOutcome::PlayerWins {
            gold_gained: gold_reward(player, target),
            hp_lost,
        }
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
