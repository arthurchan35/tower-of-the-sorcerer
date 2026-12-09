use super::*;
use tower_of_the_sorcerer::game::PlayerStats;

#[test]
fn six_cell_doors_reconcile_together_and_only_one_large_dragon_is_drawn() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(2));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 10),
        PlayerStats {
            health: 1524,
            attack: 130,
            defense: 141,
            ..Default::default()
        },
    ));
    app.update();
    let step = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    let fixed = tile_entities(app.world_mut());
    let doors: Vec<_> = [4, 8]
        .into_iter()
        .flat_map(|x| [0, 3, 6].map(move |y| TilePos::new(x, y)))
        .collect();
    assert!(doors.iter().all(|s| fixed.contains_key(s)));
    let guards = [TilePos::new(5, 9), TilePos::new(7, 9)];
    assert!(
        guards
            .iter()
            .all(|s| app.world().get::<SpriteAnimation>(fixed[s]).is_some())
    );
    step(&mut app, Direction::Down);
    let first = tile_entities(app.world_mut());
    assert!(doors.iter().all(|s| fixed[s] == first[s]));
    step(&mut app, Direction::Right);
    step(&mut app, Direction::Right);
    let cleared = tile_entities(app.world_mut());
    assert!(
        doors
            .iter()
            .chain(&guards)
            .all(|s| !cleared.contains_key(s))
    );
    assert!(cleared.iter().all(|(s, id)| fixed.get(s) == Some(id)));
    app.insert_resource(CurrentFloor(35));
    app.update();
    let tiles = tile_entities(app.world_mut());
    for x in 4..=6 {
        for y in 4..=6 {
            let p = TilePos::new(x, y);
            if (x, y) == (5, 5) {
                let dragon = tiles[&p];
                assert!(app.world().get::<SpriteAnimation>(dragon).is_some());
                assert_eq!(
                    app.world().get::<Sprite>(dragon).unwrap().custom_size,
                    Some(Vec2::splat(3. * tower_of_the_sorcerer::render::TILE_PX))
                );
            } else {
                assert!(
                    !tiles.contains_key(&p),
                    "no duplicate Dragon or exposed loot at {p:?}"
                );
            }
        }
    }
}
