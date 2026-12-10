use super::*;
use tower_of_the_sorcerer::{
    game::{PlayerStats, StatusMessage},
    render::sprite_catalog::SpriteCatalog,
};

#[test]
fn real_gate_reconciles_once_and_both_wizard_sprites_stay_put_on_spell_and_refusal() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(45));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 10),
        PlayerStats {
            health: 406,
            yellow_keys: 1,
            ..Default::default()
        },
    ));
    app.update();
    let mut visible = tile_entities(app.world_mut());
    assert_eq!(visible.len(), 75);
    for (at, key) in [
        ([4, 8], "apprentice_mage"),
        ([6, 8], "high_mage"),
        ([4, 6], "high_mage"),
        ([6, 6], "apprentice_mage"),
    ] {
        let id = visible[&at.into()];
        assert!(app.world().get::<SpriteAnimation>(id).is_some());
        let drawn = app.world().get::<Sprite>(id).unwrap();
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, 64.)
            .unwrap();
        assert_eq!(
            (&drawn.image, &drawn.texture_atlas),
            (&expected.image, &expected.texture_atlas)
        );
    }
    let down = |app: &mut App| {
        app.world_mut()
            .write_message(TurnIntent::Move(Direction::Down));
        app.update();
    };
    down(&mut app);
    assert!(visible.remove(&TilePos::new(5, 9)).is_some());
    assert_eq!(tile_entities(app.world_mut()), visible);
    down(&mut app);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("-300 HP")
    );
    for _ in 0..32 {
        app.update();
    }
    down(&mut app);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("195 more HP")
    );
    assert_eq!(tile_entities(app.world_mut()), visible);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 8)));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 106);
}
