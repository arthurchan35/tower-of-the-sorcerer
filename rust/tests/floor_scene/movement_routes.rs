use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, story::StoryBeat::MovementHint},
    render::hud::DialogueLabel,
};

#[test]
fn guide_and_guards_are_distinct_animated_sprites_and_only_the_guide_leaves() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(36));
    app.world_mut().entity_mut(hero).insert(TilePos::new(1, 10));
    app.update();
    let before = tile_entities(app.world_mut());
    let guide = TilePos::new(0, 10);
    let orc = TilePos::new(6, 10);
    let sprite = |id| app.world().get::<Sprite>(id).unwrap();
    assert_eq!(
        sprite(before[&guide]).texture_atlas.as_ref().unwrap().index,
        0
    );
    assert_eq!(
        sprite(before[&orc]).texture_atlas.as_ref().unwrap().index,
        2
    );
    for pos in [guide, orc, [5, 6].into(), [5, 4].into(), [10, 6].into()] {
        assert!(app.world().get::<SpriteAnimation>(before[&pos]).is_some());
    }
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    let send = |app: &mut App, intent| {
        app.world_mut().write_message(intent);
        app.update();
        app.update();
    };
    send(&mut app, TurnIntent::Move(Direction::Left));
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(MovementHint)
    );
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .0
            .contains("Four artifacts")
    );
    assert_eq!(tile_entities(app.world_mut()), before);
    send(&mut app, TurnIntent::Confirm);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[1, 10].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&guide));
    assert_eq!(after.len() + 1, before.len());
    assert!(after.iter().all(|(pos, id)| before[pos] == *id));
}

#[test]
fn a_confirmed_earthquake_hint_dismisses_only_the_guide_and_leaves_the_bomb_visible() {
    use tower_of_the_sorcerer::game::story::StoryBeat::EarthquakeHint;
    use tower_of_the_sorcerer::render::sprite_catalog::SpriteCatalog;

    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(37));
    app.world_mut().entity_mut(hero).insert(TilePos::new(1, 0));
    app.update();
    let before = tile_entities(app.world_mut());
    let guide = TilePos::new(0, 0);
    let bomb = TilePos::new(4, 6);
    let bomb_sprite = app.world().get::<Sprite>(before[&bomb]).unwrap();
    assert_eq!(
        bomb_sprite.image,
        app.world()
            .resource::<SpriteCatalog>()
            .make_sprite("bomb", 64.0)
            .unwrap()
            .image
    );
    assert!(app.world().get::<SpriteAnimation>(before[&guide]).is_some());
    assert_eq!(before.len(), 91); // 94 rows minus duplicate walls and the player marker
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let send = |app: &mut App, intent| {
        app.world_mut().write_message(intent);
        app.update();
        app.update();
    };
    send(&mut app, TurnIntent::Move(Direction::Left));
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(EarthquakeHint)
    );
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .0
            .contains("Earthquake")
    );
    assert_eq!(tile_entities(app.world_mut()), before);
    send(&mut app, TurnIntent::Confirm);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    let after = tile_entities(app.world_mut());
    assert_eq!(after.len() + 1, before.len());
    assert!(!after.contains_key(&guide));
    assert!(after.iter().all(|(at, entity)| before[at] == *entity));
}
