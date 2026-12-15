//! The two F45 shelves share one outside aisle. Each tier has a Blue door
//! and an ordinary Black Knight; neither route spends or clears the other.
use super::{
    ANTECHAMBER, Floor, ItemKind, Location, Tile, TilePos, Tower, WEST_DEFENSE_GATE, west_seal,
};
use crate::game::{DoorColor, TurnRules, flyer};
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: ANTECHAMBER,
        at: TilePos { col, row },
    }
}
pub(in crate::game) const LOWER_KNIGHT: Location = site(2, 5);
pub(in crate::game) const KNIGHT: Location = site(2, 7);
pub(in crate::game) const KNIGHTS: [Location; 2] = [LOWER_KNIGHT, KNIGHT];
pub(in crate::game) const GATE: Location = site(0, 7);
pub(in crate::game) const GEMS: [Location; 2] = [site(0, 8), site(1, 8)];
pub(in crate::game) const DEFENSE: [Location; 2] = [site(0, 6), site(1, 6)];
const ROLES: [Location; 8] = [
    WEST_DEFENSE_GATE,
    LOWER_KNIGHT,
    DEFENSE[0],
    DEFENSE[1],
    GATE,
    KNIGHT,
    GEMS[0],
    GEMS[1],
];

pub(in crate::game) fn target(s: Location) -> bool {
    ROLES.contains(&s)
}

/// Both shelves, including their two bare east berths.
pub(in crate::game) fn footprint(s: Location) -> bool {
    target(s) || s == site(2, 6) || s == site(2, 8)
}

/// Upper shelf footprint used by its older content epoch.
pub(in crate::game) fn inside(s: Location) -> bool {
    s == KNIGHT || s == GATE || GEMS.contains(&s) || s == site(2, 8)
}

/// These placements are now part of the playable authored room. A port marker
/// may not silently turn one of its payments, opponents or rewards into scenery.
pub(super) fn validate_layout(floor: &Floor) -> Result<()> {
    let at = |s: Location| floor.get(s.at);
    ensure!(
        KNIGHTS
            .into_iter()
            .all(|s| matches!(at(s), Some(Tile::Enemy(e)) if e.id == 30))
            && [WEST_DEFENSE_GATE, GATE]
                .into_iter()
                .all(|s| at(s) == Some(&Tile::Door(DoorColor::Blue)))
            && DEFENSE
                .into_iter()
                .all(|s| at(s) == Some(&Tile::Item(ItemKind::DefenseGem(3))))
            && GEMS
                .into_iter()
                .all(|s| at(s) == Some(&Tile::Item(ItemKind::AttackGem(3)))),
        "invalid F45 west shelf role"
    );
    Ok(())
}

fn clear(t: &Tower, s: Location) -> bool {
    t.floor(ANTECHAMBER).get(s.at).is_none()
}

fn rooted(t: &Tower) -> bool {
    // The two lower entrances cut the entire shelf off from the outside. Hold
    // BOTH shut even on a return with paid doors and defeated Knights.
    (clear(t, flyer::YELLOW)
        || (clear(t, flyer::RED)
            && west_seal::ingress(t) == Some(west_seal::Ingress::ClearedSeals)))
        && t.ordinary_berths_avoiding(LOWER_KNIGHT, Some(WEST_DEFENSE_GATE))
            .any(|p| p == site(2, 4))
}

pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    to: Location,
    rules: TurnRules,
) -> bool {
    if rules.no_clip || rules.invulnerable {
        // The old lower Blue's outside face and its original paid, west-first
        // pickups retain their normal key, HP and stat checks on assisted turns.
        // Neither a new crossing nor a payment from inside may originate there.
        let old_lower = (to == WEST_DEFENSE_GATE && from == site(0, 4))
            || (clear(t, WEST_DEFENSE_GATE)
                && ((to == DEFENSE[0] && from == WEST_DEFENSE_GATE)
                    || (to == DEFENSE[1] && from == DEFENSE[0])));
        if !old_lower {
            return false;
        }
    }
    // A loose gem, live Knight or unpaid door is not floor. Unlike a hero-
    // seeded flood, a real stair-to-berth walk is also a no-loot walk home
    // after the current contact succeeds. No future reward is required.
    rooted(t) && t.ordinary_berths(to).any(|s| s == from)
}

/// Reconstruct a possible ordering, not a timestamp. The only resources these
/// eight receipts produce are nonnegative stats/gold, never keys. Taking any
/// currently reachable claimed reward or payment therefore cannot close a path.
pub(in crate::game) fn restore(
    t: &mut Tower,
    taken: impl Fn(Location) -> bool,
    attack: i32,
) -> Result<()> {
    ensure!(
        rooted(t),
        "F45 west shelves without an independent outside aisle"
    );
    let mut pending = ROLES.map(|s| taken(s) && !clear(t, s));
    while pending.contains(&true) {
        let mut advanced = false;
        for (i, s) in ROLES.into_iter().enumerate() {
            if !pending[i] || t.ordinary_berths(s).next().is_none() {
                continue;
            }
            if KNIGHTS.contains(&s) {
                // Only an attack gem already available without this fight can
                // count toward piercing armor. Today's HP isn't historical HP.
                let after = GEMS
                    .into_iter()
                    .filter(|&g| taken(g) && !clear(t, g))
                    .count() as i32;
                if !matches!(t.floor(ANTECHAMBER).get(s.at), Some(Tile::Enemy(e))
                    if e.id == 30 && attack - 3 * after > e.stats.defense)
                {
                    continue;
                }
            }
            t.clear(s);
            pending[i] = false;
            advanced = true;
        }
        ensure!(
            advanced,
            "F45 shelf receipt without a reachable face or pre-fight attack"
        );
    }
    ensure!(
        clear(t, WEST_DEFENSE_GATE) || clear(t, LOWER_KNIGHT),
        "F45 shelf without a lower entry"
    );
    Ok(())
}
