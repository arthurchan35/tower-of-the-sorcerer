use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{
        ExecutionCue::{self, *},
        PlayerStats, Stair, StatusMessage,
        save_slot::SaveSlot,
        story::StoryBeat::Execution,
    },
    render::{animation::FarewellSpell, hud::DialogueLabel},
};

#[test]
fn six_confirmations_project_actors_only_while_their_cues_are_live() {
    let mut app = game();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_millis(25),
    ));
    let slot = manual::Slot::new("farewell");
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.insert_resource(CurrentFloor(42));
    let hero = singleton::<With<Player>>(app.world_mut());
    app.world_mut().entity_mut(hero).insert(TilePos::new(4, 0));
    app.update();
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    let send = |app: &mut App, items: &[TurnIntent]| {
        for it in items {
            app.world_mut().write_message(*it);
        }
        app.update();
        app.update();
    };
    send(
        &mut app,
        &[
            TurnIntent::Move(Direction::Up),
            TurnIntent::Move(Direction::Right),
        ],
    );
    let mut king = None;
    for cue in [Flight, Question, Mercy, Sentence, LastPlea, Goodbye] {
        let state = *app.world().resource::<State<AppState>>().get();
        assert_eq!(state, AppState::Dialogue(Execution(cue)));
        let tiles = tile_entities(app.world_mut());
        for (xy, visible) in [
            ([5, 1], cue == Flight),
            ([5, 3], !matches!(cue, Flight | Goodbye)),
            ([5, 5], cue != Flight),
            ([5, 4], matches!(cue, LastPlea | Goodbye)),
            ([5, 2], matches!(cue, LastPlea | Goodbye)),
            ([4, 3], matches!(cue, LastPlea | Goodbye)),
            ([6, 3], matches!(cue, LastPlea | Goodbye)),
        ] {
            assert_eq!(tiles.contains_key(&xy.into()), visible, "{cue:?} {xy:?}");
        }
        if cue != Flight {
            let current = tiles[&TilePos::new(5, 5)];
            assert_eq!(
                *king.get_or_insert(current),
                current,
                "the King should not respawn between speeches"
            );
        }
        for key in [KeyCode::F5, KeyCode::F9] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            send(&mut app, &[TurnIntent::Move(Direction::Right)]);
            assert!(
                app.world()
                    .resource::<StatusMessage>()
                    .0
                    .contains("Finish the current scene")
            );
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
        }
        for intent in [
            TurnIntent::Confirm,
            TurnIntent::Confirm,
            TurnIntent::Move(Direction::Right),
        ] {
            app.world_mut().write_message(intent);
        }
        app.update();
        if matches!(cue, Flight | LastPlea) {
            // The queue changed but State has not. Keep the old dialogue and
            // the old tableau for this update, without a moving actor or spell.
            assert_eq!(*app.world().resource::<State<AppState>>().get(), state);
            assert!(matches!(
                app.world().resource::<NextState<AppState>>(),
                NextState::Pending(AppState::FarewellMotion)
            ));
            assert_eq!(dialogue_visibility(app.world_mut()), Visibility::Visible);
            assert_eq!(spell_marks(app.world_mut()), 0);
            assert_eq!(
                app.world().resource::<StatusMessage>().0,
                "Press Enter to continue."
            );
            if cue == Flight {
                assert_eq!(
                    app.world()
                        .get::<Transform>(tiles[&TilePos::new(5, 1)])
                        .unwrap()
                        .translation,
                    tile_to_world([5, 1].into())
                );
            }
            app.update();
            assert_motion(&mut app, hero, &stats, cue, king);
        } else {
            app.update();
        }
        assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(4, 1)));
        assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    }
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );
    let visible = tile_entities(app.world_mut());
    for at in [
        [4, 1],
        [5, 1],
        [5, 3],
        [5, 5],
        [5, 4],
        [5, 2],
        [4, 3],
        [6, 3],
    ] {
        assert!(!visible.contains_key(&at.into()));
    }
}

fn dialogue_visibility(world: &mut World) -> Visibility {
    let label = singleton::<With<DialogueLabel>>(world);
    *world.get::<Visibility>(label).unwrap()
}

fn spell_marks(world: &mut World) -> usize {
    world
        .query_filtered::<Entity, With<FarewellSpell>>()
        .iter(world)
        .count()
}

fn assert_motion(
    app: &mut App,
    hero: Entity,
    stats: &PlayerStats,
    cue: ExecutionCue,
    king: Option<Entity>,
) {
    let next = if cue == Flight { Question } else { Goodbye };
    let mut intermediate = false;
    let expected_frames = if cue == Flight { 9 } else { 40 }; // 25 ms each; flight samples its endpoint.
    for frame in 0..=expected_frames {
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::FarewellMotion
        );
        assert_eq!(dialogue_visibility(app.world_mut()), Visibility::Hidden);
        let tiles = tile_entities(app.world_mut());
        let marks = spell_marks(app.world_mut());
        if cue == Flight {
            let y = app
                .world()
                .get::<Transform>(tiles[&TilePos::new(5, 1)])
                .unwrap()
                .translation
                .y;
            let start = tile_to_world([5, 1].into()).y;
            let end = tile_to_world([5, 3].into()).y;
            if frame == 0 {
                assert_eq!(y, start);
            }
            if frame == expected_frames - 1 {
                assert_eq!(y, end);
            }
            intermediate |= start < y && y < end;
            assert!(!tiles.contains_key(&[5, 5].into()));
            assert_eq!(marks, 0);
        } else {
            assert_eq!(marks, 8);
            assert_eq!(tiles[&TilePos::new(5, 5)], king.unwrap());
            for xy in [[5, 3], [5, 4], [5, 2], [4, 3], [6, 3]] {
                assert!(tiles.contains_key(&xy.into()));
            }
        }
        // Inject raw turns independently of the save hotkeys, including the terminal frame.
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        match frame {
            1 => keys.press(KeyCode::F5),
            2 => keys.press(KeyCode::F9),
            _ => {}
        }
        for intent in [
            TurnIntent::Confirm,
            TurnIntent::Move(Direction::Right),
            TurnIntent::UseScepter(Stair::Up),
        ] {
            app.world_mut().write_message(intent);
        }
        app.update();
        assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(4, 1)));
        assert_eq!(app.world().get::<PlayerStats>(hero), Some(stats));
        if matches!(app.world().resource::<NextState<AppState>>(), NextState::Pending(AppState::Dialogue(Execution(p))) if *p == next)
        {
            assert_eq!(frame + 1, expected_frames);
            assert_eq!(dialogue_visibility(app.world_mut()), Visibility::Hidden);
            assert_eq!(spell_marks(app.world_mut()), 0);
            break;
        }
    }
    if cue == Flight {
        assert!(intermediate);
    }
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Dialogue(Execution(next))
    );
    assert_eq!(dialogue_visibility(app.world_mut()), Visibility::Visible);
    assert_eq!(spell_marks(app.world_mut()), 0);
}

#[test]
fn northern_knight_and_ground_red_leave_the_rendered_board_on_separate_turns() {
    use tower_of_the_sorcerer::render::sprite_catalog::SpriteCatalog;
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(42));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 6),
        PlayerStats {
            health: 1831,
            attack: 242,
            defense: 251,
            gold: 387,
            ..default()
        },
    ));
    app.update();
    let mut visible = tile_entities(app.world_mut());
    let guard = TilePos::new(5, 7);
    let key = TilePos::new(6, 10);
    for (at, asset) in [(guard, "skeleton_captain"), (key, "red_key")] {
        let sprite = app.world().get::<Sprite>(visible[&at]).unwrap();
        let expected = app
            .world()
            .resource::<SpriteCatalog>()
            .make_sprite(asset, 64.)
            .unwrap();
        assert_eq!(sprite.image, expected.image);
        assert_eq!(
            sprite.texture_atlas.as_ref().unwrap().index,
            expected.texture_atlas.unwrap().index
        );
        assert_eq!(
            app.world().get::<SpriteAnimation>(visible[&at]).is_some(),
            at == guard
        );
        if at == guard {
            assert_eq!(sprite.color, Color::srgb(0.48, 0.44, 0.56));
        }
    }
    let step = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    step(&mut app, Direction::Up);
    assert!(visible.remove(&guard).is_some());
    assert_eq!(tile_entities(app.world_mut()), visible);
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((stats.health, stats.gold, stats.red_keys), (936, 507, 0));
    for _ in 0..3 {
        step(&mut app, Direction::Up);
    }
    step(&mut app, Direction::Right);
    assert!(visible.remove(&key).is_some());
    assert_eq!(tile_entities(app.world_mut()), visible);
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((stats.health, stats.gold, stats.red_keys), (936, 507, 1));
}

#[test]
fn both_western_bats_and_their_ground_prizes_disappear_one_tile_per_turn() {
    use Direction::{Down, Left, Right};
    use tower_of_the_sorcerer::render::sprite_catalog::SpriteCatalog;
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(42));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(0, 6),
        PlayerStats {
            health: 936,
            attack: 242,
            defense: 251,
            gold: 507,
            yellow_keys: 2,
            ..default()
        },
    ));
    app.update();
    let mut visible = tile_entities(app.world_mut());
    for at in [[2, 3], [0, 1]].map(TilePos::from) {
        let entity = visible[&at];
        let catalog = app.world().resource::<SpriteCatalog>();
        let expected = catalog.make_sprite("great_bat", 64.).unwrap();
        let sprite = app.world().get::<Sprite>(entity).unwrap();
        assert_eq!(sprite.image, expected.image);
        assert_eq!(
            sprite.texture_atlas.as_ref().unwrap().index,
            expected.texture_atlas.unwrap().index
        );
        assert!(app.world().get::<SpriteAnimation>(entity).is_some());
    }
    // No fight opens a room or grants its adjacent loot as a batch.
    for (dir, removed) in [
        (Down, Some([0, 5])),
        (Down, None),
        (Right, None),
        (Right, None),
        (Down, Some([2, 3])),
        (Down, Some([2, 2])),
        (Left, Some([1, 2])),
        (Left, Some([0, 2])),
        (Down, Some([0, 1])),
        (Down, Some([0, 0])),
        (Right, Some([1, 0])),
        (Right, Some([2, 0])),
    ] {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
        if let Some(xy) = removed {
            assert!(visible.remove(&xy.into()).is_some());
        }
        assert_eq!(tile_entities(app.world_mut()), visible);
    }
    let stats = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(
        (stats.health, stats.gold, stats.yellow_keys, stats.defense),
        (1158, 607, 5, 254)
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[2, 0].into()));
}
