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
