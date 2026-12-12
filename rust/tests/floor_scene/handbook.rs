use super::*;
use bevy::prelude::KeyCode::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{AmbushCue, PlayerStats, save_slot::SaveSlot, story::StoryBeat},
};

fn press(app: &mut App, keys: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    for &k in keys {
        input.press(k);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
}
fn route(app: &mut App, legs: &[(KeyCode, usize)]) {
    for &(key, n) in legs {
        for _ in 0..n {
            press(app, &[key]);
        }
    }
}
fn panel(app: &mut App) -> Vec<String> {
    app.world_mut()
        .query::<&Text>()
        .iter(app.world())
        .filter(|t| t.0.starts_with("MONSTER HANDBOOK"))
        .map(|t| t.0.clone())
        .collect()
}

// Exercise the real approach and its separately owned exit; no fake escaped save.
fn read_prison_farewell(app: &mut App) {
    use tower_of_the_sorcerer::game::TunnelCue::{Escaped, Goodbye, Replacements, StolenGear};
    let from = TilePos::new(0, 2);
    let stair = TilePos::new(0, 0);
    let tiles = tile_entities(app.world_mut());
    let actor = tiles[&from];
    for cue in [Escaped, StolenGear, Replacements, Goodbye] {
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Dialogue(StoryBeat::TunnelLine(cue))
        );
        press(app, &[Enter]);
    }
    let mut walked = false;
    let mut faded = false;
    for _ in 0..75 {
        let Some(transform) = app.world().get::<Transform>(actor) else {
            break;
        };
        let position = transform.translation;
        let alpha = app.world().get::<Sprite>(actor).unwrap().color.alpha();
        walked |= position.y < tile_to_world(from).y && position.y > tile_to_world(stair).y;
        if alpha < 0.99 {
            assert_eq!(position, tile_to_world(stair).with_z(0.5));
            faded = true;
        }
        app.world_mut()
            .write_message(TurnIntent::Move(Direction::Down));
        app.update();
    }
    assert!(walked && faded);
    assert!(app.world().get_entity(actor).is_err());
    assert_eq!(
        tile_entities(app.world_mut()).get(&stair),
        tiles.get(&stair)
    );
    assert_eq!(app.world().resource::<CurrentFloor>().0, 2);
    app.update(); // Drain the first normal handoff frame before sending a fresh arrow.
}

#[test]
fn handbook_replaces_no_board_entities_and_eats_world_commands_even_on_open_and_close() {
    let slot = manual::Slot::new("handbook-modal");
    let mut app = game();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    let hero = singleton::<With<Player>>(app.world_mut());
    press(&mut app, &[KeyK]);
    assert!(panel(&mut app).is_empty());
    route(
        &mut app,
        &[
            (ArrowUp, 1),
            (ArrowLeft, 1),
            (ArrowRight, 1),
            (ArrowUp, 2),
            (ArrowRight, 5),
            (ArrowUp, 7),
            (ArrowLeft, 10),
            (ArrowDown, 9),
            (ArrowRight, 3),
            (ArrowUp, 2),
        ],
    );
    // Read each actual ambush/wake cue; don't use a synthetic escape to reach the book.
    for cue in [
        AmbushCue::Welcome,
        AmbushCue::Challenge,
        AmbushCue::Reply,
        AmbushCue::Hey,
        AmbushCue::Wake,
    ] {
        let expected = AppState::Dialogue(StoryBeat::AmbushLine(cue));
        for _ in 0..110 {
            if *app.world().resource::<State<AppState>>().get() == expected {
                break;
            }
            app.update();
        }
        assert_eq!(*app.world().resource::<State<AppState>>().get(), expected);
        press(&mut app, &[Enter]);
    }
    press(&mut app, &[ArrowUp]);
    use tower_of_the_sorcerer::game::TunnelCue::{Awake, Captured, Passage};
    for cue in [Awake, Captured, Passage] {
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Dialogue(StoryBeat::TunnelLine(cue))
        );
        press(&mut app, &[Enter]);
    }
    for _ in 0..75 {
        if *app.world().resource::<State<AppState>>().get() == AppState::Playing {
            break;
        }
        app.update();
    }
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );
    route(&mut app, &[(ArrowUp, 1), (ArrowLeft, 2), (ArrowDown, 2)]);
    read_prison_farewell(&mut app);
    route(
        &mut app,
        &[
            (ArrowDown, 3),
            (ArrowRight, 3),
            (ArrowUp, 6),
            (ArrowRight, 6),
        ],
    );
    let pos = TilePos::new(10, 6);
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (app.world().get::<TilePos>(hero), stats.health, stats.gold),
        (Some(&pos), 376, 5)
    );
    press(&mut app, &[ArrowUp]);
    press(&mut app, &[Enter]);
    press(&mut app, &[Escape]);
    press(&mut app, &[KeyK]);
    assert!(panel(&mut app).is_empty());
    press(&mut app, &[ArrowUp]);
    press(&mut app, &[Enter]);
    press(&mut app, &[Enter]);
    press(&mut app, &[Enter]);
    let tiles = tile_entities(app.world_mut());
    assert!(!tiles.contains_key(&TilePos::new(10, 7)));
    for _ in 0..2 {
        app.world_mut()
            .write_message(TurnIntent::Move(Direction::Left));
        press(&mut app, &[KeyK, F5, ArrowDown]);
        let text = panel(&mut app);
        assert_eq!(text.len(), 1);
        assert!(text[0].contains("Red Slime") && text[0].contains("Melee HP loss: 50"));
        for keys in [
            &[ArrowRight, Enter][..],
            &[KeyM, F5],
            &[PageUp, F9],
            &[KeyF, ArrowDown],
        ] {
            app.world_mut()
                .write_message(TurnIntent::Move(Direction::Up));
            press(&mut app, keys);
            assert_eq!(panel(&mut app), text);
        }
        app.world_mut()
            .write_message(TurnIntent::Move(Direction::Left));
        press(&mut app, &[Escape, F5, ArrowRight]);
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Playing
        );
        assert!(panel(&mut app).is_empty());
        assert!(!slot.0.exists());
        assert_eq!(app.world().get::<TilePos>(hero), Some(&pos));
        assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
        assert_eq!(tile_entities(app.world_mut()), tiles);
    }

    // Exercise the actual Window→UI schedule, including growing from the last
    // small-window page into a viewport where only page one exists.
    let window = app
        .world_mut()
        .spawn((Window::default(), bevy::window::PrimaryWindow))
        .id();
    let resize = |app: &mut App, w, h| {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set(w, h);
        app.update();
    };
    resize(&mut app, 800., 800.);
    press(&mut app, &[KeyK]);
    let large = panel(&mut app);
    assert!(large[0].contains("Page 1 of 1") && large[0].contains("Skeleton"));
    resize(&mut app, 480., 300.);
    let first = panel(&mut app);
    assert_eq!(first.len(), 1);
    assert!(first[0].contains("Page 1 of") && !first[0].contains("Page 1 of 1"));
    assert!(first[0].contains("Ordinary melee only."));
    press(&mut app, &[ArrowDown]);
    let second = panel(&mut app);
    assert_eq!(second.len(), 1);
    assert!(second[0].contains("Page 2 of") && second[0].contains("Ordinary melee only."));
    resize(&mut app, 800., 800.);
    assert_eq!(panel(&mut app), large);
    press(&mut app, &[Escape]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&pos));
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    assert_eq!(tile_entities(app.world_mut()), tiles);
}
