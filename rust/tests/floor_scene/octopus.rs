//! A hit on the southern arm must change the center sprite, not only the hero's tile.
use super::*;
use tower_of_the_sorcerer::{
    game::PlayerStats,
    render::{TILE_PX, sprite_catalog::SpriteCatalog},
};

#[test]
fn one_animated_octopus_reveals_a_single_center_pickaxe_before_the_hud_claims_it() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    app.insert_resource(CurrentFloor(15));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 4),
        PlayerStats {
            health: 810,
            attack: 84,
            defense: 135,
            ..default()
        },
    ));
    app.update();
    let step = |app: &mut App| {
        app.world_mut()
            .write_message(TurnIntent::Move(Direction::Up));
        app.update();
    };
    let center = TilePos::new(5, 6);
    let seal = TilePos::new(5, 8);
    let pre = tile_entities(app.world_mut());
    let boss = pre[&center];
    let art = |app: &App, entity, key, size| {
        let s = app.world().get::<Sprite>(entity).unwrap();
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, size)
            .unwrap();
        assert_eq!(
            (&s.image, &s.texture_atlas, s.custom_size),
            (
                &expected.image,
                &expected.texture_atlas,
                Some(Vec2::splat(size))
            )
        );
    };
    art(&app, boss, "giant_octopus", 3. * TILE_PX);
    assert!(app.world().get::<SpriteAnimation>(boss).is_some());
    assert!((4..=6).all(|x| {
        (5..=7).all(|y| TilePos::new(x, y) == center || !pre.contains_key(&TilePos::new(x, y)))
    }));
    step(&mut app);
    assert_eq!(tile_entities(app.world_mut()), pre);
    app.world_mut().get_mut::<PlayerStats>(hero).unwrap().health = 811;
    step(&mut app);
    let exposed = tile_entities(app.world_mut());
    assert!(pre.contains_key(&seal) && !exposed.contains_key(&seal));
    assert_ne!(exposed[&center], boss);
    art(&app, exposed[&center], "pickaxe", TILE_PX);
    assert!(
        app.world()
            .get::<SpriteAnimation>(exposed[&center])
            .is_none()
    );
    assert!(!app.world().get::<Text>(gear).unwrap().contains("Pickaxe"));
    assert!(
        exposed
            .iter()
            .all(|(p, id)| *p == center || pre.get(p) == Some(id))
    );
    step(&mut app);
    let collected = tile_entities(app.world_mut());
    assert_eq!(collected.len() + 1, exposed.len());
    assert!(!collected.contains_key(&center));
    assert!(collected.iter().all(|(p, id)| exposed.get(p) == Some(id)));
    assert_eq!(
        app.world().get::<Text>(gear).unwrap().as_str(),
        "Pickaxe [P]"
    );
}
