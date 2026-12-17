//! Actual keyboard scheduling, per-cell reconciliation and equipment HUD.
use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, TileChanged, story::StoryBeat},
    render::{TILE_PX, sprite_catalog::SpriteCatalog},
};

fn step(app: &mut App, dir: Direction) {
    app.world_mut().write_message(TurnIntent::Move(dir));
    app.update();
}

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

fn armed_at(mut app: App, floor: i32, approach: TilePos) -> (App, Entity, Entity) {
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    // An actual Octopus victory and center pickup supply the tool. Only skip
    // the travel here: the rule tests replay the full F37 and F48 journeys.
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
    step(&mut app, Direction::Up);
    step(&mut app, Direction::Up);
    assert_eq!(
        app.world().get::<Text>(gear).unwrap().as_str(),
        "Pickaxe [P]"
    );
    if floor == 48 {
        original_upper_corridor(&mut app, true);
    }
    app.insert_resource(CurrentFloor(floor));
    app.world_mut().entity_mut(hero).insert(approach);
    app.update();
    (app, hero, gear)
}

#[test]
fn pressing_p_at_the_north_entrance_redraws_only_that_wall_then_collects_a_real_red_key() {
    let approach = TilePos::new(6, 10);
    let wall = TilePos::new(6, 9);
    let (mut app, hero, gear) = armed_at(game(), 37, approach);
    let mut expected = tile_entities(app.world_mut());
    expected.remove(&wall).unwrap();
    let mut changes = app
        .world()
        .resource::<Messages<TileChanged>>()
        .get_cursor_current();
    press(&mut app, &[KeyCode::KeyP, KeyCode::ArrowDown]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&approach));
    assert_eq!(
        changes
            .read(app.world().resource::<Messages<TileChanged>>())
            .map(|c| (c.0.floor, c.0.at))
            .collect::<Vec<_>>(),
        [(37, wall)]
    );
    assert_eq!(tile_entities(app.world_mut()), expected);
    assert!(app.world().get::<Text>(gear).unwrap().is_empty());
    for _ in 0..4 {
        step(&mut app, Direction::Down);
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().red_keys, 1);
    for y in 6..=8 {
        expected.remove(&TilePos::new(6, y)).unwrap();
    }
    assert_eq!(
        tile_entities(app.world_mut()),
        expected,
        "the original NW wall and Bomb still have their original sprites"
    );
}

#[test]
fn earned_pickaxe_and_bomb_are_modal_exclusive_and_redraw_only_their_own_cells() {
    let approach = TilePos::new(0, 6);
    let wall = TilePos::new(1, 6);
    let bomb = TilePos::new(4, 6);
    let (mut app, hero, gear) = armed_at(late_scene(), 37, approach);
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
    original_upper_corridor(&mut app, false);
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

#[test]
fn the_jade_wall_and_pickup_send_two_distinct_updates_to_the_scene_and_hud() {
    let approach = TilePos::new(10, 1);
    let wall = TilePos::new(9, 1);
    let sword = TilePos::new(7, 1);
    let (mut app, hero, gear) = armed_at(late_scene(), 48, approach);
    let mut tiles = tile_entities(app.world_mut());
    let drawn = app.world().get::<Sprite>(tiles[&sword]).unwrap();
    let atlas = app
        .world()
        .resource::<SpriteCatalog>()
        .make_sprite("iron_sword", TILE_PX)
        .unwrap();
    assert_eq!(
        (&drawn.image, &drawn.texture_atlas, drawn.color),
        (
            &atlas.image,
            &atlas.texture_atlas,
            Color::srgb(0.40, 0.88, 0.62)
        )
    );
    let mut cursor = app
        .world()
        .resource::<Messages<TileChanged>>()
        .get_cursor_current();
    let mut changes = |app: &App| {
        cursor
            .read(app.world().resource::<Messages<TileChanged>>())
            .map(|c| (c.0.floor, c.0.at))
            .collect::<Vec<_>>()
    };
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    press(&mut app, &[KeyCode::KeyP, KeyCode::ArrowLeft]);
    assert_eq!(changes(&app), [(48, wall)]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&approach));
    assert_eq!(
        *app.world().get::<PlayerStats>(hero).unwrap(),
        PlayerStats {
            has_pickaxe: false,
            ..stats
        }
    );
    tiles.remove(&wall).unwrap();
    assert_eq!(tile_entities(app.world_mut()), tiles);
    assert!(app.world().get::<Text>(gear).unwrap().is_empty());

    press(&mut app, &[KeyCode::KeyP]);
    assert!(changes(&app).is_empty());
    for _ in 0..2 {
        step(&mut app, Direction::Left);
    }
    assert!(changes(&app).is_empty());
    step(&mut app, Direction::Left);
    assert_eq!(changes(&app), [(48, sword)]);
    tiles.remove(&sword).unwrap();
    assert_eq!(tile_entities(app.world_mut()), tiles);
    assert_eq!(
        app.world().get::<PlayerStats>(hero).unwrap().attack,
        stats.attack + 50
    );
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Jade Sword")
    );
}
