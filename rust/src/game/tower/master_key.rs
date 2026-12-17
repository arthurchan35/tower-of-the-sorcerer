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
    Blocker, DoorColor, Floor, ItemKind, Location, PlayerStats, Tile, TilePos, Tower, TurnRules,
    clock, down_flyer, east_wing, flyer, guard_cache, knight_vault, magic_guard, wizard,
};
use anyhow::{Result, ensure};
pub(super) use funding::wing_budgets;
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
    #[serde(rename = "v50")]
    WithNorthwest,
    #[serde(rename = "v51")]
    WithWings,
    #[serde(rename = "v52")]
    WithPassage,
}
impl Catalogue {
    fn original(&self) -> bool {
        *self == Self::Original
    }
    fn includes(self, s: Location) -> bool {
        (self != Self::Original || s != f46_passage::CONNECTOR)
            && (matches!(
                self,
                Self::WithNorthwest | Self::WithWings | Self::WithPassage
            ) || s != wizard::north_room::SOUTH)
            && (matches!(self, Self::WithWings | Self::WithPassage)
                || !down_flyer::wing::CONNECTORS.contains(&s))
            && (self == Self::WithPassage || s != super::f47_passage::WEST_Y)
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
    pub(super) fn current_catalogue(&self) -> bool {
        matches!(
            self.catalogue,
            Catalogue::WithNorthwest | Catalogue::WithWings | Catalogue::WithPassage
        )
    }
    pub(super) fn includes_wings(&self) -> bool {
        matches!(
            self.catalogue,
            Catalogue::WithWings | Catalogue::WithPassage
        )
    }
    pub(super) fn mutable_ground(&self, p: Location) -> bool {
        mutable_berth(p, self.catalogue)
    }
    pub(super) fn includes_passage(&self) -> bool {
        self.catalogue == Catalogue::WithPassage
    }
    /// Recreate the pre-use board for both the original berth and prior
    /// acquisition. An older use cannot borrow a subsequently introduced door.
    pub(super) fn before<R>(&self, t: &mut Tower, evaluate: impl FnOnce(&mut Tower) -> R) -> R {
        let prior_floor = (!self.includes_passage() && super::f47_passage::extended(t))
            .then(|| t.floor(47).clone());
        let [west, upper, east] = down_flyer::wing::CONNECTORS;
        let later = [
            f46_passage::CONNECTOR,
            wizard::north_room::SOUTH,
            west,
            upper,
            east,
            super::f47_passage::WEST_Y,
        ]
        .map(|p| (!self.catalogue.includes(p) && vacant(t, p)).then_some(p));
        let positions = || {
            self.doors
                .iter()
                .map(|&at| Location { at, ..self.origin })
                .chain(later.into_iter().flatten())
        };
        for p in positions() {
            t.set(p, Tile::Door(DoorColor::Yellow))
        }
        // A live east High could only have left its original anchor *after*
        // South opened. Its current body is not a historical obstruction.
        let returned = if !self.catalogue.includes(wizard::north_room::SOUTH)
            || self.opened(wizard::north_room::SOUTH)
        {
            wizard::north_room::return_east_to_anchor(t)
        } else {
            None
        };
        if let Some(f) = &prior_floor {
            use super::f47_passage::{Bodies, SLIME, WEST, WEST_Y};
            let bodies = Bodies::read(f);
            if let Some(p) = bodies.0[0] {
                t.clear(Location { at: p, ..WEST })
            }
            t.set(WEST, Tile::Blocker(Blocker::DormantEnemy(27)));
            t.set(SLIME, Tile::Blocker(Blocker::DormantEnemy(28)));
            t.set(
                WEST_Y,
                Tile::Blocker(Blocker::SealedGate(DoorColor::Yellow)),
            );
            if let Some(p) = bodies.0[2]
                && p != wizard::high::PIN.at
                && p != wizard::high::ANCHOR.at
            {
                let moved = Location { at: p, ..WEST };
                let actor = *f.get(p).unwrap();
                t.clear(moved);
                t.set(wizard::high::ANCHOR, actor);
            }
        }
        let result = evaluate(t);
        if let Some((p, body)) = returned {
            t.clear(wizard::north_room::ANCHOR);
            t.set(p, body)
        }
        for p in positions() {
            t.clear(p)
        }
        if let Some(f) = prior_floor {
            t.floors.insert(47, f);
        }
        result
    }
    pub(in crate::game) fn opened(&self, p: Location) -> bool {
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
    let catalogue = Catalogue::WithPassage;
    let doors = candidates(t, from, stats, catalogue);
    if doors.is_empty() {
        return Err(Refusal::NoDoors);
    }
    if !use_ground(t, from, catalogue) {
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

/// A new spend must never stand on a mutable berth. Crossing *empty* NW
/// rail is different once its only High is permanently pinned or defeated.
/// Older catalogues retain their exact path and origin rules.
fn use_ground(t: &Tower, origin: Location, catalogue: Catalogue) -> bool {
    if mutable_berth(origin, catalogue) {
        return false;
    }
    // The genuine F41 cut retires both bodies and separates the two old
    // stair landings. A physical, visited south return is not a new stair.
    if matches!(catalogue, Catalogue::WithWings | Catalogue::WithPassage)
        && origin.floor == 41
        && t.down_flyer.is_some_and(down_flyer::Phase::split)
    {
        return vacant(t, origin)
            && down_flyer::crossing(t)
            && [down_flyer::NORTH, down_flyer::SOUTH]
                .into_iter()
                .any(|root| t.rooted_ground(root, origin));
    }
    if origin.floor == 47 && catalogue == Catalogue::WithPassage && super::f47_passage::extended(t)
    {
        return vacant(t, origin) && super::f47_passage::historically_open(t, origin);
    }
    let fixed = matches!(
        catalogue,
        Catalogue::WithNorthwest | Catalogue::WithWings | Catalogue::WithPassage
    ) && origin.floor == wizard::north_room::GATE.floor
        && wizard::north_room::settled_north(t.floor(origin.floor));
    ground(t, origin, |p| {
        mutable_berth(p, catalogue) && !(fixed && wizard::north_room::rail(p) && vacant(t, p))
    })
}

/// Occupants which may later replace empty ground cannot be permanent proof of
/// a spend. Hand-use only from a berth whose route survives an authored closure.
fn mutable_berth(s: Location, catalogue: Catalogue) -> bool {
    use crate::game::{guard_cache, knight_vault, shield_trap};
    (matches!(
        catalogue,
        Catalogue::WithNorthwest | Catalogue::WithWings | Catalogue::WithPassage
    ) && wizard::north_room::rail(s))
        || (matches!(catalogue, Catalogue::WithWings | Catalogue::WithPassage)
            && down_flyer::wing::mobile_ground(s))
        || s == knight_vault::REAR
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
    let historical = u.origin.floor == 47
        && super::f47_passage::extended(t)
        && !mutable_berth(u.origin, u.catalogue);
    ensure!(
        u.before(t, |before| (historical
            || use_ground(before, u.origin, u.catalogue))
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
    fn only_paid_terminal_north_rail_is_through_ground_and_never_a_v50_origin() {
        use wizard::north_room::{ANCHOR, APPRENTICE, GATE, PIN, SOUTH};
        let mut t = Tower::bundled().unwrap();
        t.vampire = crate::game::vampire::Phase::Complete;
        for p in [
            crate::game::jar::GOLDEN_GATE,
            GATE,
            SOUTH,
            APPRENTICE,
            at(8, 7),
        ] {
            t.clear(p)
        }
        let to = at(10, 7);
        let present = Catalogue::WithNorthwest;
        let check = |t: &Tower| use_ground(t, to, present);
        let high = *t.floor(46).get(ANCHOR.at).unwrap();
        assert!(!check(&t)); // The sole physical passage cannot use an unsettled body.
        t.clear(ANCHOR);
        t.set(at(3, 10), high);
        assert!(!check(&t));
        t.clear(at(3, 10));
        for pinned in [true, false] {
            if pinned {
                t.set(PIN, high)
            } else {
                t.clear(PIN)
            }
            assert!(check(&t));
            assert!(!use_ground(&t, PIN, present));
            assert!(!use_ground(&t, at(4, 10), present));
            assert!(!use_ground(&t, to, Catalogue::WithConnector));
            for (door, color) in [
                (crate::game::jar::GOLDEN_GATE, DoorColor::Blue),
                (GATE, DoorColor::Yellow),
                (SOUTH, DoorColor::Yellow),
            ] {
                t.set(door, Tile::Door(color));
                assert!(!check(&t));
                t.clear(door)
            }
        }
    }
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
        assert_eq!(count, [176, 62, 1]);
    }
}
