use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{
        PlayerStats, StatusMessage,
        story::StoryBeat::{KnightCharge, KnightRetreat},
    },
    render::hud::DialogueLabel,
};

#[test]
fn approach_and_retreat_each_wait_for_fresh_input_and_reconcile_only_the_captain() {
    use Direction::{Down, Up};
    use TurnIntent::{Confirm, Move};
    use tower_of_the_sorcerer::render::{animation::PassingKnight, tiles::tile_to_world};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let landing = TilePos::new(5, 0);
    let trigger = TilePos::new(5, 1);
    let lookout = TilePos::new(5, 10);
    let initial = PlayerStats {
        health: 1839,
        attack: 84,
        defense: 135,
        gold: 721,
        ..Default::default()
    };
    app.insert_resource(CurrentFloor(32));
    app.world_mut().entity_mut(hero).insert((landing, initial));
    app.update();
    let before = tile_entities(app.world_mut());
    assert!(matches!(
        app.world().get::<Visibility>(before[&trigger]),
        Some(Visibility::Hidden)
    ));
    assert!(!before.contains_key(&lookout));
    let send = |app: &mut App, batch: &[TurnIntent]| {
        for intent in batch {
            app.world_mut().write_message(*intent);
        }
        app.update();
        app.update();
    };
    let actor = |app: &mut App| singleton::<With<PassingKnight>>(app.world_mut());
    let wait = |app: &mut App, id: Entity, from: TilePos, to: TilePos| {
        let start = tile_to_world(from).with_z(2.);
        let end = tile_to_world(to).with_z(2.);
        let mut middle = false;
        for _ in 0..180 {
            assert_eq!(actor(app), id, "only one Captain, same entity throughout");
            let p = app.world().get::<Transform>(id).unwrap().translation;
            let span = end - start;
            let f = (p - start).dot(span) / span.length_squared();
            assert!((-0.001..=1.001).contains(&f));
            assert!(p.distance(start.lerp(end, f)) < 0.001);
            middle |= (0.2..0.8).contains(&f);
            if p == end && middle {
                return;
            }
            app.world_mut().write_message(Confirm);
            app.world_mut().write_message(Move(Down));
            app.update();
        }
        panic!("Captain never traversed {from:?} -> {to:?}");
    };
    send(&mut app, &[Move(Up), Confirm, Move(Down)]);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::KnightMotion
    );
    let id = actor(&mut app);
    wait(&mut app, id, [10, 10].into(), lookout);
    send(&mut app, &[Confirm, Move(Down)]); // terminal frame does not skip the taunt
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(KnightCharge)
    );
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .contains("KNIGHT CAPTAIN")
    );
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&initial));
    let intro = tile_entities(app.world_mut());
    assert!(!intro.contains_key(&trigger));
    assert!(!intro.contains_key(&lookout));
    assert!(
        intro
            .iter()
            .all(|(p, id)| (*p == lookout) || before.get(p) == Some(id))
    );
    // Neither checkpoint key should skip the scene, load, or write anything.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F9);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("Finish the current scene")
    );
    send(&mut app, &[Confirm, Confirm, Move(Up)]);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&initial));
    wait(&mut app, id, lookout, trigger);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&initial));
    send(&mut app, &[Confirm, Move(Down)]);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(KnightRetreat)
    );
    assert!(app.world().get::<Text>(label).unwrap().contains("floor 40"));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&trigger));
    let after = PlayerStats {
        health: 1794,
        gold: 821,
        ..initial
    };
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&after));
    let retreat = tile_entities(app.world_mut());
    assert!(!retreat.contains_key(&trigger));
    assert!(!retreat.contains_key(&lookout));
    send(&mut app, &[Move(Up), TurnIntent::Decline]);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(KnightRetreat)
    );
    send(&mut app, &[Confirm, Move(Down)]);
    wait(&mut app, id, [5, 2].into(), lookout);
    app.update();
    wait(&mut app, id, lookout, [10, 10].into());
    send(&mut app, &[Confirm, Move(Down)]);
    assert!(app.world().get_entity(id).is_err());
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&trigger));
    let complete = tile_entities(app.world_mut());
    assert_eq!(complete.len() + 1, before.len());
    assert!(complete.iter().all(|(p, id)| before.get(p) == Some(id)));
    send(&mut app, &[Move(Down)]);
    send(&mut app, &[Move(Up)]);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&after));
}

#[test]
fn a_stale_confirmation_neither_awards_a_fight_nor_leaves_input_stuck_in_dialogue() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let initial = *app.world().get::<PlayerStats>(hero).unwrap();
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(KnightCharge));
    app.update();
    app.world_mut().write_message(TurnIntent::Confirm);
    app.update();
    app.update();
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&initial));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 1)));
}
