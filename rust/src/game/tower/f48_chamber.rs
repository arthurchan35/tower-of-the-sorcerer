//! The northwest F48 room has one paid mouth. Its High reacts to a *physical*
//! arrival, not to opening the door or hearing the elder's advice.
mod egress;
mod history;
pub(in crate::game) use egress::{admit, safe_standing};
pub(super) use history::{restore, valid_delta};

use super::{Location, Tower, foothold};
use crate::game::{
    ActionResult, Direction, DoorColor, Floor, ItemKind, NotepadElder, PlayerStats, Shield, Tile,
    TilePos, TurnRules, wizard,
};
use anyhow::{Result, ensure};

const fn site(col: i32, row: i32) -> Location {
    Location {
        floor: wizard::EAST_ENTRY,
        at: TilePos { col, row },
    }
}
pub(in crate::game) const MOUTH: Location = site(1, 6);
pub(in crate::game) const DOOR: Location = site(1, 7);
pub(in crate::game) const HIGH: Location = site(1, 8);
pub(in crate::game) const POTION: Location = site(1, 10);
pub(in crate::game) const ELDER: Location = site(2, 9);
const POCKET: [Location; 9] = [
    site(0, 8),
    HIGH,
    site(2, 8),
    site(0, 9),
    site(1, 9),
    ELDER,
    site(0, 10),
    POTION,
    site(2, 10),
];
pub(in crate::game) fn inside(s: Location) -> bool {
    s == DOOR
        || s.floor == DOOR.floor && (0..=2).contains(&s.at.col) && (8..=10).contains(&s.at.row)
}
fn domain(p: TilePos) -> bool {
    p == MOUTH.at || inside(Location { at: p, ..MOUTH })
}
fn neighbors(p: TilePos) -> impl Iterator<Item = TilePos> {
    [
        Direction::Left,
        Direction::Right,
        Direction::Up,
        Direction::Down,
    ]
    .into_iter()
    .map(move |d| p.step(d))
}
fn high(f: &Floor) -> Option<(TilePos, Tile)> {
    POCKET.into_iter().find_map(|s| {
        f.get(s.at)
            .copied()
            .filter(|t| matches!(t,Tile::Enemy(e) if e.id==wizard::high::ID))
            .map(|t| (s.at, t))
    })
}
pub(in crate::game) fn validate_layout(f: &Floor) -> Result<()> {
    ensure!(
        f.get(DOOR.at) == Some(&Tile::Door(DoorColor::Blue))
            && f.get(ELDER.at) == Some(&NotepadElder::DiceSeal.tile())
            && f.get(POTION.at) == Some(&Tile::Item(ItemKind::LARGE_POTION))
            && matches!(f.get(HIGH.at),Some(Tile::Enemy(e)) if e.id==wizard::high::ID)
            && POCKET
                .into_iter()
                .filter(|s| ![ELDER, POTION, HIGH].contains(s))
                .all(|s| f.get(s.at).is_none())
            && f.get(MOUTH.at).is_none()
            && [[0, 7], [2, 7], [1, 5], [3, 8], [3, 9], [3, 10]]
                .into_iter()
                .all(|p| f.get(p.into()) == Some(&Tile::Wall)),
        "invalid F48 northwest chamber"
    );
    Ok(())
}

/// Neither an F49 return nor a dev pose can be the first entrance. Require the
/// actual route from F46 through F47, keeping this pocket closed. Old boards
/// retain the eastern sequence; the expanded passage has two genuine berths.
fn rooted(t: &Tower) -> bool {
    if super::f47_passage::extended(t) {
        return [super::f47_passage::PRIMARY, super::f47_passage::ALT]
            .into_iter()
            .any(|p| super::f47_passage::historically_open(t, p))
            && t.early_landing(47, 48).is_some_and(|entry| {
                foothold::walkable_avoiding(t, entry, 48..=48, false, inside).contains(&MOUTH)
            });
    }
    [
        wizard::NW_YELLOW,
        wizard::NW_BLUE,
        wizard::high::GATE,
        wizard::high::ANCHOR,
        wizard::high::PIN,
    ]
    .into_iter()
    .all(|s| t.floor(s.floor).get(s.at).is_none())
        && t.early_landing(45, 46).is_some_and(|entry| {
            foothold::walkable_avoiding(t, entry, 46..=48, false, inside).contains(&MOUTH)
        })
}
pub(in crate::game) fn may_touch(
    t: &Tower,
    from: Location,
    to: Location,
    stats: &PlayerStats,
    rules: TurnRules,
) -> bool {
    if rules.no_clip
        || rules.invulnerable
        || from.floor != DOOR.floor
        || !rooted(t)
        || to.floor != DOOR.floor
        || !neighbors(from.at).any(|p| p == to.at)
        || !domain(from.at)
        || t.floor(from.floor).get(from.at).is_some()
    {
        return false;
    }
    let f = t.floor(DOOR.floor);
    if f.get(DOOR.at).is_some() {
        return to == DOOR && from == MOUTH;
    }
    // A live High back on its original tile can separate the hero from the
    // mouth in a frozen snapshot yet yield on an actual step from the side.
    // Use the same directed, already-earned escape as the turn and save.
    let actor = high(f).map_or(Tile::Wall, |(_, v)| v);
    egress::to_mouth(
        Room::read(f),
        from.at,
        stats.shield == Some(Shield::SacredShield),
        actor,
    )
    .is_some()
}
pub(in crate::game) fn plan_door_payment(
    t: &Tower,
    from: Location,
    door: Location,
    stats: &PlayerStats,
) -> Option<Result<Location, ActionResult>> {
    (door == DOOR).then(|| admit(t, from, stats, 0, Some(door.at), false).map(|_| from))
}

// The live board and history witness use exactly the same local transitions.
// A displaced High over the old potion or speaker proves it is no longer solid.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Ord, PartialOrd)]
struct Room {
    high: Option<TilePos>,
    potion: bool,
    elder: bool,
}
impl Room {
    fn read(f: &Floor) -> Self {
        Self {
            high: high(f).map(|(p, _)| p),
            potion: f.get(POTION.at) == Some(&Tile::Item(ItemKind::LARGE_POTION)),
            elder: f.get(ELDER.at) == Some(&NotepadElder::DiceSeal.tile()),
        }
    }
    fn clear(&mut self, p: TilePos) {
        if self.high == Some(p) {
            self.high = None;
        }
        if p == POTION.at {
            self.potion = false;
        }
        if p == ELDER.at {
            self.elder = false;
        }
    }
    fn ground(self, p: TilePos) -> bool {
        domain(p)
            && self.high != Some(p)
            && !(p == POTION.at && self.potion || p == ELDER.at && self.elder)
    }
    fn arrive(&mut self, p: TilePos, immune: bool, actor: Tile) -> i32 {
        let hit = if immune {
            0
        } else {
            wizard::pulse_with(p, |q| (Some(q) == self.high).then_some(actor))
        };
        if hit != 0
            && let Some(c) = self.high
        {
            let q = TilePos::new(c.col + (c.col - p.col), c.row + (c.row - p.row));
            if self.ground(q) {
                self.high = Some(q);
            }
        }
        hit
    }
}
pub(in crate::game) fn flee(t: &mut Tower, at: Location) -> Option<[Location; 2]> {
    if !inside(at) {
        return None;
    }
    let f = t.floor(DOOR.floor);
    let (from, actor) = high(f)?;
    let mut room = Room::read(f);
    room.arrive(at.at, false, actor);
    let to = room.high?;
    if to == from {
        return None;
    }
    let pair = [Location { at: from, ..MOUTH }, Location { at: to, ..MOUTH }];
    t.clear(pair[0]);
    t.set(pair[1], actor);
    Some(pair)
}
