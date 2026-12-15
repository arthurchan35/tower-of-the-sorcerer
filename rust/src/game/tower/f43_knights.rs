//! F43's two original Black Knights flank one empty elbow. The nearer victory
//! opens the other's fighting berth, not a door, a spell exemption or the Jade.
use super::{Location, Tower, f43_link, foothold};
use crate::game::{Tile, TilePos, TurnRules};
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: 43,
        at: TilePos { col, row },
    }
}
pub(in crate::game) const KNIGHTS: [Location; 2] = [site(5, 8), site(6, 7)];
const OUTSIDE: [Location; 2] = [site(5, 9), site(7, 7)];
const ELBOW: Location = site(5, 7);

pub(super) fn inside(s: Location) -> bool {
    s == ELBOW || KNIGHTS.contains(&s)
}

/// Flood from the real F42 landing, never from a saved pose or F45's stair.
/// The target and Jade stay solid. A claimed center link cannot be used to
/// prove the very crossover that would justify its previously unrooted payment.
fn rooted(t: &Tower, target: Location, berth: Location) -> bool {
    t.early_landing(42, 43).is_some_and(|root| {
        let shut_link = f43_link::open(t, target) && {
            let payer = f43_link::approaches(t);
            !payer.west && !payer.east
        };
        foothold::walkable_avoiding(t, root, 43..=43, false, |s| {
            s == target || s == foothold::JADE_SHIELD || (shut_link && s == f43_link::LINK)
        })
        .contains(&berth)
    })
}

pub(in crate::game) fn may_fight(
    t: &Tower,
    from: Location,
    target: Location,
    rules: TurnRules,
) -> bool {
    let Some(i) = KNIGHTS.iter().position(|&s| s == target) else {
        return false;
    };
    let clear = |s: Location| t.floor(43).get(s.at).is_none();
    !rules.no_clip
        && !rules.invulnerable
        && ((from == ELBOW && clear(KNIGHTS[1 - i]))
            || (from == OUTSIDE[i]
                && if i == 0 {
                    clear(site(2, 10)) && clear(site(4, 10))
                } else {
                    clear(site(8, 10))
                }))
        && rooted(t, target, from)
}

/// Stage only requested, damageable ordinary kills. Two passes suffice even
/// when the eastern Knight was the sole reachable first fight. No HP/gold is
/// replayed; the existing global gear, wallet and reachable-ground checks follow.
pub(super) fn restore(t: &mut Tower, taken: impl Fn(Location) -> bool, attack: i32) -> Result<()> {
    let mut pending = KNIGHTS.map(&taken);
    for _ in KNIGHTS {
        for (i, knight) in KNIGHTS.into_iter().enumerate() {
            if pending[i]
                && [OUTSIDE[i], ELBOW]
                    .into_iter()
                    .any(|b| may_fight(t, b, knight, TurnRules::STANDARD))
            {
                ensure!(
                    matches!(t.floor(43).get(knight.at), Some(Tile::Enemy(e)) if e.id == 30 && attack > e.stats.defense),
                    "undamageable F43 northern Knight"
                );
                t.clear(knight);
                pending[i] = false;
            }
        }
    }
    ensure!(
        pending == [false; 2],
        "F43 northern Knight without a rooted pre-fight berth"
    );
    if taken(foothold::JADE_SHIELD) {
        ensure!(
            t.ordinary_berths(foothold::JADE_SHIELD).next().is_some(),
            "unreachable F43 Jade Shield"
        );
        t.clear(foothold::JADE_SHIELD);
    }
    Ok(())
}
