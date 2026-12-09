use super::*;
use tower_of_the_sorcerer::game::PlayerStats;

#[test]
fn eight_animated_guards_reconcile_five_real_pickup_sprites_at_once() {
    use Direction::{Down, Left, Right, Up};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(34));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(2, 5),
        PlayerStats {
            health: 1530,
            attack: 130,
            defense: 141,
            yellow_keys: 8,
            ..Default::default()
        },
    ));
    app.update();
    let rewards = [[1, 5], [0, 4], [2, 4], [0, 6], [2, 6]].map(TilePos::from);
    let initial = tile_entities(app.world_mut());
    assert!(rewards[1..].iter().all(|p| !initial.contains_key(p)));
    for x in [4, 6, 8, 10] {
        for y in [3, 7] {
            let guard = initial[&TilePos::new(x, y)];
            assert!(app.world().get::<SpriteAnimation>(guard).is_some());
        }
    }
    let step = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    for x in [4, 6, 8, 10] {
        for dir in [Right, Right, Up, Up, Down, Down, Down] {
            step(&mut app, dir);
        }
        let before = tile_entities(app.world_mut());
        assert_eq!(initial[&rewards[0]], before[&rewards[0]]);
        assert!(rewards[1..].iter().all(|p| !before.contains_key(p)));
        step(&mut app, Down);
        if x == 10 {
            let after = tile_entities(app.world_mut());
            assert!(rewards.iter().all(|p| after.contains_key(p)));
            assert_ne!(before[&rewards[0]], after[&rewards[0]]);
            assert!(
                before
                    .iter()
                    .filter(|(p, _)| **p != rewards[0] && **p != TilePos::new(10, 3))
                    .all(|(p, id)| after.get(p) == Some(id)),
                "unaffected scenery was rebuilt"
            );
        }
        for dir in [Up, Up] {
            step(&mut app, dir);
        }
    }
    let p = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (p.health, p.gold, p.yellow_keys, p.red_keys),
        (202, 214, 0, 0)
    );
    for _ in 0..9 {
        step(&mut app, Left);
    }
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&rewards[0]));
    assert!(rewards[1..].iter().all(|p| after.contains_key(p)));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().red_keys, 1);
}
