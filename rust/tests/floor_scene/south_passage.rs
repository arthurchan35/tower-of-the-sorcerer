//! Actual scheduled step messages and tile entities, including the authored
//! but inactive merchant. Refused movement must not despawn any sprites.
use super::*;
use tower_of_the_sorcerer::{
    game::{PlayerStats, StatusMessage},
    render::sprite_catalog::SpriteCatalog,
};

#[test]
fn the_passage_draws_and_consumes_exactly_its_paid_gate_and_two_items() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(47));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(9, 0),
        PlayerStats {
            health: 345,
            attack: 151,
            defense: 196,
            yellow_keys: 2,
            ..Default::default()
        },
    ));
    app.update();
    let mut tiles = tile_entities(app.world_mut());
    assert_eq!(tiles.len(), 72);
    for (at, key) in [
        ([4, 9], "key_merchant"),
        ([4, 0], "apprentice_mage"),
        ([6, 0], "door_yellow"),
        ([5, 1], "red_gem"),
        ([3, 1], "small_potion"),
        ([0, 2], "high_mage"),
        ([1, 5], "door_yellow"),
        ([3, 3], "door_blue"),
        ([2, 6], "great_bat"),
        ([5, 6], "apprentice_mage"),
        ([4, 3], "red_gem"),
        ([5, 3], "blue_gem"),
        ([4, 4], "blue_key"),
        ([5, 4], "yellow_key"),
        ([7, 2], "great_slime"),
        ([10, 4], "door_yellow"),
        ([10, 5], "great_bat"),
        ([7, 5], "yellow_key"),
        ([8, 6], "apprentice_mage"),
        ([7, 7], "door_yellow"),
    ] {
        let drawn = app.world().get::<Sprite>(tiles[&at.into()]).unwrap();
        let source = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, 64.)
            .unwrap();
        assert_eq!(
            (&drawn.image, &drawn.texture_atlas),
            (&source.image, &source.texture_atlas)
        );
    }
    for at in [[2, 6], [5, 6]] {
        assert!(
            app.world()
                .get::<SpriteAnimation>(tiles[&at.into()])
                .is_some()
        );
    }
    let step = |app: &mut App, d| {
        app.world_mut().write_message(TurnIntent::Move(d));
        app.update();
    };
    use Direction::{Left, Right, Up};
    for (dir, take) in [
        (Left, None),
        (Left, None),
        (Left, Some([6, 0])),
        (Left, None),
        (Up, Some([5, 1])),
        (Left, None),
        (Right, None),
        (Left, Some([3, 1])),
    ] {
        step(&mut app, dir);
        if let Some(at) = take {
            assert!(tiles.remove(&at.into()).is_some());
        }
        assert_eq!(tile_entities(app.world_mut()), tiles);
        if matches!(dir, Right) {
            assert!(
                app.world()
                    .resource::<StatusMessage>()
                    .0
                    .contains("56 more HP")
            );
            assert_eq!(app.world().get::<TilePos>(hero), Some(&[4, 1].into()));
        }
    }
    for _ in 0..32 {
        app.update();
    }
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (stats.health, stats.attack, stats.yellow_keys),
        (345, 154, 1)
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[3, 1].into()));
    assert!(
        app.world()
            .get::<SpriteAnimation>(tiles[&[4, 0].into()])
            .is_some()
    );
}

#[test]
fn east_guard_sprites_clear_once_and_a_refused_key_stays_on_screen() {
    use Direction::{Left, Right, Up};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(47));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(9, 0),
        PlayerStats {
            health: 984,
            attack: 151,
            defense: 202,
            yellow_keys: 3,
            ..Default::default()
        },
    ));
    app.update();
    let mut expected = tile_entities(app.world_mut());
    for (dir, consumed) in [
        (Left, None),
        (Left, None),
        (Up, None),
        (Up, Some([7, 2])),
        (Up, None),
        (Right, None),
        (Right, None),
        (Right, None),
        (Up, Some([10, 4])),
        (Up, Some([10, 5])),
        (Left, None),
        (Left, None),
        (Left, None),
    ] {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
        if let Some(at) = consumed {
            expected.remove(&at.into()).unwrap();
        }
        assert_eq!(tile_entities(app.world_mut()), expected);
    }
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("97 more HP")
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[8, 5].into()));
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((stats.health, stats.yellow_keys, stats.gold), (104, 2, 90));
    assert!(
        app.world()
            .get::<SpriteAnimation>(expected[&[8, 6].into()])
            .is_some()
    );
}

#[test]
fn northwest_payments_remove_only_the_authored_gates_and_leave_the_stair_on_screen() {
    use Direction::{Left, Up};
    let mut app = late_scene();
    original_upper_corridor(&mut app, false);
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(47));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(7, 6),
        PlayerStats {
            health: 5000,
            attack: 151,
            defense: 202,
            yellow_keys: 2,
            blue_keys: 1,
            ..default()
        },
    ));
    app.update();
    let step = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    for _ in 0..4 {
        step(&mut app, Up);
    } // Reach the pin by winning normal melee.
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[7, 10].into()));
    let mut tiles = tile_entities(app.world_mut());
    for (x, removes) in [
        (6, true),
        (5, false),
        (4, false),
        (3, false),
        (2, true),
        (1, false),
    ] {
        step(&mut app, Left);
        if removes {
            tiles.remove(&[x, 10].into()).unwrap();
        }
        assert_eq!(tile_entities(app.world_mut()), tiles);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&[x, 10].into()));
    }
    assert!(tile_entities(app.world_mut()).contains_key(&[0, 10].into()));
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (stats.health, stats.yellow_keys, stats.blue_keys, stats.gold),
        (2998, 0, 0, 90)
    );
}
