use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{GauntletCue, PlayerStats, StatusMessage, save_slot::SaveSlot, story::StoryBeat},
    render::hud::DialogueLabel,
};

#[test]
fn only_the_charging_actor_moves_and_input_cannot_skip_an_enemy_or_restore_a_slot() {
    use Direction::{Down, Up};
    use GauntletCue::*;
    let mut app = game();
    app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
        Duration::from_millis(50),
    ));
    let slot = manual::Slot::new("gauntlet");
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
    send(&mut app, &[TurnIntent::Confirm, TurnIntent::Move(Down)]);
    app.update();
    assert_eq!(state(&app), AppState::Playing);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 280);
    assert!(tile_entities(app.world_mut()).contains_key(&TilePos::new(5, 10)));
}
