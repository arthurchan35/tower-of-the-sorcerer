use super::*;
use tower_of_the_sorcerer::{
    app_state::AppState,
    game::{PlayerStats, story::StoryBeat},
    render::{TILE_PX, hud::DialogueLabel, sprite_catalog::SpriteCatalog},
};

fn keys(app: &mut App, codes: &[KeyCode]) {
    let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.reset_all();
    for code in codes {
        keys.press(*code);
    }
    app.update();
}

#[test]
fn the_wall_becomes_one_old_man_then_one_banked_bottle_and_h_is_playing_only() {
    use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, Enter, Escape, KeyH};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    let dialogue = singleton::<With<DialogueLabel>>(app.world_mut());
    app.insert_resource(CurrentFloor(16));
    app.world_mut().entity_mut(hero).insert(TilePos::new(8, 1));
    for k in [ArrowDown, ArrowRight, ArrowRight] {
        keys(&mut app, &[k]);
    }
    let berth = TilePos::new(9, 0);
    let site = TilePos::new(10, 0);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&berth));
    let before = *app.world().get::<PlayerStats>(hero).unwrap();
    let hidden = tile_entities(app.world_mut());
    keys(&mut app, &[KeyH]);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&before));
    // A second move in the same batch must not open a dialogue on reveal.
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Right));
    keys(&mut app, &[ArrowRight]);
    keys(&mut app, &[]);
    assert_eq!(
        app.world().resource::<State<AppState>>().get(),
        &AppState::Playing
    );
    let exposed = tile_entities(app.world_mut());
    assert_eq!(exposed.len(), hidden.len());
    assert_ne!(exposed[&site], hidden[&site]);
    let shown = app.world().get::<Sprite>(exposed[&site]).unwrap();
    let expected = app
        .world()
        .resource::<SpriteCatalog>()
        .make_sprite("movement_guide", TILE_PX)
        .unwrap();
    assert_eq!(
        (&shown.image, &shown.texture_atlas),
        (&expected.image, &expected.texture_atlas)
    );
    assert!(
        exposed
            .iter()
            .all(|(at, id)| *at == site || hidden.get(at) == Some(id))
    );
    keys(&mut app, &[ArrowRight]);
    keys(&mut app, &[]);
    assert_eq!(
        app.world().resource::<State<AppState>>().get(),
        &AppState::Dialogue(StoryBeat::HolyWaterGift)
    );
    assert!(
        app.world()
            .get::<Text>(dialogue)
            .unwrap()
            .contains("[Enter] Continue")
    );
    assert!(
        !app.world()
            .get::<Text>(gear)
            .unwrap()
            .contains("Holy Water")
    );
    keys(&mut app, &[Escape, KeyH, ArrowLeft]);
    keys(&mut app, &[]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&berth));
    assert_eq!(
        app.world().resource::<State<AppState>>().get(),
        &AppState::Dialogue(StoryBeat::HolyWaterGift)
    );
    keys(&mut app, &[Enter, KeyH]);
    keys(&mut app, &[]);
    let held = PlayerStats {
        has_holy_water: true,
        ..before
    };
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&held));
    assert_eq!(
        app.world().get::<Text>(gear).unwrap().as_str(),
        "Holy Water [H]"
    );
    let claimed = tile_entities(app.world_mut());
    assert!(!claimed.contains_key(&site));
    assert!(claimed.iter().all(|(at, id)| exposed.get(at) == Some(id)));
    // A held bottle must not fire during another NPC's dialogue.
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Dialogue(StoryBeat::MovementHint));
    keys(&mut app, &[KeyH]);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&held));
    app.world_mut()
        .resource_mut::<NextState<AppState>>()
        .set(AppState::Playing);
    keys(&mut app, &[KeyH, ArrowLeft]);
    keys(&mut app, &[KeyH]);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&berth));
    assert_eq!(
        app.world().get::<PlayerStats>(hero),
        Some(&PlayerStats {
            health: before.health + before.attack + before.defense,
            ..before
        })
    );
    assert_eq!(app.world().get::<Text>(gear).unwrap().as_str(), "");
    assert_eq!(tile_entities(app.world_mut()), claimed);
}
