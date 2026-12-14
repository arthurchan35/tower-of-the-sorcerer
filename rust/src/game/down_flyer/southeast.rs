//! A fixed Bat guards a dead end reached from either side of the paid east corridor.
use super::{
    Location, NORTH, Phase, SOUTH, Tile, Tower, TurnRules, clear, gauntlet, ordinary, site,
};
use anyhow::{Result, ensure};

const BLUE: Location = site(6, 5);
pub(in crate::game) const BAT: Location = site(9, 4);
const BERTHS: [Location; 2] = [site(9, 5), site(8, 4)];
pub(in crate::game) const MOUTH: Location = site(10, 4);
pub(in crate::game) const GATES: [Location; 3] = [site(10, 3), site(10, 2), site(10, 1)];
pub(in crate::game) const POTION: Location = site(10, 0);
const PATH: [Location; 5] = [MOUTH, GATES[0], GATES[1], GATES[2], POTION];
pub(in crate::game) const TARGETS: [Location; 5] = [BAT, GATES[0], GATES[1], GATES[2], POTION];

pub(in crate::game) fn inside(site: Location) -> bool {
    site == MOUTH || TARGETS.contains(&site)
}

pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    target: Location,
    r: TurnRules,
) -> bool {
    let berth = if target == BAT {
        BERTHS.contains(&from)
    } else {
        PATH.windows(2).any(|leg| leg == [from, target])
    };
    if !berth || !ordinary(r) || !clear(t, BLUE) || !gauntlet::complete(t) {
        return false;
    }
    // A visit or an already-claimed room alone never creates an entrance across the cut.
    let root = if t.down_flyer.is_some_and(Phase::split) {
        if !t.visited_f42 {
            return false;
        }
        SOUTH
    } else {
        NORTH
    };
    t.rooted_ground(root, from)
}

/// Replay only the ordinary Empty deltas, after projecting the Highs, with the Bat
/// still solid when testing its original approach. No historical HP or loot credit.
pub(in crate::game) fn restore(t: &mut Tower, cleared: [bool; 5], attack: i32) -> Result<()> {
    ensure!(
        cleared[0]
            && matches!(t.floor(BAT.floor).get(BAT.at), Some(Tile::Enemy(e)) if e.id == 29 && attack > e.stats.defense)
            && BERTHS
                .into_iter()
                .any(|from| may_touch(t, from, BAT, TurnRules::STANDARD)),
        "F41 southeast Bat without a damageable, independently rooted contact"
    );
    t.clear(BAT);
    for (leg, &taken) in PATH.windows(2).zip(&cleared[1..]) {
        if taken {
            ensure!(
                may_touch(t, leg[0], leg[1], TurnRules::STANDARD),
                "F41 southeast claim without its paid prefix"
            );
            t.clear(leg[1]);
        }
    }
    Ok(())
}
