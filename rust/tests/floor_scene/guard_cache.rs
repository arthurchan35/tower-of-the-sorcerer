use super::*;
use tower_of_the_sorcerer::game::PlayerStats;

#[test]
fn only_the_live_apprentice_guards_on_f8_and_f17_wear_the_two_frame_armor() {
    use std::{collections::HashSet, path::Path};
    use tower_of_the_sorcerer::render::{TILE_PX, sprite_catalog::SpriteCatalog};

    let mut app = game();
    for (floor, expected) in [
        (8, &[[8, 6], [10, 6]][..]),
        (17, &[[0, 3], [2, 3], [0, 6], [2, 6]][..]),
    ] {
        app.insert_resource(CurrentFloor(floor));
        app.update();
        let tiles = tile_entities(app.world_mut());
        let w = app.world();
        let source = w
            .resource::<SpriteCatalog>()
            .make_sprite("apprentice_guard", TILE_PX)
            .unwrap();
        assert_eq!(
            source.image.path().unwrap().path(),
            Path::new("sprites/Apprentice-Guard.png")
        );

        let mut drawn = HashSet::new();
        for (at, entity) in tiles {
            let sprite = w.get::<Sprite>(entity).unwrap();
            if sprite.image != source.image {
                continue;
            }
            let atlas = sprite.texture_atlas.as_ref().unwrap();
            let animation = w.get::<SpriteAnimation>(entity).unwrap();
            assert_eq!(atlas.layout, source.texture_atlas.as_ref().unwrap().layout);
            assert!(animation.frame_indices.contains(&atlas.index));
            assert_eq!(animation.frame_indices, [0, 1]);
            assert_eq!(animation.seconds_per_frame, 0.5);
            assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE_PX)));
            assert_eq!(
                w.get::<Transform>(entity).unwrap().translation,
                tile_to_world(at)
            );
            drawn.insert(at);
        }
        assert_eq!(drawn, expected.iter().copied().map(TilePos::from).collect());
    }
}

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
