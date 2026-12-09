use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, story::StoryBeat},
    render::hud::DialogueLabel,
};

#[test]
fn unfinished_thief_hint_consumes_queued_keys_but_no_scenery_or_stats() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let start = TilePos::new(5, 10);
    app.world_mut().insert_resource(CurrentFloor(29));
    app.world_mut().entity_mut(hero).insert(start);
    app.update();
    let before = tile_entities(app.world_mut());
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    for intent in [
        TurnIntent::Move(Direction::Down),
        TurnIntent::Confirm,
        TurnIntent::Move(Direction::Down),
    ] {
        app.world_mut().write_message(intent);
    }
    app.update();
    app.update();
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(StoryBeat::FindLetters)
    );
    assert!(app.world().get::<Text>(label).unwrap().contains("floor 23"));
    assert_eq!(tile_entities(app.world_mut()), before);
    app.world_mut().write_message(TurnIntent::Confirm);
    app.update();
    app.update();
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(tile_entities(app.world_mut()), before);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
}

#[test]
fn six_animated_slimes_share_their_sheet_but_only_the_last_reconciles_the_gate() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(30));
    app.world_mut().entity_mut(hero).insert(TilePos::new(5, 6));
    app.update();
    let before = tile_entities(app.world_mut());
    let gate = TilePos::new(5, 7);
    for (x, row) in [(2, 2), (3, 1), (4, 0), (6, 0), (7, 1), (8, 2)] {
        let id = before[&TilePos::new(x, 6)];
        assert!(
            app.world()
                .get::<Sprite>(id)
                .unwrap()
                .texture_atlas
                .is_some()
        );
        assert_eq!(
            app.world()
                .get::<SpriteAnimation>(id)
                .unwrap()
                .frame_indices,
            [row * 4, row * 4 + 1]
        );
    }
    let turn = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    for dir in [Direction::Left; 3]
        .into_iter()
        .chain([Direction::Right; 5])
    {
        turn(&mut app, dir);
    }
    let five = tile_entities(app.world_mut());
    assert_eq!(five.len() + 5, before.len());
    assert_eq!(five[&gate], before[&gate]);
    turn(&mut app, Direction::Right);
    let after = tile_entities(app.world_mut());
    assert_eq!(after.len() + 2, five.len());
    assert!(!after.contains_key(&TilePos::new(8, 6)) && !after.contains_key(&gate));
    assert!(after.iter().all(|(at, id)| five.get(at) == Some(id)));
}
