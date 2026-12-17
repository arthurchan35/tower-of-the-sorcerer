//! Actual schedules, cue visibility, tile reconciliation, and atomic F5/F9
//! suppression. Real campaign provenance is separately covered by model/native replays.
use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{DemonCue::*, PlayerStats, Weapon, save_slot::SaveSlot, story::StoryBeat::Demon},
    render::hud::DialogueLabel,
};

fn send(app: &mut App, intent: TurnIntent) {
    app.world_mut().write_message(intent);
    app.update();
    app.update();
}

fn walk(app: &mut App, route: &str) {
    for token in route.split_whitespace() {
        let (d, n) = token.split_at(1);
        let d = match d {
            "U" => Direction::Up,
            "D" => Direction::Down,
            "L" => Direction::Left,
            "R" => Direction::Right,
            _ => unreachable!(),
        };
        for _ in 0..n.parse().unwrap_or(1) {
            send(app, TurnIntent::Move(d));
        }
    }
}

#[test]
fn original_ring_weak_king_and_loose_treasures_use_same_scene_and_modal_keys() {
    let mut app = late_scene();
    original_upper_corridor(&mut app, true);
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let slot = manual::Slot::new("demon-stage");
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.insert_resource(CurrentFloor(49));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(1, 0),
        PlayerStats {
            health: 16_000,
            attack: 245,
            defense: 307,
            red_keys: 1,
            weapon: Some(Weapon::JadeSword),
            ..Default::default()
        },
    ));
    app.update();
    walk(&mut app, "R3 U D R2 U L U2 L R2 L U");
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 4].into()));
    let old = tile_entities(app.world_mut());
    let at = |x, y| TilePos::new(x, y);
    let wall = old[&at(4, 4)];
    walk(&mut app, "U");
    let active = tile_entities(app.world_mut());
    assert_eq!(active[&at(4, 4)], wall);
    assert!(active.contains_key(&at(5, 4)));
    let king = active[&at(5, 8)];
    for y in 7..=9 {
        for x in 4..=6 {
            let entity = active[&at(x, y)];
            assert!(app.world().get::<SpriteAnimation>(entity).is_some());
        }
    }
    let full_color = app.world().get::<Sprite>(king).unwrap().color;
    let cue = |app: &mut App, c, pose| {
        assert_eq!(
            *app.world().resource::<State<AppState>>().get(),
            AppState::Dialogue(Demon(c))
        );
        assert_eq!(
            app.world().get::<Visibility>(label),
            Some(&Visibility::Visible)
        );
        for key in [KeyCode::F9, KeyCode::F5] {
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .press(key);
            app.world_mut()
                .write_message(TurnIntent::Move(Direction::Down));
            app.update();
            app.world_mut()
                .resource_mut::<ButtonInput<KeyCode>>()
                .reset_all();
            app.update();
            assert_eq!(app.world().get::<TilePos>(hero), Some(&pose));
            assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
        }
        send(app, TurnIntent::Confirm);
    };
    for c in [Arrival, Waiting, Challenge] {
        cue(&mut app, c, at(5, 5));
    }
    walk(&mut app, "U2 D R2 U2 L R U2 L2 D U L2 D2 R");
    assert_eq!(tile_entities(app.world_mut())[&at(5, 8)], king);
    cue(&mut app, Weakness, at(4, 8));
    let weak = tile_entities(app.world_mut());
    assert_ne!(weak[&at(5, 8)], king);
    assert_ne!(
        app.world().get::<Sprite>(weak[&at(5, 8)]).unwrap().color,
        full_color
    );
    assert_eq!(weak[&at(6, 9)], active[&at(6, 9)]); // Surviving guard did not rerender at weakness.
    walk(&mut app, "R");
    for c in [Laugh, Farewell] {
        cue(&mut app, c, at(5, 8));
    }
    let complete = tile_entities(app.world_mut());
    assert!(!complete.contains_key(&at(5, 4)) && !complete.contains_key(&at(5, 8)));
    for (x, y) in [
        (1, 7),
        (2, 7),
        (3, 7),
        (4, 6),
        (5, 6),
        (6, 6),
        (7, 7),
        (8, 7),
        (9, 7),
        (4, 9),
        (6, 9),
    ] {
        assert!(complete.contains_key(&at(x, y)));
    }
    assert_eq!(complete[&at(4, 4)], wall);
    let dagger = app.world().get::<Sprite>(complete[&at(6, 9)]).unwrap();
    assert!(dagger.custom_size.unwrap().x < tower_of_the_sorcerer::render::TILE_PX);
    walk(&mut app, "U L R2");
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    let text = &app.world().get::<Text>(gear).unwrap().0;
    assert!(text.contains("Jade Sword") && text.contains("Dragon Dagger"));
}
