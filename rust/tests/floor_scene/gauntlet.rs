use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{GauntletCue, PlayerStats, StatusMessage, save_slot::SaveSlot, story::StoryBeat},
    render::{animation::RetreatVisual, hud::DialogueLabel},
};

fn at_victory_cue(slot_label: &str) -> (App, manual::Slot, Entity) {
    use Direction::{Down, Up};
    use GauntletCue::*;
    let mut app = game();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_millis(50),
    ));
    let slot = manual::Slot::new(slot_label);
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    // Focused presentation test; the pure route test and native slot start with earned equipment.
    app.insert_resource(CurrentFloor(40));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 2),
        PlayerStats {
            health: 2626,
            attack: 136,
            defense: 181,
            gold: 1499,
            red_keys: 1,
            ..Default::default()
        },
    ));
    app.update();
    let send = |app: &mut App, events: &[TurnIntent]| {
        for e in events {
            app.world_mut().write_message(*e);
        }
        app.update();
    };
    send(&mut app, &[TurnIntent::Move(Up)]);
    send(
        &mut app,
        &[
            TurnIntent::Move(Up),
            TurnIntent::Confirm,
            TurnIntent::Move(Down),
        ],
    );
    app.update();
    let at = TilePos::new(5, 4);
    let state = |app: &App| *app.world().resource::<State<AppState>>().get();
    let cues = [
        (Ghosts, Warriors, 1604),
        (Warriors, Swordsmen, 1739),
        (Swordsmen, Knights, 1904),
        (Knights, Captain, 2099),
        (Captain, Victory, 2199),
    ];
    for (cue, next, gold) in cues {
        assert_eq!(state(&app), AppState::Dialogue(StoryBeat::Gauntlet(cue)));
        assert_eq!(
            app.world().get::<Visibility>(label),
            Some(&Visibility::Visible)
        );
        send(
            &mut app,
            &[
                TurnIntent::Confirm,
                TurnIntent::Confirm,
                TurnIntent::Move(Down),
            ],
        );
        app.update();
        assert_eq!(state(&app), AppState::GauntletCharge);
        assert_eq!(
            app.world().get::<Visibility>(label),
            Some(&Visibility::Hidden)
        );
        if cue == Ghosts {
            let from = TilePos::new(4, 7);
            let tiles = tile_entities(app.world_mut());
            let p = app
                .world()
                .get::<Transform>(tiles[&from])
                .unwrap()
                .translation;
            assert!(p.x > tile_to_world(from).x && p.x < tile_to_world(TilePos::new(5, 7)).x);
            for (&at, &id) in &tiles {
                if at != from {
                    assert_eq!(
                        app.world().get::<Transform>(id).unwrap().translation,
                        tile_to_world(at)
                    );
                }
            }
        }
        for key in [KeyCode::F5, KeyCode::F9] {
            let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
            keys.reset_all();
            keys.press(key);
            send(&mut app, &[TurnIntent::Move(Down)]);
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
        for _ in 0..80 {
            if state(&app) != AppState::GauntletCharge {
                break;
            }
            // Don't send Confirm on the transition frame; that would be a *new*
            // keypress in the next dialogue. Spam directions only.
            send(&mut app, &[TurnIntent::Move(Down)]);
        }
        assert_eq!(state(&app), AppState::Dialogue(StoryBeat::Gauntlet(next)));
        assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
        assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().gold, gold);
        assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
    }
    (app, slot, hero)
}

fn visual_positions(world: &mut World) -> Option<(Vec3, Vec3)> {
    let mut pair = (None, None);
    for (visual, tf) in world.query::<(&RetreatVisual, &Transform)>().iter(world) {
        let pos = match visual {
            RetreatVisual::Captain => &mut pair.0,
            RetreatVisual::Stair => &mut pair.1,
        };
        assert!(
            pos.replace(tf.translation).is_none(),
            "duplicate retreat visual"
        );
    }
    assert_eq!(pair.0.is_some(), pair.1.is_some());
    pair.0.zip(pair.1)
}

#[test]
fn captain_retreats_after_the_charges_and_unlocks_only_after_the_visible_endpoint() {
    let (mut app, slot, hero) = at_victory_cue("gauntlet-retreat");
    let at = TilePos::new(5, 4);
    let stair = TilePos::new(5, 10);
    let from = tile_to_world(TilePos::new(5, 5));
    let to = tile_to_world(stair);
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_micros(156250),
    ));
    app.world_mut().write_message(TurnIntent::Confirm);
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Down));
    app.update();
    for (i, t) in [0., 0.25, 0.5, 0.75, 1.].into_iter().enumerate() {
        assert_eq!(
            visual_positions(app.world_mut()),
            Some((from.lerp(to, t).with_z(2.), to))
        );
        assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
        assert_eq!(
            app.world().get::<Transform>(hero).unwrap().translation,
            tile_to_world(at).with_z(1.)
        );
        assert_eq!(app.world().resource::<Tower>().floor(40).get(stair), None);
        assert!(!tile_entities(app.world_mut()).contains_key(&stair));
        // Include the final clock update: no queued step, tool, second confirmation or I/O.
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(if i % 2 == 0 { KeyCode::F9 } else { KeyCode::F5 });
        for key in [
            KeyCode::ArrowUp,
            KeyCode::KeyK,
            KeyCode::KeyN,
            KeyCode::Enter,
        ] {
            keys.press(key);
        }
        for input in [
            TurnIntent::Move(Direction::Down),
            TurnIntent::UseMirror,
            TurnIntent::Confirm,
        ] {
            app.world_mut().write_message(input);
        }
        app.update();
        assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
    }
    // The keys stay physically down into Playing, but no fresh press occurred.
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .clear();
    assert_eq!(visual_positions(app.world_mut()), None);
    assert!(tile_entities(app.world_mut()).contains_key(&stair));
    app.update();
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 280);
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().gold, 2199);
}

#[test]
fn scene_cut_removes_both_retreat_overlays_when_charge_system_is_inactive() {
    let (mut app, _slot, _hero) = at_victory_cue("gauntlet-cut");
    app.world_mut().write_message(TurnIntent::Confirm);
    app.update();
    assert!(visual_positions(app.world_mut()).is_some());
    app.insert_resource(Tower::bundled().unwrap());
    app.insert_resource(CurrentFloor(1));
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    app.update();
    assert_eq!(visual_positions(app.world_mut()), None);
}
