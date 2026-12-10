use super::*;

fn press(app: &mut App, key: KeyCode) {
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(key);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
}

#[test]
fn merchant_keyboard_choices_cancel_retry_buy_and_dismiss_on_separate_contacts() {
    use tower_of_the_sorcerer::{
        app_state::AppState,
        game::{PlayerStats, StatusMessage, story::StoryBeat},
        render::hud::DialogueLabel,
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let start = TilePos::new(9, 0);
    app.insert_resource(CurrentFloor(15));
    app.world_mut().entity_mut(hero).insert((
        start,
        PlayerStats {
            gold: 199,
            ..default()
        },
    ));
    app.update();
    let before = tile_entities(app.world_mut());
    press(&mut app, KeyCode::ArrowRight);
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .contains("[Esc] Decline")
    );
    press(&mut app, KeyCode::Escape);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(tile_entities(app.world_mut()), before);
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("need 200")
    );
    assert_eq!(tile_entities(app.world_mut()), before);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().blue_keys, 0);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().gold, 199);
    app.world_mut().get_mut::<PlayerStats>(hero).unwrap().gold = 200;
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::Enter);
    let paid = *app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((paid.gold, paid.blue_keys), (0, 1));
    let after = tile_entities(app.world_mut());
    let merchant = TilePos::new(10, 0);
    assert!(after.contains_key(&merchant));
    assert!(
        after
            .iter()
            .all(|(at, id)| *at == merchant || before.get(at) == Some(id))
    );
    press(&mut app, KeyCode::ArrowRight);
    press(&mut app, KeyCode::Escape); // No sale/decline prompt during the informational dialogue.
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(StoryBeat::BlueKeyTip)
    );
    assert!(app.world().get::<Text>(label).unwrap().contains("Cross"));
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&paid));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
    assert!(!tile_entities(app.world_mut()).contains_key(&merchant));
}

#[test]
fn last_red_cache_guard_replaces_wall_sprite_with_uncollected_red_key() {
    use tower_of_the_sorcerer::game::PlayerStats;
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(14));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(1, 8),
        PlayerStats {
            attack: 999,
            ..default()
        },
    ));
    app.update();
    let step = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    for dir in [
        Direction::Up,
        Direction::Left,
        Direction::Up,
        Direction::Right,
    ] {
        step(&mut app, dir);
    }
    let before = tile_entities(app.world_mut());
    let at = TilePos::new(0, 8);
    let wall = app
        .world()
        .get::<Sprite>(before[&at])
        .unwrap()
        .image
        .clone();
    step(&mut app, Direction::Right);
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&TilePos::new(2, 10)));
    assert_eq!(before.len(), after.len() + 1);
    assert!(
        after
            .iter()
            .all(|(p, id)| *p == at || before.get(p) == Some(id))
    );
    let key = app.world().get::<Sprite>(after[&at]).unwrap();
    assert_ne!(key.image, wall);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().red_keys, 0);
    for dir in [
        Direction::Left,
        Direction::Left,
        Direction::Down,
        Direction::Down,
    ] {
        step(&mut app, dir);
    }
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().red_keys, 1);
    assert!(!tile_entities(app.world_mut()).contains_key(&at));
}

#[test]
fn fire_jar_only_charges_on_a_fresh_confirmation_and_reports_each_paid_gift() {
    use tower_of_the_sorcerer::{
        app_state::AppState,
        game::{PlayerStats, StatusMessage, story::StoryBeat},
        render::hud::DialogueLabel,
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let start = TilePos::new(5, 1);
    app.insert_resource(CurrentFloor(12));
    let initial = PlayerStats {
        gold: 49,
        ..default()
    };
    app.world_mut().entity_mut(hero).insert((start, initial));
    app.update();
    let tiles = tile_entities(app.world_mut());
    let stats = |app: &App| *app.world().get::<PlayerStats>(hero).unwrap();

    press(&mut app, KeyCode::ArrowUp);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(StoryBeat::FireJarOffer)
    );
    let text = app.world().get::<Text>(label).unwrap();
    assert!(
        text.contains("FIRE JAR") && text.contains("50 gold") && text.contains("[Esc] Decline")
    );
    press(&mut app, KeyCode::Escape);
    assert_eq!(stats(&app), initial);
    press(&mut app, KeyCode::ArrowUp);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains("need 50")
    );
    assert_eq!(stats(&app), initial);

    app.world_mut().get_mut::<PlayerStats>(hero).unwrap().gold = 200;
    for _ in 0..2 {
        let before = stats(&app);
        press(&mut app, KeyCode::Enter); // Enter while playing must not purchase.
        assert_eq!(stats(&app), before);
        press(&mut app, KeyCode::ArrowUp);
        assert_eq!(stats(&app), before);
        // Even two queued confirms on the open panel buy exactly one gift.
        app.world_mut().write_message(TurnIntent::Confirm);
        app.world_mut().write_message(TurnIntent::Confirm);
        app.update();
        app.update();
        assert_eq!(
            **app.world().resource::<State<AppState>>(),
            AppState::Playing
        );
        let after = stats(&app);
        let status = &app.world().resource::<StatusMessage>().0;
        let mut expected = PlayerStats {
            gold: before.gold - 50,
            ..before
        };
        if before.health < after.health {
            let n = after.health - before.health;
            assert!((100..400).contains(&n));
            assert_eq!(status, &format!("Spent 50 gold: +{n} HP."));
            expected.health += n;
        } else if before.attack < after.attack {
            let n = after.attack - before.attack;
            assert!((4..20).contains(&n));
            assert_eq!(status, &format!("Spent 50 gold: +{n} ATK."));
            expected.attack += n;
        } else if before.defense < after.defense {
            let n = after.defense - before.defense;
            assert!((4..20).contains(&n));
            assert_eq!(status, &format!("Spent 50 gold: +{n} DEF."));
            expected.defense += n;
        } else {
            let n = after.gold - expected.gold;
            assert!((40..200).contains(&n));
            assert_eq!(status, &format!("Won {n} gold ({:+} after fee).", n - 50));
            expected.gold += n;
        }
        assert_eq!(after, expected);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
        assert_eq!(tile_entities(app.world_mut()), tiles);
    }
}

#[test]
fn key_bundle_keyboard_decline_double_confirm_and_modal_save_boundaries() {
    check_counter(31);
}

#[test]
fn red_key_keyboard_decline_double_confirm_and_modal_save_boundaries() {
    check_counter(12);
}

#[test]
fn late_blue_keys_keyboard_decline_double_confirm_and_modal_save_boundaries() {
    check_counter(39);
}

#[test]
fn yellow_keys_keyboard_uses_the_same_animated_merchant_and_modal_boundaries() {
    check_counter(38);
}

#[test]
fn healing_keyboard_sells_once_and_keeps_holy_water_out_of_the_dialogue() {
    check_counter(45);
}

fn check_counter(floor: i32) {
    use std::fs;
    use tower_of_the_sorcerer::{
        app_state::AppState,
        game::{
            PlayerStats, StatusMessage,
            save_slot::SaveSlot,
            story::StoryBeat::{
                HealingOffer, HealingTip, KeyBundleOffer, KeyBundleTip, LateBlueKeyOffer,
                LateBlueKeyTip, RedKeyOffer, RedKeyTip, YellowKeyOffer, YellowKeyTip,
            },
        },
        render::hud::DialogueLabel,
    };
    let (start, store, dir, offer, tip, price, keys, offer_line, hint) = match floor {
        12 => (
            TilePos::new(1, 10),
            TilePos::new(0, 10),
            KeyCode::ArrowLeft,
            RedKeyOffer,
            RedKeyTip,
            800,
            [0, 0, 1],
            "One red key",
            "5, 9, 14, 16, and 18",
        ),
        31 => (
            TilePos::new(0, 1),
            TilePos::new(0, 0),
            KeyCode::ArrowDown,
            KeyBundleOffer,
            KeyBundleTip,
            1000,
            [4, 1, 0],
            "Four yellow keys and one blue key",
            "50 floors",
        ),
        38 => (
            TilePos::new(4, 10),
            TilePos::new(4, 9),
            KeyCode::ArrowDown,
            YellowKeyOffer,
            YellowKeyTip,
            200,
            [3, 0, 0],
            "Three yellow keys",
            "Pickaxe",
        ),
        39 => (
            TilePos::new(9, 9),
            TilePos::new(8, 9),
            KeyCode::ArrowLeft,
            LateBlueKeyOffer,
            LateBlueKeyTip,
            2000,
            [0, 3, 0],
            "Three blue keys",
            "Lucky Coin",
        ),
        45 => (
            TilePos::new(9, 8),
            TilePos::new(8, 8),
            KeyCode::ArrowLeft,
            HealingOffer,
            HealingTip,
            1000,
            [0, 0, 0],
            "2000 HP",
            "Sacred Shield",
        ),
        _ => panic!("unknown counter"),
    };
    let slot = manual::Slot::new(&format!("merchant-{floor}"));
    fs::write(&slot.0, manual::V1).unwrap();
    let mut app = game();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let initial = PlayerStats {
        gold: price - 1,
        has_holy_water: matches!(floor, 38 | 45),
        ..default()
    };
    app.insert_resource(CurrentFloor(floor));
    let setup = if floor == 12 {
        TilePos::new(2, 10)
    } else {
        start
    };
    app.world_mut().entity_mut(hero).insert((setup, initial));
    app.update();
    if floor == 12 {
        press(&mut app, dir); // reveal the loose wall without entering it
        press(&mut app, dir);
    }
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
    let before = tile_entities(app.world_mut());
    assert!(app.world().get::<SpriteAnimation>(before[&store]).is_some());
    let portrait = app
        .world()
        .get::<Sprite>(before[&store])
        .unwrap()
        .image
        .clone();
    press(&mut app, dir);
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(offer)
    );
    let text = app.world().get::<Text>(label).unwrap();
    assert!(text.contains(offer_line) && text.contains(&format!("{price} gold")));
    assert!(text.contains("[Esc] Decline"));
    let check_slot = |app: &mut App, dialogue| {
        press(app, KeyCode::ArrowRight);
        if initial.has_holy_water {
            press(app, KeyCode::KeyH);
            assert!(app.world().get::<PlayerStats>(hero).unwrap().has_holy_water);
        }
        assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
        for key in [KeyCode::F5, KeyCode::F9] {
            press(app, key);
            assert_eq!(
                **app.world().resource::<State<AppState>>(),
                AppState::Dialogue(dialogue)
            );
            assert!(
                app.world()
                    .resource::<StatusMessage>()
                    .0
                    .contains("Finish the current scene")
            );
            assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
        }
    };
    check_slot(&mut app, offer);
    press(&mut app, KeyCode::Escape);
    assert_eq!(tile_entities(app.world_mut()), before);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&initial));

    press(&mut app, dir);
    press(&mut app, KeyCode::Enter);
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .contains(&format!("need {price}"))
    );
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&initial));
    assert_eq!(tile_entities(app.world_mut()), before);
    app.world_mut().get_mut::<PlayerStats>(hero).unwrap().gold = price;
    press(&mut app, dir);
    app.world_mut().write_message(TurnIntent::Confirm);
    app.world_mut().write_message(TurnIntent::Confirm);
    app.update();
    app.update();
    let paid = PlayerStats {
        gold: 0,
        health: initial.health + if floor == 45 { 2000 } else { 0 },
        yellow_keys: keys[0],
        blue_keys: keys[1],
        red_keys: keys[2],
        ..initial
    };
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&paid));
    let after = tile_entities(app.world_mut());
    assert!(app.world().get::<SpriteAnimation>(after[&store]).is_some());
    assert_eq!(
        app.world().get::<Sprite>(after[&store]).unwrap().image,
        portrait
    );
    assert!(
        after
            .iter()
            .all(|(pos, id)| *pos == store || before.get(pos) == Some(id))
    );
    press(&mut app, KeyCode::Enter); // a stray confirm cannot start the next conversation
    press(&mut app, dir);
    press(&mut app, KeyCode::Escape); // the hint is not another purchase
    assert!(app.world().get::<Text>(label).unwrap().contains(hint));
    check_slot(&mut app, tip);
    press(&mut app, KeyCode::Enter);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&paid));
    assert!(!tile_entities(app.world_mut()).contains_key(&store));
}
