//! The F45 upper shelf extends the paid lower west branch. Each turn has exactly
//! one outside approach; an already claimed pickup cannot witness its own entry.
use super::{ANTECHAMBER, Location, TilePos, Tower, WEST_DEFENSE_GATE};
use crate::game::TurnRules;
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: ANTECHAMBER,
        at: TilePos { col, row },
    }
}
const BERTH: Location = site(0, 6);
pub(in crate::game) const GATE: Location = site(0, 7);
pub(in crate::game) const GEMS: [Location; 2] = [site(0, 8), site(1, 8)];

pub(in crate::game) fn target(s: Location) -> bool {
    s == GATE || GEMS.contains(&s)
}

pub(in crate::game) fn inside(s: Location) -> bool {
    target(s) || s == site(2, 8)
}

fn clear(t: &Tower, s: Location) -> bool {
    t.floor(ANTECHAMBER).get(s.at).is_none()
}

fn rooted(t: &Tower) -> bool {
    clear(t, WEST_DEFENSE_GATE) && t.ordinary_berths(GATE).any(|s| s == BERTH)
}

pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    to: Location,
    rules: TurnRules,
) -> bool {
    !rules.no_clip
        && !rules.invulnerable
        && rooted(t)
        && ((to == GATE && from == BERTH)
            || (clear(t, GATE)
                && ((to == GEMS[0] && from == GATE)
                    || (to == GEMS[1] && from == GEMS[0] && clear(t, GEMS[0])))))
}

/// Prove the entrance with all three original cells held solid, then replay
/// only a genuinely paid and reachable prefix. The ordinary Blue ledger counts
/// both doors; this shelf never grants or refunds a key.
pub(in crate::game) fn restore(t: &mut Tower, taken: impl Fn(Location) -> bool) -> Result<()> {
    ensure!(
        taken(GATE) && rooted(t),
        "F45 upper Blue without its rooted lower purchase"
    );
    t.clear(GATE);
    ensure!(
        !taken(GEMS[1]) || taken(GEMS[0]),
        "F45 upper gem behind an uncollected gem"
    );
    for gem in GEMS {
        if taken(gem) {
            t.clear(gem);
        }
    }
    Ok(())
}
