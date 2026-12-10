//! Focused presentation fixture; the ordinary campaign route is replayed by the core tests.
use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, story::StoryBeat},
};

fn walk(app: &mut App, path: &str) {
    for leg in path.split_whitespace() {
        let (dir, n) = leg.split_at(1);
        let dir = match dir {
            "R" => Direction::Right,
            "L" => Direction::Left,
            "U" => Direction::Up,
            "D" => Direction::Down,
            _ => unreachable!(),
        };
        for _ in 0..n.parse().unwrap_or(1) {
            app.world_mut().write_message(TurnIntent::Move(dir));
            app.update();
        }
    }
}

fn press_m(app: &mut App) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.press(KeyCode::KeyM);
    keys.press(KeyCode::ArrowUp);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
}

#[test]
fn released_face_replaces_all_door_sprites_and_the_mirror_snaps_without_a_queued_step() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    app.insert_resource(CurrentFloor(39));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(10, 9),
        PlayerStats {
            health: 3092,
            attack: 601,
            defense: 535,
            yellow_keys: 10,
            blue_keys: 2,
            ..default()
        },
    ));
    app.update();
    let before = tile_entities(app.world_mut());
    walk(
        &mut app,
        "L D3 R D2 L D2 R D L4 U L2 D L3 U2 U R U5 R D R2 D",
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 7].into()));
    let opened = tile_entities(app.world_mut());
    for x in [1, 3, 5] {
        for y in [5, 7, 9] {
            let at = [x, y].into();
            assert!(app.world().get_entity(before[&at]).is_err());
            assert_eq!(opened.contains_key(&at), (x, y) == (3, 7));
        }
    }
    assert_eq!(opened[&[5, 1].into()], before[&[5, 1].into()]); // original controller stays masonry
    let mirror = opened[&[3, 7].into()];
    assert!(
        app.world()
            .get::<Sprite>(mirror)
            .unwrap()
            .texture_atlas
            .is_some()
    );
    walk(&mut app, "L2");
    assert!(app.world().get_entity(mirror).is_err());
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Mirror [M]")
    );
    press_m(&mut app); // reflection (7,3) is an authored wall
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[3, 7].into()));
    walk(&mut app, "D3 L2");
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(StoryBeat::WizardHint));
    app.update();
    press_m(&mut app);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[1, 4].into()));
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    press_m(&mut app);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[9, 6].into()));
    assert!(app.world().get::<TileTransition>(hero).is_none());
    assert!(!app.world().get::<Text>(gear).unwrap().contains("Mirror"));
    let projected = tile_entities(app.world_mut());
    press_m(&mut app);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[9, 6].into()));
    assert_eq!(tile_entities(app.world_mut()), projected);
}
