use super::*;
use tower_of_the_sorcerer::game::PlayerStats;

fn staged() -> (App, Entity) {
    let mut app = game_with_melee(true);
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(8));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(9, 6),
        PlayerStats {
            health: 1172,
            attack: 26,
            defense: 20,
            gold: 106,
            ..default()
        },
    ));
    app.update();
    (app, hero)
}
fn press(app: &mut App, keys: &[KeyCode]) {
    let mut input = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    input.reset_all();
    for key in keys {
        input.press(*key);
    }
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
}
fn footer(world: &mut World) -> Option<String> {
    let mut q = world.query::<(&Text, &Visibility)>();
    q.iter(world).find_map(|(t, v)| {
        (*v != Visibility::Hidden && (t.contains("[Enter] Finish") || t.contains("Enter:skip")))
            .then(|| t.to_string())
    })
}
fn read_hp(w: &mut World) -> (String, String) {
    use tower_of_the_sorcerer::render::hud::PaneHp;
    let mut q = w.query::<(&PaneHp, &Text)>();
    let mut label = |side| q.iter(w).find(|(s, _)| **s == side).unwrap().1.to_string();
    (label(PaneHp::Hero), label(PaneHp::Foe))
}
#[test]
fn both_sides_take_the_same_cell_while_gate_stats_and_cleanup_follow_only_the_final_hit() {
    let (mut app, hero) = staged();
    let west = [8, 6].into();
    let gate = [9, 7].into();
    let prior = tile_entities(app.world_mut());
    let stats = singleton::<With<StatsLabel>>(app.world_mut());
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Left));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Right)); // same pending batch
    app.update();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_secs(1),
    ));
    let w = app.world_mut();
    assert_eq!(read_hp(w), ("HERO\nHP 1172".into(), "FOE\nHP 50".into()));
    assert_eq!(footer(w).as_deref(), Some("Ready    [Enter] Finish"));
    assert_eq!(w.get::<Visibility>(hero), Some(&Visibility::Hidden));
    assert_ne!(w.get::<Visibility>(prior[&west]), Some(&Visibility::Hidden));
    assert!(w.get::<Text>(stats).unwrap().contains("Gold  106"));
    app.update(); // even after a long frame, only the first real strike is shown
    for index in 0..25 {
        let w = app.world_mut();
        let h = 1172 - 28 * ((index + 1) / 2);
        let f = (50_i32 - 4 * (index / 2 + 1)).max(0);
        let (label, damage) = if index % 2 == 0 {
            ("Hero hits foe", if index == 24 { 2 } else { 4 })
        } else {
            ("Foe hits hero", 28)
        };
        assert_eq!(
            footer(w),
            Some(format!("{label}: -{damage}    [Enter] Finish"))
        );
        assert_eq!(w.get::<TilePos>(hero), Some(&west));
        assert_eq!(
            w.get::<Transform>(hero).unwrap().translation,
            tile_to_world(west).with_z(1.0)
        );
        assert_eq!(
            w.get::<Visibility>(hero) == Some(&Visibility::Hidden),
            index % 2 != 0
        );
        assert_eq!(
            w.get::<Visibility>(prior[&west]) == Some(&Visibility::Hidden),
            index % 2 == 0
        );
        assert_eq!(
            read_hp(w),
            (format!("HERO\nHP {h}"), format!("FOE\nHP {f}"))
        );
        assert_ne!(w.get::<Visibility>(stats), Some(&Visibility::Hidden));
        assert!(w.get::<Text>(stats).unwrap().contains("Gold  106"));
        assert_eq!(tile_entities(w)[&gate], prior[&gate]);
        assert_eq!(w.get::<PlayerStats>(hero).unwrap().health, 836);
        assert_eq!(w.get::<PlayerStats>(hero).unwrap().gold, 118);
        w.write_message(TurnIntent::Move(Direction::Up)); // no delayed movement, even on last hold
        app.update();
    }
    assert!(footer(app.world_mut()).is_none());
    assert_eq!(
        read_hp(app.world_mut()),
        ("HERO\nHP 836".into(), String::new())
    );
    assert!(!tile_entities(app.world_mut()).contains_key(&west));
    assert!(app.world().get::<TileTransition>(hero).is_none());
    press(&mut app, &[KeyCode::ArrowRight]);
    press(&mut app, &[KeyCode::ArrowUp]); // gate still closed
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[9, 6].into()));
    press(&mut app, &[KeyCode::ArrowRight]);
    assert!(footer(app.world_mut()).is_some());
    assert!(tile_entities(app.world_mut()).contains_key(&gate)); // second guard unlock is held
    press(&mut app, &[KeyCode::Enter, KeyCode::ArrowLeft]);
    assert!(footer(app.world_mut()).is_none());
    assert!(!tile_entities(app.world_mut()).contains_key(&gate));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[10, 6].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().gold, 130);
}

#[cfg(not(feature = "dev-tools"))]
#[test]
fn checkpoint_controls_work_in_the_request_frame_and_never_serialize_a_strike() {
    use std::fs;
    use tower_of_the_sorcerer::game::{StatusMessage, save_slot::SaveSlot};
    let slot = manual::Slot::new("ordinary-melee-boundary");
    let path = slot.0.clone();
    let (mut app, hero) = staged();
    app.insert_resource(SaveSlot::at(path.clone()));
    press(&mut app, &[KeyCode::F5]);
    let alive = fs::read(&path).unwrap();
    press(&mut app, &[KeyCode::ArrowLeft]);
    press(
        &mut app,
        &[KeyCode::F5, KeyCode::F9, KeyCode::Enter, KeyCode::ArrowDown],
    );
    assert_eq!(fs::read(&path).unwrap(), alive);
    assert!(footer(app.world_mut()).is_none());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[9, 6].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().gold, 106);
    assert_ne!(
        app.world().get::<Visibility>(hero),
        Some(&Visibility::Hidden)
    );
    let west = tile_entities(app.world_mut())[&[8, 6].into()];
    assert_ne!(
        app.world().get::<Visibility>(west),
        Some(&Visibility::Hidden)
    );
    press(&mut app, &[KeyCode::ArrowLeft]);
    for bad in [false, true] {
        if bad {
            fs::write(&path, b"bad!").unwrap()
        } else {
            fs::remove_file(&path).unwrap()
        }
        press(&mut app, &[KeyCode::F9, KeyCode::F5, KeyCode::Enter]);
        assert!(footer(app.world_mut()).is_some());
        let text = &app.world().resource::<StatusMessage>().0;
        if bad {
            assert!(text.starts_with("Load failed:"));
            assert_eq!(fs::read(&path).unwrap(), b"bad!")
        } else {
            assert_eq!(text, "No saved game.");
            assert!(!path.exists())
        }
    }
    press(&mut app, &[KeyCode::F5, KeyCode::ArrowRight]);
    assert!(footer(app.world_mut()).is_none());
    let won: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    assert_eq!(won["hero"]["at"], serde_json::json!([8, 6]));
    assert_eq!(won["stats"]["health"], 836);
    assert_eq!(won["stats"]["gold"], 118);
    assert!(!tile_entities(app.world_mut()).contains_key(&[8, 6].into()));
}

#[cfg(feature = "dev-tools")]
#[test]
fn finish_and_save_still_cannot_write_a_developer_build_checkpoint() {
    use std::fs;
    use tower_of_the_sorcerer::game::save_slot::SaveSlot;
    let (mut app, hero) = staged();
    let slot = manual::Slot::new("developer-melee-f5");
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    press(&mut app, &[KeyCode::ArrowLeft]);
    assert!(footer(app.world_mut()).is_some());
    press(&mut app, &[KeyCode::F5]);
    assert!(footer(app.world_mut()).is_none());
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 836);
    assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
}

#[test]
fn live_resize_reflows_the_same_strike_without_advancing_it_or_replacing_the_board() {
    use bevy::window::PrimaryWindow;
    let (mut app, hero) = staged();
    let window = app
        .world_mut()
        .spawn((
            PrimaryWindow,
            Window {
                resolution: (800, 800).into(),
                ..default()
            },
        ))
        .id();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    press(&mut app, &[KeyCode::ArrowLeft]);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_millis(240),
    ));
    app.update();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::ZERO,
    ));
    let cells = tile_entities(app.world_mut());
    for (width, height, content) in [
        (800, 800, "Hero hits foe: -4    [Enter] Finish"),
        (180, 120, "Hero hits -4 Enter:skip"),
        (480, 360, "Hero hits foe: -4    [Enter] Finish"),
        (800, 800, "Hero hits foe: -4    [Enter] Finish"),
    ] {
        app.world_mut()
            .get_mut::<Window>(window)
            .unwrap()
            .resolution
            .set_physical_resolution(width, height);
        app.update();
        assert_eq!(footer(app.world_mut()).as_deref(), Some(content));
        assert_eq!(
            read_hp(app.world_mut()),
            ("HERO\nHP 1172".into(), "FOE\nHP 46".into())
        );
        assert_eq!(tile_entities(app.world_mut()), cells);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&[8, 6].into()));
        assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 836);
    }
}

#[test]
fn compact_inventory_claims_only_its_own_edges_and_relinquishes_checkpoint_and_book_controls() {
    use KeyCode::*;
    use bevy::window::PrimaryWindow;
    let (mut app, hero) = staged();
    let window = app
        .world_mut()
        .spawn((
            PrimaryWindow,
            Window {
                resolution: (180, 120).into(),
                ..default()
            },
        ))
        .id();
    app.update();
    app.world_mut()
        .get_mut::<tower_of_the_sorcerer::game::PlayerStats>(hero)
        .unwrap()
        .weapon = Some(tower_of_the_sorcerer::game::Weapon::IronSword);
    app.update();
    let at = *app.world().get::<TilePos>(hero).unwrap();
    let visible = |w: &mut World| {
        let mut q = w.query::<(&Text, &Visibility)>();
        q.iter(w)
            .find(|(t, v)| t.starts_with("INVENTORY") && **v != Visibility::Hidden)
            .map(|(t, _)| t.to_string())
    };
    for keys in [
        &[Tab, ArrowLeft][..],
        &[ArrowLeft, KeyK, KeyN, KeyB],
        &[Tab, ArrowLeft],
    ] {
        press(&mut app, keys);
        assert!(visible(app.world_mut()).is_some());
        assert!(footer(app.world_mut()).is_none());
        assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
    }
    assert!(visible(app.world_mut()).unwrap().contains("Iron Sword"));
    press(&mut app, &[Escape, ArrowLeft]);
    assert!(visible(app.world_mut()).is_none());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
    let slot = manual::Slot::new("compact-inventory-checkpoint");
    app.insert_resource(tower_of_the_sorcerer::game::save_slot::SaveSlot::at(
        slot.0.clone(),
    ));
    press(&mut app, &[Tab]);
    press(&mut app, &[F9, ArrowLeft]);
    assert!(visible(app.world_mut()).is_none());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
    press(&mut app, &[Tab]);
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set_physical_resolution(480, 360);
    press(&mut app, &[ArrowLeft]);
    assert!(visible(app.world_mut()).is_none());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
    press(&mut app, &[ArrowLeft]);
    assert!(footer(app.world_mut()).is_some());
    app.world_mut()
        .get_mut::<Window>(window)
        .unwrap()
        .resolution
        .set_physical_resolution(180, 120);
    press(&mut app, &[Tab]);
    assert!(visible(app.world_mut()).is_none());
    press(&mut app, &[Enter]);
}

#[test]
fn octopus_keeps_one_center_sprite_but_the_hero_strikes_from_the_arm_that_was_touched() {
    let center = TilePos::new(5, 6);
    let seal = TilePos::new(5, 8);
    for col in 4..=6 {
        let mut app = game_with_melee(true);
        let hero = singleton::<With<Player>>(app.world_mut());
        let landing = TilePos::new(col, 5);
        app.insert_resource(CurrentFloor(15));
        app.world_mut().entity_mut(hero).insert((
            TilePos::new(col, 4),
            PlayerStats {
                health: 1719,
                attack: 84,
                defense: 135,
                gold: 569,
                ..default()
            },
        ));
        app.update();
        let before = tile_entities(app.world_mut());
        let boss = before[&center];
        press(&mut app, &[KeyCode::ArrowUp]);
        app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_secs(1),
        ));
        for beat in 0..=37 {
            // Ready, then 19 hero attacks interleaved with 18 counters.
            let w = app.world_mut();
            let hero_attacks = beat % 2 == 1;
            assert_eq!(w.get::<TilePos>(hero), Some(&landing));
            assert_eq!(
                w.get::<Transform>(hero).unwrap().translation,
                tile_to_world(landing).with_z(1.0)
            );
            assert_eq!(
                w.get::<Visibility>(hero) != Some(&Visibility::Hidden),
                hero_attacks
            );
            assert_eq!(
                w.get::<Visibility>(boss) == Some(&Visibility::Hidden),
                hero_attacks
            );
            assert_eq!(tile_entities(w), before); // Same seal, same single 3×3 actor, no premature item.
            let hp = 1719 - 45 * (beat / 2);
            let foe = (1200_i32 - 64 * ((beat + 1) / 2)).max(0);
            assert_eq!(
                read_hp(w),
                (format!("HERO\nHP {hp}"), format!("FOE\nHP {foe}"))
            );
            w.write_message(TurnIntent::Move(Direction::Up)); // Never pre-claim the center tool.
            app.update();
        }
        let w = app.world_mut();
        let after = tile_entities(w);
        assert!(!after.contains_key(&seal));
        assert_ne!(after[&center], boss);
        assert_eq!(after.len() + 1, before.len());
        assert!(
            after
                .iter()
                .all(|(p, id)| *p == center || before.get(p) == Some(id))
        );
        assert_eq!(w.get::<TilePos>(hero), Some(&landing));
        let stats = w.get::<PlayerStats>(hero).unwrap();
        assert_eq!(
            (stats.health, stats.gold, stats.has_pickaxe),
            (909, 669, false)
        );
        assert_ne!(w.get::<Visibility>(hero), Some(&Visibility::Hidden));
        assert_eq!(read_hp(w), ("HERO\nHP 909".into(), String::new()));
    }
}

#[test]
fn f45_east_seal_stays_drawn_through_both_fights_until_the_second_finishes() {
    use KeyCode::{ArrowDown as D, ArrowLeft as L, ArrowRight as R, ArrowUp as U};
    use tower_of_the_sorcerer::game::save_slot::SaveSlot;
    let slot = manual::Slot::new("f45-guard-presentation");
    std::fs::write(
        &slot.0,
        include_bytes!("../fixtures/f45-east-approach-v25.json"),
    )
    .unwrap();
    let mut app = game_with_melee(true);
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    press(&mut app, &[KeyCode::F9]);
    // Fund both victories with the existing healer, not modified HP or equipment.
    for (key, count) in [(U, 8), (L, 2)] {
        for _ in 0..count {
            press(&mut app, &[key]);
        }
    }
    app.update();
    press(&mut app, &[KeyCode::Enter]);
    app.update();
    for (key, count) in [(R, 1), (D, 7), (L, 3)] {
        for _ in 0..count {
            press(&mut app, &[key]);
        }
    }
    let hero = singleton::<With<Player>>(app.world_mut());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[7, 1].into()));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 1477);
    let east = [6, 1].into();
    let west = [3, 1].into();
    let before = tile_entities(app.world_mut());
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_secs(1),
    ));
    for (number, key) in [KeyCode::ArrowUp, KeyCode::ArrowDown]
        .into_iter()
        .enumerate()
    {
        if number == 1 {
            press(&mut app, &[KeyCode::ArrowDown]);
        }
        press(&mut app, &[key]);
        assert_eq!(read_hp(app.world_mut()).1, "FOE\nHP 230");
        for expected in [
            "Hero hits foe: -142",
            "Foe hits hero: -196",
            "Hero hits foe: -88",
        ] {
            app.update();
            assert!(footer(app.world_mut()).unwrap().starts_with(expected));
            let drawn = tile_entities(app.world_mut());
            assert_eq!((drawn[&east], drawn[&west]), (before[&east], before[&west]));
        }
        app.update();
        assert!(footer(app.world_mut()).is_none());
        let drawn = tile_entities(app.world_mut());
        assert_eq!(drawn.contains_key(&east), number == 0);
        assert_eq!(drawn[&west], before[&west]);
    }
}
