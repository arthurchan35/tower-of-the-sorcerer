//! The Master Key opens the current floor's ordinary Yellow doors in one action.
//! Story owners may reserve a real payment or supply a safe, stationary release.
//! The southwest treasury itself is a corridor of ordinary encounters.
mod funding;
use super::{
    f43_high, f43_knights, f43_link,
    f46_passage::{self, Berth},
    f47_treasury, foothold,
};
use crate::game::{
    DoorColor, Floor, ItemKind, Location, PlayerStats, Tile, TilePos, Tower, TurnRules, clock,
    down_flyer, east_wing, flyer, guard_cache, knight_vault, magic_guard, wizard,
};
use anyhow::{Result, ensure};
pub(super) use funding::{Sources, witness};
#[cfg(test)]
pub(super) use funding::{old_ground_credits, verify_cash_and_named_order};
use serde::{Deserialize, Serialize};

const fn at(x: i32, y: i32) -> Location {
    Location {
        floor: wizard::EAST_AISLE,
        at: TilePos { col: x, row: y },
    }
}
pub(in crate::game) const BLUE: Location = at(5, 0);
pub(in crate::game) const ITEM: Location = at(2, 3);
use f46_passage::BLUE_PAYER;
const WARD_PAYER: Location = at(9, 5);

/// The Blue mouth and original masonry enclose this single treasury pocket.
pub(in crate::game) fn inside(p: Location) -> bool {
    p.floor == BLUE.floor
        && matches!(
            (p.at.col, p.at.row),
            (0..=5, 0) | (0, 1..=5) | (1..=4, 5) | (4, 3..=4) | (2..=4, 2) | (2, 3)
        )
}

fn standard(r: TurnRules) -> bool {
    !r.no_clip && !r.invulnerable
}
fn vacant(t: &Tower, s: Location) -> bool {
    t.floor(s.floor).get(s.at).is_none()
}

fn lower_landing(t: &Tower, floor: i32) -> Option<Location> {
    if floor == t.start.floor {
        return Some(t.start);
    }
    let below = if floor == wizard::ANTECHAMBER {
        43
    } else {
        floor - 1
    };
    // Include the F10 Captain's dynamic F11 staircase, not just static links.
    t.floors.get(&below)?.iter().find_map(|(at, tile)| {
        matches!(tile, Tile::Stairs(_))
            .then(|| t.landing(Location { floor: below, at }))
            .flatten()
            .filter(|p| p.floor == floor)
    })
}

fn ground(t: &Tower, s: Location, blocked: impl Fn(Location) -> bool) -> bool {
    vacant(t, s)
        && !blocked(s)
        && lower_landing(t, s.floor).is_some_and(|root| {
            vacant(t, root)
                && !blocked(root)
                && foothold::walkable_avoiding(t, root, s.floor..=s.floor, false, blocked)
                    .contains(&s)
        })
}
pub(in crate::game) fn contact(t: &Tower, from: Location, target: Location, r: TurnRules) -> bool {
    from.floor == target.floor
        && standard(r)
        && Berth::Treasury.routes(t).next().is_some()
        && (vacant(t, BLUE) || target == BLUE && from == BLUE_PAYER)
        && ground(t, from, |_| false)
}

pub(super) fn validate_layout(f: &Floor) -> Result<()> {
    ensure!(
        f.get(BLUE.at) == Some(&Tile::Door(DoorColor::Blue))
            && f.get(ITEM.at) == Some(&Tile::Item(ItemKind::MasterKey)),
        "missing F46 Master Key or real Blue entrance"
    );
    Ok(())
}

/// The catalogue in force at the actual use survives saving under a later
/// content version. Unmarked uses are those recorded by v48.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
enum Catalogue {
    #[default]
    #[serde(rename = "v48")]
    Original,
    #[serde(rename = "v49")]
    WithConnector,
}
impl Catalogue {
    fn original(&self) -> bool {
        *self == Self::Original
    }
    fn includes(self, s: Location) -> bool {
        self != Self::Original || s != f46_passage::CONNECTOR
    }
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub(in crate::game) struct Use {
    pub(super) origin: Location,
    #[serde(default, skip_serializing_if = "Catalogue::original")]
    catalogue: Catalogue,
    /// Stable, canonical board order. Never includes a hand-paid or clock door.
    pub(super) doors: Vec<TilePos>,
}
impl Use {
    pub(super) fn legacy(&self) -> bool {
        self.catalogue.original()
    }
    /// Evaluate both original use and prior acquisition on the *pre*-use
    /// board. A subsequently hand-opened connector did not exist for v48.
    fn before<R>(&self, t: &mut Tower, evaluate: impl FnOnce(&mut Tower) -> R) -> R {
        let historical = self.legacy() && vacant(t, f46_passage::CONNECTOR);
        let positions = || {
            self.doors
                .iter()
                .map(|&at| Location { at, ..self.origin })
                .chain(historical.then_some(f46_passage::CONNECTOR))
        };
        for p in positions() {
            t.set(p, Tile::Door(DoorColor::Yellow));
        }
        let r = evaluate(t);
        for p in positions() {
            t.clear(p);
        }
        r
    }
    pub(super) fn opened(&self, p: Location) -> bool {
        self.origin.floor == p.floor && self.doors.binary_search(&p.at).is_ok()
    }
}

#[derive(Debug, Clone, Copy, Eq, PartialEq)]
enum Policy {
    Plain,
    Hand,
    Ward,
}
fn policy(s: Location) -> Policy {
    if s == wizard::WARD_GATE {
        return Policy::Ward;
    }
    if s == knight_vault::EXIT
        || guard_cache::blocks_phasing(s)
        || clock::owns(s)
        || f47_treasury::prior_yellow(s)
        || down_flyer::door(s)
        || magic_guard::outer_cache(s)
        || s == magic_guard::WEST_SUPPLY_GATE
        || s == down_flyer::northwest::GATE
        || down_flyer::southeast::GATES.contains(&s)
        || s == down_flyer::inner_east::GATE
        || s == east_wing::GATE
        || [
            f43_knights::NORTH_GATE,
            f43_high::GATE,
            f43_link::LINK,
            foothold::F43_RIM_GATE,
            foothold::F43_CENTER_GATE,
            foothold::F43_SOUTH_GATE,
            foothold::F43_LOWER_GATE,
            flyer::YELLOW,
            wizard::east_seal::YELLOW,
            wizard::SOUTHEAST_GATE,
            wizard::SYMMETRY_GATE,
            wizard::north_room::GATE,
            f47_treasury::YELLOW,
            f47_treasury::UPPER,
            wizard::WEST_YELLOW,
            wizard::LOWER_WEST_GATE,
        ]
        .contains(&s)
        || s.floor == wizard::ANTECHAMBER && wizard::health_gate(s.at)
    {
        Policy::Hand
    } else {
        Policy::Plain
    }
}

fn release(t: &Tower, from: Location, door: Location, stats: &PlayerStats) -> bool {
    match policy(door) {
        Policy::Plain => true,
        Policy::Hand => false,
        Policy::Ward => {
            from == WARD_PAYER
                && ground(t, from, |s| s == door)
                && wizard::can_retreat(t, from, stats)
        }
    }
}
/// Inspect every current Yellow before changing any one of them.
fn candidates(
    t: &Tower,
    from: Location,
    stats: &PlayerStats,
    catalogue: Catalogue,
) -> Vec<TilePos> {
    let mut found: Vec<_> = t
        .floor(from.floor)
        .iter()
        .filter_map(|(at, tile)| {
            (*tile == Tile::Door(DoorColor::Yellow)
                && catalogue.includes(Location { at, ..from })
                && release(t, from, Location { at, ..from }, stats))
            .then_some(at)
        })
        .collect();
    found.sort_unstable();
    found
}

pub(in crate::game) enum Refusal {
    NoKey,
    Ground,
    NoDoors,
}
pub(in crate::game) fn use_key(
    t: &mut Tower,
    from: Location,
    stats: &PlayerStats,
    r: TurnRules,
) -> Result<Vec<Location>, Refusal> {
    if !t.has_master_key() {
        return Err(Refusal::NoKey);
    }
    if !standard(r) {
        return Err(Refusal::Ground);
    }
    let catalogue = Catalogue::WithConnector;
    let doors = candidates(t, from, stats, catalogue);
    if doors.is_empty() {
        return Err(Refusal::NoDoors);
    }
    if !ground(t, from, mutable_berth) {
        return Err(Refusal::Ground);
    }
    let patches = doors
        .iter()
        .map(|&at| Location { at, ..from })
        .collect::<Vec<_>>();
    for &p in &patches {
        t.clear(p)
    }
    t.master_key = Some(Use {
        origin: from,
        catalogue,
        doors,
    });
    Ok(patches)
}
impl Tower {
    pub(crate) fn has_master_key(&self) -> bool {
        vacant(self, ITEM) && self.master_key.is_none()
    }
}

/// The Blue and the carried item are ordinary physical receipts. Accept a
/// partial fight path, but never a claimed cell beyond an untouched occupant.
pub(super) fn restore_room(t: &Tower, base: &Tower, hero: Location, power: i32) -> Result<()> {
    let floor = t.floor(BLUE.floor);
    let changed: Vec<_> = base
        .floor(BLUE.floor)
        .iter()
        .filter_map(|(at, tile)| {
            let s = Location { at, ..BLUE };
            (inside(s) && vacant(t, s)).then_some((s, tile))
        })
        .collect();
    if changed.is_empty() && !inside(hero) {
        return Ok(());
    }
    ensure!(
        Berth::Treasury.routes(t).next().is_some()
            && vacant(t, BLUE)
            && ground(t, BLUE_PAYER, |p| p == BLUE),
        "F46 treasury needs a rooted Yellow route and its own Blue"
    );
    let prefix = foothold::walkable_avoiding(t, BLUE_PAYER, 46..=46, false, |s| {
        s != BLUE_PAYER && !inside(s)
    });
    ensure!(
        changed.iter().all(|(p, tile)| prefix.contains(p)
            && !matches!(tile,Tile::Enemy(e) if power<=e.stats.defense))
            && (!inside(hero) || prefix.contains(&hero) && floor.get(hero.at).is_none()),
        "unreachable F46 treasury contact"
    );
    Ok(())
}

/// Occupants which may later replace empty ground cannot be permanent proof of
/// a spend. Hand-use only from a berth whose route survives an authored closure.
fn mutable_berth(s: Location) -> bool {
    use crate::game::{guard_cache, knight_vault, shield_trap};
    s == knight_vault::REAR
        || knight_vault::SEALS.contains(&s)
        || s == shield_trap::WALL
        || guard_cache::was_open_ground(s)
        || f43_high::rail(s)
        || f47_treasury::rail(s)
        || [
            wizard::high::ANCHOR,
            wizard::high::PIN,
            wizard::north_room::ANCHOR,
            wizard::north_room::PIN,
        ]
        .contains(&s)
}
pub(super) fn restore_use(
    t: &mut Tower,
    base: &Tower,
    u: Option<Use>,
    stats: &PlayerStats,
) -> Result<()> {
    let Some(u) = u else { return Ok(()) };
    ensure!(
        t.has_master_key()
            && base.floors.contains_key(&u.origin.floor)
            && u.origin.at.in_bounds()
            && !u.doors.is_empty()
            && u.doors.len() <= (crate::game::GRID_SIZE * crate::game::GRID_SIZE) as usize
            && u.doors.windows(2).all(|w| w[0] < w[1]),
        "invalid Master Key receipt"
    );
    let positions = u
        .doors
        .iter()
        .map(|&at| Location { at, ..u.origin })
        .collect::<Vec<_>>();
    ensure!(
        positions.iter().all(|&s| s.at.in_bounds()
            && base.floor(s.floor).get(s.at) == Some(&Tile::Door(DoorColor::Yellow))
            && vacant(t, s)
            && u.catalogue.includes(s)
            && policy(s) != Policy::Hand),
        "invalid Master Key target"
    );
    ensure!(
        u.before(t, |before| ground(before, u.origin, mutable_berth)
            && u.doors == candidates(before, u.origin, stats, u.catalogue)),
        "Master Key origin or exact batch not independently reachable"
    );
    t.master_key = Some(u);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_materialized_yellow_roles_are_counted_once_and_the_clock_is_not_a_hallway() {
        let t = Tower::bundled().unwrap();
        let mut count = [0; 3];
        for (&floor, f) in &t.floors {
            for (at, tile) in f.iter() {
                if *tile == Tile::Door(DoorColor::Yellow) {
                    let p = Location { floor, at };
                    count[match policy(p) {
                        Policy::Plain => 0,
                        Policy::Hand => 1,
                        Policy::Ward => 2,
                    }] += 1;
                    if floor == 39 {
                        assert_eq!(policy(p) == Policy::Hand, clock::FACE.contains(&p));
                    }
                }
            }
        }
        assert_eq!(count, [171, 62, 1]);
    }
}
