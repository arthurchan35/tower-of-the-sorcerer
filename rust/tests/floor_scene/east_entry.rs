//! Physical key mapping, visible source sprites and scheduled tile updates.
//! Real linked stairs and checkpoint history are covered by the rule replay.
use super::*;
use tower_of_the_sorcerer::game::{PlayerStats, StatusMessage};
use tower_of_the_sorcerer::render::sprite_catalog::SpriteCatalog;

fn press(app: &mut App, key: KeyCode) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    keys.press(key);
    app.update();
}

#[test]
fn entry_cast_animated_guards_and_separate_potions_are_visible_with_ordinary_keys() {
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, KeyW};
    let mut app = late_scene();
    original_upper_corridor(&mut app, true);
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(48));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(10, 1),
        PlayerStats {
            health: 554,
            attack: 148,
            defense: 205,
            blue_keys: 1,
            ..default()
        },
    ));
    app.update();
    let mut drawn = tile_entities(app.world_mut());
    assert_eq!(drawn.len(), 72);
    assert!(!drawn.contains_key(&[9, 7].into()) && !drawn.contains_key(&[10, 7].into()));
    for (at, key) in [
        ([9, 4], "apprentice_mage"),
        ([6, 6], "high_mage"),
        ([6, 8], "high_mage"),
        ([8, 6], "high_mage"),
        ([8, 8], "high_mage"),
        ([7, 3], "door_magic"),
        ([4, 9], "door_blue"),
        ([10, 9], "door_blue"),
        ([8, 10], "small_potion"),
        ([7, 10], "small_potion"),
        ([6, 10], "small_potion"),
    ] {
        let sprite = app.world().get::<Sprite>(drawn[&at.into()]).unwrap();
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, 64.)
            .unwrap();
        assert_eq!(
            (&sprite.image, &sprite.texture_atlas),
            (&expected.image, &expected.texture_atlas)
        );
    }
    for _ in 0..3 {
        press(&mut app, KeyW);
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 454);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("-100 HP")
    );
    assert!(
        app.world()
            .get::<SpriteAnimation>(drawn[&[9, 4].into()])
            .is_some()
    );
    for _ in 0..3 {
        press(&mut app, KeyW);
    }
    press(&mut app, ArrowLeft);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[9, 7].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 454);
    assert_eq!(tile_entities(app.world_mut()), drawn);
    press(&mut app, ArrowRight);
    press(&mut app, KeyW);
    press(&mut app, KeyW);
    assert!(drawn.remove(&[10, 9].into()).is_some());
    assert_eq!(tile_entities(app.world_mut()), drawn);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().blue_keys, 0);
    press(&mut app, KeyW);
    press(&mut app, ArrowLeft);
    for (x, hp) in [(8, 654), (7, 854), (6, 1054)] {
        press(&mut app, ArrowLeft);
        assert!(drawn.remove(&[x, 10].into()).is_some());
        assert_eq!(tile_entities(app.world_mut()), drawn);
        assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, hp);
    }
    press(&mut app, ArrowLeft);
    press(&mut app, ArrowLeft);
    press(&mut app, ArrowDown);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[4, 10].into()));
    assert_eq!(tile_entities(app.world_mut()), drawn);
    for _ in 0..6 {
        press(&mut app, ArrowRight);
    }
    for _ in 0..3 {
        press(&mut app, ArrowDown);
    }
    for _ in 0..4 {
        press(&mut app, ArrowLeft);
    }
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[6, 7].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 527);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("-527 HP")
    );
    press(&mut app, ArrowLeft);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("275 more HP")
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[6, 7].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 527);
    assert_eq!(tile_entities(app.world_mut()), drawn);
}

#[test]
fn warded_yellow_door_disappears_before_the_player_steps_through_it() {
    use KeyCode::ArrowDown;
    let mut app = late_scene();
    original_upper_corridor(&mut app, true);
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(48));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(3, 6),
        PlayerStats {
            health: 1727,
            attack: 148,
            defense: 205,
            yellow_keys: 1,
            ..default()
        },
    ));
    app.update();
    let mut drawn = tile_entities(app.world_mut());
    assert!(
        app.world()
            .get::<SpriteAnimation>(drawn[&[2, 6].into()])
            .is_some()
    );
    assert!(
        app.world()
            .get::<SpriteAnimation>(drawn[&[3, 4].into()])
            .is_some()
    );

    press(&mut app, ArrowDown);
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((stats.health, stats.yellow_keys), (1727, 0));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[3, 6].into()));
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("Opened Yellow door")
    );
    assert!(drawn.remove(&[3, 5].into()).is_some());
    assert_eq!(tile_entities(app.world_mut()), drawn);

    press(&mut app, ArrowDown);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[3, 5].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 1627);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("-100 HP")
    );
    assert_eq!(tile_entities(app.world_mut()), drawn);

    press(&mut app, ArrowDown);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[3, 4].into()));
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((stats.health, stats.gold), (802, 80));
    assert!(drawn.remove(&[3, 4].into()).is_some());
    assert_eq!(tile_entities(app.world_mut()), drawn);
}

#[test]
fn ordinary_bat_and_apprentice_sprites_clear_only_on_victory_and_stair_stays_visible() {
    use KeyCode::ArrowDown;
    let mut app = late_scene();
    original_upper_corridor(&mut app, true);
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(48));
    // Scene fixture: the rule replay separately proves how to reach the ledge.
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(0, 5),
        PlayerStats {
            health: 2000,
            attack: 157,
            defense: 211,
            ..default()
        },
    ));
    app.update();
    let mut drawn = tile_entities(app.world_mut());
    for (at, key) in [([0, 4], "great_bat"), ([0, 2], "apprentice_mage")] {
        let entity = drawn[&at.into()];
        let sprite = app.world().get::<Sprite>(entity).unwrap();
        assert!(app.world().get::<SpriteAnimation>(entity).is_some());
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, 64.)
            .unwrap();
        assert_eq!(
            (&sprite.image, &sprite.texture_atlas),
            (&expected.image, &expected.texture_atlas)
        );
    }
    let stairs = drawn[&[0, 0].into()];
    for (y, hp, gold, msg) in [
        (4, 1642, 50, "Won at (0, 4): -358 HP, +50 gold."),
        (3, 1542, 50, "Wizard magic: -100 HP."),
        (2, 906, 130, "Won at (0, 2): -636 HP, +80 gold."),
        (1, 906, 130, "Moved to (0, 1)."),
    ] {
        press(&mut app, ArrowDown);
        assert_eq!(app.world().resource::<StatusMessage>().0, msg);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&[0, y].into()));
        let stats = app.world().get::<PlayerStats>(hero).unwrap();
        assert_eq!((stats.health, stats.gold), (hp, gold));
        if y == 2 || y == 4 {
            assert!(drawn.remove(&[0, y].into()).is_some());
        }
        assert_eq!(tile_entities(app.world_mut()), drawn);
        assert_eq!(drawn[&[0, 0].into()], stairs);
        assert_eq!(app.world().resource::<CurrentFloor>().0, 48);
    }
}

#[test]
fn both_blue_sprites_clear_on_separate_inputs_and_the_central_ward_still_hits() {
    use KeyCode::{ArrowDown as D, ArrowLeft as L, ArrowRight as R, ArrowUp as U};
    let mut app = late_scene();
    original_upper_corridor(&mut app, true);
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(48));
    // Headless input/scene fixture; the rules replay earns these stats from F1.
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(10, 1),
        PlayerStats {
            health: 1288,
            attack: 157,
            defense: 211,
            blue_keys: 2,
            ..default()
        },
    ));
    app.update();
    let mut drawn = tile_entities(app.world_mut());
    let east = TilePos::new(10, 9);
    let shortcut = TilePos::new(4, 9);
    for _ in 0..8 {
        press(&mut app, U);
    }
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (
            app.world().get::<TilePos>(hero),
            stats.health,
            stats.blue_keys
        ),
        (Some(&east), 1188, 1)
    );
    drawn.remove(&east).unwrap();
    assert_eq!(tile_entities(app.world_mut()), drawn);
    press(&mut app, U);
    for _ in 0..6 {
        press(&mut app, L);
    }
    for x in 6..=8 {
        drawn.remove(&[x, 10].into()).unwrap();
    }
    assert_eq!(tile_entities(app.world_mut()), drawn);

    press(&mut app, D);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("Opened Blue door")
    );
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (
            app.world().get::<TilePos>(hero),
            stats.health,
            stats.blue_keys
        ),
        (Some(&shortcut), 1788, 0)
    );
    drawn.remove(&shortcut).unwrap();
    assert_eq!(tile_entities(app.world_mut()), drawn);
    // This once-paid bypass remains open, but does not turn off the ward.
    for key in [D, U, D, D, R, R] {
        press(&mut app, key);
    }
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[6, 7].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 894);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("-894 HP")
    );
    assert_eq!(tile_entities(app.world_mut()), drawn);
}

#[test]
fn each_f49_guard_seal_redraws_only_on_its_own_second_victory() {
    use KeyCode::{ArrowLeft as L, ArrowRight as R, ArrowUp as U};
    let mut app = late_scene();
    original_upper_corridor(&mut app, true);
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(49));
    // Presentation fixture, not an alternate way to enter the actual campaign.
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(1, 0),
        PlayerStats {
            health: 2000,
            attack: 330,
            defense: 241,
            red_keys: 1,
            ..default()
        },
    ));
    app.update();
    let mut drawn = tile_entities(app.world_mut());
    assert_eq!(drawn.len(), 46); // 48 source rows minus actor marker and invisible later trigger.
    assert!(!drawn.contains_key(&[5, 5].into()));
    for (xy, key) in [
        ([2, 0], "door_red"),
        ([4, 1], "high_mage"),
        ([6, 1], "high_mage"),
        ([5, 2], "door_magic"),
        ([5, 4], "door_magic"),
        ([4, 3], "skeleton_captain"),
        ([6, 3], "skeleton_captain"),
    ] {
        let sprite = app.world().get::<Sprite>(drawn[&xy.into()]).unwrap();
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(key, 64.)
            .unwrap();
        assert_eq!(
            (&sprite.image, &sprite.texture_atlas),
            (&expected.image, &expected.texture_atlas)
        );
    }
    for xy in [[4, 1], [6, 1], [4, 3], [6, 3]] {
        assert!(
            app.world()
                .get::<SpriteAnimation>(drawn[&xy.into()])
                .is_some()
        );
    }
    press(&mut app, R);
    assert!(drawn.remove(&[2, 0].into()).is_some());
    assert_eq!(tile_entities(app.world_mut()), drawn);
    for k in [R, R] {
        press(&mut app, k);
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 1800);
    press(&mut app, U);
    assert!(drawn.remove(&[4, 1].into()).is_some());
    assert_eq!(tile_entities(app.world_mut()), drawn);
    press(&mut app, R);
    press(&mut app, R);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("A guard seal opens.")
    );
    for xy in [[6, 1], [5, 2]] {
        drawn.remove(&xy.into()).unwrap();
    }
    assert_eq!(tile_entities(app.world_mut()), drawn);
    let s = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((s.health, s.gold, s.red_keys), (1600, 180, 0));
    for k in [L, U, U, U] {
        press(&mut app, k);
    }
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 3].into()));
    assert_eq!(
        app.world().resource::<StatusMessage>().0,
        "The magic door is sealed."
    );
    press(&mut app, R);
    drawn.remove(&[6, 3].into()).unwrap();
    assert_eq!(tile_entities(app.world_mut()), drawn);
    for k in [L, L] {
        press(&mut app, k);
    }
    for xy in [[4, 3], [5, 4]] {
        drawn.remove(&xy.into()).unwrap();
    }
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("A guard seal opens.")
    );
    assert_eq!(tile_entities(app.world_mut()), drawn);
    let s = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((s.health, s.gold, s.red_keys), (1222, 420, 0));
    for k in [R, U, U] {
        press(&mut app, k);
    }
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 4].into()));
    assert_eq!(
        app.world().resource::<StatusMessage>().0,
        "Need 357 more HP for the Demon King and a safe return."
    );
    assert_eq!(tile_entities(app.world_mut()), drawn);
}
