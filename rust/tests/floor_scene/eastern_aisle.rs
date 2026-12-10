use super::*;
use tower_of_the_sorcerer::game::{PlayerStats, StatusMessage};
use tower_of_the_sorcerer::render::sprite_catalog::SpriteCatalog;

#[test]
fn three_doors_disappear_once_while_the_visible_caster_only_pulses_on_arrival() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(46));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(10, 9),
        PlayerStats {
            health: 245,
            attack: 148,
            defense: 196,
            yellow_keys: 3,
            ..Default::default()
        },
    ));
    app.update();
    let mut tiles = tile_entities(app.world_mut());
    assert_eq!(tiles.len(), 72);
    for (xy, key) in [
        ([9, 2], "apprentice_mage"),
        ([1, 7], "apprentice_mage"),
        ([8, 7], "great_bat"),
        ([8, 10], "door_blue"),
        ([7, 2], "movement_guide"),
        ([5, 10], "key_merchant"),
        ([2, 3], "yellow_key"),
        ([6, 5], "small_potion"),
        ([0, 8], "red_gem"),
    ] {
        let id = tiles[&xy.into()];
        let drawn = app.world().get::<Sprite>(id).unwrap();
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
    let caster = tiles[&TilePos::new(9, 2)];
    assert!(app.world().get::<SpriteAnimation>(caster).is_some());
    let step = |app: &mut App, d| {
        app.world_mut().write_message(TurnIntent::Move(d));
        app.update();
    };
    for y in (2..=8).rev() {
        step(&mut app, Direction::Down);
        if matches!(y, 8 | 6 | 3) {
            tiles.remove(&TilePos::new(10, y)).unwrap();
        }
        assert_eq!(tile_entities(app.world_mut()), tiles);
    }
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("-100 HP")
    );
    for _ in 0..32 {
        app.update();
    }
    step(&mut app, Direction::Left);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("+726 HP")
    );
    // This focused scene was placed on F46 without defeating the Vampire.
    // Upper stairs require that victory; earned round trips are tested in south_passage.
    step(&mut app, Direction::Down);
    step(&mut app, Direction::Down);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("next floor")
    );
    step(&mut app, Direction::Left);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("56 more HP")
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[10, 1].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 145);
    assert_eq!(tile_entities(app.world_mut()), tiles);
}
