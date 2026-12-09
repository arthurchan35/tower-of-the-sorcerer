use super::*;
use tower_of_the_sorcerer::game::{PlayerStats, Weapon};

#[test]
fn both_doors_appear_and_disappear_together_without_replacing_unaffected_sprites() {
    use Direction::{Down, Left, Right, Up};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    let doors = [TilePos::new(9, 7), TilePos::new(9, 3)];
    app.insert_resource(CurrentFloor(33));
    app.world_mut().entity_mut(hero).insert((
        doors[0],
        PlayerStats {
            health: 2294,
            attack: 84,
            defense: 135,
            gold: 821,
            ..Default::default()
        },
    ));
    app.update();
    let before = tile_entities(app.world_mut());
    for x in [8, 10] {
        for (y, frames) in [(6, [4, 5]), (4, [8, 9])] {
            let guard = before[&TilePos::new(x, y)];
            assert_eq!(
                app.world()
                    .get::<SpriteAnimation>(guard)
                    .unwrap()
                    .frame_indices,
                frames
            );
        }
    }
    let turn = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    for dir in [Down, Left] {
        app.world_mut().write_message(TurnIntent::Move(dir));
    }
    app.update();
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(9, 6)));
    let closed = tile_entities(app.world_mut());
    assert_eq!(closed.len(), before.len() + 2);
    for door in doors {
        assert!(!before.contains_key(&door) && closed.contains_key(&door));
    }
    assert!(before.iter().all(|(at, id)| closed.get(at) == Some(id)));
    for dir in [
        Up, Left, Right, Right, Left, Down, Down, Down, Left, Right, Down,
    ] {
        turn(&mut app, dir);
    }
    let partial = tile_entities(app.world_mut());
    assert_eq!(partial.len() + 3, closed.len());
    for door in doors {
        assert_eq!(partial[&door], closed[&door]);
    }
    turn(&mut app, Right);
    let open = tile_entities(app.world_mut());
    assert_eq!(open.len() + 3, partial.len());
    assert!(open.iter().all(|(at, id)| partial.get(at) == Some(id)));
    for door in doors {
        assert!(!open.contains_key(&door));
    }
    for dir in [Left, Down, Down, Down] {
        turn(&mut app, dir);
    }
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (stats.health, stats.attack, stats.gold, stats.weapon),
        (504, 124, 981, Some(Weapon::KnightSword))
    );
    assert!(
        app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Knight Sword")
    );
    assert!(!tile_entities(app.world_mut()).contains_key(&TilePos::new(9, 1)));
}
