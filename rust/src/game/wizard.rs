//! Wizard rooms share one cardinal arrival spell, including when a pickup opens a retreat.
//! Their boards, activated gates and safe return paths are different.
pub(super) mod east_seal;
pub(super) mod high;
pub(super) mod north_room;
pub(super) mod west_attack;
pub(super) mod west_seal;

use super::{
    Blocker, Direction, DoorColor, Floor, GRID_SIZE, ItemKind, Location, PlayerStats, Shield, Tile,
    TilePos, Tower,
    down_flyer::{inner_east, southeast},
};
use crate::data::ResourceKind;
use anyhow::{Result, ensure};

pub(super) const ANTECHAMBER: i32 = 45;
/// Added merchant route. (10,4) is an original loose yellow key, not a gate.
pub(super) fn health_gate(at: TilePos) -> bool {
    matches!((at.col, at.row), (5, 5) | (10, 6))
}

pub(super) fn health_route(site: Location) -> bool {
    site.floor == ANTECHAMBER
        && matches!(
            (site.at.col, site.at.row),
            (5, 5) | (4..=10, 4) | (9 | 10, 3) | (10, 5 | 6) | (8..=10, 7 | 8)
        )
}

pub(super) const WEST_DEFENSE_GATE: Location = Location {
    floor: ANTECHAMBER,
    at: TilePos { col: 0, row: 5 },
};

pub(super) fn west_defense_gem(site: Location) -> bool {
    site.floor == ANTECHAMBER && matches!((site.at.col, site.at.row), (0 | 1, 6))
}

/// The lower Blue opens the defense shelf, not the upper Blue or either Knight.
pub(super) fn west_defense_cache(site: Location) -> bool {
    site == WEST_DEFENSE_GATE
        || (site.floor == ANTECHAMBER && matches!((site.at.col, site.at.row), (0..=2, 6)))
}

pub(super) const SOUTHEAST_GATE: Location = Location {
    floor: ANTECHAMBER,
    at: TilePos { col: 10, row: 2 },
};
pub(super) const SOUTHEAST_POTION: Location = Location {
    at: TilePos { col: 10, row: 0 },
    ..SOUTHEAST_GATE
};

/// The five cells whose only exit is the berth north of the paid Yellow.
pub(super) fn southeast_pocket(site: Location) -> bool {
    site.floor == ANTECHAMBER && matches!((site.at.col, site.at.row), (10, 0..=2) | (9, 0..=1))
}

pub(super) const EAST_AISLE: i32 = 46;
pub(super) const WARD_GATE: Location = Location {
    floor: EAST_AISLE,
    at: TilePos { col: 8, row: 5 },
};
pub(super) const WARD_HIGH: Location = Location {
    at: TilePos { col: 7, row: 4 },
    ..WARD_GATE
};
pub(super) const WARD_POTION: Location = Location {
    at: TilePos { col: 6, row: 5 },
    ..WARD_GATE
};

/// Five cells cut off by the paid eastern mouth and the still-sealed lower Yellow.
pub(super) fn ward_alcove(site: Location) -> bool {
    site.floor == EAST_AISLE && matches!((site.at.col, site.at.row), (6..=8, 5) | (6..=7, 4))
}

pub(super) const SYMMETRY_GATE: Location = Location {
    floor: EAST_AISLE,
    at: TilePos { col: 8, row: 0 },
};

/// Only this Yellow mouth and the six tiles beyond it exit via (9,0).
pub(super) fn symmetry_room(site: Location) -> bool {
    site == SYMMETRY_GATE
        || (site.floor == EAST_AISLE && matches!((site.at.col, site.at.row), (6 | 7, 0..=2)))
}

pub(super) const SOUTH_PASSAGE: i32 = 47;
pub(super) const EAST_ENTRY: i32 = 48;
pub(super) const RED_ENTRY: i32 = 49;
pub(super) const RED_GATE: Location = Location {
    floor: RED_ENTRY,
    at: TilePos { col: 2, row: 0 },
};
pub(super) const POTION_GATE: Location = Location {
    floor: EAST_ENTRY,
    at: TilePos { col: 10, row: 9 },
};

pub(super) const NORTH_SHORTCUT: Location = Location {
    floor: EAST_ENTRY,
    at: TilePos { col: 4, row: 9 },
};

/// Only these cells were unavailable before the central guard crossing.
pub(super) fn central_footprint(at: TilePos) -> bool {
    matches!((at.col, at.row), (4..=9, 7) | (4 | 6 | 8, 6 | 8) | (3, 6))
}

pub(super) const WEST_YELLOW: Location = Location {
    floor: EAST_ENTRY,
    at: TilePos { col: 3, row: 5 },
};

pub(super) const WEST_APPRENTICE: Location = Location {
    at: TilePos { col: 3, row: 4 },
    ..WEST_YELLOW
};
pub(super) const LOWER_WEST_GATE: Location = Location {
    at: TilePos { col: 3, row: 2 },
    ..WEST_YELLOW
};
pub(super) const LOWER_WEST_KNIGHT: Location = Location {
    at: TilePos { col: 3, row: 1 },
    ..WEST_YELLOW
};
pub(super) const LOWER_WEST_GEM: Location = Location {
    at: TilePos { col: 2, row: 0 },
    ..WEST_YELLOW
};
pub(super) const LOWER_WEST_POTION: Location = Location {
    at: TilePos { col: 4, row: 0 },
    ..WEST_YELLOW
};

/// The second Yellow is the sole mouth; keep the historical west-pocket footprint intact.
pub(super) fn lower_west_footprint(at: TilePos) -> bool {
    matches!((at.col, at.row), (3, 2) | (2..=4, 0..=1))
}

/// The Slime ledge, paid mouth, and the first Apprentice gallery on F48.
/// All are on the west side of the central guard midpoint.
pub(super) fn west_footprint(at: TilePos) -> bool {
    matches!((at.col, at.row), (0..=2, 6) | (0 | 3, 5) | (2..=4, 3..=4))
}

/// The one-tile stair approach branches off the Slime ledge, not the yellow door.
/// Beyond (0,3) the blocking Apprentice must already be gone, so walking back
/// to the ledge never requires another pulse from this caster.
pub(super) fn stair_approach(at: TilePos) -> bool {
    matches!((at.col, at.row), (0, 1..=4))
}

fn west_of_midpoint(at: TilePos) -> bool {
    matches!((at.col, at.row), (5, 7) | (4, 6..=8) | (3, 6))
        || west_footprint(at)
        || lower_west_footprint(at)
        || stair_approach(at)
}

fn north_of_east_spell(at: TilePos) -> bool {
    matches!((at.col, at.row), (10, 5..=10) | (4..=9, 10))
        || at == NORTH_SHORTCUT.at
        || central_footprint(at)
        || west_footprint(at)
        || lower_west_footprint(at)
        || stair_approach(at)
}

pub(super) const NW_YELLOW: Location = Location {
    floor: SOUTH_PASSAGE,
    at: TilePos { col: 6, row: 10 },
};
pub(super) const NW_BLUE: Location = Location {
    floor: SOUTH_PASSAGE,
    at: TilePos { col: 2, row: 10 },
};

/// Open ground and the two paid doors in F47's northwest passage. The
/// merchant and western High stay solid. The separately paid west wing is not a shortcut.
pub(super) fn northwest(at: TilePos) -> bool {
    matches!((at.col, at.row), (1..=6, 10) | (1 | 3 | 5, 9) | (0, 3..=9))
}

pub(super) fn has_authored_board(id: i32) -> bool {
    matches!(
        id,
        super::magic_guard::FLOOR
            | super::flyer::FLOOR
            | ANTECHAMBER
            | EAST_AISLE
            | SOUTH_PASSAGE
            | EAST_ENTRY
            | RED_ENTRY
    )
}

// F43 validates its original placements in tower::foothold. Both its
// stationary Apprentice and western mobile High cast on real arrivals.
fn has_spells(id: i32) -> bool {
    matches!(id, super::east_wing::FLOOR | 43) || has_authored_board(id)
}

// Original map rows, north first. Every placement, including the unimplemented
// event doors and the actor marker, must survive loading with its source ID.
const GUARD_BOARD: [&[u8; 11]; 11] = [
    b"hx.i#v#i.#h",
    b"yW..#@#..#y",
    b"y#.##.##.#y",
    b"y#y#G.G#y#y",
    b"..w##.##w..",
    b"t...b.b...t",
    b".ts.#y#s.t.",
    b"y##y#y#y##y",
    b"y#h.#y#.h#y",
    b"y#kk#.#kk#y",
    b"p#ka#^#dk#p",
];

// Original F44 chamber, including the unguarded escape to F45.
const SACRED_BOARD: [&[u8; 11]; 11] = [
    b"^@.........",
    b"...........",
    b".....#.....",
    b"....###....",
    b"...##h##...",
    b"..##hSh##..",
    b"...##h##...",
    b"....#m#....",
    b"....X.X....",
    b"...........",
    b"...........",
];

const ANTECHAMBER_BOARD: [&[u8; 11]; 11] = [
    b"v@........^",
    b"#####y#####",
    b"aa.#w.W#B..",
    b"b#K#...#..s",
    b"dd.#W.w###y",
    b"b#K##y##A#.",
    b"...y..t...k",
    b"#r#######W.",
    b"...#K.#G##y",
    b".f.|..|.y..",
    b"...#K.#G#.p",
];

const EAST_AISLE_BOARD: [&[u8; 11]; 11] = [
    b".Wy..D..b.v",
    b"h.#.....#.@",
    b"a.########y",
    b".wy.....t..",
    b"##########y",
    b"V.O.N#h.y..",
    b".###.#.W#..",
    b"o#u#s#y###y",
    b".#...#.C#w.",
    b"g#####..#..",
    b".S.l.b..y.^",
];

const SOUTH_PASSAGE_BOARD: [&[u8; 11]; 11] = [
    b"^.b...y...k",
    b"..#.E.#W##d",
    b".######.s.k",
    b".#.yW.#y###",
    b".#t#.w#.w..",
    b".y.#..#k..t",
    b".#.#ik####y",
    b".#.bad#....",
    b"W######s###",
    b"..#h.a#.#..",
    b"..y.w.y..@v",
];

const EAST_ENTRY_BOARD: [&[u8; 11]; 11] = [
    b".p.#..hhh..",
    b"..F#b#####b",
    b".W.#.#G#G#.",
    b"#b##.......",
    b"..s..#G#G#.",
    b".##y######.",
    b"t#.w.#...w.",
    b".#a.h##m##.",
    b"w##y##...#.",
    b".#.K.#.j.#@",
    b"^#d.p#...#v",
];

const RED_ENTRY_BOARD: [&[u8; 11]; 11] = [
    b"###.....###",
    b"##.......##",
    b"#.........#",
    b"...........",
    b".#.......#.",
    b".#...!...#.",
    b".#.##m##.#.",
    b".#.#K.K#.#.",
    b"...##m##...",
    b"####W.W####",
    b"v@r........",
];

pub(super) fn placement(floor: i32, at: TilePos) -> Option<(ResourceKind, u32)> {
    use ResourceKind::{Actor, Enemy, Environment as Env, Item};
    let board = match floor {
        super::flyer::FLOOR => &SACRED_BOARD,
        super::magic_guard::FLOOR => &GUARD_BOARD,
        ANTECHAMBER => &ANTECHAMBER_BOARD,
        EAST_AISLE => &EAST_AISLE_BOARD,
        SOUTH_PASSAGE => &SOUTH_PASSAGE_BOARD,
        EAST_ENTRY => &EAST_ENTRY_BOARD,
        RED_ENTRY => &RED_ENTRY_BOARD,
        _ => return None,
    };
    Some(
        match board[(GRID_SIZE - 1 - at.row) as usize][at.col as usize] {
            b'.' => return None,
            b'#' => (Env, 6),
            b'v' => (Env, 8),
            b'^' => (Env, 7),
            b'y' => (Env, 1),
            b'b' => (Env, 2),
            b'r' => (Env, 3),
            b'|' => (Env, 34),
            b'x' => (Env, 32),
            b'@' => (Actor, 1),
            b'A' => (Actor, 40),
            b'B' => (Actor, 41),
            b'w' => (Enemy, 26),
            b'W' => (Enemy, 27),
            b's' => (Enemy, 28),
            b't' => (Enemy, 29),
            b'K' => (Enemy, 30),
            b'G' => (Enemy, 31),
            b'X' => (Enemy, super::flyer::ELITE),
            b'S' if floor == super::flyer::FLOOR => (Item, 33),
            b'k' => (Item, 1),
            b'i' => (Item, 2),
            b'p' => (Item, 6),
            b'h' => (Item, 5),
            b'a' => (Item, 7),
            b'd' => (Item, 8),
            b'f' => (Item, 21),
            b'C' => (Actor, 42),
            b'D' => (Actor, 43),
            b'E' => (Actor, 44),
            b'F' => (Actor, 45),
            b'm' => (Env, 4),
            b'!' => (Env, 35),
            b'j' => (Item, 30),
            b'l' => (Enemy, 2),
            b'S' => (Enemy, 5),
            b'g' => (Enemy, 10),
            b'o' => (Enemy, 12),
            b'V' => (Enemy, 19),
            b'O' => (Enemy, 22),
            b'N' => (Enemy, 24),
            b'u' => (Item, 4),
            _ => unreachable!("unknown wizard floor legend"),
        },
    )
}

pub(super) fn deferred(floor: i32, at: TilePos, kind: ResourceKind, id: u32) -> Option<Blocker> {
    use ResourceKind::{Actor, Enemy, Environment, Item};
    if floor == super::flyer::FLOOR {
        return None; // All 28 original placements are active.
    }
    if floor == super::magic_guard::FLOOR {
        // Keep all unimplemented wings sealed; only these original placements are live.
        let xy = (at.col, at.row);
        let site = Location { floor, at };
        return Some(match (kind, id) {
            (Enemy, 28) if site == inner_east::SLIME => return None,
            (Environment, 1) if site == inner_east::GATE => return None,
            (Item, 5) if site == inner_east::POTION => return None,
            (Item, 8) if site == inner_east::GEM => return None,
            (Item, 1) if inner_east::KEYS.contains(&site) => return None,
            (Enemy, 29) if southeast::BATS.contains(&site) => return None,
            (Environment, 1) if southeast::GATES.contains(&site) => return None,
            (Item, 6) if site == southeast::POTION => return None,
            (Environment, 1) | (Item, 6)
                if super::magic_guard::outer_cache(Location { floor, at }) =>
            {
                return None;
            }
            (Environment, 1) if at == super::down_flyer::northwest::GATE.at => return None,
            (Environment, 1) if !matches!(xy, (5, 2..=4) | (3, 3) | (2, 7) | (10, 7..=9)) => {
                Blocker::SealedGate(DoorColor::Yellow)
            }
            (Environment, 2) if !matches!(xy, (4 | 6, 5)) => Blocker::SealedGate(DoorColor::Blue),
            (Enemy, _) if !matches!(xy, (4 | 6, 7) | (2 | 8, 6) | (1, 9) | (0, 5) | (1 | 2, 4)) => {
                Blocker::DormantEnemy(id)
            }
            (Item, 5)
                if [
                    super::down_flyer::NORTHEAST_POTION.at,
                    super::down_flyer::northwest::POTION.at,
                ]
                .contains(&at) =>
            {
                return None;
            }
            (Item, 2) if super::down_flyer::KEYS.contains(&Location { floor, at }) => return None,
            (Item, _) if !matches!(xy, (2, 0..=2) | (3, 0 | 1)) => Blocker::DormantItem(id),
            _ => return None,
        });
    }
    if floor == RED_ENTRY {
        // Both static Env4 doors use their guard rosters. The later scripted
        // center is a separate, still-inactive encounter.
        return Some(match (kind, id) {
            (Environment, 4) => Blocker::MagicDoor,
            (Environment, 35) => Blocker::SorcererTrigger,
            _ => return None,
        });
    }
    if floor == EAST_ENTRY {
        return Some(match (kind, id) {
            (Environment, 1) if at != WEST_YELLOW.at && at != LOWER_WEST_GATE.at => {
                Blocker::SealedGate(DoorColor::Yellow)
            }
            (Environment, 2) if at != POTION_GATE.at && at != NORTH_SHORTCUT.at => {
                Blocker::SealedGate(DoorColor::Blue)
            }
            (Environment, 4) => Blocker::MagicDoor,
            (Actor, 45) => Blocker::OldMan,
            (Enemy, 26)
                if at == WEST_APPRENTICE.at || matches!((at.col, at.row), (9, 4) | (0, 2)) =>
            {
                return None;
            }
            (Enemy, 28) if at == [2, 6].into() => return None,
            (Enemy, 29) if at == [0, 4].into() => return None,
            (Enemy, 30) if at == LOWER_WEST_KNIGHT.at => return None,
            (Enemy, 31) if matches!((at.col, at.row), (6 | 8, 6 | 8)) => return None,
            (Enemy, _) => Blocker::DormantEnemy(id),
            (Item, 5) if matches!((at.col, at.row), (6..=8, 10) | (4, 3)) => return None,
            (Item, 7) if at == [2, 3].into() => return None,
            (Item, 8) if at == LOWER_WEST_GEM.at => return None,
            (Item, 6) if at == LOWER_WEST_POTION.at => return None,
            (Item, 30) if at == super::pickaxe_cache::SWORD.at => return None,
            (Item, _) => Blocker::DormantItem(id),
            _ => return None,
        });
    }
    if floor == SOUTH_PASSAGE {
        use super::tower::f47_treasury as room;
        let s = Location { floor, at };
        return Some(match (kind, id) {
            (Environment, 1) if s == room::YELLOW => return None,
            (Environment, 2) if s == room::BLUE => return None,
            (Enemy, 29) if s == room::BAT => return None,
            (Enemy, 26) if s == room::APPRENTICE => return None,
            (Item, 7) if s == room::ATTACK => return None,
            (Item, 8) if s == room::DEFENSE => return None,
            (Item, 2) if s == room::BLUE_KEY => return None,
            (Item, 1) if s == room::YELLOW_KEY => return None,
            (Environment, 1)
                if !matches!((at.col, at.row), (6, 0) | (10, 4) | (7, 7)) && at != NW_YELLOW.at =>
            {
                Blocker::SealedGate(DoorColor::Yellow)
            }
            (Environment, 2) if at != NW_BLUE.at => Blocker::SealedGate(DoorColor::Blue),
            (Enemy, 26) if matches!((at.col, at.row), (4, 0) | (8, 6)) => return None,
            (Enemy, high::ID) if at == high::ANCHOR.at => return None,
            (Enemy, 28) if at == [7, 2].into() => return None,
            (Enemy, 29) if at == [10, 5].into() => return None,
            (Enemy, _) => Blocker::DormantEnemy(id),
            (Item, 7) if at == [5, 1].into() => return None,
            (Item, 5) if at == [3, 1].into() => return None,
            (Item, 8) if at == [10, 9].into() => return None,
            (Item, 1) if matches!((at.col, at.row), (7, 5) | (10, 8 | 10)) => return None,
            (Item, _) => Blocker::DormantItem(id),
            _ => return None,
        });
    }
    if floor == EAST_AISLE {
        return Some(match (kind, id) {
            (Environment, 1)
                if at != WARD_GATE.at
                    && at != north_room::GATE.at
                    && at != SYMMETRY_GATE.at
                    && !matches!((at.col, at.row), (10, 8 | 6 | 3)) =>
            {
                Blocker::SealedGate(DoorColor::Yellow)
            }
            (Environment, 2) if at != super::jar::GOLDEN_GATE.at => {
                Blocker::SealedGate(DoorColor::Blue)
            }
            (Enemy, 26) if at == [9, 2].into() || at == north_room::APPRENTICE.at => return None,
            (Enemy, high::ID) if at == WARD_HIGH.at || at == north_room::ANCHOR.at => return None,
            (Item, 5) if at == WARD_POTION.at || at == north_room::POTION.at => return None,
            (Item, 7) if at == north_room::GEM.at => return None,
            (Enemy, _) => Blocker::DormantEnemy(id),
            (Item, _) => Blocker::DormantItem(id),
            _ => return None,
        });
    }
    Some(match (kind, id) {
        (Environment, 1)
            if at != [5, 9].into()
                && !health_gate(at)
                && at != SOUTHEAST_GATE.at
                && at != east_seal::YELLOW.at
                && at != super::flyer::YELLOW.at =>
        {
            Blocker::SealedGate(DoorColor::Yellow)
        }
        (Environment, 2) if at != WEST_DEFENSE_GATE.at && at != west_attack::GATE.at => {
            Blocker::SealedGate(DoorColor::Blue)
        }
        (Environment, 3) if at != super::flyer::RED.at => Blocker::SealedGate(DoorColor::Red),
        (Environment, 34) => Blocker::MagicDoor,
        (Enemy, 30)
            if at == west_attack::KNIGHT.at
                || west_seal::GUARDS.contains(&Location { floor, at }) =>
        {
            return None;
        }
        (Enemy, east_seal::ID) if east_seal::GUARDS.contains(&Location { floor, at }) => {
            return None;
        }
        (Enemy, 26 | 27) if matches!((at.col, at.row), (4 | 6, 6 | 8)) => return None,
        (Enemy, id) if matches!((id, at.col, at.row), (29, 6, 4) | (27, 9, 3) | (28, 10, 7)) => {
            return None;
        }
        (Enemy, _) => Blocker::DormantEnemy(id),
        _ => return None,
    })
}

pub(super) fn validate_layout(id: i32, floor: &Floor) -> Result<()> {
    for row in 0..GRID_SIZE {
        for col in 0..GRID_SIZE {
            let at = TilePos::new(col, row);
            let occupied = !matches!(placement(id, at), None | Some((ResourceKind::Actor, 1)));
            ensure!(
                floor.get(at).is_some() == occupied,
                "incomplete F{id} map at {at:?}"
            );
        }
    }
    Ok(())
}

/// Count live Master3/4 spells on a successful arrival, before any caster retreats.
pub(super) fn pulse(floor: &Floor, at: TilePos, defeated: Option<TilePos>) -> i32 {
    pulse_with(at, |p| {
        floor.get(p).copied().filter(|_| Some(p) != defeated)
    })
}

pub(super) fn pulse_with(at: TilePos, tile: impl Fn(TilePos) -> Option<Tile>) -> i32 {
    use Direction::{Down, Left, Right, Up};
    [Left, Right, Up, Down]
        .into_iter()
        .map(|dir| match tile(at.step(dir)) {
            Some(Tile::Enemy(e)) if e.id == 26 => 100,
            Some(Tile::Enemy(e) | Tile::ConcealedEnemy(e)) if e.id == 27 => 200,
            _ => 0,
        })
        .sum()
}

/// HP cost from here back to the entrance, WITHOUT fighting another enemy.
fn local_retreat_cost(id: i32, floor: &Floor, at: TilePos, defeated: Option<TilePos>) -> i32 {
    let cost = |x, y| pulse(floor, TilePos::new(x, y), defeated);
    let open = |s: Location| defeated == Some(s.at) || floor.get(s.at).is_none();
    let s = Location { floor: id, at };
    if id == ANTECHAMBER {
        use super::flyer;
        // Only a real corridor can shorten the return. Include the seal opened by
        // this turn's last Knight, not a hypothetical future fight, potion or key.
        let center = cost(5, 6) + cost(5, 8);
        let east_extra = || cost(10, 3) + cost(9, 4);
        let inside = flyer::west_room(at);
        let west_aisle = (inside && at.row == 4) || west_defense_cache(s) || west_attack::inside(s);
        let joined = || {
            open(SOUTHEAST_GATE)
                && open(east_seal::YELLOW)
                && open(east_seal::SEAL)
                && (open(west_seal::SEAL) || west_seal::GUARDS.into_iter().all(open))
        };
        let keyed = || open(flyer::YELLOW) && open(flyer::RED);
        if west_aisle {
            // Only an actual reverse Red changes the old shelf reserve.
            let reverse_only = !open(flyer::YELLOW) && open(flyer::RED) && joined();
            return center + if reverse_only { east_extra() } else { 0 };
        }
        let east = east_seal::inside(s) || southeast_pocket(s) || west_seal::GUARDS.contains(&s);
        if east {
            return center + if keyed() && joined() { 0 } else { east_extra() };
        }
        if inside || s == west_seal::SEAL {
            return center
                + if !keyed() && joined() {
                    east_extra()
                } else {
                    0
                };
        }
        // Already on the outer ward, an earned loop south has no fresh hit.
        if at == [10, 3].into() && joined() && keyed() {
            return center;
        }
    }
    match (id, at.col, at.row) {
        (super::magic_guard::FLOOR, x, y)
            if matches!((x, y), (0..=1, 4..=6))
                || super::magic_guard::outer_cache(Location { floor: id, at }) =>
        {
            // Back to (3,5): cross the ward at (2,5), unless BOTH lower
            // enemies have been cleared to open the unwarded row-4 bypass.
            // From (0,6), a live outer bat also forces a step onto (1,6).
            let occupied = |x, y| {
                let p = TilePos::new(x, y);
                Some(p) != defeated && floor.get(p).is_some()
            };
            let lower_blocked = occupied(1, 4) || occupied(2, 4);
            let corner_blocked = at == [0, 6].into() && occupied(0, 5);
            i32::from(lower_blocked) * cost(2, 5) + i32::from(corner_blocked) * cost(1, 6)
        }
        (super::magic_guard::FLOOR, 2, 10) | (super::magic_guard::FLOOR, 3, 9..=10) => cost(2, 9),
        // On F49 even the cleared alcoves must return to the bottom row.
        // Only wards still ahead on the westward walk count, not this cell.
        (RED_ENTRY, 7..=10, 0) => cost(6, 0) + cost(4, 0),
        (RED_ENTRY, 5..=6, 0..=1) => cost(4, 0),
        // Walking home from north of the F48 Apprentice recrosses (10,4).
        // Starting on that square or in its cleared gallery incurs no extra hit.
        (EAST_ENTRY, _, _) if north_of_east_spell(at) => cost(10, 4),
        // The F47 passage folds back through two adjacent squares of the same
        // caster. At (4,1) an unclaimed potion is a guaranteed unwarded step
        // left: its 200 HP pays both return pulses without another fight.
        (SOUTH_PASSAGE, 3, 0 | 1) => cost(4, 1) + cost(5, 0),
        (SOUTH_PASSAGE, 4, 1)
            if floor.get([3, 1].into()) == Some(&Tile::Item(ItemKind::Potion(200))) =>
        {
            0
        }
        (SOUTH_PASSAGE, 4 | 5, 1) => cost(5, 0),
        // The eastern key pocket has only one unassisted exit: back across
        // (8,5), unless its own Apprentice has been defeated.
        (SOUTH_PASSAGE, 7, 5 | 6) => cost(8, 5),
        // Both northern corridors still exit through the same eastern
        // Apprentice twice; a distant empty west tile is not a safe exit.
        (SOUTH_PASSAGE, x, y)
            if (x >= 7 && y >= 7) || northwest(at) || super::tower::f47_treasury::inside(s) =>
        {
            cost(7, 6) + cost(8, 5)
        }
        // Both inner cells exit through (7,5). Its High is pinned against masonry
        // from either cast berth; never count an untouched potion as retreat HP.
        (EAST_AISLE, 6, 4 | 5) => cost(7, 5),
        // The F46 corner and its optional dead end must pass both (9,1) and (10,2).
        // From (10,2) itself the walk north has no further spell.
        (EAST_AISLE, _, _) if at == [9, 0].into() || symmetry_room(Location { floor: id, at }) => {
            cost(9, 1) + cost(10, 2)
        }
        (EAST_AISLE, 9 | 10, 1) => cost(10, 2),
        // The F45 shop route returns through (5,6) and (5,8). From the
        // east aisle it must also re-enter (9,4) beside the fifth High.
        // Already standing on (9,4) does not replay that spell.
        (ANTECHAMBER, 10, 3..=6) | (ANTECHAMBER, 8..=10, 7..=8) => {
            cost(9, 4) + cost(5, 6) + cost(5, 8)
        }
        // The retired elder's alcove (8,5) exits only through that same central aisle.
        (ANTECHAMBER, 5 | 8, 5) | (ANTECHAMBER, 4..=9, 4) | (ANTECHAMBER, 9, 3) => {
            cost(5, 6) + cost(5, 8)
        }
        // Every released exit from the lower F45 pocket crosses (5,8).
        // A cleared lower caster has two routes back to its safe center.
        (ANTECHAMBER, 4 | 6, 6) => cost(5, 8) + cost(5, 6).min(cost(at.col, 7)),
        (ANTECHAMBER, 4..=6, 7) | (ANTECHAMBER, 5, 6) | (ANTECHAMBER, 4 | 6, 8) => cost(5, 8),
        _ => 0,
    }
}

fn retreat_cost(tower: &Tower, to: Location, defeated: Option<TilePos>) -> i32 {
    let local = local_retreat_cost(to.floor, tower.floor(to.floor), to.at, defeated);
    // Follow the same authored return landings used during play. A new floor
    // cannot turn a still-live caster on an earlier floor into a free exit.
    let return_pad = match to.floor {
        EAST_ENTRY => Location {
            floor: SOUTH_PASSAGE,
            at: [0, 9].into(),
        },
        SOUTH_PASSAGE => Location {
            floor: EAST_AISLE,
            at: [10, 1].into(),
        },
        _ => return local,
    };
    local + retreat_cost(tower, return_pad, None)
}

/// Price only spells still ahead on the cheapest *earned* eastern route.
fn f41_east_exit(floor: &Floor, to: Location, removed: Option<TilePos>) -> Option<(i32, bool)> {
    let spell = |xy: [i32; 2]| pulse(floor, xy.into(), removed);
    let open = |s: Location| removed == Some(s.at) || floor.get(s.at).is_none();
    let elbow = open(inner_east::SLIME);
    let lower = elbow && open(southeast::LOWER);
    // A Slime victory alone opens the unwarded (8,4) elbow. The more distant
    // Bat corridor still crosses (8,5) unless the intervening Lower Bat fell.
    if to.at == [8, 4].into() {
        return Some((if elbow { 0 } else { spell([8, 5]) }, elbow));
    }
    let a = if lower { 0 } else { spell([8, 5]) };
    if matches!((to.at.col, to.at.row), (9, 5..=6)) || southeast::inside(to) {
        return Some((a, lower));
    }
    let high = match (to.at.col, to.at.row) {
        (8, 8 | 10) | (7, 10) => spell([8, 9]),
        (10, 10) => spell([10, 9]),
        (10, 6..=9) | (7..=9, 9) => 0,
        _ => return None,
    };
    let upper = open(southeast::UPPER);
    Some((
        high + if upper { 0 } else { spell([9, 6]) } + a,
        upper || lower,
    ))
}

/// HP needed *after* arriving. `removed` is the tile this turn will clear
/// (paid door, defeated enemy or consumed item), not a second credit.
pub(super) fn minimum_after(tower: &Tower, to: Location, removed: Option<TilePos>) -> i32 {
    if super::east_wing::inside(to) {
        return super::east_wing::minimum(tower.floor(to.floor), to.at, removed);
    }
    if to.floor == RED_ENTRY {
        // F48's paid shortcuts, remaining potions and halving guards make its
        // required HP nonlinear. Compute it *at the real return landing*,
        // then add the F49 hits before reaching it.
        let return_pad = Location {
            floor: EAST_ENTRY,
            at: [0, 1].into(),
        };
        return local_retreat_cost(RED_ENTRY, tower.floor(RED_ENTRY), to.at, removed)
            + minimum_after(tower, return_pad, None);
    }
    if to.floor == super::magic_guard::FLOOR {
        let floor = tower.floor(to.floor);
        let (flat, via_crossover) = f41_east_exit(floor, to, removed)
            .unwrap_or_else(|| (local_retreat_cost(to.floor, floor, to.at, removed), false));
        // A closed south stair means returning across the live pair. Preserve
        // old pose bounds unless this turn actually earned the shorter way.
        let warded_exit = via_crossover
            || [
                super::down_flyer::EAST_KEY,
                super::down_flyer::NORTHEAST_POTION,
            ]
            .contains(&to)
            || super::magic_guard::outer_cache(to)
            || super::down_flyer::northwest::inside(to)
            || southeast::inside(to)
            || inner_east::inside(to);
        let last_half = warded_exit
            && (2..=4).any(|y| floor.get(TilePos::new(5, y)).is_some())
            && super::magic_guard::f41_pair(floor);
        return flat + 1 + i32::from(last_half);
    }
    let min = retreat_cost(tower, to, removed) + 1;
    if super::tower::f47_treasury::inside(to) {
        return super::tower::f47_treasury::local_cost(tower, to.at, removed)
            .map_or(i32::MAX, |cost| min + cost);
    }
    if to.floor != EAST_ENTRY || !north_of_east_spell(to.at) {
        return min;
    }
    let floor = tower.floor(EAST_ENTRY);
    let open = |at| removed == Some(at) || floor.get(at).is_none();
    let east = open(POTION_GATE.at);
    let shortcut = open(NORTH_SHORTCUT.at);
    let west = west_of_midpoint(to.at);
    let top_or_bridge = to.at.row == 10 || to.at == NORTH_SHORTCUT.at;
    let half = if super::magic_guard::central_pair(floor, removed) {
        2
    } else {
        1
    };
    let available = || {
        200 * (6..=8)
            .map(|x| TilePos::new(x, 10))
            .filter(|&at| {
                Some(at) != removed && floor.get(at) == Some(&Tile::Item(ItemKind::Potion(200)))
            })
            .count() as i32
    };
    if east {
        // With only the east gate paid a western hero must take the half
        // BEFORE the potions. Both gates paid give a completely unwarded loop.
        let east_min = (min - available()).max(1);
        if west && !shortcut {
            half * east_min
        } else {
            east_min
        }
    } else if shortcut && (west || top_or_bridge) {
        // With only the west gate paid a hero can drink BEFORE the obligatory
        // outbound half. There is no such guaranteed potion south of east's gate.
        (half * min - available()).max(1)
    } else if west {
        half * min
    } else {
        min
    }
}

/// The ordinary turn must leave the hero alive with a walkable retreat.
/// 'removed' is the destination cleared by that successful turn.
pub(super) fn arrival(
    tower: &Tower,
    to: Location,
    stats: &PlayerStats,
    combat_loss: i32,
    removed: Option<TilePos>,
) -> Result<i32, i32> {
    if !has_spells(to.floor) || stats.shield == Some(Shield::SacredShield) {
        return Ok(0);
    }
    let floor = tower.floor(to.floor);
    let incoming = pulse(floor, to.at, removed);
    let halves = match (to.floor, to.at) {
        _ if to == east_seal::PLATE => east_seal::live_pair(floor, removed),
        (EAST_ENTRY, super::magic_guard::CENTRAL_MIDPOINT) => {
            super::magic_guard::central_pair(floor, removed)
        }
        (super::east_wing::FLOOR, super::east_wing::MIDPOINT) => {
            super::east_wing::live_pair(floor, removed)
        }
        _ => false,
    };
    let needed_after_flat = minimum_after(tower, to, removed) * if halves { 2 } else { 1 };
    let shortage = needed_after_flat
        .saturating_add(incoming)
        .saturating_sub(stats.health - combat_loss);
    if shortage > 0 {
        Err(shortage)
    } else {
        Ok(incoming)
    }
}

/// F43's center link and mobile High can change which physical exit is safe.
/// Charge the actual arrival, then price the already-open route after that turn.
pub(super) fn admit(
    tower: &Tower,
    to: Location,
    stats: &PlayerStats,
    combat_loss: i32,
    removed: Option<TilePos>,
) -> Result<i32, super::ActionResult> {
    if north_room::inside(to) {
        return north_room::admit(tower, to, stats, combat_loss, removed);
    }
    let hit = arrival(tower, to, stats, combat_loss, removed)
        .map_err(|hp_needed| super::ActionResult::WizardRefused { hp_needed })?;
    use super::tower::{f43_high, f43_link};
    if f43_high::guarded(tower, to)
        || f43_link::open(tower, to)
        || (to == f43_link::LINK && removed == Some(to.at))
    {
        let movement = (hit > 0 && removed.is_none())
            .then(|| f43_high::shift(tower, to))
            .flatten();
        let reserve = f43_link::return_cost(
            tower,
            to.at,
            removed,
            movement,
            stats.shield == Some(Shield::SacredShield),
        )
        .ok_or(super::ActionResult::Bumped)?;
        let hp_needed = 1 + reserve - (stats.health - combat_loss - hit);
        if hp_needed > 0 {
            return Err(super::ActionResult::WizardRefused { hp_needed });
        }
    }
    Ok(hit)
}

pub(super) fn can_retreat(tower: &Tower, hero: Location, stats: &PlayerStats) -> bool {
    use super::tower::{f43_high, f43_link};
    if north_room::inside(hero) {
        return north_room::can_retreat(tower, hero, stats);
    }
    if f43_link::open(tower, hero) || f43_high::guarded(tower, hero) {
        return f43_link::return_cost(
            tower,
            hero.at,
            None,
            None,
            stats.shield == Some(Shield::SacredShield),
        )
        .is_some_and(|cost| stats.health > cost);
    }
    !has_spells(hero.floor)
        || stats.shield == Some(Shield::SacredShield)
        || stats.health >= minimum_after(tower, hero, None)
}

/// A save tagged as the first F48 release predates potion-backed retreats.
pub(super) fn can_retreat_before_center(
    tower: &Tower,
    hero: Location,
    stats: &PlayerStats,
) -> bool {
    hero.floor != EAST_ENTRY || stats.health > retreat_cost(tower, hero, None)
}
