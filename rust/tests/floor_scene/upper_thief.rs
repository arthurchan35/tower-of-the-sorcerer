use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{
        PlayerStats, StatusMessage, UpperThiefCue as Cue, save_slot::SaveSlot, story::StoryBeat,
    },
    render::{animation::OutroThief, sprite_catalog::SpriteCatalog},
};

#[test]
fn three_fresh_confirms_then_one_westbound_thief_fades_at_the_existing_stair() {
    use TurnIntent::{Confirm, Move};
    let slot = manual::Slot::new("upper-thief");
    fs::write(&slot.0, manual::V1).unwrap();
    let mut app = game();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    let hero = singleton::<With<Player>>(app.world_mut());
    let start = TilePos::new(9, 10);
    app.world_mut().insert_resource(CurrentFloor(15));
    app.world_mut().entity_mut(hero).insert(start);
    app.update();
    let before = tile_entities(app.world_mut());
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    let image = app
        .world()
        .resource::<SpriteCatalog>()
        .make_sprite("late_thief", 64.)
        .unwrap()
        .image;
    assert_eq!(
        app.world()
            .get::<Sprite>(before[&TilePos::new(8, 10)])
            .unwrap()
            .image,
        image
    );
    let inputs = |app: &mut App, intents: &[TurnIntent]| {
        for &intent in intents {
            app.world_mut().write_message(intent);
        }
        app.update();
        app.update();
    };
    let locked = |app: &mut App| {
        for key in [KeyCode::F5, KeyCode::F9] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.world_mut().write_message(Move(Direction::Left));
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
        assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
        assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    };
    inputs(
        &mut app,
        &[Move(Direction::Left), Confirm, Move(Direction::Down)],
    );
    for cue in [Cue::Greeting, Cue::Warning, Cue::Farewell] {
        let beat = StoryBeat::UpperPassage(cue);
        let mut panels = app.world_mut().query::<(&Text, &Node, &Visibility)>();
        let mut spoken_panels = panels
            .iter(app.world())
            .filter(|(text, _, v)| **v != Visibility::Hidden && shows_spoken(text, beat));
        let (_, node, _) = spoken_panels.next().expect("one spoken footer");
        assert_eq!(node.top, Val::Auto);
        assert_eq!(node.bottom, bottom_gutter());
        assert!(
            spoken_panels.next().is_none(),
            "old Notepad page duplicated the spoken cue"
        );
        assert_eq!(
            **app.world().resource::<State<AppState>>(),
            AppState::Dialogue(beat)
        );
        assert_eq!(tile_entities(app.world_mut()), before);
        assert_eq!(
            app.world_mut()
                .query_filtered::<Entity, With<OutroThief>>()
                .iter(app.world())
                .count(),
            0
        );
        locked(&mut app);
        inputs(&mut app, &[Confirm, Confirm, Move(Direction::Left)]);
    }
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::ThiefTravel
    );
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&[8, 10].into()) && !after.contains_key(&[7, 10].into()));
    assert_eq!(after.len() + 2, before.len());
    assert!(after.iter().all(|(at, id)| before.get(at) == Some(id)));
    let actor = singleton::<With<OutroThief>>(app.world_mut());
    assert_eq!(app.world().get::<Sprite>(actor).unwrap().image, image);
    assert!(app.world().get::<TilePos>(actor).is_none());
    let x = |n| tile_to_world([n, 10].into()).x;
    let mut prior = x(8);
    let mut visited = [false; 3];
    let mut fading = false;
    locked(&mut app);
    for _ in 0..80 {
        if app.world().get::<Transform>(actor).is_none() {
            break;
        }
        assert_eq!(singleton::<With<OutroThief>>(app.world_mut()), actor);
        let p = app.world().get::<Transform>(actor).unwrap().translation;
        assert_eq!(p.y, tile_to_world([5, 10].into()).y);
        assert!(x(5) <= p.x && p.x <= prior);
        let alpha = app.world().get::<Sprite>(actor).unwrap().color.alpha();
        if p.x > x(5) {
            assert_eq!(alpha, 1.);
            for (n, crossed) in (5..8).zip(visited.iter_mut()) {
                *crossed |= (x(n)..x(n + 1)).contains(&p.x);
            }
        } else {
            fading |= 0. < alpha && alpha < 1.;
        }
        prior = p.x;
        app.world_mut().write_message(Move(Direction::Left));
        app.world_mut().write_message(Confirm);
        app.update();
    }
    assert_eq!(visited, [true; 3]);
    assert!(fading);
    app.update();
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert!(app.world().get_entity(actor).is_err());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
    assert_eq!(tile_entities(app.world_mut()), after);
}
