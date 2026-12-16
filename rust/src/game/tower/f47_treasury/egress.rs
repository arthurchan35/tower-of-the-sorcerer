//! Directed shortest path on (hero, actual High). Only this turn's removal
//! is projected. No walking through a loose key, gem, caster or unpaid door.
use super::*;
use crate::game::{ActionResult, PlayerStats, Shield};
use std::collections::HashMap;

fn reserve(
    t: &Tower,
    at: Location,
    removed: Option<TilePos>,
    arrival: bool,
    immune: bool,
) -> Option<(i32, i32)> {
    let floor = t.floor(47);
    let actor = rail::body(floor);
    let mut body = actor.map(|(p, _)| p).filter(|&p| Some(p) != removed);
    let ground_tile = |p| {
        floor
            .get(p)
            .copied()
            .filter(|_| Some(p) != removed && actor.is_none_or(|(q, _)| p != q))
    };
    let tile = |p, caster| {
        if Some(p) == caster {
            actor.map(|(_, t)| t)
        } else {
            ground_tile(p)
        }
    };
    let tick = |p, caster| {
        let hit = if immune {
            0
        } else {
            wizard::pulse_with(p, |q| tile(q, caster))
        };
        let next = rail::after_arrival(caster, p, immune, |q| ground_tile(q).is_none());
        (hit, next)
    };
    if tile(at.at, body).is_some() {
        return None;
    }
    let mut hit = 0;
    if arrival {
        (hit, body) = tick(at.at, body);
    }
    let exterior = if immune {
        0
    } else {
        wizard::retreat_cost(t, at, removed)?
    };
    let mut best = HashMap::from([((at.at, body), 0)]);
    let mut queue = BinaryHeap::from([Reverse((0, at.at, body))]);
    while let Some(Reverse((cost, p, b))) = queue.pop() {
        if p == MOUTH.at {
            return Some((hit, cost + exterior));
        }
        if best.get(&(p, b)) != Some(&cost) {
            continue;
        }
        for q in neighbors(p) {
            if !domain(q) || tile(q, b).is_some() {
                continue;
            }
            let (charge, n) = tick(q, b);
            let next = cost + charge;
            if best.get(&(q, n)).is_none_or(|&old| next < old) {
                best.insert((q, n), next);
                queue.push(Reverse((next, q, n)));
            }
        }
    }
    None
}

pub(in crate::game) fn minimum(t: &Tower, at: Location, removed: Option<TilePos>) -> i32 {
    reserve(t, at, removed, false, false).map_or(i32::MAX, |(_, cost)| cost + 1)
}

pub(in crate::game) fn admit(
    t: &Tower,
    at: Location,
    stats: &PlayerStats,
    combat_loss: i32,
    removed: Option<TilePos>,
    arrival: bool,
) -> Result<i32, ActionResult> {
    let (hit, cost) = reserve(
        t,
        at,
        removed,
        arrival,
        stats.shield == Some(Shield::SacredShield),
    )
    .ok_or(ActionResult::Bumped)?;
    let hp_needed = 1 + cost + hit - (stats.health - combat_loss);
    if hp_needed > 0 {
        Err(ActionResult::WizardRefused { hp_needed })
    } else {
        Ok(hit)
    }
}
