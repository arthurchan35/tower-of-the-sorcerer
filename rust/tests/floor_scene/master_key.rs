//! Presentation-only setup; the earned original checkpoint and funds are
//! exercised by the core and native routes, not manufactured here.
use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, StatusMessage, save_slot::SaveSlot, story::StoryBeat},
};
fn walk(app: &mut App, path: &str) {
    for leg in path.split_whitespace() {
        let (d, n) = leg.split_at(1);
        let d = match d {
            "U" => Direction::Up,
            "D" => Direction::Down,
            "L" => Direction::Left,
            "R" => Direction::Right,
            _ => unreachable!(),
        };
        for _ in 0..n.parse().unwrap_or(1) {
            app.world_mut().write_message(TurnIntent::Move(d));
            app.update();
        }
    }
}
fn keys(app: &mut App, which: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    for &k in which {
        input.press(k);
    }
    app.update();
}
fn up(app: &mut App) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
}
#[test]
fn real_input_consumes_once_only_in_play_and_renders_only_the_one_live_ward() {
    let mut app = game();
    let slot = manual::Slot::new("master-key-scene");
    std::fs::write(&slot.0, include_bytes!("../fixtures/f47-scroll-v22.json")).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    keys(&mut app, &[KeyCode::F9]);
    up(&mut app);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 47);
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    app.insert_resource(CurrentFloor(46));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(10, 9),
        PlayerStats {
            health: 8000,
            attack: 799,
            defense: 700,
            yellow_keys: 12,
            blue_keys: 4,
            ..default()
        },
    ));
    app.update();
    walk(&mut app, "D8 L D L4 L5 U5 R4 D3 L2 U");
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[2, 3].into()));
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Master Key [Y]")
    );
    keys(&mut app, &[KeyCode::KeyY]);
    assert!(app.world().resource::<StatusMessage>().0.contains("keep"));
    up(&mut app);
    walk(&mut app, "D R2 U3 L4 D5 R9 U R U4 L");
    let pos = *app.world().get::<TilePos>(hero).unwrap();
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(pos, [9, 5].into());
    let before = tile_entities(app.world_mut());
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(StoryBeat::WizardHint));
    app.update();
    keys(&mut app, &[KeyCode::KeyY]);
    up(&mut app);
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    keys(&mut app, &[KeyCode::KeyY, KeyCode::ArrowLeft]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&pos));
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    assert!(
        !app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Master Key")
    );
    let after = tile_entities(app.world_mut());
    assert_eq!(before.len(), after.len() + 1);
    assert!(!after.contains_key(&[8, 5].into()));
    assert!(after.iter().all(|(k, id)| before.get(k) == Some(id)));
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    app.update();
    up(&mut app);
    keys(&mut app, &[KeyCode::KeyY]);
    assert_eq!(tile_entities(app.world_mut()), after);
}
