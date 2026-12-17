use super::*;
use crate::game::{ActionResult, Direction, PlayerStats, TurnRules, step_player};
use Direction::{Down, Left, Right, Up};

struct Run {
    tower: Tower,
    hero: Location,
    stats: PlayerStats,
}

impl Run {
    fn new() -> Self {
        let tower = Tower::bundled().unwrap();
        Self {
            hero: tower.start,
            stats: PlayerStats::default(),
            tower,
        }
    }

    fn step(&mut self, dir: Direction) -> ActionResult {
        self.step_with(dir, TurnRules::STANDARD)
    }

    fn step_with(&mut self, dir: Direction, rules: TurnRules) -> ActionResult {
        step_player(&mut self.tower, &mut self.stats, &mut self.hero, dir, rules)
    }

    /// Replay ordinary directional inputs (e.g. "U2 L D3") through the turn resolver.
    fn follow(&mut self, path: &str) {
        for leg in path.split_whitespace() {
            let (key, count) = leg.split_at(1);
            let dir = match key {
                "U" => Up,
                "D" => Down,
                "L" => Left,
                "R" => Right,
                _ => panic!("invalid direction in {leg}"),
            };
            self.walk(
                dir,
                if count.is_empty() {
                    1
                } else {
                    count.parse().unwrap()
                },
            );
        }
    }

    fn walk(&mut self, dir: Direction, count: usize) {
        for _ in 0..count {
            self.step(dir);
        }
    }
}

fn properties() -> PropertyTable {
    data::load_properties(include_str!("../../../assets/data/properties.json")).unwrap()
}

fn loc(floor: i32, col: i32, row: i32) -> Location {
    Location {
        floor,
        at: TilePos::new(col, row),
    }
}

#[test]
fn authored_route_returns_to_a_cleared_first_floor_without_resetting_the_hero() {
    let mut run = Run::new();
    assert_eq!(run.hero, loc(1, 5, 0));
    run.step(Up);
    assert!(matches!(
        run.step(Left),
        ActionResult::PickedUp {
            item: ItemKind::YellowKey,
            ..
        }
    ));
    assert_eq!(run.stats.yellow_keys, 1);
    run.step(Right);
    assert!(matches!(
        run.step(Up),
        ActionResult::OpenedDoor {
            color: DoorColor::Yellow,
            ..
        }
    ));
    assert_eq!(run.stats.yellow_keys, 0);
    run.step(Up);
    run.walk(Right, 5);
    run.walk(Up, 7);
    run.walk(Left, 9);
    let earned = run.stats;
    assert_eq!(earned.gold, 4);

    assert!(matches!(run.step(Left), ActionResult::ChangedFloor { .. }));
    assert_eq!(run.hero, loc(2, 0, 9));
    assert_eq!(run.stats, earned);
    run.walk(Down, 8);
    assert!(matches!(run.step(Down), ActionResult::ChangedFloor { .. }));
    assert_eq!(run.hero, loc(3, 1, 0));
    run.step(Left);
    assert_eq!(run.hero, loc(2, 0, 1));
    assert_eq!(run.stats, earned);
    run.walk(Up, 9);
    assert_eq!(run.hero, loc(1, 1, 10));
    for at in [TilePos::new(4, 1), TilePos::new(5, 2), TilePos::new(2, 10)] {
        assert!(run.tower.floor(1).get(at).is_none(), "respawned at {at:?}");
    }
    assert!(matches!(run.step(Right), ActionResult::Moved { .. }));
    assert_eq!(run.stats, earned);
}

#[test]
fn an_upper_floor_pickup_stays_consumed_on_the_next_ascent() {
    let mut run = Run::new();
    run.hero = loc(1, 1, 10);
    // Test fixture in the accessible corridor; shipping F2 pickups remain behind gates.
    let at = TilePos::new(0, 8);
    run.tower
        .floors
        .get_mut(&2)
        .unwrap()
        .set(at, Tile::Item(ItemKind::Potion(7)));
    run.step(Left);
    assert!(matches!(
        run.step(Down),
        ActionResult::PickedUp {
            item: ItemKind::Potion(7),
            ..
        }
    ));
    run.walk(Up, 2);
    assert_eq!(run.hero, loc(1, 1, 10));
    run.step(Left);
    assert!(matches!(run.step(Down), ActionResult::Moved { .. }));
    assert_eq!(run.stats.health, PlayerStats::default().health + 7);
}

#[test]
fn upper_floor_preserves_named_blockers_guard_stats_and_key_rules() {
    let mut run = Run::new();
    let floor = run.tower.floor(2);
    assert_eq!(
        floor
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::Wall))
            .count(),
        39
    );
    assert_eq!(
        floor
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::Blocker(Blocker::IronDoor)))
            .count(),
        6
    );
    assert_eq!(
        floor
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::Enemy(EnemyTile { id: 21, .. })))
            .count(),
        2
    );
    assert_eq!(
        floor
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::Item(ItemKind::Potion(500))))
            .count(),
        3
    );
    assert_eq!(
        floor
            .iter()
            .filter(|(_, tile)| matches!(tile, Tile::Item(ItemKind::YellowKey)))
            .count(),
        3
    );
    let initial = run.stats;
    for (at, blocker) in [
        (TilePos::new(8, 6), Blocker::IronDoor),
        (TilePos::new(2, 4), Blocker::Thief),
        (TilePos::new(10, 7), Blocker::OldMan),
        (TilePos::new(10, 4), Blocker::Merchant),
    ] {
        let before = loc(2, at.col - 1, at.row);
        run.hero = before;
        assert!(matches!(run.step(Right), ActionResult::BlockedBy { blocker: b } if b == blocker));
        assert_eq!(run.hero, before);
    }
    run.hero = loc(2, 1, 10);
    assert!(matches!(
        run.step(Right),
        ActionResult::LockedDoor {
            color: DoorColor::Blue
        }
    ));
    assert_eq!(run.hero, loc(2, 1, 10));
    run.hero = loc(2, 4, 9);
    assert!(matches!(
        run.step(Right),
        ActionResult::Fought {
            outcome: crate::game::CombatOutcome::Impossible,
            ..
        }
    ));
    assert_eq!(run.hero, loc(2, 4, 9));
    assert_eq!(run.stats, initial);
}

#[test]
fn bad_links_fail_to_load_instead_of_sending_the_player_to_an_invalid_tile() {
    let map = data::load_map(include_str!("../../../assets/data/map.json")).unwrap();
    let stats =
        data::load_enemy_stats(include_str!("../../../assets/data/enemy_stats.json")).unwrap();
    for (at, to, landing) in [
        ([0, 10], 1, None),           // same-floor links do not cut scenes
        ([5, 0], 2, None),            // source is not a stair
        ([0, 10], 4, None),           // no supported destination floor
        ([0, 10], 2, Some([2, 10])),  // blue door
        ([0, 10], 2, Some([11, 10])), // off board
    ] {
        let links = FloorLinks {
            start_floor: 1,
            floors: vec![1, 2, 3],
            stairs: vec![Link {
                floor: 1,
                at,
                to,
                landing,
            }],
        };
        assert!(
            Tower::load(
                links,
                &map,
                &stats,
                &properties(),
                PrisonBreak::bundled().unwrap(),
                GuardGates::bundled().unwrap(),
            )
            .is_err()
        );
    }
}

#[cfg(feature = "dev-tools")]
mod dev_tools;

mod captain;
mod captain_muster;
mod prison;
mod red_key;
mod red_merchant;
mod shield;
mod silver_shield;
mod sword;
mod thief_bypass;

mod checkpoints;
mod clock_corridors;
mod clock_mirror;
mod cross;
mod down_flyer;
mod foothold;
mod lucky_coin;
mod scepter;

mod silver_sword;
mod supplies;

mod clay_jar;
mod fire_jar;
mod golden_jar;
mod red_cache;
mod water_jar;

mod vampire_chapter;

mod guard_cache;
mod knight_supplies;
mod knight_vault;
mod oracle;
mod slime_gate;
mod upper_corridors;

mod captive_rewards;
mod late_rescue;

mod key_bundle;
mod knight_shield;
mod late_blue_merchant;
mod movement_routes;
mod mysterious_trade;
mod quake_treasury;

mod final_gauntlet;
mod magic_guards;

mod captain_farewell;
mod west_aisle;

mod center_cache;
mod central_guards;
mod east_approach;
mod east_entry;
mod east_guard_seal;
mod eastern_aisle;
mod eastern_ward;
mod high_wizard;
mod north_shortcut;
mod north_wizard_room;
mod northwest;
mod south_cache;
mod south_passage;
mod southeast_potion;
mod stair_approach;
mod west_attack_cache;
mod west_defense_cache;
mod west_guard_seal;
mod west_knight;
mod west_pocket;
mod west_shelves;
mod west_supplies;
mod wizard_antechamber;

mod boss_playback;
mod bottom_cache;
mod demon_chamber;
mod east_rim;

mod corridor_bats;
mod f43_high;
mod f43_knights;
mod f43_link;
mod f46_passage;
mod f47_passage;
mod f47_treasury;
mod f48_chamber;
mod jade_shield;
mod jade_sword;
mod lower_magic_door;
mod lower_west_cache;
mod north_black_knight;
mod octopus_pickaxe;
mod pickaxe_cache;
mod portal_corridor;
mod puppet_chamber;
mod red_entry;
mod upper_magic_door;
mod west_bat_supplies;

mod archmage_chamber;
mod dragon_chamber;
mod early_blue_merchant;
mod early_yellow_merchant;
mod earthquake_scroll;
mod finale;
mod freeze_charm;
mod handbook;
mod healing_merchant;
mod holy_water;
mod notepad;
mod sacred_shield;
mod yellow_merchant;

mod east_wing;

mod vault_side;

mod melee;

mod port_status;

mod master_key;
