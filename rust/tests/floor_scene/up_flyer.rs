//! A small schedule/renderer fixture (ordinary campaign reachability is tested
//! separately). Use a real bound key, not a direct floor-resource assignment, for the transfer.
use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, StatusMessage, save_slot::SaveSlot, story::StoryBeat},
};

#[test]
fn key_u_is_playing_only_and_transfers_one_room_without_a_queued_move_or_stale_sprite() {
    let mut app = game();
    let slot = manual::Slot::new("up-flyer-scene");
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
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(10, 0)));
    let flyer = tile_entities(app.world_mut())[&[1, 1].into()];
    let icon = app.world().get::<Sprite>(flyer).unwrap();
    assert!(icon.texture_atlas.is_some());
    // Its real southeast and center doors are paid; the western Yellow and Red
    // are still shut. Walk to the loose Flyer using the slot's own two keys.
    for dir in [Direction::Up; 4]
        .into_iter()
        .chain([Direction::Left; 9])
        .chain([Direction::Down; 3])
    {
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
    for dir in [Direction::Up; 3]
        .into_iter()
        .chain([Direction::Right; 4])
        .chain([Direction::Up; 6])
        .chain([Direction::Left; 5])
    {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    }
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(0, 1)));
    assert_eq!(app.world().resource::<CurrentFloor>().0, 43);
    press(&mut app);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("Cannot pierce")
    );
    // Isolate the successful key/schedule/render branch after the genuine
    // refusal. The campaign tests exercise this transfer with earned attack.
    app.world_mut().get_mut::<PlayerStats>(hero).unwrap().attack = 601;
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
