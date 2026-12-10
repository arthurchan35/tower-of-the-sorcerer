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
        ([3, 3], "door_blue"),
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
