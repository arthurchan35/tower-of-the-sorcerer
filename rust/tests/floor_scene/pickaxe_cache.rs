//! Actual keyboard scheduling, per-cell reconciliation and equipment HUD.
use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, TileChanged, story::StoryBeat},
    render::{TILE_PX, sprite_catalog::SpriteCatalog},
};

#[test]
fn p_is_modal_exclusive_and_refreshes_only_the_wall_before_the_separate_bomb_pickup() {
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
    assert_eq!(app.world().get::<Text>(gear).unwrap().as_str(), "Bomb");
    let earned = *app.world().get::<PlayerStats>(hero).unwrap();
    press(&mut app, &[KeyCode::KeyB, KeyCode::KeyP]);
    assert_eq!(*app.world().get::<PlayerStats>(hero).unwrap(), earned);
    assert_eq!(app.world().get::<Text>(gear).unwrap().as_str(), "Bomb");
}
