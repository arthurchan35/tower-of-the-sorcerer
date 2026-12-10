//! A small schedule/renderer fixture (ordinary campaign reachability is tested
//! separately). Use a real bound key, not a direct floor-resource assignment, for the transfer.
use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, StatusMessage, story::StoryBeat},
};

#[test]
fn key_u_is_playing_only_and_transfers_one_room_without_a_queued_move_or_stale_sprite() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    app.insert_resource(CurrentFloor(45));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(4, 4),
        PlayerStats {
            attack: 601,
            defense: 432,
            health: 1592,
            yellow_keys: 1,
            red_keys: 1,
            ..default()
        },
    ));
    app.update();
    let flyer = tile_entities(app.world_mut())[&[1, 1].into()];
    let icon = app.world().get::<Sprite>(flyer).unwrap();
    assert!(icon.texture_atlas.is_some());
    for dir in [
        Direction::Left,
        Direction::Left,
        Direction::Left,
        Direction::Down,
        Direction::Down,
        Direction::Down,
    ] {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    }
    assert!(app.world().get_entity(flyer).is_err());
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Up Flyer [U]")
    );
    let press = |app: &mut App| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.press(KeyCode::KeyU);
        keys.press(KeyCode::ArrowRight); // The action consumes this input batch.
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    };
    press(&mut app);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 45);
    app.insert_resource(CurrentFloor(43));
    app.world_mut().entity_mut(hero).insert(TilePos::new(0, 1));
    app.update();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(StoryBeat::WizardHint));
    app.update();
    press(&mut app);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 43);
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    let old = tile_entities(app.world_mut());
    press(&mut app);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 44);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("One visit only")
    );
    assert!(!app.world().get::<Text>(gear).unwrap().contains("Up Flyer"));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(1, 10)));
    assert!(app.world().get::<TileTransition>(hero).is_none());
    let rendered = tile_entities(app.world_mut());
    assert_eq!(rendered.len(), 27);
    assert!(
        old.values()
            .all(|previous| !rendered.values().any(|e| e == previous))
    );
    for pos in [[4, 2], [6, 2]] {
        assert!(
            app.world()
                .get::<SpriteAnimation>(rendered[&pos.into()])
                .is_some()
        );
    }
    // A repeat must not teleport or restore the collectible.
    press(&mut app);
    assert_eq!(tile_entities(app.world_mut()), rendered);
}
