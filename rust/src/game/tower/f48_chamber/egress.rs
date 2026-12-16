//! Price a walk home with the already-earned board: no future kill, door,
//! dialogue, or loose potion can be borrowed to make the current turn legal.
use super::*;
use crate::game::{Stair, magic_guard};
use std::{
    cmp::Reverse,
    collections::{BinaryHeap, HashMap},
};

/// Exact minimum at the outside berth. Search the existing physical return
/// corridor backwards because the central pair halves *remaining* HP; a flat
/// charge after a half must not be added as if it happened before the half.
fn exterior(t: &Tower, immune: bool) -> Option<i32> {
    let f = t.floor(MOUTH.floor);
    let stair = site(10, 0);
    let downstream = t.landing(stair)?;
    if f.get(stair.at) != Some(&Tile::Stairs(Stair::Down)) {
        return None;
    }
    let landing = t.early_landing(47, 48)?.at;
    let start = 1 + if immune {
        0
    } else {
        wizard::retreat_cost(t, downstream, None)?
    };
    // Only current ground on the center aisle or paid top-row detour may
    // certify the exit. Do not cross a loose item, or seed the F49 stair.
    let corridor = |p: TilePos| {
        matches!(
            (p.col, p.row),
            (1..=4, 6) | (4..=10, 7) | (4, 8..=10) | (4..=10, 10) | (10, 1..=10)
        )
    };
    if !corridor(landing) || f.get(landing).is_some() {
        return None;
    }
    let mut best = HashMap::from([(landing, start)]);
    let mut queue = BinaryHeap::from([Reverse((start, landing))]);
    while let Some(Reverse((need, p))) = queue.pop() {
        if best.get(&p) != Some(&need) {
            continue;
        }
        if p == MOUTH.at {
            return Some(need);
        }
        let before = if immune {
            need
        } else {
            let half = p == magic_guard::CENTRAL_MIDPOINT && magic_guard::central_pair(f, None);
            need.saturating_mul(if half { 2 } else { 1 })
                .saturating_add(wizard::pulse(f, p, None))
        };
        for q in neighbors(p).filter(|&q| corridor(q) && f.get(q).is_none()) {
            if best.get(&q).is_none_or(|&v| v > before) {
                best.insert(q, before);
                queue.push(Reverse((before, q)));
            }
        }
    }
    None
}

/// Minimum *additional* HP spent getting from this position back to the
/// mouth. A caster blocking its one-cell neck can make that impossible.
pub(super) fn to_mouth(room: Room, pos: TilePos, immune: bool, actor: Tile) -> Option<i32> {
    if !room.ground(pos) {
        return None;
    }
    let mut queue = BinaryHeap::from([Reverse((0, pos, room))]);
    let mut best = HashMap::from([((pos, room), 0)]);
    while let Some(Reverse((cost, p, r))) = queue.pop() {
        if best.get(&(p, r)) != Some(&cost) {
            continue;
        }
        if p == MOUTH.at {
            return Some(cost);
        }
        for q in neighbors(p).filter(|&q| r.ground(q)) {
            let mut next = r;
            let sum = cost + next.arrive(q, immune, actor);
            if best.get(&(q, next)).is_none_or(|&v| v > sum) {
                best.insert((q, next), sum);
                queue.push(Reverse((sum, q, next)));
            }
        }
    }
    None
}

pub(in crate::game) fn admit(
    t: &Tower,
    at: Location,
    stats: &PlayerStats,
    loss: i32,
    removed: Option<TilePos>,
    arrival: bool,
) -> Result<i32, ActionResult> {
    let f = t.floor(DOOR.floor);
    let mut r = Room::read(f);
    let actor = high(f).map_or(Tile::Wall, |(_, a)| a);
    if let Some(p) = removed {
        r.clear(p);
    }
    let immune = stats.shield == Some(Shield::SacredShield);
    let hit = if arrival {
        r.arrive(at.at, immune, actor)
    } else {
        0
    };
    let local = to_mouth(r, at.at, immune, actor).ok_or(ActionResult::Bumped)?;
    let outside = exterior(t, immune).ok_or(ActionResult::Bumped)?;
    let hp_needed = outside + local + hit - (stats.health - loss);
    if hp_needed > 0 {
        Err(ActionResult::WizardRefused { hp_needed })
    } else {
        Ok(hit)
    }
}
pub(in crate::game) fn safe_standing(t: &Tower, hero: Location, stats: &PlayerStats) -> bool {
    admit(t, hero, stats, 0, None, false).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retiring_the_speaker_never_worsens_any_finite_earned_egress() {
        let t = Tower::bundled().unwrap();
        let (_, actor) = high(t.floor(DOOR.floor)).unwrap();
        let mut checked = [0, 0];
        for caster in std::iter::once(None).chain(POCKET.into_iter().map(|s| Some(s.at))) {
            for potion in [true, false] {
                if caster == Some(ELDER.at) || (potion && caster == Some(POTION.at)) {
                    continue;
                }
                let before = Room {
                    high: caster,
                    potion,
                    elder: true,
                };
                for immune in [false, true] {
                    for p in neighbors(ELDER.at).filter(|p| before.ground(*p)) {
                        let Some(cost) = to_mouth(before, p, immune, actor) else {
                            continue;
                        };
                        let after = Room {
                            elder: false,
                            ..before
                        };
                        assert!(
                            to_mouth(after, p, immune, actor).is_some_and(|n| n <= cost),
                            "{p:?} {before:?} immune={immune}"
                        );
                        checked[usize::from(immune)] += 1;
                    }
                }
            }
        }
        assert_eq!(checked, [35, 32]); // all finite speaking poses, including a defeated High
    }
}
