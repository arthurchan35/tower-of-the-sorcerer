use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, story::StoryBeat},
};

#[test]
fn unfinished_thief_hint_consumes_queued_keys_but_no_scenery_or_stats() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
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
    assert!(
        app.world_mut()
            .query::<&Text>()
            .iter(app.world())
            .any(|t| t.contains("floor 23") && t.contains("[Enter] Continue"))
    );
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

#[test]
fn finished_passage_discards_queued_controls_and_projects_one_thief_to_the_stair() {
    use TurnIntent::{Confirm, Decline, Move, UsePickaxe};
    use std::fs;
    use tower_of_the_sorcerer::{
        game::{
            ActionResult, LetterThiefCue as Cue, LetterWall, Location, StatusMessage, Tile,
            TurnRules, save_slot::SaveSlot, step_player,
        },
        render::{animation::OutroThief, sprite_catalog::SpriteCatalog},
    };

    let mut app = game();
    let slot = manual::Slot::new("letter-thief");
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    // Arrange the board for a presentation test using actual wall bump outcomes.
    // The ordinary route and checkpoint provenance are tested in game::tower.
    let mut stats = PlayerStats::default();
    let mut tower = app.world_mut().resource_mut::<Tower>();
    let strokes: Vec<_> = tower
        .floor(23)
        .iter()
        .filter_map(|(at, tile)| (*tile == Tile::LetterWall(LetterWall::Hidden)).then_some(at))
        .collect();
    assert_eq!(strokes.len(), 43);
    for wall in strokes {
        let (at, dir) = [
            (Direction::Down, Direction::Up),
            (Direction::Left, Direction::Right),
            (Direction::Right, Direction::Left),
            (Direction::Up, Direction::Down),
        ]
        .into_iter()
        .map(|(opposite, dir)| (wall.step(opposite), dir))
        .find(|(at, _)| at.in_bounds() && tower.floor(23).get(*at).is_none())
        .unwrap();
        assert!(
            matches!(step_player(&mut tower, &mut stats, &mut Location{floor:23, at}, dir, TurnRules::STANDARD), ActionResult::RevealedWall {at} if at == wall)
        );
    }
    let hero = singleton::<With<Player>>(app.world_mut());
    let start = TilePos::new(5, 10);
    app.world_mut().insert_resource(CurrentFloor(29));
    app.world_mut().entity_mut(hero).insert(start);
    app.update();
    let before = tile_entities(app.world_mut());
    let image = app
        .world()
        .resource::<SpriteCatalog>()
        .make_sprite("late_thief", 64.)
        .unwrap()
        .image;
    assert_eq!(
        app.world()
            .get::<Sprite>(before[&TilePos::new(5, 9)])
            .unwrap()
            .image,
        image
    );
    let input = |app: &mut App, batch: &[TurnIntent]| {
        for &intent in batch {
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
            app.world_mut().write_message(Confirm);
            app.world_mut().write_message(Move(Direction::Down));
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
            assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
        }
    };
    input(
        &mut app,
        &[Move(Direction::Down), Confirm, Move(Direction::Down)],
    );
    for cue in [Cue::Finished, Cue::FreePassage, Cue::Farewell] {
        let beat = StoryBeat::LetterPassage(cue);
        assert_eq!(
            **app.world().resource::<State<AppState>>(),
            AppState::Dialogue(beat)
        );
        assert!(
            app.world_mut()
                .query::<(&Text, &Node)>()
                .iter(app.world())
                .any(|(t, n)| t.contains(beat.dialogue())
                    && t.contains("[Enter] Continue")
                    && n.bottom == Val::Percent(8.))
        );
        assert_eq!(tile_entities(app.world_mut()), before);
        locked(&mut app);
        input(&mut app, &[Decline, UsePickaxe, Move(Direction::Down)]);
        assert_eq!(
            **app.world().resource::<State<AppState>>(),
            AppState::Dialogue(beat)
        );
        input(&mut app, &[Confirm, Confirm, Move(Direction::Down)]);
    }
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::ThiefTravel
    );
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&[5, 8].into()) && !after.contains_key(&[5, 9].into()));
    assert_eq!(after.len() + 2, before.len());
    assert!(after.iter().all(|(at, id)| before.get(at) == Some(id)));
    let actor = singleton::<With<OutroThief>>(app.world_mut());
    assert_eq!(app.world().get::<Sprite>(actor).unwrap().image, image);
    assert!(app.world().get::<TilePos>(actor).is_none());
    let y = |row| tile_to_world([5, row].into()).y;
    let mut prior = y(9);
    let mut traversed = [false; 9];
    let mut fading = false;
    locked(&mut app);
    for _ in 0..160 {
        let Some(tr) = app.world().get::<Transform>(actor) else {
            break;
        };
        let p = tr.translation;
        assert_eq!(singleton::<With<OutroThief>>(app.world_mut()), actor);
        assert_eq!(p.x, tile_to_world(start).x);
        assert!(y(0) <= p.y && p.y <= prior);
        let alpha = app.world().get::<Sprite>(actor).unwrap().color.alpha();
        if p.y > y(0) {
            assert_eq!(alpha, 1.);
            for (row, crossed) in (0..9).zip(&mut traversed) {
                *crossed |= (y(row)..y(row + 1)).contains(&p.y);
            }
        } else {
            fading |= 0. < alpha && alpha < 1.;
        }
        prior = p.y;
        for intent in [Confirm, Decline, Move(Direction::Down), UsePickaxe] {
            app.world_mut().write_message(intent);
        }
        app.update();
    }
    app.update();
    assert_eq!(traversed, [true; 9]);
    assert!(fading);
    assert!(app.world().get_entity(actor).is_err());
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
    assert_eq!(tile_entities(app.world_mut()), after);
    assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
    input(&mut app, &[Move(Direction::Down)]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 9)));
}
