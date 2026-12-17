// Headless presentation test: actual Bevy schedules and entities, no GPU/window required.
use std::{collections::HashMap, time::Duration};

use bevy::{asset::AssetPlugin, prelude::*, state::app::StatesPlugin};
use tower_of_the_sorcerer::{
    game::{CurrentFloor, Direction, GamePlugin, Player, TilePos, Tower},
    input::{InputPlugin, TurnIntent},
    render::{
        RenderPlugin,
        animation::{SpriteAnimation, TileTransition},
        hud::{EquipmentLabel, StatsLabel, StatusLabel},
        tiles::{TileSprite, tile_to_world},
    },
};

fn shows_spoken(text: &Text, beat: tower_of_the_sorcerer::game::story::StoryBeat) -> bool {
    beat.dialogue().lines().all(|part| text.contains(part)) && text.contains("[Enter] Continue")
}

fn bottom_gutter() -> Val {
    px(if cfg!(feature = "dev-tools") { 24. } else { 8. })
}

fn tile_entities(world: &mut World) -> HashMap<TilePos, Entity> {
    let mut by_pos = HashMap::new();
    for (id, &pos) in world
        .query_filtered::<(Entity, &TilePos), With<TileSprite>>()
        .iter(world)
    {
        assert!(
            by_pos.insert(pos, id).is_none(),
            "duplicate tile sprite at {pos:?}"
        );
    }
    by_pos
}

fn singleton<F: bevy::ecs::query::QueryFilter>(world: &mut World) -> Entity {
    world.query_filtered::<Entity, F>().single(world).unwrap()
}

fn game() -> App {
    game_with_melee(false)
}

/// A real F20 victory owns the upper stair network. Keep the focused F47–49
/// rendering tests on the existing `vampire_chapter::at_floor21` v1 save
/// (11 observed Fire Jar draws), without pre-consuming F15's Octopus
/// or any of the late scenes' own doors, encounters, rewards or items.
fn late_scene() -> App {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use tower_of_the_sorcerer::game::save_slot::SaveSlot;
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let slot = manual::Slot::new(&format!(
        "late-scene-{}",
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::write(
        &slot.0,
        include_bytes!("fixtures/f21-vampire-complete.json"),
    )
    .unwrap();
    let mut app = game();
    let original = app.world_mut().remove_resource::<SaveSlot>().unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F9);
    app.update();
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .reset_all();
    app.update();
    assert_eq!(app.world().resource::<CurrentFloor>().0, 21);
    let hero = singleton::<With<Player>>(app.world_mut());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&[5, 9].into()));
    app.insert_resource(original);
    app
}

/// Focused presentation fixtures still own their scene-specific stats and
/// actions. Before placing a hero above F46, earn the same original ordinary
/// return corridor with an isolated actor through the public rule resolver.
fn original_upper_corridor(app: &mut App, to_f48: bool) {
    use tower_of_the_sorcerer::game::{Location, PlayerStats, TurnRules, step_player};
    let mut tower = app.world_mut().resource_mut::<Tower>();
    let mut at = Location {
        floor: 46,
        at: [10, 9].into(),
    };
    let mut setup = PlayerStats {
        health: 20_000,
        attack: 600,
        defense: 500,
        yellow_keys: 12,
        blue_keys: 2,
        ..default()
    };
    let mut walk = |s: &str| {
        for part in s.split_whitespace() {
            let (k, n) = part.split_at(1);
            let d = match k {
                "R" => Direction::Right,
                "L" => Direction::Left,
                "U" => Direction::Up,
                "D" => Direction::Down,
                _ => unreachable!(),
            };
            for _ in 0..n.parse::<usize>().unwrap_or(1) {
                step_player(&mut tower, &mut setup, &mut at, d, TurnRules::STANDARD);
            }
        }
        at
    };
    assert_eq!(
        walk("D9"),
        Location {
            floor: 47,
            at: [9, 0].into()
        }
    );
    assert_eq!(
        walk("L2 U3 R3 U2 L3 U"),
        Location {
            floor: 47,
            at: [7, 6].into()
        }
    );
    if to_f48 {
        assert_eq!(
            walk("U4 L7"),
            Location {
                floor: 48,
                at: [10, 1].into()
            }
        );
    }
}

fn game_with_melee(present: bool) -> App {
    let mut app = App::new();
    app.add_plugins((MinimalPlugins, StatesPlugin, AssetPlugin::default()))
        .insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
            Duration::from_millis(16),
        ))
        .init_asset::<Image>()
        .init_asset::<TextureAtlasLayout>()
        .init_resource::<ButtonInput<KeyCode>>()
        .add_plugins((GamePlugin, InputPlugin, RenderPlugin));
    if present {
        app.add_plugins(tower_of_the_sorcerer::render::MeleePresentationPlugin);
    }
    app.update();
    app
}

#[test]
fn floor_change_replaces_only_tiles_snaps_an_in_flight_walk_and_discards_queued_input() {
    let mut app = game();
    let fixed = |world: &mut World| {
        [
            singleton::<With<Player>>(world),
            singleton::<With<Camera2d>>(world),
            singleton::<(With<Sprite>, Without<Player>, Without<TileSprite>)>(world),
            singleton::<With<StatsLabel>>(world),
            singleton::<With<StatusLabel>>(world),
        ]
    };
    let scene = fixed(app.world_mut());
    let hero = scene[0];
    let first_tiles = tile_entities(app.world_mut());
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Left));
    app.update();
    let after_key = tile_entities(app.world_mut());
    assert!(!after_key.contains_key(&TilePos::new(4, 1)));
    assert_eq!(after_key.len() + 1, first_tiles.len());
    assert!(
        after_key
            .iter()
            .all(|(pos, id)| Some(id) == first_tiles.get(pos))
    );

    // Put the hero just before the stair and start a slide in the old scene.
    app.world_mut().entity_mut(hero).insert(TilePos::new(1, 10));
    app.update();
    assert!(app.world().get::<TileTransition>(hero).is_some());
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Left));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Down));
    app.update();

    for (floor, landing) in [(2, TilePos::new(0, 9)), (1, TilePos::new(1, 10))] {
        assert_eq!(app.world().resource::<CurrentFloor>().0, floor);
        assert_eq!(app.world().get::<TilePos>(hero), Some(&landing));
        assert_eq!(
            app.world().get::<Transform>(hero).unwrap().translation,
            tile_to_world(landing).with_z(1.0)
        );
        assert!(app.world().get::<TileTransition>(hero).is_none());
        assert!(app.world().get::<SpriteAnimation>(hero).is_none());
        assert_eq!(fixed(app.world_mut()), scene);
        let tiles = tile_entities(app.world_mut());
        let map = app.world().resource::<Tower>().floor(floor);
        assert_eq!(tiles.len(), map.iter().count());
        assert!(map.iter().all(|(at, _)| tiles.contains_key(&at)));
        assert!(
            tiles
                .values()
                .all(|id| !first_tiles.values().any(|old| old == id))
        );
        app.update();
        assert_eq!(app.world().get::<TilePos>(hero), Some(&landing));
        if floor == 2 {
            app.world_mut()
                .write_message(TurnIntent::Move(Direction::Up));
            app.update();
        }
    }
}

fn assert_prison_thief(world: &World, entity: Entity) {
    use tower_of_the_sorcerer::render::TILE_PX;
    let sprite = world.get::<Sprite>(entity).unwrap();
    let anim = world.get::<SpriteAnimation>(entity).unwrap();
    assert!(
        sprite
            .image
            .path()
            .unwrap()
            .path()
            .ends_with("F35-Encounters.png")
    );
    assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE_PX)));
    assert_eq!(anim.frame_indices, [2, 3]);
    assert_eq!(anim.seconds_per_frame, 0.5);
    assert!(
        anim.frame_indices
            .contains(&sprite.texture_atlas.as_ref().unwrap().index)
    );
}

#[test]
fn first_f2_visit_renders_six_static_barred_gates_and_the_waiting_thief() {
    use tower_of_the_sorcerer::render::TILE_PX;
    let mut app = game();
    app.insert_resource(CurrentFloor(2));
    app.update();
    let tiles = tile_entities(app.world_mut());
    for col in [4, 8] {
        for row in [0, 3, 6] {
            let gate = tiles[&TilePos::new(col, row)];
            let sprite = app.world().get::<Sprite>(gate).unwrap();
            assert!(
                sprite
                    .image
                    .path()
                    .unwrap()
                    .path()
                    .ends_with("Event01-Wall01.png")
            );
            assert_eq!(sprite.texture_atlas.as_ref().unwrap().index, 3);
            assert_eq!(sprite.custom_size, Some(Vec2::splat(TILE_PX)));
            assert!(app.world().get::<SpriteAnimation>(gate).is_none());
        }
    }
    assert_prison_thief(app.world(), tiles[&TilePos::new(2, 4)]);
}

#[test]
fn story_modal_discards_buffered_movement_and_only_refreshes_affected_prison_tiles() {
    use Direction::{Left, Up};
    use tower_of_the_sorcerer::{
        app_state::AppState,
        game::{PlayerStats, story::StoryBeat},
        render::hud::DialogueLabel,
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    let status = singleton::<With<StatusLabel>>(app.world_mut());

    app.world_mut().insert_resource(CurrentFloor(3));
    app.world_mut().entity_mut(hero).insert(TilePos::new(4, 1));
    for intent in [
        TurnIntent::Move(Up),
        TurnIntent::Confirm,
        TurnIntent::Move(Left),
    ] {
        app.world_mut().write_message(intent);
    }
    app.update();
    app.world_mut().write_message(TurnIntent::Move(Left));
    app.update();
    use tower_of_the_sorcerer::game::AmbushCue::{Challenge, Hey, Reply, Wake, Welcome};
    assert_eq!(
        app.world().resource::<State<AppState>>().get(),
        &AppState::AmbushMotion
    );
    let base = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((base.health, base.attack, base.defense), (1000, 100, 100));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(4, 2)));
    assert_eq!(
        app.world().get::<Visibility>(label),
        Some(&Visibility::Hidden)
    );
    let frame = |app: &mut App, intents: &[TurnIntent]| {
        for &intent in intents {
            app.world_mut().write_message(intent);
        }
        app.update();
    };
    let panel = |app: &App, cue| {
        assert_eq!(
            app.world().resource::<State<AppState>>().get(),
            &AppState::Dialogue(StoryBeat::AmbushLine(cue))
        );
        assert_eq!(
            app.world().get::<Visibility>(label),
            Some(&Visibility::Visible)
        );
        assert_eq!(
            app.world().get::<Node>(label).unwrap().bottom,
            bottom_gutter()
        );
        assert!(shows_spoken(
            app.world().get::<Text>(label).unwrap(),
            StoryBeat::AmbushLine(cue)
        ));
    };
    // 64 × 16ms includes the frame applying Welcome. Neither a pending
    // timer edge nor its first presentation accepts older input.
    for _ in 0..64 {
        frame(&mut app, &[TurnIntent::Confirm, TurnIntent::Move(Left)]);
        if app.world().resource::<State<AppState>>().get() == &AppState::AmbushMotion {
            assert_eq!(
                app.world().get::<Visibility>(label),
                Some(&Visibility::Hidden)
            );
            assert_eq!(
                app.world().get::<Visibility>(status),
                Some(&Visibility::Hidden)
            );
        }
    }
    for cue in [Welcome, Challenge, Reply] {
        panel(&app, cue);
        frame(
            &mut app,
            &[
                TurnIntent::Confirm,
                TurnIntent::Confirm,
                TurnIntent::Move(Left),
            ],
        );
        frame(&mut app, &[TurnIntent::Confirm]);
    }
    assert_eq!(
        app.world().resource::<State<AppState>>().get(),
        &AppState::AmbushMotion
    );
    assert_eq!(
        app.world().get::<Visibility>(label),
        Some(&Visibility::Hidden)
    );
    for _ in 0..106 {
        frame(&mut app, &[TurnIntent::Confirm, TurnIntent::Move(Left)]);
        if app.world().resource::<State<AppState>>().get() == &AppState::AmbushMotion {
            assert_eq!(
                app.world().get::<Visibility>(label),
                Some(&Visibility::Hidden)
            );
            assert_eq!(
                app.world().get::<Visibility>(status),
                Some(&Visibility::Hidden)
            );
        }
    }
    for cue in [Hey, Wake] {
        panel(&app, cue);
        assert_eq!(app.world().resource::<CurrentFloor>().0, 2);
        assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().health, 400);
        frame(
            &mut app,
            &[
                TurnIntent::Confirm,
                TurnIntent::Confirm,
                TurnIntent::Move(Left),
            ],
        );
        frame(&mut app, &[]);
    }
    assert_eq!(
        app.world().get::<Visibility>(label),
        Some(&Visibility::Hidden)
    );
    let cell = TilePos::new(2, 3);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&cell));
    assert_eq!(
        app.world().get::<Transform>(hero).unwrap().translation,
        tile_to_world(cell).with_z(1.0)
    );
    assert!(app.world().get::<TileTransition>(hero).is_none());

    // File operations have priority over simultaneous contact on a *stable* frame.
    // The exact same inputs are inert behind the three lines and the motion handoff.
    let slot = manual::Slot::new("prison-tunnel");
    app.insert_resource(tower_of_the_sorcerer::game::save_slot::SaveSlot::at(
        slot.0.clone(),
    ));
    let key_frame = |app: &mut App, key, extra| {
        let mut keys = app.world_mut().resource_mut::<ButtonInput<KeyCode>>();
        keys.reset_all();
        keys.press(key);
        frame(app, &[extra]);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .reset_all();
    };
    key_frame(&mut app, KeyCode::F5, TurnIntent::Move(Up));
    frame(&mut app, &[]);
    assert_eq!(
        app.world().resource::<State<AppState>>().get(),
        &AppState::Playing
    );
    std::fs::write(&slot.0, manual::V1).unwrap(); // A distinguishable valid F1 slot.
    let prison = tile_entities(app.world_mut());
    assert_prison_thief(app.world(), prison[&TilePos::new(2, 4)]);
    app.world_mut().write_message(TurnIntent::Move(Up));
    app.update();
    app.update();
    use tower_of_the_sorcerer::game::TunnelCue::{Awake, Captured, Passage};
    for cue in [Awake, Captured, Passage] {
        let beat = StoryBeat::TunnelLine(cue);
        for key in [KeyCode::F5, KeyCode::F9] {
            key_frame(&mut app, key, TurnIntent::Confirm);
            assert_eq!(std::fs::read(&slot.0).unwrap(), manual::V1);
            assert_eq!(app.world().resource::<CurrentFloor>().0, 2);
        }
        assert_eq!(
            app.world().resource::<State<AppState>>().get(),
            &AppState::Dialogue(beat)
        );
        assert!(shows_spoken(app.world().get::<Text>(label).unwrap(), beat));
        assert_eq!(
            app.world().get::<Node>(label).unwrap().bottom,
            bottom_gutter()
        );
        frame(
            &mut app,
            &[
                TurnIntent::Confirm,
                TurnIntent::Confirm,
                TurnIntent::Move(Left),
            ],
        );
        frame(&mut app, &[TurnIntent::Confirm]); // The next cue must first be drawn.
    }
    let wall_id = prison[&TilePos::new(1, 4)];
    let actor_id = prison[&TilePos::new(2, 4)];
    let mut wall_keys = vec![];
    let mut west = false;
    let mut south = false;
    let origin = tile_to_world(TilePos::new(2, 4));
    let corner = tile_to_world(TilePos::new(0, 4));
    for _ in 0..75 {
        let w = app.world();
        if let Some(vis) = w.get::<Visibility>(wall_id) {
            assert_eq!(w.get::<Visibility>(label), Some(&Visibility::Hidden));
            assert_eq!(w.get::<Visibility>(status), Some(&Visibility::Hidden));
            let p = w.get::<Transform>(actor_id).unwrap().translation;
            if *vis != Visibility::Hidden {
                assert_eq!(p, origin);
                let key = w
                    .get::<Sprite>(wall_id)
                    .unwrap()
                    .texture_atlas
                    .as_ref()
                    .unwrap()
                    .index;
                if wall_keys.last() != Some(&key) {
                    wall_keys.push(key);
                }
            } else if p.x > corner.x {
                assert_eq!(p.y, origin.y);
                west |= p.x < origin.x;
            } else {
                assert_eq!(p.x, corner.x);
                south |= p.y < corner.y;
            }
            assert!(
                w.resource::<Tower>()
                    .floor(2)
                    .get(TilePos::new(1, 4))
                    .is_some()
            );
        } else {
            break;
        }
        frame(&mut app, &[TurnIntent::Confirm, TurnIntent::Move(Left)]);
    }
    assert!(west && south);
    let grid = tower_of_the_sorcerer::data::load_sprite_atlas(include_str!(
        "../assets/data/sprite_atlas.json"
    ))
    .unwrap();
    let cols = grid.sheets["Event01-Wall01.png"].columns as usize;
    assert_eq!(wall_keys, vec![1, 1 + cols, 1 + 2 * cols, 1 + 3 * cols]);
    key_frame(&mut app, KeyCode::F9, TurnIntent::Move(Left)); // First applied Playing still belongs to the handoff.
    assert_eq!(app.world().resource::<CurrentFloor>().0, 2);
    assert_eq!(std::fs::read(&slot.0).unwrap(), manual::V1);
    let after = tile_entities(app.world_mut());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&cell));
    let old = TilePos::new(2, 4);
    let wall = TilePos::new(1, 4);
    let exit = TilePos::new(0, 2);
    assert!(prison.contains_key(&old) && prison.contains_key(&wall) && !prison.contains_key(&exit));
    assert!(!after.contains_key(&old) && !after.contains_key(&wall) && after.contains_key(&exit));
    assert_prison_thief(app.world(), after[&exit]);
    for (at, id) in after {
        if at != exit {
            assert_eq!(prison.get(&at), Some(&id));
        }
    }
}

#[test]
fn opening_the_disguised_passage_updates_one_sprite_and_the_sword_updates_the_hud() {
    use tower_of_the_sorcerer::game::{PlayerStats, Weapon};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<EquipmentLabel>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(5));
    app.world_mut().entity_mut(hero).insert(TilePos::new(7, 0));
    app.update();

    let cells = tile_entities(app.world_mut());
    let passage = TilePos::new(8, 0);
    let plain_wall = app
        .world()
        .get::<Sprite>(cells[&TilePos::new(6, 0)])
        .unwrap();
    let secret = app.world().get::<Sprite>(cells[&passage]).unwrap();
    assert!(plain_wall.texture_atlas.is_some());
    assert_eq!(plain_wall.image, secret.image);
    assert_eq!(
        plain_wall
            .texture_atlas
            .as_ref()
            .map(|a| (&a.layout, a.index)),
        secret.texture_atlas.as_ref().map(|a| (&a.layout, a.index))
    );

    let right = |app: &mut App| {
        app.world_mut()
            .write_message(TurnIntent::Move(Direction::Right));
        app.update();
    };
    right(&mut app);
    let after = tile_entities(app.world_mut());
    assert_eq!(after.len() + 1, cells.len());
    assert!(!after.contains_key(&passage));
    assert!(
        after
            .iter()
            .all(|(at, entity)| cells.get(at) == Some(entity))
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(7, 0)));
    for _ in 0..3 {
        right(&mut app);
    }
    assert!(!tile_entities(app.world_mut()).contains_key(&TilePos::new(10, 0)));
    assert_eq!(
        app.world().get::<PlayerStats>(hero).unwrap().weapon,
        Some(Weapon::IronSword)
    );
    assert!(
        app.world()
            .get::<Text>(label)
            .unwrap()
            .contains("Iron Sword")
    );
}

#[test]
fn equipment_upgrades_refresh_the_gear_label_and_remove_only_the_pickup() {
    use tower_of_the_sorcerer::game::{PlayerStats, Shield, Weapon};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(9));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(8, 5),
        PlayerStats {
            weapon: Some(Weapon::IronSword),
            attack: 20,
            defense: 10,
            ..PlayerStats::default()
        },
    ));
    app.update();
    let before = tile_entities(app.world_mut());
    let pickup = TilePos::new(8, 4);
    assert!(
        app.world()
            .get::<Sprite>(before[&pickup])
            .unwrap()
            .texture_atlas
            .is_some()
    );
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Down));
    app.update();
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&pickup));
    assert_eq!(after.len() + 1, before.len());
    assert!(
        after
            .iter()
            .all(|(at, entity)| before.get(at) == Some(entity))
    );
    let p = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!(p.shield, Some(Shield::IronShield));
    assert_eq!((p.attack, p.defense), (20, 20));
    let text = app.world().get::<Text>(gear).unwrap();
    assert!(text.contains("Iron Sword") && text.contains("Iron Shield"));

    // Isolate HUD/render reconciliation; the core route test actually unlocks the room.
    app.world_mut().insert_resource(CurrentFloor(11));
    app.world_mut().entity_mut(hero).insert(TilePos::new(1, 8));
    app.update();
    let before = tile_entities(app.world_mut());
    let mage = before[&TilePos::new(0, 6)];
    assert!(app.world().get::<SpriteAnimation>(mage).is_some());
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&TilePos::new(1, 9)));
    assert_eq!(after.len() + 1, before.len());
    assert!(
        after
            .iter()
            .all(|(at, entity)| before.get(at) == Some(entity))
    );
    let p = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((p.shield, p.defense), (Some(Shield::SilverShield), 40));
    assert_eq!(
        app.world().get::<Text>(gear).unwrap().as_str(),
        "Iron Sword\nSilver Shield"
    );

    app.world_mut().insert_resource(CurrentFloor(17));
    app.world_mut().entity_mut(hero).insert(TilePos::new(1, 8));
    app.update();
    let before = tile_entities(app.world_mut());
    let sword = TilePos::new(1, 9);
    assert!(
        app.world()
            .get::<Sprite>(before[&sword])
            .unwrap()
            .texture_atlas
            .is_some()
    );
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    let after = tile_entities(app.world_mut());
    assert!(!after.contains_key(&sword));
    assert_eq!(after.len() + 1, before.len());
    assert!(after.iter().all(|(at, id)| before.get(at) == Some(id)));
    let p = app.world().get::<PlayerStats>(hero).unwrap();
    assert_eq!((p.weapon, p.attack), (Some(Weapon::SilverSword), 40));
    assert_eq!(
        app.world().get::<Text>(gear).unwrap().as_str(),
        "Silver Sword\nSilver Shield"
    );
}

#[test]
fn winning_the_last_guard_fight_removes_only_that_guard_and_its_gate() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(8));
    app.world_mut().entity_mut(hero).insert(TilePos::new(9, 6));
    app.update();
    let walk = |app: &mut App, dir| {
        app.world_mut().write_message(TurnIntent::Move(dir));
        app.update();
    };
    let first = TilePos::new(8, 6);
    let last = TilePos::new(10, 6);
    let gate = TilePos::new(9, 7);
    let all = tile_entities(app.world_mut());
    walk(&mut app, Direction::Left);
    walk(&mut app, Direction::Right);
    let guarded = tile_entities(app.world_mut());
    assert!(!guarded.contains_key(&first));
    assert_eq!(guarded.len() + 1, all.len());
    assert_eq!(guarded[&gate], all[&gate]);
    walk(&mut app, Direction::Right);
    let opened = tile_entities(app.world_mut());
    assert_eq!(opened.len() + 2, guarded.len());
    assert!(!opened.contains_key(&last) && !opened.contains_key(&gate));
    assert!(opened.iter().all(|(at, id)| guarded.get(at) == Some(id)));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&last));
}

#[test]
fn captain_muster_reconciles_the_formation_and_victory_waits_for_confirmation() {
    use Direction::{Down, Left, Right, Up};
    use tower_of_the_sorcerer::{
        app_state::AppState,
        game::{captain::CaptainBeat::*, story::StoryBeat},
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(10));
    app.world_mut().entity_mut(hero).insert(TilePos::new(5, 5));
    app.update();
    let before = tile_entities(app.world_mut());
    let play = |app: &mut App, intents: &[TurnIntent]| {
        for &intent in intents {
            app.world_mut().write_message(intent);
        }
        app.update();
        app.update();
    };
    let state = |app: &App| *app.world().resource::<State<AppState>>().get();
    play(&mut app, &[TurnIntent::Move(Up), TurnIntent::Confirm]);
    assert_eq!(state(&app), AppState::Dialogue(StoryBeat::Captain(Muster)));
    play(&mut app, &[TurnIntent::Confirm, TurnIntent::Move(Left)]);
    let after = tile_entities(app.world_mut());
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 6)));
    assert_eq!(after[&TilePos::new(0, 0)], before[&TilePos::new(0, 0)]);
    for (old, new) in [((0, 8), (4, 7)), ((1, 7), (5, 7)), ((9, 7), (5, 5))] {
        assert!(!after.contains_key(&TilePos::new(old.0, old.1)));
        assert!(after.contains_key(&TilePos::new(new.0, new.1)));
    }
    assert!(after.contains_key(&TilePos::new(5, 8)) && after.contains_key(&TilePos::new(5, 4)));
    for key in [
        Left, Up, Right, Right, Down, Down, Left, Left, Right, Up, Up, Up, Up, Up,
    ] {
        play(&mut app, &[TurnIntent::Move(key)]);
    }
    assert_eq!(
        state(&app),
        AppState::Dialogue(StoryBeat::Captain(Challenge))
    );
    play(&mut app, &[TurnIntent::Confirm]);
    play(
        &mut app,
        &[
            TurnIntent::Move(Up),
            TurnIntent::Confirm,
            TurnIntent::Move(Down),
        ],
    );
    assert_eq!(state(&app), AppState::Dialogue(StoryBeat::Captain(Victory)));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 10)));
    let dead = tile_entities(app.world_mut());
    assert!(!dead.contains_key(&TilePos::new(5, 10)) && !dead.contains_key(&TilePos::new(5, 0)));
    assert!(dead.contains_key(&TilePos::new(5, 4)));
    play(&mut app, &[TurnIntent::Confirm, TurnIntent::Move(Down)]);
    let reward = tile_entities(app.world_mut());
    assert!(reward.contains_key(&TilePos::new(5, 0)) && reward.contains_key(&TilePos::new(1, 8)));
    assert!(!reward.contains_key(&TilePos::new(5, 4)));
    assert_eq!(reward[&TilePos::new(0, 0)], before[&TilePos::new(0, 0)]);
}

#[path = "floor_scene/checkpoint.rs"]
mod checkpoint;
#[path = "floor_scene/earthquake_scroll.rs"]
mod earthquake_scroll;
#[path = "support/manual.rs"]
mod manual;

#[path = "floor_scene/upper_thief.rs"]
mod upper_thief;

fn check_guide_dialogue(
    floor: i32,
    start: TilePos,
    dir: Direction,
    beat: tower_of_the_sorcerer::game::story::StoryBeat,
    words: &str,
) {
    use tower_of_the_sorcerer::{
        app_state::AppState, game::PlayerStats, render::hud::DialogueLabel,
    };
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let label = singleton::<With<DialogueLabel>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(floor));
    app.world_mut().entity_mut(hero).insert(start);
    app.update();
    let before = tile_entities(app.world_mut());
    let stats = *app.world().get::<PlayerStats>(hero).unwrap();
    for intent in [TurnIntent::Move(dir), TurnIntent::Confirm] {
        app.world_mut().write_message(intent);
    }
    app.update();
    app.update();
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Dialogue(beat)
    );
    assert_eq!(
        app.world().get::<Visibility>(label),
        Some(&Visibility::Visible)
    );
    assert!(app.world().get::<Text>(label).unwrap().contains(words));
    assert_eq!(tile_entities(app.world_mut()), before);
    app.world_mut().write_message(TurnIntent::Confirm);
    app.world_mut().write_message(TurnIntent::Move(dir));
    app.update();
    app.update();
    let after = tile_entities(app.world_mut());
    assert_eq!(
        **app.world().resource::<State<AppState>>(),
        AppState::Playing
    );
    assert_eq!(
        app.world().get::<Visibility>(label),
        Some(&Visibility::Hidden)
    );
    assert!(!after.contains_key(&start.step(dir)));
    assert_eq!(after.len() + 1, before.len());
    assert!(after.iter().all(|(at, e)| before.get(at) == Some(e)));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&start));
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&stats));
}

#[test]
fn stone_man_hint_waits_for_confirm_then_removes_only_the_guide() {
    check_guide_dialogue(
        18,
        [1, 9].into(),
        Direction::Right,
        tower_of_the_sorcerer::game::story::StoryBeat::StoneManHint,
        "Stone Man",
    );
}

#[test]
fn floor_27_readiness_advice_waits_for_confirm_then_removes_only_the_guide() {
    check_guide_dialogue(
        27,
        [5, 9].into(),
        Direction::Up,
        tower_of_the_sorcerer::game::story::StoryBeat::ReadinessHint,
        "one blue key and five yellow keys",
    );
}

#[test]
fn hidden_cross_changes_sprite_before_it_changes_possession_or_gear() {
    use tower_of_the_sorcerer::game::{PlayerStats, StatusMessage, save_slot::SaveSlot};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    let gear = singleton::<With<EquipmentLabel>>(app.world_mut());
    let at = TilePos::new(5, 8);
    app.world_mut().insert_resource(CurrentFloor(19));
    app.world_mut().entity_mut(hero).insert(TilePos::new(5, 7));
    app.update();
    let tiles = tile_entities(app.world_mut());
    let wall = app.world().get::<Sprite>(tiles[&at]).unwrap().image.clone();
    let before = *app.world().get::<PlayerStats>(hero).unwrap();
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    let revealed = tile_entities(app.world_mut());
    for (pos, id) in &tiles {
        if *pos != at {
            assert_eq!(revealed.get(pos), Some(id));
        }
    }
    let sprite = app.world().get::<Sprite>(revealed[&at]).unwrap();
    assert_ne!(sprite.image, wall);
    assert!(sprite.texture_atlas.is_some());
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&before));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(5, 7)));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    assert!(!tile_entities(app.world_mut()).contains_key(&at));
    assert!(app.world().get::<Text>(gear).unwrap().contains("Cross"));
    let acquired = PlayerStats {
        has_cross: true,
        ..before
    };
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&acquired));
    // Even if presented while a live passive is active, a forged legacy save
    // must not apply or silently strip the passive or rebuild the scene.
    let slot = manual::Slot::new("cross-forged");
    let mut bad: serde_json::Value = serde_json::from_slice(manual::V1).unwrap();
    bad["stats"]["has_cross"] = true.into();
    let disk = serde_json::to_vec(&bad).unwrap();
    std::fs::write(&slot.0, &disk).unwrap();
    app.insert_resource(SaveSlot::at(slot.0.clone()));
    let after = tile_entities(app.world_mut());
    app.world_mut()
        .resource_mut::<ButtonInput<KeyCode>>()
        .press(KeyCode::F9);
    app.update();
    assert!(
        app.world()
            .resource::<StatusMessage>()
            .0
            .starts_with("Load failed:")
    );
    assert_eq!(std::fs::read(&slot.0).unwrap(), disk);
    assert_eq!(app.world().get::<PlayerStats>(hero), Some(&acquired));
    assert_eq!(app.world().get::<TilePos>(hero), Some(&at));
    assert_eq!(tile_entities(app.world_mut()), after);
}

#[path = "floor_scene/market.rs"]
mod market;

#[test]
fn a_letter_has_no_sprite_until_contact_then_keeps_the_ordinary_wall_art() {
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.world_mut().insert_resource(CurrentFloor(22));
    app.update();
    let wall = tile_entities(app.world_mut())[&TilePos::new(6, 2)];
    let masonry = app.world().get::<Sprite>(wall).unwrap().clone();

    app.world_mut().insert_resource(CurrentFloor(23));
    let landing = TilePos::new(0, 9);
    let stroke = TilePos::new(1, 9);
    app.world_mut().entity_mut(hero).insert(landing);
    app.update();
    let before = tile_entities(app.world_mut());
    assert_eq!(
        before.len(),
        3,
        "only two stairs and the old man are visible"
    );
    assert!(!before.contains_key(&stroke));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Right));
    app.update();
    let after = tile_entities(app.world_mut());
    assert_eq!(after.len(), before.len() + 1);
    assert!(before.iter().all(|(pos, id)| after.get(pos) == Some(id)));
    let revealed = app.world().get::<Sprite>(after[&stroke]).unwrap();
    assert_eq!(revealed.image, masonry.image);
    assert_eq!(revealed.texture_atlas, masonry.texture_atlas);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&landing));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Right));
    app.update();
    assert_eq!(tile_entities(app.world_mut()), after);
    assert_eq!(app.world().get::<TilePos>(hero), Some(&landing));
}

#[path = "floor_scene/slime_gate.rs"]
mod slime_gate;

#[path = "floor_scene/knight_captain.rs"]
mod knight_captain;

#[path = "floor_scene/knight_vault.rs"]
mod knight_vault;

#[path = "floor_scene/guard_cache.rs"]
mod guard_cache;

#[path = "floor_scene/late_rescue.rs"]
mod late_rescue;

#[path = "floor_scene/movement_routes.rs"]
mod movement_routes;

#[path = "floor_scene/gauntlet.rs"]
mod gauntlet;

#[path = "floor_scene/magic_guards.rs"]
mod magic_guards;

#[path = "floor_scene/farewell.rs"]
mod farewell;

#[path = "floor_scene/west_aisle.rs"]
mod west_aisle;

#[path = "floor_scene/wizard_antechamber.rs"]
mod wizard_antechamber;

#[path = "floor_scene/eastern_aisle.rs"]
mod eastern_aisle;

#[path = "floor_scene/south_passage.rs"]
mod south_passage;

#[path = "floor_scene/east_entry.rs"]
mod east_entry;

#[path = "floor_scene/octopus.rs"]
mod octopus;
#[path = "floor_scene/pickaxe_cache.rs"]
mod pickaxe_cache;

#[path = "floor_scene/holy_water.rs"]
mod holy_water;

#[path = "floor_scene/demon_chamber.rs"]
mod demon_chamber;

#[path = "floor_scene/captive_rewards.rs"]
mod captive_rewards;

#[path = "floor_scene/up_flyer.rs"]
mod up_flyer;

#[path = "floor_scene/freeze_charm.rs"]
mod freeze_charm;

#[test]
fn the_floor24_gate_reconciles_alone_and_its_dormant_trigger_has_no_sprite() {
    use tower_of_the_sorcerer::game::{PlayerStats, StatusMessage};
    let mut app = game();
    let hero = singleton::<With<Player>>(app.world_mut());
    app.insert_resource(CurrentFloor(24));
    app.world_mut().entity_mut(hero).insert((
        TilePos::new(5, 2),
        PlayerStats {
            red_keys: 1,
            ..Default::default()
        },
    ));
    app.update();
    let old = tile_entities(app.world_mut());
    let door = TilePos::new(5, 3);
    assert!(old.contains_key(&door));
    assert!(!old.contains_key(&TilePos::new(5, 10)));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Up));
    app.update();
    let paid = tile_entities(app.world_mut());
    assert_eq!(app.world().get::<PlayerStats>(hero).unwrap().red_keys, 0);
    assert!(!paid.contains_key(&door));
    assert_eq!(paid.len() + 1, old.len());
    assert!(paid.iter().all(|(p, id)| old.get(p) == Some(id)));
    assert!((7..=9).all(|y| paid.contains_key(&TilePos::new(5, y))));
    app.world_mut().entity_mut(hero).insert(TilePos::new(6, 10));
    app.world_mut()
        .write_message(TurnIntent::Move(Direction::Left));
    app.update();
    assert_eq!(
        app.world().resource::<StatusMessage>().0,
        "The portal is not active yet."
    );
    assert_eq!(app.world().get::<TilePos>(hero), Some(&TilePos::new(6, 10)));
}

#[path = "floor_scene/handbook.rs"]
mod handbook;

#[path = "floor_scene/clock_mirror.rs"]
mod clock_mirror;

#[path = "floor_scene/thief_outro.rs"]
mod thief_outro;

#[path = "floor_scene/vampire_formation.rs"]
mod vampire_formation;

#[path = "floor_scene/dragon_gate.rs"]
mod dragon_gate;

#[path = "floor_scene/melee.rs"]
mod melee;

#[path = "floor_scene/master_key.rs"]
mod master_key;
