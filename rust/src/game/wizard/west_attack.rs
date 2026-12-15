//! After the lower Blue, either pay the upper Blue or defeat the Knight between
//! the two shelves. Each is a distinct receipt; neither pays for the other.
use super::{ANTECHAMBER, Location, Tile, TilePos, Tower, WEST_DEFENSE_GATE};
use crate::game::TurnRules;
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: ANTECHAMBER,
        at: TilePos { col, row },
    }
}
const BERTH: Location = site(0, 6);
const LOWER_END: Location = site(2, 6);
const UPPER_END: Location = site(2, 8);
pub(in crate::game) const KNIGHT: Location = site(2, 7);
pub(in crate::game) const GATE: Location = site(0, 7);
pub(in crate::game) const GEMS: [Location; 2] = [site(0, 8), site(1, 8)];

pub(in crate::game) fn target(s: Location) -> bool {
    s == KNIGHT || s == GATE || GEMS.contains(&s)
}

pub(in crate::game) fn inside(s: Location) -> bool {
    target(s) || s == UPPER_END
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
    if rules.no_clip || rules.invulnerable || !rooted(t) {
        return false;
    }
    let paid = clear(t, GATE);
    let won = clear(t, KNIGHT);
    let [west, east] = GEMS;
    if to == KNIGHT {
        // Keep the Knight solid during the search: the other shelf cannot
        // vouch for this side by walking through the fight itself.
        return [LOWER_END, UPPER_END].contains(&from)
            && t.ordinary_berths(KNIGHT).any(|p| p == from);
    }
    match to {
        GATE => from == BERTH || (won && from == west && clear(t, east) && clear(t, west)),
        s if s == west => (paid && from == GATE) || (won && from == east && clear(t, east)),
        s if s == east => (paid && from == west && clear(t, west)) || (won && from == UPPER_END),
        _ => false,
    }
}

/// Plan a witness, not a timestamp: keep both entrances blocked, then stage
/// only upper-shelf pickups reachable *without* killing the Knight. The
/// remaining claimed gems cannot contribute to the attack that defeated it.
pub(in crate::game) fn restore(
    t: &mut Tower,
    taken: impl Fn(Location) -> bool,
    attack: i32,
) -> Result<()> {
    let paid = taken(GATE);
    let won = taken(KNIGHT);
    ensure!(
        (paid || won) && rooted(t),
        "F45 upper shelf without its rooted lower Blue"
    );
    if paid {
        t.clear(GATE);
    }
    let mut remaining = GEMS.map(taken);
    if paid {
        for (i, gem) in GEMS.into_iter().enumerate() {
            if !remaining[i] {
                break;
            }
            t.clear(gem);
            remaining[i] = false;
        }
    }

    if won {
        let earned_later = remaining.iter().filter(|&&claimed| claimed).count() as i32;
        ensure!(
            matches!(t.floor(ANTECHAMBER).get(KNIGHT.at), Some(Tile::Enemy(e))
                if e.id == 30 && attack - 3 * earned_later > e.stats.defense)
                && t.ordinary_berths(KNIGHT)
                    .any(|p| [LOWER_END, UPPER_END].contains(&p)),
            "F45 upper Knight without a reachable pre-fight berth and sufficient attack"
        );
        t.clear(KNIGHT);
    }
    // From the newly earned crossing the east gem is first, then west.
    for (i, from) in [(1, UPPER_END), (0, GEMS[1])] {
        if remaining[i] {
            ensure!(
                may_touch(t, from, GEMS[i], TurnRules::STANDARD),
                "F45 attack gem behind an unearned approach"
            );
            t.clear(GEMS[i]);
        }
    }
    Ok(())
}
