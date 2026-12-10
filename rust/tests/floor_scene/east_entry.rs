//! Physical key mapping, visible source sprites and scheduled tile updates.
//! Real linked stairs and checkpoint history are covered by the rule replay.
use super::*;
use tower_of_the_sorcerer::game::{PlayerStats, StatusMessage};
use tower_of_the_sorcerer::render::sprite_catalog::SpriteCatalog;

#[test]
fn entry_cast_center_refusal_and_separate_potions_are_visible_once_with_ordinary_keys() {
    use KeyCode::{ArrowDown, ArrowLeft, KeyW};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(48));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(10, 1),
        PlayerStats {
            health: 554,
            attack: 148,
            defense: 205,
            blue_keys: 1,
            ..default()
        },
    ));
    app.update();
    let mut drawn = tile_entities(app.world_mut());
    assert_eq!(drawn.len(), 72);
    assert!(!drawn.contains_key(&[9, 7].into()) && !drawn.contains_key(&[10, 7].into()));
    for (at, key) in [
        ([9, 4], "apprentice_mage"),
        ([7, 3], "door_magic"),
        ([4, 9], "door_blue"),
        ([10, 9], "door_blue"),
        ([8, 10], "small_potion"),
        ([7, 10], "small_potion"),
        ([6, 10], "small_potion"),
    ] {
        let sprite = app.world().get::<Sprite>(drawn[&at.into()]).unwrap();
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, 64.)
            .unwrap();
        assert_eq!(
            (&sprite.image, &sprite.texture_atlas),
            (&expected.image, &expected.texture_atlas)
        );
    }
    let press = |app: &mut App, key| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        app.update();
    };
    for _ in 0..3 {
        press(&mut app, KeyW);
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 454);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("-100 HP")
    );
    assert!(
        app.world()
            .get::<SpriteAnimation>(drawn[&[9, 4].into()])
            .is_some()
    );
    for _ in 0..3 {
        press(&mut app, KeyW);
    }
    press(&mut app, ArrowLeft);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("central chamber")
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[10, 7].into()));
    assert_eq!(tile_entities(app.world_mut()), drawn);
    press(&mut app, KeyW);
    press(&mut app, KeyW);
    assert!(drawn.remove(&[10, 9].into()).is_some());
    assert_eq!(tile_entities(app.world_mut()), drawn);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().blue_keys, 0);
    press(&mut app, KeyW);
    press(&mut app, ArrowLeft);
    for (x, hp) in [(8, 654), (7, 854), (6, 1054)] {
        press(&mut app, ArrowLeft);
        assert!(drawn.remove(&[x, 10].into()).is_some());
        assert_eq!(tile_entities(app.world_mut()), drawn);
        assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, hp);
    }
    press(&mut app, ArrowLeft);
    press(&mut app, ArrowLeft);
    press(&mut app, ArrowDown);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[4, 10].into()));
    assert_eq!(tile_entities(app.world_mut()), drawn);
}
