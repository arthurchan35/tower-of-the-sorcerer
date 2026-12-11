use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, story::StoryBeat::MovementHint},
    render::hud::DialogueLabel,
};

#[test]
fn opening_hint_and_dialogue_use_glyphs_in_the_stock_font() {
    use tower_of_the_sorcerer::game::story::StoryBeat;

    let mut app = game();
    let label = singleton::<With<StatusLabel>>(app.world_mut());
    assert_eq!(
        app.world().get::<Text>(label).unwrap().0,
        "Floor 1 - find the stairs."
    );
    for beat in [
        StoryBeat::KnightCharge,
        StoryBeat::ClockHint,
        StoryBeat::DragonFarewell,
    ] {
        assert!(
            beat.dialogue()
                .bytes()
                .all(|b| b == b'\n' || (b' '..=b'~').contains(&b)),
            "unsupported glyph in {beat:?}"
        );
    }
}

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

#[test]
fn f38_gilded_shield_and_pressure_wall_update_without_rebuilding_the_floor() {
    use tower_of_the_sorcerer::game::{Direction::*, Shield};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(38));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(1, 1),
        PlayerStats {
            attack: 130,
            defense: 141,
            ..Default::default()
        },
    ));
    app.update();
    let pos = TilePos::new;
    let initial = tile_entities(app.world_mut());
    assert!(!initial.contains_key(&pos(1, 5)) && !initial.contains_key(&pos(1, 6)));
    for at in [pos(0, 1), pos(2, 1), pos(6, 0)] {
        assert!(app.world().get::<SpriteAnimation>(initial[&at]).is_some());
    }
    let shield = app.world().get::<Sprite>(initial[&pos(1, 4)]).unwrap();
    assert!(shield.texture_atlas.is_some());
    assert_eq!(shield.color, Color::srgb(1., 0.77, 0.34));
    let turn = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    turn(&mut app, Left);
    let first = tile_entities(app.world_mut());
    assert!(!first.contains_key(&pos(0, 1)));
    assert_eq!(first[&pos(1, 2)], initial[&pos(1, 2)]);
    for dir in [Right, Right, Left, Up, Up, Up] {
        turn(&mut app, dir);
    }
    assert!(!tile_entities(app.world_mut()).contains_key(&pos(1, 4)));
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (stats.shield, stats.defense),
        (Some(Shield::KnightShield), 181)
    );
    let hud = singleton::<With<EquipmentLabel>>(app.world_mut());
    assert!(
        app.world()
            .get::<Text>(hud)
            .unwrap()
            .0
            .contains("Knight Shield")
    );
    let before = tile_entities(app.world_mut());
    turn(&mut app, Up);
    let mut after = tile_entities(app.world_mut());
    assert!(after.remove(&pos(1, 6)).is_some());
    assert_eq!(after, before, "only the generated wall gains a sprite");
    turn(&mut app, Up);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&pos(1, 5)));
}

#[test]
fn clock_guide_leaves_without_replacing_the_clock_or_merchant_art() {
    use tower_of_the_sorcerer::{
        game::story::StoryBeat::ClockHint, render::sprite_catalog::SpriteCatalog,
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(39));
    app.world_mut().entity_mut(hero).insert(TilePos::new(1, 0));
    app.update();
    let before = tile_entities(app.world_mut());
    assert_eq!(before.len(), 57); // 58 unique rows including the landing
    let guide = TilePos::new(0, 0);
    for (at, key) in [
        (guide, "movement_guide"),
        ([8, 9].into(), "key_merchant"),
        ([5, 1].into(), "wall"),
        ([1, 3].into(), "door_blue"),
        ([3, 7].into(), "door_yellow"),
        ([9, 3].into(), "door_yellow"),
    ] {
        let sprite = app.world().get::<Sprite>(before[&at]).unwrap();
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, 64.)
            .unwrap();
        assert_eq!(sprite.image, expected.image, "{at:?}");
    }
    let send = |app: &mut App, intent| {
        app.world_mut().write_message(intent);
        app.update();
        app.update();
    };
    send(&mut app, TurnIntent::Move(Direction::Left));
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(ClockHint)
    );
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .0
            .contains("three o'clock")
    );
    send(&mut app, TurnIntent::Confirm);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    let mut expected = before;
    expected.remove(&guide);
    assert_eq!(
        tile_entities(app.world_mut()),
        expected,
        "only the guide disappears"
    );
}
