//! Actual keyboard scheduling, per-cell reconciliation and equipment HUD.
use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, TileChanged, story::StoryBeat},
    render::{TILE_PX, sprite_catalog::SpriteCatalog},
};

#[test]
fn earned_pickaxe_and_bomb_are_modal_exclusive_and_redraw_only_their_own_cells() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    // An actual Octopus victory and center pickup supply the tool. Only skip
    // the travel here: the rule test replays both full F37/F15 journeys.
    app.insert_resource(CurrentFloor(15));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 4),
        PlayerStats {
            attack: 150,
            defense: 200,
            ..default()
        },
    ));
    app.update();
    fn step(app: &mut App, dir: Direction) {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    }
    step(&mut app, Direction::Up);
    step(&mut app, Direction::Up);
    assert_eq!(
        app.world().get::<Text>(gear).unwrap().as_str(),
        "Pickaxe [P]"
    );
    let approach = TilePos::new(0, 6);
    let wall = TilePos::new(1, 6);
    let bomb = TilePos::new(4, 6);
    app.insert_resource(CurrentFloor(37));
    app.world_mut().entity_mut(hero).insert(approach);
    app.update();
    let pre = tile_entities(app.world_mut());
    let art = app.world().get::<Sprite>(pre[&bomb]).unwrap();
    let expected = app
        .world()
        .resource::<SpriteCatalog>()
        .make_sprite("bomb", TILE_PX)
        .unwrap();
    assert_eq!(
        (&art.image, &art.texture_atlas, art.custom_size),
        (
            &expected.image,
            &expected.texture_atlas,
            expected.custom_size
        )
    );
    let mut changed = app
        .world()
        .resource::<Messages<TileChanged>>()
        .get_cursor_current();
    fn press(app: &mut App, codes: &[KeyCode]) {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        for &k in codes {
            keys.press(k);
        }
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    }

    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(StoryBeat::EarthquakeHint));
    app.update();
    app.world_mut().write_message(TurnIntent::UsePickaxe); // synthetic queued edge also refused
    press(&mut app, &[KeyCode::KeyP, KeyCode::ArrowRight]);
    assert_eq!(tile_entities(app.world_mut()), pre);
    assert_eq!(*app.world().get::<TilePos>(hero).unwrap(), approach);
    assert!(app.world().get::<PlayerStats>(hero).unwrap().has_pickaxe);
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    press(&mut app, &[KeyCode::KeyP, KeyCode::ArrowRight]);
    assert_eq!(*app.world().get::<TilePos>(hero).unwrap(), approach);
    let changes: Vec<_> = changed
        .read(app.world().resource::<Messages<TileChanged>>())
        .map(|e| (e.0.floor, e.0.at))
        .collect();
    assert_eq!(changes, [(37, wall)]);
    let after = tile_entities(app.world_mut());
    assert_eq!(after.len() + 1, pre.len());
    assert!(!after.contains_key(&wall));
    assert!(after.iter().all(|(at, id)| pre.get(at) == Some(id)));
    assert!(app.world().get::<Text>(gear).unwrap().is_empty());
    press(&mut app, &[KeyCode::KeyP]);
    assert_eq!(tile_entities(app.world_mut()), after);
    assert_eq!(
        changed
            .read(app.world().resource::<Messages<TileChanged>>())
            .count(),
        0
    );

    for _ in 0..4 {
        step(&mut app, Direction::Right);
    }
    assert_eq!(*app.world().get::<TilePos>(hero).unwrap(), bomb);
    assert!(!tile_entities(app.world_mut()).contains_key(&bomb));
    assert_eq!(app.world().get::<Text>(gear).unwrap().as_str(), "Bomb [B]");
    let earned = *app.world().get::<PlayerStats>(hero).unwrap();
    press(&mut app, &[KeyCode::KeyB, KeyCode::KeyP]);
    assert_eq!(*app.world().get::<PlayerStats>(hero).unwrap(), earned);
    assert_eq!(app.world().get::<Text>(gear).unwrap().as_str(), "Bomb [B]");
    // Only travel is shortened: both item acquisition and use pass through
    // the real keyboard/Game/Render schedules. The donor Wizard must replace
    // only its own old sprite, then disappear once without paying melee gold.
    app.insert_resource(CurrentFloor(47));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(7, 6),
        PlayerStats {
            health: 1004,
            yellow_keys: 3,
            ..earned
        },
    ));
    app.update();
    step(&mut app, Direction::Up); // pay the gate
    let mut before = tile_entities(app.world_mut());
    let anchor = TilePos::new(7, 9);
    let pin = TilePos::new(7, 10);
    let old = before.remove(&anchor).unwrap();
    let mut shifted = app
        .world()
        .resource::<Messages<TileChanged>>()
        .get_cursor_current();
    step(&mut app, Direction::Up);
    let redraws: Vec<_> = shifted
        .read(app.world().resource::<Messages<TileChanged>>())
        .map(|e| e.0.at)
        .collect();
    assert_eq!(redraws, [anchor, pin]);
    let mut after = tile_entities(app.world_mut());
    let moved = after.remove(&pin).unwrap();
    assert_ne!(moved, old);
    assert_eq!(before, after);
    assert!(app.world().get::<SpriteAnimation>(moved).is_some());
    step(&mut app, Direction::Up);
    let pinned = *app.world().get::<PlayerStats>(hero).unwrap();

    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(StoryBeat::WizardHint));
    app.update();
    app.world_mut().write_message(TurnIntent::UseBomb);
    press(&mut app, &[KeyCode::KeyB]);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&pinned));
    assert_eq!(tile_entities(app.world_mut()).get(&pin), Some(&moved));
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    let mut spent = app
        .world()
        .resource::<Messages<TileChanged>>()
        .get_cursor_current();
    press(&mut app, &[KeyCode::KeyB, KeyCode::ArrowUp]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&anchor));
    assert_eq!(
        *app.world().get::<PlayerStats>(hero).unwrap(),
        PlayerStats {
            has_bomb: false,
            ..pinned
        }
    );
    assert!(app.world().get::<Text>(gear).unwrap().is_empty());
    assert_eq!(tile_entities(app.world_mut()), before);
    assert_eq!(
        spent
            .read(app.world().resource::<Messages<TileChanged>>())
            .map(|e| e.0.at)
            .collect::<Vec<_>>(),
        [pin]
    );
    press(&mut app, &[KeyCode::KeyB]);
    assert_eq!(
        spent
            .read(app.world().resource::<Messages<TileChanged>>())
            .count(),
        0
    );
}
