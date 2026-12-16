//! The west ledge has two genuine approaches. Its potion never pays for entry.
use super::{Location, Tower, TurnRules, WEST, clear, may_touch as rooted, site, west_wing_open};
use anyhow::{Result, ensure};

pub(in crate::game) const GATE: Location = site(0, 9);
pub(in crate::game) const POTION: Location = site(0, 10);

pub(in crate::game) fn inside(s: Location) -> bool {
    matches!(s, GATE | POTION)
}

pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    target: Location,
    rules: TurnRules,
) -> bool {
    if super::wing::active(t) {
        return inside(target)
            && super::wing::DIRS
                .into_iter()
                .any(|d| from.at.step(d) == target.at)
            && (target == GATE || clear(t, GATE))
            && clear(t, site(4, 5))
            && rooted(t, from, rules);
    }
    let approach = match target {
        GATE => from == WEST,
        POTION => from == GATE && clear(t, GATE),
        _ => false,
    };
    approach
        && t.down_flyer.is_some()
        && clear(t, WEST)
        && west_wing_open(t)
        && rooted(t, from, rules)
}

/// Replay the paid door before the separate pickup, not as a route to its own berth.
pub(in crate::game) fn restore(t: &mut Tower, paid: bool, claimed: bool) -> Result<()> {
    ensure!(
        paid && may_touch(t, WEST, GATE, TurnRules::STANDARD),
        "F41 northwest door without its paid west route and High victory"
    );
    t.clear(GATE);
    if claimed {
        ensure!(
            may_touch(t, GATE, POTION, TurnRules::STANDARD),
            "F41 northwest potion without its paid berth"
        );
        t.clear(POTION);
    }
    Ok(())
}
