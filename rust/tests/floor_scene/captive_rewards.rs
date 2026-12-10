//! Input, modal state, and reconciliation test; the campaign route is tested separately.
use super::*;
use std::fs;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, save_slot::SaveSlot, story::StoryBeat},
    render::hud::DialogueLabel,
};

#[test]
fn freed_merchant_offers_a_free_blessing_only_on_accept_and_leaves_one_cell() {
    use KeyCode::{
        ArrowDown as D, ArrowLeft as L, ArrowRight as R, ArrowUp as U, Enter, Escape, F5, F9,
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let slot = manual::Slot::new("freed-cellmate");
    fs::write(&slot.0, manual::V1).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.insert_resource(CurrentFloor(2));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(1, 10),
        PlayerStats {
            health: 1524,
            attack: 130,
            defense: 141,
            blue_keys: 1,
            ..Default::default()
        },
    ));
    app.update();
    let key = |app: &mut App, k| {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(k);
        app.update();
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
        app.update();
    };
    // Spend a blue key, defeat both Veteran Guards, then walk to the merchant.
    for k in [R, R, R, R, D, R, R, L, D, D, D, D, D, D, R, R, R, R] {
        key(&mut app, k);
    }
    let at = TilePos::new(10, 4);
    let before = tile_entities(app.world_mut());
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(10, 3)));
    key(&mut app, U);
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Dialogue(StoryBeat::CaptiveBoon)
    );
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .contains("[Enter] Accept")
    );
    for k in [F9, F5] {
        key(&mut app, k);
        assert_eq!(fs::read(&slot.0).unwrap(), manual::V1);
    }
    key(&mut app, Escape);
    assert_eq!(
        *app.world().resource::<State<AppState>>().get(),
        AppState::Playing
    );
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
    assert_eq!(tile_entities(app.world_mut()), before);
    key(&mut app, U);
    key(&mut app, Enter);
    let after = tile_entities(app.world_mut());
    assert_eq!(after.len() + 1, before.len());
    assert!(!after.contains_key(&at) && after.iter().all(|(p, e)| before.get(p) == Some(e)));
    assert_eq!(
        app.world().get::<PlayerStats>(hero),
        Some(&PlayerStats {
            attack: 133,
            defense: 145,
            ..stats
        })
    );
    key(&mut app, U);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
}
