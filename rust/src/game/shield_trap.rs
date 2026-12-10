//! F38's one-use plate replaces its open northern neighbor with ordinary masonry.
//! The source has no escape check. Refuse an unwinnable one-way entry rather than
//! strand a standard-mode player; do not spend keys, award gear or resolve fights here.
use anyhow::{Result, ensure};

use super::{
    ActionResult, CombatOutcome, Floor, ItemKind, Location, PlayerStats, Shield, Tile, TilePos,
    Tower, TurnRules, resolve_combat,
};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 38,
        at: TilePos { col, row },
    }
}
pub(super) const PLATE: Location = site(1, 5);
pub(super) const WALL: Location = site(1, 6);
pub(super) const NORTH: Location = site(1, 7);
pub(super) const SHIELD: Location = site(1, 4);
pub(super) const SOUTH: Location = site(1, 2);
const BLUE_DOORS: [Location; 3] = [site(3, 5), site(4, 5), site(4, 6)];
const WARRIORS: [Location; 2] = [site(3, 7), site(2, 7)];

pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    ensure!(
        matches!(
            floor.get(SHIELD.at),
            Some(Tile::Item(ItemKind::Shield {
                kind: Shield::KnightShield,
                defense_bonus: 40
            }))
        ),
        "missing Knight Shield or its +40 defense"
    );
    for guard in WARRIORS {
        ensure!(
            matches!(floor.get(guard.at), Some(Tile::Enemy(e)) if e.id == 19),
            "missing eastern Warrior at {guard:?}"
        );
    }
    // Dry-run escape below assumes these are clear and that the north, east
    // and south openings are the only ways into the shield room.
    for at in [[1, 6], [1, 7], [0, 7], [2, 5], [4, 7], [1, 3]] {
        ensure!(
            floor.get(at.into()).is_none(),
            "occupied escape path at {at:?}"
        );
    }
    for at in [
        [0, 6],
        [2, 6],
        [3, 6],
        [5, 5],
        [5, 6],
        [5, 7],
        [4, 8],
        [3, 8],
        [2, 8],
        [1, 8],
        [0, 2],
        [2, 2],
        [3, 3],
        [3, 4],
        [4, 4],
    ] {
        ensure!(
            floor.get(at.into()) == Some(&Tile::Wall),
            "missing shield-room wall at {at:?}"
        );
    }
    Ok(())
}

pub(super) fn blocks_phasing(to: Location) -> bool {
    to.floor == 38
        && ((to.at.col <= 5 && (2..=8).contains(&to.at.row)) || (to.at.col == 2 && to.at.row >= 9))
}

/// The shield is accessible without a key from the plate. Model the best
/// standard retreat: equip it if still on the board, then pay and fight only
/// the remaining eastern obstacles, in their actual order.
pub(super) fn escape(tower: &Tower, stats: &PlayerStats) -> Result<(), ActionResult> {
    let floor = tower.floor(38);
    if floor.get(SOUTH.at).is_none() {
        return Ok(());
    }
    let keys = BLUE_DOORS
        .iter()
        .filter(|s| floor.get(s.at).is_some())
        .count() as u32;
    if keys > stats.blue_keys {
        return Err(ActionResult::ShieldTrapNeedsKeys(keys - stats.blue_keys));
    }
    let mut preview = *stats;
    if let Some(Tile::Item(ItemKind::Shield { defense_bonus, .. })) = floor.get(SHIELD.at) {
        preview.defense += defense_bonus;
    }
    for guard in WARRIORS {
        if let Some(Tile::Enemy(enemy)) = floor.get(guard.at) {
            match resolve_combat(&preview, enemy, TurnRules::STANDARD) {
                CombatOutcome::PlayerWins {
                    hp_lost,
                    gold_gained,
                } => {
                    if !super::combat::coin_rewards_fit(&preview, [enemy]) {
                        return Err(ActionResult::CombatRewardLimit);
                    }
                    preview.health -= hp_lost;
                    preview.gold += gold_gained;
                }
                _ => return Err(ActionResult::ShieldTrapUnsafeFight),
            }
        }
    }
    Ok(())
}

/// The plate may have admitted the hero on the strength of the shield still
/// on the ground. A bare-handed first victory must not consume the HP needed
/// for the second one. No change to fights from the outside or after escape.
pub(super) fn needs_shield_first(
    tower: &Tower,
    from: Location,
    to: Location,
    stats: &PlayerStats,
    hp_lost: i32,
) -> bool {
    if to != WARRIORS[0] || from != site(4, 7) || hp_lost == 0 {
        return false;
    }
    let floor = tower.floor(38);
    if floor.get(WALL.at) != Some(&Tile::Wall) || floor.get(SOUTH.at).is_none() {
        return false;
    }
    if let (Some(Tile::Item(ItemKind::Shield { defense_bonus, .. })), Some(Tile::Enemy(last))) =
        (floor.get(SHIELD.at), floor.get(WARRIORS[1].at))
    {
        let geared = PlayerStats {
            health: stats.health - hp_lost,
            defense: stats.defense + defense_bonus,
            ..*stats
        };
        return !matches!(
            resolve_combat(&geared, last, TurnRules::STANDARD),
            CombatOutcome::PlayerWins { .. }
        );
    }
    false
}

pub(super) fn project(tower: &mut Tower) {
    tower.clear(PLATE);
    tower.set(WALL, Tile::Wall);
}

pub(super) fn enter(tower: &mut Tower, stats: &PlayerStats, hero: &mut Location) -> ActionResult {
    if let Err(refusal) = escape(tower, stats) {
        return refusal;
    }
    project(tower);
    *hero = PLATE;
    ActionResult::ShieldTrapSprung
}
