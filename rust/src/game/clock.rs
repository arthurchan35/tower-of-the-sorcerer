//! The F39 face is nine ordinary yellow doors, not a nine-key reward.
//! Only the two paid hands at three o’clock release the other doors and Item23.
use super::{DoorColor, ItemKind, Location, Tile, TilePos, Tower, TurnRules};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};

pub(super) const FLOOR: i32 = 39;
const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: FLOOR,
        at: TilePos { col, row },
    }
}
pub(super) const ENTRY: Location = site(10, 9); // landing from F38
pub(super) const BLUE: Location = site(1, 3);
pub(super) const FACE: [Location; 9] = [
    site(1, 9),
    site(3, 9),
    site(5, 9),
    site(1, 7),
    site(3, 7),
    site(5, 7),
    site(1, 5),
    site(3, 5),
    site(5, 5),
];
pub(super) const DROP: Location = FACE[4];
const HANDS: u16 = (1 << 1) | (1 << 5);
fn bit(site: Location) -> Option<u16> {
    (site.floor == FLOOR)
        .then(|| FACE.iter().position(|&s| s == site))
        .flatten()
        .map(|i| 1 << i)
}
pub(super) fn owns(site: Location) -> bool {
    bit(site).is_some()
}
pub(super) fn room(site: Location) -> bool {
    site.floor == FLOOR && (site == BLUE || (site.at.col < 7 && site.at.row > 3))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum Mirror {
    Ground,
    Held,
    Spent,
    SpentF41,
}

/// Only actual yellow payments are journaled: the seven automatic openings
/// are a projection, never zero-cost ordinary door deltas or seven debits.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Face {
    paid: u16,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) mirror: Option<Mirror>,
}

impl Face {
    fn valid(self) -> bool {
        (1..1 << FACE.len()).contains(&self.paid) && (self.paid == HANDS) == self.mirror.is_some()
    }

    fn paid(self, site: Location) -> bool {
        bit(site).is_some_and(|bit| self.paid & bit != 0)
    }

    /// Variation in yellow balance vs opening each currently empty door by hand.
    pub(super) fn released(self) -> i64 {
        if self.mirror.is_some() { 7 } else { 0 }
    }

    fn release(self, tower: &mut Tower) {
        for door in FACE {
            if !self.paid(door) {
                tower.clear(door);
            }
        }
        if self.mirror == Some(Mirror::Ground) {
            tower.set(DROP, Tile::Item(ItemKind::Mirror));
        }
    }
}

fn ordinary(rules: TurnRules) -> bool {
    !rules.no_clip && !rules.invulnerable
}

fn approach_open(tower: &Tower) -> bool {
    [site(3, 1), site(7, 1)]
        .iter()
        .all(|s| tower.floor(FLOOR).get(s.at).is_none())
}

/// Use the original southern corridor and the single blue entrance. A phased
/// position, even after turning the toggles off, cannot pay or collect remotely.
pub(super) fn may_touch(tower: &Tower, from: Location, target: Location, rules: TurnRules) -> bool {
    ordinary(rules)
        && approach_open(tower)
        && (target == BLUE || tower.floor(FLOOR).get(BLUE.at).is_none())
        && tower.clock_ground(from)
}

/// Called only after a real yellow key was paid and the door cleared.
pub(super) fn record_payment(tower: &mut Tower, door: Location) -> bool {
    let Some(bit) = bit(door) else { return false };
    let face = tower.clock.get_or_insert(Face {
        paid: 0,
        mirror: None,
    });
    face.paid |= bit;
    if face.paid != HANDS {
        return false;
    }
    face.mirror = Some(Mirror::Ground);
    let solved = *face;
    solved.release(tower);
    true
}

pub(super) fn collect(
    tower: &mut Tower,
    from: Location,
    target: Location,
    rules: TurnRules,
) -> bool {
    if target != DROP || !may_touch(tower, from, target, rules) {
        return false;
    }
    let Some(face) = &mut tower.clock else {
        return false;
    };
    if face.mirror != Some(Mirror::Ground) {
        return false;
    }
    face.mirror = Some(Mirror::Held);
    true
}

pub(super) fn reflect(tower: &mut Tower, hero: &mut Location, rules: TurnRules) -> bool {
    if !tower.has_mirror() || !ordinary(rules) {
        return false;
    }
    if let Some(target) = super::down_flyer::reflect(tower, *hero) {
        tower.clock.as_mut().unwrap().mirror = Some(Mirror::SpentF41);
        *hero = target;
        return true;
    }
    if !tower.clock_ground(*hero) {
        return false;
    }
    let edge = super::GRID_SIZE - 1;
    let target = site(edge - hero.at.col, edge - hero.at.row);
    // Both ends must be empty and have a real walk back, without spending
    // another key or seeding a pocket with the Mirror's own destination.
    if target == *hero || !tower.clock_ground(target) {
        return false;
    }
    tower.clock.as_mut().unwrap().mirror = Some(Mirror::Spent);
    *hero = target;
    true
}

pub(super) fn restore(tower: &mut Tower, face: Option<Face>) -> Result<()> {
    let blue_open = tower.floor(FLOOR).get(BLUE.at).is_none();
    ensure!(
        !blue_open || approach_open(tower) && tower.clock_ground(BLUE),
        "unreachable F39 clock entrance"
    );
    let Some(face) = face else { return Ok(()) };
    ensure!(
        blue_open && face.valid(),
        "invalid F39 payments or Mirror phase"
    );
    for door in FACE {
        ensure!(
            tower.floor(FLOOR).get(door.at) == Some(&Tile::Door(DoorColor::Yellow)),
            "unexpected F39 clock door"
        );
        if face.paid(door) {
            tower.clear(door);
        }
    }
    // Prove every paid door from the real landing BEFORE projecting the free
    // doors or the prize. Neither the Mirror nor a save's hero is a flood seed.
    ensure!(
        FACE.into_iter()
            .filter(|&d| face.paid(d))
            .all(|d| tower.clock_ground(d)),
        "unreachable paid F39 clock door"
    );
    if face.mirror.is_some() {
        face.release(tower);
    }
    tower.clock = Some(face);
    Ok(())
}
