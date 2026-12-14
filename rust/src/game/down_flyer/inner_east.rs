//! The Slime guards one paid pocket. Keep each prize solid until its own pickup.
use super::{Location, Tile, Tower, TurnRules, clear, east_root, ordinary, site};
use crate::game::Direction::{Down, Left, Right, Up};
use anyhow::{Context, Result, ensure};

pub(in crate::game) const SLIME: Location = site(7, 4);
pub(in crate::game) const GATE: Location = site(7, 3);
pub(in crate::game) const POTION: Location = site(8, 2);
pub(in crate::game) const GEM: Location = site(7, 0);
pub(in crate::game) const KEYS: [Location; 3] = [site(7, 1), site(8, 1), site(8, 0)];
const PRIZES: [Location; 5] = [POTION, GEM, KEYS[0], KEYS[1], KEYS[2]];
const BERTHS: [Location; 2] = [site(7, 5), site(8, 4)];
const ENTRY: Location = site(7, 2);

pub(in crate::game) fn target(s: Location) -> bool {
    s == SLIME || s == GATE || PRIZES.contains(&s)
}

pub(in crate::game) fn inside(s: Location) -> bool {
    target(s) || s == ENTRY
}

fn neighbors(s: Location) -> impl Iterator<Item = Location> {
    [Up, Down, Left, Right]
        .map(|d| Location {
            at: s.at.step(d),
            ..s
        })
        .into_iter()
}

pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    to: Location,
    rules: TurnRules,
) -> bool {
    let Some(root) = east_root(t) else {
        return false;
    };
    let legal = if to == SLIME {
        BERTHS.contains(&from)
    } else if to == GATE {
        from == SLIME && clear(t, SLIME)
    } else {
        PRIZES.contains(&to)
            && clear(t, SLIME)
            && clear(t, GATE)
            && inside(from)
            && neighbors(to).any(|p| p == from)
    };
    ordinary(rules) && legal && t.rooted_ground(root, from)
}

/// Use the existing corridor as the witness, never the saved hero or a refund.
/// Repeatedly remove only a claimed pickup with a *currently open* approach.
pub(in crate::game) fn restore(
    t: &mut Tower,
    taken: impl Fn(Location) -> bool,
    attack: i32,
    hero: Location,
) -> Result<()> {
    let root = east_root(t).context("F41 inner room without its paid, rooted east entrance")?;
    ensure!(
        taken(SLIME)
            && matches!(t.floor(SLIME.floor).get(SLIME.at),
        Some(Tile::Enemy(e)) if e.id == 28 && attack > e.stats.defense)
            && t.rooted_ground(root, BERTHS[0]),
        "F41 inner room before reachable Slime victory"
    );
    t.clear(SLIME);
    if taken(GATE) {
        ensure!(
            t.rooted_ground(root, SLIME),
            "F41 inner Yellow lacks its Slime berth"
        );
        t.clear(GATE);
    }
    let mut left = PRIZES.map(taken);
    while left.contains(&true) {
        let before = left;
        for (i, p) in PRIZES.into_iter().enumerate() {
            if left[i] && neighbors(p).any(|from| may_touch(t, from, p, TurnRules::STANDARD)) {
                t.clear(p);
                left[i] = false;
            }
        }
        ensure!(
            left != before,
            "F41 inner prizes require their paid, unblocked approach"
        );
    }
    ensure!(
        !inside(hero) || t.rooted_ground(root, hero),
        "unreachable F41 inner room pose"
    );
    Ok(())
}
