//! Two independent Vampire Bats share a mouth, not a victory or a reward.
use super::{
    Location, NORTH, Phase, SOUTH, Tile, Tower, TurnRules, clear, gauntlet, ordinary, site,
};
use anyhow::{Context, Result, ensure};

const BLUE: Location = site(6, 5);
pub(in crate::game) const LOWER: Location = site(9, 4);
pub(in crate::game) const UPPER: Location = site(10, 5);
pub(in crate::game) const BATS: [Location; 2] = [LOWER, UPPER];
pub(in crate::game) const MOUTH: Location = site(10, 4);
pub(in crate::game) const GATES: [Location; 3] = [site(10, 3), site(10, 2), site(10, 1)];
pub(in crate::game) const POTION: Location = site(10, 0);
const PATH: [Location; 5] = [MOUTH, GATES[0], GATES[1], GATES[2], POTION];

pub(in crate::game) fn target(at: Location) -> bool {
    BATS.contains(&at) || GATES.contains(&at) || at == POTION
}

pub(in crate::game) fn inside(at: Location) -> bool {
    at == MOUTH || target(at)
}

fn root(t: &Tower) -> Option<Location> {
    if !clear(t, BLUE) || !gauntlet::complete(t) {
        return None;
    }
    if t.down_flyer.is_some_and(Phase::split) {
        t.visited_f42.then_some(SOUTH)
    } else {
        Some(NORTH)
    }
}

// The shared junction and the Bat's other exterior berth are usable even
// when *both* guards still occupy their original tiles.
fn outside(bat: Location) -> [Location; 2] {
    [
        site(9, 5),
        if bat == LOWER {
            site(8, 4)
        } else {
            site(10, 6)
        },
    ]
}

fn outside_reached(t: &Tower, root: Location, bat: Location) -> bool {
    outside(bat).into_iter().any(|s| t.rooted_ground(root, s))
}

pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    at: Location,
    rules: TurnRules,
) -> bool {
    if !ordinary(rules) {
        return false;
    }
    let Some(root) = root(t) else { return false };
    let earned = |bat| clear(t, bat) && outside_reached(t, root, bat);
    let approach = if BATS.contains(&at) {
        let other = if at == LOWER { UPPER } else { LOWER };
        outside(at).contains(&from) || (from == MOUTH && earned(other))
    } else {
        PATH.windows(2).any(|leg| leg == [from, at]) && BATS.into_iter().any(earned)
    };
    approach && t.rooted_ground(root, from)
}

/// Neither receipt may create the other one's witness. Prove both against the
/// occupied board, then project the wins and replay only the paid door prefix.
pub(in crate::game) fn restore(
    t: &mut Tower,
    taken: impl Fn(Location) -> bool,
    attack: i32,
) -> Result<()> {
    let root = root(t).context("F41 southeast requires its paid, rooted entrance")?;
    let dead = BATS.map(&taken);
    ensure!(dead.contains(&true), "no earned F41 southeast approach");
    for (bat, claimed) in BATS.into_iter().zip(dead) {
        if claimed {
            ensure!(
                matches!(t.floor(bat.floor).get(bat.at), Some(Tile::Enemy(e)) if e.id == 29 && attack > e.stats.defense)
                    && outside_reached(t, root, bat),
                "F41 southeast Bat without a damageable, independently rooted contact"
            );
        }
    }
    for (bat, killed) in BATS.into_iter().zip(dead) {
        if killed {
            t.clear(bat);
        }
    }
    // Each cleared Bat is physically adjacent to the same mouth. Its own
    // outside witness (above), not the mouth or the saved hero, proves access.
    ensure!(
        t.rooted_ground(root, MOUTH),
        "unreachable F41 southeast mouth"
    );
    for leg in PATH.windows(2) {
        if taken(leg[1]) {
            ensure!(
                t.rooted_ground(root, leg[0]),
                "F41 southeast claim without its paid prefix"
            );
            t.clear(leg[1]);
        }
    }
    Ok(())
}
