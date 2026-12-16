//! Reconstruct just this paid pocket, never seeding from a saved hero or an
//! upper-floor stair. The wire format stays a delta from the real original map.
use super::*;
use anyhow::Context;
use std::collections::{HashSet, VecDeque};

pub(in crate::game::tower) fn valid_delta(s: Location, empty: bool, enemy: bool) -> bool {
    empty && [DOOR, HIGH, POTION, ELDER].contains(&s) || enemy && POCKET.contains(&s) && s != HIGH
}

pub(in crate::game::tower) fn restore(
    t: &mut Tower,
    cleared: impl Fn(Location) -> bool,
    shifted: impl Fn(Location) -> bool,
    hero: Location,
    stats: &PlayerStats,
    had_sacred: bool,
) -> Result<()> {
    ensure!(
        cleared(DOOR) && rooted(t),
        "F48 pocket before its rooted paid Blue"
    );
    let f = t.floor(DOOR.floor);
    let (_, actor) = high(f).context("missing original F48 High")?;
    let offsets: Vec<_> = POCKET.into_iter().filter(|&s| shifted(s)).collect();
    ensure!(
        offsets.len() <= 1 && (offsets.is_empty() || cleared(HIGH)),
        "F48 High duplication"
    );
    let original = Room::read(f);
    let mut goal = original;
    for s in [HIGH, POTION, ELDER] {
        if cleared(s) || shifted(s) {
            goal.clear(s.at);
        }
    }
    if let Some(s) = offsets.first() {
        goal.high = Some(s.at);
    }
    let end = if inside(hero) { hero.at } else { MOUTH.at };
    let wearing = stats.shield == Some(Shield::SacredShield);
    let kit: &[bool] = if !had_sacred {
        &[false]
    } else if wearing {
        &[false, true]
    } else {
        &[false, true, false]
    };
    ensure!(
        reachable(original, goal, end, actor, stats.attack, kit),
        "impossible F48 chamber history"
    );
    t.clear(DOOR);
    for s in [HIGH, POTION, ELDER] {
        if cleared(s) || shifted(s) {
            t.clear(s);
        }
    }
    for s in offsets {
        t.set(s, actor);
    }
    Ok(())
}

fn reachable(
    original: Room,
    goal: Room,
    end: TilePos,
    actor: Tile,
    attack: i32,
    kit: &[bool],
) -> bool {
    let Tile::Enemy(e) = actor else {
        return false;
    };
    let start = (MOUTH.at, original, 0);
    let mut todo = VecDeque::from([start]);
    let mut seen = HashSet::from([start]);
    while let Some((p, r, k)) = todo.pop_front() {
        if p == end && r == goal && k + 1 == kit.len() {
            return true;
        }
        // Real equipment was acquired/replaced away from this pocket. Never
        // turn off spell damage while standing inside it to forge a caster pose.
        if p == MOUTH.at && k + 1 < kit.len() && seen.insert((p, r, k + 1)) {
            todo.push_back((p, r, k + 1));
        }
        for q in neighbors(p).filter(|&q| domain(q)) {
            let mut next = r;
            let landing = if r.high == Some(q) {
                if goal.high.is_some() || attack <= e.stats.defense {
                    continue;
                }
                next.high = None;
                q
            } else if r.elder && q == ELDER.at {
                if goal.elder {
                    continue;
                }
                next.elder = false;
                p
            } else if r.potion && q == POTION.at {
                if goal.potion {
                    continue;
                }
                next.potion = false;
                q
            } else {
                q
            };
            if landing != p {
                next.arrive(landing, kit[k], actor);
            }
            if seen.contains(&(landing, next, k))
                || egress::to_mouth(next, landing, kit[k], actor).is_none()
            {
                continue;
            }
            seen.insert((landing, next, k));
            todo.push_back((landing, next, k));
        }
    }
    false
}
