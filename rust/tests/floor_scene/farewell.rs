use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{
        ExecutionCue::*, PlayerStats, StatusMessage, save_slot::SaveSlot,
        story::StoryBeat::Execution,
    },
};

#[test]
fn six_confirmations_project_actors_only_while_their_cues_are_live() {
    let mut app = game();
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
        send(
            &mut app,
            &[
                TurnIntent::Confirm,
                TurnIntent::Confirm,
                TurnIntent::Move(Direction::Right),
            ],
        );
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
