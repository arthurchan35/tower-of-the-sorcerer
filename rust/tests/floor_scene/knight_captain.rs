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

#[test]
fn charged_duel_uses_the_passing_sprite_then_returns_it_alive_for_the_unread_rematch() {
    use tower_of_the_sorcerer::{
        game::TileChanged,
        render::{animation::PassingKnight, hud::PaneHp},
    };
    let mut app = game_with_melee(true);
    let hero = singleton::<With<Player>>(app.world_mut());
    let start = TilePos::new(5, 0);
    let contact = TilePos::new(5, 1);
    let initial = PlayerStats {
        health: 1839,
        attack: 84,
        defense: 135,
        gold: 721,
        ..Default::default()
    };
    app.insert_resource(CurrentFloor(32));
    app.world_mut().entity_mut(hero).insert((start, initial));
    app.update();
    let [hero_hp, foe_hp] = [PaneHp::Hero, PaneHp::Foe].map(|side| {
        let w = app.world_mut();
        w.query::<(Entity, &PaneHp)>()
            .iter(w)
            .find(|(_, p)| **p == side)
            .unwrap()
            .0
    });
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    for _ in 0..90 {
        app.update();
    }
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(KnightCharge)
    );
    let actor = singleton::<With<PassingKnight>>(app.world_mut());
    assert!(app.world().get::<TilePos>(actor).is_none());
    let mut changes = app
        .world()
        .resource::<Messages<TileChanged>>()
        .get_cursor_current();
    app.world_mut().write_message(TurnIntent::Confirm);
    let mut states = vec![];
    let mut endpoint_before_resolution = false;
    for _ in 0..300 {
        app.update();
        let w = app.world();
        assert_eq!(
            changes.read(w.resource::<Messages<TileChanged>>()).count(),
            0,
            "the passing Captain is neither a tile nor a defeat"
        );
        let foe_text = w.get::<Text>(foe_hp).unwrap().as_str();
        let committed = w.get::<PlayerStats>(hero).unwrap();
        if committed == &initial {
            assert!(states.is_empty() && foe_text.is_empty());
            endpoint_before_resolution |=
                w.get::<Transform>(actor).unwrap().translation == tile_to_world(contact).with_z(2.);
        } else {
            assert_eq!((committed.health, committed.gold), (1794, 821));
        }
        if let Some(foe) = foe_text.strip_prefix("FOE\nHP ") {
            let h = w
                .get::<Text>(hero_hp)
                .unwrap()
                .strip_prefix("HERO\nHP ")
                .unwrap();
            let pair = (h.parse::<i32>().unwrap(), foe.parse::<i32>().unwrap());
            if states.last() != Some(&pair) {
                states.push(pair);
            }
            let hero_visible = states.len() % 2 == 0;
            for (id, visible) in [(hero, hero_visible), (actor, !hero_visible)] {
                assert_eq!(
                    w.get::<Visibility>(id),
                    Some(if visible {
                        &Visibility::Inherited
                    } else {
                        &Visibility::Hidden
                    })
                );
            }
            assert_eq!(
                w.get::<Transform>(actor).unwrap().translation,
                tile_to_world(contact).with_z(2.)
            );
        }
        if **w.resource::<State<AppState>>() == AppState::Dialogue(KnightRetreat) {
            break;
        }
    }
    assert!(endpoint_before_resolution);
    assert_eq!(
        states,
        [
            (1839, 120),
            (1839, 86),
            (1824, 86),
            (1824, 52),
            (1809, 52),
            (1809, 18),
            (1794, 18),
            (1794, 0)
        ]
    );
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(KnightRetreat)
    );
    assert_eq!(singleton::<With<PassingKnight>>(app.world_mut()), actor);
    for id in [hero, actor] {
        assert_eq!(
            app.world().get::<Visibility>(id),
            Some(&Visibility::Inherited)
        );
    }
    assert!(app.world().get::<Text>(foe_hp).unwrap().is_empty());
    assert!(!tile_entities(app.world_mut()).contains_key(&contact));
    for _ in 0..15 {
        app.update();
    }
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(KnightRetreat)
    );
    app.world_mut().write_message(TurnIntent::Confirm);
    for _ in 0..150 {
        app.update();
    }
    assert!(app.world().get_entity(actor).is_err());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&contact));
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
}
