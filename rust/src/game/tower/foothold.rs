//! Validate the authored upper-floor markers and restore walkable routes.
use super::*;
use crate::game::Direction::{Down, Left, Right, Up};
use crate::game::{CombatOutcome, GRID_SIZE, LetterWall, PlayerStats, down_flyer};

/// Env19 spells four characters, not scattered breakable walls. Match its
/// exact authored cells so a missing or displaced stroke cannot change the clue.
/// Printed rows are north first; tile coordinates start at the south.
const LETTERS: [&[u8; 11]; 11] = [
    b"..XXX......",
    b".X.........",
    b".X.XX..XXX.",
    b".X..X..X.X.",
    b".XXXX..XXX.",
    b"...........",
    b".XXXX.XXXX.",
    b".X..X.X....",
    b".X..X.XXX..",
    b".XXXX.X....",
    b"......X....",
];

pub(super) fn all_letters_revealed(floor: &Floor) -> bool {
    LETTERS.iter().enumerate().all(|(row, cells)| {
        cells.iter().enumerate().all(|(col, cell)| {
            *cell != b'X'
                || floor.get(TilePos::new(col as i32, GRID_SIZE - 1 - row as i32))
                    == Some(&Tile::LetterWall(LetterWall::Revealed))
        })
    })
}

pub(super) fn entry_marker(floor: i32) -> Option<TilePos> {
    Some(
        match floor {
            6 => [0, 9],
            7 => [10, 1],
            21 => [5, 9],
            22 => [5, 1],
            23 => [0, 9],
            24..=28 => [1, 0],
            29 => [0, 1],
            30 => [5, 1],
            31 => [5, 9],
            32 => [5, 0],
            33 => [9, 10],
            34 => [1, 10],
            35 => [5, 1],
            36 => [10, 9],
            37 => [10, 1],
            38 => [1, 10],
            39 => [10, 9],
            40 => [9, 0],
            41 => [5, 9],
            42 => [4, 0],
            43 => [0, 9],
            crate::game::flyer::FLOOR => [1, 10],
            crate::game::wizard::ANTECHAMBER => [1, 10],
            crate::game::wizard::EAST_AISLE => [10, 9],
            crate::game::wizard::SOUTH_PASSAGE => [9, 0],
            crate::game::wizard::EAST_ENTRY => [10, 1],
            crate::game::wizard::RED_ENTRY => [1, 0],
            _ => return None,
        }
        .into(),
    )
}

/// The chamber entrance and encounter markers must match their exact source rows.
/// Keep the lookup in one place so incomplete or displaced source rows fail.
pub(super) fn required(floor: i32, at: TilePos) -> Option<(ResourceKind, u32, Tile)> {
    use crate::game::jar::WATER;
    use ResourceKind::{Actor, Enemy, Environment};
    let site = Location { floor, at };
    if [
        crate::game::wizard::east_seal::SEAL,
        crate::game::wizard::west_seal::SEAL,
    ]
    .contains(&site)
    {
        return Some((Environment, 34, Tile::Blocker(Blocker::MagicDoor)));
    }
    if site == super::f48_chamber::ELDER {
        return Some((Actor, 45, crate::game::notepad::Elder::DiceSeal.tile()));
    }
    if site == crate::game::demon::TRIGGER {
        return Some((Environment, 35, Tile::Blocker(Blocker::SorcererTrigger)));
    }
    if (floor, at) == (WATER.site.floor, WATER.site.at) {
        return Some((Actor, WATER.actor, Tile::Story(WATER.offer)));
    }
    if (floor, at) == (F43_SOUTH_BLUE.floor, F43_SOUTH_BLUE.at) {
        return Some((Environment, 2, Tile::Door(DoorColor::Blue)));
    }
    Some(match (floor, at.col, at.row) {
        (6, 7, 7) => (Actor, 7, Tile::Story(StoryBeat::EarlyBlueKeyOffer)),
        (6, 10, 9) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (7, 5, 10) => (Actor, 8, Tile::Story(StoryBeat::EarlyYellowKeyOffer)),
        (7, 4, 6) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (7, 6, 6) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (12, 0, 10) => (Actor, 9, Tile::Story(StoryBeat::RedKeyOffer)),
        (12, 1, 10) => (Environment, 12, Tile::SecretDoor),
        (19, 5, 4) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (19, 5, 7) => (Environment, 12, Tile::SecretDoor),
        (20, 5, 2) => (Environment, 3, Tile::Door(DoorColor::Red)),
        (20, 5, 3) => (Environment, 17, Tile::Story(StoryBeat::VampireIntro)),
        (20, 5, 8) => (Environment, 18, Tile::Blocker(Blocker::MagicDoor)),
        (20, _, _) if vampire::is_bat(at) => (Enemy, 10, Tile::Blocker(Blocker::DormantBat)),
        (20, 5, 10) | (21, 5, 0) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (21, 5, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (21, 5, 5) => (Actor, 20, Tile::Story(StoryBeat::ArchmageHint)),
        (22, 5, 5) | (23, 10, 10) | (24, 1, 1) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (22, 5, 0) | (23, 0, 10) | (24, 0, 0) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (23, 10, 0) => (Actor, 21, Tile::Story(StoryBeat::LetterHint)),
        (23, x, y) if LETTERS[(GRID_SIZE - 1 - y) as usize][x as usize] == b'X' => {
            (Environment, 19, Tile::LetterWall(LetterWall::Hidden))
        }
        (24, 5, 3) => (Environment, 3, Tile::Door(DoorColor::Red)),
        (24, 5, 10) => (Environment, 37, Tile::Blocker(Blocker::DormantPortal)),
        (25, 0, 0) | (26, 1, 1) | (27, 10, 0) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (25, 1, 1) | (26, 0, 0) | (27, 1, 1) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (25, 5, 1) | (26, 5, 1..=3) => (Environment, 3, Tile::Door(DoorColor::Red)),
        (25, 5, 2) => (Environment, 36, Tile::Story(StoryBeat::ArchmageWarning)),
        (26, 5, 5) => (Actor, 22, crate::game::puppet::ACTOR_TILE),
        (26, 4 | 6, 3) | (26, 3..=7, 4..=6) | (26, 4..=6, 7) => (Environment, 15, Tile::Lava),
        (27, 5, 10) => (Actor, 23, Tile::Story(StoryBeat::ReadinessHint)),
        (28, 0, 0) | (29, 5, 0) | (30, 5, 10) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (28, 10, 0) | (29, 0, 0) | (30, 5, 0) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (28, 7, 7) => (Actor, 24, Tile::Story(StoryBeat::MysteriousTrade)),
        (29, 5, 9) => (Actor, 25, Tile::Story(crate::game::letter_thief::GREETING)),
        (29, 5, 8) => (Environment, 6, Tile::Wall),
        (30, 5, 7) => (Environment, 20, Tile::Blocker(Blocker::MagicDoor)),
        (31, 5, 0) | (32, 10, 10) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (31, 5, 10) | (32, 4, 0) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (31, 10, 10) => (Actor, 26, Tile::Story(StoryBeat::SwordsmanHint)),
        (31, 0, 0) => (Actor, 27, Tile::Story(StoryBeat::KeyBundleOffer)),
        (32, 5, 1) => (Environment, 21, Tile::Story(StoryBeat::KnightCharge)),
        (32, 1, 2) => (Environment, 4, Tile::Blocker(Blocker::MagicDoor)),
        // Authored masonry separates the two paid doors from the open pockets
        // on either side, and the west dead end from the unported chambers.
        (43, 1, 3..=5 | 7) | (43, 2, 0..=3 | 7 | 9) | (43, 3 | 4, 5) | (43, 4..=6, 6) => {
            (Environment, 6, Tile::Wall)
        }
        (43, 0, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (43, 0, 0) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (43, 0, 7) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (43, 0, 3) | (43, 2, 5) | (43, 7, 1 | 5) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (43, 2 | 6 | 7, 10) | (43, 10, 2 | 6) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (43, 2, 8) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (43, 7, 0 | 3 | 4) | (43, 7..=9, 2 | 6) | (43, 9, 7) | (43, 3..=6, 3) | (43, 4..=5, 1) => {
            (Environment, 6, Tile::Wall)
        }
        (43, 3, 0..=2) | (43, 5, 5) => (ResourceKind::Item, 6, Tile::Item(ItemKind::LARGE_POTION)),
        (43, 10, 4) => (ResourceKind::Item, 5, Tile::Item(ItemKind::Potion(200))),
        (43, 9, 3) => (ResourceKind::Item, 1, Tile::Item(ItemKind::YellowKey)),
        (43, 10, 0) => (ResourceKind::Item, 2, Tile::Item(ItemKind::BlueKey)),
        (42, 5, 0) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (42, 0, 10) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (42, 4, 1) => (
            Environment,
            33,
            Tile::Story(StoryBeat::Execution(crate::game::ExecutionCue::Flight)),
        ),
        (42, 5, 1) => (
            Enemy,
            25,
            Tile::Blocker(Blocker::Figure(crate::game::Figure::Captain)),
        ),
        (42, 0, 7) => (Actor, 39, Tile::Story(StoryBeat::WizardHint)),
        (42, 3, 6) | (42, 2, 8) | (42, 0, 5) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (42, 0 | 1, 3) | (42, 1 | 2, 1) => (Environment, 6, Tile::Wall),
        (42, 0 | 1, 0) | (42, 1 | 2, 2) => (ResourceKind::Item, 1, Tile::Item(ItemKind::YellowKey)),
        (42, 2, 0) => (ResourceKind::Item, 8, Tile::Item(ItemKind::BLUE_GEM)),
        (42, 0, 2) => (ResourceKind::Item, 6, Tile::Item(ItemKind::LARGE_POTION)),
        (42, 7, 6) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        // Permanent wall hosting the original remote High/flyer event.
        (41, 1, 10) => (Environment, 32, Tile::Wall),
        (40, 10, 0) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (40, 5, 3) => (Environment, 3, Tile::Door(DoorColor::Red)),
        (40, 5, 4) => (
            Environment,
            30,
            Tile::Story(StoryBeat::Gauntlet(gauntlet::Cue::Ghosts)),
        ),
        (47, 4, 9) => (Actor, 44, Tile::Story(StoryBeat::EarthquakeOffer)),
        (46, 7, 2) => (Actor, 42, crate::game::notepad::Elder::Symmetry.tile()),
        (46, 8, 0) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (45, 8, 5) => (Actor, 40, crate::game::notepad::Elder::HiddenFloor.tile()),
        (45, 8, 8) => (Actor, 41, Tile::Story(StoryBeat::HealingOffer)),
        (39, 10, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (39, 10, 0) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (39, 0, 0) => (Actor, 37, Tile::Story(StoryBeat::ClockHint)),
        (39, 8, 9) => (Actor, 38, Tile::Story(StoryBeat::LateBlueKeyOffer)),
        (39, 5, 1) => (Environment, 29, Tile::Wall),
        (39, 1, 3) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (39, 1 | 3 | 5, 5 | 7 | 9) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (39, 7, 3..=10) | (39, 0..=6, 3) => (Environment, 6, Tile::Wall),
        (39, 9, 3 | 7) | (39, 3 | 7, 1) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (38, 0, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (38, 10, 10) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (38, 1, 5) => (Environment, 28, Tile::ShieldPlate),
        (38, 1, 2) => (Environment, 4, Tile::Blocker(Blocker::MagicDoor)),
        (38, 2, 10) => (Environment, 3, Tile::Door(DoorColor::Red)),
        (38, 3 | 4, 5) | (38, 4, 6) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (38, 4, 9) => (Actor, 36, Tile::Story(StoryBeat::YellowKeyOffer)),
        (37, 0, 10) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (37, 10, 0) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (37, 0, 0) => (Actor, 35, Tile::Story(StoryBeat::EarthquakeHint)),
        (37, 2, 10) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (37, 0, 8) => (Environment, 2, Tile::Door(DoorColor::Blue)),
        (37, 0, 5) => (ResourceKind::Item, 5, Tile::Item(ItemKind::Potion(200))),
        (37, 10, 10) => (ResourceKind::Item, 6, Tile::Item(ItemKind::LARGE_POTION)),
        (37, _, _)
            if pickaxe_cache::BREACHES
                .iter()
                .any(|c| c.wall == (Location { floor, at })) =>
        {
            (Environment, 6, Tile::Wall)
        }
        (37, _, _) if let Some((id, item)) = pickaxe_cache::f37_prize(at) => {
            (ResourceKind::Item, id, Tile::Item(item))
        }
        (36, 10, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (36, 10, 0) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (36, 0, 10) => (Actor, 34, Tile::Story(StoryBeat::MovementHint)),
        (36, 0, 0) => (ResourceKind::Item, 6, Tile::Item(ItemKind::LARGE_POTION)),
        (36, 4, 0) => (ResourceKind::Item, 1, Tile::Item(ItemKind::YellowKey)),
        (36, 5, 1 | 9) | (36, 1 | 9, 5) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (35, 5, 0) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (35, 10, 10) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (35, 3, 2) => (Environment, 27, Tile::Blocker(Blocker::ThiefWall)),
        (35, 5, 8) => (Environment, 26, Tile::Blocker(Blocker::DragonSeal)),
        (35, _, _) if crate::game::late_thief::is_secret(at) => (Environment, 12, Tile::SecretDoor),
        (35, _, _) if crate::game::late_thief::masonry(at) => (Environment, 6, Tile::Wall),
        (34, 0, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (34, 5, 0) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (34, 1, 5) => (Environment, 25, Tile::Blocker(Blocker::ConcealedRedKey)),
        (33, 0, 10) => (Environment, 7, Tile::Stairs(Stair::Up)),
        (33, 10, 10) => (Environment, 8, Tile::Stairs(Stair::Down)),
        (33, 3, 8) => (Actor, 29, crate::game::notepad::Elder::SlowDown.tile()),
        (33, 10, 8) => (ResourceKind::Item, 6, Tile::Item(ItemKind::LARGE_POTION)),
        (33, 7, 9) => (Environment, 1, Tile::Door(DoorColor::Yellow)),
        (33, 9, 6) => (Environment, 24, Tile::KnightVaultTrigger),
        (33, 8, 1) => (Environment, 23, Tile::KnightVaultTrigger),
        _ => return None,
    })
}

/// The four rooms have a chamfered footprint; the four corner pockets belong
/// to the outer route. Preserve the ordinary walls, including their future
/// interaction with the Earthquake item, rather than inventing a scripted gate.
pub(super) fn in_quake_treasury(at: TilePos) -> bool {
    ((2..=8).contains(&at.col) && (1..=9).contains(&at.row))
        || ((1..=9).contains(&at.col) && (2..=8).contains(&at.row))
}

pub(super) fn quake_guard(at: TilePos) -> Option<u32> {
    Some(match (at.col, at.row) {
        (8, 0) => 18,
        (0, 2) | (8, 10) => 19,
        (2, 0) => 20,
        (10, 5) => 22,
        (10, 2 | 8) => 24,
        _ => return None,
    })
}

// One ordinary enemy is the only entrance to the original north room. Its
// ground key is neither a combat drop nor part of the Captain's farewell.
pub(super) const NORTH_KNIGHT: Location = Location {
    floor: 42,
    at: TilePos { col: 5, row: 7 },
};
pub(super) const NORTH_RED: Location = Location {
    floor: 42,
    at: TilePos { col: 6, row: 10 },
};
pub(super) fn f42_north(s: Location) -> bool {
    s == NORTH_KNIGHT
        || (s.floor == 42 && (4..=6).contains(&s.at.col) && (8..=10).contains(&s.at.row))
}

pub(super) const WEST_DOOR: Location = Location {
    floor: 42,
    at: TilePos { col: 0, row: 5 },
};
pub(super) const WEST_BAT: Location = Location {
    floor: 42,
    at: TilePos { col: 2, row: 3 },
};
pub(super) fn f42_west(s: Location) -> bool {
    s == WEST_DOOR
        || s == WEST_BAT
        || (s.floor == 42 && (0..=2).contains(&s.at.col) && matches!(s.at.row, 2 | 4))
}

pub(super) const BOTTOM_BAT: Location = Location {
    floor: 42,
    at: TilePos { col: 0, row: 1 },
};
pub(super) fn f42_bottom(s: Location) -> bool {
    s == BOTTOM_BAT || (s.floor == 42 && s.at.row == 0 && (0..=2).contains(&s.at.col))
}

pub(super) const JADE_SHIELD: Location = Location {
    floor: 43,
    at: TilePos { col: 8, row: 7 },
};

/// Ground newly accessible beyond F43's north-west yellow door, including
/// the dead ends. Historical revisions only reached the western aisle.
pub(super) fn f43_jade_approach(s: Location) -> bool {
    s.floor == JADE_SHIELD.floor
        && matches!(
            (s.at.col, s.at.row),
            (2..=10, 10) | (5 | 8 | 10, 9) | (7 | 8 | 10, 7..=8)
        )
}

pub(super) const F43_RIM_GATE: Location = Location {
    floor: 43,
    at: TilePos { col: 10, row: 6 },
};
pub(super) const F43_LOWER_GATE: Location = Location {
    floor: 43,
    at: TilePos { col: 10, row: 2 },
};

pub(super) fn f43_lower_rim(s: Location) -> bool {
    s == F43_LOWER_GATE || (s.floor == 43 && matches!((s.at.col, s.at.row), (8..=10, 0..=1)))
}

pub(super) fn f43_east_rim(s: Location) -> bool {
    s == F43_RIM_GATE
        || (s.floor == 43 && matches!((s.at.col, s.at.row), (8..=10, 3..=5)))
        || f43_lower_rim(s)
}

pub(super) const F43_SOUTH_GATE: Location = Location {
    floor: 43,
    at: TilePos { col: 7, row: 1 },
};

pub(super) const F43_SOUTH_BLUE: Location = Location {
    floor: 43,
    at: TilePos { col: 5, row: 0 },
};

/// Both routes around the southern loop lie behind the same yellow gate.
/// The eastern mouth (8,1) was already reachable in v12.
pub(super) fn f43_south_cache(s: Location) -> bool {
    s == F43_SOUTH_GATE
        || s == F43_SOUTH_BLUE
        || (s.floor == 43
            && matches!(
                (s.at.col, s.at.row),
                (6, 0..=2) | (4..=5, 2) | (3, 0..=2) | (4, 0)
            ))
}

pub(super) const F43_CENTER_GATE: Location = Location {
    floor: 43,
    at: TilePos { col: 2, row: 5 },
};

pub(super) fn f43_center_cache(s: Location) -> bool {
    s == F43_CENTER_GATE
        || (s.floor == 43 && matches!((s.at.col, s.at.row), (2..=6, 4) | (5..=6, 5)))
}

pub(super) fn validate_layout(id: i32, floor: &Floor) -> Result<()> {
    if id == 6 {
        ensure!(
            floor.get(EARLY_BLUE_MERCHANT.at) == Some(&Tile::Story(StoryBeat::EarlyBlueKeyOffer))
                && floor.get([10, 9].into()) == Some(&Tile::Door(DoorColor::Yellow)),
            "missing F6 merchant or original approach door"
        );
    }
    if id == 7 {
        ensure!(
            floor.get(EARLY_YELLOW_MERCHANT.at)
                == Some(&Tile::Story(StoryBeat::EarlyYellowKeyOffer))
                && floor.get([4, 6].into()) == Some(&Tile::Door(DoorColor::Blue))
                && floor.get([6, 6].into()) == Some(&Tile::Door(DoorColor::Yellow)),
            "missing F7 merchant or original approach doors"
        );
    }
    if id == 12 {
        ensure!(
            floor.get(RED_KEY_MERCHANT.at) == Some(&Tile::Story(StoryBeat::RedKeyOffer))
                && floor.get([1, 10].into()) == Some(&Tile::SecretDoor),
            "missing red-key merchant or loose wall"
        );
    }
    if id == 19 {
        for at in [[4, 5], [6, 5]] {
            ensure!(
                matches!(floor.get(at.into()), Some(Tile::Enemy(e)) if e.id == 14),
                "missing Cross chamber Stone Man at {at:?}"
            );
        }
    }
    if id == 32 {
        ensure!(
            floor.get(knight_captain::LOOKOUT.at).is_none(),
            "occupied Knight Captain lookout"
        );
    }
    if id == 33 {
        knight_vault::validate_layout(floor)?;
    }
    if id == 34 {
        guard_cache::validate_layout(floor)?;
    }
    if id == crate::game::portal_corridor::FLOOR {
        crate::game::portal_corridor::validate_layout(floor)?;
    }
    if id == crate::game::puppet::FLOOR {
        crate::game::puppet::validate_layout(floor)?;
    }
    if id == 25 {
        crate::game::archmage::validate_layout(floor)?;
    }
    if id == 36 {
        // Gates alone do not describe this puzzle: swapping the Knight and the
        // Ghost would change which route trades two keys for a cheaper fight.
        for (id, guards) in [
            (13, &[[6, 0], [6, 10]][..]),
            (18, &[[5, 6]][..]),
            (19, &[[2, 0], [2, 10]][..]),
            (20, &[[0, 8], [4, 5], [6, 5], [10, 8]][..]),
            (22, &[[0, 2], [8, 0], [10, 6]][..]),
            (24, &[[0, 6], [5, 4], [10, 4]][..]),
        ] {
            for &at in guards {
                ensure!(
                    matches!(floor.get(at.into()), Some(Tile::Enemy(e)) if e.id == id),
                    "missing route enemy {id} at {at:?}"
                );
            }
        }
    }
    if id == 37 {
        pickaxe_cache::validate_f37(floor)?;
    }
    if id == crate::game::wizard::EAST_ENTRY {
        pickaxe_cache::validate_jade(floor)?;
    }
    if id == 38 {
        shield_trap::validate_layout(floor)?;
    }
    if id == crate::game::flyer::FLOOR {
        let shield = crate::game::flyer::SHIELD;
        ensure!(
            matches!(
                floor.get(shield.at),
                Some(Tile::Item(ItemKind::Shield {
                    kind: crate::game::Shield::SacredShield,
                    defense_bonus: 100
                }))
            ),
            "wrong Sacred Shield bonus"
        );
    }
    if id == 40 {
        gauntlet::validate_layout(floor)?;
    }
    if id == magic_guard::FLOOR {
        magic_guard::validate_layout(floor)?;
        down_flyer::validate_layout(floor)?;
    }
    if id == 42 {
        crate::game::farewell::validate(floor)?;
        crate::game::east_wing::validate(floor)?;
        ensure!(
            [WEST_BAT, BOTTOM_BAT]
                .into_iter()
                .all(|s| matches!(floor.get(s.at), Some(Tile::Enemy(e)) if e.id == 29))
                && (0..=2).all(|x| floor.get([x, 4].into()).is_none()),
            "invalid F42 west Vampire Bat approach"
        );
        ensure!(
            matches!(floor.get(NORTH_KNIGHT.at), Some(Tile::Enemy(e)) if e.id == 30),
            "missing F42 north Black Knight"
        );
        for row in 8..=10 {
            for col in 3..=7 {
                let at = TilePos::new(col, row);
                let expected = match col {
                    3 | 7 => Some(Tile::Wall),
                    _ if at == NORTH_RED.at => Some(Tile::Item(ItemKind::RedKey)),
                    _ => None,
                };
                ensure!(
                    floor.get(at) == expected.as_ref(),
                    "invalid F42 north room at {at:?}"
                );
            }
        }
    }
    if crate::game::wizard::has_authored_board(id) {
        crate::game::wizard::validate_layout(id, floor)?;
    }
    if id == 43 {
        f43_high::validate(floor)?;
        // Required original identity, independent of whether this row is on hold.
        ensure!(
            matches!(
                floor.get([9, 1].into()),
                Some(
                    Tile::Enemy(EnemyTile { id: 29, .. })
                        | Tile::Blocker(Blocker::DormantEnemy(29))
                )
            ),
            "missing F43 east Vampire Bat"
        );
        for (at, id) in [
            ([3, 7], 27),
            ([1, 6], 28),
            ([4, 4], 28),
            ([1, 2], 29),
            ([4, 10], 28),
            ([8, 10], 31),
            ([8, 4], 26),
            ([5, 2], 30),
            ([5, 8], 30),
            ([6, 7], 30),
        ] {
            ensure!(
                matches!(floor.get(at.into()), Some(Tile::Enemy(e)) if e.id == id),
                "missing F43 enemy {id} at {at:?}"
            );
        }
    }
    if id == 43 {
        // Preserve the original northern elbow and clear paths around the three caches.
        for at in [
            [5, 9],
            [5, 7],
            [7, 7],
            [7, 8],
            [8, 3],
            [8, 5],
            [9, 4],
            [9, 5],
            [10, 3],
            [10, 5],
            [10, 1],
            [8, 1],
            [8, 0],
            [9, 0],
            [6, 1],
            [6, 0],
            [6, 2],
            [4, 2],
            [4, 0],
            [2, 4],
            [3, 4],
            [5, 4],
            [6, 4],
            [6, 5],
        ] {
            ensure!(
                floor.get(at.into()).is_none(),
                "blocked F43 passage at {at:?}"
            );
        }
    }
    if id == JADE_SHIELD.floor {
        ensure!(
            matches!(
                floor.get(JADE_SHIELD.at),
                Some(Tile::Item(ItemKind::Shield {
                    kind: crate::game::Shield::JadeShield,
                    defense_bonus: 50
                }))
            ) && [[8, 8], [8, 9]]
                .iter()
                .all(|&at| floor.get(at.into()).is_none()),
            "missing F43 Jade Shield or occupied approach"
        );
    }
    if matches!(id, 19..=43) {
        for x in 0..GRID_SIZE {
            for y in 0..GRID_SIZE {
                let at = TilePos::new(x, y);
                if id == 37 {
                    if let Some(id) = quake_guard(at) {
                        ensure!(
                            matches!(floor.get(at), Some(Tile::Enemy(e)) if e.id == id),
                            "missing F37 route guard at {at:?}"
                        );
                    }
                    // Any edge exposed to the perimeter must still be masonry.
                    if in_quake_treasury(at)
                        && [Up, Down, Left, Right]
                            .iter()
                            .any(|&d| !in_quake_treasury(at.step(d)))
                    {
                        ensure!(
                            floor.get(at) == Some(&Tile::Wall),
                            "open treasury rim at {at:?}"
                        );
                    }
                }
                if id == 20
                    && at != vampire::TRIGGER.at
                    && (at == vampire::BOSS.at || vampire::reward(at).is_some())
                {
                    ensure!(
                        floor.get(at).is_none(),
                        "occupied Vampire spawn or reward at {at:?}"
                    );
                }
                if let Some((_, _, tile)) = required(id, at) {
                    ensure!(floor.get(at) == Some(&tile), "missing {tile:?} at {at:?}");
                }
            }
        }
    }
    Ok(())
}

/// The new route is monotone: every door, monster, or pickup removed by an
/// ordinary turn remains open ground. Walk only the restored open cells and
/// real stair links. This validates both wings and sealed encounter rooms
/// without duplicating a list of which rewards lie behind each key.
pub(super) fn reachable(
    tower: &Tower,
    hero: Location,
    stats: &PlayerStats,
    max_floor: i32,
) -> Result<HashSet<Location>> {
    let west_approaches = [[3, 10], [0, 8]];
    ensure!(
        west_approaches
            .iter()
            .any(|&at| tower.floor(18).get(at.into()).is_none()),
        "floor 18's west exit is sealed"
    );
    let enter = tower
        .landing(Location {
            floor: 18,
            at: [0, 10].into(),
        })
        .context("missing floor 19 entry")?;
    let mut reachable = reachable_from(tower, enter, max_floor, true);
    if !tower.vampire.dormant() {
        ensure!(
            reachable.contains(&vampire::MOUTH) && stats.attack > tower.vampire_enemy.stats.defense,
            "Vampire chamber was unreachable or its boss undamageable"
        );
    }
    match tower.vampire {
        vampire::Phase::Active => {
            ensure!(
                vampire::inside(hero)
                    && matches!(
                        vampire::preview(tower, stats),
                        CombatOutcome::PlayerWins { .. }
                    ),
                "invalid hero trapped with Vampire"
            );
            // The south door closed behind the hero, cutting off the outer region.
            reachable.extend(reachable_from(tower, vampire::TRIGGER, max_floor, true));
        }
        vampire::Phase::Complete => {
            // A newly spawned potion may block the southern entrance. Only the
            // defeated boss's cell is a guaranteed origin inside the new board.
            reachable.extend(reachable_from(tower, vampire::BOSS, max_floor, true));
        }
        _ => {}
    }
    if max_floor >= 33 && knight_vault::side_used(tower) {
        let west = reachable.contains(&knight_vault::ENTRY) && west_vault_access(tower);
        let finished =
            tower.floor(33).get(knight_vault::TRIGGER.at).is_none() && !knight_vault::active(tower);
        ensure!(
            west || finished && reachable.contains(&knight_vault::SIDE),
            "neither original Knight vault entrance was reached"
        );
        if west {
            // Seed only the former southern pocket: the new rear wall and the
            // unpaid north exit are real cuts, not new routes to other floors.
            let pocket = walkable(
                tower,
                knight_vault::SIDE,
                33..=33,
                false,
                Some(knight_vault::EXIT),
            );
            if !finished || tower.floor(33).get(knight_vault::EXIT.at).is_some() {
                ensure!(
                    (pocket.contains(&hero)
                        || knight_vault::active(tower) && knight_vault::inside(hero))
                        && knight_vault::side_escape(tower, stats, None).is_ok(),
                    "unreachable or inescapable side vault"
                );
            }
            reachable.extend(pocket);
        }
    }
    if max_floor >= 33 && knight_vault::active(tower) {
        ensure!(
            (reachable.contains(&knight_vault::MOUTH)
                || knight_vault::side_used(tower)
                    && reachable.contains(&Location {
                        floor: 33,
                        at: [9, 2].into()
                    }))
                && knight_vault::inside(hero)
                && knight_vault::survival(tower, stats).is_ok(),
            "unreachable or unwinnable active Knight Sword vault"
        );
        // The paired doors sever the ordinary flood fill; the square the hero
        // actually stepped on is the only new seed, never the treasury beyond.
        reachable.extend(reachable_from(
            tower,
            knight_vault::TRIGGER,
            max_floor,
            true,
        ));
    }
    if max_floor >= 34
        && tower.floor(34).get(guard_cache::WALL.at)
            != Some(&Tile::Blocker(Blocker::ConcealedRedKey))
    {
        // Four yellow keys spawn across formerly open paths. Every defeated
        // booth shares the same aisle, so any of them is a valid origin on the
        // post-release board. Do not teleport the hero to the stair side of a
        // still-uncollected barrier or grant an isolated "collected" key.
        let from_last_guard = reachable_from(tower, guard_cache::GUARDS[0].0, max_floor, false);
        let destination = if hero.floor == 34 {
            hero
        } else {
            guard_cache::ENTRY
        };
        ensure!(
            from_last_guard.contains(&destination)
                && guard_cache::REWARDS
                    .iter()
                    .filter(|key| tower.floor(34).get(key.at).is_none())
                    .all(|key| from_last_guard.contains(key)),
            "unreachable hero or key after the F34 cache opened"
        );
    }
    if max_floor >= 38
        && [[0, 1], [2, 1]]
            .into_iter()
            .any(|at| tower.floor(38).get(at.into()).is_none())
    {
        // The Veterans cannot be fought from within the prize room while its
        // seal is intact. Prove their outside approach without using their own reward.
        let landing = Location {
            floor: 38,
            at: [1, 10].into(),
        };
        let outside = walkable(tower, landing, 19..=38, false, Some(shield_trap::SOUTH));
        ensure!(
            outside.contains(&Location {
                floor: 38,
                at: [1, 0].into()
            }),
            "Knight Shield guards were not reachable from the south"
        );
    }
    if max_floor >= 38
        && tower.floor(38).get(shield_trap::WALL.at) == Some(&Tile::Wall)
        && !reachable.contains(&shield_trap::PLATE)
    {
        // The wall cut the ordinary flood fill. Prove the old northern approach
        // from outside first, and the hero's current position from the plate.
        // No disconnected pocket seed is warranted after an actual south/east exit.
        let pocket = reachable_from(tower, shield_trap::PLATE, max_floor, true);
        ensure!(
            reachable.contains(&shield_trap::NORTH)
                && pocket.contains(&hero)
                && shield_trap::escape(tower, stats).is_ok(),
            "unreachable or inescapable Knight Shield chamber"
        );
        reachable.extend(pocket);
    }
    if tower.visited_f42 {
        use crate::game::down_flyer::{F42, NORTH, Phase, SOUTH};
        ensure!(
            reachable.contains(&NORTH),
            "unreachable F41 entry for the F42 visit"
        );
        if tower.down_flyer.is_some_and(Phase::split) {
            // A certified north PageUp and the ordinary stair back land in the south.
            // Model precisely that edge. Do not seed an arbitrary upper room or the hero.
            ensure!(
                crate::game::down_flyer::page(tower, NORTH, Stair::Up) == Some(F42)
                    && tower.landing(Location {
                        floor: 42,
                        at: [5, 0].into()
                    }) == Some(SOUTH),
                "missing return from F42"
            );
            reachable.extend(reachable_from(tower, F42, max_floor, true));
        }
        ensure!(reachable.contains(&F42), "unreachable visited F42 stair");
    }
    if let Some(flyer) = tower.flyer {
        use crate::game::flyer::{ENTRY, FLOOR, Flyer, ITEM, RETURN};
        // First prove the pickup and F43 return from the ordinary stair graph.
        // This one-way optional chamber must NEVER establish an outside receipt.
        ensure!(
            reachable.contains(&ITEM) && reachable.contains(&RETURN),
            "unreachable Up Flyer"
        );
        if flyer == Flyer::Spent {
            reachable.extend(walkable(tower, ENTRY, FLOOR..=FLOOR, false, None));
        }
    }
    Ok(reachable)
}

/// Once the player has returned from the F45 pickup, a cast is possible only on
/// actual ground connected to the F43 return landing; phasing is not an origin.
pub(super) fn flyer_ground(tower: &Tower, hero: Location) -> bool {
    rooted_ground(tower, crate::game::flyer::RETURN, hero)
}

/// Look from the actual F32 stair landing to the western approach, never
/// through the possibly claimed Sword, a seeded pocket, or a saved hero.
pub(super) fn west_vault_access(tower: &Tower) -> bool {
    walkable(
        tower,
        knight_vault::ENTRY,
        33..=33,
        false,
        Some(knight_vault::REAR),
    )
    .contains(&knight_vault::WEST)
}

/// A claimed Knight Sword can precede its guards only if the western route
/// could already have been cleared without the Sword's own bonus.
pub(super) fn west_before_sword(tower: &Tower, baseline: &Tower, attack: i32) -> bool {
    walkable_avoiding(tower, knight_vault::ENTRY, 33..=33, false, |s|
        s == knight_vault::REAR
            || matches!(baseline.floor(33).get(s.at), Some(Tile::Enemy(e)) if attack <= e.stats.defense)
    ).contains(&knight_vault::WEST)
}

pub(super) fn rooted_ground(tower: &Tower, start: Location, hero: Location) -> bool {
    hero.floor == start.floor
        && hero.at.in_bounds()
        && tower.floor(hero.floor).get(hero.at).is_none()
        && walkable(tower, start, hero.floor..=hero.floor, false, None).contains(&hero)
}

/// The seal can split the active board, and fresh prizes can split the released
/// board. Prove only chamber poses and claimed prizes from their actual starting
/// square. This local flood must never seed historical outside cell receipts.
pub(super) fn validate_demon_room(
    tower: &Tower,
    state: crate::game::demon::Stable,
    hero: Location,
) -> Result<bool> {
    use crate::game::demon;
    let origin = if state.is_active() {
        demon::TRIGGER
    } else {
        demon::BOSS
    };
    // The side aisles curl south of the trigger. The single actual doorway,
    // not a row cutoff, separates all chamber poses from outside history.
    let room = walkable(
        tower,
        origin,
        49..=49,
        false,
        Some(crate::game::guard_gate::F49_UPPER),
    );
    let in_chamber = room.contains(&hero);
    ensure!(
        !state.is_active() || in_chamber,
        "hero outside the locked Demon King chamber"
    );
    ensure!(
        state.claimed_sites().all(|s| room.contains(&s)),
        "unreachable Demon King reward"
    );
    Ok(in_chamber)
}

fn reachable_from(
    tower: &Tower,
    enter: Location,
    max_floor: i32,
    historical: bool,
) -> HashSet<Location> {
    walkable(tower, enter, 19..=max_floor, historical, None)
}

/// Both stair approaches share the south corridor. A real payment requires
/// a continuous cleared route to the merchant's only neighbor; the shop
/// cannot itself be used as a seed after the merchant leaves.
pub(super) fn red_merchant_reachable(tower: &Tower) -> bool {
    let from = Location {
        floor: 11,
        at: [10, 0].into(),
    };
    tower.landing(from).is_some_and(|enter| {
        walkable(tower, enter, 12..=12, false, Some(RED_KEY_MERCHANT)).contains(&Location {
            at: [1, 10].into(),
            ..RED_KEY_MERCHANT
        })
    })
}

/// A sale needs a cleared approach from the actual entry landing. Its
/// departed seller must not seed or connect the path to their own counter.
pub(super) fn merchant_reachable(tower: &Tower, counter: Location, from: Location) -> bool {
    tower.landing(from).is_some_and(|enter| {
        let open = walkable(
            tower,
            enter,
            counter.floor..=counter.floor,
            false,
            Some(counter),
        );
        [Up, Down, Left, Right].into_iter().any(|dir| {
            open.contains(&Location {
                at: counter.at.step(dir),
                ..counter
            })
        })
    })
}

/// The giver is solid until claimed: even after he leaves, his own cell
/// cannot establish access. Start at the actual stair landing from F15.
pub(super) fn holy_water_reachable(tower: &Tower) -> bool {
    use crate::game::holy_water::{BERTH, SITE};
    let from = Location {
        floor: 15,
        at: [5, 10].into(),
    };
    tower
        .landing(from)
        .is_some_and(|enter| walkable(tower, enter, 16..=16, false, Some(SITE)).contains(&BERTH))
}

/// Prove the original F14 approach and F15 pickup without using the
/// Octopus's own northern seal (which only opens after the fight).
pub(super) fn pickaxe_reachable(tower: &Tower) -> bool {
    let from = Location {
        floor: 13,
        at: [10, 0].into(),
    };
    tower.landing(from).is_some_and(|enter| {
        walkable(tower, enter, 14..=15, false, Some(octopus::SEAL)).contains(&octopus::CENTER)
    })
}

pub(super) fn walkable(
    tower: &Tower,
    enter: Location,
    floors: std::ops::RangeInclusive<i32>,
    historical: bool,
    blocked: Option<Location>,
) -> HashSet<Location> {
    walkable_avoiding(tower, enter, floors, historical, |site| {
        Some(site) == blocked
    })
}

pub(super) fn walkable_avoiding(
    tower: &Tower,
    enter: Location,
    floors: std::ops::RangeInclusive<i32>,
    historical: bool,
    blocked: impl Fn(Location) -> bool,
) -> HashSet<Location> {
    let mut visited = HashSet::from([enter]);
    let mut pending = vec![enter];
    while let Some(site) = pending.pop() {
        for dir in [Up, Down, Left, Right] {
            let at = site.at.step(dir);
            if !at.in_bounds() {
                continue;
            }
            let next = Location { at, ..site };
            if blocked(next) {
                continue;
            }
            let to = match tower.floor(site.floor).get(at) {
                None => next,
                // The prison thief temporarily occupies formerly open F2 ground
                // after capture on F3. This is evidence of a past stair visit,
                // never a walkable exit for live Scepter use or collection.
                Some(Tile::Story(StoryBeat::Farewell)) if historical && site.floor == 2 => next,
                Some(Tile::Item(ItemKind::YellowKey))
                    if historical && guard_cache::was_open_ground(next) =>
                {
                    next
                }
                Some(Tile::Stairs(_)) => match tower.landing(next) {
                    Some(to) if floors.contains(&to.floor) => to,
                    _ => continue,
                },
                _ => continue,
            };
            if visited.insert(to) {
                pending.push(to);
            }
        }
    }
    visited
}
