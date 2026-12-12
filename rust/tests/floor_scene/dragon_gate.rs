use super::*;
use bevy::time::TimeUpdateStrategy;
use tower_of_the_sorcerer::game::PlayerStats;

const SEAL: TilePos = TilePos { col: 5, row: 8 };

fn approach(funded: bool) -> (App, Entity) {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let stats = if funded {
        PlayerStats {
            attack: 400,
            defense: 600,
            ..default()
        }
    } else {
        PlayerStats::default()
    };
    app.insert_resource(CurrentFloor(35));
    app.world_mut()
        .entity_mut(hero)
        .insert((TilePos::new(5, 3), stats));
    app.update(); // The real scene cut precedes contact.
    assert!(tile_entities(app.world_mut()).contains_key(&SEAL));
    (app, hero)
}

fn walk_up(app: &mut App) {
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
}

fn frame(app: &mut App) -> Option<usize> {
    // Look at what the renderer actually submitted, not its timer.
    let w = app.world_mut();
    let mut q = w.query_filtered::<(&Transform, &Sprite), (Without<TileSprite>, Without<Player>)>();
    let mut sprites = q
        .iter(w)
        .filter(|(tf, _)| tf.translation == tile_to_world(SEAL));
    let index = sprites
        .next()
        .map(|(_, sprite)| sprite.texture_atlas.as_ref().unwrap().index);
    assert!(sprites.next().is_none(), "duplicate gate afterimage");
    index
}

#[test]
fn dragon_gate_plays_once_while_ground_items_and_the_next_turn_are_already_live() {
    let (mut app, hero) = approach(true);
    let walls = tile_entities(app.world_mut());
    walk_up(&mut app);
    let tiles = tile_entities(app.world_mut());
    assert!(!tiles.contains_key(&SEAL));
    assert!(tiles.contains_key(&[5, 5].into())); // Freeze Charm, not a second combat.
    for xy in [[4, 8], [6, 8]] {
        assert_eq!(tiles[&xy.into()], walls[&xy.into()]);
    }
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 4].into()));
    assert_eq!(frame(&mut app), Some(3));
    app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
        84,
    )));
    walk_up(&mut app); // Do not wait for the gate to finish before collecting.
    assert!(
        app.world()
            .get::<PlayerStats>(hero)
            .unwrap()
            .has_freeze_charm
    );
    assert_eq!(frame(&mut app), Some(7));
    for expected in [Some(11), Some(15), None, None] {
        app.update();
        assert_eq!(frame(&mut app), expected);
    }
}

#[test]
fn refused_dragon_and_full_scene_cuts_never_project_a_gate_over_the_board() {
    let (mut app, hero) = approach(false);
    let tiles = tile_entities(app.world_mut());
    walk_up(&mut app);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 3].into()));
    assert_eq!(tile_entities(app.world_mut()), tiles);
    assert_eq!(frame(&mut app), None);

    let (mut stalled, _) = approach(true);
    walk_up(&mut stalled);
    stalled.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(2)));
    stalled.update();
    assert_eq!(
        frame(&mut stalled),
        None,
        "do not stretch the clip across a stall"
    );

    for target in [35, 34] {
        let (mut app, _) = approach(true);
        walk_up(&mut app);
        assert_eq!(frame(&mut app), Some(3));
        app.insert_resource(CurrentFloor(target)); // Same invalidation used by successful F9.
        app.update();
        assert_eq!(frame(&mut app), None);
        app.insert_resource(CurrentFloor(35));
        app.update();
        assert_eq!(frame(&mut app), None);
    }
    let (mut app, hero) = approach(true);
    walk_up(&mut app);
    let w = app.world_mut();
    // Fast buffered ordinary movement reaches the now-empty gate in one update.
    for _ in 0..4 {
        w.write_message(TurnIntent::Move(Direction::Up));
    }
    app.update();
    assert_eq!(app.world().get::<TilePos>(hero), Some(&SEAL));
    assert_eq!(frame(&mut app), None);
}
