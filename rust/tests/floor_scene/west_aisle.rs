use super::*;
use tower_of_the_sorcerer::{game::PlayerStats, render::sprite_catalog::SpriteCatalog};

#[test]
fn west_doors_clear_individually_without_disturbing_the_dormant_rooms() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(43));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(0, 9),
        PlayerStats {
            yellow_keys: 1,
            blue_keys: 1,
            ..Default::default()
        },
    ));
    app.update();
    let before = tile_entities(app.world_mut());
    assert_eq!(before.len(), 73); // 74 supplied placements, one arrival marker
    assert!(!before.contains_key(&TilePos::new(3, 6))); // real open dead end
    for (at, key) in [
        ([0, 10], "stairs_up"),
        ([0, 0], "stairs_up"),
        ([0, 7], "door_blue"),
        ([0, 3], "door_yellow"),
        ([2, 8], "door_yellow"),
        ([1, 6], "great_slime"),
        ([1, 2], "great_bat"),
        ([3, 7], "high_mage"),
        ([8, 7], "iron_shield"),
        ([5, 8], "skeleton_captain"),
    ] {
        let id = before[&at.into()];
        let sprite = app.world().get::<Sprite>(id).unwrap();
        let catalog = app.world().resource::<SpriteCatalog>();
        let expected = catalog.make_sprite(key, 64.).unwrap();
        assert_eq!(sprite.image, expected.image, "{at:?}");
        assert_eq!(
            sprite.texture_atlas.as_ref().unwrap().index,
            expected.texture_atlas.unwrap().index,
            "{at:?}"
        );
        if matches!(key, "great_bat" | "great_slime" | "high_mage") {
            assert!(app.world().get::<SpriteAnimation>(id).is_some(), "{at:?}");
        }
        if key == "stairs_up" {
            assert_eq!(sprite.flip_y, at == [0, 10]);
        }
        if key == "iron_shield" {
            assert_eq!(sprite.color, Color::srgb(0.40, 0.88, 0.62));
        }
    }
    let mut visible = before;
    for (steps, door) in [(2, [0, 7]), (4, [0, 3])] {
        for _ in 0..steps {
            app.world_mut()
                .write_message(TurnIntent::Move(Direction::Down));
            app.update();
        }
        assert!(visible.remove(&door.into()).is_some());
        assert_eq!(tile_entities(app.world_mut()), visible);
    }
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((stats.blue_keys, stats.yellow_keys), (0, 0));
}

#[test]
fn first_west_cast_moves_the_real_high_sprite_and_only_its_two_cells() {
    let mut app = game();
    use tower_of_the_sorcerer::game::save_slot::SaveSlot;
    let slot = manual::Slot::new("f43-west-high-renderer");
    std::fs::write(
        &slot.0,
        include_bytes!("../fixtures/f45-east-approach-v25.json"),
    )
    .unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F9);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    let hero = singleton::<With<Player>>(app.world_mut());
    // Walk back from the old F45 potion through already-paid doors. A fresh
    // F1 board placed on F43 would not have earned the upper-floor stairs.
    for (dir, n) in [
        (Direction::Up, 4),
        (Direction::Left, 5),
        (Direction::Up, 6),
        (Direction::Left, 5),
        (Direction::Up, 7),
        (Direction::Right, 1),
    ] {
        for _ in 0..n {
            app.world_mut().write_message(TurnIntent::Move(dir));
            app.update();
        }
    }
    assert_eq!(app.world().resource::<CurrentFloor>().0, 43);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[1, 8].into()));
    let hp = app.world().get::<PlayerStats>(hero).unwrap().health;
    assert_eq!(hp, 855);
    let right = |a: &mut App| {
        a.world_mut()
            .write_message(TurnIntent::Move(Direction::Right));
        a.update();
    };
    let before = tile_entities(app.world_mut());
    right(&mut app);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[1, 8].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, hp);
    right(&mut app);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[2, 8].into()));
    let paid = tile_entities(app.world_mut());
    assert!(!paid.contains_key(&[2, 8].into()));
    assert_eq!(paid.get(&[3, 7].into()), before.get(&[3, 7].into()));
    right(&mut app);
    assert_eq!(
        app.world().get::<PlayerStats>(hero).unwrap().health,
        hp - 200
    );
    let mut after = tile_entities(app.world_mut());
    let mut old = paid;
    old.remove(&[3, 7].into()).unwrap();
    let entity = after.remove(&[3, 6].into()).unwrap();
    assert_eq!(old, after);
    let sprite = app.world().get::<Sprite>(entity).unwrap();
    assert_eq!(
        sprite.image,
        app.world()
            .resource::<SpriteCatalog>()
            .make_sprite("high_mage", 64.)
            .unwrap()
            .image
    );
}
