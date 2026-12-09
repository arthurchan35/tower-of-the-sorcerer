use super::*;

#[test]
fn merchant_keyboard_choices_cancel_retry_buy_and_dismiss_on_separate_contacts() {
    use tower_of_the_sorcerer::{
        app_state::AppState,
        game::{PlayerStats, StatusMessage, story::StoryBeat},
        render::hud::DialogueLabel,
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let start = TilePos::new(9, 0);
    app.insert_resource(CurrentFloor(15));
    app.world_mut().entity_mut(hero).insert((
        start,
        PlayerStats {
            gold: 199,
            ..default()
        },
    ));
    app.update();
    let before = tile_entities(app.world_mut());
    let press = |app: &mut App, key| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    };
    press(&mut app, KeyCode::ArrowRight);
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .contains("[Esc] Decline")
    );
    press(&mut app, KeyCode::Escape);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(tile_entities(app.world_mut()), before);
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("need 200")
    );
    assert_eq!(tile_entities(app.world_mut()), before);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().blue_keys, 0);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().gold, 199);
    app.world_mut().get_mut::<PlayerStats>(hero).unwrap().gold = 200;
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::Enter);
    let paid = *app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((paid.gold, paid.blue_keys), (0, 1));
    let after = tile_entities(app.world_mut());
    let merchant = TilePos::new(10, 0);
    assert!(after.contains_key(&merchant));
    assert!(
        after
            .iter()
            .all(|(at, id)| *at == merchant || before.get(at) == Some(id))
    );
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::Escape); // No sale/decline prompt during the informational dialogue.
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(StoryBeat::BlueKeyTip)
    );
    assert!(app.world().get::<Text>(label).unwrap().contains("Cross"));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&paid));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
    assert!(!tile_entities(app.world_mut()).contains_key(&merchant));
}

#[test]
fn last_red_cache_guard_replaces_wall_sprite_with_uncollected_red_key() {
    use tower_of_the_sorcerer::game::PlayerStats;
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(14));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(1, 8),
        PlayerStats {
            attack: 999,
            ..default()
        },
    ));
    app.update();
    let step = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    for dir in [
        Direction::Up,
        Direction::Left,
        Direction::Up,
        Direction::Right,
    ] {
        step(&mut app, dir);
    }
    let before = tile_entities(app.world_mut());
    let at = TilePos::new(0, 8);
    let wall = app
        .world()
        .get::<Sprite>(before[&at])
        .unwrap()
        .image
        .clone();
    step(&mut app, Direction::Right);
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&TilePos::new(2, 10)));
    assert_eq!(before.len(), after.len() + 1);
    assert!(
        after
            .iter()
            .all(|(p, id)| *p == at || before.get(p) == Some(id))
    );
    let key = app.world().get::<Sprite>(after[&at]).unwrap();
    assert_ne!(key.image, wall);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().red_keys, 0);
    for dir in [
        Direction::Left,
        Direction::Left,
        Direction::Down,
        Direction::Down,
    ] {
        step(&mut app, dir);
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().red_keys, 1);
    assert!(!tile_entities(app.world_mut()).contains_key(&at));
}
