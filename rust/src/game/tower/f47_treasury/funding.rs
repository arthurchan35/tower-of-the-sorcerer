//! Witness a possible earlier route, not an exact history of every key.
use super::{PRIOR_YELLOWS, on};
use crate::game::{Direction, DoorColor, GRID_SIZE, Tile, TilePos, Tower, tower::f43_high};
use std::{cmp::Reverse, collections::BinaryHeap};

/// The two possible pre-room wallets share one route through F43. The
/// northwest Blue, ten fixed Yellows and both parts of the actual F46 transfer are paid.
/// F41 can supply n−1 extra Yellows, but that costs another eastern Blue.
fn budgets(
    y: i64,
    inner: i64,
    b: i64,
    prison: bool,
    prior_y: i64,
    prior_b: i64,
) -> impl Iterator<Item = (i64, i64)> {
    let y = y - PRIOR_YELLOWS.len() as i64 - prior_y;
    let b = b - 1 - i64::from(prison) - prior_b;
    [(y, b), (y + inner - 1, b - 1)]
        .into_iter()
        .take(if inner > 0 { 2 } else { 1 })
}

#[cfg(test)]
pub(in crate::game::tower) fn funded(
    y: i64,
    inner: i64,
    b: i64,
    prison: bool,
    room_blue: bool,
    prior_y: i64,
    prior_b: i64,
) -> bool {
    budgets(y, inner, b, prison, prior_y + 2, prior_b)
        .any(|(y, b)| y >= 1 && b >= i64::from(room_blue))
}

/// F43's west Blue is a direct free aisle after payment. Its alternative may
/// be the west High crossing or a longer east/center route. Hold all Blues
/// solid and price only real cleared Yellow doors (the final (0,3) is already
/// in our fixed prefix). Both routes use a genuine F42 landing, never F45.
pub(in crate::game::tower) fn no_blue_crossing(t: &Tower, base: &Tower, power: i32) -> Option<i64> {
    let root = t.early_landing(42, 43)?.at;
    let floor = t.floor(43);
    let original = base.floor(43);
    let mut best = [[i64::MAX; GRID_SIZE as usize]; GRID_SIZE as usize];
    best[root.row as usize][root.col as usize] = 0;
    let mut todo = BinaryHeap::from([Reverse((0, root))]);
    while let Some(Reverse((cost, p))) = todo.pop() {
        if p == TilePos::new(0, 1) {
            return Some(cost);
        }
        if best[p.row as usize][p.col as usize] != cost {
            continue;
        }
        for d in [
            Direction::Up,
            Direction::Down,
            Direction::Right,
            Direction::Left,
        ] {
            let q = p.step(d);
            if !q.in_bounds() || floor.get(q).is_some() {
                continue;
            }
            let extra = match original.get(q) {
                Some(Tile::Door(DoorColor::Blue | DoorColor::Red)) => continue,
                Some(Tile::Door(DoorColor::Yellow)) if q != TilePos::new(0, 3) => i64::from(
                    !t.master_key
                        .as_ref()
                        .is_some_and(|u| u.opened(super::on(43, q.col, q.row))),
                ),
                Some(Tile::Enemy(e)) if power <= e.stats.defense => continue,
                _ => 0,
            };
            // A live west High has always blocked some square of this
            // one-wide north/south rail. A displaced body isn't a free gate.
            if q == f43_high::ANCHOR.at
                && [f43_high::NORTH, f43_high::SOUTH]
                    .into_iter()
                    .any(|s| matches!(floor.get(s.at),Some(Tile::Enemy(e)) if e.id==27))
            {
                continue;
            }
            let next = cost + extra;
            let min = &mut best[q.row as usize][q.col as usize];
            if next < *min {
                *min = next;
                todo.push(Reverse((next, q)));
            }
        }
    }
    None
}

pub(in crate::game::tower) struct Credit {
    pub independent_y: i64,
    pub inner_y: i64,
    pub independent_b: i64,
    pub prison_blue: bool,
}
/// Count F41 refunds only when their old guard was damageable without using
/// the late gem. They may otherwise have been picked up after the new room.
pub(in crate::game::tower) fn witness(
    t: &Tower,
    base: &Tower,
    c: Credit,
    pre_gem: i32,
    pre_jade: i32,
    goal: &super::Goal,
) -> bool {
    let inner = if matches!(base.floor(41).get(crate::game::down_flyer::inner_east::SLIME.at),Some(Tile::Enemy(e)) if pre_gem>e.stats.defense)
    {
        c.inner_y
    } else {
        0
    };
    // In the final board an actual bulk opening can satisfy the later
    // transfer, but it never costs a hand-paid Yellow. The joint Key witness
    // separately proves that this transfer did not fund its own acquisition.
    let wings = crate::game::down_flyer::wing::active(t).then(|| {
        super::super::master_key::wing_budgets(
            t,
            base,
            pre_gem,
            inner,
            (c.independent_y, c.independent_b - i64::from(c.prison_blue)),
        )
    });
    let fits = |y, b| {
        super::super::f46_passage::Berth::Upstairs
            .routes(t)
            .any(|m| {
                let (transfer_y, transfer_b) = m.paid(t).additional(Default::default());
                if let Some(ws) = &wings {
                    return ws.iter().any(|&(wy, wb)| {
                        goal.funded_from(
                            wy - PRIOR_YELLOWS.len() as i64 - y - transfer_y,
                            wb - 1 - b - transfer_b,
                        )
                    });
                }
                budgets(
                    c.independent_y,
                    inner,
                    c.independent_b,
                    c.prison_blue,
                    y + transfer_y,
                    b + transfer_b,
                )
                .any(|(y, b)| goal.funded_from(y, b))
            })
    };
    let west = on(43, 0, 7);
    (t.floor(west.floor).get(west.at).is_none() && fits(0, 1))
        || no_blue_crossing(t, base, pre_jade).is_some_and(|y| fits(y, 0))
}
