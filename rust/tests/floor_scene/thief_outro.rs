use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{
        PlayerStats, StatusMessage,
        captain::{CaptainBeat, ThiefCue},
        save_slot::SaveSlot,
        story::StoryBeat,
    },
    render::{animation::OutroThief, sprite_catalog::SpriteCatalog},
};

fn turn(app: &mut App, intents: &[TurnIntent]) {
    for &intent in intents {
        app.world_mut().write_message(intent);
    }
    app.update();
    app.update();
}

fn approach(app: &mut App) -> Entity {
    use Direction::{Down, Left, Right, Up};
    use TurnIntent::{Confirm, Move};
    let hero = singleton::<With<Player>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(10));
    app.world_mut().entity_mut(hero).insert(TilePos::new(5, 5));
    app.update();
    turn(app, &[Move(Up)]);
    turn(app, &[Confirm]);
    for dir in [
        Left, Up, Right, Right, Down, Down, Left, Left, Right, Up, Up, Up, Up, Up,
    ] {
        turn(app, &[Move(dir)]);
    }
    turn(app, &[Confirm]);
    turn(app, &[Move(Up)]);
    turn(app, &[Confirm]);
    for _ in 0..7 {
        turn(app, &[Move(Down)]);
    }
    assert_eq!(*app.world().get::<TilePos>(hero).unwrap(), [5, 3].into());
    hero
}

fn replay(mut app: App, rendering: bool) {
    use TurnIntent::{Confirm, Move};
    use std::fs;
    let slot = manual::Slot::new(if rendering {
        "f10-thief-render"
    } else {
        "f10-thief-turn"
    });
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    let h = approach(&mut app);
    let earned = *app.world().get::<PlayerStats>(h).unwrap();
    let state = |app: &App| *app.world().resource::<State<AppState>>().get();
    let modal_save = |app: &mut App| {
        for k in [KeyCode::F5, KeyCode::F9] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(k);
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            assert!(
                app.world()
                    .resource::<StatusMessage>()
                    .0
                    .starts_with("Finish the current scene")
            );
            assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
        }
        assert_eq!(*app.world().get::<TilePos>(h).unwrap(), [5, 2].into());
        assert_eq!(*app.world().get::<PlayerStats>(h).unwrap(), earned);
    };
    let old_tiles = rendering.then(|| tile_entities(app.world_mut()));
    turn(
        &mut app,
        &[Move(Direction::Down), Confirm, Move(Direction::Down)],
    );
    assert_eq!(state(&app), AppState::ThiefTravel);
    modal_save(&mut app);
    let actor = rendering.then(|| singleton::<With<OutroThief>>(app.world_mut()));
    if let Some(actor) = actor {
        assert!(app.world().get::<TileSprite>(actor).is_none());
        assert!(app.world().get::<TilePos>(actor).is_none());
        let before = app.world().get::<Transform>(actor).unwrap().translation;
        let home = tile_to_world([0, 0].into());
        assert!((before.x - home.x).abs() < 0.001);
        assert!(before.y > home.y && before.y < home.y + 192.);
        assert_eq!(
            app.world().get::<Sprite>(actor).unwrap().image,
            app.world()
                .resource::<SpriteCatalog>()
                .make_sprite("late_thief", 64.)
                .unwrap()
                .image
        );
    }
    let dialogue = |cue| AppState::Dialogue(StoryBeat::Captain(CaptainBeat::Thief(cue)));
    for _ in 0..140 {
        app.world_mut().write_message(Confirm);
        app.update();
        // Stop at the *scheduled* greeting; do not send a fresh confirm to it.
        if matches!(app.world().resource::<NextState<AppState>>(), NextState::Pending(s) if *s == dialogue(ThiefCue::Reunion))
        {
            break;
        }
    }
    app.update();
    for cue in [
        ThiefCue::Reunion,
        ThiefCue::Congratulations,
        ThiefCue::Passage,
        ThiefCue::Equipment,
    ] {
        assert_eq!(state(&app), dialogue(cue));
        modal_save(&mut app);
        if let Some(actor) = actor {
            assert_eq!(singleton::<With<OutroThief>>(app.world_mut()), actor);
            assert_eq!(
                app.world().get::<Transform>(actor).unwrap().translation,
                tile_to_world([5, 1].into()).with_z(2.)
            );
            assert_eq!(tile_entities(app.world_mut()), *old_tiles.as_ref().unwrap());
            assert!(
                app.world_mut()
                    .query::<&Text>()
                    .iter(app.world())
                    .any(|text| text
                        .contains(StoryBeat::Captain(CaptainBeat::Thief(cue)).dialogue())
                        && text.contains("[Enter] Continue"))
            );
        }
        turn(&mut app, &[Confirm, Confirm, Move(Direction::Down)]);
    }
    assert_eq!(state(&app), AppState::ThiefTravel);
    modal_save(&mut app);
    if let Some(actor) = actor {
        let y = app.world().get::<Transform>(actor).unwrap().translation.y;
        assert!(tile_to_world([5, 0].into()).y < y && y < tile_to_world([5, 1].into()).y);
    }
    for _ in 0..25 {
        app.world_mut().write_message(Move(Direction::Down));
        app.update();
        if matches!(
            app.world().resource::<NextState<AppState>>(),
            NextState::Pending(AppState::Playing)
        ) {
            break;
        }
    }
    app.update();
    assert_eq!(state(&app), AppState::Playing);
    assert_eq!(*app.world().get::<TilePos>(h).unwrap(), [5, 2].into());
    if let Some(actor) = actor {
        assert!(app.world().get_entity(actor).is_err());
        assert_eq!(tile_entities(app.world_mut()), old_tiles.unwrap());
    }
    turn(&mut app, &[Move(Direction::Down)]);
    turn(&mut app, &[Move(Direction::Down)]);
    assert_eq!(app.world().resource::<CurrentFloor>().0, 11);
    assert_eq!(*app.world().get::<PlayerStats>(h).unwrap(), earned);
}

#[test]
fn rendered_thief_follows_his_own_path_and_survives_the_four_cues() {
    replay(game(), true);
}

#[test]
fn ordinary_game_schedule_finishes_the_outro_without_a_renderer() {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(16),
        ))
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((GamePlugin, InputPlugin));
    app.update();
    replay(app, false);
}
