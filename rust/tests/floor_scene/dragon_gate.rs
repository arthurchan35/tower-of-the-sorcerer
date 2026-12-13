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

#[test]
fn the_live_dragon_and_gate_stay_put_until_the_same_finish_reveals_all_four_ground_items() {
    use tower_of_the_sorcerer::render::TILE_PX;
    for col in 4..=6 {
        let mut app = game_with_melee(true);
        let hero = singleton::<With<Player>>(app.world_mut());
        app.insert_resource(CurrentFloor(35));
        app.world_mut().entity_mut(hero).insert((
            TilePos::new(col, 3),
            PlayerStats {
                health: 3241,
                attack: 501,
                defense: 432,
                has_dragon_dagger: true,
                ..default()
            },
        ));
        app.update();
        let before = tile_entities(app.world_mut());
        let center = TilePos::new(5, 5);
        let actor = before[&center];
        let landing = TilePos::new(col, 4);
        walk_up(&mut app);
        for beat in 0..=5 {
            let hero_hit = beat % 2 == 1;
            let w = app.world_mut();
            assert_eq!(tile_entities(w), before);
            assert_eq!(
                w.get::<Sprite>(actor).unwrap().custom_size,
                Some(Vec2::splat(3. * TILE_PX))
            );
            assert_eq!(
                w.get::<Transform>(actor).unwrap().translation.truncate(),
                tile_to_world(center).truncate()
            );
            assert_eq!(
                w.get::<Transform>(hero).unwrap().translation,
                tile_to_world(landing).with_z(1.)
            );
            assert_eq!(
                w.get::<Visibility>(hero) != Some(&Visibility::Hidden),
                hero_hit
            );
            assert_eq!(
                w.get::<Visibility>(actor) == Some(&Visibility::Hidden),
                hero_hit
            );
            assert_eq!(frame(&mut app), None);
            let ms = match beat {
                0 => 240,
                5 => 300,
                _ => 160,
            };
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                ms,
            )));
            app.update();
        }
        assert_eq!(frame(&mut app), Some(3));
        let after = tile_entities(app.world_mut());
        assert!(!after.contains_key(&SEAL));
        assert_ne!(after[&center], actor);
        for pos in [[4, 6], [5, 6], [6, 6]] {
            assert!(!before.contains_key(&pos.into()) && after.contains_key(&pos.into()));
        }
        assert!(
            before
                .iter()
                .all(|(p, id)| *p == center || *p == SEAL || after.get(p) == Some(id))
        );
        app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
            84,
        )));
        if col == 4 {
            app.insert_resource(CurrentFloor(35));
        } // same-floor cut during the opening frame
        for expected in [Some(7), Some(11), Some(15), None, None] {
            app.update();
            assert_eq!(frame(&mut app), if col == 4 { None } else { expected });
        }
    }
}
